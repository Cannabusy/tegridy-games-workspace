# Data the consolidated balancing audit will need

Austin asked for one definitive balancing audit once the Protocol 107 corrections and the danger
1-20 dungeons were integrated. This lists what this package gives and what it still lacks.

| Topic | In this package | Still missing |
|---|---|---|
| All items | items.json (stats, tiers, sets, prices, acquisition), item_utility_benchmarks.csv, named_item_acquisition_paths.csv, untiered_source_register.*, reports/firearm-names-register.md | measured value of most Untiered procs in play (the six signature uniques and the corrected items are measured) |
| Signature uniques and corrected equipment | reports/unique-utility.md, reports/equipment-measurements.md, reports/unique-rewards.md | dodging players; party dungeon runs with the uniques |
| All enemies, bosses and dungeons | enemies.json, bosses.json, dungeons.json, loot_tables.json, class_benchmarks/encounter_clears*.csv (30 of 33 dungeons measured), reports/combat-investigation.md | the three Abyss stages (open only on realm collapse); human clear times |
| The 20 classes | classes.json, abilities.json, weapons.json, combat_benchmarks.csv (formula), class_benchmarks/ (measured) | dodging, human play; survival rows are leash-shaped (FINDINGS.md 30) |
| Loot, live and candidate | loot_config.json, loot_live_vs_candidate_exact.json, loot_candidate_comparison.md, class_benchmarks/loot_*.csv, drop-calc.html | a player's real kill rate at danger 12-20 |
| Pets | reports/pet-economy-investigation.md (exact formula, three alternatives; §11: Formula C by danger, incubator and hatching-up options, Forager, residents vs players, all measured) | live egg and pet flows from a server running this build (now collected: egg and pet columns in economy.tsv and `Ledger::eggs` since S46; ~~not in the ledger~~ superseded 2026-12-15) |
| Permadeath and Softcore | death_rules.json, reward multipliers in tuning_knobs.json | play data by mode |
| Item and gold flows | gold_sources.json, gold_sinks.json, reward_sources.json, class_benchmarks/economy_residents.csv, the calculator | live economy.tsv, market-trades.tsv and market-prices.tsv from a server running this build |
| Valuations | price_tables.json, Market guides in market_config.json | Market prices from real trading |
| Membership, battle pass and store pricing | battlepass.json, store_config.json (proposals marked unimplemented) | approved prices; payment provider fees |
| Server cost and capacity | infrastructure.json, reports/performance-1000-report.md (1,000 networked players, 60 minutes) | 24-hour soak, two worlds a machine, dungeons and transfers under load, production hardware and its price |
| Open decisions | unresolved_decisions.md | Austin's answers |
