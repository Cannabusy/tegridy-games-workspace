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
    assert_eq!(content.sets.len(), 77); // Event Horizon got its own effect row (Protocol 107 review)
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
    // An untiered item has its own strength, written in its row (`tools/ut_budgets.py`): by
    // how hard it is to get, never above tier ten. The Unseen drops at danger 18; the Pale
    // Shepherd at danger 3.
    let power = |set: &str| item::item(item::def_gear(content.sets.iter().find(|s| s.id == set).unwrap().pieces[0])).unwrap();
    let ut = power("the-unseen");
    assert_eq!((ut.tier, ut.power(), ut.tier_label()), (item::UT_TIER, 10, "UT".to_string()));
    assert_eq!(power("the-pale-shepherd").power(), 8);
    assert_eq!(power("the-last-lawman").power(), 9);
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
    assert_eq!(w.chars[id as usize].set_count, [0; lw_kernel::set::ON_COUNT]);
}

#[test]
fn a_kill_proc_feeds_itself_only_down_its_chain() {
    // The Black Plague: a poisoned monster that dies leaves contamination. Since S35
    // (2026-12-15) the contamination is a chain (`devices::Chain`): an enemy it infects and
    // kills leaves the chain's next generation (85% as strong), within the chain's limits
    // (`equipment_chains.rs` tests them). Before, what the contamination killed left none and
    // poison kills fed it without end.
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
    let mut live: Vec<_> = w.devices.iter().filter(|d| d.live && d.kind == pool).copied().collect();
    live.sort_by_key(|d| d.gen);
    assert_eq!(live.len(), 2, "it was infected first, so it spreads the chain once more");
    assert_eq!((live[0].gen, live[1].gen), (1, 2));
    assert_eq!(live[0].chain, live[1].chain, "down the same chain, never a new one");
    assert_eq!(live[1].power, (live[0].power as i64 * 85 / 100).max(1) as i32, "85% as strong");
}

#[test]
fn shared_rings_and_sets_fit_every_class() {
    let content = lw_kernel::content::Content::shipped();
    // Twenty shared rings on their own id, each read back as itself.
    let rings: Vec<item::Gear> = (item::UT_RINGS_PER_ID..).map_while(|n| item::ut(item::RING, item::UT_RING_KIND, n)).collect();
    assert_eq!(rings.len(), 21);
    for (n, &g) in rings.iter().enumerate() {
        let it = item::item(g).unwrap();
        assert_eq!((it.id, it.ut_n() as usize, it.untiered(), item::def_gear(item::def_id(g))), (item::UT_RING_ID_2, 20 + n, true, g));
        assert!(PLAYABLE.iter().all(|&c| it.fits(c, item::RING) && item::ut_for(c).contains(&g)), "{} fits everyone", it.name());
    }
    assert_eq!(item::item(rings[0]).unwrap().name(), "Heart of the Mountain");
    // Neither ring id reads past what it holds (the twenty-first shared ring is the Architect's Seal).
    assert!(item::ut(item::RING, item::UT_RING_KIND, 41).is_none());
    // Twelve shared sets: the ring and the armour of the wearer's own kind complete one.
    let shared: Vec<_> = content.sets.iter().filter(|s| s.pieces.len() == 4 && s.thresholds.last().is_some_and(|t| t.pieces == 2)).collect();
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
            // Prospector, Nullguard and Alchemist give utility effects, not stats (S36).
            assert!(both.stats.iter().any(|&v| v > 0) || both.fx.iter().any(|&v| v > 0), "{} gives something", set.name);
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

/// The pieces of a set this class can wear, one a slot, on top of its plain tier-6 gear.
fn wear(w: &mut World, id: u32, set: &lw_kernel::set::SetDef) -> usize {
    let class = w.chars[id as usize].class;
    let mut equip = [item::weapon_in(item::WEAPON_FAMILY[class as usize], 6), item::ability(class, 6), item::armor(class, 6), item::ring(0, 0)];
    let mut worn = 0;
    for &d in &set.pieces {
        let g = item::def_gear(d);
        let it = item::item(g).unwrap();
        if it.fits(class, it.slot) && item::def_id(equip[it.slot as usize]) != d && !set.pieces.contains(&item::def_id(equip[it.slot as usize])) {
            equip[it.slot as usize] = g;
            worn += 1;
        }
    }
    let c = &mut w.chars[id as usize];
    c.equip = equip;
    c.recompute();
    worn
}

/// Austin's integration review, 3: every class set, shared set and ring proc, one by one,
/// on the trigger it names, and not before its count.
#[test]
fn every_proc_fires_on_its_trigger_and_not_before() {
    use lw_kernel::set::{ON_ABILITY, ON_HIT, ON_KILL, ON_MOVE};
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let mut tested = 0;
    for set in content.sets.iter() {
        let Some((need, p)) = set.thresholds.iter().rev().find_map(|t| t.proc.clone().map(|p| (t.pieces, p))) else { continue };
        // Secondary attacks have their own test (`secondary_attacks_fire_on_the_volley_they_name`).
        // Mana procs too (`uniques.rs`).
        if p.on == lw_kernel::set::ON_ATTACK || p.on == lw_kernel::set::ON_MANA {
            continue;
        }
        let kind = content.device_id(&p.device).expect("the proc's device exists");
        // A class that can wear enough of it, and whose own ability does not leave the same device.
        let class = PLAYABLE.iter().copied().find(|&c| {
            let fits = (0..4u8).filter(|&slot| set.pieces.iter().any(|&d| item::item(item::def_gear(d)).is_some_and(|it| it.slot == slot && it.fits(c, slot)))).count();
            // A movement proc (Riftwalker) needs a class whose ability moves it.
            fits >= need as usize && ability_style(c, 0).device != p.device && (p.on != ON_MOVE || ability_style(c, 0).blink > 0)
        });
        let class = class.unwrap_or_else(|| panic!("{}: no class can show its proc", set.name));
        let (mut w, id, mon) = scene_at(class, item::WEAPON_FAMILY[class as usize], if p.on == ON_ABILITY || p.on == ON_MOVE { 40 } else { 15 });
        assert!(wear(&mut w, id, set) >= need as usize, "{} worn by a {}", set.name, lw_kernel::class::class(class).name);
        let live = |w: &World| w.devices.iter().filter(|d| d.live && d.kind == kind).count();
        let mut made = 0;
        let mut first_at = 0;
        let mut events = 0u32;
        match p.on {
            ON_ABILITY | ON_MOVE => {
                let mut held = 0;
                for _ in 0..30 * 90 {
                    let c = &mut w.chars[id as usize];
                    // Press for a few ticks, let go for a few: works for held abilities too.
                    held = (held + 1) % 12;
                    c.input.ability = c.ability_cd == 0 && held < 8;
                    c.input.reach = 16;
                    (c.mp, c.hp) = (c.max_mp(), c.max_hp());
                    let (cd0, before) = (c.ability_cd, live(&w));
                    w.step();
                    if w.chars[id as usize].ability_cd > cd0 {
                        events += 1;
                        if live(&w) > before {
                            made += 1;
                            if first_at == 0 {
                                first_at = events;
                            }
                        }
                    }
                    if events >= p.every as u32 * 2 {
                        break;
                    }
                }
            }
            ON_KILL => {
                for n in 1..=p.every as u32 * 2 {
                    let m = &mut w.monsters[mon as usize];
                    (m.hp, m.respawn_at, m.stun_until) = (1, 0, u32::MAX);
                    m.status = [0; lw_kernel::status::COUNT];
                    if p.status != NO_STATUS {
                        lw_kernel::status::give(&mut m.status, p.status, 300);
                    }
                    let t0 = w.tick;
                    for _ in 0..TICK_HZ * 2 {
                        let c = &mut w.chars[id as usize];
                        c.input.fire = true;
                        c.hp = c.max_hp();
                        w.step();
                        if w.monsters[mon as usize].hp <= 0 {
                            break;
                        }
                    }
                    assert!(w.monsters[mon as usize].hp <= 0, "{}: the monster dies", set.name);
                    events = n;
                    w.chars[id as usize].input.fire = false;
                    w.step();
                    w.step();
                    if w.devices.iter().any(|d| d.live && d.kind == kind && d.born >= t0) {
                        made += 1;
                        if first_at == 0 {
                            first_at = n;
                        }
                    }
                }
            }
            _ => {
                assert_eq!(p.on, ON_HIT);
                // Let the monster loose beside the wearer, who cannot die.
                w.monsters[mon as usize].stun_until = 0;
                let mut hits = w.chars[id as usize].hits_taken;
                for _ in 0..TICK_HZ * 120 {
                    let c = &mut w.chars[id as usize];
                    c.hp = c.max_hp();
                    c.input.fire = false;
                    let before = live(&w);
                    w.monsters[mon as usize].hp = 10_000_000;
                    w.step();
                    let now = w.chars[id as usize].hits_taken;
                    if now != hits {
                        events += now.wrapping_sub(hits) as u32;
                        hits = now;
                    }
                    if live(&w) > before {
                        made += 1;
                        if first_at == 0 {
                            first_at = events;
                        }
                    }
                    if made >= 2 {
                        break;
                    }
                }
            }
        }
        println!("{:<22} {:<13} on {:<7} every {} -> {:<20} first on event {first_at}, {made} left in {events} events", set.name, lw_kernel::class::class(class).name, lw_kernel::set::ON_NAMES[p.on as usize], p.every, p.device);
        assert!(made >= 1, "{}: its device never appeared", set.name);
        if p.on != ON_HIT {
            assert_eq!(first_at, p.every as u32, "{}: first on its count, not before", set.name);
        }
        // Pieces off: the count goes with them.
        let c = &mut w.chars[id as usize];
        c.equip = [item::weapon_in(item::WEAPON_FAMILY[class as usize], 6), item::ability(class, 6), item::armor(class, 6), item::ring(0, 0)];
        c.recompute();
        assert_eq!((c.set_count, c.set_fx, c.set_dmg), ([0; lw_kernel::set::ON_COUNT], [0; lw_kernel::set::FX_COUNT], 0));
        tested += 1;
    }
    println!("{tested} procs tested");
    // Rings: 6 since S36 (Echo Chamber's echo is an attack proc, tested in `equipment_echo.rs`;
    // Black Sun has no proc, a damage bonus on Cursed enemies). Riftwalker counts movement.
    assert_eq!(tested, 20 + 5 + 6 + 18, "class sets, shared sets, rings, Untiered abilities");
}

#[test]
fn ring_effects_do_what_they_say() {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let ring = |key: &str| item::def_gear(content.items.by_key(key).unwrap().def);
    // Endless Circuit: a fifth of an ability's mana comes straight back.
    let spent = |with: bool| {
        let (mut w, id, _) = scene_at(WIZARD, item::STAFF, 40);
        let c = &mut w.chars[id as usize];
        c.equip[3] = if with { ring("ring-endless-circuit") } else { item::ring(0, 0) };
        c.recompute();
        c.mp = c.max_mp();
        let mp0 = c.mp;
        c.input.ability = true;
        c.input.reach = 16;
        w.step();
        mp0 - w.chars[id as usize].mp
    };
    let (plain, circuit) = (spent(false), spent(true));
    println!("Wizard spell: {plain} MP, with Endless Circuit {circuit} MP");
    assert!(plain > 0 && circuit == plain - plain * 20 / 100);
    // Bloodstone: weapon hits heal a little of what they do.
    let healed = |with: bool| {
        let (mut w, id, mon) = scene(WARRIOR, item::SWORD);
        let c = &mut w.chars[id as usize];
        c.equip[3] = if with { ring("ring-bloodstone") } else { item::ring(0, 0) };
        c.recompute();
        c.hp = 1;
        let dealt = fire(&mut w, id, mon, 3).0;
        (w.chars[id as usize].hp - 1, dealt)
    };
    let ((plain, _), (blood, dealt)) = (healed(false), healed(true));
    println!("Warrior, 3 s of hits ({dealt} damage): healed {plain} without, {blood} with Bloodstone");
    assert!(blood > plain && ((blood - plain) as i64) <= dealt * 4 / 100 + 20);
    // Ring of the Hunt: its own effect on elites and bosses since S36 (`equipment_rings.rs`),
    // no longer the Slayer enchantment's bosses only. Last Breath is read as the enchantment
    // it shares code with.
    let (mut w, id, _) = scene(ARCHER, item::BOW);
    let c = &mut w.chars[id as usize];
    c.equip[3] = ring("ring-ring-of-the-hunt");
    c.recompute();
    assert_eq!((c.set_effect(item::Effect::Slayer), c.set_fx[lw_kernel::set::FX_ELITE]), (0, 8));
    c.equip[3] = ring("ring-last-breath");
    c.recompute();
    assert_eq!(c.set_effect(item::Effect::SecondWind), 25);
    // Last Breath, for real: a hit that leaves its wearer low gives a quarter of their health back.
    let (mut w, id, mon) = scene_at(KNIGHT, item::SWORD, 10);
    let c = &mut w.chars[id as usize];
    c.equip[3] = ring("ring-last-breath");
    c.recompute();
    let max = c.max_hp();
    c.hp = max * 31 / 100;
    w.monsters[mon as usize].stun_until = 0;
    let (mut caught, mut low) = (false, max);
    for _ in 0..TICK_HZ * 120 {
        let before = w.chars[id as usize].hp;
        w.step();
        let c = &w.chars[id as usize];
        low = low.min(before);
        if c.hp > before + max * 20 / 100 {
            caught = true;
            println!("Knight at {before} of {max} was hit and Last Breath brought them to {}", c.hp);
            break;
        }
        if c.hp <= 0 {
            break;
        }
    }
    assert!(caught, "Last Breath never caught its wearer (lowest {low} of {max})");
}

/// The ten old Untiered weapons fire their own way (`items.json` `pattern`): each is measured
/// against the tier-8 weapon of its family, in its own class's hands, at two ranges. A
/// sidegrade: none is a plain upgrade at both ranges or useless at both. Numbers go to
/// docs/gameplay.md "Untiered weapons".
#[test]
fn untiered_weapons_fire_their_own_patterns_as_sidegrades() {
    let rows = [(item::SWORD, "sword-crownbreaker"), (item::RIFLE, "rifle-worldsplitter"), (item::BOW, "bow-shattered-sky"), (item::PISTOL, "pistol-paradox"), (item::GREATSWORD, "greatsword-riftreaver"), (item::CROSSBOW, "crossbow-voidstring"), (item::STAFF, "staff-staff-of-the-shattered-veil"), (item::KATANA, "katana-thousand-cuts"), (item::DAGGER, "dagger-riftfang"), (item::WAND, "wand-wand-of-the-last-word"), (item::STAFF, "staff-event-horizon"), (item::GREATSWORD, "greatsword-realitybreaker")];
    let content = lw_kernel::content::Content::shipped();
    for (family, key) in rows {
        let class = item::WEAPON_FAMILY.iter().enumerate().position(|(c, &f)| f == family && PLAYABLE.contains(&(c as u8))).unwrap_or_else(|| (0..CLASS_COUNT).find(|&c| PLAYABLE.contains(&(c as u8)) && item::wields(c as u8, family)).unwrap()) as u8;
        let ut = item::def_gear(content.items.by_key(key).unwrap().def);
        let it = item::item(ut).unwrap();
        assert!(it.untiered() && it.kind == family && lw_shared::itemdef::pattern_of(ut).is_some(), "{key}");
        assert!(item::fires_as_event(class, ut), "{key}: its volleys are events");
        let mut line = format!("{key} ({}):", lw_kernel::class::class(class).name);
        let mut ratios = Vec::new();
        for back in [15, 35] {
            let mut dmg = [0i64; 2];
            for (k, gear) in [item::weapon_in(family, it.power()), ut].into_iter().enumerate() {
                let (mut w, id, mon) = scene_at(class, family, back);
                w.chars[id as usize].equip[0] = gear;
                w.chars[id as usize].recompute();
                let (d, volleys, _, events, _) = fire(&mut w, id, mon, 12);
                assert!(volleys > 0, "{key} fires");
                assert_eq!(events, k == 1 || item::fires_as_event(class, gear), "{key}");
                dmg[k] = d;
            }
            let pct = if dmg[0] > 0 { dmg[1] * 100 / dmg[0] } else if dmg[1] > 0 { 999 } else { 0 };
            line += &format!("  {:.1} tiles {} vs {} ({pct}%)", back as f32 / 10.0, dmg[1], dmg[0]);
            ratios.push(pct);
        }
        println!("{line}");
        assert!(ratios.iter().any(|&r| r >= 60), "{key} is useless at both ranges: {ratios:?}");
        assert!(ratios.iter().all(|&r| r <= 190), "{key} is far too strong: {ratios:?}");
    }
}

/// Nullstone, the Ring of Equilibrium and Summon Power (integration review, item 9).
#[test]
fn resistance_equilibrium_and_summon_power_do_what_they_say() {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let ring = |key: &str| item::def_gear(content.items.by_key(key).unwrap().def);
    let wearing = |class: u8, key: Option<&str>| {
        let (mut w, id, _) = scene_at(class, item::WEAPON_FAMILY[class as usize], 40);
        let c = &mut w.chars[id as usize];
        c.equip[3] = key.map_or(0, ring);
        c.recompute();
        (w, id)
    };
    // Nullstone: an enemy's status effect lasts 40% less; nothing else changes how long.
    let (w, id) = wearing(KNIGHT, Some("ring-nullstone"));
    assert_eq!(w.chars[id as usize].resisted(100), 60);
    let (w, id) = wearing(KNIGHT, None);
    assert_eq!(w.chars[id as usize].resisted(100), 100);

    // Equilibrium (a conversion since S36, 2026-12-15): a quarter of the gap moves from the
    // highest combat stat to the lowest, 12 at most, on top of the ring's own stats; the
    // total stays the same. Before, the lowest climbed half the way and nothing paid for it.
    let (w0, id0) = wearing(KNIGHT, None);
    let (w1, id1) = wearing(KNIGHT, Some("ring-ring-of-equilibrium"));
    let (plain, worn) = (w0.chars[id0 as usize].stats, w1.chars[id1 as usize].stats);
    let own = item::item(ring("ring-ring-of-equilibrium")).unwrap().bonus();
    let with_ring: Vec<i32> = (0..STAT_COUNT).map(|k| plain[k] as i32 + own[k] as i32).collect();
    let lo = (ATT..STAT_COUNT).min_by_key(|&k| (with_ring[k], k)).unwrap();
    let hi = (ATT..STAT_COUNT).min_by_key(|&k| (-with_ring[k], k)).unwrap();
    let lift = ((with_ring[hi] - with_ring[lo]) * 25 / 100).min(12);
    assert!(lift > 0, "a Knight's stats are not all equal");
    for k in ATT..STAT_COUNT {
        assert_eq!(worn[k] as i32, with_ring[k] + if k == lo { lift } else if k == hi { -lift } else { 0 }, "{}", STAT_NAMES[k]);
    }
    assert_eq!((ATT..STAT_COUNT).map(|k| worn[k] as i32).sum::<i32>(), (ATT..STAT_COUNT).map(|k| with_ring[k]).sum::<i32>());
    println!("Equilibrium on a Knight: {} +{lift}, {} -{lift}", STAT_NAMES[lo], STAT_NAMES[hi]);

    // Summon Power: the Ring of the Familiar's 20% is on what a minion or a turret does,
    // and on nothing that neither follows nor fires.
    let power = |key: Option<&str>, device: &str| {
        let (mut w, id) = wearing(SUMMONER, key);
        let at = w.chars[id as usize].pos;
        let slot = w.deploy(id, content.device_id(device).unwrap(), at, 1000, 0).unwrap();
        w.device(slot).unwrap().power
    };
    assert_eq!((power(None, "wisp-minion"), power(Some("ring-ring-of-the-familiar"), "wisp-minion")), (1000, 1200));
    assert_eq!((power(None, "turret"), power(Some("ring-ring-of-the-familiar"), "turret")), (1000, 1200));
    assert_eq!(power(Some("ring-ring-of-the-familiar"), "decoy"), 1000);
}

/// Cast the ability once (waiting out the cooldown first); returns after the tick it went off.
fn cast_once(w: &mut World, id: u32) {
    for _ in 0..30 * 60 {
        let c = &mut w.chars[id as usize];
        (c.mp, c.hp) = (c.max_mp(), c.max_hp());
        c.input.ability = c.ability_cd == 0;
        c.input.reach = 16;
        let cd0 = c.ability_cd;
        w.step();
        if w.chars[id as usize].ability_cd > cd0 {
            w.chars[id as usize].input.ability = false;
            return;
        }
    }
    panic!("the ability never went off");
}

/// Austin's integration review, 3: swapping equipment mid-fight gains nothing. Cooldowns
/// carry over, a proc's count starts again, what an item summoned goes with the item, a set
/// bonus goes with its pieces, and health and mana never sit above their new maximums.
#[test]
fn swapping_equipment_resets_nothing_in_the_players_favour() {
    use lw_kernel::world::Command;
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let by_key = |key: &str| item::def_gear(content.items.by_key(key).unwrap().def);
    let (mut w, id, _) = scene_at(WIZARD, item::STAFF, 40);
    let swap = |w: &mut World, pack: u8, worn: u8| {
        w.command(id, Command::MoveItem { from: item::AT_PACK + pack, to: worn });
        w.step();
    };

    // 1. The ability's cooldown is the character's, not the item's: another spellbook does
    //    not make it ready.
    let c = &mut w.chars[id as usize];
    let book = c.equip[1];
    c.pack[0] = item::ability(WIZARD, 2);
    cast_once(&mut w, id);
    let cd = w.chars[id as usize].ability_cd;
    assert!(cd > 30, "a cooldown to carry: {cd}");
    swap(&mut w, 0, 1);
    assert_eq!(w.chars[id as usize].equip[1], item::ability(WIZARD, 2));
    assert_eq!(w.chars[id as usize].ability_cd, cd - 1, "one tick passed, nothing more");
    swap(&mut w, 0, 1);
    assert_eq!(w.chars[id as usize].equip[1], book);

    // 2. Nor the weapon's: a second staff cannot fire before the first one's pause is over.
    w.chars[id as usize].pack[1] = item::weapon_in(item::STAFF, 3);
    let shots0 = w.chars[id as usize].shots;
    w.chars[id as usize].input.fire = true;
    w.step();
    assert_eq!(w.chars[id as usize].shots, shots0 + 1);
    let wait = w.chars[id as usize].fire_cd;
    assert!(wait >= 512, "more than a tick to wait: {wait}");
    swap(&mut w, 1, 0);
    assert_eq!(w.chars[id as usize].shots, shots0 + 1, "the swap fired nothing");
    w.chars[id as usize].input.fire = false;

    // 3. A proc's count starts again when its item comes off: Echo Chamber echoes every
    //    fourth weapon attack (since S36; it was every second cast), and three attacks before
    //    a swap are not kept for after it.
    let echoes = |w: &World| w.volleys.iter().filter(|v| v.owner == id && v.flags & lw_kernel::world::devices::V_DEVICE != 0).count();
    let attack = |w: &mut World| {
        let shots = w.chars[id as usize].shots;
        for _ in 0..TICK_HZ * 2 {
            w.chars[id as usize].input.fire = true;
            w.step();
            if w.chars[id as usize].shots > shots {
                break;
            }
        }
        w.chars[id as usize].input.fire = false;
        // Long enough for an echo (5 ticks) to fly, not for it to land and go.
        for _ in 0..6 {
            w.step();
        }
    };
    w.chars[id as usize].equip[3] = by_key("ring-echo-chamber");
    w.chars[id as usize].pack[2] = item::ring(0, 0);
    w.chars[id as usize].recompute();
    for _ in 0..3 {
        attack(&mut w);
    }
    assert_eq!(echoes(&w), 0, "three attacks of four");
    swap(&mut w, 2, 3);
    swap(&mut w, 2, 3);
    assert_eq!(w.chars[id as usize].equip[3], by_key("ring-echo-chamber"));
    for _ in 0..3 {
        attack(&mut w);
    }
    assert_eq!(echoes(&w), 0, "the count began again with the ring back on");
    attack(&mut w);
    assert_eq!(echoes(&w), 1, "and the fourth attack after that echoes");

    // 4. What an item summoned goes when the item does: the Ring of the Familiar's wisp.
    let wisp = content.device_id("wisp-minion").unwrap();
    let wisps = |w: &World| w.devices.iter().filter(|d| d.live && d.kind == wisp && d.owner == id).count();
    w.chars[id as usize].equip[3] = by_key("ring-ring-of-the-familiar");
    w.chars[id as usize].recompute();
    for _ in 0..4 {
        cast_once(&mut w, id);
    }
    assert_eq!(wisps(&w), 1);
    w.chars[id as usize].pack[2] = item::ring(0, 0);
    swap(&mut w, 2, 3);
    w.step();
    assert_eq!(wisps(&w), 0, "the wisp left with the ring");
    // And a ring put on gives no wisp for free.
    swap(&mut w, 2, 3);
    w.step();
    assert_eq!(wisps(&w), 0);

    // 5. Health and mana never stay above a maximum that dropped.
    let c = &mut w.chars[id as usize];
    c.equip[3] = item::ring(HP as u8, 5);
    c.pack[2] = item::ring(MP as u8, 5);
    c.recompute();
    (c.hp, c.mp) = (c.max_hp(), c.max_mp());
    let (hp_ring, mp_plain) = (c.max_hp(), c.max_mp());
    swap(&mut w, 2, 3);
    let c = &w.chars[id as usize];
    assert!(c.max_hp() < hp_ring && c.hp == c.max_hp(), "health came down with its maximum");
    assert!(c.max_mp() > mp_plain && c.mp == mp_plain, "and the new mana is not handed over full");
}

/// Enchantments that trigger on a kill or on a hit taken (integration review, item 9).
#[test]
fn enchantments_trigger_on_a_kill_and_on_a_hit_taken() {
    use lw_kernel::item::{Ench, Mods};
    use lw_kernel::status::{ARMORED, BERSERK};
    let with = |g: item::Gear, kind: u8, grade: u8| {
        let mut ench = [Ench::default(); item::MAX_ENCHANTS];
        ench[0] = Ench { kind, grade };
        item::plain_gear(g) | Mods { rarity: 1, ench, variant: 0, ext: 0 }.pack()
    };
    let named = |name: &str| item::ENCHANTS.iter().position(|e| e.name == name).unwrap() as u8;
    assert_eq!((named("Bloodlust"), named("Reaping")), (80, 84), "kinds are saved: never renumber");
    // The eight kinds before them stay blank: a Divine weapon of families 8-15 holds one.
    assert!((72..80).all(|k| item::ENCHANTS[k].name.is_empty()));

    // A kill: Berserk for 3 s (Bloodlust II on the weapon), 4% health back (Reaping IV on
    // the ring).
    let (mut w, id, mon) = scene_at(KNIGHT, item::SWORD, 15);
    let c = &mut w.chars[id as usize];
    c.equip[0] = with(item::weapon_in(item::SWORD, 6), named("Bloodlust"), 2);
    c.equip[3] = with(item::ring(DEF as u8, 2), named("Reaping"), 4);
    // At the top level, so the kill's experience changes nothing.
    c.level = MAX_LEVEL;
    c.recompute();
    c.hp = c.max_hp() / 2;
    let (hp0, max) = (c.hp, c.max_hp());
    assert_eq!(c.smask() & 1 << BERSERK, 0);
    w.monsters[mon as usize].hp = 1;
    for _ in 0..60 {
        w.chars[id as usize].input.fire = true;
        w.step();
        if w.monsters[mon as usize].respawn_at != 0 {
            break;
        }
    }
    assert!(w.monsters[mon as usize].respawn_at != 0, "the monster died");
    let c = &w.chars[id as usize];
    assert!(c.smask() & 1 << BERSERK != 0, "Berserk from the kill");
    assert_eq!(c.hp, hp0 + max * 4 / 100, "4% of {max} back");
    let left = c.status[BERSERK as usize];
    assert!((80..=90).contains(&left), "about 3 s of it: {left} ticks");

    // A hit that hurts: Armored for 2 s (Ironhide II on the armour), then not again for 10 s
    // however often the wearer is hit.
    let (mut w, id, mon) = scene_at(KNIGHT, item::SWORD, 15);
    let c = &mut w.chars[id as usize];
    c.equip[2] = with(item::armor(KNIGHT, 3), named("Ironhide"), 2);
    c.recompute();
    w.monsters[mon as usize].stun_until = 0;
    let mut first = 0;
    let mut armored_ticks = 0;
    for t in 0..30 * 9 {
        let c = &mut w.chars[id as usize];
        c.hp = c.max_hp();
        w.step();
        let c = &w.chars[id as usize];
        if c.smask() & 1 << ARMORED != 0 {
            armored_ticks += 1;
            if first == 0 {
                first = t;
            }
        }
    }
    let c = &w.chars[id as usize];
    assert!(c.hits_taken >= 3, "the monster hit it {} times", c.hits_taken);
    assert!(first > 0 && (55..=62).contains(&armored_ticks), "Armored once, for 2 s, in 9 s of hits: {armored_ticks} ticks");
}

/// Secondary attacks (`set::ON_ATTACK`): a weapon with its own effect leaves a device on
/// every so many of its volleys, and on none before.
#[test]
fn secondary_attacks_fire_on_the_volley_they_name() {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    // Attack procs that leave a device (Echo Chamber's echo is `equipment_echo.rs`'s).
    let rows: Vec<_> = content.sets.iter().filter(|s| s.thresholds.iter().any(|b| b.proc.as_ref().map_or(false, |p| p.on == lw_kernel::set::ON_ATTACK && p.echo_ticks == 0))).collect();
    assert_eq!(rows.len(), 5);
    for set in rows {
        let p = set.thresholds[0].proc.clone().unwrap();
        let gear = item::def_gear(set.pieces[0]);
        let class = (0..CLASS_COUNT as u8).find(|&c| item::WEAPON_FAMILY[c as usize] == item::item(gear).unwrap().kind).unwrap();
        let (mut w, id, _) = scene_at(class, item::WEAPON_FAMILY[class as usize], 40);
        let c = &mut w.chars[id as usize];
        c.equip[0] = gear;
        c.recompute();
        assert!(c.set_attack);
        let (mut made, mut first) = (0, 0);
        let mut seen = 0;
        for _ in 0..30 * 20 {
            w.chars[id as usize].input.fire = true;
            let before = w.chars[id as usize].shots;
            // Its own devices only: the Overgrown dungeons keep objective devices (DUNG-007).
            let live = w.devices.iter().filter(|d| d.live && d.owner == id).count();
            w.step();
            seen += (w.chars[id as usize].shots - before) as u32;
            if w.devices.iter().filter(|d| d.live && d.owner == id).count() > live {
                made += 1;
                if first == 0 {
                    first = seen;
                }
            }
        }
        assert_eq!(first, p.every as u32, "{}", set.id);
        assert!(made >= 3);
        println!("{:<26} every {} volleys -> {} ({} in 20 s of {} volleys)", set.id, p.every, p.device, made, seen);
    }
}
