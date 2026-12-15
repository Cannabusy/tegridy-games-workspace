//! Echo Chamber (S36, 2026-12-15): a weapon attack echo in place of the old ability echo.
//! Every fourth weapon attack flies again 5 ticks (167 ms) later at 60% damage, from where the
//! wearer stands, with the first volley's pattern, reach, spread and piercing. Echoes are not
//! attacks: they are not counted, never echo, cost no mana and fire no on-hit or on-kill
//! effect. Numbers are provisional.

mod eq_common;

use eq_common::*;
use lw_kernel::class::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::item::{self, Gear};
use lw_kernel::status;
use lw_kernel::world::devices::V_DEVICE;
use lw_kernel::world::{Volley, World, V_PIERCE, V_WEAPON};
use std::sync::Arc;

const EVERY: u32 = 4;
const DELAY: u32 = 5;
const SHARE: i64 = 60;

fn is_echo(v: &Volley) -> bool {
    !v.hostile && v.flags & V_DEVICE != 0 && v.flags & V_WEAPON == 0
}

/// One character per entry of `who` (class, equip), side by side, each firing at its own
/// held dummy for `secs`. Returns each one's (weapon volleys, echo volleys) in the order seen.
fn duel(content: &Arc<Content>, dk: u16, who: &[(u8, [Gear; 4])], secs: u32, seed: u64) -> (World, Vec<u32>, Vec<(Vec<Volley>, Vec<Volley>)>) {
    let mut w = arena(content, seed);
    let me = w.terrain.realm();
    let mut ids = Vec::new();
    let mut targets = Vec::new();
    for (k, &(class, equip)) in who.iter().enumerate() {
        let at = V2::new(me.x, me.y + tiles(4 * k as i32));
        let id = hero(&mut w, class, equip, seed + k as u64, at);
        let t = V2::new(at.x + tiles(2), at.y);
        let m = dummy(&mut w, dk, 1, t);
        w.monsters[m].stun_until = u32::MAX;
        ids.push(id);
        targets.push((at, t, m));
    }
    let mut seen = vec![(Vec::new(), Vec::new()); who.len()];
    for _ in 0..secs * TICK_HZ {
        for (k, &id) in ids.iter().enumerate() {
            let (at, t, _) = targets[k];
            let c = &mut w.chars[id as usize];
            (c.input.aim, c.input.fire, c.hp, c.pos, c.last_pos) = (at.angle_to(t), true, c.max_hp(), at, at);
        }
        w.step();
        for v in w.new_volleys.iter().filter(|v| !v.hostile) {
            let Some(k) = ids.iter().position(|&id| id == v.owner) else { continue };
            if v.flags & V_WEAPON != 0 {
                seen[k].0.push(*v);
            } else if is_echo(v) {
                seen[k].1.push(*v);
            }
        }
        for (k, &(_, t, m)) in targets.iter().enumerate() {
            let _ = k;
            refill(&mut w, &[m], &[t]);
        }
    }
    (w, ids, seen)
}

fn echo_kit(content: &Content, class: u8) -> [Gear; 4] {
    let mut e = kit(class);
    e[3] = gear(content, "ring-echo-chamber");
    e
}

/// Every fourth attack echoes once, for every playable class, with the attack's own pattern
/// at 60% damage 5 ticks later.
#[test]
fn every_class_echoes_every_fourth_attack_with_its_own_pattern() {
    let (content, dk) = bench_content();
    for &cl in PLAYABLE.iter() {
        let (_, _, seen) = duel(&content, dk, &[(cl, echo_kit(&content, cl))], 6, 3);
        let (attacks, echoes) = &seen[0];
        let n = attacks.len() as u32;
        // An echo still in flight at the end is not seen yet.
        let due = attacks.iter().enumerate().filter(|(i, v)| (*i as u32 + 1) % EVERY == 0 && v.start + DELAY < 6 * TICK_HZ + 70).count();
        assert!(n >= 8, "{}: {n} attacks", class(cl).name);
        assert!(echoes.len() == due || echoes.len() + 1 == due, "{}: {} echoes for {n} attacks", class(cl).name, echoes.len());
        for (k, e) in echoes.iter().enumerate() {
            let a = attacks[(k + 1) * EVERY as usize - 1];
            assert_eq!(e.start, a.start + DELAY, "{}: 5 ticks later", class(cl).name);
            assert_eq!((e.shot, e.count, e.spread, e.life, e.far, e.base), (a.shot, a.count, a.spread, a.life, a.far, a.base), "{}: the same pattern, reach and aim", class(cl).name);
            assert_eq!(e.flags & V_PIERCE, a.flags & V_PIERCE, "{}: the same piercing", class(cl).name);
            assert_eq!(e.dmg as i64, (a.dmg as i64 * SHARE / 100).max(1), "{}: 60% of that attack", class(cl).name);
        }
        println!("{:<13} {n} attacks, {} echoes", class(cl).name, echoes.len());
    }
}

/// Echoes are not attacks: the attack count does not move for them, so they never echo,
/// and the weapon's on-hit effects ignore them. Siphoning gives mana on each weapon hit: the
/// same run with every echo taken out of the air gives exactly the same mana, and less damage.
#[test]
fn echoes_never_echo_cost_nothing_and_fire_no_secondary_effects() {
    let (content, dk) = bench_content();
    let class = KNIGHT;
    let mut equip = echo_kit(&content, class);
    let mut m = item::Mods::unpack(equip[0]);
    m.ench[0] = item::Ench { kind: item::ENCHANTS.iter().position(|e| e.name == "Siphoning").unwrap() as u8, grade: 4 };
    equip[0] = item::plain_gear(equip[0]) | m.pack();
    assert!(item::item(equip[0]).unwrap().mods.sum(item::Effect::ManaLeech) > 0);
    let run = |drop_echoes: bool| {
        let mut w = arena(&content, 5);
        let me = w.terrain.realm();
        let id = hero(&mut w, class, equip, 5, me);
        let t = V2::new(me.x + tiles(2), me.y);
        let dm = dummy(&mut w, dk, 1, t);
        let (mut attacks, mut echoes, mut mana, mut dealt) = (0, 0, 0i64, 0i64);
        let shots0 = w.chars[id as usize].shots;
        for _ in 0..TICK_HZ * 8 {
            let c = &mut w.chars[id as usize];
            // Quiet: no mana comes back but what the hits give.
            status::give(&mut c.status, status::QUIET, 60);
            c.mp = 0;
            (c.input.aim, c.input.fire, c.hp) = (me.angle_to(t), true, c.max_hp());
            w.step();
            mana += w.chars[id as usize].mp as i64;
            attacks += w.new_volleys.iter().filter(|v| v.owner == id && v.flags & V_WEAPON != 0).count() as i64;
            echoes += w.new_volleys.iter().filter(|v| v.owner == id && is_echo(v)).count() as i64;
            if drop_echoes {
                w.volleys.retain(|v| !(v.owner == id && is_echo(v)));
            }
            dealt += refill(&mut w, &[dm], &[t]);
        }
        (attacks, (w.chars[id as usize].shots - shots0) as i64, echoes, mana, dealt)
    };
    let (attacks, counted, echoes, mana, dealt) = run(false);
    let (attacks2, _, _, mana2, dealt2) = run(true);
    println!("Knight: {attacks} attacks ({counted} counted), {echoes} echoes; mana {mana} with echoes, {mana2} without; damage {dealt} vs {dealt2}");
    assert!(echoes >= 3);
    assert_eq!(counted, attacks, "echoes are not counted as attacks");
    assert!(echoes <= attacks / EVERY as i64, "no echo of an echo");
    assert_eq!((attacks, mana), (attacks2, mana2), "echo hits give no mana");
    assert!(dealt > dealt2, "but they do damage");
}

/// Taking the ring off before an echo fires cancels it, and a ring put back on starts the count
/// again: swapping neither duplicates nor banks echoes.
#[test]
fn swapping_rings_neither_duplicates_nor_banks_echoes() {
    let (content, dk) = bench_content();
    let class = KNIGHT;
    let mut w = arena(&content, 6);
    let me = w.terrain.realm();
    let id = hero(&mut w, class, echo_kit(&content, class), 6, me);
    let ring = w.chars[id as usize].equip[3];
    let t = V2::new(me.x + tiles(2), me.y);
    let dm = dummy(&mut w, dk, 1, t);
    let mut echoes = 0;
    let attack = |w: &mut World, then_off: bool| -> usize {
        let mut seen = 0;
        let shots = w.chars[id as usize].shots;
        while w.chars[id as usize].shots == shots {
            let c = &mut w.chars[id as usize];
            (c.input.aim, c.input.fire) = (me.angle_to(t), true);
            w.step();
        }
        w.chars[id as usize].input.fire = false;
        if then_off {
            let c = &mut w.chars[id as usize];
            c.equip[3] = item::ring(0, 0);
            c.recompute();
        }
        for _ in 0..DELAY + 2 {
            w.step();
            seen += w.new_volleys.iter().filter(|v| v.owner == id && is_echo(v)).count();
            refill(w, &[dm], &[t]);
        }
        while w.chars[id as usize].fire_cd >= 256 {
            w.step();
        }
        seen
    };
    for _ in 0..3 {
        echoes += attack(&mut w, false);
    }
    // The fourth attack queues an echo; the ring comes off before it fires.
    echoes += attack(&mut w, true);
    let after_cancel = echoes;
    // Back on: three attacks are not enough, the fourth is.
    let c = &mut w.chars[id as usize];
    c.equip[3] = ring;
    c.recompute();
    assert_eq!(c.echo_count, 0, "the count starts again");
    for _ in 0..3 {
        echoes += attack(&mut w, false);
    }
    let after_three = echoes;
    echoes += attack(&mut w, false);
    println!("echoes: {after_cancel} after a cancelled one, {after_three} after three more attacks, {echoes} after the fourth");
    assert_eq!((after_cancel, after_three, echoes), (0, 0, 1));
}

/// Two players side by side, each with an Echo Chamber: each one's echoes follow that one's
/// own attacks and belong to that one.
#[test]
fn two_players_each_echo_their_own_attacks() {
    let (content, dk) = bench_content();
    let (w, ids, seen) = duel(&content, dk, &[(KNIGHT, echo_kit(&content, KNIGHT)), (ARCHER, echo_kit(&content, ARCHER))], 6, 8);
    for (k, (attacks, echoes)) in seen.iter().enumerate() {
        let n = attacks.len();
        println!("player {}: {n} attacks, {} echoes", ids[k], echoes.len());
        assert!(echoes.len() == n / 4 || echoes.len() + 1 == n / 4);
        assert!(echoes.iter().all(|e| e.owner == ids[k]));
    }
    assert_ne!(seen[0].0.len(), seen[1].0.len(), "different attack rates, so different counts");
    let _ = w;
}

/// Architect's Seal stays an ability echo and Echo Chamber a weapon echo: the two never share
/// a trigger.
#[test]
fn echo_chamber_and_architects_seal_stay_apart() {
    let content = Content::shipped();
    let row = |id: &str| content.sets.iter().find(|s| s.id == id).unwrap().thresholds[0].proc.clone().unwrap();
    let (chamber, seal) = (row("effect-echo-chamber"), row("effect-architect-s-seal"));
    assert_eq!((chamber.on, chamber.every, chamber.power_pct, chamber.echo_ticks), (lw_kernel::set::ON_ATTACK, 4, 60, 5));
    assert!(chamber.device.is_empty());
    assert_eq!((seal.on, seal.device.as_str(), seal.echo_ticks), (lw_kernel::set::ON_ABILITY, "ut-architect-echo", 0));
    let line = content.sets.iter().find(|s| s.id == "effect-echo-chamber").unwrap().thresholds[0].lines(&|_| String::new()).join("");
    assert_eq!(line, "Every 4th attack: the attack again 167 ms later at 60% damage");
}

/// An echo that comes due in the tick of a new attack leaves from the same spot at the same
/// aim with the same shot: both must strike. A Samurai (an attack every 4.5 ticks, piercing
/// slashes) lost one of the two before echoes got a bullet key of their own (S39, found by
/// `equipment_measure.rs`: its echo added 1% instead of 13%).
#[test]
fn an_echo_in_the_tick_of_an_attack_does_not_cancel_it() {
    let (content, dk) = bench_content();
    let mut w = arena(&content, 7);
    let me = w.terrain.realm();
    let id = hero(&mut w, SAMURAI, echo_kit(&content, SAMURAI), 7, me);
    let at = V2::new(me.x + tenths(25), me.y);
    let m = dummy(&mut w, dk, 13, at);
    let (mut fired, mut together) = (std::collections::BTreeSet::new(), 0);
    let mut struck = std::collections::BTreeSet::new();
    for t in 0..TICK_HZ * 10 {
        let c = &mut w.chars[id as usize];
        (c.input.aim, c.input.fire, c.pos, c.last_pos) = (me.angle_to(at), t < TICK_HZ * 9, me, me);
        w.step();
        let mine: Vec<&Volley> = w.new_volleys.iter().filter(|v| v.owner == id && !v.hostile).collect();
        together += (mine.iter().any(|v| is_echo(v)) && mine.iter().any(|v| v.flags & V_WEAPON != 0)) as u32;
        for v in mine {
            assert!(v.flags & V_PIERCE != 0 && v.count == 1);
            assert!(fired.insert(v.bullet_key(0)), "two bullets with one key");
        }
        struck.extend(w.monsters[m].struck_by.iter().copied().filter(|&k| k != 0));
        refill(&mut w, &[m], &[at]);
    }
    println!("Samurai: {} bullets fired, {} struck, {together} ticks with an echo and an attack", fired.len(), struck.len());
    assert!(together >= 5, "the case is exercised");
    assert_eq!(struck, fired, "every attack and every echo strikes");
}
