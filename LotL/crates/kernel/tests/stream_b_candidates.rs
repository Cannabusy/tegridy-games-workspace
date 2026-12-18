//! Austin's Stream B decisions (2026-12-16 22:19 UTC): three candidates, each off by default and
//! reversible by its flag. `--ut-homes` (SB-01, Untiered home rows by his acquisition
//! categories), `--boss-redistribution` (SB-02, option B+C) and `--forge-f1` (SB-03). The
//! numbers behind them are in tools/valuation (ut_sources.py, combined.py).

use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::item::{self, Mods};
use lw_kernel::progression::*;
use lw_kernel::world::{Kind, World};
use std::sync::Arc;

#[test]
fn the_flags_are_off_live_and_parse() {
    for f in ["--ut-homes", "--boss-redistribution", "--forge-f1"] {
        assert!(EconConfig::FLAGS.contains(&f));
    }
    assert!(!EconConfig::LIVE.ut_homes && !EconConfig::LIVE.boss_redistribution && !EconConfig::LIVE.forge_f1);
    let on = EconConfig::from_args(&["--ut-homes".into(), "--boss-redistribution".into(), "--forge-f1".into(), "--divine-catalyst".into(), "--rarity-b".into()]);
    assert!(on.ut_homes && on.boss_redistribution && on.forge_f1 && !on.is_live());
    assert_eq!(on.catalyst_x, CATALYST_X_F1);
    assert!(on.describe().contains("forge F1") && on.describe().contains("untiered home rows"));
    // F1 needs the catalyst itself.
    assert!(!EconConfig::from_args(&["--forge-f1".into()]).forge_f1);
    // The client learns F1's catalyst counts from the craft byte.
    let shown = EconConfig::from_craft_bits(on.craft_bits());
    assert!(shown.forge_f1);
}

/// Austin's D1/D4 (2026-12-17): catalysts by item tier, certain success, lower steps free.
#[test]
fn f1_takes_catalysts_by_tier() {
    let f1 = EconConfig { forge_f1: true, catalyst_x: CATALYST_X_F1, ..EconConfig::B_ALL };
    let at = |g: item::Gear| (0..5u8).map(|r| f1.forge_catalysts(g | Mods { rarity: r, ..Mods::default() }.pack())).collect::<Vec<_>>();
    assert_eq!(at(item::weapon(0, 6)), vec![0, 0, 1, 2, 0], "T6");
    assert_eq!(at(item::weapon(0, 7)), vec![0, 0, 1, 2, 0], "T7");
    assert_eq!(at(item::weapon(0, 8)), vec![0, 0, 1, 3, 0], "T8");
    assert_eq!(at(item::weapon(0, 9)), vec![0, 0, 2, 4, 0], "T9");
    assert_eq!(at(item::weapon(0, 10)), vec![0, 0, 2, 4, 0], "T10");
    let c = Content::shipped();
    let ut = item::def_gear(c.items.by_key("greatsword-riftreaver").expect("Riftreaver").def);
    assert_eq!(item::item(ut).unwrap().tier, item::UT_TIER);
    assert_eq!(at(ut), vec![0, 0, 3, 10, 0], "Untiered");
    let g6 = item::weapon(0, 6) | Mods { rarity: 3, ..Mods::default() }.pack();
    assert_eq!(EconConfig::B_CAT.forge_catalysts(g6), 1, "live catalyst rule unchanged");
    assert_eq!(EconConfig::B_CAT.forge_catalysts(ut | Mods { rarity: 2, ..Mods::default() }.pack()), 0);
}

/// Austin's D3: under F1 the catalyst drops twice as often at danger 10-15; live is unchanged.
#[test]
fn f1_doubles_the_catalyst_at_danger_10_to_15_only() {
    let f1 = EconConfig { forge_f1: true, catalyst_x: CATALYST_X_F1, ..EconConfig::B_ALL };
    for d in 1..=20u8 {
        let want = if (10..=15).contains(&d) { 2 * CATALYST_X_F1 } else { CATALYST_X_F1 };
        assert_eq!(f1.catalyst_x_at(d), want, "danger {d}");
        assert_eq!(EconConfig::B_CAT.catalyst_x_at(d), CATALYST_X, "live, danger {d}");
    }
}

#[test]
fn the_catalyst_has_its_own_table_equal_to_todays() {
    for d in 1..=20u8 {
        assert_eq!(CATALYST_PPM[d as usize - 1], [RARITY_B.row(d)[4], RARITY_B_BOSS.row(d)[4]], "danger {d}");
        // Boss redistribution never moves it: the chance reads the catalyst's own table.
        assert_eq!(catalyst_chance(d, false, 1_100, 10), 1_100 * RARITY_B.row(d)[4] as u64 * 10);
    }
}

#[test]
fn redistribution_scales_only_legendary_and_divine_from_danger_10() {
    for d in 1..=20u8 {
        for (row, boss) in [(RARITY_B.row(d), false), (RARITY_B_BOSS.row(d), true)] {
            let r = redistributed(row, d, boss);
            assert_eq!(r.iter().sum::<u32>(), 1_000_000, "danger {d}");
            assert_eq!((r[1], r[2]), (row[1], row[2]), "Uncommon and Rare untouched");
            if d < 10 {
                assert_eq!(r, row);
            } else if boss {
                let (l, dv) = BC_BOSS_PCT[d as usize - 10];
                assert_eq!((r[3], r[4]), (row[3] * l / 100, row[4] * dv / 100));
                assert!(r[3] >= row[3] * 3 && r[4] >= row[4] * 2, "a boss pays several times today's");
            } else {
                assert_eq!((r[3], r[4]), (row[3] * BC_OPEN_PCT / 100, row[4] * BC_OPEN_PCT / 100));
            }
        }
    }
}

/// Every Untiered dungeon row carries a candidate chance, and a row added for the candidate
/// has `per_1000` 0 so it never rolls with the flag off.
#[test]
fn every_untiered_row_has_a_home_chance() {
    let c = Content::shipped();
    let mut added = 0;
    for d in &c.dungeons {
        for l in &d.loot {
            let ut = l.pool.is_none() && item::item(item::def_gear(l.def)).is_some_and(|it| it.untiered());
            if ut {
                assert!(l.homes_per_1000.is_some_and(|h| h > 0), "{}: {:?}", d.id, item::def_key(l.def));
                added += (l.per_1000 == 0) as u32;
            } else {
                assert!(l.homes_per_1000.is_none() && l.per_1000 > 0, "{}", d.id);
            }
        }
    }
    assert_eq!(added, 49, "the 49 pieces only the event pool gave");
}

/// Clearing a dungeon whose rows exist only for the candidate: nothing with the flag off, the
/// rows' items with it on. (`--ut-rare` off here, so the rows roll per thousand.)
#[test]
fn candidate_rows_roll_only_with_the_flag() {
    let content = Arc::new(Content::shipped());
    let kind = (0..content.dungeons.len() as u8).find(|&d| content.dungeon(d).id == "renegade-keep").unwrap();
    // The candidate's Untiered home rows (the boss's stat elixirs, ECON-BASE-15, roll either way).
    let keys: Vec<item::DefId> = content.dungeon(kind).loot.iter().filter(|l| l.homes_per_1000.is_some()).map(|l| l.def).collect();
    assert_eq!(keys.len(), 3);
    let run = |on: bool| {
        let mut got = 0;
        for seed in 0..80u64 {
            let mut w = World::new(WorldConfig { seed: 5000 + seed, seats: 0, side_tiles: 160, camps: 0 }, content.clone());
            w.econ_cfg.ut_homes = on;
            if !w.open_instance(kind, w.terrain.realm(), 600, 0) {
                continue;
            }
            let inst = w.instances.iter().find(|i| i.open && i.dungeon == kind).copied().unwrap();
            let boss = inst.first + inst.count - 1;
            let id = w.add_character(Kind::Visitor, 1, lw_kernel::class::KNIGHT);
            w.set_online(id, true);
            w.chars[id as usize].pos = w.monsters[boss as usize].pos;
            // Renegade Keep's Arms Racks (DUNG-007 objective) taken away so the blow lands.
            let c = w.content.clone();
            w.devices.iter_mut().filter(|d| d.foe == boss && c.device(d.kind).objective > 0).for_each(|d| d.live = false);
            for _ in 0..secs(1) {
                w.step();
            }
            w.bags.clear();
            w.strike(boss, id, 2_000_000_000);
            w.step();
            w.step();
            got += w.bags.iter().filter(|b| b.owner == id).flat_map(|b| b.items).filter(|&g| g != 0 && keys.contains(&item::def_id(g))).count();
            w.audit().expect("ledger");
        }
        got
    };
    assert_eq!(run(false), 0, "rows at per_1000 0 never roll");
    // 3 rows at 231/1000 each over ~80 clears: about 55 pieces.
    let on = run(true);
    assert!((25..=90).contains(&on), "{on} pieces");
}

/// A boss of an ordinary danger 10+ dungeon drops Legendary and Divine several times as often
/// with `--boss-redistribution`; an Abyss boss does not change.
#[test]
fn redistribution_raises_ordinary_dungeon_bosses_only() {
    let content = Arc::new(Content::shipped());
    let pick = |abyss: bool| {
        (0..content.dungeons.len() as u8)
            .filter(|&d| content.dungeon(d).legendary == abyss && content.dungeon(d).objective.is_none() && (abyss || content.dungeon(d).danger >= 15))
            .max_by_key(|&d| content.dungeon(d).danger)
            .unwrap()
    };
    let run = |kind: u8, on: bool| {
        let (mut top, mut pieces) = (0, 0);
        for seed in 0..400u64 {
            let mut w = World::new(WorldConfig { seed: 9000 + seed, seats: 0, side_tiles: 160, camps: 0 }, content.clone());
            w.econ_cfg = EconConfig { boss_redistribution: on, ..EconConfig::B_ALL };
            if !w.open_instance(kind, w.terrain.realm(), 600, 0) {
                continue;
            }
            let inst = w.instances.iter().find(|i| i.open && i.dungeon == kind).copied().unwrap();
            let boss = inst.first + inst.count - 1;
            let id = w.add_character(Kind::Visitor, 1, lw_kernel::class::KNIGHT);
            w.set_online(id, true);
            w.chars[id as usize].pos = w.monsters[boss as usize].pos;
            // Renegade Keep's Arms Racks (DUNG-007 objective) taken away so the blow lands.
            let c = w.content.clone();
            w.devices.iter_mut().filter(|d| d.foe == boss && c.device(d.kind).objective > 0).for_each(|d| d.live = false);
            for _ in 0..secs(1) {
                w.step();
            }
            w.bags.clear();
            w.strike(boss, id, 2_000_000_000);
            w.step();
            w.step();
            for g in w.bags.iter().filter(|b| b.owner == id).flat_map(|b| b.items) {
                if let Some(it) = item::item(g).filter(|it| it.slot <= item::RING && !it.untiered()) {
                    pieces += 1;
                    top += (it.mods.rarity >= 3) as u32;
                }
            }
        }
        (top, pieces)
    };
    let d = pick(false);
    let (off, n_off) = run(d, false);
    let (on, n_on) = run(d, true);
    assert!(n_off > 300 && n_on > 300, "{n_off} {n_on} pieces");
    assert!(on >= 4 * off.max(1), "{}: Legendary+ {off} of {n_off} off, {on} of {n_on} on", content.dungeon(d).id);
    // The Abyss: the same draws either way (same seeds, same rolls).
    let a = pick(true);
    assert_eq!(run(a, false), run(a, true), "{} unchanged", content.dungeon(a).id);
}
