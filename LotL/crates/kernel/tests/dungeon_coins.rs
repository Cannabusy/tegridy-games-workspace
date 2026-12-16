//! ECON-010 candidate `--dungeon-coins` (off by default; P121 §16): kills stop dropping Gold
//! Pouches, and the boss that clears an ordinary dungeon gives each player who loots it a
//! personal roll for a physical coin stack by the dungeon's danger. Pouches already owned open
//! as before. The gold is minted in the ledger when the stack lands in the loot bag, and a bag
//! that expires or is pushed out burns it, as for any coins in a bag.

use lw_kernel::class::KNIGHT;
use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::item;
use lw_kernel::progression::*;
use lw_kernel::world::{Kind, World};
use std::sync::Arc;

#[test]
fn the_flag_parses_and_is_off_live() {
    assert!(EconConfig::FLAGS.contains(&"--dungeon-coins"));
    assert!(!EconConfig::LIVE.dungeon_coins && !EconConfig::B_ALL.dungeon_coins);
    let on = EconConfig::from_args(&["--dungeon-coins".to_string()]);
    assert!(on.dungeon_coins && !on.is_live());
    assert!(on.describe().contains("coin"));
}

/// The table is DR-05's Table B: rare jackpot stacks at 2-3% a clear, amounts rising with
/// danger; at danger 20 the expected stack is 4,418 gold a clear, and the roll lands on the
/// table's chance and range.
#[test]
fn the_table_is_the_directives() {
    let (p, lo, hi) = dungeon_coin_row(20);
    assert_eq!(p as i64 * (lo + hi) / 2 / 100, 4_417); // 4,417.5 truncated
    assert_eq!(dungeon_coin_row(1), (2, 1_000, 17_500));
    assert_eq!(dungeon_coin_row(19), (3, 14_500, 277_000));
    for d in 2..=20u8 {
        let (a, b) = (dungeon_coin_row(d - 1), dungeon_coin_row(d));
        assert!(b.0 >= a.0 && b.1 >= a.1 && b.2 >= a.2, "danger {d}");
    }
    for d in [1u8, 10, 20] {
        let (pct, lo, hi) = dungeon_coin_row(d);
        let n = 200_000u64;
        let (mut hits, mut sum) = (0u64, 0i64);
        for i in 0..n {
            if let Some(g) = dungeon_coins_roll(d, lw_kernel::rng::mix(i ^ 0xD0C0)) {
                assert!((lo..=hi).contains(&g));
                hits += 1;
                sum += g;
            }
        }
        let share = hits as f64 / n as f64 * 100.0;
        assert!((share - pct as f64).abs() < 0.3, "danger {d}: {share:.2}% against {pct}%");
        let mean = sum as f64 / hits as f64;
        assert!((mean / ((lo + hi) as f64 / 2.0) - 1.0).abs() < 0.02, "danger {d}: mean {mean}");
    }
}

/// Clearing ordinary dungeons with the flag pays coin stacks into the player's own bag, and
/// the ledger balances; with the flag off no clear ever pays coins.
#[test]
fn a_dungeon_clear_pays_coin_stacks_only_with_the_flag() {
    let content = Arc::new(Content::shipped());
    let kinds: Vec<u8> = (0..content.dungeons.len() as u8).filter(|&d| !content.dungeon(d).legendary && content.dungeon(d).objective.is_none()).collect();
    assert!(!kinds.is_empty());
    let clears = |on: bool| {
        let (mut stacks, mut gold, mut n) = (0u32, 0i64, 0u32);
        // CD-05 telemetry: rolls, stacks won, their gold and Table B's expected gold.
        let mut tele = [0i64; 4];
        for seed in 0..120u64 {
            let mut w = World::new(WorldConfig { seed: 1000 + seed, seats: 0, side_tiles: 160, camps: 0 }, content.clone());
            w.econ_cfg.dungeon_coins = on;
            let kind = kinds[seed as usize % kinds.len()];
            if !w.open_instance(kind, w.terrain.realm(), 600, 0) {
                continue;
            }
            let inst = w.instances.iter().find(|i| i.open && i.dungeon == kind).copied().unwrap();
            let boss = inst.first + inst.count - 1;
            let id = w.add_character(Kind::Visitor, 1, KNIGHT);
            w.set_online(id, true);
            w.chars[id as usize].pos = w.monsters[boss as usize].pos;
            w.bags.clear();
            w.strike(boss, id, 2_000_000_000);
            w.step();
            w.step();
            if w.monsters[boss as usize].hp > 0 {
                continue;
            }
            n += 1;
            for g in w.bags.iter().filter(|b| b.owner == id).flat_map(|b| b.items) {
                if let Some(c) = item::coins_of(g) {
                    stacks += 1;
                    gold += c;
                }
            }
            w.audit().expect("coin stacks are in the ledger");
            for c in w.econ.by {
                tele[0] += c.coin_rolls as i64;
                tele[1] += c.coin_stacks as i64;
                tele[2] += c.coin_gold;
                tele[3] += c.coin_expected;
            }
            let (pct, lo, hi) = lw_kernel::progression::dungeon_coin_row(content.dungeon(kind).danger);
            assert_eq!(w.econ.by.iter().map(|c| c.coin_expected).sum::<i64>(), if on { pct as i64 * (lo + hi) / 200 } else { 0 });
            // SB-06: the by-danger counters hold the same roll, at the dungeon's danger only.
            let danger = content.dungeon(kind).danger as usize;
            for c in w.econ.by {
                assert_eq!(c.coin_by_danger[danger], [c.coin_rolls as i64, c.coin_stacks as i64, c.coin_gold, c.coin_expected]);
                assert_eq!(c.coin_by_danger.iter().enumerate().filter(|&(d, r)| d != danger && r[0] > 0).count(), 0);
            }
            if on {
                let lines = w.econ.coin_danger_lines("t\t0\t");
                assert_eq!(lines.lines().count(), 1, "{lines}");
                assert_eq!(lines.split('\t').count(), 2 + lw_kernel::world::econ::COIN_DANGER_COLUMNS.len());
            }
        }
        if on {
            assert_eq!(tele[0], n as i64, "one coin roll a clear");
            assert_eq!((tele[1], tele[2]), (stacks as i64, gold), "telemetry counts the stacks that landed");
            assert!(tele[3] > 0);
        } else {
            assert_eq!(tele, [0; 4], "no rolls counted without the flag");
        }
        (n, stacks, gold)
    };
    let (n, stacks, gold) = clears(true);
    assert!(n >= 100, "clears made: {n}");
    assert!(stacks > 0 && gold > 0, "{stacks} stacks in {n} clears");
    let (_, off, _) = clears(false);
    assert_eq!(off, 0, "no coin stacks without the flag");
}

/// Gold an hour from clear coin stacks, by dungeon, at its median clear time alone and with a
/// gap between clears (finding a portal or a key, walking in), against P121's organic gold
/// targets for the stage that runs it. Prints a table:
///
///     cargo test --release -p lw-kernel --test dungeon_coins -- --ignored --nocapture
#[test]
#[ignore]
fn measure_gold_per_hour() {
    let c = Content::shipped();
    // (dungeon id, median clear s) from docs/encounter-benchmarks.md (as in ut_rare.rs).
    let clears: [(&str, f64); 20] = [
        ("forgotten-hamlet", 31.0), ("quarantine-sector", 57.0), ("witchmire", 112.5), ("bunker-17", 111.0), ("titans-breach", 55.0),
        ("crimson-monastery", 67.0), ("demon-pit", 61.0), ("rimefathers-hall", 58.0), ("the-everspring", 69.5), ("the-last-noon", 57.0),
        ("the-hollow-fields", 51.5), ("primordial-grove", 39.0), ("crownless-keep", 63.0), ("deadmans-crossing", 70.0), ("blacksite", 63.5),
        ("broken-hour", 84.5), ("hollow-prison", 103.0), ("reflection", 110.0), ("uncreation", 119.0), ("convergence", 125.0),
    ];
    println!("| Dungeon | Danger | Chance | Stack | Expected a clear | Clears/h (clear only) | Gold/h (clear only) | Gold/h (5 min between clears) | Stage target (gold/h) |");
    println!("|---|---:|---:|---|---:|---:|---:|---:|---|");
    for (id, secs) in clears {
        let Some(d) = c.dungeons.iter().find(|d| d.id == id) else { continue };
        let (pct, lo, hi) = dungeon_coin_row(d.danger);
        let e = pct as f64 / 100.0 * (lo + hi) as f64 / 2.0;
        let (fast, slow) = (3600.0 / secs, 3600.0 / (secs + 300.0));
        // The stage by danger: the level band whose characters run it (danger 1-4 beginner ... 17-20 endgame).
        let t = &lw_kernel::pricing::GOLD_TARGETS[((d.danger as usize - 1) / 4).min(4)];
        println!("| {} | {} | {pct}% | {lo}-{hi} | {e:.0} | {fast:.0} | {:.0} | {:.0} | {} {}-{} |", d.name, d.danger, e * fast, e * slow, t.stage, t.low, t.high);
    }
}
