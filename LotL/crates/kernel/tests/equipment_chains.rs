//! Poison chain safeguards (S35, 2026-12-15) for The Black Plague's 4-piece bonus, Widow's
//! Tear and the Vial of Black Rot (`devices::Chain`). Provisional parameters, as data on each
//! proc: depth 5 (`spreads`), 4 new targets a poisoned death (`chain_targets`), 64 in a chain
//! (`chain_total`), 85% damage a generation (`chain_keep_pct`); the Vial keeps its three
//! spreads at full strength, with the same per-death and per-chain limits.
//!
//! A chain is what one kill set off. Only an enemy the chain infected spreads it, never twice,
//! and never into a new chain, so nothing the chain does renews its limits.

mod eq_common;

use eq_common::*;
use lw_kernel::class::*;
use lw_kernel::content::Content;
use std::collections::BTreeSet;

#[test]
fn the_shipped_rows_carry_the_provisional_limits() {
    let content = Content::shipped();
    let proc_of = |id: &str| content.sets.iter().find(|s| s.id == id).unwrap().thresholds.iter().rev().find_map(|t| t.proc.clone()).unwrap();
    for id in ["the-black-plague", "effect-widow-s-tear"] {
        let p = proc_of(id);
        assert_eq!((p.spreads, p.chain_targets, p.chain_total, p.chain_keep_pct), (5, 4, 64, 85), "{id}");
    }
    let p = proc_of("effect-vial-of-black-rot");
    assert_eq!((p.spreads, p.chain_targets, p.chain_total, p.chain_keep_pct), (3, 4, 64, 100));
    let line = content.sets.iter().find(|s| s.id == "effect-widow-s-tear").unwrap().thresholds[0].lines(&|_| "Contamination".into()).join("");
    assert_eq!(line, "Every kill of a Poisoned enemy: Contamination, which spreads from each poisoned enemy it kills, 5 times at most, 4 new enemies each, 64 in all, 85% as strong each time");
}

/// A dense field: the chain runs through it within its limits. Each enemy is infected once,
/// no device infects more than 4, no generation is deeper than 5, each generation is 85% as
/// strong, and every death is one kill.
#[test]
fn a_black_plague_chain_keeps_its_limits_in_a_dense_field() {
    let (content, dk) = bench_content();
    let plague = set_kit(&content, ASSASSIN, "the-black-plague");
    let (w, run) = run_field(&content, dk, &[(ASSASSIN, plague)], 14, 9, 400, 25, 11);
    let (infected, devices, refused) = totals(&w);
    println!("Black Plague, 196 enemies: {run:?}; infected {infected}, devices {devices}, refused {refused}");
    assert_eq!(run.chains.len(), 1, "one kill, one chain");
    let ch = w.chains.values().next().unwrap();
    assert!(ch.infected <= 64 && ch.infected >= 16, "{} infected", ch.infected);
    assert_eq!(ch.members.len(), ch.infected as usize);
    assert_eq!(ch.members.iter().collect::<BTreeSet<_>>().len(), ch.members.len(), "no enemy twice");
    assert!(ch.deepest <= 5 && ch.deepest >= 3, "deepest generation {}", ch.deepest);
    assert!(ch.devices as u32 <= 1 + ch.infected as u32, "a device for the kill, then one a death at most");
    assert_eq!(run.kills, run.deaths, "each death is one kill");
    // Each live device: at most 4 infected; power down by 85% a generation.
    let pool = content.device_id("set-contamination").unwrap();
    for d in w.devices.iter().filter(|d| d.live && d.kind == pool) {
        assert!(d.infected <= 4);
        let want = (ch.base as i64 * 85i64.pow(d.gen as u32 - 1) / 100i64.pow(d.gen as u32 - 1)).max(1) as i32;
        assert_eq!(d.power, want, "generation {}", d.gen);
    }
}

/// The limits hold when the per-chain total is what stops it, and chains forget themselves.
#[test]
fn a_chain_stops_at_its_total_and_is_forgotten() {
    let (content, dk) = bench_content();
    let plague = set_kit(&content, ASSASSIN, "the-black-plague");
    // Weak enemies all close together: every pulse would infect every neighbour.
    let (mut w, run) = run_field(&content, dk, &[(ASSASSIN, plague)], 16, 6, 60, 30, 12);
    let (infected, _, refused) = totals(&w);
    println!("256 weak enemies: {run:?}; refused {refused}");
    assert!(infected <= 64);
    assert!(run.deaths <= 64 + 1 + 40, "deaths beyond the chain are only what the pools' damage killed");
    for _ in 0..TICK_HZ * 35 {
        w.step();
    }
    assert!(w.chains.is_empty(), "forgotten 30 s after the last infection");
}

/// Killing an infected enemy with the weapon continues its chain (one deeper), never starts a
/// new one: a secondary kill cannot reset the chain's budget.
#[test]
fn a_weapon_kill_of_an_infected_enemy_continues_its_chain() {
    let (content, dk) = bench_content();
    let plague = set_kit(&content, ASSASSIN, "the-black-plague");
    // Strong enemies: the pools infect but do not kill in a second.
    let (mut w, run) = run_field(&content, dk, &[(ASSASSIN, plague)], 8, 10, 200_000, 2, 13);
    assert_eq!(run.chains.len(), 1);
    let chain = *run.chains.iter().next().unwrap();
    let id = 0u32;
    let infected = (0..w.monsters.len()).find(|&m| w.monsters[m].respawn_at == 0 && w.monsters[m].chain == chain).expect("an infected enemy");
    let gen = w.monsters[infected].infect;
    w.monsters[infected].hp = 1;
    let (at, target) = (w.chars[id as usize].pos, w.monsters[infected].pos);
    let pool = content.device_id("set-contamination").unwrap();
    let before: Vec<u32> = w.devices.iter().filter(|d| d.live && d.kind == pool).map(|d| d.born).collect();
    for _ in 0..TICK_HZ * 3 {
        let c = &mut w.chars[id as usize];
        (c.input.aim, c.input.fire) = (at.angle_to(target), true);
        w.step();
        if w.monsters[infected].hp <= 0 {
            break;
        }
    }
    w.chars[id as usize].input.fire = false;
    w.step();
    w.step();
    assert!(w.monsters[infected].hp <= 0);
    assert_eq!(w.chains.len(), 1, "no new chain");
    let new: Vec<_> = w.devices.iter().filter(|d| d.live && d.kind == pool && !before.contains(&d.born)).collect();
    assert!(new.iter().any(|d| d.chain == chain && d.gen == gen + 1), "the same chain, one generation deeper");
}

/// Two players' chains in one field: each keeps its own limits, an enemy may be in both, and
/// every death is counted once.
#[test]
fn two_players_chains_overlap_without_sharing_limits() {
    let (content, dk) = bench_content();
    let plague = set_kit(&content, ASSASSIN, "the-black-plague");
    let mut widow = kit(ASSASSIN);
    widow[1] = gear(&content, "poison-widow-s-tear");
    let (w, run) = run_field(&content, dk, &[(ASSASSIN, plague), (ASSASSIN, widow)], 14, 9, 400, 25, 14);
    println!("two players: {run:?}");
    assert_eq!(run.chains.len(), 2);
    let owners: BTreeSet<u32> = w.chains.values().map(|c| c.owner).collect();
    assert_eq!(owners.len(), 2, "one chain each");
    for ch in w.chains.values() {
        assert!(ch.infected <= 64);
        assert_eq!(ch.members.iter().collect::<BTreeSet<_>>().len(), ch.members.len());
    }
    assert_eq!(run.kills, run.deaths, "each death credited once");
}

/// The Vial of Black Rot keeps its identity: three spreads at full strength.
#[test]
fn the_vial_spreads_three_times_at_full_strength() {
    let (content, dk) = bench_content();
    let mut vial = kit(ASSASSIN);
    vial[1] = gear(&content, "poison-vial-of-black-rot");
    let (w, run) = run_field(&content, dk, &[(ASSASSIN, vial)], 14, 9, 400, 20, 15);
    println!("Vial of Black Rot: {run:?}");
    let ch = w.chains.values().next().expect("a chain");
    assert!(ch.deepest <= 3);
    let rot = content.device_id("ut-black-rot").unwrap();
    for d in w.devices.iter().filter(|d| d.live && d.kind == rot) {
        assert_eq!(d.power, ch.base, "no fall-off");
    }
}

/// An enemy the chain infected stays poisoned while it stands in the pool that infected it
/// (a refresh, not a new infection: it is counted once and keeps its generation). Without
/// this the Vial lost most of its reach in dense fields (S39, `equipment_measure.rs`).
#[test]
fn a_pool_keeps_its_own_infected_poisoned() {
    let (content, dk) = bench_content();
    let plague = set_kit(&content, ASSASSIN, "the-black-plague");
    // Strong enemies, so nothing dies; 4 s on, the first pool (5 s of life) still stands and
    // its 3 s poison would have run out without a refresh.
    let (w, run) = run_field(&content, dk, &[(ASSASSIN, plague)], 8, 10, 200_000, 4, 16);
    assert_eq!(run.chains.len(), 1);
    let ch = w.chains.values().next().unwrap();
    let id = *run.chains.iter().next().unwrap();
    let held: Vec<usize> = (0..w.monsters.len()).filter(|&m| w.monsters[m].respawn_at == 0 && w.monsters[m].chain == id).collect();
    assert!(!held.is_empty() && held.len() as u32 == ch.infected as u32, "every member counted once");
    assert!(ch.infected <= 4, "one pool: 4 at most");
    for &m in &held {
        assert!(w.monsters[m].status[lw_kernel::status::POISONED as usize] > 0, "still poisoned");
        assert_eq!(w.monsters[m].infect, 1, "its generation kept");
    }
}
