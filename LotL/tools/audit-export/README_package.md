# Land of the Lost: economy, loot and item valuation audit package

Exported from commit **{COMMIT}** (protocol {PROTOCOL}) on {DATE}. Validation: {PASSED} checks pass (validation_report.md).

## What this is
Machine-readable exports of the game's items, loot, enemies, classes, crafting, gold flows, Market and monetization configuration, built from the game's own code and content pack by `tools/audit-export` in the repository. Nothing in the game was changed, rebalanced or priced while preparing it.

## Read first
1. **build_info.json**: what build this is and which build the private test server runs.
2. **validation_report.md**: what passed, what is missing, and findings for review.
3. **data_dictionary.md**: units, roll types and every file.
4. **economic_audit_index.md**: each of the 25 parts of the comprehensive economic audit (P121 §40), the files that hold it, and what waits on a decision.
5. **econ-dashboard.html**: the offline economy dashboard (item registry, proposed prices, profitability, simulators, export); it complements `drop-calc.html`.

## Honesty rules followed
- Systems that do not exist are marked **unimplemented**; nothing is invented (store_config.json).
- No production telemetry was available, so **economic_telemetry.json says so**; nothing is estimated.
- Admin grants and test activity are kept out of every farming figure.
- Measured values and theoretical values are labelled and kept apart.

## Stability pass (2026-12-14)
This build includes the Stability and Economic Integrity Pass. New files:
- **proposed_changes_and_migrations.md**: what changed, save migrations, and what is proposed but not made.
- **integrity_test_results.md**: the full test run at this commit, including the integrity, random-abuse and extremes tests.
- **stability_pass_load_report.md**: measured step times (average, P95, P99, max) at 100 to 1,000 players.
- **stability_pass_loot_investigation.md**: ring 11-20 loot, the Untiered pools and the unique rewards (findings for decision, nothing changed).
- **cross_world_market_requirements.md**: requirements for one Market across worlds (design only).
- **item_utility_benchmarks.csv** and **named_item_acquisition_paths.csv**: every obtainable weapon, ability, armor and ring, and where each named item comes from.
- **class_benchmarks/** (when the package is built with `--bench DIR`): measured class benchmarks from the kernel with a scripted controller: damage, burst, mana, crowd control, healing, mobility, survivability, kill times, boss success and death rates, group scaling, dungeon clears, loot measured beside exact chances, and gold and goods per simulated hour in a residents-only world. Every row says how it was measured and with which seed; `notes.md` lists what is not measured. `combat_benchmarks.csv` stays the formula-based reference.
- **balancing_audit_data_needs.md**: what the consolidated balancing audit has here and what it still lacks.

## Loot architecture and the candidate configuration (2026-12-15)
- **untiered_source_register.csv/.json/.md**: every Untiered item, its acquisition class and every source with its exact chance; accidental-looking classes carry a proposed class (proposals only).
- **loot_live_vs_candidate_exact.json** and **loot_candidate_comparison.md**: the live loot configuration (the game) against the candidate one (experimental, not live), exact, measured and projected figures kept apart. The measured rows are `class_benchmarks/loot_live_vs_candidate*.csv` when the package is built with `--bench` pointing at the measurement's output.
- The six signature uniques no longer drop from the general Untiered pool; loot_config.json `signature_uniques_out_of_general_pool` lists every probability that changed, old against new.

## Protocol 107 completion and integration (2026-12-15)
This package is built from the integrated `main`: the Protocol 107 corrections and the danger 1-20 dungeons together, with content frozen for the consolidated audit. No branch snapshot is included; an earlier calculator built from the dungeon branch is superseded by `drop-calc.html` here.
- **unresolved_decisions.md**: every open decision in one list, each with the figure behind it and where to read more. Start here for the audit.
- **reports/**: the measurements and investigations, copied from the repository's docs at this commit: the six signature uniques (`unique-utility.md`, with `unique-rewards.md` for what each does), equipment corrections (`equipment-measurements.md`), The Architect, Convergence and the eight class flags (`combat-investigation.md`), the pet economy (`pet-economy-investigation.md`), clears of every dungeon (`encounter-benchmarks.md`), the loot configuration (`loot-config.md`), the applied firearm names (`firearm-names-register.md`), 1,000 players a world (`performance-1000-report.md`), the class benchmark method (`class-benchmarks.md`), dungeons by danger (`content-status.md`) and where every economic number lives (`economy-config.md`).
- **class_benchmarks/encounter_clears*.csv** and **summary_encounters.md**: measured clears of every dungeon that opens directly (30 of 33), six standard parties, five seeds each.
- **stability_pass_load_report.md** is kept as the earlier record; its 1,000-player figures are superseded by `reports/performance-1000-report.md`.

## The drop calculator
`drop-calc.html` opens straight from disk. It runs the game's own loot code (compiled to WebAssembly) for every enemy, boss and dungeon, rings 1-20, all 20 playable classes, Permadeath and Softcore, Fortunate, the Elixir of Fortune, Pet Forager, server loot and materials boosts, every loot knob (0 included) and lair elites, under the live loot configuration, the candidate one, or both side by side. It shows exact per-kill chances, the chance of at least one, expected counts per kill, takes a seed, runs a batch over every enemy and exports CSV and JSON. Its tests kill thousands of monsters in the real game world and check that the calculator gives the same items, kill for kill, under every loot configuration.

## Rebuild
From `LotL/`: `python tools/audit-export/build_package.py` (needs Rust and the wasm32 target).
