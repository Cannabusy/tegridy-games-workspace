# Specific-item acquisition times, all sources combined (DR-08, 2026-12-16)

Austin's decision response asked for specific-item acquisition times (mean, median, p90, p99)
across all sources combined. This is an analysis only. Nothing in the game changes.

- Tool: `tools/valuation/acquisition.py`. It runs in step 4b of the audit package and has a
  `--test` self-test.
- Inputs: the same as DR-03, the game's own drop function by design and danger
  (kernel/tests/valuation.rs) and the forge hours.
- Output: `dr08_specific_item_acquisition.csv`, 7,776 rows (retired designs left out). That is every equipment design,
  rarity and profile.

## Method

**What is timed.** The wait for one named piece at a rarity or better (a rarer copy serves
too). The player plays the best danger within reach, and the time is the first of these:

- **Drops.** These sources add up, because they all happen in the same played hour:
  - realm kills (gear chance × the design's share × rarity B);
  - dungeon bosses (9 clears an hour in dungeons × 1.5 pieces × boss share × boss rarity B);
  - world event bosses and the Abyss's last boss (Untiered register chances).

  The waiting time is exponential.
- **Forge.** The workbench for Common, then each upgrade step. The time is the gathering hours
  for the bars and essence. The Divine step adds one Divine Catalyst, whose wait is exponential.
  The forge counts only when the tier's paying ring (`PAYER_RING`) is within reach.

Holiday doubling is left out. One-time station upgrades are left out too (53 h per station, see
DR-09).

**Profiles.** These are assumptions and are knobs in `PROFILES`:

| Profile | Reach | Kills an hour | Realm / dungeon time | Event bosses an hour | Abyss finales an hour |
|---|---|---|---|---|---|
| fresh | D8 | 700 | 75% / 25% | 0.25 | 0 |
| intermediate | D14 | 1,500 | 60% / 40% | 0.5 | 0.1 |
| endgame | D20 | 2,600 | 50% / 50% | 0.5 | 0.25 |

## Results (median over the designs of a tier, in hours)

| Tier | Rarity | Fresh: mean / median / p90 / p99 | Intermediate | Endgame |
|---|---|---|---|---|
| T0 | Legendary | 1.6 (forge) | 1.2 | 0.8 |
| T0 | Divine | 426 / 296 / 978 / 1,952 | 46 / 33 / 104 / 205 | 8.8 / 6.7 / 18 / 34 |
| T6 | Legendary | 472K / 327K / 1.1M / 2.2M (no forge at D8) | 2.8 (forge) | 2.3 (forge) |
| T6 | Divine | out of reach | 51 / 37 / 108 / 209 | 12.7 / 10.6 / 22 / 38 |
| T8 | Legendary | none | 1,650 / 1,143 / 3,798 / 7,596 | 4.3 (forge) |
| T8 | Divine | none | 22.5K / 15.6K / 52K / 104K | 17.6 / 15.4 / 27 / 43 |
| T10 | Legendary | none | none | 12.1 / 12.3 / 12.3 / 12.3 (forge) |
| T10 | Divine | none | none | 37 / 35 / 47 / 63 |
| UT | Rare | 231K / 160K / 533K / 1.1M | 1,730 / 1,199 / 3,982 / 7,965 | 1,099 / 761 / 2,529 / 5,059 |
| UT | Legendary | 579K / 401K | 4,324 / 2,997 / 9,956 / 19.9K | 2,746 / 1,904 / 6,323 / 12.6K |
| UT | Divine | 5.8M / 4.0M | 43K / 30K / 100K / 199K | 27K / 19K / 63K / 126K |

Named examples:
- Knightly Longsword T6 at endgame: Divine 12.7 h mean (p99 38 h). Legendary 2.3 h from the
  forge.
- Sword of Ages T10 at endgame: Legendary 12.3 h, Divine 37 h (p99 63 h).
- Crownbreaker (home Titan's Breach, D8) at endgame: Rare median 954 h, Legendary 2,386 h, Divine
  23.9K h.
- Riftwalker: median 471 h at endgame through its home row. Fresh and intermediate players get only the
  event pool, at 36K-79K h.

## Findings

1. **The forge decides tiered Legendary and Divine times.** It is not the drops. Once a player
   reaches a tier's paying ring, one specific Legendary takes 1-12 h and one Divine takes 7-37 h
   (median, endgame), because the forge is deterministic plus one catalyst wait. That is far under
   the charter lines for drops (Legendary median at least 6 h, Divine at least 40 h) and under
   Austin's "days to weeks for Legendary, about a month for Divine". This is the same mechanism
   as UPG-005, now measured for every design. Changing forge costs or catalysts is a balance
   decision. It is not taken here.
2. **The 49 Untiered pieces that only the general pool gives (event bosses, the Abyss) are a pool
   problem, not a price problem.** Endgame Rare medians run from 22.7K to 481K h (median 86K h),
   with Legendary 2.5x that and Divine 25x. Candidate pool changes, endgame Rare median over the
   49 pieces:

   | Candidate | Median (min-max) | How |
   |---|---|---|
   | now | 86K h (22.7K-481K) | |
   | smaller pool | 23K h (6.1K-130K) | the general pool holds only these 49 pieces: each share × 3.71 |
   | rotation of 10, while featured | 4.7K h (1.3K-26.5K) | the smaller pool, 10 pieces featured at a time: the same long-run rate, 4.9x while a piece is featured |
   | chance × k | 1,000 h | k = 86 at the median (23-481); for Legendary 215, Divine 2,153 |

   None of these reaches "hundreds to thousands of hours" on its own. The event pool's base rate
   would have to rise, or these pieces need home rows. Data: `dr08_untiered_pool_candidates.csv`.
   Candidates only.
3. ~~Three Untiered pieces have no non-holiday source: Riftbolt Case, Order's End, The Last
   Barricade.~~ Corrected: these three belong to retired families (`"retired": true`, no class
   wields them) and have no source at all, holiday or otherwise. The reviewer asked whether a
   retired design can roll from any pool. It cannot. The new kernel/tests/retired_never_drop.rs
   checks every class's Untiered pool, 200K Untiered drops, ordinary and boss drops at all 20
   dangers with every looter class, every dungeon loot row and every blueprint. The tool now
   leaves retired designs out (7,776 rows).
4. **Fresh players cannot forge T6 and above** (paying ring 9 or more against reach 8). Their
   T6 Legendary is a drop-only wait of about 330K h. This is consistent with the tier ladder, but
   it is the steepest step on the curve.
5. **Pets:** the specific-pet waits are in egg-sources-dr01-2026-12-16.md (DR-01). They are not
   repeated here.
