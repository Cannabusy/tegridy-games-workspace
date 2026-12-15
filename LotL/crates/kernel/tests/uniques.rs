//! The six unique rewards, restored to their approved identities (Austin's Protocol 107
//! review, 2026-12-14, section 3; identities in docs/integration-review-3-2026-12-14.md):
//! contagion that spreads a limited number of times, a singularity at the end of converging
//! shots, delayed fractures, a temporal anomaly that controls and exposes, a pulse built from
//! mana spent, and weaker ability echoes on a strict cooldown. Numbers are provisional; these
//! tests pin what each does, that it is the server's doing, and that nothing chains.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::fx::*;
use lw_kernel::item;
use lw_kernel::status;
use lw_kernel::world::{Kind, World};
use std::sync::Arc;

/// The unique's piece, and a class that can wear it.
fn unique(content: &lw_kernel::content::Content, effect: &str) -> (item::Gear, u8, u8) {
    let set = content.sets.iter().find(|s| s.id == effect).expect("the effect row exists");
    let g = item::def_gear(set.pieces[0]);
    let it = item::item(g).unwrap();
    let class = PLAYABLE.iter().copied().find(|&c| it.fits(c, it.slot)).expect("a class wears it");
    (g, class, it.slot)
}

/// A world with one character of `class` wearing `gear`, two tiles west of a lone, held,
/// unkillable monster in the open. Returns the world, the character and the monster.
fn scene(class: u8, gear: item::Gear, slot: u8) -> (World, u32, u32) {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
    let id = w.add_character(Kind::Visitor, 22, class);
    w.set_online(id, true);
    let mon = (0..w.monsters.len())
        .find(|&i| {
            let m = &w.monsters[i];
            let (west, east) = (V2::new(m.pos.x - tiles(10), m.pos.y), V2::new(m.pos.x + tiles(10), m.pos.y));
            let alone = w.monsters.iter().filter(|o| o.respawn_at == 0 && o.pos.dist2(m.pos) < (tiles(16) as i64).pow(2)).count() == 1;
            m.respawn_at == 0 && !content.monster(m.kind).boss && alone && w.terrain.line_open(west, east, tenths(5), true) && !w.in_town(west) && !w.in_town(east)
        })
        .expect("a lone monster with open ground beside it") as u32;
    let at = w.monsters[mon as usize].pos;
    (w.monsters[mon as usize].stun_until, w.monsters[mon as usize].hp) = (u32::MAX, 10_000_000);
    let c = &mut w.chars[id as usize];
    c.equip = [item::weapon_in(item::WEAPON_FAMILY[class as usize], 6), item::ability(class, 6), item::armor(class, 6), item::ring(0, 0)];
    c.equip[slot as usize] = gear;
    c.recompute();
    c.pos = V2::new(at.x - tiles(2), at.y);
    c.input.aim = 0;
    (w, id, mon)
}

/// Another living, ordinary monster, moved to `at`, held, with `hp`.
fn bring(w: &mut World, not: &[u32], at: V2, hp: i32) -> u32 {
    let content = w.content.clone();
    let i = (0..w.monsters.len() as u32).find(|&i| !not.contains(&i) && w.monsters[i as usize].respawn_at == 0 && !content.monster(w.monsters[i as usize].kind).boss).unwrap();
    let m = &mut w.monsters[i as usize];
    (m.pos, m.hp, m.stun_until, m.target) = (at, hp, u32::MAX, u32::MAX);
    m.status = [0; status::COUNT];
    i
}

fn device(w: &World, id: &str) -> u16 {
    w.content.device_id(id).unwrap_or_else(|| panic!("device {id}"))
}

/// Vial of Black Rot: an enemy killed while Poisoned spreads Black Rot where it fell; what
/// the rot kills spreads it again, three times from the first at most, then it stops.
#[test]
fn black_rot_spreads_three_times_and_stops() {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let (gear, class, slot) = unique(&content, "effect-vial-of-black-rot");
    let (mut w, id, a) = scene(class, gear, slot);
    let rot = device(&w, "ut-black-rot");
    let at = w.monsters[a as usize].pos;
    // A line east of the first: each two tiles from the last, so each rot reaches only the next.
    let mut line = vec![a];
    for k in 1..=4 {
        let m = bring(&mut w, &line, V2::new(at.x + tiles(2) * k, at.y), 1);
        line.push(m);
    }
    w.monsters[a as usize].hp = 1;
    status::give(&mut w.monsters[a as usize].status, status::POISONED, 300);
    let mut born = std::collections::BTreeSet::new();
    for t in 0..TICK_HZ * 4 {
        w.chars[id as usize].input.fire = t < TICK_HZ;
        let c = &mut w.chars[id as usize];
        c.hp = c.max_hp();
        w.step();
        for (k, d) in w.devices.iter().enumerate().filter(|(_, d)| d.live && d.kind == rot) {
            born.insert((k, d.born, d.gen));
        }
    }
    let dead: Vec<bool> = line.iter().map(|&m| w.monsters[m as usize].hp <= 0).collect();
    let gens: Vec<u8> = born.iter().map(|b| b.2).collect();
    println!("rot devices (slot, born, spread): {born:?}; dead {dead:?}");
    assert_eq!(gens, vec![1, 2, 3], "spread once from the first kill, then twice more");
    assert_eq!(dead, vec![true, true, true, true, false], "the third rot kills the fourth enemy, which spreads no further");
}

/// Black Rot never starts from a kill of an enemy that was not Poisoned, and a device that
/// does not spread still never feeds a kill proc (the old rule).
#[test]
fn black_rot_needs_poison() {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let (gear, class, slot) = unique(&content, "effect-vial-of-black-rot");
    let (mut w, id, a) = scene(class, gear, slot);
    let rot = device(&w, "ut-black-rot");
    w.monsters[a as usize].hp = 1;
    for _ in 0..TICK_HZ * 2 {
        w.chars[id as usize].input.fire = true;
        w.step();
    }
    assert!(w.monsters[a as usize].hp <= 0);
    assert_eq!(w.devices.iter().filter(|d| d.live && d.kind == rot).count(), 0);
}

/// Event Horizon: every fourth volley leaves a Singularity where the converging bolts end,
/// far out, not at the wearer; it draws ordinary enemies in, never bosses, never through a
/// wall, and hurts them.
#[test]
fn event_horizon_leaves_a_singularity_at_its_reach_that_draws_enemies_in() {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let (gear, class, slot) = unique(&content, "effect-event-horizon");
    let (mut w, id, _) = scene(class, gear, slot);
    let sing = device(&w, "ut-singularity");
    let start = w.chars[id as usize].pos;
    let mut volleys = 0;
    let mut first = None;
    for _ in 0..TICK_HZ * 10 {
        w.chars[id as usize].input.fire = true;
        let before = w.chars[id as usize].shots;
        w.step();
        volleys += w.chars[id as usize].shots - before;
        if let Some(d) = w.devices.iter().find(|d| d.live && d.kind == sing) {
            first.get_or_insert((volleys, d.pos));
        }
    }
    let (on, pos) = first.expect("a singularity appeared");
    assert_eq!(on, 4, "on the fourth volley");
    let far = (pos.dist2(start) as f64).sqrt() / ONE as f64;
    println!("singularity {far:.1} tiles out");
    assert!(far > 4.0, "at the end of the bolts' reach, not at the wearer ({far:.1} tiles)");
    // Drawn in: a monster two tiles from a fresh singularity is nearer after a second.
    let (mut w, id, mon) = scene(class, gear, slot);
    let at = w.monsters[mon as usize].pos;
    let other = bring(&mut w, &[mon], V2::new(at.x + tiles(2), at.y), 10_000_000);
    let slot_d = w.deploy(id, sing, at, 1000, item::def_id(gear)).expect("placed");
    let d0 = w.monsters[other as usize].pos.dist2(at);
    let hp0 = w.monsters[other as usize].hp;
    for _ in 0..TICK_HZ {
        w.step();
    }
    let d1 = w.monsters[other as usize].pos.dist2(at);
    assert!(w.devices[slot_d as usize].live || d1 < d0);
    assert!(d1 < d0, "drawn toward the middle");
    assert!(w.monsters[other as usize].hp < hp0, "and hurt");
}

/// Realitybreaker: every third swing leaves a Dimensional Fracture at the end of the swing.
/// It does nothing for half a second (players see it coming), then hurts what stands in it
/// and breaks its armour.
#[test]
fn realitybreaker_fractures_open_late_and_break_armour() {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let (gear, class, slot) = unique(&content, "effect-realitybreaker");
    let (mut w, id, mon) = scene(class, gear, slot);
    let frac = device(&w, "ut-dimensional-fracture");
    let at = w.monsters[mon as usize].pos;
    w.deploy(id, frac, at, 1000, item::def_id(gear)).expect("placed");
    let hp0 = w.monsters[mon as usize].hp;
    for _ in 0..15 {
        w.step();
    }
    assert_eq!(w.monsters[mon as usize].hp, hp0, "nothing while it opens");
    for _ in 0..3 {
        w.step();
    }
    assert!(w.monsters[mon as usize].hp < hp0, "then it hurts");
    assert!(status::has(status::mask(&w.monsters[mon as usize].status), status::ARMOR_BROKEN), "and breaks armour");
    // On the third swing.
    let (mut w, id, _) = scene(class, gear, slot);
    let (mut swings, mut first) = (0, 0);
    for _ in 0..TICK_HZ * 6 {
        w.chars[id as usize].input.fire = true;
        let (before, n) = (w.chars[id as usize].shots, w.devices.iter().filter(|d| d.live && d.kind == frac).count());
        w.step();
        swings += w.chars[id as usize].shots - before;
        if first == 0 && w.devices.iter().filter(|d| d.live && d.kind == frac).count() > n {
            first = swings;
        }
    }
    assert_eq!(first, 3);
}

/// The Origin: every second cast leaves a Temporal Anomaly. Ordinary enemies in it are
/// slowed in time and exposed; a boss is only exposed (vulnerable), never controlled.
#[test]
fn the_origin_controls_enemies_and_exposes_bosses() {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let (gear, class, slot) = unique(&content, "effect-the-origin");
    let (mut w, id, mon) = scene(class, gear, slot);
    let anomaly = device(&w, "ut-temporal-anomaly");
    let at = w.monsters[mon as usize].pos;
    let boss = (0..w.monsters.len() as u32).find(|&i| w.monsters[i as usize].respawn_at == 0 && content.monster(w.monsters[i as usize].kind).boss).expect("a boss");
    let b = &mut w.monsters[boss as usize];
    (b.pos, b.stun_until, b.hp) = (V2::new(at.x, at.y + tiles(1)), u32::MAX, 10_000_000);
    w.deploy(id, anomaly, at, 1000, item::def_id(gear)).expect("placed");
    for _ in 0..3 {
        w.step();
    }
    let has = |w: &World, m: u32, s: u8| status::has(status::mask(&w.monsters[m as usize].status), s);
    assert!(has(&w, mon, status::TEMPORAL_SLOW) && has(&w, mon, status::EXPOSED), "an ordinary enemy is controlled and exposed");
    assert!(!has(&w, boss, status::TEMPORAL_SLOW) && has(&w, boss, status::EXPOSED), "a boss is exposed, not controlled");
}

/// Mantle of Creation: every 300 mana spent on abilities releases a Pulse of Creation that
/// heals and armours the wearer and allies near; what is spent carries over, and taking the
/// robe off empties it.
#[test]
fn mantle_of_creation_pulses_on_mana_spent() {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let (gear, class, slot) = unique(&content, "effect-mantle-of-creation");
    let (mut w, id, _) = scene(class, gear, slot);
    let pulse = device(&w, "ut-creation-pulse");
    let (mut spent, mut at_spent) = (0i64, None);
    for _ in 0..TICK_HZ * 60 {
        let c = &mut w.chars[id as usize];
        c.input.ability = c.ability_cd == 0;
        c.input.reach = 16;
        c.hp = c.max_hp() / 2;
        let mp0 = c.mp;
        let n = w.devices.iter().filter(|d| d.live && d.kind == pulse).count();
        w.step();
        let c = &w.chars[id as usize];
        if c.mp < mp0 {
            spent += (mp0 - c.mp) as i64;
        }
        w.chars[id as usize].mp = w.chars[id as usize].max_mp();
        if w.devices.iter().filter(|d| d.live && d.kind == pulse).count() > n {
            at_spent = Some(spent);
            break;
        }
    }
    let at_spent = at_spent.expect("a pulse after enough mana");
    println!("pulse after {at_spent} mana spent");
    assert!(at_spent >= 300, "not before 300 mana");
    for _ in 0..3 {
        w.step();
    }
    let c = &w.chars[id as usize];
    assert!(status::has(c.smask(), status::ARMORED), "armoured by it");
    assert!(c.mana_spent < 300);
    // Off: the count empties.
    let c = &mut w.chars[id as usize];
    c.equip[slot as usize] = item::armor(class, 6);
    c.recompute();
    assert_eq!(c.mana_spent, 0);
}

/// Architect's Seal: an ability echo at 40% on a strict four-second cooldown. Casting as
/// fast as the ability allows never makes more than one echo in four seconds, and an echo
/// (a device) never makes another.
#[test]
fn architects_seal_echoes_on_a_strict_cooldown() {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let (gear, class, slot) = unique(&content, "effect-architect-s-seal");
    // A class whose own ability leaves no Architect's Echo, casting as often as it can.
    let (mut w, id, _) = scene(class, gear, slot);
    let echo = device(&w, "ut-architect-echo");
    let mut births = Vec::new();
    let mut casts = 0;
    for _ in 0..TICK_HZ * 20 {
        let c = &mut w.chars[id as usize];
        // As fast as anything could ever let it cast: the cooldown wiped every other tick.
        (c.mp, c.hp) = (c.max_mp(), c.max_hp());
        if w.tick % 2 == 0 {
            c.ability_cd = 0;
        }
        c.input.ability = c.ability_cd == 0;
        c.input.reach = 16;
        let cd0 = c.ability_cd;
        w.step();
        if w.chars[id as usize].ability_cd > cd0 {
            casts += 1;
        }
        for d in w.devices.iter().filter(|d| d.live && d.kind == echo) {
            if !births.contains(&d.born) {
                births.push(d.born);
            }
        }
    }
    births.sort();
    println!("{casts} casts in 20 s, echoes at ticks {births:?}");
    assert!(births.len() >= 2, "it echoes");
    assert!(births.windows(2).all(|p| p[1] - p[0] >= 120), "never twice in four seconds");
    assert!(births.len() <= 20 * TICK_HZ as usize / 120 + 1);
    assert!(casts as usize > 4 * births.len(), "the cooldown, not the ability, held it back ({casts} casts)");
}

/// Every one of the six reads in its tooltip as what it does.
#[test]
fn the_six_say_what_they_do() {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let name = |id: &str| content.device_id(id).map_or(id.to_string(), |k| content.device(k).name.clone());
    for (effect, words) in [
        // The chain limits since S35 (2026-12-15).
        ("effect-vial-of-black-rot", "Every kill of a Poisoned enemy: Black Rot, which spreads from each poisoned enemy it kills, 3 times at most, 4 new enemies each, 64 in all"),
        ("effect-event-horizon", "Every 4th attack: Singularity at the end of its reach"),
        ("effect-realitybreaker", "Every 3rd attack: Dimensional Fracture at the end of its reach"),
        ("effect-the-origin", "Every 2nd ability: Temporal Anomaly"),
        ("effect-mantle-of-creation", "Every 300 mana spent: Pulse of Creation"),
        ("effect-architect-s-seal", "Every ability: Architect's Echo (at most once every 4 s)"),
    ] {
        let set = content.sets.iter().find(|s| s.id == effect).unwrap();
        let lines = lw_kernel::set::effect_lines(set.pieces[0], &name);
        println!("{effect}: {lines:?}");
        assert!(lines.iter().any(|l| l == words), "{effect}: {lines:?}");
    }
}
