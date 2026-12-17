//! Devices (phase 2 shared primitives): one system behind minions, turrets, decoys, traps,
//! thrown explosives, totems and auras. Each test places a row of the shipped pack's
//! `devices` and checks what the directive asks of it.

use lw_kernel::config::*;
use lw_kernel::fx::*;
use lw_kernel::item;
use lw_kernel::status;
use lw_kernel::world::{Kind, World};
use std::sync::Arc;

struct Scene {
    w: World,
    id: u32,
    /// An ordinary monster with open ground to its west, and where it stands.
    mon: u32,
    at: V2,
}

/// A soldier standing `back` tiles west of a monster, with nothing in between.
fn scene(back: i32, held: bool) -> Scene {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
    let id = w.add_character(Kind::Visitor, 22, lw_kernel::class::SOLDIER);
    w.set_online(id, true);
    let mon = (0..w.monsters.len())
        .find(|&i| {
            let m = &w.monsters[i];
            let west = V2::new(m.pos.x - tiles(9), m.pos.y);
            // Alone, so what happens to it is this test's doing.
            let alone = w.monsters.iter().filter(|o| o.respawn_at == 0 && o.pos.dist2(m.pos) < (tiles(14) as i64).pow(2)).count() == 1;
            m.respawn_at == 0 && !content.monster(m.kind).boss && alone && w.terrain.line_open(m.pos, west, tenths(5), true) && !w.in_town(west)
        })
        .expect("a lone monster with open ground beside it") as u32;
    let at = w.monsters[mon as usize].pos;
    // Nothing else comes near a held scene while the test runs (2026-12-14: with twenty rings a roamer
    // could wander into the test's ground and fight the character).
    for (i, m) in w.monsters.iter_mut().enumerate() {
        if held && i != mon as usize && m.respawn_at == 0 && m.pos.dist2(at) < (tiles(48) as i64).pow(2) {
            m.respawn_at = u32::MAX;
        }
    }
    if held {
        w.monsters[mon as usize].stun_until = u32::MAX;
    }
    w.chars[id as usize].pos = V2::new(at.x - tiles(back), at.y);
    Scene { w, id, mon, at }
}

impl Scene {
    fn kind(&self, id: &str) -> u16 {
        self.w.content.device_id(id).unwrap_or_else(|| panic!("the pack has no device \"{id}\""))
    }
    /// Run for `ticks`, the soldier standing still and kept alive.
    fn run(&mut self, ticks: u32) {
        for _ in 0..ticks {
            let c = &mut self.w.chars[self.id as usize];
            c.hp = c.stats[0] as i32;
            self.w.step();
        }
    }
    fn mon_hp(&self) -> i32 {
        self.w.monsters[self.mon as usize].hp
    }
    fn west(&self, t: i32) -> V2 {
        V2::new(self.at.x - tiles(t), self.at.y)
    }
}

#[test]
fn a_turret_fights_for_its_owner_and_goes_when_the_item_that_placed_it_is_swapped() {
    let mut s = scene(8, true);
    let full = s.mon_hp();
    let worn = item::def_id(s.w.chars[s.id as usize].equip[item::ABILITY as usize]);
    assert_ne!(worn, 0, "a new soldier wears a grenade");
    let slot = s.w.deploy(s.id, s.kind("turret"), s.west(4), 100, worn).expect("it stands");
    s.run(secs(3));
    let hurt = full - s.mon_hp();
    assert!(hurt > 0, "the turret shot it");
    assert!(s.w.device(slot).is_some());
    // The equipment-swap rule: no leaving a summon out and changing to another item.
    s.w.chars[s.id as usize].equip[item::ABILITY as usize] = 0;
    s.run(2);
    assert!(s.w.device(slot).is_none(), "gone with the item");
    println!("turret: {hurt} damage in 3 s at power 100; removed on item swap");
}

/// Austin's turret sheet: the Grenade the Sentry is placed with picks its turret (a look row of
/// "turret", same in every rule); the low tiers and anything unlisted keep the ballista.
#[test]
fn the_grenade_held_picks_the_sentrys_turret_look_and_nothing_else() {
    let s = scene(8, true);
    let def = |key: &str| item::all_defs().into_iter().find(|&d| item::def_key(d).as_deref() == Some(key)).unwrap();
    let c = s.w.content.clone();
    let base = s.kind("turret");
    let id = |k: u16| c.device(k).id.clone();
    assert_eq!(id(c.device_look(base, def("grenade-plasma-charge"))), "turret-plasma");
    assert_eq!(id(c.device_look(base, def("grenade-project-overkill"))), "turret-missile");
    assert_eq!(id(c.device_look(base, def("grenade-clay-grenade"))), "turret");
    assert_eq!(c.device_look(base, 0), base);
    // Another device never changes, whatever is held.
    assert_eq!(c.device_look(s.kind("mine"), def("grenade-plasma-charge")), s.kind("mine"));
    let mut s = s;
    let slot = s.w.deploy(s.id, base, s.west(4), 100, def("grenade-rift-charge")).expect("it stands");
    let kind = s.w.device(slot).unwrap().kind;
    assert_eq!(id(kind), "turret-laser");
    let (a, b) = (c.device(kind), c.device(base));
    assert_eq!((a.life, a.hp, a.radius_x10, a.limit, a.fire), (b.life, b.hp, b.radius_x10, b.limit, b.fire));
}

#[test]
fn a_mine_waits_until_armed_and_goes_off_under_an_enemy() {
    let mut s = scene(8, true);
    let full = s.mon_hp();
    let mine = s.kind("mine");
    let far = s.w.deploy(s.id, mine, s.west(6), 100, 0).unwrap();
    let near = s.w.deploy(s.id, mine, s.west(1), 100, 0).unwrap();
    s.run(20);
    assert!(s.w.device(near).is_some() && s.mon_hp() == full, "not armed yet");
    s.run(40);
    // (Its slot may be taken again at once: the static Overgrown dungeons keep objective
    // devices, DUNG-007 part 2.)
    assert!(s.w.device(near).is_none_or(|d| d.owner != s.id), "it went off");
    assert!(s.mon_hp() < full, "and hurt what set it off");
    assert!(s.w.device(far).is_some(), "the one nothing stepped on still waits");
    // The snare has no burst: its pulse is what springs.
    let before = s.mon_hp();
    s.w.deploy(s.id, s.kind("snare-trap"), s.west(1), 100, 0).unwrap();
    s.run(30);
    assert!(s.mon_hp() < before);
    assert!(status::has(status::mask(&s.w.monsters[s.mon as usize].status), status::SLOWED));
    println!("mine: {} damage; snare: {} damage and Slowed", full - before, before - s.mon_hp());
}

#[test]
fn a_thrown_grenade_flies_then_bursts_where_it_lands() {
    let mut s = scene(7, true);
    let full = s.mon_hp();
    let slot = s.w.deploy(s.id, s.kind("frag-grenade"), s.west(1), 100, 0).unwrap();
    let start = s.w.device(slot).unwrap().pos;
    assert_eq!(start, s.w.chars[s.id as usize].pos, "it leaves the thrower's hand");
    s.run(9);
    let mid = s.w.device(slot).unwrap().pos;
    assert!(mid.x > start.x && mid.x < s.west(1).x, "in flight");
    assert_eq!(s.mon_hp(), full, "nothing happens in the air");
    s.run(30);
    assert!(s.w.device(slot).is_none_or(|d| d.owner != s.id));
    assert!(s.mon_hp() < full, "the burst reached it");
    assert!(status::has(status::mask(&s.w.monsters[s.mon as usize].status), status::EXPOSED));
    println!("grenade: flight 18 ticks, burst at 24, {} damage and Exposed", full - s.mon_hp());
}

#[test]
fn totems_and_beacons_help_everyone_in_reach() {
    let mut s = scene(8, true);
    let me = s.w.chars[s.id as usize].pos;
    status::give(&mut s.w.chars[s.id as usize].status, status::SLOWED, 600);
    status::give(&mut s.w.chars[s.id as usize].status, status::SPEEDY, 600);
    s.w.deploy(s.id, s.kind("cleansing-beacon"), V2::new(me.x + ONE, me.y), 100, 0).unwrap();
    s.w.deploy(s.id, s.kind("war-banner"), V2::new(me.x + ONE, me.y), 100, 0).unwrap();
    s.run(31);
    let mask = s.w.chars[s.id as usize].smask();
    assert!(!status::has(mask, status::SLOWED), "cleansed");
    assert!(status::has(mask, status::SPEEDY), "what helps is left alone");
    assert!(status::has(mask, status::DAMAGING), "the banner's effect");
    // A mending totem heals within the healing cap; here simply: it heals.
    let totem = s.kind("mending-totem");
    let gain = |with: bool| {
        let mut s = scene(8, true);
        let me = s.w.chars[s.id as usize].pos;
        if with {
            s.w.deploy(s.id, totem, V2::new(me.x + ONE, me.y), 100, 0).unwrap();
        }
        s.w.chars[s.id as usize].hp = 10;
        for _ in 0..secs(3) {
            s.w.step();
        }
        s.w.chars[s.id as usize].hp
    };
    let (with, without) = (gain(true), gain(false));
    assert!(with > without, "{with} with a totem, {without} without");
    println!("totem: {with} health after 3 s against {without} without");
}

#[test]
fn a_decoy_draws_fire_and_an_owner_keeps_only_what_the_row_allows() {
    let mut s = scene(6, false);
    let decoy = s.kind("decoy");
    let first = s.w.deploy(s.id, decoy, s.west(3), 100, 0).unwrap();
    let second = s.w.deploy(s.id, decoy, V2::new(s.at.x - tiles(3), s.at.y + ONE), 100, 0).unwrap();
    assert!(s.w.device(first).is_none() || first == second, "one decoy at a time: the older one went");
    let full = s.w.device(second).unwrap().hp;
    // The monster is fighting the soldier; with the decoy in sight it turns on the decoy.
    s.w.monsters[s.mon as usize].target = s.id;
    let mut worn = full;
    for _ in 0..secs(4) {
        s.run(1);
        s.w.monsters[s.mon as usize].target = s.id;
        match s.w.device(second) {
            Some(d) => worn = d.hp.max(0),
            None => break,
        }
    }
    assert!(worn < full, "enemy fire wears the decoy down ({worn} of {full})");
    // It lasts five seconds at most. (Its freed slot may be taken again by then: since DUNG-007
    // Orc Stronghold, which stands open in the world, sets out its Warband Totems in a free
    // slot when it opens again, so the check is that no decoy of this soldier is there.)
    s.run(secs(2));
    if let Some(d) = s.w.device(second) {
        assert!(d.kind != decoy || d.owner != s.id, "the decoy outlived its five seconds");
    }
    println!("decoy: {} of {full} health lost to enemy fire before it expired", full - worn);
}

#[test]
fn a_minion_follows_its_owner_and_leaves_with_them() {
    let mut s = scene(9, true);
    let me = s.w.chars[s.id as usize].pos;
    let wisp = s.kind("wisp-minion");
    let slots: Vec<u32> = (0..4).map(|k| s.w.deploy(s.id, wisp, V2::new(me.x + ONE, me.y + k * ONE / 2), 100, 0).unwrap()).collect();
    assert_eq!(s.w.devices.iter().filter(|d| d.live).count(), 3, "three wisps at most: the oldest made room");
    // The owner walks west, away from the monster; the wisps keep up.
    for _ in 0..secs(2) {
        let c = &mut s.w.chars[s.id as usize];
        c.input.mv = Some(HALF);
        s.run(1);
    }
    let me = s.w.chars[s.id as usize].pos;
    for &k in slots.iter().filter(|&&k| s.w.device(k).is_some()) {
        let d = s.w.device(k).unwrap();
        assert!(d.pos.dist2(me) <= (tiles(4) as i64).pow(2), "a wisp fell behind");
    }
    s.w.set_online(s.id, false);
    s.w.step();
    assert!(slots.iter().all(|&k| s.w.device(k).is_none()), "they leave with their owner");
}

#[test]
fn a_seeker_turns_toward_an_enemy_and_goes_off_on_reaching_it() {
    let mut s = scene(6, true);
    let full = s.mon_hp();
    let me = s.w.chars[s.id as usize].pos;
    // Sent off at a slant, 40 degrees from the monster: it has to turn to get there.
    let aside = me.step((40u32 * 65536 / 360) as Angle, tiles(3) as i64);
    let slot = s.w.deploy(s.id, s.kind("seeker"), aside, 100, 0).unwrap();
    let mut ticks = 0;
    while s.w.device(slot).is_some() && ticks < 120 {
        s.run(1);
        ticks += 1;
    }
    assert!(ticks < 60, "it reached the monster in {ticks} ticks rather than flying on");
    assert!(s.mon_hp() < full, "and went off on it");
    println!("seeker: sent 40 degrees wide over 6 tiles, hit after {ticks} ticks for {}", full - s.mon_hp());
}
