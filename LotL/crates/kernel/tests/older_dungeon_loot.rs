//! PC-02 and PC-04 (Austin, 2026-12-17 18:00 UTC §2 and §4): the candidate `--older-dungeon-loot`,
//! off by default. The seven rebuilt older dungeons get rows of their own (`older_loot`: a forge
//! plan each, and Wolf Den an early home of the Wild Hunt armour), the plans' blueprints exist
//! only under the flag, and the Abyss's two stage bosses give each looter one piece that is never
//! Legendary or Divine, so the throne stays the prize. Numbers and reasons:
//! docs/older-dungeon-rewards-2026-12-17.md (tables from tools/valuation/older_dungeons.py).
//! The real collapse-and-clear check is in `abyss_finale.rs`
//! (`stage_rewards_leave_the_real_finale_alone`).

use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::item;
use lw_kernel::progression::*;
use lw_kernel::rng::mix;
use lw_kernel::world::{Kind, World, LOOT_SRC_FINAL, LOOT_SRC_TABLE};
use std::sync::Arc;

const OLDER: [&str; 7] = ["wolf-den", "goblin-warren", "orc-stronghold", "renegade-keep", "demon-pit", "overgrown-crypt", "riftbloom-hollow"];

fn is_plan(def: item::DefId) -> bool {
    item::item(item::def_gear(def)).is_some_and(|it| it.slot == item::PLAN)
}

#[test]
fn the_flag_is_off_live_and_parses() {
    assert!(EconConfig::FLAGS.contains(&"--older-dungeon-loot"));
    assert!(!EconConfig::LIVE.older_dungeon_loot && !EconConfig::B_ALL.older_dungeon_loot);
    let on = EconConfig::from_args(&["--older-dungeon-loot".into()]);
    assert!(on.older_dungeon_loot && !on.is_live() && on.describe().contains("older dungeon loot"));
    // Nothing else moves with it, the finale least of all.
    assert_eq!(EconConfig { older_dungeon_loot: false, ..on }, EconConfig::LIVE);
    // The client learns it from the craft byte (bit 7), so its Plans tab lists the blueprints.
    assert_eq!(on.craft_bits(), 128);
    assert!(EconConfig::from_craft_bits(on.craft_bits()).older_dungeon_loot);
    assert!(!EconConfig::from_craft_bits(127).older_dungeon_loot);
}

/// The shipped rows: each of the seven has one forge plan, for a piece that drops in that same
/// dungeon, on a blueprint that only its plan teaches and only the flag brings into the game.
/// Nothing is added anywhere else, and nothing can come out Legendary or Divine.
#[test]
fn the_rows_parse_and_every_older_dungeon_has_its_plan() {
    let c = Content::shipped();
    let first = c.blueprints.iter().position(|b| b.candidate).expect("candidate blueprints");
    assert_eq!((first, c.blueprints.len() - first), (28, 7), "seven rows appended after the live 28");
    assert!(c.blueprints[first..].iter().all(|b| b.candidate && b.plan_only()), "appended, plan only");
    let mut plans = Vec::new();
    for d in &c.dungeons {
        if !OLDER.contains(&d.id.as_str()) {
            assert!(d.older_loot.is_empty(), "{} has no candidate rows (the Abyss's stages give a piece, not rows)", d.id);
            continue;
        }
        let own: Vec<_> = d.older_loot.iter().filter(|l| is_plan(l.def)).collect();
        assert_eq!(own.len(), 1, "{}: one forge plan", d.id);
        let row = item::item(item::def_gear(own[0].def)).unwrap().kind as usize;
        let bp = &c.blueprints[row];
        assert!(bp.candidate && own[0].from == d.boss && own[0].per_1000 <= 4, "{}: the plan is its boss's, no likelier than any live plan", d.id);
        assert!(d.loot.iter().chain(&d.older_loot).any(|l| l.def == bp.def), "{}: the plan makes a piece that drops here", d.id);
        plans.push(row);
        for l in &d.older_loot {
            assert!(l.pool.is_none() && l.homes_per_1000.is_none() && l.per_1000 > 0);
            // Under the live loot configuration every row gives the plain copy: no rarity roll.
            assert!(matches!(lw_kernel::loot::LIVE.row_finish(d, l, None, l.def), lw_kernel::loot::Finish::Plain | lw_kernel::loot::Finish::Auto));
            // An Untiered row here is a second, slower home: the piece's first home pays better.
            if item::item(item::def_gear(l.def)).is_some_and(|it| it.untiered()) {
                let home = c.dungeons.iter().flat_map(|o| o.loot.iter()).filter(|o| o.def == l.def).filter_map(|o| o.homes_per_1000).max();
                assert!(home.is_some_and(|h| h > l.per_1000), "{}: {:?} is likelier at its first home", d.id, item::def_key(l.def));
            }
        }
    }
    plans.sort_unstable();
    assert_eq!(plans, (28..35).collect::<Vec<_>>(), "each candidate blueprint has its one source");
    // A pack saved by a tool keeps the rows and the marks.
    let back = Content::parse(&c.to_files()).expect("parses");
    for (a, b) in c.dungeons.iter().zip(&back.dungeons) {
        assert_eq!((&a.loot, &a.older_loot), (&b.loot, &b.older_loot), "{}", a.id);
    }
    assert_eq!(c.blueprints, back.blueprints);
}

/// With the flag off a candidate's blueprint is not in the game: it cannot be forged even with
/// its plan in hand, and scrapping its piece gives what it gave before the row existed.
#[test]
fn candidate_blueprints_exist_only_with_the_flag() {
    use lw_kernel::workshop as ws;
    use lw_kernel::world::Command;
    let content = Arc::new(Content::shipped());
    let n = content.blueprints.iter().position(|b| b.candidate).unwrap() as u8;
    let bp = content.blueprints[n as usize].clone();
    let (made, ingot, part) = (item::def_gear(bp.def), item::base(item::ingot(bp.metal, 1)), item::def_gear(bp.component.unwrap()));
    // Scrap (live since REV-007): the piece's recipe is its blueprint only under the flag.
    let live = EconConfig::B_ALL;
    let on = EconConfig { older_dungeon_loot: true, ..live };
    assert!(!live.blueprint_on(&bp) && on.blueprint_on(&bp) && live.blueprint_on(&content.blueprints[0]));
    assert_eq!(live.scrap_back(made, &content.blueprints), live.scrap_back(made, &content.blueprints[..28]), "scrap as before the rows");
    assert_eq!(on.recipe_of(made, &content.blueprints).unwrap().1.map(|b| b.0), Some(bp.metal), "under the flag, its blueprint");
    let forge = |flag: bool| {
        let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
        w.econ_cfg.older_dungeon_loot = flag;
        let id = w.add_character(Kind::Visitor, 21, lw_kernel::class::KNIGHT);
        w.set_online(id, true);
        w.chars[id as usize].pos = ws::anvil(&w.terrain);
        let mut shop = w.workshop(id);
        shop.tiers[ws::FORGE as usize] = bp.tier;
        w.restore_workshop(id, shop, 0);
        let given = w.chars[id as usize].give_stock(ESSENCE, bp.essence as u32);
        w.ledger.minted[ESSENCE] += given as u64;
        let c = &mut w.chars[id as usize];
        item::stack_id_into(&mut c.pack, ingot, bp.ingots as u32);
        c.pack[7] = part;
        // Its plan, read: the account knows the blueprint (`kills` 0: no other way).
        c.pack[8] = item::plan(n).unwrap();
        w.command(id, Command::UseItem { slot: 8 });
        w.step();
        w.command(id, Command::Workshop { op: ws::OP_BLUEPRINT, a: n, b: 0 });
        w.step();
        w.chars[id as usize].pack.iter().any(|&g| g == made)
    };
    assert!(!forge(false), "off: not forged, plan or no plan");
    assert!(forge(true), "on: forged from its plan");
}

/// One boss kill in `dungeon` by a lone visitor: everything the kill logged, as (source, item).
fn boss_kill(content: &Arc<Content>, dungeon: &str, seed: u64, on: bool) -> Vec<(u8, item::Gear)> {
    let kind = (0..content.dungeons.len() as u8).find(|&d| content.dungeon(d).id == dungeon).unwrap();
    let mut w = World::new(WorldConfig { seed, seats: 0, side_tiles: 160, camps: 0 }, content.clone());
    w.econ_cfg.older_dungeon_loot = on;
    assert!(w.open_instance(kind, w.terrain.realm(), 600, 0), "{dungeon} opens");
    let inst = w.instances.iter().find(|i| i.open && i.dungeon == kind).copied().unwrap();
    let boss = inst.first + inst.count - 1;
    let id = w.add_character(Kind::Visitor, 1, lw_kernel::class::KNIGHT);
    w.set_online(id, true);
    w.chars[id as usize].pos = w.monsters[boss as usize].pos;
    // The dungeon's objective devices (DUNG-007) taken away so the blow lands.
    let c = w.content.clone();
    w.devices.iter_mut().filter(|d| d.foe == boss && c.device(d.kind).objective > 0).for_each(|d| d.live = false);
    for _ in 0..secs(1) {
        w.step();
    }
    w.loot_log = Some(Vec::new());
    w.strike(boss, id, 2_000_000_000);
    w.step();
    w.step();
    w.audit().expect("ledger");
    w.loot_log.take().unwrap().into_iter().map(|e| (e.0, e.4)).collect()
}

/// The rows roll only with the flag. Odds turned to certain in a copy of the pack: with the flag
/// off a clear leaves exactly what it leaves today; with it on, that and one plain copy of each
/// of the dungeon's candidate rows.
#[test]
fn the_rows_roll_only_with_the_flag() {
    let mut c = Content::shipped();
    for d in c.dungeons.iter_mut() {
        d.older_loot.iter_mut().for_each(|l| l.per_1000 = 1000);
    }
    let content = Arc::new(c);
    for id in OLDER {
        let d = content.dungeons.iter().find(|d| d.id == id).unwrap();
        let rows: Vec<item::Gear> = d.older_loot.iter().map(|l| item::def_gear(l.def)).collect();
        let off = boss_kill(&content, id, 7100, false);
        let on = boss_kill(&content, id, 7100, true);
        assert!(off.iter().all(|e| !rows.contains(&e.1)), "{id}: none of the rows with the flag off");
        let extra: Vec<item::Gear> = on.iter().filter(|e| e.0 == LOOT_SRC_TABLE && rows.contains(&e.1)).map(|e| e.1).collect();
        assert_eq!(extra, rows, "{id}: each row once, the plain copy");
        let rest: Vec<_> = on.iter().copied().filter(|e| !(e.0 == LOOT_SRC_TABLE && rows.contains(&e.1))).collect();
        assert_eq!(rest, off, "{id}: everything else the kill gave is the same");
    }
}

/// A lone visitor dragged into the Abyss strikes down a stage boss, then the next, then the
/// throne: what each kill logged. `halls_row` is a row put on the Halls of Cinder for the test.
fn abyss_kills(content: &Arc<Content>, on: bool) -> [Vec<(u8, item::Gear)>; 3] {
    let mut w = World::new(WorldConfig { seed: 0xAB55, seats: 0, side_tiles: 160, camps: 0 }, content.clone());
    w.econ_cfg = EconConfig { finale: true, older_dungeon_loot: on, ..EconConfig::LIVE };
    let id = w.add_character(Kind::Visitor, 20, lw_kernel::class::KNIGHT);
    w.set_online(id, true);
    let realm_at = w.terrain.realm();
    w.chars[id as usize].pos = realm_at;
    w.close_realm(w.terrain.realm_of(realm_at).expect("a realm"));
    let slot = w.terrain.pocket_at(w.chars[id as usize].pos).expect("dragged into the Abyss");
    let inst = w.instances[slot];
    let mut out = [Vec::new(), Vec::new(), Vec::new()];
    for (n, stage) in ["abyss-gate", "abyss-halls", "abyss-throne"].into_iter().enumerate() {
        let kind = content.dungeons.iter().find(|d| d.id == stage).unwrap().boss;
        let boss = (inst.first..inst.first + inst.count).find(|&m| w.monsters[m as usize].kind == kind).expect("the stage's boss");
        w.chars[id as usize].pos = w.monsters[boss as usize].pos;
        let c = &mut w.chars[id as usize];
        c.hp = c.max_hp();
        w.loot_log = Some(Vec::new());
        w.strike(boss, id, 2_000_000_000);
        w.step();
        out[n] = w.loot_log.take().unwrap().into_iter().map(|e| (e.0, e.4)).collect();
    }
    w.audit().expect("ledger");
    out
}

/// The Abyss's stages: with the flag, each stage boss leaves its looter one piece on the
/// stage's row (never Legendary or Divine) and the rows of its own stage; the throne leaves
/// exactly what it leaves without the flag, whatever rows anyone writes on it.
#[test]
fn abyss_stage_bosses_pay_and_the_throne_is_untouched() {
    let mut c = Content::shipped();
    let marker = c.items.by_key("food-abyssal-fish-fillet").expect("a marker item").def;
    for stage in ["abyss-halls", "abyss-throne"] {
        let d = c.dungeons.iter_mut().find(|d| d.id == stage).unwrap();
        d.older_loot.push(lw_kernel::dungeon::Loot { from: d.boss, def: marker, per_1000: 1000, finish: Default::default(), pool: None, homes_per_1000: None });
    }
    let content = Arc::new(c);
    let off = abyss_kills(&content, false);
    let on = abyss_kills(&content, true);
    let table = |v: &[(u8, item::Gear)]| v.iter().filter(|e| e.0 == LOOT_SRC_TABLE).map(|e| e.1).collect::<Vec<_>>();
    assert!(off.iter().all(|v| table(v).is_empty()), "off: no stage reward, no row");
    for (n, rows) in [0usize, 1].into_iter().zip([0usize, 1]) {
        let t = table(&on[n]);
        assert_eq!(t.len(), 1 + rows, "stage {n}: its piece{}", if rows > 0 { " and its own row" } else { "" });
        assert_eq!(t.iter().filter(|&&g| item::def_id(g) == marker).count(), rows, "a row rolls for its own stage's boss only");
        let it = item::item(*t.last().unwrap()).unwrap();
        assert!(it.slot <= item::RING && !it.untiered() && (1..=2).contains(&it.mods.rarity), "stage {n}: {}", it.name());
        let rest: Vec<_> = on[n].iter().copied().filter(|e| e.0 != LOOT_SRC_TABLE).collect();
        assert_eq!(rest, off[n], "stage {n}: the boss's ordinary loot is the same");
    }
    assert_eq!(on[2], off[2], "the throne: the same reward, and no row of its own");
    assert_eq!(on[2].iter().filter(|e| e.0 == LOOT_SRC_FINAL).count(), 3);
}

/// Seconds a stage takes, measured through the game (`abyss_finale.rs`
/// `measure_abyss_stage_times`, medians of 10 worlds): the Gate, the Halls, the Throne, for a
/// party of five and of eight.
const STAGE_SECS: [[f64; 3]; 2] = [[51.0, 74.0, 81.0], [41.0, 58.0, 59.0]];

/// The mean default worth of what `draw` gives over `n` draws, and the Legendary and Divine
/// pieces per draw.
fn worth(n: u64, salt: u64, draw: impl Fn(u8, u64) -> Vec<item::Gear>) -> (f64, f64, f64) {
    let (mut v, mut l, mut d) = (0f64, 0u64, 0u64);
    for i in 0..n {
        for g in draw(lw_kernel::class::PLAYABLE[i as usize % lw_kernel::class::PLAYABLE.len()], mix(i ^ salt)) {
            v += lw_kernel::town::default_price(g) as f64;
            let r = item::item(g).map_or(0, |it| it.mods.rarity);
            l += (r == 3) as u64;
            d += (r == 4) as u64;
        }
    }
    (v / n as f64, l as f64 / n as f64, d as f64 / n as f64)
}

/// The stage rewards against the finale, in the game's own default worth and in jackpot pieces:
/// the finale is the main prize per clear and per second of its own stage, pressing on always
/// pays more per second than stopping, and leaving before the throne to farm danger 20 instead
/// never pays. Prints the table of docs/older-dungeon-rewards-2026-12-17.md.
#[test]
fn the_finale_stays_dominant_and_stage_farming_never_pays() {
    let n = 200_000;
    let stage: Vec<(f64, f64, f64)> = (0..2).map(|s| worth(n, 0x57A6 + s as u64, |cl, r| vec![item::drop_stage_piece(Some(cl), ABYSS_STAGE_PIECE[s], r)])).collect();
    let finale = worth(n, 0xF1A1E, |cl, r| item::drop_final_boss_with(Some(cl), true, r).to_vec());
    // An endgame hour out in the realm at danger 20 (2,600 kills, the live gear chance, rarity B).
    let gear_bp = lw_kernel::loot::LIVE.gear_bp[19] as f64;
    let kill = worth(n, 0xD20, |cl, r| vec![item::drop_for_ppm(20, false, Some(cl), 0, RARITY_B.row(20), lw_kernel::loot::Enchants::Full, r)]);
    let open_s = |x: f64| 2_600.0 / 3_600.0 * gear_bp / 10_000.0 * x;
    println!("reward,worth_a_looter,legendary,divine");
    println!("gate piece,{:.0},{:.4},{:.4}", stage[0].0, stage[0].1, stage[0].2);
    println!("halls piece,{:.0},{:.4},{:.4}", stage[1].0, stage[1].1, stage[1].2);
    println!("finale (three pieces),{:.0},{:.4},{:.4}", finale.0, finale.1, finale.2);
    println!("danger 20 open world per second,{:.1},{:.6},{:.6}", open_s(kill.0), open_s(kill.1), open_s(kill.2));
    // No jackpot before the throne; the approved finale row is what it was.
    for (s, row) in stage.iter().zip(ABYSS_STAGE_PIECE) {
        assert_eq!((s.1, s.2, row[3], row[4], row.iter().sum::<u32>()), (0.0, 0.0, 0, 0, 1_000_000));
    }
    assert_eq!((FINALE_OWN, FINALE_OTHER), ([0, 0, 942_500, 50_000, 7_500], [0, 600_000, 371_250, 25_000, 3_750]), "the approved finale configuration");
    assert!((finale.1 - 0.10).abs() < 0.005 && (finale.2 - 0.015).abs() < 0.002, "{finale:?}");
    // The finale is the main prize: worth more than twice both stages together, and it alone
    // holds every Legendary and Divine.
    assert!(finale.0 > 2.0 * (stage[0].0 + stage[1].0), "finale {:.0} against stages {:.0} + {:.0}", finale.0, stage[0].0, stage[1].0);
    println!("party,through,seconds,worth,worth_per_hour");
    for (p, secs) in STAGE_SECS.iter().enumerate() {
        let v = [stage[0].0, stage[1].0, finale.0];
        let mut last = 0.0;
        for k in 0..3 {
            let (t, sum) = (secs[..=k].iter().sum::<f64>(), v[..=k].iter().sum::<f64>());
            let rate = sum / t * 3_600.0;
            println!("{},{},{t:.0},{sum:.0},{rate:.0}", [5, 8][p], ["gate", "halls", "throne"][k]);
            // Stopping after any stage pays less per hour than going one stage further, so even a
            // party that could start a new Abyss at once would do best to finish this one.
            assert!(rate > last, "party {p}: through stage {k} pays {rate:.0} an hour, less than stopping before it ({last:.0})");
            last = rate;
        }
        // Per second of its own stage the throne pays the most by far.
        assert!(v[2] / secs[2] > 3.0 * (v[1] / secs[1]).max(v[0] / secs[0]));
        // Leaving before the throne to farm danger 20 for the time it would have taken: the
        // throne's Legendary and Divine are many times what that farming finds (the measure of
        // REV-012/REV-017). Default worth is no measure of that choice: it prices an hour of
        // danger 20 drops far above any Abyss clear, with or without this candidate.
        assert!(finale.1 > 10.0 * open_s(kill.1) * secs[2] && finale.2 > 10.0 * open_s(kill.2) * secs[2]);
    }
}

/// The kernel's own numbers for the combined analysis (tools/valuation/older_dungeons.py reads
/// this output, kept as tools/valuation/measured/pc02_kernel_rates.csv): per dungeon, the kills
/// in a clear, the gear chance, Legendary and Divine per piece (rarity B, live), the Divine
/// Catalyst chance a kill under the live forge F1, and the Table B coin row.
///
///     cargo test --release -p lw-kernel --test older_dungeon_loot print_kernel_rates -- --ignored --nocapture
#[test]
#[ignore]
fn print_kernel_rates() {
    let content = Arc::new(Content::shipped());
    let live = EconConfig { forge_f1: true, catalyst_x: CATALYST_X_F1, ..EconConfig::B_ALL };
    println!("dungeon,danger,tier,minions,gear_bp,dungeon_loot_pct,ordinary_legendary_ppm,ordinary_divine_ppm,boss_legendary_ppm,boss_divine_ppm,catalyst_per_kill,catalyst_per_boss,coin_pct,coin_low,coin_high");
    for id in OLDER {
        let kind = (0..content.dungeons.len() as u8).find(|&d| content.dungeon(d).id == id).unwrap();
        let d = content.dungeon(kind);
        let mut w = World::new(WorldConfig { seed: 7100, seats: 0, side_tiles: 160, camps: 0 }, content.clone());
        assert!(w.open_instance(kind, w.terrain.realm(), 600, 0));
        let inst = w.instances.iter().find(|i| i.open && i.dungeon == kind).copied().unwrap();
        let boost = w.tune.get(lw_kernel::tune::DUNGEON_LOOT).max(1) as u32;
        let gear_bp = lw_kernel::loot::LIVE.gear_bp[d.tier as usize - 1];
        let (o, b) = (RARITY_B.row(d.danger), RARITY_B_BOSS.row(d.danger));
        let x = live.catalyst_x_at(d.danger);
        let per = lw_kernel::loot::chance_per_10000(gear_bp, boost, 100, w.tune.get(lw_kernel::tune::GEAR) as u32, w.tune.boost(lw_kernel::tune::B_LOOT) as u32);
        let (pct, lo, hi) = dungeon_coin_row(d.danger);
        println!("{id},{},{},{},{gear_bp},{boost},{},{},{},{},{:.3e},{:.3e},{pct},{lo},{hi}", d.danger, d.tier, inst.count - 1, o[3], o[4], b[3], b[4], catalyst_chance(d.danger, false, per, x) as f64 / 1e10, catalyst_chance(d.danger, true, per, x) as f64 / 1e10);
    }
}
