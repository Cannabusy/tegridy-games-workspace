# Data dictionary

## Units
- **per_1000**: chance in a thousand, per looter, per kill. `per_10000` likewise.
- **_pct**: percent (100 = no change). A knob at 0 turns its thing off.
- **p / probability**: a fraction from 0 to 1.
- **one_in**: 1 / p.
- **Gold**: coins. 1 gold = 1 coin. Provisional valuation in the brief: 1,000,000 gold = $1 (not in the code).
- **Ticks**: 30 a second (`TICK_HZ`). `_secs` = seconds, `_tenths` = tenths of a second.
- **Tiles**: world distance; 1 tile = 1 grid square.
- **Danger**: what a monster's health, damage and gear tier go by. In the realm, its ring (1-20). In a dungeon, the dungeon's `danger` when higher than its tier. "Effective danger" is that value.

## How a kill pays
Every looter of a kill (the killer, and anyone near who dealt at least `loot_share`% of its health or earned support points) rolls the whole table for themselves. The rolls, in order, are in `loot_tables.json → rules.rolls`:
- **independent**: its own chance, whatever else drops.
- **guaranteed**: always.
- **conditional**: only if a condition holds (boss, tier, inside a dungeon).
- **weighted pool**: one pick from weights (gear slot, class, rarity, potion kind, untiered item).
After all rolls, each dropped thing is copied by the character mode's percentage for its category (`tuning_knobs.json` Permadeath and Softcore tabs): pct/100 copies and one more with chance pct%100, at most 4. Materials, potions, keys, eggs and the Elixir of Fortune are never scaled.

## Measured vs theoretical
- **theoretical_formula / theoretical**: computed from the game's formulas and constants.
- **sampled**: counted over a fixed-seed run of the game's own functions; the sample size is given.
- **exact**: worked out from the game's integer arithmetic, assuming its hash is uniform.
- **measured**: from a recorded run (bots or players), with its source.

## Status values
implemented, planned, retired, disabled, admin-only, unimplemented (see build_info.json `status_vocabulary`). Item `acquisition_status`: obtainable, retired, unused_id (a key id reserved for a dungeon not built yet), unobtainable_by_design (with unobtainable_reason), no_source_found.

## Files
| File | What |
|---|---|
| build_info.json | Commit, protocol, dates, test server build, discrepancies |
| items.json | Every item definition: identity, class, slot, family, tier, classes it fits, base stats, enchantment limits, prices, Market rules, stacking, loot category, set, icon key, acquisition |
| item_variants.csv | Every gear item at every rarity, with enchantment slots and reference price |
| item_effects.json, enchantments.json | Enchantments: effect, values by grade, slots, caps, uniqueness, rarity odds |
| weapons.json | Weapon families: pattern, shots, spread, damage by tier, rate, range, pierce |
| abilities.json | Each class's ability and its styles; ability items by wearer (cost, cooldown) |
| classes.json | 22 class definitions (20 playable): stats, gains, caps, weapons, abilities, formulas |
| sets.json | Sets, pieces and thresholds |
| pets.json | Species, abilities, rarities, prices, egg chances |
| enemies.json, bosses.json | Every enemy: where it appears, phases, immunities, stats by danger |
| dungeons.json | Every dungeon: cast, entry, keys, own loot table, proof status; `loot_rule` and `boss_loot_rules` (its own loot overrides, if any) and `rewards_by_config` (ring row, gear tier input and gear profile under each loot configuration) |
| realm_dangers.json | Danger 1-20: monster stats, drop chances, gear tier and rarity distributions |
| loot_tables.json | The reward rules and every table row; `configurations` gives the live and candidate loot configurations, and each dungeon row its `rarity` (live finish) and `rarity_candidate` |
| reward_sources.json | Every source of rewards, with status and code reference |
| reachable_by_rolls.json | Which items each roll function can give (sampled) |
| crafting.json, resources.json | Recipes, stations, costs, gathering yields |
| gold_sources.json, gold_sinks.json | Every code path that creates or destroys gold (hand-checked); `baseline_and_targets` (S48): $1 = 1M gold and the organic gold targets per active hour by stage (reporting data) |
| market_config.json | Market and barter rules (S48: price limit is technical, `i64::MAX / MAX_QTY`; guide band, overrides and trade history under `price_history_and_guides.s48_update`) |
| store_config.json | Shop, gold packs (unimplemented payment), proposals marked unimplemented |
| battlepass.json, missions.json, achievements.json, events.json, progression.json, death_rules.json | Hand-checked sections with code references, plus computed tables |
| combat_benchmarks.csv | Theoretical DPS and ability values per class, family and tier |
| item_utility_benchmarks.csv | Every obtainable weapon, ability, armor and ring: base stats, classes, set, reference price, acquisition types (theoretical, from code) |
| named_item_acquisition_paths.csv | Every Untiered or set item and each way to get it |
| untiered_source_register.csv/.json/.md | Every Untiered definition (177, retired included): acquisition class, whether the class is assigned or inferred, signature unique or not, share of the general pool before and after the six signature uniques left it, every source with its exact chance and unit, and a proposed class where the inferred one looks accidental (a proposal, nothing changed). Generated by `lw_kernel::sources`; the repository's copy is docs/untiered-source-register.md |
| loot_live_vs_candidate_exact.json | Exact per-kill chances under each loot configuration (`loot::CONFIGS`: live, the game; candidate, Austin's experimental danger 11-20 proposal): realm danger 1-20 and every non-legendary dungeon, ring row, gear and potion chance per 10,000 (and with the max loot build), gear tier input, rarity profile, each table row's finish |
| loot_candidate_comparison.md | Live against candidate: exact, measured (kernel kills) and projected (per hour) figures, kept apart; how to rerun |
| integrity_test_results.md | Test run at this commit (passed, failed, ignored per test binary) |
| unresolved_decisions.md | Every open decision for the balancing audit, with its figure and where to read more |
| reports/ | Measurement and investigation reports copied from the repository's docs at this commit (uniques, equipment, combat and classes, pets, encounters, loot configuration, firearm names, performance, method notes) |
| reports/ (S48) | market-normalization-review.md (plain listings: current behaviour, proposal, nothing changed), gold-generation-model.md (gold faucets exact, per hour projected, by stage measured with residents as proxy; residents' economy), monetization-architecture.md (entitlements proposal; nothing built) |
| stability_pass_load_report.md | Measured World::step times at 100-1,000 players (average, P95, P99, max) |
| stability_pass_loot_investigation.md | P2 loot findings (ring 11-20, Untiered pools, unique rewards); nothing changed |
| cross_world_market_requirements.md | Requirements for a Market shared by all worlds (design only) |
| proposed_changes_and_migrations.md | Stability pass changes, save migrations, proposals not made |
| balancing_audit_data_needs.md | Inputs for the consolidated balancing audit, present and missing |
| encounter_benchmarks.csv | Measured dungeon runs, kept apart from theoretical rows |
| class_benchmarks/ | Only when built with `--bench DIR`. Measured in the kernel with a scripted controller (and the resident brain for dungeon clears), every row labelled with how and with which seed: class_combat.csv (damage, burst, mana, crowd control, healing, buffs, mobility), class_survival.csv, class_kill_times.csv, class_boss_attempts.csv and class_boss_summary.csv, group_scaling.csv, dungeon_clears.csv and dungeon_clear_summary.csv, encounter_clears.csv, encounter_clears_summary.csv and summary_encounters.md (every dungeon that opens directly, six standard parties, five seeds), loot_measured_vs_exact.csv (seeded kills through the real loot roll beside the exact chances), economy_residents.csv (gold and goods per simulated hour, residents only), notes.md (what is not measured), class-benchmarks.md (the method) |
| economic_telemetry.json | Live telemetry (unavailable in this export) |
| infrastructure.json | Hosting, tick, capacity, load tests |
| tuning_knobs.json, price_tables.json | Every knob default and range; price tables |
| drop-calc.html | The drop calculator (opens from disk) |
| validation_report.md/.json | Checks and what is missing |
| schemas/ | A JSON schema per file, inferred from this export |
| item_availability.json | Every item and unplaced enemy in one availability class: multi-source items, every Bank Expansion path, seasonal or event only, retired, unused ids, unobtainable by design (with why), no source found, unplaced enemies |
| ignored_tests.md | Each `#[ignore]` test (long reports and file dumps), what it does and the command to run it by hand |
| icons/ | The item atlas, its index, one PNG per item with art (atlas cell, or the pet art for eggs); icon_sources.json says which, and "painted" marks an item with no art that the client paints a fallback for |
| source/ | The game code and content the numbers come from |
