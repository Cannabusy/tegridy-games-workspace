# Candidate item valuation (DR-03)

`valuation.py` writes a **candidate** valuation registry for every registered item: one row per
item and per obtainable rarity of each equipment piece. Each row gives an estimated value, Austin's
appraisal band, and the route that sets the value. It changes nothing in the game. Method and
findings are in docs/valuation-dr03-2026-12-16.md.

The audit package builds it automatically (step 4b of `tools/audit-export/build_package.py`).
To build it by hand from `LotL/`:

    cargo test --release -p lw-kernel --test valuation -- --ignored --nocapture --test-threads 1 > /tmp/v.txt
    # split /tmp/v.txt into shares.csv (kind/ordinary/boss lines) and craft.csv (craft lines)
    python3 tools/valuation/valuation.py --package <audit package dir> --shares shares.csv --craft craft.csv --out <dir>
    python3 tools/valuation/valuation.py --test

Outputs:
- `valuation_candidate.csv`
- `valuation_candidate.json` (the dashboard reads it)
- `valuation_summary.json`

The knobs are in `CONFIG`: supplier kills an hour, hour value by danger, clears an hour, event
boss kills an hour, and Untiered rarity shares.

## Acquisition times (DR-08)

`acquisition.py` takes the same inputs. It writes `dr08_specific_item_acquisition.csv`: the mean,
median, p90 and p99 hours for each design and rarity, for three player profiles, across every
source combined (drops add up; the forge competes). It also writes
`dr08_untiered_pool_candidates.csv`. Method: docs/acquisition-dr08-2026-12-16.md.

## CD-02 to CD-04 (continuation directive, 2026-12-16)

- `ut_sources.py --out <dir>`: candidate home dungeon rows for the 49 Untiered pieces only the
  event pool gave (`cd02_ut_source_candidates.csv`), and the existing home-row pieces on the same
  metric (`cd02_existing_home_rows_reference.csv`).
- `valuation.py ... --ut-sources cd02_ut_source_candidates.csv` and
  `acquisition.py ... --ut-sources cd02_ut_source_candidates.csv`: value the pieces, and time
  them, with those rows.
- `forge_candidates.py --craft craft.csv --dr08 dr08_specific_item_acquisition.csv --out <dir>`:
  why the forge beats drops, and the targeted candidates F1-F3 (`cd03_*.csv`).

The audit package runs all of them in step 4b. See docs/continuation-stream-b-2026-12-16.md.

## Stream B (Austin 2026-12-16 22:19 UTC, SB-01..05)

Superseded for the CD-02 file names above: `ut_sources.py` now covers all 174 Untiered pieces.

- `ut_sources.py --out <dir> [--write-content]`: Austin's time category per piece (judged one by
  one, sets kept together), the candidate per-1,000 on every home row, mean/median/p90/p99 by
  rarity and party (`sb01_ut_categories.csv`), complete-set times with duplicates
  (`sb01_complete_sets.csv`) and the forge-plan check (`sb04_blueprints.csv`). `--write-content`
  writes the rows into content/world.json as `homes_per_1000` (rolled only under `--ut-homes`).
- `candidate.py`: the B+C (`--boss-redistribution`) and F1 (`--forge-f1`) rules, read from
  progression.rs; Erlang catalyst waits.
- `valuation.py ... --ut-sources sb01_ut_categories.csv --candidate`: the registry under the
  combined candidate; the time value is then adjusted for liquidity (classes that can wear it),
  substitutes (a plain piece another piece beats on every stat) and purchasing power (guide
  held at 20B, price discovery). Columns `time_value`, `candidate_value`, `adjustment`.
- `acquisition.py ... --ut-sources ... --candidate`: specific-item times under the candidate,
  Untiered Legendary/Divine via the forge too (a Rare copy forges like T10).
- `combined.py`: activity mixes 100/0..0/100 by stage, party and class composition (DR-12 route
  clears in `measured/dr12_route.csv`), catalyst supply and Market buying, supply per 1,000
  active hours, group vs solo (`sb02_*`, `sb03_*`, `sb04_*`).

Method and results: docs/stream-b-combined-2026-12-16.md.

2026-12-17 (Austin's D1-D4): catalysts by tier (`candidate.F1_CATALYSTS`), x2 at danger 10-15 under F1; combined.py adds `POPULATIONS` (four population mixes in sb04_supply.csv) and `sb03_ut_forge_by_category.csv`.

## Older dungeon rewards (PC-02/PC-04, 2026-12-17)

`older_dungeons.py --out <dir>` writes the tables of
[docs/older-dungeon-rewards-2026-12-17.md](../../docs/older-dungeon-rewards-2026-12-17.md) from
`content/world.json` (live `loot` rows, candidate `older_loot` rows) and the measured files
`measured/dung007_clears.csv` (420 DUNG-007 bot runs), `measured/pc02_kernel_rates.csv`
(`older_dungeon_loot.rs` `print_kernel_rates`), `measured/pc04_abyss_stage_times.csv`
(`abyss_finale.rs` `measure_abyss_stage_times`) and `measured/pc04_abyss_worth.csv`:
`pc02_clear_rates`, `pc02_rows`, `pc02_combined`, `pc02_supply_d1_10`, `pc04_abyss_stages`,
`pc04_abyss_leave_or_finish`. `--test` checks that no category moves out of band on SB-01's
basis, that no plan undercuts its piece, that Legendary and Divine do not change, and that
finishing the Abyss beats every way of leaving early.
