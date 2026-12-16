//! LOOT-003 (amendment A §2): where equipment comes from, by source, from the real loot code
//! in a running world. `World::loot_log` records every kill's loot before the mode multiplier
//! (source, danger, the looter's loot percent, resident or not); this prints, live and with the
//! deployed candidates (REV-007, `EconConfig::B_ALL`), each source's share of pieces, of
//! Legendary and Divine pieces and of guide value (`pricing::initial_guide`):
//!
//!     cargo test --release -p lw-kernel --test loot_sources -- --ignored --nocapture
//!
//! `LOTL_LOOT_MIN` sets the simulated minutes (default 30).

use lw_kernel::config::*;
use lw_kernel::harness::Harness;
use lw_kernel::item;
use lw_kernel::progression::EconConfig;
use lw_kernel::world::{LOOT_SRC_NAMES, LOOT_SRC_ORDINARY};

fn pack() -> std::sync::Arc<lw_kernel::content::Content> {
    std::sync::Arc::new(lw_kernel::content::Content::shipped())
}

type Log = Vec<(u8, u8, u32, bool, item::Gear)>;

fn run(cfg: EconConfig, minutes: u32) -> (Log, u64) {
    let mut h = Harness::new(WorldConfig::for_seats(150, 200), pack(), 0);
    h.world.econ_cfg = cfg;
    if cfg.boss_rarity.is_some() {
        h.world.egg_cfg.formula = lw_kernel::pet::EggFormula::D;
    }
    h.mature();
    h.world.loot_log = Some(Vec::new());
    let kills0 = h.world.watch.residents.kills;
    for _ in 0..secs(60 * minutes) {
        h.step();
    }
    let kills = h.world.watch.residents.kills - kills0;
    (h.world.loot_log.take().unwrap(), kills)
}

/// The log is filled only when asked for, and asking changes nothing in the world.
#[test]
fn loot_log_is_measurement_only() {
    let hash = |log: bool| {
        let mut h = Harness::new(WorldConfig::for_seats(48, 60), pack(), 0);
        h.mature();
        if log {
            h.world.loot_log = Some(Vec::new());
        }
        for _ in 0..secs(60) {
            h.step();
        }
        (h.state_hash(), h.world.loot_log.as_ref().map_or(0, |l| l.len()))
    };
    let (off, n0) = hash(false);
    let (on, n1) = hash(true);
    assert_eq!(off, on, "the log does not touch the world");
    assert_eq!(n0, 0);
    assert!(n1 > 0, "a minute of residents fighting drops something");
}

#[test]
#[ignore]
fn measure_loot_sources() {
    let minutes: u32 = std::env::var("LOTL_LOOT_MIN").ok().and_then(|s| s.parse().ok()).unwrap_or(30);
    let content = pack();
    let dun = &content.dungeons;
    for (name, cfg) in [("live", EconConfig::LIVE), ("deployed (B_ALL)", EconConfig::B_ALL)] {
        let (log, kills) = run(cfg, minutes);
        let gear: Vec<_> = log.iter().filter(|e| item::item(e.4).is_some_and(|it| it.slot <= item::RING)).collect();
        let total_v: f64 = gear.iter().map(|e| lw_kernel::pricing::initial_guide(e.4, dun) as f64).sum();
        let per_h = 60.0 / minutes as f64;
        println!("\n### {name}: {minutes} simulated minutes, {kills} resident kills ({:.0}/h), {} pieces, guide {:.0}M/h\n", kills as f64 * per_h, gear.len(), total_v * per_h / 1e6);
        println!("| Source | Pieces/h | Share of pieces | Legendary/h | Divine/h | Untiered/h | Guide value/h | Share of value | Value from L+D |");
        println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|");
        for (s, sname) in LOOT_SRC_NAMES.iter().enumerate() {
            let rows: Vec<_> = gear.iter().filter(|e| e.0 == s as u8).collect();
            if rows.is_empty() {
                continue;
            }
            let r = |k: u8| rows.iter().filter(|e| item::item(e.4).unwrap().mods.rarity == k).count() as f64 * per_h;
            let ut = rows.iter().filter(|e| item::item(e.4).unwrap().untiered()).count() as f64 * per_h;
            let v: f64 = rows.iter().map(|e| lw_kernel::pricing::initial_guide(e.4, dun) as f64).sum();
            let vld: f64 = rows.iter().filter(|e| item::item(e.4).unwrap().mods.rarity >= 3).map(|e| lw_kernel::pricing::initial_guide(e.4, dun) as f64).sum();
            println!(
                "| {sname} | {:.0} | {:.1}% | {:.2} | {:.3} | {:.3} | {:.0}M | {:.1}% | {:.0}% |",
                rows.len() as f64 * per_h,
                rows.len() as f64 * 100.0 / gear.len().max(1) as f64,
                r(3),
                r(4),
                ut,
                v * per_h / 1e6,
                v * 100.0 / total_v.max(1.0),
                vld * 100.0 / v.max(1.0)
            );
        }
        // Ordinary kills by danger band and by loot percent (luck: Fortunate gear, the Elixir
        // of Fortune).
        println!("\n| Ordinary, danger | Pieces | Legendary | Divine | Mean guide/piece |");
        println!("|---|---:|---:|---:|---:|");
        for (lo, hi) in [(1, 5), (6, 10), (11, 15), (16, 20)] {
            let rows: Vec<_> = gear.iter().filter(|e| e.0 == LOOT_SRC_ORDINARY && (lo..=hi).contains(&e.1)).collect();
            let r = |k: u8| rows.iter().filter(|e| item::item(e.4).unwrap().mods.rarity == k).count();
            let v: f64 = rows.iter().map(|e| lw_kernel::pricing::initial_guide(e.4, dun) as f64).sum();
            println!("| {lo}-{hi} | {} | {} | {} | {:.2}M |", rows.len(), r(3), r(4), v / rows.len().max(1) as f64 / 1e6);
        }
        let lucky = gear.iter().filter(|e| e.2 > 100).count();
        println!("\nPieces looted with a loot bonus above 100%: {lucky} of {} ({:.1}%).", gear.len(), lucky as f64 * 100.0 / gear.len().max(1) as f64);
    }
}
