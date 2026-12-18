//! Helpers shared by the `equipment_*.rs` tests and `equipment_measure.rs` (the measurement
//! runs): the class benchmark's arena, training dummy and kit, kept word for word
//! where `class_bench.rs` has them (a test file cannot import another's functions).
#![allow(dead_code)]

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::item::{self, Gear};
use lw_kernel::monster::Move;
use lw_kernel::status;
use lw_kernel::gather::{self as ga, Node};
use lw_kernel::set::{self, SetDef, Threshold};
use lw_kernel::terrain::realm_origin;
use lw_kernel::world::{Command, Kind, World};
use std::collections::BTreeSet;
use std::sync::Arc;

/// The shipped pack plus a training dummy (a grey wolf that stands, never fires and is immune
/// to nothing), as `class_bench.rs` `bench_content`. Returns the pack and the dummy's kind.
pub fn bench_content() -> (Arc<Content>, u16) {
    let mut content = Content::shipped();
    let base = content.monsters.iter().position(|m| m.id == "grey-wolf").expect("grey-wolf row");
    let mut d = content.monsters[base].clone();
    d.id = "bench-dummy".into();
    d.name = "Training Dummy".into();
    d.immune = 0;
    d.phases.truncate(1);
    d.phases[0].attacks.clear();
    d.phases[0].movement = Move::Still;
    d.phases[0].immune = 0;
    (d.enrage, d.stagger) = (None, None);
    content.monsters.push(d);
    content.link().expect("link the pack");
    let kind = content.monsters.len() as u16 - 1;
    (Arc::new(content), kind)
}

/// A realm world with no monster but those we spawn (`class_bench.rs` `arena`).
pub fn arena(content: &Arc<Content>, seed: u64) -> World {
    let mut w = World::new(WorldConfig::for_seats(seed, 16), content.clone());
    w.sites.clear();
    for m in w.monsters.iter_mut() {
        (m.hp, m.respawn_at) = (0, u32::MAX);
    }
    w
}

pub fn enemy(content: &Content, id: &str) -> u16 {
    content.monsters.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("enemy {id}")) as u16
}

/// `kind` at `at`, by `danger`, at full health (`class_bench.rs` `spawn`).
pub fn spawn(w: &mut World, kind: u16, danger: u8, at: V2) -> usize {
    let m = w.spawn_monster(kind, danger.clamp(1, MAX_TIER), at) as usize;
    w.monsters[m].danger = danger.clamp(1, MAX_TIER);
    let content = w.content.clone();
    w.monsters[m].hp = w.monsters[m].max_hp(&content);
    m
}

/// A training dummy that does not die (`class_bench.rs` `dummy`).
pub fn dummy(w: &mut World, kind: u16, danger: u8, at: V2) -> usize {
    let m = spawn(w, kind, danger, at);
    w.monsters[m].hp_pct = 65_000;
    let content = w.content.clone();
    w.monsters[m].hp = w.monsters[m].max_hp(&content);
    m
}

/// Damage taken by `ms` since the last refill; then back to full, standing at `at`
/// (`class_bench.rs` `refill`).
pub fn refill(w: &mut World, ms: &[usize], at: &[V2]) -> i64 {
    let content = w.content.clone();
    let mut done = 0;
    for (k, &m) in ms.iter().enumerate() {
        let max = w.monsters[m].max_hp(&content);
        done += (max - w.monsters[m].hp) as i64;
        let mm = &mut w.monsters[m];
        (mm.hp, mm.respawn_at, mm.pos) = (max, 0, at[k]);
    }
    done
}

/// T10 tiered gear at level 20 with half of every elixir: the class benchmark's "mid" build
/// at end gear.
pub fn kit(class: u8) -> [Gear; 4] {
    let t = item::MAX_TIER;
    [item::weapon(class, t), item::ability(class, t), item::armor(class, t), item::ring(HP as u8, (t / 2).min(item::RING_MAX_TIER))]
}

/// A character of `class` wearing `equip`, full, standing at `at` (`class_bench.rs` `hero`).
pub fn hero(w: &mut World, class: u8, equip: [Gear; 4], seed: u64, at: V2) -> u32 {
    let id = w.add_character(Kind::Visitor, seed, class);
    w.set_online(id, true);
    w.grant_maturity(id, MAX_LEVEL, item::MAX_TIER.min(MAX_WEAPON));
    let c = &mut w.chars[id as usize];
    c.equip = equip;
    c.elixirs = std::array::from_fn(|k| elixir_cap(class, k) / 2);
    c.recompute();
    (c.hp, c.mp, c.pos, c.last_pos) = (c.max_hp(), c.max_mp(), at, at);
    c.status = [0; status::COUNT];
    id
}

/// An item by its text id.
pub fn gear(content: &Content, key: &str) -> Gear {
    item::def_gear(content.items.by_key(key).unwrap_or_else(|| panic!("item {key}")).def)
}

/// A class that can wear `g` (the first in `PLAYABLE` order).
pub fn wearer(g: Gear) -> u8 {
    let it = item::item(g).unwrap();
    PLAYABLE.iter().copied().find(|&c| it.fits(c, it.slot)).expect("a class wears it")
}

/// Weapon (and with `cast`, ability) damage per second against `at` dummies (offsets from the
/// character, tenths of a tile), standing still and aiming at the first, for `secs`. Returns
/// the total over all dummies and each dummy's share. The ability is pressed whenever ready.
pub fn dummy_dps(content: &Arc<Content>, dk: u16, class: u8, equip: [Gear; 4], at: &[(i32, i32)], secs: u32, cast: bool, seed: u64) -> (f64, Vec<f64>) {
    dummy_dps_with(content, dk, class, equip, at, secs, cast, seed, &mut |_, _, _| {})
}

/// `dummy_dps`, with `each` called before every step with the world, the character and the
/// dummies (to hold an effect off or keep a status on the dummies).
#[allow(clippy::too_many_arguments)]
pub fn dummy_dps_with(content: &Arc<Content>, dk: u16, class: u8, equip: [Gear; 4], at: &[(i32, i32)], secs: u32, cast: bool, seed: u64, each: &mut dyn FnMut(&mut World, u32, &[usize])) -> (f64, Vec<f64>) {
    let mut w = arena(content, seed);
    let me = w.terrain.realm();
    let id = hero(&mut w, class, equip, seed, me);
    let pos: Vec<V2> = at.iter().map(|&(x, y)| V2::new(me.x + tenths(x), me.y + tenths(y))).collect();
    let ms: Vec<usize> = pos.iter().map(|&p| dummy(&mut w, dk, 13, p)).collect();
    for _ in 0..70 {
        w.step();
        refill(&mut w, &ms, &pos);
    }
    let mut per = vec![0i64; ms.len()];
    for _ in 0..secs * TICK_HZ {
        let c = &mut w.chars[id as usize];
        c.input.aim = me.angle_to(pos[0]);
        c.input.reach = ((pos[0].dist2(me) as u64).isqrt() as Fx * 4 / ONE).clamp(1, 255) as u8;
        c.input.fire = true;
        c.input.ability = cast;
        each(&mut w, id, &ms);
        w.step();
        let content = w.content.clone();
        for (k, &m) in ms.iter().enumerate() {
            let max = w.monsters[m].max_hp(&content);
            per[k] += (max - w.monsters[m].hp) as i64;
        }
        refill(&mut w, &ms, &pos);
        let c = &mut w.chars[id as usize];
        (c.pos, c.last_pos, c.hp, c.mp) = (me, me, c.max_hp(), if cast { c.mp } else { c.max_mp() });
    }
    let total: i64 = per.iter().sum();
    (total as f64 / secs as f64, per.iter().map(|&p| p as f64 / secs as f64).collect())
}

// ---- Poison chains (`equipment_chains.rs`, `equipment_measure.rs`) -------------------------

/// The pieces of set `id`, one a slot, over the class's T10 kit.
pub fn set_kit(content: &Content, class: u8, id: &str) -> [Gear; 4] {
    let set = content.sets.iter().find(|s| s.id == id).expect("the set");
    let mut out = kit(class);
    for &d in &set.pieces {
        let g = item::def_gear(d);
        let it = item::item(g).unwrap();
        if it.fits(class, it.slot) {
            out[it.slot as usize] = g;
        }
    }
    out
}

/// A field of `side` x `side` held enemies (bench dummies that stand and never fire)
/// `gap_x10` tenths apart, south-east of `at`, each with `hp` health. Returns their indices.
pub fn field(w: &mut World, dk: u16, at: V2, side: i32, gap_x10: i32, hp: i32) -> Vec<usize> {
    let mut out = Vec::new();
    for y in 0..side {
        for x in 0..side {
            let p = V2::new(at.x + tenths(x * gap_x10), at.y + tenths(y * gap_x10));
            if lw_kernel::terrain::blocked(w.terrain.at(p)) {
                continue;
            }
            let m = spawn(w, dk, 1, p);
            (w.monsters[m].hp, w.monsters[m].stun_until) = (hp, u32::MAX);
            out.push(m);
        }
    }
    out
}

/// What one chain did, read as it ran.
#[derive(Default, Debug)]
pub struct Run {
    pub chains: BTreeSet<u32>,
    pub infected: u32,
    pub deepest: u8,
    pub devices: u32,
    pub deaths: u32,
    pub kills: u32,
    pub most_events_a_tick: usize,
    pub refused: u32,
    /// Every device placed while it ran (chained or not).
    pub devices_placed: u32,
}

/// Each of `who` (class, equip) poisons and kills the enemy nearest it in the field with its
/// weapon, then stands still for `secs` while what it set off runs.
pub fn run_field(content: &Arc<Content>, dk: u16, who: &[(u8, [Gear; 4])], side: i32, gap_x10: i32, hp: i32, secs: u32, seed: u64) -> (World, Run) {
    let mut w = arena(content, seed);
    let me = w.terrain.realm();
    let corner = V2::new(me.x + tiles(3), me.y - tiles(side * gap_x10 / 20));
    let ms = field(&mut w, dk, corner, side, gap_x10, hp);
    let mut ids = Vec::new();
    for (k, &(class, equip)) in who.iter().enumerate() {
        let at = V2::new(me.x, me.y + tiles(3 * k as i32) - tiles(side * gap_x10 / 40));
        ids.push(hero(&mut w, class, equip, seed + k as u64, at));
    }
    // The first kill of each: the nearest enemy, poisoned and nearly dead.
    for &id in &ids {
        let at = w.chars[id as usize].pos;
        let first = *ms.iter().filter(|&&m| w.monsters[m].respawn_at == 0 && w.monsters[m].hp > 1).min_by_key(|&&m| w.monsters[m].pos.dist2(at)).unwrap();
        w.monsters[first].hp = 1;
        status::give(&mut w.monsters[first].status, status::POISONED, 300);
        let target = w.monsters[first].pos;
        for _ in 0..TICK_HZ * 3 {
            let c = &mut w.chars[id as usize];
            (c.input.aim, c.input.fire, c.hp) = (at.angle_to(target), true, c.max_hp());
            w.step();
            if w.monsters[first].hp <= 0 {
                break;
            }
        }
        w.chars[id as usize].input.fire = false;
        assert!(w.monsters[first].hp <= 0, "the first kill");
    }
    let mut run = Run::default();
    let kills0: u32 = ids.iter().map(|&id| w.chars[id as usize].kills).sum();
    let alive0 = ms.iter().filter(|&&m| w.monsters[m].respawn_at == 0).count() as u32;
    for _ in 0..secs * TICK_HZ {
        for &id in &ids {
            let c = &mut w.chars[id as usize];
            (c.input.fire, c.input.ability, c.hp) = (false, false, c.max_hp());
        }
        w.step();
        // Server events this tick: new volleys and devices placed (each is sent to clients).
        let placed = w.devices.iter().filter(|d| d.live && d.born == w.tick).count();
        run.most_events_a_tick = run.most_events_a_tick.max(w.new_volleys.len() + placed);
        run.devices_placed += placed as u32;
        for (&id, ch) in &w.chains {
            run.chains.insert(id);
            run.deepest = run.deepest.max(ch.deepest);
        }
    }
    let (infected, devices, refused) = totals(&w);
    (run.infected, run.devices, run.refused) = (infected, devices, refused);
    let alive1 = ms.iter().filter(|&&m| w.monsters[m].respawn_at == 0).count() as u32;
    run.deaths = alive0 - alive1;
    run.kills = ids.iter().map(|&id| w.chars[id as usize].kills).sum::<u32>() - kills0;
    (w, run)
}

/// The chains in a world, totalled (call before they are forgotten, 30 s after the last).
pub fn totals(w: &World) -> (u32, u32, u32) {
    w.chains.values().fold((0, 0, 0), |(i, d, r), ch| (i + ch.infected as u32, d + ch.devices as u32, r + ch.refused))
}

// ---- Utility sets (`equipment_utility.rs`, `equipment_measure.rs`) -------------------------

/// The class the utility-set tests and measurements play.
pub const CLASS: u8 = KNIGHT;

/// Four tier-5 pieces of the test Prospector, four tier-4 of the test Alchemist, and plain
/// tier-2 gear (tiers 7-10 share the tier-6 designs, so tiers up to 6 are told apart).
pub fn test_gear(tier: u8) -> [Gear; 4] {
    [item::weapon(CLASS, tier), item::ability(CLASS, tier), item::armor(CLASS, tier), item::ring(HP as u8, tier)]
}

pub fn threshold(pieces: u8, fx: &[(usize, i16)]) -> Threshold {
    let mut t = Threshold { pieces, ..Threshold::default() };
    for &(i, v) in fx {
        t.fx[i] = v;
    }
    t
}

/// The shipped pack, with the approved 2/3/4-piece Prospector and Alchemist as test sets.
pub fn test_pack() -> Arc<Content> {
    let mut content = Content::shipped();
    let def = |g: Gear| item::def_id(g);
    let set = |id: &str, gear: [Gear; 4], t: Vec<Threshold>| SetDef { id: id.into(), name: id.into(), pieces: gear.iter().map(|&g| def(g)).collect(), thresholds: t, src: Default::default() };
    content.sets.push(set("test-prospector", test_gear(5), vec![threshold(2, &[(set::FX_GATHER_YIELD, 15)]), threshold(3, &[(set::FX_GATHER_SPEED, 15)]), threshold(4, &[(set::FX_GATHER_YIELD, 25)])]));
    content.sets.push(set("test-alchemist", test_gear(4), vec![threshold(2, &[(set::FX_POTION_POWER, 15)]), threshold(3, &[(set::FX_DURATION, 20)]), threshold(4, &[(set::FX_POTION_SAVE, 15)])]));
    set::install(&content.sets);
    Arc::new(content)
}

pub fn shipped() -> Arc<Content> {
    let content = Content::shipped();
    set::install(&content.sets);
    Arc::new(content)
}

/// `n` pieces of a test set's gear, the rest plain tier-7 gear.
pub fn wearing(gear: [Gear; 4], n: usize) -> [Gear; 4] {
    let plain = test_gear(2);
    std::array::from_fn(|k| if k < n { gear[k] } else { plain[k] })
}

pub fn character(content: &Arc<Content>, equip: [Gear; 4]) -> (World, u32) {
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

pub fn nodes(w: &World) -> Vec<Node> {
    let (ox, oy) = realm_origin(w.terrain.island, 0);
    let n = w.terrain.island;
    (oy..oy + n).flat_map(|y| (ox..ox + n).map(move |x| (x, y))).filter_map(|(x, y)| ga::node_at(&w.terrain, x, y)).collect()
}

/// Work `node` `times` times: (total given, total ticks of work).
pub fn gather(w: &mut World, id: u32, node: Node, times: u32) -> (u64, u64) {
    let (mut got, mut ticks) = (0u64, 0u64);
    let tool = if node.kind == ga::FISHING_SPOT { item::tool(item::ROD, 3) } else { item::tool(item::PICKAXE, 3) };
    for _ in 0..times {
        w.nodes_taken.clear();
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
pub fn gathering(content: &Arc<Content>, equip: [Gear; 4], times: u32) -> (f64, f64, f64) {
    let (mut w, id) = character(content, equip);
    let all = nodes(&w);
    let vein = *all.iter().find(|n| n.kind == 0).unwrap();
    let spot = *all.iter().find(|n| n.kind == ga::FISHING_SPOT).unwrap();
    let (ore, t1) = gather(&mut w, id, vein, times);
    let (fish, t2) = gather(&mut w, id, spot, times);
    (ore as f64 / times as f64, fish as f64 / times as f64, (t1 + t2) as f64 / (2 * times) as f64)
}
