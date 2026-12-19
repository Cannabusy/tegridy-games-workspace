# Untiered forging by acquisition category (D-BASE-3, ECON-BASE-17), 2026-12-19

Status: `--ut-forge-categories` (protocol 144) accepted off by REV-108, Austin chose to switch it on 2026-12-19 08:40 UTC; `--forge-low-steps` (protocol 146, his tiered option 3) built off for review. Needs the reviewer's pass
before anything is switched on (Austin: "Present the combined catalyst and forging results for
independent review before activation").

## Austin's answer, word for word (2026-12-19 00:16 UTC)

> I approve Option A in principle, but the recommended catalyst quantities are still too expensive relative to the corrected item valuations. At 29M per catalyst, an accessible Divine UT worth at most 18M would require a catalyst worth more than the entire finished item. I want catalyst requirements to scale with the item's acquisition category and the actual value and effectiveness gained from upgrading it. Evaluate the following initial candidate for Rare to Legendary / Legendary to Divine: * Accessible: 0/0. * Desirable: 0/1. * Rare endgame: 0/1. * Exceptional: 1/1. * Mega-rare: 1/3. * Mythical: 3/10. Preserve ordinary forging material requirements where economically justified. These quantities are provisional. Evaluate every UT individually against its complete upgrade cost, including ingots, essence and catalysts. A modest premium for guaranteed progression is acceptable. Spending several times the finished item's value on a single upgrade is not. Also evaluate whether the current catalyst acquisition rate is appropriate across both tiered and Untiered equipment. Do not simply lower its guide price without reconciling actual acquisition difficulty. Do not increase equipment valuations to justify excessive forging costs. I want forging to be a meaningful alternative progression path rather than a system that is economically pointless for most equipment. Preserve guaranteed upgrade success and the scarcity of naturally dropped Legendary and Divine equipment. I approve the revised exceptional equipment valuation direction, including the 1.2B maximum starting valuation. Keep the existing Convergence and Hollow Prison drop rates for now, but verify their long-term expected rewards and jackpot probabilities separately from their typical hourly rewards. Continue the remaining production chain reconciliation and dungeon stat potion work. Present the combined catalyst and forging results for independent review before activation. Proceed.

## What was built

- items.json: every one of the 174 live Untiered rows carries `"ut_category"` (accessible 6,
  desirable 23, rare-endgame 57, exceptional 67, mega-rare 19, mythical 2), from SB-01
  (Austin 2026-12-16). `itemdef::ut_category_of` reads it; the loader rejects it on any other row.
- `progression::UT_FORGE_BY_CATEGORY` and `EconConfig::ut_forge_categories`
  (`--ut-forge-categories`, needs `--forge-f1` and `--divine-catalyst`, off). With it, an
  Untiered piece's Legendary and Divine steps take Austin's catalysts (0/0, 0/1, 0/1, 1/1, 1/3,
  3/10) and every forge step takes the ingots and essence of the category's tier: Accessible T5,
  Desirable T8, Rare endgame T9, Exceptional, Mega-rare and Mythical T10 (unchanged). Scrap
  follows the same amounts. Tiered pieces, success (always) and drop rates are untouched.
- Why materials too: today every Untiered pays T10 amounts (Rare to Legendary 10.8M of
  Riftsteel and essence, Legendary to Divine 31.5M). For an Accessible piece (Divine 1-18M) the
  ingots alone are 2-5x what a step adds, so his "preserve ordinary forging material requirements
  where economically justified" needs them scaled where they are not.
- The client learns the flag from a second crafting byte at the end of `S_WORKSHOP` (protocol
  144); an older server sends none and reads as off.
- Tests: kernel `ut_forge_categories` (4), `stream_b_candidates`, `divine_catalyst`, `item_rows`,
  shared lib, client workshop message. The kernel `day_zero_chains` run with the flag:
  5,972 of 6,036 conversions run in a world with exactly their inputs, as without it.

## Every Untiered step against what it adds

`tools/valuation/forge_ut.py`; per item: decision-package/day-zero-2026-12-18/forge_ut_items.csv.
Premium = (piece forged from + ingots + essence + catalysts) / piece made, at the day-zero
guides, catalyst at its 29M guide.

### Untiered forge steps against what they add (catalyst 29M)

Premium = (piece forged from + ingots + essence + catalysts) / piece made, at the day-zero guides. 1.00 break-even; over 1.5 more than modest; over 2 several times. Per item: forge_ut_items.csv.

| Category | Items | Divine value | Step | Now: catalysts, premium median (max) | Candidate: catalysts, premium median (max) | Over 1.5x now / cand |
|---|---|---|---|---|---|---|
| Accessible | 6 | 1-18M | Common to Uncommon | 0, 1.26 (2.53) | 0, 0.80 (0.86) | 2 / 0 |
| Accessible | 6 | 1-18M | Uncommon to Rare | 0, 1.92 (4.66) | 0, 0.81 (0.91) | 4 / 0 |
| Accessible | 6 | 1-18M | Rare to Legendary | 3, 29.69 (101.54) | 0, 0.83 (1.15) | 6 / 0 |
| Accessible | 6 | 1-18M | Legendary to Divine | 10, 66.64 (230.33) | 0, 0.95 (1.58) | 6 / 1 |
| Accessible | | | **Rare to Divine** | 86.50 (299.99) | 0.83 (1.69); forge path 25x faster than the drop | 6 / 1 |
| Desirable | 23 | 27-47M | Common to Uncommon | 0, 0.86 (0.92) | 0, 0.81 (0.86) | 0 / 0 |
| Desirable | 23 | 27-47M | Uncommon to Rare | 0, 0.91 (0.98) | 0, 0.79 (0.84) | 0 / 0 |
| Desirable | 23 | 27-47M | Rare to Legendary | 3, 4.63 (5.88) | 0, 0.82 (0.87) | 23 / 0 |
| Desirable | 23 | 27-47M | Legendary to Divine | 10, 9.90 (12.61) | 1, 1.76 (2.06) | 23 / 22 |
| Desirable | | | **Rare to Divine** | 12.49 (16.05) | 1.63 (1.97); forge path 17x faster than the drop | 23 / 16 |
| Rare endgame | 57 | 56-130M | Common to Uncommon | 0, 0.82 (0.86) | 0, 0.80 (0.84) | 0 / 0 |
| Rare endgame | 57 | 56-130M | Uncommon to Rare | 0, 0.82 (0.88) | 0, 0.79 (0.84) | 0 / 0 |
| Rare endgame | 57 | 56-130M | Rare to Legendary | 3, 2.31 (3.23) | 0, 0.81 (0.87) | 57 / 0 |
| Rare endgame | 57 | 56-130M | Legendary to Divine | 10, 4.40 (6.44) | 1, 1.23 (1.51) | 57 / 1 |
| Rare endgame | | | **Rare to Divine** | 5.31 (7.99) | 1.09 (1.42); forge path 20x faster than the drop | 57 / 0 |
| Exceptional | 67 | 160-280M | Common to Uncommon | 0, 0.80 (0.84) | 0, 0.80 (0.84) | 0 / 0 |
| Exceptional | 67 | 160-280M | Uncommon to Rare | 0, 0.79 (0.82) | 0, 0.79 (0.82) | 0 / 0 |
| Exceptional | 67 | 160-280M | Rare to Legendary | 3, 1.39 (1.63) | 1, 1.00 (1.11) | 12 / 0 |
| Exceptional | 67 | 160-280M | Legendary to Divine | 10, 2.20 (2.76) | 1, 1.00 (1.13) | 67 / 0 |
| Exceptional | | | **Rare to Divine** | 2.47 (3.13) | 0.96 (1.14); forge path 20x faster than the drop | 67 / 0 |
| Mega-rare | 19 | 320-560M | Common to Uncommon | 0, 0.79 (0.85) | 0, 0.79 (0.85) | 0 / 0 |
| Mega-rare | 19 | 320-560M | Uncommon to Rare | 0, 0.77 (0.80) | 0, 0.77 (0.80) | 0 / 0 |
| Mega-rare | 19 | 320-560M | Rare to Legendary | 3, 1.03 (1.16) | 1, 0.84 (0.91) | 0 / 0 |
| Mega-rare | 19 | 320-560M | Legendary to Divine | 10, 1.48 (1.72) | 3, 1.00 (1.09) | 7 / 0 |
| Mega-rare | | | **Rare to Divine** | 1.50 (1.81) | 0.88 (0.99); forge path 21x faster than the drop | 9 / 0 |
| Mythical | 2 | 640-1100M | Common to Uncommon | 0, 0.80 (0.80) | 0, 0.80 (0.80) | 0 / 0 |
| Mythical | 2 | 640-1100M | Uncommon to Rare | 0, 0.77 (0.77) | 0, 0.77 (0.77) | 0 / 0 |
| Mythical | 2 | 640-1100M | Rare to Legendary | 3, 0.89 (0.93) | 3, 0.89 (0.93) | 0 / 0 |
| Mythical | 2 | 640-1100M | Legendary to Divine | 10, 1.10 (1.21) | 10, 1.10 (1.21) | 0 / 0 |
| Mythical | | | **Rare to Divine** | 1.02 (1.16) | 1.02 (1.16); forge path 21x faster than the drop | 0 / 0 |

### Tiered forge steps (now / candidate; `--forge-low-steps` changes only Common to Rare)

| Tier | Step | Catalysts | Materials now | Premium now | Materials cand | Premium cand | Catalyst price that breaks even |
|---|---|---|---|---|---|---|---|
| T0 | Common to Uncommon | 0 | 0.003M | 6.19 | 0.003M | 4.66 |  |
| T0 | Uncommon to Rare | 0 | 0.005M | 3.02 | 0.003M | 1.76 |  |
| T0 | Rare to Legendary | 1 | 0.015M | 1934.45 | 0.015M | 1934.45 | none (materials alone exceed it) |
| T0 | Legendary to Divine | 2 | 0.041M | 967.60 | 0.041M | 967.60 | 0.00M |
| T1 | Common to Uncommon | 0 | 0.004M | 3.42 | 0.003M | 2.67 |  |
| T1 | Uncommon to Rare | 0 | 0.006M | 2.05 | 0.003M | 1.25 |  |
| T1 | Rare to Legendary | 1 | 0.018M | 1160.86 | 0.018M | 1160.86 | 0.00M |
| T1 | Legendary to Divine | 2 | 0.051M | 580.76 | 0.051M | 580.76 | 0.01M |
| T2 | Common to Uncommon | 0 | 0.004M | 4.04 | 0.003M | 2.89 |  |
| T2 | Uncommon to Rare | 0 | 0.007M | 2.27 | 0.004M | 1.32 |  |
| T2 | Rare to Legendary | 1 | 0.021M | 725.62 | 0.021M | 725.62 | 0.02M |
| T2 | Legendary to Divine | 2 | 0.062M | 363.13 | 0.062M | 363.13 | 0.03M |
| T3 | Common to Uncommon | 0 | 0.006M | 2.79 | 0.004M | 1.79 |  |
| T3 | Uncommon to Rare | 0 | 0.015M | 2.02 | 0.006M | 1.00 |  |
| T3 | Rare to Legendary | 1 | 0.053M | 415.16 | 0.053M | 415.16 | 0.01M |
| T3 | Legendary to Divine | 2 | 0.153M | 207.94 | 0.153M | 207.94 | 0.03M |
| T4 | Common to Uncommon | 0 | 0.016M | 6.41 | 0.003M | 1.69 |  |
| T4 | Uncommon to Rare | 0 | 0.043M | 5.23 | 0.007M | 1.07 |  |
| T4 | Rare to Legendary | 1 | 0.166M | 243.12 | 0.166M | 243.12 | none (materials alone exceed it) |
| T4 | Legendary to Divine | 2 | 0.484M | 122.09 | 0.484M | 122.09 | none (materials alone exceed it) |
| T5 | Common to Uncommon | 0 | 0.037M | 7.30 | 0.005M | 1.31 |  |
| T5 | Uncommon to Rare | 0 | 0.107M | 6.59 | 0.012M | 1.03 |  |
| T5 | Rare to Legendary | 1 | 0.427M | 147.22 | 0.427M | 147.22 | none (materials alone exceed it) |
| T5 | Legendary to Divine | 2 | 1.247M | 74.31 | 1.247M | 74.31 | none (materials alone exceed it) |
| T6 | Common to Uncommon | 0 | 0.073M | 14.39 | 0.010M | 2.37 |  |
| T6 | Uncommon to Rare | 0 | 0.221M | 13.32 | 0.010M | 0.91 |  |
| T6 | Rare to Legendary | 1 | 0.901M | 29.92 | 0.901M | 29.92 | 0.08M |
| T6 | Legendary to Divine | 2 | 2.615M | 10.26 | 2.615M | 10.26 | 1.21M |
| T7 | Common to Uncommon | 0 | 0.162M | 9.40 | 0.016M | 1.27 |  |
| T7 | Uncommon to Rare | 0 | 0.497M | 9.03 | 0.042M | 1.06 |  |
| T7 | Rare to Legendary | 1 | 1.987M | 20.70 | 1.987M | 20.70 | none (materials alone exceed it) |
| T7 | Legendary to Divine | 2 | 5.786M | 7.25 | 5.786M | 7.25 | 0.86M |
| T8 | Common to Uncommon | 0 | 0.215M | 6.55 | 0.029M | 1.23 |  |
| T8 | Uncommon to Rare | 0 | 0.645M | 6.18 | 0.069M | 0.95 |  |
| T8 | Rare to Legendary | 1 | 2.581M | 12.68 | 2.581M | 12.68 | none (materials alone exceed it) |
| T8 | Legendary to Divine | 3 | 7.540M | 6.47 | 7.540M | 6.47 | 1.65M |
| T9 | Common to Uncommon | 0 | 0.475M | 5.57 | 0.070M | 1.16 |  |
| T9 | Uncommon to Rare | 0 | 1.448M | 5.13 | 0.182M | 0.91 |  |
| T9 | Rare to Legendary | 2 | 5.746M | 10.67 | 5.746M | 10.67 | none (materials alone exceed it) |
| T9 | Legendary to Divine | 4 | 16.785M | 3.47 | 16.785M | 3.47 | 4.30M |
| T10 | Common to Uncommon | 0 | 0.906M | 8.65 | 0.070M | 1.05 |  |
| T10 | Uncommon to Rare | 0 | 2.694M | 8.25 | 0.182M | 0.86 |  |
| T10 | Rare to Legendary | 2 | 10.799M | 6.91 | 10.799M | 6.91 | none (materials alone exceed it) |
| T10 | Legendary to Divine | 4 | 31.492M | 2.10 | 31.492M | 2.10 | 8.38M |

Reading:

- Under the candidate no Untiered Rare-to-Divine path in Accessible, Rare endgame, Exceptional,
  Mega-rare or Mythical costs more than 1.7x the piece it makes; the medians are 0.83-1.09.
  Today they are 1.0-300x.
- **Desirable is the one band over "modest"**: its single Divine catalyst makes the last step
  1.76x (max 2.06) for a 27-47M piece. Austin's 0/1 is kept in the candidate as he wrote it;
  0/0 would put it at 0.80. His call.
- **Scarcity**: in hours (a Rare drop plus the catalysts at 25 h each, against SB-01's Divine
  mean hours) the forge path is today 1.1x (Accessible), 3.3x (Desirable), 5.8x (Rare endgame),
  9.6x (Exceptional), 15.5x (Mega-rare) and 21x (Mythical) faster than waiting for the Divine
  drop; with the candidate it is 17-25x faster in every category. Natural drop rates are
  unchanged; what limits forged Divines is catalyst supply (below). This is the trade Austin's
  numbers make: the reviewer should weigh it against "preserve the scarcity of naturally
  dropped Legendary and Divine".

## Austin's decisions (2026-12-19, cards)

- 08:40 UTC "Switch on as built" for `--ut-forge-categories` (REV-108 had accepted it off).
- 08:41 UTC tiered option 3, "Cut Common to Rare materials only". Built as `--forge-low-steps`
  (off, protocol 146): a tiered piece's steps to Uncommon and Rare take
  `progression::FORGE_LOW_STEP_PCT` (T0-T10: 15, 25, 25, 30, 10, 9, 4, 7, 10, 12, 7 percent) of
  their ingots and essence, at least 1 ingot and Austin's 20-essence minimum. Legendary and
  Divine steps, catalysts and Untiered pieces are unchanged. Premiums (table above): Uncommon to
  Rare 0.86-1.07 from T3 up (was 5-13x); Common to Uncommon 1.05-1.7 from T7 up and 1.3-2.9 below
  (one ingot plus 20 essence is already more than those steps add).
- **Scrap (live defect found).** With the scrap candidate live and the day-zero guides,
  scrapping a tiered Common, Uncommon or Rare hands back 1-11x the piece's guide (T6 Common
  11x): 5% of a workbench recipe that costs hundreds of times what a Common is now worth. So a
  plain piece bought on the Market can be scrapped at a profit, and ingots come from drops for
  free. Under `--forge-low-steps` a tiered piece's workbench share counts at the same percent,
  as its forge share already does: scrap of Common-Rare falls to at most 0.63x (median 0.0-0.05x).
  With both flags the chain walk finds no paying loop (without the scrap fix, the cheap low
  steps made those scrap gains show as 320 forge-then-scrap cycles).
- Left as is: the workbench itself (a T6-T10 Common costs ~100-200x its guide to make). Austin
  chose to cut forge steps only; making a Common at the bench stays pointless next to drops.

## Is the catalyst acquisition rate right?

Catalysts an hour (deployed: F1 X=3, doubled at danger 10-15; realm at the baseline's 600-1,000
kills an hour plus 6 elites; computed from `catalyst_chance` and the measured gear chance a kill):

| Danger | Catalysts an hour | Hours each |
|---|---|---|
| 10 | 0.0065 | 153 |
| 12 | 0.0108 | 92 |
| 14 | 0.0184 | 54 |
| 15 | 0.0243 | 41 |
| 16 | 0.0154 | 65 |
| 18 | 0.0242 | 41 |
| 19 | 0.0316 | 32 |
| 20 | 0.0393 | 25 |

Measured over 3,000 clears each: Convergence 2.3 and Hollow Prison 1.3 catalysts per 1,000
clears (0.021 and 0.012 an hour at 9 clears an hour).

- **Untiered.** The same 3,000 Convergence clears drop 17 Untiered pieces, which need 221
  catalysts to reach Divine under today's 3/10 and 49 under the candidate; they drop 7. Hollow
  Prison: 33 pieces, 429 needed today, 53 with the candidate, 4 dropped. So even with the
  candidate, demand for catalysts stays several times supply: catalysts remain the gate on forged
  Divines, and the 29M guide is not too high for the uses that can pay it (Exceptional,
  Mega-rare and Mythical steps sit at a median premium of 0.84-1.10 at 29M).
- **Time value.** At the endgame a catalyst takes 25-65 realm hours; at the typical hour (3.0M
  at danger 20, 1.3M at 15) that is 50-80M of other loot. 29M is already well under that, so
  **lowering the guide is not supported by acquisition**. Recommendation: keep the rate and the
  29M guide; revisit with play telemetry.
- **Tiered.** At the day-zero prices tiered forging does not pay at any step, and catalysts are
  not the main reason: Common to Uncommon and Uncommon to Rare cost 5-14x what they add (T4-T10),
  because Austin's scale prices ordinary Common-Rare gear very low while forge ingots are priced
  at their gathering time. Rare to Legendary loses on ingots alone from T7 up. The Legendary to
  Divine step can carry at most 0.9-8.4M a catalyst (T7-T10), a third or less of 29M. No catalyst
  price consistent with its 25-150 hours of acquisition makes T4-T8 Legendary or Divine forging
  pay, and making catalysts several times more common would also multiply forged Untiered
  Divines. This needs Austin's decision (options below). Nothing tiered changed.

### Tiered: options for Austin (not built)

1. Keep tiered forging as it is: tiered gear advances by drops and the Market (cheap by his
   scale), forging matters for Untiered and T9-T10 Divines. Simplest; forging stays pointless for
   tiered T0-T8.
2. Scale tiered forge ingots and essence to the value each step adds (about 5-14x fewer at
   Common-Rare, 1-2x fewer at Rare to Legendary), and take tiered catalysts to 0/1 at T9-T10 and
   0/0 below. Forging becomes a real alternative everywhere, but tiered Legendary and Divine
   become a materials-only craft below T9 (more of them exist; ingot demand falls).
3. Middle: option 2's material scaling for Common to Rare only (the steps where drops are plentiful
   anyway), catalysts unchanged. Tiered Legendary/Divine stay drop-led.

Claude's recommendation: 3 now (it touches no Legendary/Divine supply), decide 2 after human
play shows how players use the forge.

## Convergence and Hollow Prison: long-run value and jackpots (drop rates unchanged)

Measured as deployed (3,000 clears each, one looter, day-zero guides; "jackpot" = an Untiered
piece, Legendary or Divine gear, or a catalyst):

```
dungeon:convergence: 9.0 clears/h; per clear typical 0.55M, jackpot mean 1.07M (66% of the long-run mean)
  long-run mean an hour 14.5M (typical 4.9M + jackpots 9.6M)
  any jackpot (Untiered, Legendary/Divine gear, catalyst): 62 per 1000 clears; P(>=1) in 1 h 44%, 10 h 100%
  Untiered piece: 5.7 per 1000 clears = one per 20 h; P(>=1) in 10 h 40%, 50 h 92%, 100 h 99%; mean value 94.4M, max 190M
dungeon:hollow-prison: 9.0 clears/h; per clear typical 0.45M, jackpot mean 0.66M (59% of the long-run mean)
  long-run mean an hour 10.0M (typical 4.1M + jackpots 5.9M)
  any jackpot (Untiered, Legendary/Divine gear, catalyst): 36 per 1000 clears; P(>=1) in 1 h 28%, 10 h 96%
  Untiered piece: 11.0 per 1000 clears = one per 10 h; P(>=1) in 10 h 63%, 50 h 99%, 100 h 100%; mean value 46.1M, max 160M
```

The typical hour is what most hours pay; the long-run mean includes the jackpots, which are
59-66% of it. These replace the 150-clear figures (29M and 16M mean hours), which one or two
Untiered drops in a small sample inflated.

## Regenerate

```
LOTL_ONLY="convergence hollow-prison" LOTL_CLEARS=3000 LOTL_OUT=/tmp/jackpot_units.tsv \
  cargo test --release -p lw-kernel --test day_zero_loot day_zero_units -- --ignored --nocapture
LOTL_OUT=/tmp/chains_live.tsv cargo test --release -p lw-kernel --test day_zero_chains -- --ignored --nocapture
LOTL_EXTRA="--ut-forge-categories --forge-low-steps" LOTL_OUT=/tmp/chains_cand.tsv \
  cargo test --release -p lw-kernel --test day_zero_chains -- --ignored --nocapture
python3 tools/valuation/forge_ut.py --registry <package>/baseline_registry.csv \
  --chains-live /tmp/chains_live.tsv --chains-cand /tmp/chains_cand.tsv \
  --sb01 <3588ee7>/data/sb/sb01_ut_categories.csv --out <dir>
```
