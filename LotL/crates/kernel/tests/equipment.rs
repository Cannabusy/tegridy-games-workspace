//! Phase 6: weapon families. A class may wield more than one family, and another family
//! than its own fires that family's way.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::fx::*;
use lw_kernel::item;
use lw_kernel::world::{Kind, World, V_EVENT};
use std::sync::Arc;

/// A character of `class` two tiles west of a lone, held monster that cannot die, wearing
/// the tier-6 weapon of `family`. Returns the world, the character and the monster.
fn scene(class: u8, family: u8) -> (World, u32, u32) {
    scene_at(class, family, 20)
}

/// The same, `back_x10` tenths of a tile away.
fn scene_at(class: u8, family: u8, back_x10: i32) -> (World, u32, u32) {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
    let id = w.add_character(Kind::Visitor, 22, class);
    w.set_online(id, true);
    let mon = (0..w.monsters.len())
        .find(|&i| {
            let m = &w.monsters[i];
            let (west, east) = (V2::new(m.pos.x - tiles(10), m.pos.y), V2::new(m.pos.x + tiles(8), m.pos.y));
            let alone = w.monsters.iter().filter(|o| o.respawn_at == 0 && o.pos.dist2(m.pos) < (tiles(14) as i64).pow(2)).count() == 1;
            m.respawn_at == 0 && !content.monster(m.kind).boss && alone && w.terrain.line_open(west, east, tenths(5), true) && !w.in_town(west)
        })
        .expect("a lone monster with open ground beside it") as u32;
    let at = w.monsters[mon as usize].pos;
    w.monsters[mon as usize].stun_until = u32::MAX;
    w.monsters[mon as usize].hp = 10_000_000;
    let c = &mut w.chars[id as usize];
    c.equip[0] = item::weapon_in(family, 6);
    c.recompute();
    c.pos = V2::new(at.x - tenths(back_x10), at.y);
    c.input.aim = 0;
    (w, id, mon)
}

/// Hold fire for `secs` seconds: (damage done, volleys fired, shots in the first volley,
/// whether every volley was an event, how far the attack counter moved).
fn fire(w: &mut World, id: u32, mon: u32, secs: u32) -> (i64, u32, u8, bool, u8) {
    let (hp0, n0) = (w.monsters[mon as usize].hp as i64, w.chars[id as usize].shot_count);
    let (mut volleys, mut count, mut events) = (0, 0, true);
    for _ in 0..secs * TICK_HZ {
        w.chars[id as usize].input.fire = true;
        w.step();
        for v in w.new_volleys.iter().filter(|v| v.owner == id && !v.hostile) {
            volleys += 1;
            count = v.count;
            events &= v.flags & V_EVENT != 0;
        }
    }
    (hp0 - w.monsters[mon as usize].hp as i64, volleys, count, events, w.chars[id as usize].shot_count.wrapping_sub(n0))
}

#[test]
fn every_class_wields_at_least_two_families_and_only_those() {
    for &c in PLAYABLE.iter() {
        let fams = item::weapon_families(c);
        assert!(fams.len() >= 2 && fams.len() <= 3, "{}: {} families", class(c).name, fams.len());
        for f in 0..item::WEAPON_KINDS.len() as u8 {
            if f == 0 {
                continue;
            }
            let it = item::item(item::weapon_in(f, 3)).unwrap();
            assert_eq!(it.fits(c, item::WEAPON), fams.contains(&f), "{} + {}", class(c).name, it.kind_name());
        }
    }
    // The four new families and the revived Crossbow each have someone to wield them.
    for f in [item::AXE, item::HAMMER, item::SCYTHE, item::SHOTGUN, item::CROSSBOW] {
        for t in 0..=item::MAX_TIER {
            let it = item::item(item::weapon_in(f, t)).unwrap();
            assert_eq!((it.kind, it.tier, it.slot), (f, t, item::WEAPON));
            assert!(!it.wearers().is_empty() && !it.name().is_empty());
        }
    }
}

#[test]
fn an_old_blade_is_a_sword_of_its_tier() {
    for t in 0..=6u8 {
        // Blade ids were 1-7: the first weapon ids there ever were.
        let old = item::item(item::gear_of(1 + t as item::Id)).unwrap();
        let sword = item::item(item::weapon_in(item::SWORD, t)).unwrap();
        assert_eq!((old.kind, old.tier, old.id), (item::SWORD, t, sword.id));
        assert!(old.fits(PALADIN, item::WEAPON) && old.fits(KNIGHT, item::WEAPON) && old.fits(DEATH_KNIGHT, item::WEAPON));
    }
}

#[test]
fn alternatives_drop_from_tier_two_and_never_below() {
    let (mut low, mut high) = (0, 0);
    for r in 0..6000u64 {
        let r = lw_kernel::rng::mix(r);
        for &c in PLAYABLE.iter() {
            let own = item::WEAPON_FAMILY[c as usize];
            low += (item::item(item::weapon_drop(c, 1, r)).unwrap().kind != own) as u32;
            let it = item::item(item::weapon_drop(c, 4, r)).unwrap();
            assert!(it.fits(c, item::WEAPON) && it.tier == 4);
            high += (it.kind != own) as u32;
        }
    }
    let per = high * 100 / (6000 * PLAYABLE.len() as u32);
    println!("alternative family share of weapon drops at T4: {per}% (T1: {low})");
    assert_eq!(low, 0);
    assert!((28..=38).contains(&per), "{per}%");
}

#[test]
fn another_family_fires_its_own_way_as_an_event() {
    // Own family: the class's pattern, told by the attack counter alone.
    let (mut w, id, mon) = scene(WARRIOR, item::SWORD);
    let (dmg, volleys, count, events, moved) = fire(&mut w, id, mon, 2);
    assert!(dmg > 0 && volleys > 0 && count == 1 && !events && moved != 0, "sword: {dmg} {volleys} {count} {events} {moved}");
    // The Axe: two cleaves a swing, each volley an event, the counter still.
    let (mut w, id, mon) = scene(WARRIOR, item::AXE);
    let (dmg, volleys, count, events, moved) = fire(&mut w, id, mon, 2);
    assert!(dmg > 0 && volleys > 0 && count == 2 && events && moved == 0, "axe: {dmg} {volleys} {count} {events} {moved}");
    // A weapon the class may not wield (put there by force) fires the class's own way.
    let (mut w, id, mon) = scene(WARRIOR, item::SHOTGUN);
    let (_, _, count, events, _) = fire(&mut w, id, mon, 1);
    assert!(count == 1 && !events);
}

#[test]
fn the_families_measured_on_a_held_monster() {
    // Ten seconds of held fire, tier 6 weapon, level 22, by class and family: damage at
    // 1.5, 2.5, 4 and 6 tiles.
    let pairs = [
        (WARRIOR, item::SWORD), (WARRIOR, item::AXE), (WARRIOR, item::GREATSWORD),
        (KNIGHT, item::SWORD), (KNIGHT, item::HAMMER),
        (PALADIN, item::GREATSWORD), (PALADIN, item::SWORD), (PALADIN, item::HAMMER),
        (DEATH_KNIGHT, item::GREATSWORD), (DEATH_KNIGHT, item::SCYTHE), (DEATH_KNIGHT, item::SWORD),
        (NECROMANCER, item::STAFF), (NECROMANCER, item::SCYTHE),
        (SOLDIER, item::RIFLE), (SOLDIER, item::SHOTGUN),
        (GUNSLINGER, item::PISTOL), (GUNSLINGER, item::RIFLE), (GUNSLINGER, item::SHOTGUN),
        (ARCHER, item::BOW), (ARCHER, item::CROSSBOW), (BARD, item::BOW), (BARD, item::CROSSBOW),
        (ROGUE, item::DAGGER), (ROGUE, item::CROSSBOW), (ASSASSIN, item::DAGGER), (ASSASSIN, item::KATANA),
        (NINJA, item::KATANA), (NINJA, item::DAGGER), (SAMURAI, item::KATANA), (SAMURAI, item::GREATSWORD),
        (MAGE, item::STAFF), (MAGE, item::WAND), (PRIEST_CLASS, item::WAND), (PRIEST_CLASS, item::STAFF),
    ];
    for (c, f) in pairs {
        let mut line = String::new();
        let mut dmg = 0;
        for back in [15, 25, 40, 60] {
            let (mut w, id, mon) = scene_at(c, f, back);
            let (d, volleys, count, _, _) = fire(&mut w, id, mon, 10);
            dmg += d;
            line += &format!(" {:>5}", d);
            if back == 60 {
                line += &format!("  ({volleys} pulls of {count})");
            }
        }
        println!("{:<13} {:<11}{line}", class(c).name, item::WEAPON_KINDS[f as usize]);
        assert!(dmg > 0, "{} + {} did nothing", class(c).name, item::WEAPON_KINDS[f as usize]);
    }
}

#[test]
fn a_staff_sends_both_bolts_ahead() {
    // Found 2026-12-14: a weapon with two shots and no spread was fired as a ring (one bolt
    // each side), so a staff hit nothing it was aimed at.
    for c in [WIZARD, MAGE, NECROMANCER] {
        let (mut w, id, mon) = scene_at(c, item::STAFF, 30);
        let (dmg, volleys, count, _, _) = fire(&mut w, id, mon, 3);
        assert!(count == 2 && dmg > 0, "{}: {dmg} from {volleys} pulls", class(c).name);
    }
}
