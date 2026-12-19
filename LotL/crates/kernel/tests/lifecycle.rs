//! Character lifecycles, deterministic and fast-forwarded (PRR-003, 2026-12-19): the kernel
//! half of the automated gameplay QA. The real-protocol half is `bots --profile`
//! (`crates/bots/src/profiles.rs`): it plays through the server and the network, in real
//! time. Here the same lifecycle steps run in the kernel alone, seeded, minutes of play in
//! seconds, with the ledger audited after every step, so a stuck state or a leak is caught
//! exactly and repeatably:
//! - every station, portal and chest can be walked to from where a player arrives;
//! - fresh characters of each kind progress from level 1 in bounded time while playing;
//! - a gatherer's whole chain (materials from kills, first tool, a vein, smelting, a crafted
//!   piece, the forge, scrap, bank, Market list and take back) never strands it;
//! - death and recovery in both modes leave the ledger sound and the character able to play.
//!
//! Teleporting a character next to a station stands in for walking there (the first test
//! proves the walk exists; the bots walk it for real).

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::gather as ga;
use lw_kernel::harness::Harness;
use lw_kernel::item;
use lw_kernel::town;
use lw_kernel::workshop::{self as ws, BENCH, FORGE};
use lw_kernel::world::{Command, Kind, World};
use lw_kernel::fx::{V2, ONE};
use lw_kernel::terrain::{blocked, Terrain};
use std::collections::VecDeque;
use std::sync::Arc;

fn content() -> Arc<lw_kernel::content::Content> {
    Arc::new(lw_kernel::content::Content::shipped())
}

fn sound(w: &World, when: &str) {
    if let Err(e) = w.audit() {
        panic!("{when}: ledger broken: {e}");
    }
}

/// A walk over open tiles (8 ways, no corner cutting) from `from` to within `reach` of `to`.
fn walkable(t: &Terrain, from: V2, to: V2, reach: i32) -> bool {
    let tile = |p: V2| (p.x.div_euclid(ONE), p.y.div_euclid(ONE));
    let (s, g) = (tile(from), tile(to));
    let r = reach / ONE;
    let mut seen = std::collections::HashSet::new();
    let mut q = VecDeque::from([s]);
    seen.insert(s);
    while let Some((x, y)) = q.pop_front() {
        if (x - g.0).abs() <= r && (y - g.1).abs() <= r {
            return true;
        }
        if seen.len() > 200_000 {
            return false;
        }
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let n = (x + dx, y + dy);
            let open = |x: i32, y: i32| !blocked(t.tile(x, y));
            if !open(n.0, n.1) || dx != 0 && dy != 0 && !(open(x + dx, y) && open(x, y + dy)) {
                continue;
            }
            if seen.insert(n) {
                q.push_back(n);
            }
        }
    }
    false
}

#[test]
fn every_station_portal_and_chest_can_be_walked_to() {
    let w = World::new(WorldConfig::for_seats(7, 16), content());
    let t = &w.terrain;
    let lobby = w.spawn_point(0);
    let mut spots: Vec<(String, V2)> = [
        ("hideout portal", town::HIDEOUT_PORTAL),
        ("Exchange", town::EXCHANGE),
        ("Shop", town::SHOP),
        ("Ascendant", town::PRESTIGE),
        ("Wayfinder", town::WAYFINDER),
        ("Fatekeeper", town::INSURANCE),
    ]
    .iter()
    .map(|&(n, at)| (n.to_string(), town::station_at(w.town, at)))
    .collect();
    spots.extend((0..lw_kernel::terrain::REALMS).map(|k| (format!("realm portal {k}"), t.realm_portal(k))));
    for (name, at) in &spots {
        assert!(walkable(t, lobby, *at, town::STATION_REACH), "{name} cannot be walked to from where players arrive in Pocket Dim");
    }
    let door = t.pockets[t.hideout_slot()].entrance;
    let mut inside: Vec<(String, V2)> = (0..ws::STATIONS as u8).map(|s| (ws::NAMES[s as usize].to_string(), ws::spot(t, s))).collect();
    inside.push(("anvil".into(), ws::anvil(t)));
    inside.push(("bank chest".into(), t.chest(0)));
    for (name, at) in &inside {
        assert!(walkable(t, door, *at, ws::REACH.min(town::STATION_REACH)), "{name} cannot be walked to from the hideout's door");
    }
}

/// Stand-in players (the resident brain) play from level 1 for twenty minutes of world time:
/// each kind of character must get somewhere, and nothing may leak on the way.
#[test]
fn fresh_characters_progress_in_bounded_time_with_the_ledger_sound() {
    let mut h = Harness::new(WorldConfig::for_seats(11, 24), content(), 8);
    h.audit = true;
    h.script.session = (secs(1200), secs(1200));
    h.script.away = (secs(60), secs(120));
    for _ in 0..secs(20 * 60) {
        h.step();
    }
    sound(&h.world, "after twenty minutes");
    let visitors: Vec<u32> = h.plans.iter().map(|p| p.id).collect();
    let levels: Vec<u16> = visitors.iter().map(|&id| h.world.chars[id as usize].level).collect();
    let played = visitors.iter().filter(|&&id| h.world.chars[id as usize].xp > 0 || h.world.chars[id as usize].level > 1).count();
    eprintln!("visitor levels after 20 min: {levels:?}");
    assert_eq!(played, visitors.len(), "every stand-in player earned experience: {levels:?}");
    assert!(levels.iter().all(|&l| l >= 3), "nobody is stuck below level 3 after twenty minutes: {levels:?}");
}

fn stock(w: &mut World, id: u32, k: usize, n: u32) {
    let given = w.chars[id as usize].give_stock(k, n);
    w.ledger.minted[k] += given as u64;
}

/// The live server's economy switches (`deploy/server.args`), as the server reads them.
fn live_args() -> Vec<String> {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../deploy/server.args")).expect("deploy/server.args");
    text.lines().map(str::trim).filter(|l| l.starts_with("--")).map(String::from).collect()
}

fn steps(w: &mut World, n: u32) {
    for _ in 0..n {
        w.step();
    }
}

fn pack_has(w: &World, id: u32, f: impl Fn(item::Item) -> bool) -> Option<usize> {
    w.chars[id as usize].pack.iter().position(|&g| g != 0 && item::item(g).is_some_and(&f))
}

/// The gatherer's and crafter's chain with the live server's rules, one step at a time,
/// audited after each.
#[test]
fn a_gatherer_crafter_lifecycle_never_strands_the_player() {
    let mut w = World::new(WorldConfig::for_seats(13, 16), content());
    w.econ_cfg = lw_kernel::progression::EconConfig::from_args(&live_args());
    let id = w.add_character(Kind::Visitor, 77, KNIGHT);
    w.set_online(id, true);
    w.chars[id as usize].soft = true;
    // Seasoned enough to stand at veins further out (combat is the bots' and the progression
    // test's part; this one is about the chain).
    w.grant_maturity(id, 20, 3);
    steps(&mut w, 2);
    sound(&w, "a new character");
    // Materials as kills drop them (herb and essence; kills drop no ore, GATH-010), through
    // the ledger.
    stock(&mut w, id, HERB, 40);
    stock(&mut w, id, ESSENCE, 400);
    // 1. The first pickaxe at the workbench.
    w.chars[id as usize].pos = ws::spot(&w.terrain, BENCH);
    w.command(id, Command::Workshop { op: ws::OP_TOOL, a: item::PICKAXE, b: 0 });
    w.step();
    assert!(pack_has(&w, id, |i| i.slot == item::TOOL).is_some(), "the first pickaxe is made from kill drops alone");
    sound(&w, "after the pickaxe");
    // 2. Out to the realm, to the nearest vein a copper pickaxe works.
    w.chars[id as usize].pos = w.terrain.portal();
    w.command(id, Command::EnterRealm);
    w.step();
    let at = w.chars[id as usize].pos;
    assert!(w.terrain.realm_of(at).is_some(), "the realm portal took the character in");
    // Mine the copper veins of rings 1-3 (where a fresh character can stand), nearest first,
    // until there is ore for a tier 0 weapon's ingots, and as far toward tier 1 as they go:
    // QA-03, a fresh realm's rings 1-3 hold too little copper for a tier 1 workbench piece.
    let (tx, ty) = (at.x.div_euclid(ONE), at.y.div_euclid(ONE));
    let mut veins: Vec<ga::Node> = (ty - 400..=ty + 400).flat_map(|y| (tx - 400..=tx + 400).map(move |x| (x, y))).filter_map(|(x, y)| ga::node_at(&w.terrain, x, y)).filter(|n| n.kind != ga::FISHING_SPOT && n.tool() == (item::PICKAXE, 0)).collect();
    let safe_ore: u32 = veins.iter().filter(|n| w.terrain.ring(n.pos()) <= 3).map(|n| w.node_left(n).1).sum();
    veins.sort_by_key(|n| (n.pos().dist2(at), n.x, n.y));
    assert!(!veins.is_empty(), "copper veins near the landing");
    let need = w.econ_cfg.bench(0).1.map_or(0, |(_, n)| n);
    let metal = w.econ_cfg.bench(0).1.map_or(0, |(m, _)| m);
    let need_t1 = w.econ_cfg.bench(1).1.map_or(0, |(_, n)| n);
    let (t0, mut workings, mut node_kind) = (w.tick, 0u32, 0u8);
    'mine: for node in &veins {
        w.chars[id as usize].pos = node.pos();
        loop {
            w.command(id, Command::Gather);
            for _ in 0..secs(120) {
                // The gatherer fights off what comes (a stand-in: kept at full health).
                let full = w.chars[id as usize].max_hp();
                w.chars[id as usize].hp = full;
                w.step();
                if w.gather_view(id).1.state != ga::WORKING {
                    break;
                }
            }
            if w.gather_view(id).1.state != ga::DONE {
                break;
            }
            (workings, node_kind) = (workings + 1, node.kind);
            if ws::smelt_most(&w.chars[id as usize].pack, metal) >= need_t1 {
                break 'mine;
            }
        }
        assert!(w.tick - t0 < secs(3600), "ore for {need} ingots within an hour of mining ({workings} workings so far)");
    }
    let mined_min = (w.tick - t0) as f64 / secs(60) as f64;
    let ore: u32 = w.chars[id as usize].pack.iter().filter(|&&g| item::item(g).is_some_and(|i| i.slot == item::RESOURCE)).map(|&g| item::stack_count(g)).sum();
    eprintln!("gatherer: {} copper veins within 400 tiles ({safe_ore} pieces in rings 1-3), {workings} workings, {mined_min:.1} min of mining, {ore} pieces, ingots for {} (tier 0 weapon {need}, tier 1 {need_t1}) of metal {metal} (node kind {node_kind})", veins.len(), ws::smelt_most(&w.chars[id as usize].pack, metal));
    assert!(ws::smelt_most(&w.chars[id as usize].pack, metal) >= need, "enough ore mined for a tier 0 weapon");
    let node = ga::Node { kind: metal, ..veins[0] };
    sound(&w, "after gathering");
    // 3. Home, the hideout's forge: smelt what was mined.
    w.chars[id as usize].pos = ws::spot(&w.terrain, FORGE);
    w.command(id, Command::Workshop { op: ws::OP_SMELT, a: node.kind, b: 255 });
    w.step();
    assert!(pack_has(&w, id, |i| i.slot == item::RESOURCE && i.name().contains("Ingot") || i.name().contains("Bar")).is_some(), "smelting turns ore into ingots");
    sound(&w, "after smelting");
    // 4. A tier 0 weapon at the workbench, then the forge raises a worn item's rarity.
    w.chars[id as usize].pos = ws::spot(&w.terrain, BENCH);
    let held = w.chars[id as usize].pack.iter().filter(|&&g| g != 0).count();
    w.command(id, Command::Workshop { op: ws::OP_CRAFT, a: item::WEAPON, b: 0 });
    w.step();
    assert!(w.chars[id as usize].pack.iter().filter(|&&g| g != 0).count() >= held && pack_has(&w, id, |i| i.slot == item::WEAPON).is_some(), "the workbench makes a tier 0 weapon");
    sound(&w, "after crafting");
    // The forge's first step takes iron ingots: smelt the iron ore mined on the way.
    w.chars[id as usize].pos = ws::spot(&w.terrain, FORGE);
    w.command(id, Command::Workshop { op: ws::OP_SMELT, a: 1, b: 255 });
    w.step();
    sound(&w, "after smelting iron");
    w.chars[id as usize].pos = ws::anvil(&w.terrain);
    let worn = w.chars[id as usize].equip[2];
    w.command(id, Command::Workshop { op: ws::OP_FORGE, a: 2, b: 0 });
    w.step();
    assert_ne!(w.chars[id as usize].equip[2], worn, "the forge raised the armour's rarity");
    sound(&w, "after the forge");
    // 5. Scrap the crafted weapon from the pack.
    if let Some(k) = pack_has(&w, id, |i| i.slot == item::WEAPON) {
        w.command(id, Command::Workshop { op: ws::OP_SCRAP, a: k as u8, b: 0 });
        w.step();
        assert_eq!(w.chars[id as usize].pack[k], 0, "scrapping takes the piece");
        sound(&w, "after scrapping");
    }
    // 6. The bank: in and out again.
    let spare = item::weapon(KNIGHT, 0);
    w.admin_give(id, item::def_id(spare), 1).unwrap();
    let k = pack_has(&w, id, |i| i.slot == item::WEAPON).expect("a spare weapon");
    let g = w.chars[id as usize].pack[k];
    w.chars[id as usize].pos = w.terrain.chest(0);
    w.command(id, Command::Vault { slot: town::BANK_FREE, pack: k as u8, into_bank: true });
    w.step();
    assert_eq!(w.chars[id as usize].pack[k], 0, "into the bank");
    sound(&w, "after banking");
    w.command(id, Command::Vault { slot: 0, pack: 255, into_bank: false });
    w.step();
    let k = w.chars[id as usize].pack.iter().position(|&h| h == g).expect("back out of the bank");
    sound(&w, "after taking it out");
    // 7. The Market in Pocket Dim: list it, abort, collect it back.
    w.command(id, Command::Recall);
    w.step();
    w.chars[id as usize].pos = town::station_at(w.town, town::EXCHANGE);
    w.command(id, Command::Offer { slot: 0, code: g, buy: false, qty: 1, price: 5_000 });
    w.step();
    assert_eq!(w.chars[id as usize].pack[k], 0, "listed: the piece is held by the Market");
    w.command(id, Command::AbortOffer { slot: 0 });
    w.step();
    w.command(id, Command::Collect { slot: 0 });
    w.step();
    assert!(w.chars[id as usize].pack.contains(&g), "aborted and collected: the piece is back");
    sound(&w, "after the Market");
}

/// Death and recovery in both modes, then back out to play: nothing leaks, nothing sticks.
#[test]
fn death_and_recovery_leave_a_sound_ledger_and_a_playable_character() {
    for soft in [true, false] {
        let mut w = World::new(WorldConfig::for_seats(17, 16), content());
        let id = w.add_character(Kind::Visitor, 91, ARCHER);
        w.set_online(id, true);
        w.chars[id as usize].soft = soft;
        w.grant_maturity(id, 10, 2);
        w.admin_give(id, item::def_id(item::armor(ARCHER, 1)), 1).unwrap();
        w.chars[id as usize].pos = w.terrain.portal();
        w.command(id, Command::EnterRealm);
        steps(&mut w, 70);
        let (level, worn) = (w.chars[id as usize].level, w.chars[id as usize].equip);
        sound(&w, "before dying");
        w.wound(id, 1_000_000);
        w.step();
        assert!(!w.chars[id as usize].alive(), "soft {soft}: dead");
        sound(&w, "at death");
        for _ in 0..secs(30) {
            w.step();
            if w.chars[id as usize].alive() {
                break;
            }
        }
        let c = &w.chars[id as usize];
        assert!(c.alive(), "soft {soft}: back up within 30 s");
        if soft {
            assert_eq!((c.level, c.equip), (level, worn), "softcore keeps level and the four worn items");
        } else {
            assert_eq!(c.level, 1, "permadeath starts again at level 1");
        }
        sound(&w, "after coming back");
        // And it can go out to play again.
        w.chars[id as usize].pos = w.terrain.portal();
        w.command(id, Command::EnterRealm);
        w.step();
        assert!(w.terrain.realm_of(w.chars[id as usize].pos).is_some(), "soft {soft}: out in a realm again after the death");
        sound(&w, "playing again");
    }
}

/// QA-01 repro (2026-12-19): with the default rules (no `deploy/server.args` switches, as
/// tests, local servers and the QA bots' default server run) the first pickaxe costs 5 herb
/// and 5 Iron Ore (`workshop::tool_cost`), kills drop no ore (`loot::RINGS`, GATH-010) and the
/// shop sells no tools, so a new account can never make its first pickaxe and never mine.
/// Live is not affected: `--recipe-candidate` makes it 20 herb (`progression::tool_cost`).
/// Ignored until the economy owner settles the default; run it to check a fix.
#[test]
#[ignore = "QA-01: default rules deadlock the first pickaxe"]
fn first_pickaxe_from_kill_drops_alone_under_default_rules() {
    let mut w = World::new(WorldConfig::for_seats(13, 16), content());
    let id = w.add_character(Kind::Visitor, 78, KNIGHT);
    w.set_online(id, true);
    // Every kill material ring 1-20 can drop, plenty of it.
    let ore_drops = lw_kernel::loot::RINGS.iter().any(|r| r.ore_pct > 0);
    stock(&mut w, id, HERB, 40);
    stock(&mut w, id, ESSENCE, 40);
    w.chars[id as usize].pos = ws::spot(&w.terrain, BENCH);
    w.command(id, Command::Workshop { op: ws::OP_TOOL, a: item::PICKAXE, b: 0 });
    w.step();
    assert!(ore_drops || pack_has(&w, id, |i| i.slot == item::TOOL).is_some(), "no ore from kills, so the first pickaxe must not need ore");
}
