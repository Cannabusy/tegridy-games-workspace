//! Support earns loot as damage does (Austin's integration review, 2026-12-14): healing
//! others, buffing others, and setting a dungeon objective right. Each is tried against the
//! same kill with and without the support, by a character who deals no damage at all.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::status;
use lw_kernel::world::{Command, Kind, World};
use std::sync::Arc;

/// A knight who will strike a boss and a second character of `class` beside them.
fn pair(class: u8) -> (World, u32, u32, u32) {
    let content = Arc::new(Content::shipped());
    let boss = content.monsters.iter().position(|m| m.boss).unwrap() as u16;
    let mut w = World::new(WorldConfig { seed: 21, seats: 0, side_tiles: 160, camps: 0 }, content);
    w.sites.clear();
    let (a, b) = (w.add_character(Kind::Visitor, 1, KNIGHT), w.add_character(Kind::Visitor, 2, class));
    for id in [a, b] {
        w.set_online(id, true);
        w.chars[id as usize].pos = w.terrain.realm();
    }
    let at = V2::new(w.terrain.realm().x + tiles(3), w.terrain.realm().y);
    let m = w.spawn_monster(boss, 5, at);
    w.monsters[m as usize].stun_until = u32::MAX;
    (w, a, b, m)
}

/// The knight kills it; did `who` get a bag of their own?
fn looted(w: &mut World, killer: u32, who: u32, m: u32) -> bool {
    w.bags.clear();
    w.strike(m, killer, 2_000_000_000);
    w.step();
    w.step();
    w.bags.iter().any(|b| b.owner == who)
}

#[test]
fn standing_by_earns_nothing() {
    let (mut w, a, b, m) = pair(PRIEST_CLASS);
    for _ in 0..60 {
        w.step();
    }
    assert!(!looted(&mut w, a, b, m), "a bystander who did nothing has no bag");
    assert!(w.bags.iter().any(|g| g.owner == a), "the killer has");
}

#[test]
fn healing_someone_else_earns_the_loot() {
    let (mut w, a, b, m) = pair(PRIEST_CLASS);
    // The knight is badly hurt; the priest's prayer mends them. The priest hits nothing.
    w.chars[a as usize].hp = 10;
    let c = &mut w.chars[b as usize];
    c.equip[1] = lw_kernel::item::def_gear(lw_kernel::item::def_id(c.equip[1]));
    for t in 0..90 {
        let c = &mut w.chars[b as usize];
        (c.input.ability, c.mp) = (t % 30 < 3, c.max_mp());
        w.step();
    }
    let (healed, points) = (w.chars[a as usize].hp - 10, w.chars[b as usize].support);
    println!("healing: the knight got {healed} health back from the priest, who holds {points} support points (line {SUPPORT_LOOT})");
    assert!(healed > 0 && points >= SUPPORT_LOOT, "healing another counts: {points}");
    assert_eq!(w.chars[a as usize].support, 0, "being healed is not support");
    assert!(looted(&mut w, a, b, m), "the healer rolls the loot too");
    // Old support does not count for ever.
    let (mut w, a, b, m) = pair(PRIEST_CLASS);
    (w.chars[b as usize].support, w.chars[b as usize].support_at) = (500, w.tick);
    for _ in 0..(SUPPORT_SECS + 2) * 30 {
        w.step();
    }
    assert!(!looted(&mut w, a, b, m), "support older than {SUPPORT_SECS} s has lapsed");
}

#[test]
fn healing_yourself_is_not_support() {
    let (mut w, a, b, m) = pair(PRIEST_CLASS);
    w.chars[a as usize].pos = V2::new(w.terrain.realm().x - tiles(12), w.terrain.realm().y);
    w.chars[b as usize].hp = 10;
    let c = &mut w.chars[b as usize];
    c.equip[1] = lw_kernel::item::def_gear(lw_kernel::item::def_id(c.equip[1]));
    for t in 0..90 {
        let c = &mut w.chars[b as usize];
        (c.input.ability, c.mp) = (t % 30 < 3, c.max_mp());
        w.step();
    }
    assert!(w.chars[b as usize].hp > 10 && w.chars[b as usize].support == 0);
    w.chars[a as usize].pos = w.terrain.realm();
    assert!(!looted(&mut w, a, b, m));
}

#[test]
fn a_banner_that_buffs_others_earns_the_loot() {
    let (mut w, a, b, m) = pair(WARRIOR);
    let banner = w.content.device_id("war-banner").unwrap();
    let at = w.chars[a as usize].pos;
    assert!(w.deploy(b, banner, at, 100, 0).is_some());
    for _ in 0..150 {
        w.step();
    }
    println!("buffing: five beats of a war banner on one ally gave its owner {} support points", w.chars[b as usize].support);
    assert!(status::has(status::mask(&w.chars[a as usize].status), status::DAMAGING));
    assert!(w.chars[b as usize].support >= SUPPORT_LOOT);
    assert!(looted(&mut w, a, b, m));
}

#[test]
fn setting_an_objective_right_earns_the_boss_loot() {
    let content = Arc::new(Content::shipped());
    let kind = content.dungeons.iter().position(|d| d.id == "quarantine-sector").unwrap() as u8;
    let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
    let at = w.terrain.realm();
    assert!(w.open_instance(kind, at, 600, 0));
    let inst = w.instances.iter().find(|i| i.open && i.dungeon == kind).copied().unwrap();
    let boss = inst.first + inst.count - 1;
    let (a, b) = (w.add_character(Kind::Visitor, 1, KNIGHT), w.add_character(Kind::Visitor, 2, PRIEST_CLASS));
    w.set_online(a, true);
    w.set_online(b, true);
    // The priest restores both controls and hurts nothing.
    while let Some(spot) = w.devices.iter().find(|d| d.live && d.foe == boss).map(|d| d.pos) {
        let c = &mut w.chars[b as usize];
        c.pos = V2::new(spot.x + ONE, spot.y);
        c.status[status::INVINCIBLE as usize] = 600;
        w.command(b, Command::Gather);
        for _ in 0..100 {
            w.step();
        }
    }
    assert_eq!(w.helped.iter().filter(|h| *h == &(boss, b)).count(), 1, "noted once for the boss");
    // Long after (the points have lapsed), the knight kills the boss with the priest near.
    for _ in 0..(SUPPORT_SECS + 5) * 30 {
        w.step();
        w.chars[b as usize].status[status::INVINCIBLE as usize] = 600;
        w.chars[a as usize].status[status::INVINCIBLE as usize] = 600;
    }
    let pos = w.monsters[boss as usize].pos;
    (w.chars[a as usize].pos, w.chars[b as usize].pos) = (pos, pos);
    assert!(looted(&mut w, a, b, boss), "whoever set the controls right shares the boss's loot");
    assert!(w.helped.is_empty());
}
