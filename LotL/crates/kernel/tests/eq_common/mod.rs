//! Helpers shared by `equipment_fixes.rs` (the fast tests) and `equipment_measure.rs` (the
//! measurement runs): the class benchmark's arena, training dummy and kit, kept word for word
//! where `class_bench.rs` has them (a test file cannot import another's functions).
#![allow(dead_code)]

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::item::{self, Gear};
use lw_kernel::monster::Move;
use lw_kernel::status;
use lw_kernel::world::{Kind, World};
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
