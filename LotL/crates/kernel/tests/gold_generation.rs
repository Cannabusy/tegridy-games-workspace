//! Gold generation, modelled from the code (S48; Austin's Economy Architecture directive,
//! "Gold": model gold creation independently from player-market income, against the proposed
//! organic targets `pricing::GOLD_TARGETS`). Nothing here changes the game.
//!
//! - `gold_sources_exactly` (fast) works out, from the game's own reward functions, every
//!   gold faucet a player has and what each pays a day and a month, and projects them per
//!   active hour at 1, 2, 4 and 8 hours of play a day. **Exact** per day; **projected** per hour.
//! - `gold_by_stage_measured` (`#[ignore]`, a measurement) runs residents (bots) in a kernel
//!   world as a **proxy** for players at each stage (by level), and measures per resident hour:
//!   kills, the Gold Pouch gold those kills create (the only gold that comes from fighting),
//!   and, kept apart, the worth of the loot dropped for them, which is **player-market income
//!   potential** (a transfer between players when sold, never gold creation). It also writes
//!   the residents' own economy (S48 resident split): items, gold, destruction, consumption and
//!   Market sales.
//!
//! Tables go to `LOTL_BENCH_OUT` (default `target/gold-generation`). From `LotL/`:
//!
//! ```text
//! cargo test --release -p lw-kernel --test gold_generation -- --nocapture
//! LOTL_GOLD_SECS=1800 cargo test --release -p lw-kernel --test gold_generation gold_by_stage_measured -- --ignored --nocapture
//! ```
//!
//! docs/gold-generation-model.md has the findings.

use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::harness::Harness;
use lw_kernel::journey::{self, BONUS, CALENDAR_DAYS, MISSIONS, MISSION_GOLD, PASS_TIERS};
use lw_kernel::pricing::{self, GOLD_TARGETS};
use lw_kernel::world::{Kind, World};
use lw_kernel::{item, town, tune};
use std::sync::Arc;

fn out_dir() -> std::path::PathBuf {
    let dir = std::env::var("LOTL_BENCH_OUT").map(std::path::PathBuf::from).unwrap_or_else(|_| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gold-generation"));
    std::fs::create_dir_all(&dir).expect("create the output folder");
    dir
}

fn write_csv(name: &str, header: &str, rows: &[String]) {
    let path = out_dir().join(name);
    let mut s = String::from(header);
    s.push('\n');
    for r in rows {
        s.push_str(r);
        s.push('\n');
    }
    std::fs::write(&path, s).expect("write a CSV");
    println!("wrote {} ({} rows)", path.display(), rows.len());
}

/// Expected Gold Pouch gold per kill at the default knob (exact: 1 in `GOLD_POUCH_ODDS`,
/// uniform 1,000-100,000).
fn pouch_gold_per_kill() -> f64 {
    let knob = tune::KNOBS[tune::POUCH].def as f64 / 100.0;
    knob / item::GOLD_POUCH_ODDS as f64 * (item::GOLD_POUCH_MIN + item::GOLD_POUCH_MAX) as f64 / 2.0
}

/// Every player gold faucet, exactly, from the reward functions: (source, gold a day, a month).
fn faucets() -> Vec<(&'static str, f64, i64)> {
    let missions_day = MISSIONS as i64 * MISSION_GOLD + BONUS.gold;
    let calendar_month: i64 = (1..=CALENDAR_DAYS).map(|d| journey::calendar_reward(d).gold).sum();
    let pass_free: i64 = (1..=PASS_TIERS).map(|t| journey::pass_reward(t, false).gold).sum();
    let pass_premium: i64 = (1..=PASS_TIERS).map(|t| journey::pass_reward(t, true).gold).sum();
    vec![
        ("daily missions (3 + bonus)", missions_day as f64, missions_day * 30),
        ("login calendar", calendar_month as f64 / 30.0, calendar_month),
        ("battle pass, free track", pass_free as f64 / 30.0, pass_free),
        ("battle pass, premium track (costs 10M)", pass_premium as f64 / 30.0, pass_premium),
    ]
}

#[test]
fn gold_sources_exactly() {
    let f = faucets();
    let free: f64 = f.iter().filter(|r| !r.0.contains("premium")).map(|r| r.1).sum();
    let mut rows = Vec::new();
    println!("Player gold faucets (exact, from the reward functions; a month = 30 days)");
    for (name, day, month) in &f {
        println!("  {name:<40} {day:>10.0} a day {month:>11} a month");
        rows.push(format!("{name},exact,{day:.0},{month}"));
    }
    println!("  Gold Pouch: {:.4} gold per kill (exact expectation)", pouch_gold_per_kill());
    rows.push(format!("gold pouch per kill,exact,{:.4},", pouch_gold_per_kill()));
    rows.push("kill gold (coins from a kill),exact,0,0".into());
    rows.push(format!("NPC sales of loot,exact,{},", pricing::npc_sell_value(item::weapon(0, 3)).unwrap_or(0)));
    rows.push("gathering (gold),exact,0,0".into());
    write_csv("gold_sources_exact.csv", "source,kind,gold_per_day,gold_per_month", &rows);

    // Per active hour: the daily faucets do not grow with play, so their hourly worth falls
    // with hours played. Pouch gold at a measured kill rate is added in the measured run.
    let mut rows = Vec::new();
    println!("\nTime-gated faucets per active hour (projected; free track, no premium pass):");
    for hours in [1.0f64, 2.0, 4.0, 8.0] {
        let per_hour = free / hours;
        println!("  {hours} h a day: {per_hour:>8.0} gold per active hour");
        for t in &GOLD_TARGETS {
            let verdict = if per_hour < t.low as f64 { "below" } else if per_hour > t.high as f64 { "above" } else { "within" };
            rows.push(format!("{},{hours},{per_hour:.0},{},{},{verdict}", t.stage, t.low, t.high));
        }
    }
    write_csv("time_gated_per_hour.csv", "stage,hours_per_day,projected_gold_per_hour,target_low,target_high,verdict", &rows);
    // Pinned so a change to any faucet shows up here.
    assert_eq!(MISSIONS as i64 * MISSION_GOLD + BONUS.gold, 16_000);
    assert!(f.iter().all(|r| r.2 > 0));
    assert!(pricing::npc_sell_value(item::weapon(0, 3)).is_none(), "the shop never buys: no NPC gold for loot");
    assert!(pouch_gold_per_kill() < 1.0, "fighting creates almost no gold");
}

#[test]
#[ignore]
fn gold_by_stage_measured() {
    let residents: u32 = std::env::var("LOTL_GOLD_RESIDENTS").ok().and_then(|v| v.parse().ok()).unwrap_or(120);
    let run_s: u32 = std::env::var("LOTL_GOLD_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(1800);
    let seeds: Vec<u64> = std::env::var("LOTL_GOLD_SEEDS").ok().map(|v| v.split(',').filter_map(|s| s.parse().ok()).collect()).unwrap_or(vec![48, 49]);
    let mut stage_rows = Vec::new();
    let mut econ_rows = Vec::new();
    let free_per_day: f64 = faucets().iter().filter(|r| !r.0.contains("premium")).map(|r| r.1).sum();
    for &seed in &seeds {
      // A fresh world (every resident starts at level 1: the beginner and early stages) and a
      // matured one (levels spread 1-20: the later stages).
      for matured in [false, true] {
        let t0 = std::time::Instant::now();
        let mut h = Harness::new(WorldConfig::for_seats(seed, residents), Arc::new(Content::shipped()), 0);
        if matured {
            h.mature();
        }
        // Warm-up: 300 s for a matured world; 20 s for a fresh one, so the beginner levels
        // (1-4), which residents pass in minutes, are still where the measurement starts.
        for _ in 0..secs(if matured { 300 } else { 20 }) {
            h.step();
        }
        let n = h.world.chars.len();
        let start_level: Vec<u16> = h.world.chars.iter().map(|c| c.level).collect();
        let kills0: Vec<u32> = h.world.chars.iter().map(|c| c.kills).collect();
        let at = |w: &World, i: usize| w.watch.per.get(i).copied().unwrap_or_default();
        let loot0: Vec<(i64, i64, u32)> = (0..n).map(|i| at(&h.world, i)).map(|p| (p.loot_plain, p.loot_own, p.pouches)).collect();
        let res0 = h.world.watch.residents;
        let market0 = h.world.watch.resident_market;
        let mut online = vec![0u64; n];
        for k in 0..secs(run_s) {
            h.step();
            if k % TICK_HZ == 0 {
                for (i, c) in h.world.chars.iter().enumerate() {
                    online[i] += (c.online && c.kind == Kind::Resident) as u64;
                }
            }
        }
        // Per resident: kill loot dropped for it (plain worth, own worth) and pouches.
        let loot: Vec<(i64, i64, u64)> = (0..n).map(|i| at(&h.world, i)).zip(&loot0).map(|(p, l)| (p.loot_plain - l.0, p.loot_own - l.1, (p.pouches - l.2) as u64)).collect();
        h.world.audit().expect("the books balance");
        let how = format!("measured (kernel simulation, {residents} residents (bots) as a proxy for players, no players and no admin activity, {} world, seed {seed}, {run_s} s after {} s warm-up; stage by level at the start of the measurement)", if matured { "matured" } else { "fresh" }, if matured { 300 } else { 20 });
        // By stage (start level).
        #[derive(Default, Clone, Copy)]
        struct Acc {
            chars: u64,
            secs: u64,
            kills: u64,
            plain: i64,
            own: i64,
            pouches: u64,
        }
        let mut by = [Acc::default(); 5];
        let mut per_char: Vec<(f64, usize)> = Vec::new();
        for i in 0..n {
            if h.world.chars[i].kind != Kind::Resident || online[i] < 60 {
                continue;
            }
            let s = pricing::stage_of(start_level[i]);
            let a = &mut by[s];
            let kills = h.world.chars[i].kills.saturating_sub(kills0[i]) as u64;
            a.chars += 1;
            a.secs += online[i];
            a.kills += kills;
            a.plain += loot[i].0;
            a.own += loot[i].1;
            a.pouches += loot[i].2;
            if s == 4 {
                per_char.push((kills as f64 * 3600.0 / online[i] as f64, i));
            }
        }
        // Exceptional: the top tenth of endgame residents by kills an hour.
        per_char.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        let top: Vec<usize> = per_char.iter().take((per_char.len() / 10).max(1)).map(|p| p.1).collect();
        let mut ex = Acc::default();
        for &i in &top {
            ex.chars += 1;
            ex.secs += online[i];
            ex.kills += h.world.chars[i].kills.saturating_sub(kills0[i]) as u64;
            ex.plain += loot[i].0;
            ex.own += loot[i].1;
            ex.pouches += loot[i].2;
        }
        println!("seed {seed} {} world: {:.0} s wall", if matured { "matured" } else { "fresh" }, t0.elapsed().as_secs_f64());
        println!("  {:<12} {:>5} {:>9} {:>11} {:>12} {:>14} {:>14} | target", "stage", "res", "kills/h", "pouch g/h", "time-gated", "loot plain/h", "loot own/h");
        for (s, a) in by.iter().chain(std::iter::once(&ex)).enumerate() {
            let t = GOLD_TARGETS[s];
            let hours = a.secs as f64 / 3600.0;
            if hours == 0.0 {
                continue;
            }
            let kills_h = a.kills as f64 / hours;
            let pouch_h = kills_h * pouch_gold_per_kill();
            let pouches_h = a.pouches as f64 / hours;
            let plain_h = a.plain as f64 / hours;
            let own_h = a.own as f64 / hours;
            println!("  {:<12} {:>5} {:>9.0} {:>11.1} {:>12} {:>14.0} {:>14.0} | {}-{}", t.stage, a.chars, kills_h, pouch_h, "see below", plain_h, own_h, t.low, t.high);
            for hours_a_day in [2.0f64, 4.0] {
                let created = free_per_day / hours_a_day + pouch_h;
                let verdict = if created < t.low as f64 { "below" } else if created > t.high as f64 { "above" } else { "within" };
                stage_rows.push(format!(
                    "{seed},{},{},{},{:.2},{kills_h:.0},{pouch_h:.1},{pouches_h:.3},{hours_a_day},{:.0},{created:.0},{},{},{verdict},{plain_h:.0},{own_h:.0},{how}",
                    if matured { "matured" } else { "fresh" }, t.stage, a.chars, hours, free_per_day / hours_a_day, t.low, t.high
                ));
            }
        }
        // The residents' own economy (S48 split), per resident hour.
        let r = h.world.watch.residents;
        let m = h.world.watch.resident_market;
        let hours = (r.played_secs - res0.played_secs) as f64 / 3600.0;
        let per = |v: f64| v / hours.max(1e-9);
        for (metric, v) in [
            ("gold_made (daily gold, pouches)", (r.gold_made - res0.gold_made) as f64),
            ("gold_removed (shop, fees, tax, upgrades)", (r.gold_removed - res0.gold_removed) as f64),
            ("gear_dropped (items)", (r.gear_dropped - res0.gear_dropped) as f64),
            ("rare_dropped (items)", (r.rare_dropped - res0.rare_dropped) as f64),
            ("lost_to_death (destruction)", (r.lost_to_death - res0.lost_to_death) as f64),
            ("used_in_crafting (consumption)", (r.used_in_crafting - res0.used_in_crafting) as f64),
            ("deaths", (r.deaths - res0.deaths) as f64),
            ("kills", (r.kills - res0.kills) as f64),
            ("gathered", (r.gathered - res0.gathered) as f64),
            ("market sold units", (m.sold_units - market0.sold_units) as f64),
            ("market sold gold", (m.sold_gold - market0.sold_gold) as f64),
            ("market tax paid", (m.tax - market0.tax) as f64),
            ("market bought units (kernel refuses: expect 0)", (m.bought_units - market0.bought_units) as f64),
        ] {
            econ_rows.push(format!("{seed},{},{residents},{run_s},{metric},{v:.0},{:.2},{how}", if matured { "matured" } else { "fresh" }, per(v)));
        }
        econ_rows.push(format!("{seed},{},{residents},{run_s},resident hours online,{hours:.2},,{how}", if matured { "matured" } else { "fresh" }));
        let line = h.world.watch_report("");
        econ_rows.push(format!("{seed},{},{residents},{run_s},stock line (economy-residents.tsv),\"{}\",,{how}", if matured { "matured" } else { "fresh" }, line.trim_end().replace('\t', " ")));
        println!("  residents' economy: {:.1} resident hours; {}", hours, line.trim_end().replace('\t', " "));
      }
    }
    write_csv("gold_by_stage_measured.csv", "seed,world,stage,residents,resident_hours,kills_per_hour,pouch_gold_per_hour,pouches_dropped_per_hour,hours_played_a_day,time_gated_gold_per_hour,organic_gold_per_hour,target_low,target_high,verdict,loot_plain_worth_per_hour,loot_own_worth_per_hour,measurement", &stage_rows);
    write_csv("resident_economy_measured.csv", "seed,world,residents,measured_s,metric,total,per_resident_hour,measurement", &econ_rows);
    let _ = town::MAX_PRICE;
}
