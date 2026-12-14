# Land of the Lost: economy, loot and item valuation audit package

Exported from commit **{COMMIT}** (protocol {PROTOCOL}) on {DATE}. Validation: {PASSED} checks pass (validation_report.md).

## What this is
Machine-readable exports of the game's items, loot, enemies, classes, crafting, gold flows, Market and monetization configuration, built from the game's own code and content pack by `tools/audit-export` in the repository. Nothing in the game was changed, rebalanced or priced while preparing it.

## Read first
1. **build_info.json**: what build this is, and how it differs from the test server (which runs an older build, protocol 96).
2. **validation_report.md**: what passed, what is missing, and findings for review.
3. **data_dictionary.md**: units, roll types and every file.

## Honesty rules followed
- Systems that do not exist are marked **unimplemented**; nothing is invented (store_config.json).
- No production telemetry was available, so **economic_telemetry.json says so**; nothing is estimated.
- Admin grants and test activity are kept out of every farming figure.
- Measured values and theoretical values are labelled and kept apart.

## The drop calculator
`drop-calc.html` opens straight from disk. It runs the game's own loot code (compiled to WebAssembly) for every enemy, boss and dungeon, rings 1-20, all 20 playable classes, Permadeath and Softcore, Fortunate, the Elixir of Fortune, Pet Forager, server loot and materials boosts, every loot knob (0 included) and lair elites. It shows exact per-kill chances, the chance of at least one, expected counts per kill, takes a seed, runs a batch over every enemy and exports CSV and JSON. Its tests kill thousands of monsters in the real game world and check that the calculator gives the same items, kill for kill.

## Rebuild
From `LotL/`: `python tools/audit-export/build_package.py` (needs Rust and the wasm32 target).
