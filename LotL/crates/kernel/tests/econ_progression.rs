//! S59 (amendment P121-A §2-7, 2026-12-16): loot, gathering and upgrade measurements, and the
//! candidate switches (rarity by danger, gathering scale, bar upgrade recipes), all off by
//! default. The fast tests prove the switches off are today's game, byte for byte; the
//! `#[ignore]` ones print the tables of `docs/economy-progression-2026-12-16.md`:
//!
//!     cargo test --release -p lw-kernel --test econ_progression -- --ignored --nocapture

use lw_kernel::config::*;
use lw_kernel::harness::Harness;

fn pack() -> std::sync::Arc<lw_kernel::content::Content> {
    std::sync::Arc::new(lw_kernel::content::Content::shipped())
}

/// A matured world of residents fighting for two minutes: every kill's loot (gear rarity,
/// enchantments, materials) and every gathering is in the hash.
fn world_hash() -> u64 {
    let mut h = Harness::new(WorldConfig::for_seats(48, 60), pack(), 0);
    h.mature();
    for _ in 0..secs(120) {
        h.step();
    }
    h.state_hash()
}

/// The world's state with every S59 switch off, pinned on main 6a56d85 before S59 changed a
/// line: live loot, gathering and forging are byte for byte what they were.
const LIVE_HASH: u64 = 0x3f25_2798_7b8d_ebae;

#[test]
fn switches_off_are_the_live_game() {
    let got = world_hash();
    println!("world hash {got:#x}");
    assert_eq!(got, LIVE_HASH, "with every S59 switch off the world must be today's");
}

/// Every live roll S59 sits beside, folded: ordinary and boss gear at every danger, ore and
/// fish workings, forging and its ore. Pinned before S59 changed a line.
fn rolls_hash() -> u64 {
    use lw_kernel::loot::{Enchants, GearFinish, Q_BOSS, Q_ORDINARY};
    use lw_kernel::rng::mix;
    use lw_kernel::{gather as ga, item, workshop as ws};
    let mut h = 0u64;
    let mut put = |x: u64| h = mix(h ^ x);
    for i in 0..60_000u64 {
        let r = mix(i ^ 0x5959);
        let danger = (i % 20) as u8 + 1;
        for (boss, q) in [(false, Q_ORDINARY), (true, Q_BOSS)] {
            let g = item::drop_for_q(danger, boss, Some((i % 8) as u8), (i % 7) as u8, GearFinish { q, e: Enchants::Full }, r);
            put(g as u64);
            put(item::forge_rarity(g, mix(r ^ 1)) as u64);
        }
        let (thing, n) = ga::roll((i % ga::KINDS as u64) as u8, (i % 7) as u8, r);
        put(thing as u64 ^ (n as u64) << 48);
    }
    for t in 0..=11u8 {
        for to in 1..=4u8 {
            put(ws::forge_ore(t, to) as u64);
        }
    }
    h
}

const LIVE_ROLLS: u64 = 0x026a_6b7c_df89_2ded;

#[test]
fn live_rolls_are_unchanged() {
    let got = rolls_hash();
    println!("rolls hash {got:#x}");
    assert_eq!(got, LIVE_ROLLS);
}

// ---- Switches on: each does what it says ------------------------------------------------------

/// With the rarity candidate, ordinary pieces come out in the table's shares at each danger,
/// and everything but the rarity (tier, slot, design) is drawn as live from the same roll.
#[test]
fn rarity_candidate_follows_its_table() {
    use lw_kernel::progression::{RARITY_P121A, chain_ppm};
    use lw_kernel::loot::{Enchants, GearFinish, Q_ORDINARY};
    use lw_kernel::{item, rng::mix};
    let n = 200_000u64;
    for d in [1u8, 10, 20] {
        let mut got = [0u64; 5];
        for i in 0..n {
            let r = mix(i ^ 0xC0FE ^ (d as u64) << 40);
            let live = item::drop_for_q(d, false, Some((i % 8) as u8), (i % 7) as u8, GearFinish { q: Q_ORDINARY, e: Enchants::Full }, r);
            let cand = item::drop_for_ppm(d, false, Some((i % 8) as u8), (i % 7) as u8, RARITY_P121A.row(d), Enchants::Full, r);
            let (a, b) = (item::item(live).unwrap(), item::item(cand).unwrap());
            assert_eq!((a.id, a.tier, a.slot), (b.id, b.tier, b.slot), "same piece, danger {d}");
            got[b.mods.rarity as usize] += 1;
        }
        let row = RARITY_P121A.row(d);
        for k in 0..5 {
            let want = row[k] as f64 / 1e6 * n as f64;
            let sd = (want.max(1.0)).sqrt();
            assert!((got[k] as f64 - want).abs() < 5.0 * sd + 3.0, "danger {d} rarity {k}: {} vs {want:.1}", got[k]);
        }
        let _ = chain_ppm(Q_ORDINARY);
    }
}

/// With the upgrade candidate, the forge takes bars of the tier's metal and essence and no
/// iron ore; without the bars it does nothing.
#[test]
fn upgrade_candidate_takes_bars() {
    use lw_kernel::progression::{upgrade_bars, upgrade_essence, upgrade_metal};
    for t in 0..=11u8 {
        let total: u32 = (1..=4).map(|to| upgrade_bars(t, to)).sum();
        assert!(total > 0 && upgrade_metal(t) < lw_kernel::item::METALS as u8);
        assert!((1..=4).all(|to| upgrade_essence(t, to) >= 1));
        // Strictly more each step: Divine costs the most.
        assert!((2..=4).all(|to| upgrade_bars(t, to) > upgrade_bars(t, to - 1)), "tier {t}");
    }
}

// ---- Measurements (#[ignore]) -------------------------------------------------------------------

fn pct_of(n: u64, of: u64) -> f64 {
    n as f64 * 100.0 / of.max(1) as f64
}

/// Hours to the first one at `per_h` an hour (Poisson): mean, median, 90th and 99th percentile.
fn waits(per_h: f64) -> String {
    if per_h <= 0.0 {
        return "never | never | never".to_string();
    }
    let f = |h: f64| if h < 1.0 { format!("{:.0} min", h * 60.0) } else { format!("{h:.1} h") };
    format!("{} | {} | {} / {}", f(1.0 / per_h), f(std::f64::consts::LN_2 / per_h), f(10f64.ln() / per_h), f(100f64.ln() / per_h))
}

/// Part 1-2: ordinary equipment by danger, live and with the rarity candidate: the rarity
/// shares as the code rolls them, guide value (`pricing::initial_guide`) per piece, and per
/// active hour at two kill rates.
#[test]
#[ignore]
fn measure_loot_by_danger() {
    use lw_kernel::loot::{self, Enchants, GearFinish, Q_BOSS, Q_ORDINARY};
    use lw_kernel::progression::{RARITY_P121A, chain_ppm};
    use lw_kernel::{item, pricing, rng::mix};
    let content = pack();
    let dun = &content.dungeons;
    let n: u64 = std::env::var("LOTL_ECON_N").ok().and_then(|s| s.parse().ok()).unwrap_or(200_000);
    // Kill rates: 700 an hour (residents' measured 611-814 at rings 1-11, gold-generation-model.md)
    // for a fresh character; 2,600 for an endgame character at low danger (S42 back-to-back
    // Archer at danger 10; 13,500 at danger 1 is the upper bound).
    let rates = [("fresh 700 kills/h", 700.0), ("endgame 2,600 kills/h", 2600.0)];
    println!("live ordinary chain ppm {:?}, boss {:?}", chain_ppm(Q_ORDINARY), chain_ppm(Q_BOSS));
    println!("\n| Danger | Gear/kill | Tier range | Live C/U/R/L/D % | Cand C/U/R/L/D % | Guide/piece live (mean / median) | Guide/piece cand (mean) | Legendary guide (mean) | Divine guide (mean) |");
    println!("|---:|---:|---|---|---|---|---|---:|---:|");
    let mut rows = Vec::new();
    for d in 1..=20u8 {
        let (gear_bp, _) = loot::LIVE.ring_bp(d);
        let mut cnt = [[0u64; 5]; 3];
        let mut val = [0f64; 3];
        let mut vals_live = Vec::with_capacity(n as usize);
        let mut by_r = [[0f64; 5]; 1];
        let (mut tlo, mut thi) = (99u8, 0u8);
        for i in 0..n {
            let r = mix(i ^ 0xD4A6 ^ (d as u64) << 44);
            let class = Some((i % 8) as u8);
            let theme = (i % 7) as u8;
            let live = item::drop_for_q(d, false, class, theme, GearFinish { q: Q_ORDINARY, e: Enchants::Full }, r);
            let cand = item::drop_for_ppm(d, false, class, theme, RARITY_P121A.row(d), Enchants::Full, r);
            let boss = item::drop_for_q(d, true, class, theme, GearFinish { q: Q_BOSS, e: Enchants::Full }, r);
            for (k, g) in [live, cand, boss].into_iter().enumerate() {
                let it = item::item(g).unwrap();
                cnt[k][it.mods.rarity as usize] += 1;
                let v = pricing::initial_guide(g, dun) as f64;
                val[k] += v;
                if k == 0 {
                    vals_live.push(v);
                    by_r[0][it.mods.rarity as usize] += v;
                    tlo = tlo.min(it.tier);
                    thi = thi.max(it.tier);
                }
            }
        }
        vals_live.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let sh = |c: &[u64; 5]| c.iter().map(|&x| format!("{:.3}", pct_of(x, n))).collect::<Vec<_>>().join(" / ");
        let mean = |k: usize| val[k] / n as f64;
        println!(
            "| {d} | {:.1}% | T{tlo}-T{thi} | {} | {} | {:.0} / {:.0} | {:.0} | {:.0} | {:.0} |",
            gear_bp as f64 / 100.0,
            sh(&cnt[0]),
            sh(&cnt[1]),
            mean(0),
            vals_live[vals_live.len() / 2],
            mean(1),
            by_r[0][3] / cnt[0][3].max(1) as f64,
            by_r[0][4] / cnt[0][4].max(1) as f64
        );
        rows.push((d, gear_bp as f64 / 10_000.0, cnt, [mean(0), mean(1), mean(2)]));
    }
    for (name, kph) in rates {
        println!("\n### Per active hour, {name}, plain build, permadeath (live / candidate)\n");
        println!("| Danger | Pieces/h | Legendary/h | Divine/h | Guide value/h | Legendary wait, live: mean | median | p90 / p99 | Divine wait, live: mean | median | p90 / p99 | Divine wait, cand: mean | median | p90 / p99 |");
        println!("|---:|---:|---|---|---|---|---|---|---|---|---|---|---|---|");
        for (d, p, cnt, m) in &rows {
            let pieces = kph * p;
            let rate = |k: usize, r: usize| pieces * cnt[k][r] as f64 / n as f64;
            println!(
                "| {d} | {:.0} | {:.1} / {:.2} | {:.2} / {:.4} | {:.1}M / {:.1}M | {} | {} | {} |",
                pieces,
                rate(0, 3),
                rate(1, 3),
                rate(0, 4),
                rate(1, 4),
                pieces * m[0] / 1e6,
                pieces * m[1] / 1e6,
                waits(rate(0, 3)),
                waits(rate(0, 4)),
                waits(rate(1, 4))
            );
        }
    }
    println!("\n### Bosses (one piece a kill, a second half the time with luck; live Q_BOSS, report only)\n");
    println!("| Danger | Boss C/U/R/L/D % | Guide/piece | Ordinary candidate L+D % at this danger |");
    println!("|---:|---|---:|---:|");
    for (d, _, cnt, m) in &rows {
        let sh = cnt[2].iter().map(|&x| format!("{:.2}", pct_of(x, n))).collect::<Vec<_>>().join(" / ");
        println!("| {d} | {sh} | {:.0} | {:.3} |", m[2], pct_of(cnt[1][3] + cnt[1][4], n));
    }
}
