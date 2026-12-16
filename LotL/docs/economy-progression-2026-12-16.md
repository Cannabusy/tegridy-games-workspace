# Loot, gathering and upgrades: measurements and candidates (S59, 2026-12-16)

Austin's amendment P121-A ([DIRECTIVE-AMENDMENT-P121-A.md](DIRECTIVE-AMENDMENT-P121-A.md))
§2-7 and §10. **Every candidate number here is a candidate, not approved.** Each candidate is
behind a server flag that is off by default; with every flag off the game is today's, byte for
byte (`crates/kernel/tests/econ_progression.rs`: `switches_off_are_the_live_game` and
`live_rolls_are_unchanged`, both pinned on main `6a56d85` before S59 changed a line, and
checked there again). Nothing here is deployed.

| Flag (server, test worlds only) | What it switches | Code |
|---|---|---|
| `--rarity-candidate` | Ordinary equipment rarity from §3's table by encounter danger, instead of the chained ordinary profile (`loot::Q_ORDINARY`). Only kills whose gear goes by the ordinary profile; bosses and any dungeon or boss rule that sets its own profile keep theirs | `progression::RARITY_P121A`, `item::drop_for_ppm`, `world.rs` `roll_loot` |
| `--gather-candidate` | Yield percent per node kind (ore, coal, fishing) before the mode and Prospector | `progression::GATHER_P121A`, `kernel/src/gather.rs` |
| `--upgrade-candidate` | The forge raises rarity for bars of the item tier's metal plus essence, instead of iron ore | `progression::upgrade_*`, `kernel/src/stations.rs` `OP_FORGE` |

A world server started with any of them passes it to its child worlds, and prints
`economy: ... (S59 candidates: experimental, not for a public world)`. Protocol unchanged (121):
no wire or save type changed. With `--upgrade-candidate` on, the client still shows the live
forge cost in iron ore (it reads the shared `workshop::forge_plan`); that is acceptable for a
measurement server and must be wired before any approval.

## 1. Live loot per active hour, by danger (§2)

**How measured.** `measure_loot_by_danger` (`#[ignore]`, 7 s): 200,000 ordinary pieces per
danger drawn through the game's own `item::drop_for_q` (live) and `item::drop_for_ppm`
(candidate) from the same rolls, every class and theme, each priced at its initial Market guide
(`pricing::initial_guide`: tier price x rarity x unique enchantment). The gear chance per kill
is the live ring table (`loot::LIVE`, chances by tier). Per hour = kills/h x gear chance x the
measured shares. Two kill rates: **700 kills/h** for a fresh character (residents measured
611-814 kills/h at rings 1-11, [gold-generation-model.md](gold-generation-model.md)) and
**2,600 kills/h** for an endgame character farming low danger (S42 back-to-back Archer at
danger 10; danger 1 measured up to 13,500, [loot-candidate-comparison.md](loot-candidate-comparison.md)).
Plain build, permadeath; the max loot build (Fortunate IV x4 and an Elixir of Fortune) raises
the gear chance 11% to 17%, x1.545, on every column. Waits are Poisson (mean 1/rate, median
ln2/rate, p90 ln10/rate, p99 ln100/rate).

    cargo test --release -p lw-kernel --test econ_progression measure_loot_by_danger -- --ignored --nocapture

Live rarity, conditional on an ordinary piece (exact, `progression::chain_ppm`): **Common 60%,
Uncommon 26%, Rare 10.5%, Legendary 3.43%, Divine 0.07% at every danger 1-20.** The chain
(`Q_ORDINARY` = 40/35/25/2 per step) has no danger term at all: a danger 1 wolf rolls Legendary
as often per piece as a danger 20 monster. Bosses (`Q_BOSS`): 30 / 35 / 22.75 / 11.5 / 0.735%,
also flat.

### Per piece, live and candidate

| Danger | Gear/kill | Tier range | Live C/U/R/L/D % | Cand C/U/R/L/D % | Guide/piece live (mean / median) | Guide/piece cand (mean) | Legendary guide (mean) | Divine guide (mean) |
|---:|---:|---|---|---|---|---|---:|---:|
| 1 | 5.0% | T0-T1 | 59.888 / 26.069 / 10.574 / 3.407 / 0.063 | 85.002 / 13.007 / 1.948 / 0.041 / 0.002 | 8451 / 1600 | 3150 | 111883 | 676032 |
| 2 | 5.0% | T0-T1 | 60.047 / 26.055 / 10.476 / 3.346 / 0.075 | 85.067 / 12.989 / 1.891 / 0.053 / 0.001 | 8376 / 1600 | 3142 | 111193 | 587152 |
| 3 | 6.0% | T0-T2 | 59.853 / 26.108 / 10.551 / 3.420 / 0.068 | 79.954 / 17.119 / 2.825 / 0.098 / 0.005 | 24454 / 6000 | 9877 | 323066 | 1804706 |
| 4 | 6.0% | T0-T3 | 60.143 / 25.980 / 10.418 / 3.380 / 0.079 | 79.823 / 17.148 / 2.920 / 0.108 / 0.002 | 101600 / 30000 | 41388 | 1332207 | 7481019 |
| 5 | 7.0% | T0-T3 | 59.953 / 25.998 / 10.517 / 3.461 / 0.072 | 75.057 / 19.909 / 4.846 / 0.188 / 0.002 | 102837 / 30000 | 45863 | 1344791 | 7501389 |
| 6 | 7.0% | T1-T4 | 59.913 / 26.126 / 10.477 / 3.414 / 0.070 | 74.975 / 20.024 / 4.796 / 0.198 / 0.005 | 344786 / 100000 | 155438 | 4550539 | 26917986 |
| 7 | 8.0% | T1-T5 | 60.179 / 25.913 / 10.429 / 3.412 / 0.067 | 70.067 / 22.987 / 6.609 / 0.327 / 0.011 | 1099221 / 400000 | 559893 | 14385387 | 81649624 |
| 8 | 9.0% | T1-T5 | 60.141 / 25.843 / 10.422 / 3.523 / 0.071 | 69.730 / 23.227 / 6.682 / 0.348 / 0.013 | 1107498 / 400000 | 564290 | 14327226 | 67933803 |
| 9 | 10.0% | T2-T6 | 59.946 / 25.945 / 10.544 / 3.491 / 0.074 | 64.999 / 26.009 / 8.443 / 0.531 / 0.018 | 3080241 / 960000 | 1728140 | 39597422 | 237283784 |
| 10 | 11.0% | T2-T6 | 59.877 / 26.093 / 10.475 / 3.486 / 0.069 | 65.097 / 25.962 / 8.427 / 0.498 / 0.017 | 6733034 / 2800000 | 3733292 | 87927424 | 497028986 |
| 11 | 11.0% | T3-T8 | 60.056 / 26.034 / 10.434 / 3.400 / 0.077 | 59.983 / 27.982 / 11.200 / 0.809 / 0.026 | 16818571 / 6400000 | 10936835 | 222088706 | 1065571429 |
| 12 | 11.0% | T3-T8 | 59.978 / 25.956 / 10.612 / 3.378 / 0.075 | 59.873 / 28.026 / 11.290 / 0.772 / 0.040 | 16784677 / 6400000 | 10993404 | 222194612 | 1088516556 |
| 13 | 11.0% | T3-T8 | 60.088 / 25.938 / 10.471 / 3.435 / 0.069 | 54.821 / 30.241 / 13.722 / 1.163 / 0.054 | 16890008 / 6400000 | 12604564 | 223238020 | 1127912409 |
| 14 | 11.0% | T3-T9 | 60.045 / 25.840 / 10.604 / 3.446 / 0.066 | 54.925 / 30.147 / 13.769 / 1.108 / 0.051 | 35453570 / 14400000 | 26382745 | 472769409 | 1403863636 |
| 15 | 11.0% | T3-T9 | 59.956 / 26.052 / 10.529 / 3.386 / 0.077 | 49.993 / 31.997 / 16.194 / 1.728 / 0.087 | 35184108 / 14400000 | 31096249 | 467272405 | 1439935065 |
| 16 | 11.0% | T3-T9 | 60.121 / 25.942 / 10.450 / 3.414 / 0.073 | 49.951 / 31.965 / 16.270 / 1.740 / 0.074 | 35409070 / 14400000 | 31093412 | 470937903 | 1502191781 |
| 17 | 11.0% | T4-T10 | 59.972 / 26.084 / 10.431 / 3.442 / 0.072 | 45.041 / 34.159 / 18.331 / 2.352 / 0.117 | 70973141 / 32000000 | 72089071 | 878776115 | 1619448276 |
| 18 | 11.0% | T4-T10 | 59.982 / 26.208 / 10.380 / 3.365 / 0.065 | 44.959 / 34.086 / 18.459 / 2.381 / 0.116 | 69771120 / 32000000 | 72742228 | 868436850 | 1673953488 |
| 19 | 11.0% | T4-T10 | 59.801 / 26.180 / 10.456 / 3.493 / 0.071 | 40.199 / 35.855 / 20.916 / 2.828 / 0.203 | 71922415 / 32000000 | 80455820 | 889011883 | 1723496503 |
| 20 | 11.0% | T4-T10 | 60.093 / 25.828 / 10.610 / 3.403 / 0.066 | 34.938 / 38.072 / 23.125 / 3.553 / 0.312 | 122591231 / 72000000 | 157510821 | 1279155451 | 1918181818 |

### Per active hour, fresh 700 kills/h, plain build, permadeath (live / candidate)
| Danger | Pieces/h | Legendary/h | Divine/h | Guide value/h | Legendary wait, live: mean | median | p90 / p99 | Divine wait, live: mean | median | p90 / p99 | Divine wait, cand: mean | median | p90 / p99 |
|---:|---:|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 35 | 1.2 / 0.01 | 0.02 / 0.0005 | 0.3M / 0.1M | 50 min | 35 min | 1.9 h / 3.9 h | 45.4 h | 31.4 h | 104.4 h / 208.9 h | 1904.8 h | 1320.3 h | 4385.9 h / 8771.8 h |
| 2 | 35 | 1.2 / 0.02 | 0.03 / 0.0002 | 0.3M / 0.1M | 51 min | 36 min | 2.0 h / 3.9 h | 37.8 h | 26.2 h | 87.1 h / 174.3 h | 5714.3 h | 3960.8 h | 13157.6 h / 26315.3 h |
| 3 | 42 | 1.4 / 0.04 | 0.03 / 0.0023 | 1.0M / 0.4M | 42 min | 29 min | 1.6 h / 3.2 h | 35.0 h | 24.3 h | 80.6 h / 161.2 h | 432.9 h | 300.1 h | 996.8 h / 1993.6 h |
| 4 | 42 | 1.4 / 0.05 | 0.03 / 0.0006 | 4.3M / 1.7M | 42 min | 29 min | 1.6 h / 3.2 h | 30.3 h | 21.0 h | 69.8 h / 139.7 h | 1587.3 h | 1100.2 h | 3654.9 h / 7309.8 h |
| 5 | 49 | 1.7 / 0.09 | 0.04 / 0.0007 | 5.0M / 2.2M | 35 min | 25 min | 1.4 h / 2.7 h | 28.3 h | 19.6 h | 65.3 h / 130.5 h | 1360.5 h | 943.1 h | 3132.8 h / 6265.5 h |
| 6 | 49 | 1.7 / 0.10 | 0.03 / 0.0027 | 16.9M / 7.6M | 36 min | 25 min | 1.4 h / 2.8 h | 29.4 h | 20.4 h | 67.6 h / 135.2 h | 371.1 h | 257.2 h | 854.4 h / 1708.8 h |
| 7 | 56 | 1.9 / 0.18 | 0.04 / 0.0059 | 61.6M / 31.4M | 31 min | 22 min | 1.2 h / 2.4 h | 26.9 h | 18.6 h | 61.8 h / 123.7 h | 170.1 h | 117.9 h | 391.6 h / 783.2 h |
| 8 | 63 | 2.2 / 0.22 | 0.04 / 0.0079 | 69.8M / 35.6M | 27 min | 19 min | 1.0 h / 2.1 h | 22.4 h | 15.5 h | 51.5 h / 103.0 h | 127.0 h | 88.0 h | 292.4 h / 584.8 h |
| 9 | 70 | 2.4 / 0.37 | 0.05 / 0.0129 | 215.6M / 121.0M | 25 min | 17 min | 57 min / 1.9 h | 19.3 h | 13.4 h | 44.5 h / 88.9 h | 77.2 h | 53.5 h | 177.8 h / 355.6 h |
| 10 | 77 | 2.7 / 0.38 | 0.05 / 0.0127 | 518.4M / 287.5M | 22 min | 15 min | 51 min / 1.7 h | 18.8 h | 13.0 h | 43.3 h / 86.7 h | 78.7 h | 54.6 h | 181.2 h / 362.5 h |
| 11 | 77 | 2.6 / 0.62 | 0.06 / 0.0200 | 1295.0M / 842.1M | 23 min | 16 min | 53 min / 1.8 h | 16.9 h | 11.7 h | 38.8 h / 77.7 h | 50.0 h | 34.6 h | 115.0 h / 230.0 h |
| 12 | 77 | 2.6 / 0.59 | 0.06 / 0.0304 | 1292.4M / 846.5M | 23 min | 16 min | 53 min / 1.8 h | 17.2 h | 11.9 h | 39.6 h / 79.2 h | 32.9 h | 22.8 h | 75.7 h / 151.4 h |
| 13 | 77 | 2.6 / 0.90 | 0.05 / 0.0416 | 1300.5M / 970.6M | 23 min | 16 min | 52 min / 1.7 h | 19.0 h | 13.1 h | 43.7 h / 87.3 h | 24.1 h | 16.7 h | 55.4 h / 110.8 h |
| 14 | 77 | 2.7 / 0.85 | 0.05 / 0.0389 | 2729.9M / 2031.5M | 23 min | 16 min | 52 min / 1.7 h | 19.7 h | 13.6 h | 45.3 h / 90.6 h | 25.7 h | 17.8 h | 59.2 h / 118.4 h |
| 15 | 77 | 2.6 / 1.33 | 0.06 / 0.0670 | 2709.2M / 2394.4M | 23 min | 16 min | 53 min / 1.8 h | 16.9 h | 11.7 h | 38.8 h / 77.7 h | 14.9 h | 10.3 h | 34.4 h / 68.7 h |
| 16 | 77 | 2.6 / 1.34 | 0.06 / 0.0570 | 2726.5M / 2394.2M | 23 min | 16 min | 53 min / 1.8 h | 17.8 h | 12.3 h | 41.0 h / 81.9 h | 17.6 h | 12.2 h | 40.4 h / 80.8 h |
| 17 | 77 | 2.6 / 1.81 | 0.06 / 0.0901 | 5464.9M / 5550.9M | 23 min | 16 min | 52 min / 1.7 h | 17.9 h | 12.4 h | 41.2 h / 82.5 h | 11.1 h | 7.7 h | 25.6 h / 51.1 h |
| 18 | 77 | 2.6 / 1.83 | 0.05 / 0.0893 | 5372.4M / 5601.2M | 23 min | 16 min | 53 min / 1.8 h | 20.1 h | 14.0 h | 46.4 h / 92.7 h | 11.2 h | 7.8 h | 25.8 h / 51.6 h |
| 19 | 77 | 2.7 / 2.18 | 0.06 / 0.1559 | 5538.0M / 6195.1M | 22 min | 15 min | 51 min / 1.7 h | 18.2 h | 12.6 h | 41.8 h / 83.6 h | 6.4 h | 4.4 h | 14.8 h / 29.5 h |
| 20 | 77 | 2.6 / 2.74 | 0.05 / 0.2402 | 9439.5M / 12128.3M | 23 min | 16 min | 53 min / 1.8 h | 19.7 h | 13.6 h | 45.3 h / 90.6 h | 4.2 h | 2.9 h | 9.6 h / 19.2 h |

### Per active hour, endgame 2,600 kills/h, plain build, permadeath (live / candidate)
| Danger | Pieces/h | Legendary/h | Divine/h | Guide value/h | Legendary wait, live: mean | median | p90 / p99 | Divine wait, live: mean | median | p90 / p99 | Divine wait, cand: mean | median | p90 / p99 |
|---:|---:|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 130 | 4.4 / 0.05 | 0.08 / 0.0019 | 1.1M / 0.4M | 14 min | 9 min | 31 min / 1.0 h | 12.2 h | 8.5 h | 28.1 h / 56.2 h | 512.8 h | 355.5 h | 1180.8 h / 2361.6 h |
| 2 | 130 | 4.4 / 0.07 | 0.10 / 0.0006 | 1.1M / 0.4M | 14 min | 10 min | 32 min / 1.1 h | 10.2 h | 7.1 h | 23.5 h / 46.9 h | 1538.5 h | 1066.4 h | 3542.4 h / 7084.9 h |
| 3 | 156 | 5.3 / 0.15 | 0.11 / 0.0086 | 3.8M / 1.5M | 11 min | 8 min | 26 min / 52 min | 9.4 h | 6.5 h | 21.7 h / 43.4 h | 116.6 h | 80.8 h | 268.4 h / 536.7 h |
| 4 | 156 | 5.3 / 0.17 | 0.12 / 0.0023 | 15.8M / 6.5M | 11 min | 8 min | 26 min / 52 min | 8.2 h | 5.7 h | 18.8 h / 37.6 h | 427.4 h | 296.2 h | 984.0 h / 1968.0 h |
| 5 | 182 | 6.3 / 0.34 | 0.13 / 0.0027 | 18.7M / 8.3M | 10 min | 7 min | 22 min / 44 min | 7.6 h | 5.3 h | 17.6 h / 35.1 h | 366.3 h | 253.9 h | 843.4 h / 1686.9 h |
| 6 | 182 | 6.2 / 0.36 | 0.13 / 0.0100 | 62.8M / 28.3M | 10 min | 7 min | 22 min / 44 min | 7.9 h | 5.5 h | 18.2 h / 36.4 h | 99.9 h | 69.2 h | 230.0 h / 460.1 h |
| 7 | 208 | 7.1 / 0.68 | 0.14 / 0.0218 | 228.6M / 116.5M | 8 min | 6 min | 19 min / 39 min | 7.2 h | 5.0 h | 16.6 h / 33.3 h | 45.8 h | 31.7 h | 105.4 h / 210.9 h |
| 8 | 234 | 8.2 / 0.82 | 0.17 / 0.0293 | 259.2M / 132.0M | 7 min | 5 min | 17 min / 34 min | 6.0 h | 4.2 h | 13.9 h / 27.7 h | 34.2 h | 23.7 h | 78.7 h / 157.4 h |
| 9 | 260 | 9.1 / 1.38 | 0.19 / 0.0481 | 800.9M / 449.3M | 7 min | 5 min | 15 min / 30 min | 5.2 h | 3.6 h | 12.0 h / 23.9 h | 20.8 h | 14.4 h | 47.9 h / 95.7 h |
| 10 | 286 | 10.0 / 1.43 | 0.20 / 0.0472 | 1925.6M / 1067.7M | 6 min | 4 min | 14 min / 28 min | 5.1 h | 3.5 h | 11.7 h / 23.3 h | 21.2 h | 14.7 h | 48.8 h / 97.6 h |
| 11 | 286 | 9.7 / 2.32 | 0.22 / 0.0744 | 4810.1M / 3127.9M | 6 min | 4 min | 14 min / 28 min | 4.5 h | 3.1 h | 10.5 h / 20.9 h | 13.4 h | 9.3 h | 31.0 h / 61.9 h |
| 12 | 286 | 9.7 / 2.21 | 0.22 / 0.1130 | 4800.4M / 3144.1M | 6 min | 4 min | 14 min / 29 min | 4.6 h | 3.2 h | 10.7 h / 21.3 h | 8.9 h | 6.1 h | 20.4 h / 40.8 h |
| 13 | 286 | 9.8 / 3.32 | 0.20 / 0.1544 | 4830.5M / 3604.9M | 6 min | 4 min | 14 min / 28 min | 5.1 h | 3.5 h | 11.8 h / 23.5 h | 6.5 h | 4.5 h | 14.9 h / 29.8 h |
| 14 | 286 | 9.9 / 3.17 | 0.19 / 0.1444 | 10139.7M / 7545.5M | 6 min | 4 min | 14 min / 28 min | 5.3 h | 3.7 h | 12.2 h / 24.4 h | 6.9 h | 4.8 h | 15.9 h / 31.9 h |
| 15 | 286 | 9.7 / 4.94 | 0.22 / 0.2488 | 10062.7M / 8893.5M | 6 min | 4 min | 14 min / 29 min | 4.5 h | 3.1 h | 10.5 h / 20.9 h | 4.0 h | 2.8 h | 9.3 h / 18.5 h |
| 16 | 286 | 9.8 / 4.97 | 0.21 / 0.2116 | 10127.0M / 8892.7M | 6 min | 4 min | 14 min / 28 min | 4.8 h | 3.3 h | 11.0 h / 22.1 h | 4.7 h | 3.3 h | 10.9 h / 21.8 h |
| 17 | 286 | 9.8 / 6.73 | 0.21 / 0.3346 | 20298.3M / 20617.5M | 6 min | 4 min | 14 min / 28 min | 4.8 h | 3.3 h | 11.1 h / 22.2 h | 3.0 h | 2.1 h | 6.9 h / 13.8 h |
| 18 | 286 | 9.6 / 6.81 | 0.18 / 0.3318 | 19954.5M / 20804.3M | 6 min | 4 min | 14 min / 29 min | 5.4 h | 3.8 h | 12.5 h / 25.0 h | 3.0 h | 2.1 h | 6.9 h / 13.9 h |
| 19 | 286 | 10.0 / 8.09 | 0.20 / 0.5792 | 20569.8M / 23010.4M | 6 min | 4 min | 14 min / 28 min | 4.9 h | 3.4 h | 11.3 h / 22.5 h | 1.7 h | 1.2 h | 4.0 h / 8.0 h |
| 20 | 286 | 9.7 / 10.16 | 0.19 / 0.8923 | 35061.1M / 45048.1M | 6 min | 4 min | 14 min / 28 min | 5.3 h | 3.7 h | 12.2 h / 24.4 h | 1.1 h | 47 min | 2.6 h / 5.2 h |

### Bosses (one piece a kill, a second half the time with luck; live Q_BOSS, report only)
| Danger | Boss C/U/R/L/D % | Guide/piece | Ordinary candidate L+D % at this danger |
|---:|---|---:|---:|
| 1 | 29.83 / 35.11 / 22.82 / 11.49 / 0.75 | 75921 | 0.042 |
| 2 | 29.93 / 35.17 / 22.68 / 11.48 / 0.75 | 74197 | 0.054 |
| 3 | 29.95 / 35.11 / 22.68 / 11.53 / 0.74 | 277304 | 0.103 |
| 4 | 30.18 / 35.00 / 22.63 / 11.45 / 0.74 | 923726 | 0.110 |
| 5 | 30.04 / 34.98 / 22.74 / 11.54 / 0.70 | 942295 | 0.189 |
| 6 | 30.07 / 34.91 / 22.73 / 11.51 / 0.78 | 3072903 | 0.203 |
| 7 | 29.93 / 35.11 / 22.73 / 11.49 / 0.74 | 8301777 | 0.337 |
| 8 | 30.27 / 34.86 / 22.62 / 11.48 / 0.76 | 8223144 | 0.361 |
| 9 | 30.01 / 34.92 / 22.71 / 11.61 / 0.75 | 20841630 | 0.549 |
| 10 | 29.96 / 35.06 / 22.74 / 11.52 / 0.72 | 44735050 | 0.515 |
| 11 | 30.05 / 34.94 / 22.79 / 11.48 / 0.74 | 64622188 | 0.836 |
| 12 | 29.98 / 34.90 / 22.86 / 11.54 / 0.72 | 64337688 | 0.811 |
| 13 | 30.05 / 35.06 / 22.61 / 11.54 / 0.73 | 64588130 | 1.216 |
| 14 | 30.04 / 34.97 / 22.82 / 11.43 / 0.74 | 124013305 | 1.159 |
| 15 | 30.03 / 34.91 / 22.80 / 11.49 / 0.77 | 125235918 | 1.815 |
| 16 | 29.97 / 34.98 / 22.74 / 11.57 / 0.74 | 125805320 | 1.813 |
| 17 | 29.88 / 35.09 / 22.68 / 11.60 / 0.75 | 221158129 | 2.469 |
| 18 | 29.99 / 35.22 / 22.66 / 11.41 / 0.72 | 218693157 | 2.497 |
| 19 | 29.89 / 35.21 / 22.62 / 11.54 / 0.74 | 221215668 | 3.030 |
| 20 | 29.95 / 34.96 / 22.92 / 11.45 / 0.72 | 288437402 | 3.865 |

### Why 200M of guide value in about five minutes at danger 1-10 (supply, multipliers or both)

Both, and they multiply. At danger 10 (T2-T6 pieces) a live ordinary piece is worth 6.73M on
average at guide. Of that, **Legendary pieces carry 45%** (3.49% of pieces x 87.9M each) and
Divine 5% (0.069% x 497M); Common, Uncommon and Rare carry the other 50%.

- **Supply.** The Legendary share per piece is 3.43% at danger 1 and 3.43% at danger 20: low
  danger is not rarer, only cheaper. An endgame character at 2,600 kills/h on danger 10 finds
  286 pieces, **10 Legendary and 0.2 Divine an hour** (0.83 Legendary every five minutes; 1.29
  with the max loot build).
- **Guide multipliers.** Rarity multiplies the tier price by 1 / 2 / 5 / **20** / **100**
  (`town::RARITY_PRICE_PCT`), a unique enchantment by 3 more. A T6 weapon is 3.5M Common, 70M
  Legendary, 350M Divine (1.05B with a unique). Two Legendary T5-T6 pieces are 200M.
- **Numbers.** Danger 10 guide value per hour: 518M fresh (43M per five minutes), **1.93B
  endgame (160M per five minutes)**, 2.97B with the max loot build (**248M per five minutes**).
  At 2,600 kills/h with the max loot build, 37% of five-minute windows on danger 10 hold two
  Legendaries or more (Poisson, 1.29 a window); one Divine (237-497M on danger 9-10) is a 1.7%
  chance per five minutes and alone exceeds 200M.
- **Upgrades** add a third route to the same value: the forge makes any piece Divine for
  `300 x (tier + 2)` iron ore and nothing else (T6: 2,400 iron ore, about 470k at iron's guide
  of 196) and multiplies its guide by 100 (3.5M to 350M). Part 4 measures it.
- **Danger 14-20 feels closer** because a piece's guide there is already large Common (T8-T10
  base prices 18M-250M), so a Legendary is a smaller step over what every kill gives; the
  rarity shares are the same.

Gold that fighting creates is tiny beside this: the Gold Pouch (1 in 500,000 kills, 1k-100k
gold) is 40-82 gold an hour (gold-generation-model.md, measured); everything above is guide
value, realised only when another player buys at that price.

## 2. Candidate: rarity by danger (§3, `--rarity-candidate`, off)

The table is Austin's §3 as written (`progression::RARITY_P121A`, every row sums to 1,000,000
ppm; `rows_sum_to_a_million_and_rarity_climbs_with_danger`). Measured with it on (tables
above, "cand"): `rarity_candidate_follows_its_table` checks the shares at danger 1, 10 and 20
within 5 standard errors over 200,000 pieces, and that tier, slot and design are drawn from the
same roll exactly as live (only the rarity changes).

| Danger 10, per active hour | Live | Candidate |
|---|---:|---:|
| Legendary/h, fresh 700 kills/h | 2.7 | 0.38 |
| Divine/h, fresh | 0.05 | 0.013 |
| Median wait for a Divine, fresh | 13 h | 55 h |
| Legendary/h, endgame 2,600 kills/h | 10.0 | 1.43 |
| Guide value/h, endgame | 1.93B | 1.07B |

What it does and does not do:

- Danger 1-10 Legendary supply falls 7x (danger 10) to 70x (danger 1) and Divine 4x to 70x; Common and Uncommon rise,
  so ordinary loot for a new player stays (pieces per hour unchanged).
- **Guide value per hour at danger 1-10 falls only 45-65%**, because half of it is Common to
  Rare pieces at their tier price: the rarity table alone does not bring danger 10 under 1B an
  hour for an endgame farmer. The guide prices themselves (§7's valuation registry) must be set
  after this, as the amendment says; not done here.
- **At danger 17-20 it gives more than live**: Divine 0.31% against 0.07% at danger 20 (4.5x),
  Legendary 3.55% against 3.40%; guide value per hour at danger 20 rises 28%. That is the table
  as written; Austin should confirm it is intended.
- Bosses are unchanged by it and now dominate low-danger rarity: a live boss piece is Legendary
  11.5% and Divine 0.735% at every danger, about 235x the candidate's danger 1 ordinary Legendary
  share, and above the candidate's danger 20 ordinary row (3.5% / 0.3%). **Proposal (not
  built):** boss pieces roll the ordinary candidate row of danger + 6 (capped at 20) with at
  least Uncommon, so a danger 1 boss is a little better than danger 7 ordinary and never better
  than danger 20 ordinary. Elites: the code has none of its own (an elite is an ordinary kill).
  Set pieces (`Q_SET`, at least Rare) and Untiered (`Q_UNTIERED`, at least Rare, 10% Divine of
  Legendary) come only from tables and events, by design rare; evaluate them with the item
  valuation registry. Per-boss table in the boss section above.

## 3. Gathering (§4)

**Resources in the code** (`item::METAL_NAMES`, `RES_*`): the amendment's seven ores are all
there under the same names: Copper, Iron, Silver, Gold, Cobalt, Crimsonite, Riftstone (iron ore
is the old material `Iron Ore` and goes through the stock count and the ledger; the others are
pack stacks). Also: Coal (Coal Seam), seven ingots (Copper ... Crimsonite Ingot, **Riftsteel
Ingot** from riftstone), eight fish (Perch, Catfish, Trout, Eel, Salmon, Pufferfish, Swordfish,
Rift Koi), six foods, and the kill materials Ditch Weed (herb) and Essence.

**Rules, live** (`shared/src/gather.rs`): a vein on 1 open tile in 600 (a hash of the map, the
same for every client), a fishing spot on 1 shore tile in 40. A vein's metal is its ring's best
metal or one of the two below it (each metal spans nine rings); 1 vein in 7 from ring 9 is coal.
**Capacity:** a node is each player's own; working it **takes 3 s**, **always succeeds**, gives
**5-25 ore** (fish 1-3), and is then spent **for that player for 600 s** (no shared depletion,
no racing). **Tools:** a pickaxe works veins up to one metal past its own (coal any pickaxe), a
rod of tier t lands the first t+2 fish; the tool tier changes nothing else (no yield or speed).
**Skill:** there is no gathering skill or level. **Bonuses:** Prospector set, 2 pieces +15%
yield (measured S36), 3 pieces +15% speed, 4 pieces +25% more yield (projected; no 3- or
4-piece set can be worn today); the character mode's gathering multiplier is 100% in both modes.
**Residents** do not gather (no resident code works nodes). **Travel** is the real limit: there
are hundreds of veins of each metal per realm, so a miner never waits for one to come back.

**How measured.** `measure_gathering` (`#[ignore]`, 20 s): the five realms of a 210-seat world
(the live default), every vein of each kind from `gather::node_at`; a miner walks greedily to
the vein it can finish soonest (straight line times a detour factor), works it for the game's
time, and takes the game's own roll (`gather::roll`) times its yield, for one hour. Ordinary:
SPD 25 (5.9 tiles/s), detour 1.6, no Prospector. Advanced: SPD 50 (7.7 tiles/s), detour 1.4,
Prospector 2 pieces (+15%). Optimized: SPD 75 (9.6 tiles/s), detour 1.25, the 4-piece
Prospector (+41.5% yield, +15% speed, projected). No monsters, pack space or banking trips:
upper bounds for an active hour.

    cargo test --release -p lw-kernel --test econ_progression measure_gathering -- --ignored --nocapture

| Node | Per realm (mean of 5) | Pickaxe/rod tier | Rings | Live ore/h ordinary / advanced / optimized | Hours to 999, advanced | Candidate s / % | Candidate ore/h ordinary / advanced / optimized | Hours to 999, advanced | Target (advanced) |
|---|---:|---|---|---|---:|---:|---|---:|---|
| Copper Vein | 560 | pickaxe T0 | 1-9 | 5705 / 8387 / 13288 | 0.1 | 20 s / 19% | 389 / 486 / 713 | 2.1 | 450-500 |
| Iron Vein | 527 | pickaxe T0 | 4-12 | 4505 / 6741 / 10642 | 0.1 | 22 s / 20% | 350 / 448 / 661 | 2.2 | 425-475 |
| Silver Vein | 691 | pickaxe T1 | 7-15 | 4237 / 6621 / 10576 | 0.2 | 24 s / 21% | 341 / 430 / 635 | 2.3 | 400-450 |
| Gold Vein | 805 | pickaxe T2 | 10-18 | 3956 / 6107 / 9716 | 0.2 | 26 s / 21% | 311 / 400 / 582 | 2.5 | 375-425 |
| Cobalt Vein | 868 | pickaxe T3 | 13-20 | 4224 / 6326 / 10248 | 0.2 | 28 s / 20% | 289 / 368 / 533 | 2.7 | 350-400 |
| Crimsonite Vein | 619 | pickaxe T4 | 16-20 | 4025 / 6177 / 9737 | 0.2 | 32 s / 20% | 251 / 318 / 472 | 3.1 | 275-350 |
| Riftstone Vein | 293 | pickaxe T5 | 19-20 | 3537 / 5444 / 8753 | 0.2 | 36 s / 18% | 203 / 255 / 375 | 3.9 | 200-300 |
| Coal Seam | 611 | pickaxe T0 | 9-20 | 3233 / 5043 / 8064 | 0.2 | 24 s / 16% | 229 / 307 / 446 | 3.3 | - |
| Fishing Spot | 808 | rod T0 | shore | 561 / 878 / 1375 | 1.1 | 3 s / 100% | 561 / 878 / 1375 | 1.1 | - |

**Live: 4,000-13,000 ore an hour, 10-25x Austin's target; a stack of 999 in 5-15 minutes**
(advanced: 6-9 minutes). Fishing: 560-1,375 fish an hour.

**Candidate (`--gather-candidate`, off):** a longer working by node kind (20 s copper rising to
36 s riftstone, 24 s coal; `progression::GATHER_SECS_P121A`) and a yield percent (16-21%,
`GATHER_P121A`) on the 5-25 roll, fraction rolled for, at least 1 a working. Measured with it
on, the advanced miner lands inside every §4 band (copper 486, iron 448, silver 430, gold
400, cobalt 368, crimsonite 318, riftstone 255 an hour; **999 in 2.1-3.9 h**); ordinary is 20%
under, optimized 45-50% over (999 copper in 1.4 h). Coal 307 an hour (smelting cobalt and up
burns one coal an ingot, two ore: half the ore rate). Fishing is unchanged. The server sends the
working's time and count, so the client shows them correctly with no change.
`gather_candidate_through_the_world` checks a real working through `World`: 20 s and 1-5 copper
on, 3 s and 5-25 off.

Notes: the longer working is the candidate's main lever, because travel, not the 600 s respawn,
sets the live rate; cutting only the yield would leave 1 ore a working. Density and respawn are
alternatives, but density is part of the map every client draws (a protocol change) and a
longer respawn barely binds with hundreds of veins per metal. Optimized gathering is 1.5x
advanced: within reason, not trivialising.

**Herbalism:** there are no herb nodes. Ditch Weed (herb) is a kill material (ring material
chances, `loot::MATERIALS`), like Essence; it is not gathered, so §4's herbalism analysis
applies to kill rates (part 1). **Fishing:** 1-3 fish a working (S47), the rod tier sets which
fish; fish go into cooking (foods) and the Market. Report only; no candidate.

## 4. Upgrades: live forge and the bar candidate (§5-6)

The whole graph, unused resources and obsolete recipes: [crafting-graph-2026-12-16.md](crafting-graph-2026-12-16.md).
`measure_upgrades` (`#[ignore]`, instant) prints every tier's forge path, live and candidate;
hours are self-farmed mining at the advanced miner's measured rate (live iron 6,741 an hour;
candidate rates from part 3), two ore a bar, a coal a bar from cobalt; essence (a kill
material) apart. Weapon guide prices are `town::WEAPON_PRICES` x 100 for Divine (capped at 2B).

| Item tier | Live iron ore C>U / U>R / R>L / L>D (total) | Live hours (advanced miner) | Guide of a weapon, Common > Divine | Candidate metal | Candidate bars C>U / U>R / R>L / L>D (total) | Essence (total) | Candidate hours | Ore for it |
|---|---|---:|---|---|---|---:|---:|---:|
| T0 | 20 / 80 / 180 / 320 (600) | 0.09 | 0.001M > 0.1M | Copper | 9 / 28 / 113 / 329 (479) | 93 | 2.0 | 958 |
| T1 | 30 / 120 / 270 / 480 (900) | 0.13 | 0.006M > 0.6M | Copper | 12 / 35 / 141 / 412 (600) | 119 | 2.5 | 1200 |
| T2 | 40 / 160 / 360 / 640 (1200) | 0.18 | 0.03M > 3M | Copper | 14 / 42 / 169 / 494 (719) | 141 | 3.0 | 1438 |
| T3 | 50 / 200 / 450 / 800 (1500) | 0.22 | 0.12M > 12M | Iron | 15 / 46 / 184 / 535 (780) | 155 | 3.5 | 1560 |
| T4 | 60 / 240 / 540 / 960 (1800) | 0.27 | 0.4M > 40M | Silver | 21 / 63 / 252 / 734 (1070) | 212 | 5.0 | 2140 |
| T5 | 70 / 280 / 630 / 1120 (2100) | 0.31 | 1.2M > 120M | Gold | 24 / 71 / 282 / 824 (1201) | 238 | 6.0 | 2402 |
| T6 | 80 / 320 / 720 / 1280 (2400) | 0.36 | 3.5M > 350M | Cobalt | 16 / 47 / 188 / 549 (800) | 158 | 7.0 | 1600 |
| T7 | 90 / 360 / 810 / 1440 (2700) | 0.40 | 8M > 800M | Crimsonite | 20 / 61 / 245 / 714 (1040) | 207 | 9.9 | 2080 |
| T8 | 100 / 400 / 900 / 1600 (3000) | 0.45 | 18M > 1800M | Crimsonite | 27 / 80 / 320 / 933 (1360) | 271 | 13.0 | 2720 |
| T9 | 110 / 440 / 990 / 1760 (3300) | 0.49 | 40M > 4000M | Riftstone | 35 / 106 / 424 / 1235 (1800) | 359 | 20.0 | 3600 |
| T10 | 120 / 480 / 1080 / 1920 (3600) | 0.53 | 90M > 9000M | Riftstone | 66 / 199 / 795 / 2320 (3380) | 675 | 37.5 | 6760 |

- **Live: any piece goes Common to Divine for 600-3,600 iron ore, 5 to 32 minutes of mining,
  and its guide price x100.** A T6 weapon: 2,400 iron ore (22 minutes), 3.5M to 350M. That is
  the "Divine far too easily" finding, and a third source of the 200M-in-minutes wealth.
- **Candidate:** 2.0 h (T0) to 37.5 h (T10) of self-farmed mining, inside every §6 band
  (`upgrade_hours_are_in_austins_bands`): T1-T3 2.5-3.5 h, T4-T6 5-7 h, T7-T8 9.9-13 h, T9 20 h,
  T10 37.5 h. Legendary to Divine alone is 69% of it.
- **Combat against upgrading** (danger 10, endgame 2,600 kills/h): live, a Legendary drops every
  6 minutes and the forge makes one from a Common in 10 minutes of mining; with both candidates,
  a Legendary drop takes 42 minutes on average (1.43 an hour) and upgrading a T6 Common to
  Legendary 2.2 h of mining (31% of 7 h), Divine 7 h against a 21 h mean (15 h median) wait to drop one.
  Neither invalidates the other: dropping is faster on average for Legendary, upgrading is
  sure and predictable, and bars can be bought from gatherers.

## 5. Resource flow, live against candidate (§7)

Self-farmed, one active player, advanced miner, danger 10 for combat at 2,600 kills/h unless
said. Production per hour, what it feeds, and the time to the things players aim for.
Destruction: ore and bars are destroyed only by smelting, the bench, tools, blueprints, the
forge and station upgrades; equipment by scrapping (15% back) and softcore death (pack).
Residents gather nothing (no resident code works a node): all ore supply is players'.

| Resource or goal | Sources | Feeds | Live | With the candidates |
|---|---|---|---|---|
| Copper ore, 999 | Veins rings 1-9 | Copper ingots | 7 min (8,387/h) | 2.1 h (486/h) |
| Iron ore, 999 | Veins rings 4-12, kills, scrap | Bench, station upgrades, T0 tools, live forge, iron ingots | 9 min | 2.2 h |
| Silver / gold / cobalt ore, 999 | Veins rings 7-20 | Ingots: bench T4-T6, tools, blueprints (gold) | 9-10 min | 2.3-2.7 h |
| Crimsonite / riftstone ore, 999 | Veins rings 16-20 | Ingots: bench T7-T10, tools, blueprints | 10-11 min | 3.1-3.9 h |
| Coal, 999 | Seams rings 9-20 | Smelting cobalt and up, one cook | 12 min | 3.3 h |
| Ingots (2 ore each) | Smelting | Bench T3+, tools, blueprints; candidate forge | ore time x 2 / 999 | the same |
| Fish | Spots on shores | Cooking | 560-1,375/h | unchanged |
| Herb, essence | Kills | Bench, brews, cooks, upgrades, enchanting; candidate forge (essence) | with kills | unchanged |
| A Legendary piece, danger 10 | Kills | Market, wear, scrap | 6 min (mean) | 42 min |
| A Divine piece, danger 10 | Kills | Market, wear | 5.1 h mean, 3.5 h median | 21 h mean, 15 h median |
| A Legendary piece, danger 1 | Kills | | 14 min | 20 h |
| A Divine piece, danger 20 | Kills | | 5.3 h | 1.1 h (the §3 table is richer than live at 17-20) |
| T6 piece Common to Divine | Forge | | 2,400 iron ore, 22 min | 800 cobalt bars + coal + 158 essence, 7 h |
| T10 piece Common to Divine | Forge | | 3,600 iron ore, 32 min | 3,380 riftsteel bars + coal + 675 essence, 37.5 h |
| Guide value of drops an hour, danger 10 | Kills | | 1.93B | 1.07B (rarity only) |

What this leaves to decide (not done here, as the amendment orders): guide prices after the
rebalance (§7: a T6 Common is 3.5M and Rare x5; the rarity table alone halves danger 10 guide
value); the boss and set tables (proposal in part 2); the bench's T0-T2 recipes and the station
upgrades on copper and iron bars; Untiered upgrade costs one by one; the client's forge cost
display under `--upgrade-candidate`. Interactive comparison: the drop calculator's **Economy**
panel (`tools/drop-calc`, built copy for Austin at `tools/lotl-drop-calc.html` in the project
files).
