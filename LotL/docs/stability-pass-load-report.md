# Stability pass: stress and load report (2026-12-14)

> **Superseded for 1,000 players (2026-12-15):** after the performance pass, 1,000 networked players average 4.6 ms a step. See [performance-1000-report.md](performance-1000-report.md). The numbers below are the 7c72e19 baseline.

Phase 5 of the Stability and Economic Integrity Pass. Everything here was measured on the
build machine (4 cores, release build); nothing is estimated. Rerun with the commands below.

## What was run

| Test | File | What it checks |
|---|---|---|
| Asset-path abuse | `kernel/tests/asset_paths.rs` (`every_asset_path_balances_under_random_abuse`) | 8 players, 3 seeds × 3,000 steps of random commands across every gold and item path (Market offers with extreme values, aborts, collects, shop, bank, vault, barter, workshop, crafting, upgrades, the old order book, pets, journeys, quick slots, prestige, gold buys), with random disconnects, deaths and moves to new characters. After every step: the gold and material books balance and no item exists twice. At the end the Market's own check passes. |
| Extremes | `kernel/tests/stress.rs` (`extremes_hold`) | 12 accounts: one with a quarter of the largest possible balance, the rest with a thirty-second; full packs; banks upgraded and filled; every offer slot used at the highest price (2,000,000,000) and quantity the Market takes; sells at the highest and lowest prices. Three minutes of play, then books, copies and Market checks, then each account's bank, Market record and offers saved and reloaded into a fresh world and compared. |
| Load | `kernel/tests/stress.rs` (`load_report`, ignored) | One world with 100, 250, 500 and 1,000 resident players (the built-in AI), after 20 s warm-up, timing 120 s of steps. |

Commands:
```
cargo test --release -p lw-kernel --test asset_paths
cargo test --release -p lw-kernel --test stress
cargo test --release -p lw-kernel --test stress load_report -- --ignored --nocapture
```

## Results

**Asset paths:** all three seeds pass. Each run had Market trades (58, 25 and 75 trades worth
60,000, 24,400 and 78,400 gold), about 50 deaths and over 90 million gold sunk, with the books
balanced after every step and no duplicated item.

**Extremes:** passes. 36 trades, the largest worth 4,000,000,000,000 gold in one fill; books
balanced, no copies, and every saved account reloaded with the same bank, offers, held gold and
vault.

**Load** (one world, one core, tick budget 33.3 ms):

| Players | Avg ms | P95 | P99 | Max |
|---:|---:|---:|---:|---:|
| 100 | 2.21 | 2.50 | 2.73 | 7.19 |
| 250 | 7.42 | 8.08 | 8.80 | 11.01 |
| 500 | 19.10 | 21.95 | 23.79 | 50.51 |
| 1,000 | 53.19 | 61.11 | 64.28 | 73.09 |

Books balanced and no copies at every size.

## What this means

- Up to about 500 players a world fits the tick on this machine (P99 under 24 ms; one 50 ms step).
- **1,000 players a world does not fit today**: the average step takes 53 ms against a 33 ms
  budget, so the world would run at about 60% speed. The target in ARCHITECTURE-SPEC 4b
  (two worlds of 1,000 per machine) needs the planned per-world speed work (steps 1-2 there)
  before it holds. Nothing in this pass changed that code.
- These players are the built-in AI, which also costs time to think, so real players may cost
  less in the step and more in networking. Network bytes, snapshot gaps and memory are not
  measured here; that is the full load test with `bots` that the spec already plans once
  networking is finished.
- Two worlds on one machine were not timed together; each world is its own process and uses
  one core.
