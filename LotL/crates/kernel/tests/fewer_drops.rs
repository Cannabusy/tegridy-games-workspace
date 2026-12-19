//! ECON-BASE `--fewer-drops` candidate (off): ordinary pieces and found eggs cut by danger
//! (`FEWER_DROPS_OPEN_PCT`, `FEWER_DROPS_DUNGEON_PCT`), Legendary and Divine per kill kept;
//! bosses untouched.
//! Docs: docs/economy-baseline-2026-12-18.md.

use lw_kernel::progression::{fewer_drops_keep, thin_top, EconConfig, FEWER_DROPS_DUNGEON_PCT, FEWER_DROPS_OPEN_PCT, RARITY_B, RARITY_B_BOSS};
use lw_shared::pet::{EggConfig, EggFormula, d_quality, EGG_LIVE};
use lw_shared::rng::mix;

#[test]
fn flag_parses_and_is_off_by_default() {
    let on = EconConfig::from_args(&["--fewer-drops".to_string()]);
    assert!(on.fewer_drops && !EconConfig::LIVE.fewer_drops && !EconConfig::B_ALL.fewer_drops);
    assert_eq!(EconConfig { fewer_drops: false, ..on }, EconConfig::LIVE);
    assert!(EconConfig::FLAGS.contains(&"--fewer-drops"), "reaches child worlds");
    assert!(on.describe().contains("ordinary pieces"));
    // Early progression is cut least; nothing is cut to zero or raised.
    for t in [&FEWER_DROPS_OPEN_PCT, &FEWER_DROPS_DUNGEON_PCT] {
        assert!(t.windows(2).all(|w| w[1] <= w[0]) && t.iter().all(|&k| (1..=100).contains(&k)));
    }
    assert_eq!(FEWER_DROPS_DUNGEON_PCT, [100; 20], "dungeon trash keeps its loot (REV-102)");
    {
    }
    assert_eq!((fewer_drops_keep(&FEWER_DROPS_OPEN_PCT, 0), fewer_drops_keep(&FEWER_DROPS_OPEN_PCT, 30)), (60, 15));
}

#[test]
fn thinned_rows_keep_legendary_and_divine_per_kill() {
    for t in [&RARITY_B, &RARITY_B_BOSS] {
        for d in 1..=20u8 {
            let row = t.row(d);
            assert_eq!(thin_top(row, 100), row);
            let k = fewer_drops_keep(&FEWER_DROPS_OPEN_PCT, d);
            let th = thin_top(row, k);
            assert_eq!(th.iter().sum::<u32>(), 1_000_000, "danger {d}");
            assert_eq!((th[3], th[4]), (row[3] * 100 / k, row[4] * 100 / k), "danger {d}");
            // Uncommon and Rare keep their share of what is left.
            let (lo, tlo) = ((row[0] + row[1] + row[2]) as f64, (th[0] + th[1] + th[2]) as f64);
            assert!((th[2] as f64 / tlo - row[2] as f64 / lo).abs() < 1e-5, "danger {d}");
        }
    }
    // A row that cannot hold it caps at a million.
    assert_eq!(thin_top([0, 0, 0, 600_000, 400_000], 15), [0, 0, 0, 1_000_000, 0]);
}

#[test]
fn eggs_thin_by_the_divisor_and_keep_the_top_per_kill() {
    let d = EggConfig { formula: EggFormula::D, ..EGG_LIVE };
    let n = 2_000_000u64;
    for (danger, boss) in [(10u8, false), (20, false), (20, true)] {
        let (mut plain, mut thin) = ([0u64; 5], [0u64; 5]);
        for i in 0..n {
            let r = mix(i.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ danger as u64);
            if let Some(x) = d.kill_egg_thinned(danger, danger, boss, 0, 100, r) {
                plain[x as usize] += 1;
            }
            if let Some(x) = d.kill_egg_thinned(danger, danger, boss, 0, if boss { 100 } else { fewer_drops_keep(&FEWER_DROPS_OPEN_PCT, danger) }, r) {
                thin[x as usize] += 1;
            }
        }
        let (a, b) = (plain.iter().sum::<u64>() as f64, thin.iter().sum::<u64>() as f64);
        if boss {
            assert_eq!(plain, thin);
            continue;
        }
        let k = fewer_drops_keep(&FEWER_DROPS_OPEN_PCT, danger);
        assert!((b / a / (k as f64 / 100.0) - 1.0).abs() < 0.05, "danger {danger}: {a} vs {b}");
        // Legendary + Divine per kill, exactly from the rows (the sample is too small for them).
        let (row, th) = (d_quality(danger, false), thin_top(d_quality(danger, false), k));
        assert_eq!(th[3] as u64, row[3] as u64 * 100 / k as u64);
        assert_eq!(th[4] as u64, row[4] as u64 * 100 / k as u64);
    }
    // Another formula, or no thinning: `kill_egg` exactly.
    for i in 0..10_000u64 {
        let r = mix(i);
        assert_eq!(EGG_LIVE.kill_egg_thinned(5, 5, false, 0, 40, r), EGG_LIVE.kill_egg(5, 5, false, 0, r));
        assert_eq!(d.kill_egg_thinned(5, 5, false, 0, 100, r), d.kill_egg(5, 5, false, 0, r));
    }
}
