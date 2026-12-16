//! Amendment A §4 (2026-12-16): ore per active hour, measured on a real generated realm.
//!
//! A miner works the nearest vein of one metal that is not spent for it (each vein is spent
//! for that player for `RESPAWN_SECS`), walking in a straight line at its speed (no walls: an
//! upper bound on the route), `GATHER_SECS` a working, `ORE_YIELD` ore each (exact mean).
//! Three setups: ordinary (SPD 0), advanced (SPD 40), optimized (SPD 75 and the Prospector
//! two-piece bonus, +15% ore). Run:
//! `cargo test --release -p lw-kernel --test gathering_rates -- --ignored --nocapture`

use lw_kernel::class::{move_speed, TICK_HZ};
use lw_kernel::config::*;
use lw_kernel::fx::*;
use lw_kernel::gather::{self as ga, Node};
use lw_kernel::item;
use lw_kernel::terrain::realm_origin;
use lw_kernel::world::World;

fn nodes(w: &World) -> Vec<Node> {
    let (ox, oy) = realm_origin(w.terrain.island, 0);
    let n = w.terrain.island;
    (oy..oy + n).flat_map(|y| (ox..ox + n).map(move |x| (x, y))).filter_map(|(x, y)| ga::node_at(&w.terrain, x, y)).collect()
}

/// Workings in one hour on `veins` at `tiles_per_s`, greedy nearest unspent.
fn workings_an_hour(veins: &[Node], tiles_per_s: f64, gather_secs: f64, respawn_secs: f64) -> (u32, f64) {
    if veins.is_empty() {
        return (0, 0.0);
    }
    let mut spent_until = vec![f64::MIN; veins.len()];
    let (mut t, mut at, mut n, mut walked) = (0.0f64, (veins[0].x as f64, veins[0].y as f64), 0u32, 0.0f64);
    while t < 3600.0 {
        let best = veins.iter().enumerate().filter(|(i, _)| spent_until[*i] <= t).map(|(i, v)| (i, ((v.x as f64 - at.0).powi(2) + (v.y as f64 - at.1).powi(2)).sqrt())).min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((i, d)) = best else {
            // Everything spent: wait for the first to come back.
            t = spent_until.iter().cloned().fold(f64::MAX, f64::min);
            continue;
        };
        t += d / tiles_per_s + gather_secs;
        walked += d;
        if t > 3600.0 {
            break;
        }
        n += 1;
        spent_until[i] = t + respawn_secs;
        at = (veins[i].x as f64, veins[i].y as f64);
    }
    (n, walked)
}

#[test]
#[ignore]
fn ore_an_hour_by_metal() {
    let tps = |spd: u16| move_speed(spd) as f64 * TICK_HZ as f64 / ONE as f64;
    let setups: [(&str, u16, f64); 3] = [("ordinary", 0, 1.0), ("advanced", 40, 1.0), ("optimized", 75, 1.15)];
    println!("\n| Config | Seed | Metal | Veins in realm | Setup | Tiles/s | Workings/h | Ore/h | Hours per 999 |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for cfg in ga::GATHER_CONFIGS {
    for seed in [5u64, 11, 23] {
        let w = World::new(WorldConfig::for_seats(seed, 16), std::sync::Arc::new(lw_kernel::content::Content::shipped()));
        let all = nodes(&w);
        for k in 0..=ga::COAL_SEAM {
            let veins: Vec<Node> = all.iter().copied().filter(|n| n.kind == k).collect();
            let name = if k == ga::COAL_SEAM { "Coal".to_string() } else { item::METAL_NAMES[k as usize].to_string() };
            let ki = k as usize;
            let mean_yield = (cfg.give[ki].0 + cfg.give[ki].1) as f64 / 2.0;
            for (setup, spd, bonus) in setups {
                // Prospector's two pieces also shorten the working (gathering speed) in the
                // game; only its yield is counted here, so optimized is a slight under-estimate.
                let (n, _) = workings_an_hour(&veins, tps(spd), cfg.secs[ki] as f64, cfg.respawn_secs[ki] as f64);
                let ore = n as f64 * mean_yield * bonus;
                println!("| {} | {seed} | {name} | {} | {setup} | {:.2} | {n} | {ore:.0} | {:.2} |", cfg.id, veins.len(), tps(spd), if ore > 0.0 { 999.0 / ore } else { f64::NAN });
            }
        }
    }
    }
}

/// The live configuration is today's gathering, roll for roll; the candidate changes only
/// amounts and times, never which item.
#[test]
fn gather_configs_live_is_today_and_candidate_changes_only_amounts() {
    for kind in 0..ga::KINDS as u8 {
        for r in [0u64, 1, 0xDEAD_BEEF_1234_5678, u64::MAX, 0x0123_4567_89AB_CDEF] {
            assert_eq!(ga::roll_with(&ga::GATHER_LIVE, kind, 3, r), ga::roll(kind, 3, r));
            let (a, n) = ga::roll_with(&ga::GATHER_ORE_A, kind, 3, r);
            assert_eq!(a, ga::roll(kind, 3, r).0);
            let (lo, hi) = ga::GATHER_ORE_A.give[kind as usize];
            assert!((lo..=hi).contains(&n));
        }
    }
    assert_eq!(ga::GATHER_LIVE.secs, [ga::GATHER_SECS; ga::KINDS]);
    assert_eq!(ga::gather_config("ore-a").map(|c| c.id), Some("ore-a"));
}

/// Helper for picking the candidate: for each metal, the working length (s) that puts an
/// advanced miner (SPD 40, "appropriately equipped") nearest the middle of Austin's band with a 3-5 yield and a 600 s respawn.
#[test]
#[ignore]
fn solve_candidate_working_secs() {
    let bands: [(f64, f64); 8] = [(450., 500.), (425., 475.), (400., 450.), (375., 425.), (350., 400.), (275., 350.), (200., 300.), (300., 400.)];
    let tps = |spd: u16| move_speed(spd) as f64 * TICK_HZ as f64 / ONE as f64;
    let worlds: Vec<Vec<Node>> = [5u64, 11, 23].iter().map(|&s| nodes(&World::new(WorldConfig::for_seats(s, 16), std::sync::Arc::new(lw_kernel::content::Content::shipped())))).collect();
    for k in 0..=ga::COAL_SEAM {
        let mid = (bands[k as usize].0 + bands[k as usize].1) / 2.0;
        let mut best = (0u32, f64::MAX, 0.0);
        for g in 3..=60u32 {
            let ore: f64 = worlds.iter().map(|all| {
                let v: Vec<Node> = all.iter().copied().filter(|n| n.kind == k).collect();
                workings_an_hour(&v, tps(40), g as f64, 600.0).0 as f64 * 4.0
            }).sum::<f64>() / worlds.len() as f64;
            if (ore - mid).abs() < best.1 {
                best = (g, (ore - mid).abs(), ore);
            }
        }
        let opt: f64 = worlds.iter().map(|all| {
            let v: Vec<Node> = all.iter().copied().filter(|n| n.kind == k).collect();
            workings_an_hour(&v, tps(75), best.0 as f64, 600.0).0 as f64 * 4.0 * 1.15
        }).sum::<f64>() / worlds.len() as f64;
        println!("kind {k}: {} s a working -> ordinary {:.0}/h (band {:?}), optimized {:.0}/h", best.0, best.2, bands[k as usize], opt);
    }
}
