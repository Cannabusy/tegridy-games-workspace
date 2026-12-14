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

// ---- Sets and untiered items --------------------------------------------------------------

fn set_gear(w: &World, id: &str) -> [item::Gear; 4] {
    let set = w.content.sets.iter().find(|s| s.id == id).expect("the set exists");
    let mut out = [0; 4];
    for &d in &set.pieces {
        let g = item::def_gear(d);
        out[item::item(g).unwrap().slot as usize] = g;
    }
    out
}

#[test]
fn every_class_has_one_set_it_can_wear_whole() {
    let content = lw_kernel::content::Content::shipped();
    assert_eq!(content.sets.len(), 32);
    for &c in PLAYABLE.iter() {
        let whole: Vec<&str> = content
            .sets
            .iter()
            .filter(|s| s.pieces.len() == 4 && s.pieces.iter().all(|&d| item::item(item::def_gear(d)).is_some_and(|it| it.untiered() && it.fits(c, it.slot))))
            .map(|s| s.id.as_str())
            .collect();
        assert!(!whole.is_empty(), "{} has no set", class(c).name);
        println!("{:<13} {}", class(c).name, whole.join(", "));
    }
    // An untiered item is a sidegrade: it counts as tier 8 (ability 6), not as a tier above ten.
    let ut = item::item(item::def_gear(content.sets[0].pieces[0])).unwrap();
    assert_eq!((ut.tier, ut.power(), ut.tier_label()), (item::UT_TIER, 8, "UT".to_string()));
}

#[test]
fn set_bonuses_follow_what_is_worn() {
    let (mut w, id, _) = scene(WARRIOR, item::SWORD);
    let gear = set_gear(&w, "the-iron-legion");
    let plain = [item::weapon_in(item::SWORD, 8), item::ability(WARRIOR, 6), item::armor(WARRIOR, 8), item::ring(0, 0)];
    let mut read = |worn: usize| {
        let c = &mut w.chars[id as usize];
        for s in 0..4 {
            c.equip[s] = if s < worn { gear[s] } else { plain[s] };
        }
        c.recompute();
        (c.stats[ATT], c.stats[DEF], c.set_dmg)
    };
    let (none, one, two, three, four) = (read(0), read(1), read(2), read(3), read(4));
    println!("Iron Legion, pieces worn 0-4 (ATT, DEF, weapon damage %): {none:?} {one:?} {two:?} {three:?} {four:?}");
    assert_eq!(one.2, 0);
    assert_eq!((two.0 - one.0, two.2), (4, 0), "two pieces: ATT +4");
    assert_eq!(three.0 - two.0, 3, "three pieces add ATT +3 to that");
    assert_eq!(four.2, 5, "four pieces: weapon damage +5%");
    // Taking pieces off again leaves nothing behind, however often it is done.
    for _ in 0..3 {
        assert_eq!((read(4), read(2), read(0)), (four, two, none));
    }
}

#[test]
fn a_full_set_leaves_its_device_on_the_cast_it_names() {
    // The Last Astronomer: every third spell leaves an echo that bursts a second later.
    let (mut w, id, mon) = scene_at(WIZARD, item::STAFF, 40);
    w.chars[id as usize].equip = set_gear(&w, "the-last-astronomer");
    w.chars[id as usize].recompute();
    let echo = w.content.device_id("set-echo").unwrap();
    let (mut casts, mut echoes, mut at_cast) = (0, 0, Vec::new());
    let hp0 = w.monsters[mon as usize].hp;
    for t in 0..30 * 40 {
        let c = &mut w.chars[id as usize];
        let ready = c.ability_cd == 0;
        c.input.ability = ready && t % 2 == 0;
        c.input.reach = 16;
        c.mp = c.max_mp();
        let before = w.devices.iter().filter(|d| d.live && d.kind == echo).count();
        let cd0 = w.chars[id as usize].ability_cd;
        w.step();
        if w.chars[id as usize].ability_cd > cd0 {
            casts += 1;
            let now = w.devices.iter().filter(|d| d.live && d.kind == echo).count();
            if now > before {
                echoes += 1;
                at_cast.push(casts);
            }
        }
        if casts >= 9 {
            break;
        }
    }
    println!("Last Astronomer: {casts} casts, {echoes} echoes, on casts {at_cast:?}, monster lost {}", hp0 - w.monsters[mon as usize].hp);
    assert_eq!((casts, echoes, at_cast), (9, 3, vec![3, 6, 9]));
    // One piece off: no more echoes.
    w.chars[id as usize].equip[3] = 0;
    w.chars[id as usize].recompute();
    assert_eq!(w.chars[id as usize].set_count, 0);
}

#[test]
fn a_kill_proc_never_feeds_itself() {
    // The Black Plague: a poisoned monster that dies leaves contamination; what the
    // contamination kills leaves none.
    let (mut w, id, mon) = scene(ASSASSIN, item::DAGGER);
    w.chars[id as usize].equip = set_gear(&w, "the-black-plague");
    w.chars[id as usize].recompute();
    let pool = w.content.device_id("set-contamination").unwrap();
    let pools = |w: &World| w.devices.iter().filter(|d| d.live && d.kind == pool).count();
    // Not poisoned: nothing.
    w.monsters[mon as usize].hp = 1;
    fire(&mut w, id, mon, 1);
    assert!(w.monsters[mon as usize].hp <= 0 && pools(&w) == 0, "an unpoisoned kill leaves nothing");
    // Poisoned: one pool where it fell.
    let (mut w, id, mon) = scene(ASSASSIN, item::DAGGER);
    w.chars[id as usize].equip = set_gear(&w, "the-black-plague");
    w.chars[id as usize].recompute();
    w.monsters[mon as usize].hp = 1;
    lw_kernel::status::give(&mut w.monsters[mon as usize].status, lw_kernel::status::POISONED, 300);
    for _ in 0..TICK_HZ {
        w.chars[id as usize].input.fire = true;
        w.step();
        if pools(&w) > 0 {
            break;
        }
    }
    assert_eq!(pools(&w), 1, "a poisoned kill leaves one pool");
    // A second monster, poisoned and nearly dead, stands in the pool: the pool kills it,
    // and no second pool appears.
    let at = w.devices.iter().find(|d| d.live && d.kind == pool).unwrap().pos;
    let other = (0..w.monsters.len() as u32).find(|&i| i != mon && w.monsters[i as usize].respawn_at == 0 && !w.content.monster(w.monsters[i as usize].kind).boss).unwrap();
    let m = &mut w.monsters[other as usize];
    (m.pos, m.hp, m.stun_until) = (at, 1, u32::MAX);
    lw_kernel::status::give(&mut m.status, lw_kernel::status::POISONED, 300);
    w.chars[id as usize].input.fire = false;
    for _ in 0..TICK_HZ {
        w.chars[id as usize].input.fire = false;
        w.step();
    }
    assert!(w.monsters[other as usize].hp <= 0, "the pool killed it");
    assert_eq!(pools(&w), 1, "and left no pool of its own");
}

#[test]
fn shared_rings_and_sets_fit_every_class() {
    let content = lw_kernel::content::Content::shipped();
    // Twenty shared rings on their own id, each read back as itself.
    let rings: Vec<item::Gear> = (item::UT_RINGS_PER_ID..).map_while(|n| item::ut(item::RING, item::UT_RING_KIND, n)).collect();
    assert_eq!(rings.len(), 20);
    for (n, &g) in rings.iter().enumerate() {
        let it = item::item(g).unwrap();
        assert_eq!((it.id, it.ut_n() as usize, it.untiered(), item::def_gear(item::def_id(g))), (item::UT_RING_ID_2, 20 + n, true, g));
        assert!(PLAYABLE.iter().all(|&c| it.fits(c, item::RING) && item::ut_for(c).contains(&g)), "{} fits everyone", it.name());
    }
    assert_eq!(item::item(rings[0]).unwrap().name(), "Heart of the Mountain");
    // The first ring id does not read past its twenty.
    assert!(item::ut(item::RING, item::UT_RING_KIND, 40).is_none());
    // Twelve shared sets: the ring and the armour of the wearer's own kind complete one.
    let shared: Vec<_> = content.sets.iter().filter(|s| s.thresholds.last().is_some_and(|t| t.pieces == 2)).collect();
    assert_eq!(shared.len(), 12);
    for &c in PLAYABLE.iter() {
        let (mut w, id, _) = scene(c, item::WEAPON_FAMILY[c as usize]);
        for set in &shared {
            let mine: Vec<item::Gear> = set.pieces.iter().map(|&d| item::def_gear(d)).filter(|&g| item::item(g).is_some_and(|it| it.fits(c, it.slot))).collect();
            assert_eq!(mine.len(), 2, "{} wears two of {}", class(c).name, set.name);
            let ch = &mut w.chars[id as usize];
            let plain = [ch.equip[0], ch.equip[1], item::armor(c, 8), item::ring(0, 0)];
            ch.equip = plain;
            ch.recompute();
            let before = ch.stats;
            ch.equip[item::ARMOR as usize] = *mine.iter().find(|&&g| item::item(g).unwrap().slot == item::ARMOR).unwrap();
            ch.recompute();
            let armour_only = ch.stats;
            ch.equip[item::RING as usize] = *mine.iter().find(|&&g| item::item(g).unwrap().slot == item::RING).unwrap();
            ch.recompute();
            let both = lw_kernel::set::bonus(&ch.equip);
            assert_eq!(both.worn.iter().map(|w| w.1).max(), Some(2));
            assert!(both.stats.iter().any(|&v| v > 0), "{} gives something", set.name);
            // Untiered armour counts as tier 8: alone it changes nothing against tier 8 armour.
            assert_eq!(armour_only, before, "{} armour alone on a {}", set.name, class(c).name);
            assert!(ch.stats.iter().all(|&v| v < 5_000));
            assert_eq!(lw_kernel::set::of(item::def_id(mine[0])).map(|o| o.2), Some(2));
        }
    }
    // Two pieces of a class set and a whole shared set work together.
    let (mut w, id, _) = scene(WARRIOR, item::SWORD);
    let legion = set_gear(&w, "the-iron-legion");
    let vanguard = content.sets.iter().find(|s| s.id == "iron-vanguard").unwrap();
    let plate = vanguard.pieces.iter().map(|&d| item::def_gear(d)).find(|&g| item::item(g).unwrap().fits(WARRIOR, item::ARMOR) && item::item(g).unwrap().slot == item::ARMOR).unwrap();
    let ring = vanguard.pieces.iter().map(|&d| item::def_gear(d)).find(|&g| item::item(g).unwrap().slot == item::RING).unwrap();
    let ch = &mut w.chars[id as usize];
    ch.equip = [legion[0], legion[1], plate, ring];
    ch.recompute();
    let b = lw_kernel::set::bonus(&ch.equip);
    println!("Warrior, Iron Legion 2 + Iron Vanguard 2: set stats {:?}, ATT {} DEF {} HP {}", b.stats, ch.stats[ATT], ch.stats[DEF], ch.max_hp());
    assert_eq!((b.stats[ATT], b.stats[DEF], b.worn.len()), (4, 8, 2));
    // Glass Halo costs defence but never takes it below nothing.
    let halo = rings[2];
    let (mut w, id, _) = scene(WIZARD, item::STAFF);
    let ch = &mut w.chars[id as usize];
    ch.equip = [ch.equip[0], ch.equip[1], 0, halo];
    ch.recompute();
    println!("Wizard, no armour, Glass Halo: ATT {} DEF {}", ch.stats[ATT], ch.stats[DEF]);
    assert!(ch.stats[DEF] < 100);
}
