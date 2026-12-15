//! Prospector and Alchemist as gathering and consumable sets (S36, 2026-12-15).
//!
//! Approved: Prospector 2 pieces +15% gathering yield, 3 pieces +15% gathering speed,
//! 4 pieces another +25% yield; Alchemist 2 pieces +15% health and mana potion effect,
//! 3 pieces +20% tincture and food duration, 4 pieces a 15% chance a potion is not used up.
//! A character wears one armour and one ring, so only the 2-piece rows can be worn: the
//! shipped rows have those alone, and the 3- and 4-piece effects are tested here on test sets
//! whose pieces fill all four slots (`test_pack`). Numbers are provisional.
//!
//! The installed sets are global (`set::install`), so every test here holds `LOCK` and installs
//! the pack it needs.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::gather::{self as ga, Node};
use lw_kernel::item::{self, Gear};
use lw_kernel::set::{self, SetDef, Threshold};
use lw_kernel::status;
use lw_kernel::terrain::realm_origin;
use lw_kernel::world::{Command, Kind, World};
use std::sync::{Arc, Mutex};

static LOCK: Mutex<()> = Mutex::new(());

const CLASS: u8 = KNIGHT;

/// Four tier-5 pieces of the test Prospector, four tier-4 of the test Alchemist, and plain
/// tier-2 gear (tiers 7-10 share the tier-6 designs, so tiers up to 6 are told apart).
fn test_gear(tier: u8) -> [Gear; 4] {
    [item::weapon(CLASS, tier), item::ability(CLASS, tier), item::armor(CLASS, tier), item::ring(HP as u8, tier)]
}

fn threshold(pieces: u8, fx: &[(usize, i16)]) -> Threshold {
    let mut t = Threshold { pieces, ..Threshold::default() };
    for &(i, v) in fx {
        t.fx[i] = v;
    }
    t
}

/// The shipped pack, with the approved 2/3/4-piece Prospector and Alchemist as test sets.
fn test_pack() -> Arc<Content> {
    let mut content = Content::shipped();
    let def = |g: Gear| item::def_id(g);
    let set = |id: &str, gear: [Gear; 4], t: Vec<Threshold>| SetDef { id: id.into(), name: id.into(), pieces: gear.iter().map(|&g| def(g)).collect(), thresholds: t, src: Default::default() };
    content.sets.push(set("test-prospector", test_gear(5), vec![threshold(2, &[(set::FX_GATHER_YIELD, 15)]), threshold(3, &[(set::FX_GATHER_SPEED, 15)]), threshold(4, &[(set::FX_GATHER_YIELD, 25)])]));
    content.sets.push(set("test-alchemist", test_gear(4), vec![threshold(2, &[(set::FX_POTION_POWER, 15)]), threshold(3, &[(set::FX_DURATION, 20)]), threshold(4, &[(set::FX_POTION_SAVE, 15)])]));
    set::install(&content.sets);
    Arc::new(content)
}

fn shipped() -> Arc<Content> {
    let content = Content::shipped();
    set::install(&content.sets);
    Arc::new(content)
}

/// `n` pieces of a test set's gear, the rest plain tier-7 gear.
fn wearing(gear: [Gear; 4], n: usize) -> [Gear; 4] {
    let plain = test_gear(2);
    std::array::from_fn(|k| if k < n { gear[k] } else { plain[k] })
}

fn character(content: &Arc<Content>, equip: [Gear; 4]) -> (World, u32) {
    let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
    // No monsters: a gatherer far out would be eaten.
    w.sites.clear();
    for m in w.monsters.iter_mut() {
        (m.hp, m.respawn_at) = (0, u32::MAX);
    }
    let id = w.add_character(Kind::Visitor, 22, CLASS);
    w.set_online(id, true);
    let c = &mut w.chars[id as usize];
    c.equip = equip;
    c.recompute();
    (w, id)
}

fn nodes(w: &World) -> Vec<Node> {
    let (ox, oy) = realm_origin(w.terrain.island, 0);
    let n = w.terrain.island;
    (oy..oy + n).flat_map(|y| (ox..ox + n).map(move |x| (x, y))).filter_map(|(x, y)| ga::node_at(&w.terrain, x, y)).collect()
}

/// Work `node` `times` times: (total given, total ticks of work).
fn gather(w: &mut World, id: u32, node: Node, times: u32) -> (u64, u64) {
    let (mut got, mut ticks) = (0u64, 0u64);
    let tool = if node.kind == ga::FISHING_SPOT { item::tool(item::ROD, 3) } else { item::tool(item::PICKAXE, 3) };
    for _ in 0..times {
        w.spent_nodes.clear();
        let c = &mut w.chars[id as usize];
        c.pack = [0; item::PACK_SLOTS];
        c.pack[0] = tool;
        let p = node.pos();
        c.pos = V2::new(p.x + ONE, p.y);
        w.command(id, Command::Gather);
        w.step();
        assert_eq!(w.gather_view(id).1.state, ga::WORKING, "node {:?} at {:?}, alive {}", node, w.chars[id as usize].pos, w.chars[id as usize].alive());
        let t0 = w.tick;
        while w.gather_view(id).1.state == ga::WORKING {
            let c = &mut w.chars[id as usize];
            (c.pos, c.hp) = (V2::new(p.x + ONE, p.y), c.max_hp());
            w.step();
        }
        let v = w.gather_view(id).1;
        assert_eq!(v.state, ga::DONE);
        got += v.count as u64;
        ticks += (w.tick - t0) as u64;
    }
    (got, ticks)
}

/// Yield and work time a character wearing `equip` averages over `times` workings of each
/// of a copper vein and a fishing spot: (ore a working, fish a working, ticks a working).
fn gathering(content: &Arc<Content>, equip: [Gear; 4], times: u32) -> (f64, f64, f64) {
    let (mut w, id) = character(content, equip);
    let all = nodes(&w);
    let vein = *all.iter().find(|n| n.kind == 0).unwrap();
    let spot = *all.iter().find(|n| n.kind == ga::FISHING_SPOT).unwrap();
    let (ore, t1) = gather(&mut w, id, vein, times);
    let (fish, t2) = gather(&mut w, id, spot, times);
    (ore as f64 / times as f64, fish as f64 / times as f64, (t1 + t2) as f64 / (2 * times) as f64)
}

#[test]
fn prospector_two_pieces_as_shipped() {
    let _l = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let content = shipped();
    let row = content.sets.iter().find(|s| s.id == "prospector").unwrap();
    assert_eq!(row.thresholds.len(), 1);
    assert_eq!((row.thresholds[0].pieces, row.thresholds[0].fx[set::FX_GATHER_YIELD]), (2, 15));
    assert!(row.thresholds[0].stats.iter().all(|&v| v == 0), "the generic combat stats are gone");
    let g = |k: &str| item::def_gear(content.items.by_key(k).unwrap().def);
    let mut equip = test_gear(2);
    let plain = gathering(&content, equip, 300);
    equip[2] = g("robe-prospector-vestment");
    equip[3] = g("ring-ring-of-the-wanderer");
    let worn = gathering(&content, equip, 300);
    println!("Prospector 2: ore {:.2} -> {:.2} ({:.3}), fish {:.2} -> {:.2} ({:.3}), ticks {:.1} -> {:.1}", plain.0, worn.0, worn.0 / plain.0, plain.1, worn.1, worn.1 / plain.1, plain.2, worn.2);
    assert!((1.10..=1.20).contains(&(worn.0 / plain.0)), "ore +15%");
    // Fish come 1 to 3: rounding down would give nothing; the fraction is rolled for.
    assert!((1.08..=1.22).contains(&(worn.1 / plain.1)), "fish +15% too");
    assert_eq!(plain.2, worn.2, "no faster");
}

#[test]
fn prospector_three_and_four_pieces_on_a_test_set() {
    let _l = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let content = test_pack();
    let gear = test_gear(5);
    let runs: Vec<(f64, f64, f64)> = (0..=4).map(|n| gathering(&content, wearing(gear, n), 240)).collect();
    for (n, r) in runs.iter().enumerate() {
        println!("test Prospector {n} pieces: ore {:.2}, fish {:.2}, {:.1} ticks a working", r.0, r.1, r.2);
    }
    let (base, two, three, four) = (runs[0], runs[2], runs[3], runs[4]);
    assert_eq!(runs[1], base, "one piece gives nothing");
    assert!((1.10..=1.20).contains(&(two.0 / base.0)));
    // Speed: 90 ticks become 90 / 1.15 = 78.3 on average, the fraction rolled for.
    assert!((two.2 - 90.0).abs() < 1.5 && (three.2 - 78.3).abs() < 1.0, "{} {}", two.2, three.2);
    assert!((three.0 / two.0 - 1.0).abs() < 0.06, "speed adds no yield");
    // Four pieces: 15% + 25% = 40% more.
    assert!((1.33..=1.47).contains(&(four.0 / base.0)), "{:.3}", four.0 / base.0);
    assert!((1.30..=1.50).contains(&(four.1 / base.1)), "{:.3}", four.1 / base.1);
}

/// Drink health or mana (quick slot) at 1 point, from the given gear: what came back.
fn restored(content: &Arc<Content>, equip: [Gear; 4], mana: bool) -> (i32, i32) {
    let (mut w, id) = character(content, equip);
    let c = &mut w.chars[id as usize];
    c.quick[0] = (mana as u8, 5);
    if !mana {
        c.inv[POTION] = 5;
    }
    (c.hp, c.mp) = (1, 1);
    w.command(id, if mana { Command::UseMana } else { Command::UsePotion });
    w.step();
    let c = &w.chars[id as usize];
    (if mana { c.mp - 1 } else { c.hp - 1 }, if mana { c.max_mp() } else { c.max_hp() })
}

#[test]
fn alchemist_two_pieces_as_shipped() {
    let _l = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let content = shipped();
    let row = content.sets.iter().find(|s| s.id == "alchemist").unwrap();
    assert_eq!((row.thresholds.len(), row.thresholds[0].pieces, row.thresholds[0].fx[set::FX_POTION_POWER]), (1, 2, 15));
    assert!(row.thresholds[0].stats.iter().all(|&v| v == 0));
    let g = |k: &str| item::def_gear(content.items.by_key(k).unwrap().def);
    let mut equip = test_gear(2);
    equip[2] = g("robe-alchemist-vestment");
    equip[3] = g("ring-ring-of-equilibrium");
    for mana in [false, true] {
        let (got, max) = restored(&content, equip, mana);
        let pct = if mana { POTION_MANA_PCT } else { POTION_HEAL_PCT };
        // Regeneration may add a point in the tick.
        let want = (max as i64 * pct as i64 * 115 / 10_000) as i32;
        println!("Alchemist 2, {}: {got} of {max} (want {want})", if mana { "mana" } else { "health" });
        assert!((want..=want + 2).contains(&got));
    }
}

#[test]
fn alchemist_three_and_four_pieces_on_a_test_set() {
    let _l = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let content = test_pack();
    let gear = test_gear(4);
    // 3 pieces: a tincture and food last 20% longer; a health potion is no stronger than at 2.
    for n in [2, 3] {
        let (mut w, id) = character(&content, wearing(gear, n));
        let c = &mut w.chars[id as usize];
        c.pack[0] = item::FURY_TINCTURE as Gear;
        c.pack[1] = item::resource(item::RES_FOOD, 3);
        w.command(id, Command::UseItem { slot: 0 });
        w.step();
        w.command(id, Command::UseItem { slot: 1 });
        w.step();
        let c = &w.chars[id as usize];
        let tincture = c.status[status::DAMAGING as usize] as u32 + 2;
        let food = c.food_ticks + 1;
        let (t0, f0) = (secs(TINCTURE_SECS), secs(item::FOODS[0].mins as u32 * 60));
        println!("{n} pieces: tincture {tincture} of {t0} ticks, food {food} of {f0}");
        let pct = if n == 3 { 120 } else { 100 };
        assert_eq!((tincture, food), (t0 * pct / 100, f0 * pct / 100));
        assert_eq!(c.pack[1], item::resource(item::RES_FOOD, 2), "one of the stack eaten");
    }
    // 4 pieces: about 15% of potions are not used up; the cooldown comes every time.
    let (mut w, id) = character(&content, wearing(gear, 4));
    let (mut drunk, mut kept, mut cooled) = (0, 0, 0);
    for _ in 0..2000 {
        let c = &mut w.chars[id as usize];
        (c.hp, c.potion_cd, c.quick[0], c.inv[POTION]) = (1, 0, (0, 100), 100);
        w.command(id, Command::UsePotion);
        w.step();
        let c = &w.chars[id as usize];
        drunk += (c.hp > 1) as u32;
        kept += (c.quick[0].1 == 100) as u32;
        cooled += (c.potion_cd > 0) as u32;
        // A second potion at once does nothing, kept or not: nothing taken, no new cooldown.
        let (left, cd) = (c.quick[0].1, c.potion_cd);
        w.command(id, Command::UsePotion);
        w.step();
        let c = &w.chars[id as usize];
        assert_eq!((c.quick[0].1, c.potion_cd), (left, cd - 1), "no second potion inside the cooldown");
    }
    let share = kept as f64 / drunk as f64;
    println!("4 pieces: {drunk} drunk, {kept} kept ({:.1}%), cooldown {cooled} times", share * 100.0);
    assert_eq!((drunk, cooled), (2000, 2000));
    assert!((0.125..=0.175).contains(&share), "15%: {share:.3}");
    // The quick slot and the potion count agree (nothing duplicated).
    let c = &w.chars[id as usize];
    assert_eq!(c.quick[0].1 as u32, c.inv[POTION]);
    // Pack potions too, but never an elixir, Fortune, a gold pouch: those are always used up.
    let (mut pack_kept, mut elixirs) = (0, 0);
    for k in 0..400u32 {
        let c = &mut w.chars[id as usize];
        (c.mp, c.mana_cd) = (1, 0);
        c.pack[0] = item::MANA_POTION as Gear;
        c.pack[1] = item::FORTUNE_ELIXIR as Gear;
        c.pack[2] = item::GOLD_POUCH as Gear;
        c.pack[3] = (item::ELIXIR_ITEM + (k % 6) as u8 + 2) as Gear;
        c.elixirs = [0; STAT_COUNT];
        for slot in 0..4 {
            w.command(id, Command::UseItem { slot });
            w.step();
        }
        let c = &mut w.chars[id as usize];
        pack_kept += (c.pack[0] == item::MANA_POTION as Gear) as u32;
        let held = |g: Gear| c.pack.iter().any(|&p| p == g);
        assert!(!held(item::FORTUNE_ELIXIR as Gear) && c.luck > 0, "Fortune is always used up");
        assert!(!held(item::GOLD_POUCH as Gear), "a pouch is always opened");
        assert!(!held((item::ELIXIR_ITEM + (k % 6) as u8 + 2) as Gear), "an elixir is always used up");
        elixirs += c.elixirs.iter().map(|&e| e as u32).sum::<u32>();
        (c.pack, c.luck) = ([0; item::PACK_SLOTS], 0);
    }
    println!("pack mana potions kept {pack_kept} of 400; {elixirs} elixirs drunk");
    assert!((30..=95).contains(&pack_kept));
    assert_eq!(elixirs, 400);
}

/// Saved and loaded: the same gear gives the same effects, and food saved with its longer time
/// comes back no longer than the worn set allows.
#[test]
fn utility_sets_survive_a_save_and_load() {
    let _l = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let content = test_pack();
    let equip = wearing(test_gear(4), 4);
    let (mut w, id) = character(&content, equip);
    let c = &mut w.chars[id as usize];
    c.pack[0] = item::resource(item::RES_FOOD, 1);
    w.command(id, Command::UseItem { slot: 0 });
    w.step();
    let c = w.chars[id as usize];
    let left = c.food_ticks / TICK_HZ;
    assert!(left > item::FOODS[0].mins as u32 * 60, "longer than plain food");
    let mut w2 = World::new(WorldConfig::for_seats(5, 16), content.clone());
    let id2 = w2.add_character(Kind::Visitor, 22, CLASS);
    w2.restore_character(id2, c.level, c.xp, 0, c.bank, c.inv, c.equip, c.pack, c.quick);
    w2.chars[id2 as usize].restore_food(c.food, left);
    let c2 = &w2.chars[id2 as usize];
    assert_eq!((c2.set_fx, c2.food_ticks), (c.set_fx, secs(left)));
    // Without the set, the saved time is cut to what plain food lasts.
    let mut w3 = World::new(WorldConfig::for_seats(5, 16), content.clone());
    let id3 = w3.add_character(Kind::Visitor, 22, CLASS);
    w3.chars[id3 as usize].restore_food(c.food, left);
    assert_eq!(w3.chars[id3 as usize].food_ticks, secs(item::FOODS[0].mins as u32 * 60));
}
