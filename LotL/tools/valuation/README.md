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
