//! ECON-BASE (Austin's day-zero economy directives, 2026-12-18): what each activity really drops,
//! killed in a real `World` with the live server's economy flags (`deploy/server.args`), one
//! unit (a kill or a whole clear) at a time. `tools/valuation/baseline.py` prices the units under
//! the live guides and the baseline candidate and draws hours of play from them (median, mean,
//! p90, p99 by danger and activity).
//!
//! ```text
//! LOTL_OUT=/tmp/units.tsv cargo test --release -p lw-kernel --test day_zero_loot -- --ignored --nocapture
//! ```
//!
//! Every row: activity, danger, unit number, thing key, rarity (0-4, gear only), what it is
//! (`category`), tier label, quantity, the live guide price of one (`pricing::initial_guide`).
//! Kills are made the way `drop-calc`'s exact tests make them (one killing blow from the looter
//! standing beside it), so loot is the game's own roll, multipliers and personal bags included.

use lw_kernel::config::WorldConfig;
use lw_kernel::fx::{tiles, V2};
use lw_kernel::item::{self, Gear};
use lw_kernel::world::{Kind, World};
use std::fmt::Write as _;
use std::sync::Arc;

fn live_args() -> Vec<String> {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../deploy/server.args")).expect("deploy/server.args");
    let mut v: Vec<String> = text.lines().map(str::trim).filter(|l| l.starts_with("--")).map(String::from).collect();
    // Candidates on top of live, e.g. LOTL_EXTRA="--fewer-drops".
    v.extend(std::env::var("LOTL_EXTRA").unwrap_or_default().split_whitespace().map(String::from));
    v
}

/// The server's `egg_config` (crates/server/src/main.rs; the kernel has no copy): the same
/// flags read the same way, so eggs roll as live does.
fn egg_config(args: &[String]) -> lw_kernel::pet::EggConfig {
    use lw_kernel::pet;
    let rarity = |v: &str| v.parse::<u8>().ok().filter(|&n| (n as usize) < pet::RARITIES).or_else(|| pet::RARITY_NAMES.iter().position(|n| n.eq_ignore_ascii_case(v)).map(|n| n as u8)).expect("a rarity");
    let mut cfg = pet::EGG_LIVE;
    for a in args {
        if a == "--egg-formula-c" {
            cfg.formula = pet::EggFormula::C;
        } else if a == "--egg-formula-d" {
            cfg.formula = pet::EggFormula::D;
        } else if let Some(v) = a.strip_prefix("--egg-incubator-top=") {
            cfg.incubator_top = rarity(v);
        } else if let Some(v) = a.strip_prefix("--egg-guaranteed-top=") {
            cfg.guaranteed_top = rarity(v);
        } else if let Some(v) = a.strip_prefix("--egg-hatch-up=") {
            cfg.hatch_up = pet::HATCH_UPS.iter().find(|(n, _)| *n == v).map(|(_, h)| *h).expect("live, no-divine or off");
        }
    }
    cfg
}

fn world(seed: u64, class: u8, soft: bool) -> (World, u32) {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(seed, 16), content);
    w.econ_cfg = lw_kernel::progression::EconConfig::from_args(&live_args());
    w.egg_cfg = egg_config(&live_args());
    let id = w.add_character(Kind::Visitor, 21, class);
    w.grant_maturity(id, 20, 10);
    w.chars[id as usize].soft = soft;
    w.set_online(id, true);
    (w, id)
}

/// What a thing is, for the baseline: gear by rarity class, the rest by slot.
fn category(g: Gear) -> &'static str {
    if item::coins_of(g).is_some() {
        return "coins";
    }
    if item::material_of(g).is_some() {
        return "material";
    }
    let Some(it) = item::item(g) else { return "other" };
    if it.egg_rarity().is_some() {
        return "egg";
    }
    if it.slot <= item::RING {
        if it.untiered() {
            return "untiered";
        }
        if lw_kernel::set::of(item::def_id(g)).is_some() {
            return "set";
        }
        return "gear";
    }
    match it.slot {
        item::POTION => "potion",
        item::ELIXIR => "elixir",
        item::KEY => "key",
        item::PLAN => "plan",
        item::RESOURCE => "resource",
        item::FOOD => "food",
        item::TOKEN => "token",
        item::TOOL => "tool",
        _ => "other",
    }
}

/// The thing's key: a design's registry key, else its name.
fn thing_key(g: Gear) -> String {
    if let Some(k) = item::material_of(g) {
        return format!("material-{k}");
    }
    let Some(it) = item::item(g) else { return format!("code-{g:x}") };
    // Every dungeon's key is named "Key": those go by their registry key (`key-<dungeon>`).
    if it.slot <= item::RING && it.egg_rarity().is_none() || it.slot == item::KEY {
        return item::def_key(item::def_id(g)).unwrap_or_else(|| it.name());
    }
    it.name()
}

/// Take everything out of the world's loot bags as rows of `act`, `danger`, `unit`.
fn harvest(w: &mut World, out: &mut String, act: &str, danger: u8, unit: u32) {
    let dungeons = w.content.dungeons.clone();
    for b in std::mem::take(&mut w.bags) {
        for &g in b.items.iter().filter(|&&g| g != 0) {
            let (qty, each) = match (item::coins_of(g), item::material_of(g)) {
                (Some(n), _) => (n, 1),
                (None, Some(_)) => (item::stack_count(g) as i64, lw_kernel::pricing::initial_guide(lw_kernel::town::listing(g), &dungeons)),
                // Eggs by the Market's egg book; gear as listed (enchantments stripped, rarity kept).
                _ => match item::item(g).and_then(|it| it.egg_rarity()) {
                    Some(r) => (1, lw_kernel::pricing::initial_guide(lw_kernel::town::egg_code(r), &dungeons)),
                    None => (item::stack_count(g).max(1) as i64, lw_kernel::pricing::initial_guide(lw_kernel::town::listing(g), &dungeons)),
                },
            };
            let it = item::item(g);
            let (rarity, tier) = it.map_or((0, String::new()), |it| if it.slot <= item::RING && it.egg_rarity().is_none() { (it.mods.rarity, it.tier_label()) } else { (0, String::new()) });
            let rarity = if let Some(r) = it.and_then(|it| it.egg_rarity()) { r } else { rarity };
            let _ = writeln!(out, "{act}\t{danger}\t{unit}\t{}\t{rarity}\t{}\t{tier}\t{qty}\t{each}", thing_key(g), category(g));
        }
    }
}

fn kill(w: &mut World, m: u32, who: u32) {
    let pos = w.monsters[m as usize].pos;
    w.chars[who as usize].pos = V2::new(pos.x + tiles(1), pos.y);
    w.chars[who as usize].hp = w.chars[who as usize].max_hp();
    let mm = &mut w.monsters[m as usize];
    mm.stun_until = u32::MAX;
    (mm.hp, mm.shield) = (1, 0);
    mm.status = [0; 36];
    w.strike(m, who, i32::MAX / 4);
}

/// Looters rotate through every playable class (a looter's own class is favoured in drops).
const CLASSES: [u8; 20] = lw_kernel::class::PLAYABLE;

fn n_env(k: &str, d: u32) -> u32 {
    std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d)
}

#[test]
#[ignore]
fn day_zero_units() {
    let path = std::env::var("LOTL_OUT").unwrap_or_else(|_| "/tmp/day_zero_units.tsv".into());
    let soft = std::env::var("LOTL_SOFT").is_ok();
    let trash = n_env("LOTL_TRASH", 4000);
    let elites = n_env("LOTL_ELITES", 300);
    let clears = n_env("LOTL_CLEARS", 40);
    let events = n_env("LOTL_EVENTS", 400);
    // `LOTL_ONLY="convergence hollow-prison"`: only those dungeons (no realm, Abyss or events),
    // for long runs of one dungeon's jackpots.
    let only: Vec<String> = std::env::var("LOTL_ONLY").unwrap_or_default().split_whitespace().map(String::from).collect();
    let (trash, elites, events) = if only.is_empty() { (trash, elites, events) } else { (0, 0, 0) };
    let mut out = String::from("activity\tdanger\tunit\tkey\trarity\tcategory\ttier\tqty\tlive_each\n");

    // Realm: each ring's ordinary kinds (and the regions' roamers), then its lair elites.
    for ring in (1..=lw_kernel::config::MAX_TIER).filter(|_| only.is_empty()) {
        let class = CLASSES[ring as usize % CLASSES.len()];
        let (mut w, id) = world(0xD20 + ring as u64, class, soft);
        let at = V2::new(w.terrain.realm().x - tiles(8), w.terrain.realm().y);
        let c = w.content.clone();
        let mut kinds: Vec<u16> = c.tiers.get(ring as usize - 1).map_or(Vec::new(), |t| t.to_vec());
        for r in &c.regions {
            kinds.extend(r.enemies.iter().copied());
        }
        kinds.retain(|&k| !c.monster(k).boss);
        kinds.dedup();
        for n in 0..trash {
            w.chars[id as usize].class = CLASSES[n as usize % CLASSES.len()];
            let m = w.spawn_monster(kinds[n as usize % kinds.len()], ring, V2::new(at.x + tiles(1), at.y));
            kill(&mut w, m, id);
            harvest(&mut w, &mut out, "realm", ring, n);
        }
        let bosses: Vec<u16> = c.lairs.iter().copied().chain(c.regions.iter().flat_map(|r| r.boss.iter().copied())).collect();
        for n in 0..if bosses.is_empty() { 0 } else { elites } {
            w.chars[id as usize].class = CLASSES[n as usize % CLASSES.len()];
            let m = w.spawn_monster(bosses[n as usize % bosses.len()], ring, V2::new(at.x + tiles(1), at.y));
            kill(&mut w, m, id);
            harvest(&mut w, &mut out, "elite", ring, n);
        }
        eprintln!("ring {ring}: done");
    }

    // Dungeons: whole clears of fresh instances (every monster in the pocket, the boss last).
    let content = Arc::new(lw_kernel::content::Content::shipped());
    for (d, dd) in content.dungeons.iter().enumerate().filter(|(_, dd)| !dd.legendary && !dd.event && (only.is_empty() || only.contains(&dd.id))) {
        let danger = dd.danger.max(dd.tier);
        let (mut w, id) = world(0xC1EA + d as u64, CLASSES[d % CLASSES.len()], soft);
        let at = V2::new(w.terrain.realm().x, w.terrain.realm().y);
        let mut done = 0;
        for n in 0..clears {
            w.chars[id as usize].class = CLASSES[n as usize % CLASSES.len()];
            if !w.open_instance(d as u8, at, 600, 0) {
                break;
            }
            let pocket = w.portals.last().map(|p| p.pocket).unwrap();
            let mut ms: Vec<u32> = (0..w.monsters.len() as u32).filter(|&m| w.monsters[m as usize].pocket == pocket && w.monsters[m as usize].hp > 0 && w.monsters[m as usize].respawn_at == 0).collect();
            ms.sort_by_key(|&m| (w.monsters[m as usize].kind == dd.boss, m));
            for m in ms {
                if w.monsters[m as usize].hp > 0 {
                    kill(&mut w, m, id);
                }
            }
            harvest(&mut w, &mut out, &format!("dungeon:{}", dd.id), danger, n);
            done += 1;
            // Close it, so the pocket is free for the next clear.
            for inst in w.instances.iter_mut().filter(|i| i.open && i.dungeon == d as u8) {
                inst.close_at = 0;
            }
            w.chars[id as usize].pos = at;
            for _ in 0..3 {
                w.step();
            }
            w.bags.clear();
        }
        eprintln!("dungeon {} (danger {danger}): {done} clears", dd.id);
    }

    // The Abyss: a realm collapses with the looter in it; every stage cleared, the throne last.
    for n in 0..if only.is_empty() { n_env("LOTL_ABYSS", 40) } else { 0 } {
        let (mut w, id) = world(0xAB55 + n as u64, CLASSES[n as usize % CLASSES.len()], soft);
        w.sites.clear();
        let realm_at = w.terrain.realm();
        w.chars[id as usize].pos = realm_at;
        let k = w.terrain.realm_of(realm_at).expect("a realm");
        w.close_realm(k);
        let Some(slot) = w.terrain.pocket_at(w.chars[id as usize].pos) else { continue };
        let inst = w.instances[slot];
        let ms: Vec<u32> = (inst.first..inst.first + inst.count).collect();
        // Ordinary monsters first, then bosses in pocket order (gate, halls, throne).
        for pass in 0..2 {
            for &m in &ms {
                let mm = w.monsters[m as usize];
                if mm.hp <= 0 || mm.respawn_at != 0 || w.content.monster(mm.kind).boss_loot != (pass == 1) {
                    continue;
                }
                kill(&mut w, m, id);
            }
        }
        harvest(&mut w, &mut out, "abyss", 20, n);
    }

    // World event bosses (and their own dungeon is not counted here).
    {
        let (mut w, id) = world(0xE7E7, lw_kernel::class::KNIGHT, soft);
        let at = V2::new(w.terrain.realm().x - tiles(8), w.terrain.realm().y);
        for n in 0..events {
            w.chars[id as usize].class = CLASSES[n as usize % CLASSES.len()];
            w.chars[id as usize].pos = at;
            w.event.active = false;
            if !w.start_event() {
                break;
            }
            let Some(m) = w.event.idx else { break };
            kill(&mut w, m, id);
            harvest(&mut w, &mut out, "event", 6, n);
            w.tick += 1;
        }
    }

    std::fs::write(&path, out).unwrap();
    eprintln!("wrote {path}");
}

/// Every thing the Market can list (`town::catalogue`), gear at each rarity: key, rarity,
/// category, tier, slot, classes that can wear it, the live guide of one. The baseline registry
/// (`tools/valuation/baseline.py`) prices exactly these rows.
///
/// ```text
/// LOTL_OUT=/tmp/catalogue.tsv cargo test --release -p lw-kernel --test day_zero_loot day_zero_catalogue -- --ignored
/// ```
#[test]
#[ignore]
fn day_zero_catalogue() {
    let path = std::env::var("LOTL_OUT").unwrap_or_else(|_| "/tmp/day_zero_catalogue.tsv".into());
    let content = lw_kernel::content::Content::shipped();
    let dungeons = &content.dungeons;
    let mut out = String::from("key\trarity\tcategory\ttier\tslot\tclasses\tdef\tname\tlive_each\tcode\tbase\n");
    let mut seen = std::collections::BTreeSet::new();
    // The Market's catalogue, then every other tradeable item it leaves out (potions,
    // tinctures, catalysts, pet items: they list as themselves).
    let mut codes = lw_kernel::town::catalogue();
    let more: Vec<u64> = item::other_items().into_iter().filter(|&c| lw_kernel::town::tradeable(c) && !codes.contains(&c)).collect();
    codes.extend(more);
    // Weapon variants (`item::WEAPON_VARIANTS`): another gun of the same family and tier, same
    // stats, own name and picture, with its own book in the catalogue (REV-103). `base` names
    // the standard gun, whose price they take.
    let variants: Vec<(u64, u64)> = item::WEAPON_VARIANTS
        .iter()
        .flat_map(|&(f, t, _, _)| item::variants_at(f, t).map(move |v| (f, t, v)))
        .map(|(f, t, v)| {
            let base = item::weapon_in(f, t);
            let m = item::Mods { variant: v, ..item::Mods::unpack(base) };
            (base | m.pack(), base)
        })
        .collect();
    for code in codes {
        let base_key = variants.iter().find(|&&(g, _)| g == code).map(|&(_, b)| thing_key(b)).unwrap_or_default();
        let stack = code & lw_kernel::town::STACKABLE != 0;
        if stack || lw_kernel::town::egg_of(code).is_some() {
            let (key, cat, rarity) = match lw_kernel::town::egg_of(code) {
                Some(r) => (item::item(item::egg_item(r)).map_or(String::new(), |it| it.name()), "egg", r),
                None => (format!("material-{}", code & !lw_kernel::town::STACKABLE), "material", 0),
            };
            let name = if cat == "material" { lw_kernel::town::STACK_NAMES.get((code & !lw_kernel::town::STACKABLE) as usize).copied().unwrap_or("").to_string() } else { key.clone() };
            if seen.insert((key.clone(), rarity)) {
                let _ = writeln!(out, "{key}\t{rarity}\t{cat}\t\t\t0\t\t{name}\t{}\t{code:x}\t", lw_kernel::pricing::initial_guide(code, dungeons));
            }
            continue;
        }
        let Some(it) = item::item(code) else { continue };
        let gear = it.slot <= item::RING && it.egg_rarity().is_none();
        for r in 0..if gear { 5u8 } else { 1 } {
            let g = if gear { code & !lw_kernel::town::RARITY_BITS | ((r as u64 & 3) << 8) | ((r as u64 >> 2) << 32) } else { code };
            let key = thing_key(g);
            if !seen.insert((key.clone(), r)) {
                continue;
            }
            let it = item::item(g).unwrap();
            let slot = ["weapon", "ability", "armor", "ring"].get(it.slot as usize).copied().unwrap_or("other");
            let (tier, classes, def) = if gear { (it.tier_label(), it.wearers().len(), item::def_id(g).to_string()) } else { (String::new(), 0, String::new()) };
            // The code the Market keeps the guide under (`World::guide_of`): keys as they are,
            // everything else as listed (enchantments stripped).
            let mcode = if it.slot == item::KEY { g } else { lw_kernel::town::listing(g) };
            let live = lw_kernel::pricing::initial_guide(mcode, dungeons);
            let _ = writeln!(out, "{key}\t{r}\t{}\t{tier}\t{slot}\t{classes}\t{def}\t{}\t{live}\t{mcode:x}\t{base_key}", category(g), it.name());
        }
    }
    std::fs::write(&path, out).unwrap();
    eprintln!("wrote {path}");
}
