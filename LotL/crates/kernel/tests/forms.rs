//! Forms (phase 2 shared primitives): one transformation system behind Druid forms and
//! Hexed, and the temporal effects on monsters (Time Locked, Temporal Slow, Banished).

use lw_kernel::config::*;
use lw_kernel::fx::*;
use lw_kernel::status;
use lw_kernel::world::{Kind, World, STASIS_IMMUNE_SECS};
use std::sync::Arc;

/// A soldier `back` tiles west of a lone monster (held still), on open ground.
fn scene(back: i32) -> (World, u32, u32, V2) {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
    let id = w.add_character(Kind::Visitor, 22, lw_kernel::class::SOLDIER);
    w.set_online(id, true);
    let mon = (0..w.monsters.len())
        .find(|&i| {
            let m = &w.monsters[i];
            let west = V2::new(m.pos.x - tiles(12), m.pos.y);
            let alone = w.monsters.iter().filter(|o| o.respawn_at == 0 && o.pos.dist2(m.pos) < (tiles(14) as i64).pow(2)).count() == 1;
            m.respawn_at == 0 && !content.monster(m.kind).boss && alone && w.terrain.line_open(m.pos, west, tenths(5), true) && !w.in_town(west)
        })
        .expect("a lone monster with open ground beside it") as u32;
    let at = w.monsters[mon as usize].pos;
    w.monsters[mon as usize].stun_until = u32::MAX;
    // Nothing else comes near while the test runs (2026-12-14: with twenty rings a roamer
    // could wander into the test's ground and fight the character).
    for (i, m) in w.monsters.iter_mut().enumerate() {
        if i != mon as usize && m.respawn_at == 0 && m.pos.dist2(at) < (tiles(48) as i64).pow(2) {
            m.respawn_at = u32::MAX;
        }
    }
    w.chars[id as usize].pos = V2::new(at.x - tiles(back), at.y);
    (w, id, mon, at)
}

#[test]
fn a_form_changes_how_a_character_fights_and_nothing_else() {
    let (mut w, id, _, at) = scene(6);
    let content = w.content.clone();
    let (wolf, bear) = (content.form_id("wolf"), content.form_id("bear"));
    assert!(wolf != 0 && bear != 0);
    // What must not move: health, mana, their maximums, cooldowns, what is worn.
    w.chars[id as usize].hp = 77;
    w.chars[id as usize].mp = 33;
    w.chars[id as usize].ability_cd = 500;
    let before = w.chars[id as usize];
    w.transform(id, wolf, 30);
    let c = w.chars[id as usize];
    assert_eq!((c.hp, c.mp, c.max_hp(), c.max_mp(), c.ability_cd, c.equip, c.stats), (before.hp, before.mp, before.max_hp(), before.max_mp(), before.ability_cd, before.equip, before.stats));

    // Speed: a wolf covers 130% of the ground. (West, away from the monster.)
    let run = |w: &mut World, ticks: u32| {
        let from = w.chars[id as usize].pos;
        for _ in 0..ticks {
            w.chars[id as usize].input.mv = Some(HALF);
            w.step();
        }
        w.chars[id as usize].input.mv = None;
        ((from.x - w.chars[id as usize].pos.x) as i64).abs()
    };
    let as_wolf = run(&mut w, 30);
    assert_eq!(w.chars[id as usize].form, wolf, "still a wolf after one second of three");
    for _ in 0..secs(3) {
        w.step();
    }
    assert_eq!(w.chars[id as usize].form, 0, "it ends on its time");
    let as_self = run(&mut w, 30);
    let pct = as_wolf * 100 / as_self;
    assert!((125..=135).contains(&pct), "wolf speed {pct}% of normal");
    let c = w.chars[id as usize];
    assert_eq!((c.max_hp(), c.equip, c.stats), (before.max_hp(), before.equip, before.stats), "leaving changes nothing either");

    // Its own attack: claws, not rifle rounds, sent as an event (the attack counter stays).
    w.transform(id, wolf, 50);
    let claw = content.shots.iter().position(|s| s.id == "claw").unwrap() as u16;
    let count = w.chars[id as usize].shot_count;
    let mut fired = 0;
    for _ in 0..30 {
        let c = &mut w.chars[id as usize];
        c.input.fire = true;
        c.input.aim = c.pos.angle_to(at);
        w.step();
        fired += w.new_volleys.iter().filter(|v| v.owner == id && v.shot == claw).count();
    }
    w.chars[id as usize].input.fire = false;
    assert!(fired > 0 && w.chars[id as usize].shot_count == count, "{fired} claw volleys");

    // Defence: a bear takes less from the same blow.
    let lost = |w: &mut World| {
        w.chars[id as usize].hp = 100;
        w.wound(id, 40);
        100 - w.chars[id as usize].hp
    };
    w.transform(id, 0, 0);
    let plain = lost(&mut w);
    w.transform(id, bear, 50);
    let armoured = lost(&mut w);
    assert!(armoured < plain, "bear {armoured}, plain {plain}");
    println!("forms: wolf speed {pct}%, {fired} claw volleys in 1 s, a 40 blow takes {plain} plain and {armoured} as a bear");
}

#[test]
fn hexed_turns_a_player_into_the_packs_creature_and_cannot_be_chained() {
    let (mut w, id, _, _) = scene(6);
    let hex = w.content.hex_form();
    assert_ne!(hex, 0, "the pack has a hexed form");
    w.afflict_character(id, status::HEXED, 100);
    w.step();
    assert_eq!(w.chars[id as usize].form, hex);
    // No ability while hexed, and no changing shape to get out of it.
    let mp = w.chars[id as usize].mp;
    w.transform(id, w.content.form_id("wolf"), 50);
    w.chars[id as usize].input.ability = true;
    w.step();
    w.chars[id as usize].input.ability = false;
    assert_eq!(w.chars[id as usize].form, hex);
    assert!(w.chars[id as usize].mp >= mp, "nothing was cast");
    // Four seconds at most, whatever was asked for; then four seconds it cannot land again.
    for _ in 0..secs(4) + 1 {
        w.step();
    }
    assert_eq!(w.chars[id as usize].form, 0, "back to itself");
    w.afflict_character(id, status::HEXED, 100);
    w.step();
    assert_eq!(w.chars[id as usize].form, 0, "resisted");
    for _ in 0..secs(4) + 1 {
        w.step();
    }
    w.afflict_character(id, status::HEXED, 100);
    w.step();
    assert_eq!(w.chars[id as usize].form, hex);
}

#[test]
fn time_lock_slow_and_banish_are_three_different_things() {
    let (mut w, id, mon, at) = scene(5);
    let m = |w: &World| w.monsters[mon as usize];
    let on = |w: &World, s: u8| status::has(status::mask(&w.monsters[mon as usize].status), s);
    // Time Locked: held, but it can be hurt.
    w.monsters[mon as usize].stun_until = 0;
    w.afflict(mon, status::TIME_LOCKED, 20);
    let hp = m(&w).hp;
    for _ in 0..30 {
        w.chars[id as usize].hp = w.chars[id as usize].max_hp();
        w.step();
    }
    w.strike(mon, id, 50);
    assert!(on(&w, status::TIME_LOCKED) && m(&w).pos == at && m(&w).hp < hp, "held and hurt");
    // The three share one resistance window: no chaining a monster out of the fight.
    w.afflict(mon, status::STASIS, 30);
    w.afflict(mon, status::BANISHED, 30);
    assert!(!on(&w, status::STASIS) && !on(&w, status::BANISHED));
    for _ in 0..secs(2 + STASIS_IMMUNE_SECS) + 1 {
        w.chars[id as usize].hp = w.chars[id as usize].max_hp();
        w.step();
    }
    // Banished: nothing hurts it, and it forgets who it was fighting.
    w.monsters[mon as usize].target = id;
    w.afflict(mon, status::BANISHED, 20);
    assert!(on(&w, status::BANISHED) && m(&w).target == lw_kernel::world::NONE);
    let hp = m(&w).hp;
    w.strike(mon, id, 50);
    assert_eq!(m(&w).hp, hp, "untouched");
    for _ in 0..secs(2 + STASIS_IMMUNE_SECS) + 1 {
        w.chars[id as usize].hp = w.chars[id as usize].max_hp();
        w.step();
    }
    // Temporal Slow: its attack clock runs at half speed.
    let clock = |w: &mut World, slow: bool| {
        w.monsters[mon as usize].target = id;
        w.monsters[mon as usize].clock = 0;
        if slow {
            w.afflict(mon, status::TEMPORAL_SLOW, 40);
        }
        for _ in 0..60 {
            w.chars[id as usize].hp = w.chars[id as usize].max_hp();
            w.chars[id as usize].pos = V2::new(w.monsters[mon as usize].pos.x - tiles(4), w.monsters[mon as usize].pos.y);
            w.monsters[mon as usize].target = id;
            w.step();
        }
        w.monsters[mon as usize].clock
    };
    let (slowed, plain) = (clock(&mut w, true), {
        for _ in 0..secs(5) {
            w.chars[id as usize].hp = w.chars[id as usize].max_hp();
            w.step();
        }
        clock(&mut w, false)
    });
    assert!(slowed * 2 <= plain + 2 && slowed * 2 + 4 >= plain, "slowed clock {slowed}, plain {plain}");
    // Bosses shrug all three off unless their own list says otherwise.
    assert!(status::boss_immune(status::TIME_LOCKED) && status::boss_immune(status::BANISHED) && status::boss_immune(status::TEMPORAL_SLOW));
    println!("temporal: Time Locked holds and is hurt; Banished is untouched and drops its target; Temporal Slow clock {slowed} against {plain} in 2 s");
}

/// DR-12 (CD-06): the candidate Bear's claws Daze what they hit (`"inflict"` on its row), the
/// live Bear's do not, and a weapon volley outside any form carries nothing.
#[test]
fn the_candidate_bears_claws_daze_and_the_live_bears_do_not() {
    let (mut w, id, mon, at) = scene(2);
    let content = w.content.clone();
    let (bear, bear_c) = (content.form_id("bear"), content.form_id("bear-c"));
    assert!(bear != 0 && bear_c != 0);
    assert_eq!(content.form(bear).unwrap().inflict.0, u8::MAX, "the live Bear inflicts nothing");
    assert_eq!(content.form(bear_c).unwrap().inflict.0, status::DAZED);
    let claws = |w: &mut World, form: u8| -> bool {
        w.transform(id, form, 50);
        // Let any bullets of the last round land, then start clean.
        for _ in 0..30 {
            w.step();
        }
        w.monsters[mon as usize].status = [0; 36];
        let mut dazed = false;
        for _ in 0..45 {
            let c = &mut w.chars[id as usize];
            (c.input.fire, c.input.aim) = (true, c.pos.angle_to(at));
            w.chars[id as usize].pos = V2::new(at.x - tiles(2), at.y);
            w.step();
            dazed |= status::has(status::mask(&w.monsters[mon as usize].status), status::DAZED);
        }
        w.chars[id as usize].input.fire = false;
        dazed
    };
    assert!(!claws(&mut w, bear), "the live Bear's claws do not Daze");
    assert!(claws(&mut w, bear_c), "the candidate Bear's claws Daze");
    assert!(!claws(&mut w, 0), "a soldier's own rounds do not Daze");
}

/// CLASS-001 (`--bear-daze`): with the switch on, a Druid casting Bear Form takes the
/// `bear-daze` row (the live Bear plus Daze); with it off, the live `bear` row. Its claws Daze an
/// ordinary enemy and never a boss (bosses shrug Daze off, `status::BOSS_IMMUNE`).
#[test]
fn bear_daze_switch_dazes_ordinary_enemies_and_never_a_boss() {
    use lw_kernel::{class, item};
    let (mut w, _, mon, at) = scene(2);
    let content = w.content.clone();
    let (bear, bear_daze) = (content.form_id("bear"), content.form_id("bear-daze"));
    assert!(bear != 0 && bear_daze != 0);
    let (lb, ld) = (content.form(bear).unwrap(), content.form(bear_daze).unwrap());
    assert_eq!((lb.speed_pct, lb.rate_pct, lb.dmg_pct, lb.def_add, lb.immune, lb.weapon), (ld.speed_pct, ld.rate_pct, ld.dmg_pct, ld.def_add, ld.immune, ld.weapon), "bear-daze is the live Bear plus Daze, nothing else");
    assert_eq!((lb.inflict.0, ld.inflict.0), (u8::MAX, status::DAZED));

    let id = w.add_character(Kind::Visitor, 23, class::DRUID);
    w.set_online(id, true);
    w.grant_maturity(id, 20, item::MAX_TIER);
    let c = &mut w.chars[id as usize];
    c.equip[1] = item::ability(class::DRUID, item::MAX_TIER) | item::Mods { variant: 1, ..Default::default() }.pack();
    c.recompute();
    assert_eq!(item::worn_ability(class::DRUID, c.equip[1]).form.0, "bear", "style 1 is Bear Form");
    let cast = |w: &mut World| -> u8 {
        let c = &mut w.chars[id as usize];
        (c.form, c.form_until, c.ability_cd, c.mp) = (0, 0, 0, c.max_mp());
        c.pos = V2::new(at.x - tiles(2), at.y);
        (c.input.ability, c.input.aim) = (true, c.pos.angle_to(at));
        w.step();
        w.chars[id as usize].input.ability = false;
        w.chars[id as usize].form
    };
    assert_eq!(cast(&mut w), bear, "off: the live Bear");
    w.econ_cfg.bear_daze = true;
    assert_eq!(cast(&mut w), bear_daze, "on: the Bear with Daze");

    // Claws on an ordinary enemy, then on the same enemy made a boss.
    let claws = |w: &mut World| -> bool {
        for _ in 0..30 {
            w.step();
        }
        w.monsters[mon as usize].status = [0; 36];
        let mut dazed = false;
        for _ in 0..45 {
            w.chars[id as usize].pos = V2::new(at.x - tiles(2), at.y);
            w.chars[id as usize].form_until = w.tick + 100;
            let c = &mut w.chars[id as usize];
            (c.input.fire, c.input.aim) = (true, c.pos.angle_to(at));
            w.step();
            dazed |= status::has(status::mask(&w.monsters[mon as usize].status), status::DAZED);
        }
        w.chars[id as usize].input.fire = false;
        dazed
    };
    assert!(claws(&mut w), "an ordinary enemy is Dazed");
    let boss = content.monsters.iter().position(|m| m.boss).expect("a boss row") as u16;
    let hp = w.monsters[mon as usize].hp;
    w.monsters[mon as usize].kind = boss;
    w.monsters[mon as usize].hp = hp.max(1_000_000);
    assert!(content.monster(boss).immune_to(0, status::DAZED));
    assert!(!claws(&mut w), "a boss is never Dazed");
}

/// CLASS-001 targeted candidates (Austin 2026-12-17 18:12): `--druid-wolf-c` and `--druid-bear-c`
/// switch only their own form to the `-c` row, each without the other; off, both stay live.
#[test]
fn druid_wolf_and_bear_switches_pick_only_their_own_rows() {
    use lw_kernel::{class, item};
    let (mut w, _, _, at) = scene(2);
    let content = w.content.clone();
    let id = w.add_character(Kind::Visitor, 23, class::DRUID);
    w.set_online(id, true);
    w.grant_maturity(id, 20, item::MAX_TIER);
    let cast = |w: &mut World, style: u8| -> u8 {
        let c = &mut w.chars[id as usize];
        c.equip[1] = item::ability(class::DRUID, item::MAX_TIER) | item::Mods { variant: style, ..Default::default() }.pack();
        c.recompute();
        let c = &mut w.chars[id as usize];
        (c.form, c.form_until, c.ability_cd, c.mp) = (0, 0, 0, c.max_mp());
        c.pos = V2::new(at.x - tiles(2), at.y);
        (c.input.ability, c.input.aim) = (true, c.pos.angle_to(at));
        w.step();
        w.chars[id as usize].input.ability = false;
        w.chars[id as usize].form
    };
    let f = |s: &str| content.form_id(s);
    assert_eq!((cast(&mut w, 0), cast(&mut w, 1)), (f("wolf"), f("bear")), "off: live rows");
    w.econ_cfg.druid_wolf_c = true;
    assert_eq!((cast(&mut w, 0), cast(&mut w, 1)), (f("wolf-c"), f("bear")), "Wolf switch only");
    w.econ_cfg = lw_kernel::progression::EconConfig::LIVE;
    w.econ_cfg.druid_bear_c = true;
    assert_eq!((cast(&mut w, 0), cast(&mut w, 1)), (f("wolf"), f("bear-c")), "Bear switch only");
    w.econ_cfg.bear_daze = true;
    assert_eq!(cast(&mut w, 1), f("bear-c"), "bear-c wins over bear-daze (it carries Daze itself)");
    w.econ_cfg = lw_kernel::progression::EconConfig::LIVE;
    w.econ_cfg.inspired_dmg = true;
    assert_eq!(cast(&mut w, 2), f("hawk"), "the Hawk is never switched by these");
}

/// Vanish regen candidate (`--regen-after-hurt`): an ordinary monster with no target heals at once
/// when the switch is off (live), and only `REGEN_AFTER_HURT_SECS` after it was last hurt when on.
#[test]
fn regen_after_hurt_waits_before_an_ordinary_monster_heals() {
    // The case it is for: the character stands near, Invisible, so the monster loses it.
    let (mut w, id, mon, at) = scene(2);
    w.monsters[mon as usize].stun_until = 0;
    let hide = |w: &mut World| {
        let c = &mut w.chars[id as usize];
        c.pos = V2::new(at.x - tiles(3), at.y);
        c.status[status::INVISIBLE as usize] = 300;
        c.input.fire = false;
    };
    for _ in 0..60 {
        hide(&mut w);
        w.step();
    }
    let heal_in = |w: &mut World, secs: u32| -> i32 {
        let max = w.monsters[mon as usize].max_hp(&w.content);
        let m = &mut w.monsters[mon as usize];
        (m.hp, m.hurt_at) = (max / 2, w.tick);
        for _ in 0..secs * TICK_HZ {
            hide(w);
            w.step();
        }
        assert_eq!(w.monsters[mon as usize].target, u32::MAX, "it cannot see the character");
        w.monsters[mon as usize].hp - max / 2
    };
    assert!(heal_in(&mut w, 3) > 0, "off: it heals at once");
    w.econ_cfg.regen_after_hurt = true;
    let wait = lw_kernel::progression::REGEN_AFTER_HURT_SECS;
    assert_eq!(heal_in(&mut w, wait - 1), 0, "on: no healing while recently hurt");
    assert!(heal_in(&mut w, wait + 2) > 0, "on: it heals once the wait is over");
}
