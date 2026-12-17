# Loot: live against candidate (S42, 2026-12-15)

Austin's "Protocol 107 Completion Review" §2 and §5: the candidate configuration
(`loot::CANDIDATE`, [loot-config.md](loot-config.md) §9) measured against the live one
(`loot::LIVE`, the game), before anything is finalized. **Nothing here is approved for
production; the game runs live.** Three kinds of figure, kept apart:

- **Exact**: worked out from the game's integer arithmetic (`loot::chance_per_10000`, the tier
  spread of `item::drop_for_q`, the quality profiles' closed form, `loot::mode_copies`).
- **Measured**: real kills through `World::hurt_monster` and `World::roll_loot` in the kernel,
  seeded. Each figure has its standard error; where an exact figure exists, the z score.
- **Projected**: a measured figure times a measured rate (kill or clear time). A projection,
  labelled as such: no search, travel, queue or downtime.

## How it was measured

`crates/kernel/tests/class_bench.rs`, `loot_live_vs_candidate` (`#[ignore]`, about 3 minutes on
two cores), from `LotL/`:

    LOTL_BENCH_THREADS=2 LOTL_BENCH_OUT=target/loot-compare cargo test --release -p lw-kernel --test class_bench loot_live_vs_candidate -- --ignored --nocapture

It writes `loot_live_vs_candidate.csv` (per 1,000 kills, measured beside exact, 14,280 rows),
`loot_live_vs_candidate_per_run.csv` (every non-legendary dungeon, per run),
`loot_live_vs_candidate_rates.csv` (measured kill and clear times) and
`loot_live_vs_candidate_hourly.csv` (projections). `LOTL_CMP_KILLS` sets the kills (default
50,000 per enemy and cell, bosses 25,000). The CSVs are not committed; the command gives them
back row for row. The audit package takes them with `--bench target/loot-compare`.

- **Cells**: both configurations x both character modes (permadeath, softcore at the shipped
  mode knobs: T7+, Untiered and set gear kept 25% of the time, ordinary gear 100%) x two
  legitimate loot builds (plain, loot rate 100%; and the most a player can carry, Fortunate IV
  on all four worn items, 40%, plus an Elixir of Fortune, 15%: 155%) x 44 places: an ordinary
  realm enemy (Ashpelt Wolf, `grey-wolf`) at every danger 1-20, a realm boss (Old Grizzlemaw, `old-grizzly`) at dangers 1, 5, 10,
  15, 20, and every enemy of every non-legendary dungeon (19 dungeons, each opened once and
  every enemy kind of that opening killed): 119 enemy-and-danger places x 8 = 952 cells, 40.4
  million kills.
- **Common random numbers**: a place gets the same seed under both configurations, modes and
  builds, so where the candidate changes nothing the kills give identical loot (checked: every
  realm figure at danger 1-11 and every realm boss figure is identical, to the last digit), and
  a difference is the configuration's, not chance's. The fast test
  `candidate_changes_only_what_it_says` pins this (and that every live drop at danger 20 is
  also a candidate drop).
- **What is counted**: tiered equipment (not Untiered, not set), of it the pieces of tier 8 or
  more, its rarity spread and enchanted share; Untiered and set pieces (their rarity); potions
  (and Elixirs of Fortune); other items (stat elixirs, pouches, eggs, plans, keys); every item
  but materials (no configuration changes materials).
- **Rates** (for projections): kill times of three enemies (grey-wolf, renegade-caster,
  orc-skullcrusher) alone from 7 tiles off, approach included, by the class benchmark's scripted
  controller (Knight, Archer, Priest and Wizard, mid build: early gear at danger 1, mid at 5, end
  at 10, 15 and 20); dungeon clear times of parties of four of the class played by the resident
  brain (two worlds each, 900 s limit; Convergence was cleared by none, so it has no per-hour
  figure).

## Exact: what the candidate changes per kill

Ordinary realm monster, per 10,000 kills, before the character mode (`loot_live_vs_candidate_exact.json`):

| Danger | Gear, live | Gear, candidate | With the max loot build, live / candidate | Potions, both |
|---:|---:|---:|---:|---:|
| 1-10 | 500-1100 | the same | the same | the same |
| 11 | 1100 | 1100 | 1700 / 1700 | 600 |
| 12 | 1100 | 1150 | 1700 / 1780 | 600 |
| 13 | 1100 | 1200 | 1700 / 1860 | 600 |
| 14 | 1100 | 1250 | 1700 / 1930 | 600 |
| 15 | 1100 | 1300 | 1700 / 2010 | 600 |
| 16 | 1100 | 1350 | 1700 / 2090 | 600 |
| 17 | 1100 | 1400 | 1700 / 2170 | 600 |
| 18 | 1100 | 1450 | 1700 / 2240 | 600 |
| 19 | 1100 | 1500 | 1700 / 2320 | 600 |
| 20 | 1100 | 1500 | 1700 / 2320 | 600 |

The bonus is applied to the whole per mille and to the tenths apart, each floored (as the
per-mille roll always was), so 1150 under 155% is 178 per mille, 1780, not 1782.5.

Dungeon monsters that are not bosses, with the Dungeon loot knob at its default 150%:

| Dungeon | Tier / danger | Ring row, live / candidate | Gear chance (live / candidate where they differ) | Potion chance |
|---|---|---|---|---|
| wolf-den | 2 / 2 | 2 / 2 | 7.5% | 13.5% |
| goblin-warren | 3 / 3 | 3 / 3 | 9% | 12% |
| orc-stronghold | 3 / 3 | 3 / 3 | 9% | 12% |
| renegade-keep | 4 / 4 | 4 / 4 | 9% | 12% |
| demon-pit | 5 / 5 | 5 / 5 | 10.5% | 12% |
| overgrown-crypt | 9 / 9 | 9 / 9 | 15% | 9% |
| riftbloom-hollow | 10 / 10 | 10 / 10 | 16.5% | 9% |
| quarantine-sector | 4 / 4 | 4 / 4 | 9% | 12% |
| dead-observatory | 10 / 12 | 10 / 12 | 16.5% / 17.2% | 9% |
| convergence | 10 / 20 | 10 / 20 | 16.5% / 22.5% | 9% |
| primordial-grove | 10 / 11 | 10 / 11 | 16.5% | 9% |
| crownless-keep | 10 / 13 | 10 / 13 | 16.5% / 18% | 9% |
| titans-breach | 6 / 8 | 6 / 8 | 10.5% / 13.5% | 10.5% |
| dread-court | 6 / 8 | 6 / 8 | 10.5% / 13.5% | 10.5% |
| prime-foundry | 6 / 8 | 6 / 8 | 10.5% / 13.5% | 10.5% |
| rimefathers-hall | 7 / 9 | 7 / 9 | 12% / 15% | 10.5% / 9% |
| the-broken-vow | 7 / 9 | 7 / 9 | 12% / 15% | 10.5% / 9% |
| the-everspring | 7 / 9 | 7 / 9 | 12% / 15% | 10.5% / 9% |
| the-last-noon | 7 / 9 | 7 / 9 | 12% / 15% | 10.5% / 9% |

The candidate's dungeon rows move only where danger is above tier: Convergence (danger 20,
gear 16.5% to 22.5%), Crownless Keep (13), Dead Observatory (12), and the seven event dungeons
of danger 8-9 (10.5% to 13.5%, 12% to 15%). **Side effect worth a decision:** the ring table's
potion chance falls with the ring (7% at ring 7, 6% at ring 9), so picking the row by danger
*lowers* the potion chance in the four danger 9 event dungeons (10.5% to 9%). Primordial Grove
(danger 11) gains nothing: ring 11 holds 11%, as ring 10. *(Superseded by S45: the candidate now keeps potions on the tier
row, so no dungeon's potion chance moves; see "S45 update" below.)*

Quality: the candidate gives dungeon monsters the boss profile instead of the ordinary one.

| Profile | Common | Uncommon | Rare | Legendary | Divine | Enchanted (full eligibility) |
|---|---:|---:|---:|---:|---:|---:|
| ordinary (live: realm and dungeon monsters; candidate: realm monsters) | 60% | 26% | 10.5% | 3.43% | 0.07% | 40% |
| boss (live and candidate: bosses; candidate: dungeon monsters, tiered table rows) | 30% | 35% | 22.75% | 11.515% | 0.735% | 70% |
| Untiered (candidate: Untiered table rows) | 0 | 0 | 60% | 36% | 4% | 100% |
| set (candidate: set table rows; provisional) | 0 | 0 | 70% | 28.5% | 1.5% | 100% |

Untiered and set table rows, every pool, stat elixirs, eggs and plans: the **same chance** under
both configurations; only how a row's item comes out differs (live plain, candidate by the
profiles above).

## Measured: per 1,000 kills, realm

Ashpelt Wolf (`grey-wolf`, an ordinary realm enemy), 50,000 kills a cell. Tiered equipment pieces per 1,000
kills; ± one standard error. Exact is permadeath, plain build.

Columns: ring row; exact and measured tiered pieces per 1,000 kills (permadeath, plain); measured in softcore, with the max loot build (permadeath) and pieces of tier 8 or more (permadeath, plain).

| Danger | Ring row live / cand | Live exact | Candidate exact | Live measured | Candidate measured | Softcore live / cand (measured) | Max loot build live / cand (measured) | T8+ live / cand (measured) |
|---|---|---|---|---|---|---|---|---|
| 1 | 1 / 1 | 50.0 | 50.0 | 49.7 ± 1.0 | 49.7 ± 1.0 | 49.7 / 49.7 | 76.7 / 76.7 | 0.0 / 0.0 |
| 2 | 2 / 2 | 50.0 | 50.0 | 50.9 ± 1.0 | 50.9 ± 1.0 | 50.9 / 50.9 | 78.5 / 78.5 | 0.0 / 0.0 |
| 3 | 3 / 3 | 60.0 | 60.0 | 58.4 ± 1.0 | 58.4 ± 1.0 | 58.4 / 58.4 | 91.4 / 91.4 | 0.0 / 0.0 |
| 4 | 4 / 4 | 60.0 | 60.0 | 61.2 ± 1.1 | 61.2 ± 1.1 | 61.2 / 61.2 | 93.9 / 93.9 | 0.0 / 0.0 |
| 5 | 5 / 5 | 70.0 | 70.0 | 70.2 ± 1.1 | 70.2 ± 1.1 | 70.2 / 70.2 | 108.4 / 108.4 | 0.0 / 0.0 |
| 6 | 6 / 6 | 70.0 | 70.0 | 69.7 ± 1.1 | 69.7 ± 1.1 | 69.7 / 69.7 | 106.8 / 106.8 | 0.0 / 0.0 |
| 7 | 7 / 7 | 80.0 | 80.0 | 80.4 ± 1.2 | 80.4 ± 1.2 | 80.4 / 80.4 | 124.2 / 124.2 | 0.0 / 0.0 |
| 8 | 8 / 8 | 90.0 | 90.0 | 91.8 ± 1.3 | 91.8 ± 1.3 | 91.8 / 91.8 | 140.9 / 140.9 | 0.0 / 0.0 |
| 9 | 9 / 9 | 100.0 | 100.0 | 100.7 ± 1.3 | 100.7 ± 1.3 | 100.7 / 100.7 | 154.2 / 154.2 | 0.0 / 0.0 |
| 10 | 10 / 10 | 110.0 | 110.0 | 109.7 ± 1.4 | 109.7 ± 1.4 | 109.7 / 109.7 | 168.8 / 168.8 | 0.0 / 0.0 |
| 11 | 11 / 11 | 110.0 | 110.0 | 111.0 ± 1.4 | 111.0 ± 1.4 | 70.7 / 70.7 | 172.3 / 172.3 | 6.6 / 6.6 |
| 12 | 12 / 12 | 110.0 | 115.0 | 110.4 ± 1.4 | 115.2 ± 1.4 | 69.2 / 72.1 | 171.4 / 179.5 | 7.2 / 7.5 |
| 13 | 13 / 13 | 110.0 | 120.0 | 111.0 ± 1.4 | 121.9 ± 1.5 | 71.1 / 78.1 | 170.4 / 185.7 | 7.3 / 8.3 |
| 14 | 14 / 14 | 110.0 | 125.0 | 111.6 ± 1.4 | 127.9 ± 1.5 | 55.1 / 63.0 | 173.0 / 195.6 | 55.7 / 63.9 |
| 15 | 15 / 15 | 110.0 | 130.0 | 110.2 ± 1.4 | 129.7 ± 1.5 | 54.8 / 65.1 | 169.3 / 200.0 | 53.5 / 63.3 |
| 16 | 16 / 16 | 110.0 | 135.0 | 111.3 ± 1.4 | 135.1 ± 1.5 | 55.4 / 66.9 | 171.0 / 211.2 | 54.0 / 65.7 |
| 17 | 17 / 17 | 110.0 | 140.0 | 111.7 ± 1.4 | 141.5 ± 1.6 | 47.8 / 60.7 | 172.9 / 221.0 | 75.2 / 95.7 |
| 18 | 18 / 18 | 110.0 | 145.0 | 110.1 ± 1.4 | 144.8 ± 1.6 | 47.0 / 61.7 | 170.0 / 225.3 | 72.5 / 95.7 |
| 19 | 19 / 19 | 110.0 | 150.0 | 111.4 ± 1.4 | 151.4 ± 1.6 | 48.0 / 64.9 | 171.5 / 234.0 | 73.4 / 99.5 |
| 20 | 20 / 20 | 110.0 | 150.0 | 111.6 ± 1.4 | 152.4 ± 1.6 | 45.6 / 61.6 | 173.4 / 234.8 | 84.9 / 115.8 |

- Danger 1-11: identical, as designed (ring 11 is 11% in both). Danger 12-20: the candidate gives
  4.5% (danger 12) to 36% (danger 19-20) more ordinary equipment, and as much more T8+.
- Softcore keeps T7+ gear 25% of the time, so from danger 11 a softcore character gets 41-64%
  of a permadeath character's pieces in both configurations (the candidate's increase is the
  same proportion).
- The max loot build multiplies everything by 1.55 (floored), in both configurations.
- Rarity and enchantment in the realm are unchanged: the realm keeps the ordinary profile under
  both. (From danger 12 the measured shares differ in the last digits, because the candidate's
  extra pieces are extra samples of the same distribution.)
- Potions per 1,000 kills are identical at every danger (6% from danger 11 in both).
- Realm bosses (Old Grizzlemaw at 1, 5, 10, 15, 20): identical under both configurations, every
  figure.

Agreement with exact: of the 9,520 measured figures that carry an exact value, 385 are beyond 2
standard errors (4.0%, about what chance gives) and 34 beyond 3, the largest 4.1 (the danger 16
realm seed's rarity spread in softcore, 63.5% Common against 60%). The cells are not independent:
modes, configurations and builds share rolls, so one unusual seed shows up two to eight times.
Pooled (permadeath, plain), the ordinary profile's shares are within 2 standard errors of exact
(realm, 92,654 live pieces: Common 60.31% against 60%, Rare 10.49% against 10.5%, Divine 0.072%
against 0.07%; dungeon monsters, 409,649 pieces: Divine 0.071%), and so is the boss profile on
the candidate's dungeon monsters (468,181 pieces: Rare 22.71% against 22.75%, Divine 0.725%
against 0.735%). **One open check, flagged:** on boss pieces, the same in both configurations, the
Divine share measures 0.758% against 0.735% exact (1.35 million pieces, permadeath plain, z 3.1;
4.7 over every mode and build) and Common 29.91% against 30% (z -2.3). The same profile on
ordinary dungeon monsters measures true, so this looks like a small correlation between a boss
piece's rolls (a 3% relative excess of Divine) rather than a wrong profile. It is in the game today;
nothing in this work changes it; not explained. *(Superseded by S45: sampling noise, no RNG defect; see "S45
update" below. The "4.7 over every mode and build" pooled rolls that are shared between modes.)*

## Measured: per dungeon run

Every enemy of one opening killed once, the character a looter of each (as the game: each looter
rolls the whole table for themselves), from the per-kill measurements. "Rare or better" and
"Enchanted" count tiered pieces.

### Permadeath, plain build

| Dungeon | Tier / danger | Tiered, live / candidate | T8+ | Rare or better | Enchanted | Untiered + set | Items |
|---|---|---|---|---|---|---|---|
| wolf-den | 2 / 2 | 2.40 / 2.40 (+0%) | 0.00 / 0.00 | 0.65 / 0.85 (+30%) | 1.41 / 1.69 | 0.000 / 0.000 | 5.38 / 5.38 (+0%) |
| goblin-warren | 3 / 3 | 2.55 / 2.55 (+0%) | 0.00 / 0.00 | 0.68 / 0.89 (+32%) | 1.48 / 1.79 | 0.000 / 0.000 | 5.39 / 5.39 (+0%) |
| orc-stronghold | 3 / 3 | 2.58 / 2.58 (+0%) | 0.00 / 0.00 | 0.68 / 0.90 (+33%) | 1.48 / 1.81 | 0.000 / 0.000 | 5.43 / 5.43 (+0%) |
| renegade-keep | 4 / 4 | 2.58 / 2.58 (+0%) | 0.00 / 0.00 | 0.67 / 0.90 (+34%) | 1.47 / 1.79 | 0.000 / 0.000 | 5.45 / 5.45 (+0%) |
| demon-pit | 5 / 5 | 2.74 / 2.74 (+0%) | 0.00 / 0.00 | 0.69 / 0.96 (+39%) | 1.55 / 1.93 | 0.000 / 0.000 | 5.66 / 5.66 (+0%) |
| overgrown-crypt | 9 / 9 | 3.30 / 3.30 (+0%) | 0.00 / 0.00 | 0.78 / 1.16 (+48%) | 1.78 / 2.31 | 0.000 / 0.000 | 6.09 / 6.09 (+0%) |
| riftbloom-hollow | 10 / 10 | 3.48 / 3.48 (+0%) | 0.09 / 0.09 | 0.81 / 1.23 (+52%) | 1.84 / 2.43 | 0.000 / 0.000 | 6.30 / 6.30 (+0%) |
| quarantine-sector | 4 / 4 | 4.00 / 4.00 (+0%) | 0.00 / 0.00 | 1.19 / 1.41 (+18%) | 2.50 / 2.80 | 0.037 / 0.037 | 8.04 / 8.04 (+0%) |
| dead-observatory | 10 / 12 | 4.81 / 4.89 (+2%) | 0.48 / 0.48 | 1.29 / 1.70 (+32%) | 2.82 / 3.42 | 0.055 / 0.055 | 8.87 / 8.95 (+1%) |
| convergence | 10 / 20 | 4.81 / 5.48 (+14%) | 2.98 / 3.36 | 1.30 / 1.91 (+47%) | 2.83 / 3.83 | 0.081 / 0.081 | 8.89 / 9.56 (+8%) |
| primordial-grove | 10 / 11 | 4.82 / 4.82 (+0%) | 0.89 / 0.89 | 1.30 / 1.69 (+29%) | 2.83 / 3.37 | 0.036 / 0.036 | 8.85 / 8.85 (+0%) |
| crownless-keep | 10 / 13 | 4.80 / 4.97 (+3%) | 0.82 / 0.83 | 1.31 / 1.75 (+34%) | 2.83 / 3.48 | 0.039 / 0.039 | 8.81 / 8.98 (+2%) |
| titans-breach | 6 / 8 | 4.15 / 4.48 (+8%) | 0.00 / 0.00 | 1.21 / 1.57 (+30%) | 2.55 / 3.13 | 0.033 / 0.033 | 8.20 / 8.53 (+4%) |
| dread-court | 6 / 8 | 4.14 / 4.47 (+8%) | 0.00 / 0.00 | 1.21 / 1.57 (+30%) | 2.56 / 3.13 | 0.040 / 0.040 | 8.20 / 8.53 (+4%) |
| prime-foundry | 6 / 8 | 4.15 / 4.48 (+8%) | 0.00 / 0.00 | 1.21 / 1.57 (+30%) | 2.56 / 3.14 | 0.032 / 0.032 | 8.20 / 8.52 (+4%) |
| rimefathers-hall | 7 / 9 | 4.32 / 4.65 (+8%) | 0.00 / 0.00 | 1.24 / 1.63 (+32%) | 2.63 / 3.26 | 0.029 / 0.029 | 8.41 / 8.57 (+2%) |
| the-broken-vow | 7 / 9 | 4.32 / 4.65 (+8%) | 0.00 / 0.00 | 1.23 / 1.62 (+32%) | 2.62 / 3.25 | 0.028 / 0.028 | 8.39 / 8.56 (+2%) |
| the-everspring | 7 / 9 | 4.32 / 4.65 (+8%) | 0.00 / 0.00 | 1.24 / 1.63 (+32%) | 2.62 / 3.25 | 0.027 / 0.027 | 8.41 / 8.57 (+2%) |
| the-last-noon | 7 / 9 | 4.32 / 4.65 (+8%) | 0.00 / 0.00 | 1.24 / 1.63 (+32%) | 2.63 / 3.26 | 0.028 / 0.028 | 8.41 / 8.58 (+2%) |

### Softcore, plain build

| Dungeon | Tier / danger | Tiered, live / candidate | T8+ | Rare or better | Enchanted | Untiered + set | Items |
|---|---|---|---|---|---|---|---|
| wolf-den | 2 / 2 | 2.40 / 2.40 (+0%) | 0.00 / 0.00 | 0.65 / 0.85 (+30%) | 1.41 / 1.69 | 0.000 / 0.000 | 5.38 / 5.38 (+0%) |
| goblin-warren | 3 / 3 | 2.55 / 2.55 (+0%) | 0.00 / 0.00 | 0.68 / 0.89 (+32%) | 1.48 / 1.79 | 0.000 / 0.000 | 5.39 / 5.39 (+0%) |
| orc-stronghold | 3 / 3 | 2.58 / 2.58 (+0%) | 0.00 / 0.00 | 0.68 / 0.90 (+33%) | 1.48 / 1.81 | 0.000 / 0.000 | 5.43 / 5.43 (+0%) |
| renegade-keep | 4 / 4 | 2.58 / 2.58 (+0%) | 0.00 / 0.00 | 0.67 / 0.90 (+34%) | 1.47 / 1.79 | 0.000 / 0.000 | 5.45 / 5.45 (+0%) |
| demon-pit | 5 / 5 | 2.74 / 2.74 (+0%) | 0.00 / 0.00 | 0.69 / 0.96 (+39%) | 1.55 / 1.93 | 0.000 / 0.000 | 5.66 / 5.66 (+0%) |
| overgrown-crypt | 9 / 9 | 3.23 / 3.23 (+0%) | 0.00 / 0.00 | 0.76 / 1.14 (+50%) | 1.73 / 2.27 | 0.000 / 0.000 | 5.96 / 5.96 (+0%) |
| riftbloom-hollow | 10 / 10 | 2.97 / 2.97 (+0%) | 0.02 / 0.02 | 0.63 / 1.05 (+67%) | 1.49 / 2.08 | 0.000 / 0.000 | 5.74 / 5.74 (+0%) |
| quarantine-sector | 4 / 4 | 4.00 / 4.00 (+0%) | 0.00 / 0.00 | 1.19 / 1.41 (+18%) | 2.50 / 2.80 | 0.009 / 0.009 | 8.01 / 8.01 (+0%) |
| dead-observatory | 10 / 12 | 3.67 / 3.73 (+2%) | 0.12 / 0.12 | 0.97 / 1.30 (+34%) | 2.13 / 2.61 | 0.013 / 0.013 | 7.59 / 7.66 (+1%) |
| convergence | 10 / 20 | 2.47 / 2.82 (+14%) | 0.74 / 0.84 | 0.67 / 0.98 (+47%) | 1.45 / 1.97 | 0.020 / 0.020 | 6.40 / 6.75 (+5%) |
| primordial-grove | 10 / 11 | 2.68 / 2.68 (+0%) | 0.22 / 0.22 | 0.70 / 0.94 (+34%) | 1.54 / 1.88 | 0.009 / 0.009 | 6.58 / 6.58 (+0%) |
| crownless-keep | 10 / 13 | 2.85 / 2.96 (+4%) | 0.21 / 0.21 | 0.75 / 1.05 (+39%) | 1.65 / 2.08 | 0.010 / 0.010 | 6.75 / 6.85 (+2%) |
| titans-breach | 6 / 8 | 4.15 / 4.48 (+8%) | 0.00 / 0.00 | 1.21 / 1.57 (+30%) | 2.55 / 3.13 | 0.007 / 0.007 | 8.08 / 8.41 (+4%) |
| dread-court | 6 / 8 | 4.14 / 4.47 (+8%) | 0.00 / 0.00 | 1.21 / 1.57 (+30%) | 2.56 / 3.13 | 0.009 / 0.009 | 8.07 / 8.40 (+4%) |
| prime-foundry | 6 / 8 | 4.15 / 4.48 (+8%) | 0.00 / 0.00 | 1.21 / 1.57 (+30%) | 2.56 / 3.14 | 0.008 / 0.008 | 8.08 / 8.41 (+4%) |
| rimefathers-hall | 7 / 9 | 4.18 / 4.51 (+8%) | 0.00 / 0.00 | 1.19 / 1.58 (+33%) | 2.53 / 3.16 | 0.008 / 0.008 | 8.16 / 8.32 (+2%) |
| the-broken-vow | 7 / 9 | 4.21 / 4.54 (+8%) | 0.00 / 0.00 | 1.20 / 1.58 (+32%) | 2.54 / 3.17 | 0.008 / 0.008 | 8.17 / 8.33 (+2%) |
| the-everspring | 7 / 9 | 4.18 / 4.50 (+8%) | 0.00 / 0.00 | 1.19 / 1.57 (+33%) | 2.52 / 3.15 | 0.007 / 0.007 | 8.15 / 8.32 (+2%) |
| the-last-noon | 7 / 9 | 4.18 / 4.51 (+8%) | 0.00 / 0.00 | 1.19 / 1.58 (+33%) | 2.53 / 3.15 | 0.007 / 0.007 | 8.16 / 8.32 (+2%) |

### Permadeath, max loot build (Fortunate IV x4 and an Elixir of Fortune)

| Dungeon | Tier / danger | Tiered, live / candidate | T8+ | Rare or better | Enchanted | Untiered + set | Items |
|---|---|---|---|---|---|---|---|
| wolf-den | 2 / 2 | 3.17 / 3.17 (+0%) | 0.00 / 0.00 | 0.81 / 1.12 (+37%) | 1.80 / 2.23 | 0.000 / 0.000 | 7.02 / 7.02 (+0%) |
| goblin-warren | 3 / 3 | 3.42 / 3.42 (+0%) | 0.00 / 0.00 | 0.85 / 1.20 (+40%) | 1.92 / 2.40 | 0.000 / 0.000 | 7.06 / 7.06 (+0%) |
| orc-stronghold | 3 / 3 | 3.42 / 3.42 (+0%) | 0.00 / 0.00 | 0.84 / 1.20 (+43%) | 1.90 / 2.40 | 0.000 / 0.000 | 7.04 / 7.04 (+0%) |
| renegade-keep | 4 / 4 | 3.42 / 3.42 (+0%) | 0.00 / 0.00 | 0.84 / 1.19 (+41%) | 1.89 / 2.38 | 0.000 / 0.000 | 7.07 / 7.07 (+0%) |
| demon-pit | 5 / 5 | 3.70 / 3.70 (+0%) | 0.00 / 0.00 | 0.88 / 1.29 (+47%) | 2.01 / 2.60 | 0.000 / 0.000 | 7.42 / 7.42 (+0%) |
| overgrown-crypt | 9 / 9 | 4.55 / 4.55 (+0%) | 0.00 / 0.00 | 1.01 / 1.60 (+58%) | 2.36 / 3.20 | 0.000 / 0.000 | 7.94 / 7.94 (+0%) |
| riftbloom-hollow | 10 / 10 | 4.81 / 4.81 (+0%) | 0.11 / 0.11 | 1.05 / 1.69 (+61%) | 2.46 / 3.37 | 0.000 / 0.000 | 8.23 / 8.23 (+0%) |
| quarantine-sector | 4 / 4 | 5.07 / 5.07 (+0%) | 0.00 / 0.00 | 1.46 / 1.78 (+22%) | 3.09 / 3.55 | 0.055 / 0.055 | 9.86 / 9.86 (+0%) |
| dead-observatory | 10 / 12 | 6.33 / 6.45 (+2%) | 0.59 / 0.60 | 1.61 / 2.25 (+40%) | 3.59 / 4.52 | 0.079 / 0.079 | 10.97 / 11.08 (+1%) |
| convergence | 10 / 20 | 6.35 / 7.37 (+16%) | 3.90 / 4.49 | 1.62 / 2.58 (+58%) | 3.60 / 5.16 | 0.121 / 0.121 | 11.01 / 12.03 (+9%) |
| primordial-grove | 10 / 11 | 6.35 / 6.35 (+0%) | 1.10 / 1.10 | 1.64 / 2.23 (+36%) | 3.61 / 4.44 | 0.055 / 0.055 | 10.93 / 10.93 (+0%) |
| crownless-keep | 10 / 13 | 6.33 / 6.59 (+4%) | 1.01 / 1.02 | 1.63 / 2.32 (+42%) | 3.60 / 4.61 | 0.057 / 0.057 | 10.89 / 11.15 (+2%) |
| titans-breach | 6 / 8 | 5.32 / 5.84 (+10%) | 0.00 / 0.00 | 1.49 / 2.05 (+38%) | 3.19 / 4.09 | 0.050 / 0.050 | 10.01 / 10.53 (+5%) |
| dread-court | 6 / 8 | 5.31 / 5.83 (+10%) | 0.00 / 0.00 | 1.49 / 2.04 (+37%) | 3.18 / 4.08 | 0.057 / 0.057 | 10.00 / 10.53 (+5%) |
| prime-foundry | 6 / 8 | 5.31 / 5.83 (+10%) | 0.00 / 0.00 | 1.49 / 2.04 (+37%) | 3.19 / 4.08 | 0.045 / 0.045 | 10.00 / 10.52 (+5%) |
| rimefathers-hall | 7 / 9 | 5.59 / 6.09 (+9%) | 0.00 / 0.00 | 1.53 / 2.13 (+39%) | 3.30 / 4.27 | 0.042 / 0.042 | 10.32 / 10.57 (+2%) |
| the-broken-vow | 7 / 9 | 5.59 / 6.09 (+9%) | 0.00 / 0.00 | 1.53 / 2.13 (+39%) | 3.30 / 4.25 | 0.040 / 0.040 | 10.30 / 10.55 (+2%) |
| the-everspring | 7 / 9 | 5.59 / 6.09 (+9%) | 0.00 / 0.00 | 1.53 / 2.13 (+39%) | 3.30 / 4.26 | 0.040 / 0.040 | 10.31 / 10.56 (+2%) |
| the-last-noon | 7 / 9 | 5.58 / 6.09 (+9%) | 0.00 / 0.00 | 1.53 / 2.14 (+40%) | 3.30 / 4.27 | 0.040 / 0.040 | 10.33 / 10.58 (+2%) |

- **Quantity**: unchanged in every dungeon whose danger is its tier (the candidate picks the same
  ring row). Up 8% tiered (2-4% items) in the seven danger 8-9 event dungeons, 2-3% in Dead
  Observatory and Crownless Keep, 14% in Convergence (8% items). Bosses already drop a fixed
  number of pieces; they are most of a run's gear, which is why a 36% higher minion chance moves
  Convergence's run by 14%.
- **Quality**: the boss profile for dungeon monsters raises Rare-or-better tiered pieces per run
  by 18% (Quarantine Sector, whose run is mostly bosses) to 52% (Riftbloom Hollow), 67% in
  softcore, and enchanted pieces by 12-35%.
- **Untiered and set pieces per run**: identical (no chance raised); under the candidate every
  one comes out Rare or better (35,879 pieces measured under each configuration: 0% Rare or better
  live, where rows are plain; 100% candidate).

## Projected: per hour

Measured loot per kill (or per run) x 3,600 / measured kill (or clear) time. Upper bounds: no
search between kills, no travel, queue or downtime. Permadeath, plain build. The Wizard's kill
times are 2 ticks at every danger in this controller (its ability kills the lone enemy as the
fight opens), so its realm figures are not realistic; they are shown because they were measured.

### Realm, back-to-back kills

| Danger | Class | Kills/hour | Tiered/h live / cand | T8+/h live / cand | Items/h live / cand |
|---|---|---|---|---|---|
| 1 | Knight | 5586 | 278 / 278 | 0.0 / 0.0 | 835 / 835 |
| 1 | Archer | 13500 | 671 / 671 | 0.0 / 0.0 | 2017 / 2017 |
| 1 | Priest | 5891 | 293 / 293 | 0.0 / 0.0 | 880 / 880 |
| 1 | Wizard | 54000 | 2686 / 2686 | 0.0 / 0.0 | 8069 / 8069 |
| 5 | Knight | 1790 | 126 / 126 | 0.0 / 0.0 | 301 / 301 |
| 5 | Archer | 2266 | 159 / 159 | 0.0 / 0.0 | 381 / 381 |
| 5 | Priest | 1670 | 117 / 117 | 0.0 / 0.0 | 281 / 281 |
| 5 | Wizard | 54000 | 3793 / 3793 | 0.0 / 0.0 | 9090 / 9090 |
| 10 | Knight | 1810 | 199 / 199 | 0.0 / 0.0 | 370 / 370 |
| 10 | Archer | 2592 | 284 / 284 | 0.0 / 0.0 | 530 / 530 |
| 10 | Priest | 1780 | 195 / 195 | 0.0 / 0.0 | 364 / 364 |
| 10 | Wizard | 54000 | 5924 / 5924 | 0.0 / 0.0 | 11033 / 11033 |
| 15 | Knight | 1473 | 162 / 191 | 78.8 / 93.2 | 326 / 355 |
| 15 | Archer | 1831 | 202 / 237 | 98.0 / 115.8 | 405 / 441 |
| 15 | Priest | 1256 | 138 / 163 | 67.2 / 79.4 | 278 / 303 |
| 15 | Wizard | 54000 | 5949 / 7006 | 2890.1 / 3416.0 | 11956 / 13013 |
| 20 | Knight | 1251 | 140 / 191 | 106.2 / 144.9 | 300 / 351 |
| 20 | Archer | 1373 | 153 / 209 | 116.5 / 159.0 | 329 / 385 |
| 20 | Priest | 967 | 108 / 147 | 82.1 / 112.0 | 232 / 272 |
| 20 | Wizard | 54000 | 6024 / 8232 | 4582.4 / 6255.4 | 12952 / 15160 |

### Dungeons, back-to-back runs (party of four, per character)

| Dungeon | Class | Runs/hour | Tiered/h live / cand | T8+/h | Items/h |
|---|---|---|---|---|---|
| wolf-den | Knight | 212 | 508 / 508 | 0.0 / 0.0 | 1140 / 1140 |
| wolf-den | Archer | 200 | 480 / 480 | 0.0 / 0.0 | 1076 / 1076 |
| wolf-den | Priest | 122 | 293 / 293 | 0.0 / 0.0 | 657 / 657 |
| wolf-den | Wizard | 343 | 822 / 822 | 0.0 / 0.0 | 1845 / 1845 |
| goblin-warren | Knight | 112 | 287 / 287 | 0.0 / 0.0 | 607 / 607 |
| goblin-warren | Archer | 87 | 221 / 221 | 0.0 / 0.0 | 468 / 468 |
| goblin-warren | Priest | 65 | 167 / 167 | 0.0 / 0.0 | 353 / 353 |
| goblin-warren | Wizard | 150 | 383 / 383 | 0.0 / 0.0 | 809 / 809 |
| renegade-keep | Knight | 114 | 295 / 295 | 0.0 / 0.0 | 622 / 622 |
| renegade-keep | Archer | 104 | 269 / 269 | 0.0 / 0.0 | 568 / 568 |
| renegade-keep | Priest | 88 | 226 / 226 | 0.0 / 0.0 | 478 / 478 |
| renegade-keep | Wizard | 343 | 884 / 884 | 0.0 / 0.0 | 1867 / 1867 |
| demon-pit | Knight | 95 | 260 / 260 | 0.0 / 0.0 | 536 / 536 |
| demon-pit | Archer | 80 | 219 / 219 | 0.0 / 0.0 | 453 / 453 |
| demon-pit | Priest | 74 | 204 / 204 | 0.0 / 0.0 | 420 / 420 |
| demon-pit | Wizard | 212 | 581 / 581 | 0.0 / 0.0 | 1199 / 1199 |
| quarantine-sector | Knight | 82 | 327 / 327 | 0.0 / 0.0 | 658 / 658 |
| quarantine-sector | Archer | 103 | 411 / 411 | 0.0 / 0.0 | 827 / 827 |
| quarantine-sector | Priest | 90 | 360 / 360 | 0.0 / 0.0 | 724 / 724 |
| quarantine-sector | Wizard | 212 | 847 / 847 | 0.0 / 0.0 | 1703 / 1703 |
| dead-observatory | Knight | 39 | 187 / 190 | 18.7 / 18.8 | 345 / 348 |
| dead-observatory | Archer | 28 | 136 / 138 | 13.6 / 13.6 | 250 / 253 |
| dead-observatory | Priest | 31 | 151 / 153 | 15.1 / 15.1 | 278 / 280 |
| dead-observatory | Wizard | 82 | 394 / 400 | 39.4 / 39.5 | 726 / 732 |
| primordial-grove | Knight | 53 | 257 / 257 | 47.6 / 47.6 | 472 / 472 |
| primordial-grove | Archer | 65 | 316 / 316 | 58.5 / 58.5 | 579 / 579 |
| primordial-grove | Priest | 42 | 202 / 202 | 37.4 / 37.4 | 370 / 370 |
| primordial-grove | Wizard | 124 | 598 / 598 | 110.9 / 110.9 | 1098 / 1098 |
| crownless-keep | Knight | 37 | 178 / 184 | 30.3 / 30.7 | 327 / 333 |
| crownless-keep | Archer | 38 | 184 / 190 | 31.2 / 31.7 | 338 / 344 |
| crownless-keep | Priest | 27 | 128 / 132 | 21.7 / 22.0 | 234 / 239 |
| crownless-keep | Wizard | 94 | 449 / 465 | 76.3 / 77.5 | 824 / 840 |

Clear times are measured for the nine dungeons of the class benchmark's dungeon list
(`DUNGEONS` in class_bench.rs); of those, Convergence was cleared by no party in 900 s, so it has
no figure here. The others (Orc Stronghold, Overgrown Crypt, Riftbloom Hollow and the seven event
dungeons) have no measured clear time; their per-run figures above stand.

At danger 15 the candidate gives a Knight 18% more ordinary equipment an hour in the realm (162
to 191 pieces) and 18% more T8+ (79 to 93); at danger 20, 36% more of both (140 to 191; 106 to
145). Per dungeon hour, the change is the per-run change above, at the same clear times.

## What this does not settle

- Whether the candidate's increases are right: they are measured here, not judged.
- Real players' kill rates: the scripted controller and the resident brain stand in for them.
- The legendary dungeon (the Abyss), world event bosses and holiday bosses: their rolls do not
  change between the configurations except the ring row's gear tier input, which is danger in
  both.
- Market effects of more or better gear: not modelled.

## S45 update (2026-12-15, protocol 119 directive §1)

Austin's directive keeps the existing 10.5% potion chance in the event dungeons the candidate
moved, separate from the danger scaling of equipment, and asks for the boss Divine discrepancy to
be looked into. Live is unchanged by both: every live figure of the re-run below is identical,
digit for digit, to the S44 run (`/home/claude/bench-int`).

### Candidate potions: on the tier row again

The candidate now sets `potions_by: tier` (loot-config.md §3, §9): its gear chance still
follows encounter danger, its potion chance stays on the row live uses. Exact, per kill of a
dungeon monster that is not a boss, Dungeon loot knob 150%; "old candidate" is the S42/S44
candidate:

| Dungeon | Tier / danger | Potion: live | Old candidate | Candidate now | Gear: live / candidate (unchanged by S45) |
|---|---|---:|---:|---:|---|
| forgotten-hamlet | 1 / 1 | 13.5% | 13.5% | 13.5% | 7.5% |
| wolf-den | 2 / 2 | 13.5% | 13.5% | 13.5% | 7.5% |
| goblin-warren | 3 / 3 | 12% | 12% | 12% | 9% |
| orc-stronghold | 3 / 3 | 12% | 12% | 12% | 9% |
| renegade-keep | 4 / 4 | 12% | 12% | 12% | 9% |
| quarantine-sector | 4 / 4 | 12% | 12% | 12% | 9% |
| demon-pit | 5 / 5 | 12% | 12% | 12% | 10.5% |
| **witchmire** | 5 / 6 | 12% | **10.5%** | **12%** | 10.5% / 10.5% |
| bunker-17 | 6 / 7 | 10.5% | 10.5% | 10.5% | 10.5% / 12% |
| crimson-monastery | 6 / 8 | 10.5% | 10.5% | 10.5% | 10.5% / 13.5% |
| titans-breach (event) | 6 / 8 | 10.5% | 10.5% | 10.5% | 10.5% / 13.5% |
| dread-court (event) | 6 / 8 | 10.5% | 10.5% | 10.5% | 10.5% / 13.5% |
| prime-foundry (event) | 6 / 8 | 10.5% | 10.5% | 10.5% | 10.5% / 13.5% |
| **rimefathers-hall** (event) | 7 / 9 | 10.5% | **9%** | **10.5%** | 12% / 15% |
| **the-broken-vow** (event) | 7 / 9 | 10.5% | **9%** | **10.5%** | 12% / 15% |
| **the-everspring** (event) | 7 / 9 | 10.5% | **9%** | **10.5%** | 12% / 15% |
| **the-last-noon** (event) | 7 / 9 | 10.5% | **9%** | **10.5%** | 12% / 15% |
| **the-hollow-fields** (event) | 7 / 9 | 10.5% | **9%** | **10.5%** | 12% / 15% |
| overgrown-crypt | 9 / 9 | 9% | 9% | 9% | 15% |
| riftbloom-hollow | 10 / 10 | 9% | 9% | 9% | 16.5% |
| primordial-grove | 10 / 11 | 9% | 9% | 9% | 16.5% / 16.5% |
| dead-observatory | 10 / 12 | 9% | 9% | 9% | 16.5% / 17.2% |
| crownless-keep | 10 / 13 | 9% | 9% | 9% | 16.5% / 18% |
| deadmans-crossing | 10 / 14 | 9% | 9% | 9% | 16.5% / 18.7% |
| blacksite | 10 / 15 | 9% | 9% | 9% | 16.5% / 19.5% |
| broken-hour | 10 / 16 | 9% | 9% | 9% | 16.5% / 20.2% |
| hollow-prison | 10 / 17 | 9% | 9% | 9% | 16.5% / 21% |
| reflection | 10 / 18 | 9% | 9% | 9% | 16.5% / 21.7% |
| uncreation | 10 / 19 | 9% | 9% | 9% | 16.5% / 22.5% |
| convergence | 10 / 20 | 9% | 9% | 9% | 16.5% / 22.5% |
| abyss-gate, abyss-halls, abyss-throne (legendary) | | 9% | 9% | 9% | not in the comparison |

Six dungeons are restored and no other moves: the five danger 9 event dungeons (the S42 text
counted four; the Hollow Fields came with the dungeon branch) and **Witchmire** (tier 5, danger
6, not an event dungeon), whose row also changed under the old candidate. Realm monsters have
danger equal to tier, so the realm is unchanged at every danger. Witchmire follows from the
rule "potions independent of equipment danger scaling"; if Austin wants potions held only in
event dungeons, Witchmire can take `"potions_by": "danger"` in world.json (a content change,
not made). Checked by `loot::tests::candidate_potions_follow_tier_not_gear_danger` (every
dungeon and monster kind) and by the audit exporter's `loot_live_vs_candidate_exact.json`
(re-generated to `/home/claude/bench-p119/loot/audit-exact`: 0 dungeons and 0 realm dangers
where the candidate's potion chance differs from live; gear chances as above).

**Measured** (`class_bench::loot_live_vs_candidate`, the same seeds as S44, 1 thread, 581 s,
`/home/claude/bench-p119/loot`): of 22,200 figures, 22,008 are identical to S44. The 192 that
differ are the candidate's potions and items per 1,000 kills in exactly those six dungeons
(4 enemies x 2 modes x 2 builds x 6 dungeons x 2 metrics). Pooled over their four enemies
(200,000 kills each, permadeath, plain build), potions per 1,000 kills:

| Dungeon | Live | Old candidate | Candidate now | Exact: live and now / old |
|---|---:|---:|---:|---|
| rimefathers-hall | 105.98 | 90.32 | 105.98 | 105 / 90 |
| the-broken-vow | 104.75 | 89.60 | 104.75 | 105 / 90 |
| the-everspring | 105.69 | 90.68 | 105.69 | 105 / 90 |
| the-hollow-fields | 104.89 | 89.81 | 104.89 | 105 / 90 |
| the-last-noon | 106.08 | 91.05 | 106.08 | 105 / 90 |
| witchmire | 119.41 | 104.47 | 119.41 | 120 / 105 |

The candidate now measures the same potions as live kill for kill (the potion roll is its own
draw, so with the same seeds the counts are equal, not only close). Each figure's standard error
is about 0.7 per 1,000. Gear, quality and every other figure of the candidate are unchanged from
S44.

### Boss Divine 0.758% against 0.735%: sampling noise

**Rerun 2026-12-17 at e60d811 (protocol 130), BUG-006 closed:** `cargo test --release -p lw-kernel
--test loot_rng -- --include-ignored` (4 passed, 23 s, default 400,000 kills per seed and danger):
Divine 0.7357% (bench stream, 19.2M pieces, 95% CI 0.7319-0.7395%, z 0.35) and 0.7354% (game
stream, 19.2M, 0.7316-0.7393%, z 0.22) against 0.7350%; all 28 checks p 0.036-0.97.

S42 measured 0.758% Divine on boss pieces against an exact 0.735% and could not explain it.
Re-derived from the S44 CSV and checked against the kernel's own rolls:

- **The S42 figure** pooled the 36 boss cells of its first run (5 realm bosses and 31 dungeon
  boss cells, permadeath, plain): 10,227 Divine of 1,349,903 pieces, 0.7576% (95% CI
  0.7430-0.7722%), z 3.08. The 36 cells agree with each other (chi-square 41.6 on 36 df), so no
  one boss carries it.
- **The other 22 boss cells** of the same run (dungeons integrated later, their own seeds):
  5,966 of 824,575, 0.7235%, z -1.22.
- **All 58 boss cells**: 16,193 of 2,174,478, 0.7447% (95% CI 0.7333-0.7561%), z 1.67
  (p 0.095); chi-square 59.9 on 58 df.
- The "4.7 over every mode and build" pooled softcore, permadeath and the max loot build, which
  replay the same kills' rolls; those pieces are not independent and cannot be added up.
  Softcore alone gives z 2.10 and the max loot build 1.63, the same rolls seen again. The
  candidate is the same rolls as live on bosses.
- 0.758% was the largest of the boss profile's five shares, picked out of 9,520 checked
  figures; 34 of them are beyond 3 standard errors, about what chance and the shared seeds give.
  A z of 3.08 found that way is not significant.

**The RNG audit** (`kernel/tests/loot_rng.rs`, written for this). First it proves an emulation
of the boss roll equal to the kernel item for item (`emulation_is_the_kernel`, 2,400 kills at
four dangers through `World::hurt_monster`); then it runs 1,000,000 boss kills at each of 8
dangers (1 to 20) and 4 seeds, in two streams: the bench's (looter index counting up, tick
fixed) and the game's (4,096 slots reused, tick moving), with a helper on every kill. Measured,
`/home/claude/bench-p119/loot/loot_rng_audit.csv` (134 s):

| Stream | Boss pieces | Divine | 95% CI | z against 0.7350% |
|---|---:|---:|---|---:|
| bench | 47,997,742 | 0.7358% | 0.7334-0.7382% | 0.67 |
| game | 47,997,716 | 0.7340% | 0.7316-0.7364% | -0.84 |

Every other check passes (28 in all, p from 0.024 to 0.98; with 28 tests the 1% line is
0.0004): the boss profile's five shares on all, first and second pieces; first piece against
second piece; first piece against the potion kind of the same kill; one kill against the next;
the killer's piece against a helper's; rarity against slot, wearability and tier step; slot
against the theme's weights; and the gated ordinary-monster piece under both profiles.

**Code read.** Every loot roll takes its own salt of `rng::mix` (the gear gate, the second
piece's gate and its piece, the potion, the rarity chain, the enchantments); the per-looter seed
mixes the looter index and, for helpers, a salt of the character id. The raw bit slices of one
`mix` output (class theme, ring kind, variant) feed different items or branches, and none is a
shifted `below`; `no_shifted_below_on_loot_paths` keeps it that way. **Conclusion: noise; no RNG
defect biases live loot probabilities, and nothing was changed.**

Found while reading, not loot and not changed (FINDINGS 31): shifted `below` draws elsewhere are
always 0, among them the fish species (`gather.rs:138`: every working lands the first fish),
beyond FINDINGS 26.
