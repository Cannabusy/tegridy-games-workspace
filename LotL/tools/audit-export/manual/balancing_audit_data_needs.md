# Data the consolidated balancing audit will need

Austin asked for one definitive balancing audit after the stability pass. This lists what this
package already gives and what it still lacks.

| Topic | In this package | Still missing |
|---|---|---|
| All items | items.json (stats, tiers, sets, prices, acquisition), item_utility_benchmarks.csv, named_item_acquisition_paths.csv | measured value of effects and procs in play |
| All enemies and bosses | enemies.json, bosses.json, dungeons.json, loot_tables.json | measured kill times per enemy |
| The 20 classes | classes.json, abilities.json, weapons.json, combat_benchmarks.csv (theoretical) | measured damage with real gear |
| Minimum, mid and maximum loot builds | per-item stats and the calculator | a chosen build per class at each level; nothing is fixed yet |
| Permadeath and Softcore | death_rules.json (rulings applied), reward multipliers in tuning_knobs.json | play data by mode |
| Item and gold flows | gold_sources.json, gold_sinks.json, reward_sources.json, the calculator | live economy.tsv, market-trades.tsv and market-prices.tsv from the server (none yet) |
| Valuations | price_tables.json, Market guides in market_config.json | Market prices from real trading |
| Membership, battle pass and store pricing | battlepass.json, store_config.json (proposals marked unimplemented) | approved prices; payment provider fees |
| Server cost and revenue | infrastructure.json (load measured, step only) | VPS plan, price, bandwidth, networked load test |
