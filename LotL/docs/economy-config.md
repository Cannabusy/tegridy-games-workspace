# Economy configuration and telemetry

Austin balances prices, values and drop rates himself (directive of 2026-12-14, sections 6
and 7; [consolidated-requirements.md](consolidated-requirements.md) C). This page says where
each number lives **today**, so he can change one without touching another, and what is still
only in code. Nothing here is final and nothing is tuned automatically.

"Knob" means a live value in the dev client and the in-game admin panel's Tuning tab
(`shared/src/tune.rs`, saved in `tuning.cfg`, no restart). "Content" means a row in the pack's
files, loaded at start (a new build or a pack swap). "Code" means a constant in the source:
an engine change today, and so on Register 3 item 6 to move out.

| What | Where it is set | Kind |
|---|---|---|
| Item base value | `items.json` row `"value"` (gold). Without it, the code's price tables (`town::code_price`: by slot and tier, times rarity) | Content, falling back to code |
| Shop sale price | Twice the base value for tiered gear; fixed prices for potions (1K), tinctures (5K), Potion of Recall (25K), keys by dungeon tier (`town::shop_cost`) | Follows the value; the fixed ones are code |
| Shop purchase price | The shop never buys (Austin's rule) | None |
| Market reference price | Starts at the base value, then drifts with trades (`Exchange.guides`, saved in the world's guides file); drift speed is the knob "Guide price drift" | Content plus knob |
| Market fee | Knob "Market tax" | Knob |
| Market buy limits | Knobs "Buy limits" and "Buy-limit window" | Knob |
| Ordinary enemy drops | Odds by danger ring in code (`item::GEAR_DROP_PCT`, `POTION_DROP_PCT`), scaled by the knobs "Gear", "Potions", "Materials", "Elixirs", "Gold Pouch", "Dungeon loot" and the timed boosts | Knobs over code |
| Dungeon and boss drop tables | `world.json` dungeon rows `"loot"`: item, which enemy, chance per 1,000 | Content |
| Boss materials | `config::boss_materials` (stack sizes by ring), scaled by the Materials knob | Knob over code |
| Untiered drop odds | `item::UT_EVENT_ODDS`, `UT_FINAL_ODDS` | Code |
| Character mode multipliers | 28 knobs, pages Permadeath and Softcore | Knob |
| Resource production | `gather::roll` (amount by tool tier and node), scaled per mode by the Gathering knob; node respawn in code | Knob over code |
| Crafting costs | Blueprints: `world.json` `"blueprints"` rows (ingots, essence, component, forge tier). Smelting, cooking, brewing, enchanting and anvil costs: `workshop.rs` constants | Content for blueprints; code for the rest |
| Blueprint acquisition | Plan drops are dungeon `"loot"` rows; kills needed are the blueprint row's `"kills"` | Content |
| Pet eggs | Egg chance and rarity by tier in code (`pet::egg_chance`, `pet::found_rarity`); incubator prices, level and reroll fees `pet::EGG_PRICE`, `upgrade_price`, `reroll_price`; event, pass and calendar eggs in `World::roll_loot` and `journey.rs`. ~~Not in the ledger or telemetry.~~ (Superseded 2026-12-15, S46: eggs and pets are in the ledger, `Ledger::eggs`, and in `economy.tsv`, below.) Experimental egg configuration, off by default (`pet::EggConfig`: Formula C by danger `--egg-formula-c`, incubator cap `--egg-incubator-top`, hatching up `--egg-hatch-up`, guaranteed-reward egg cap `--egg-guaranteed-top`; Divine Catalyst `--divine-catalyst` ([divine-catalyst-rev010-2026-12-16.md](divine-catalyst-rev010-2026-12-16.md)); Untiered exclusives off the general pool `--ut-exclusive` ([ut-exclusive-loot011-2026-12-16.md](ut-exclusive-loot011-2026-12-16.md)); Dungeon clear coin stacks instead of kill gold pouches `--dungeon-coins` (`progression::DUNGEON_COINS`, [dungeon-coins-econ010-2026-12-16.md](dungeon-coins-econ010-2026-12-16.md)); Untiered home rows /25, plan rows /20 and blueprints that use up their plan `--ut-rare` (`progression::UT_ROW_DIV`/`UT_PLAN_DIV`, [ut-rare-rev019-2026-12-16.md](ut-rare-rev019-2026-12-16.md)); Market keeps rarity on listings `--market-rarity` (DR-02, [market-normalization-review.md](market-normalization-review.md) §4); default worths without the 2B ceiling `--uncapped-values` (DR-03); Stream B candidates (Austin 2026-12-16 22:19 UTC, [stream-b-combined-2026-12-16.md](stream-b-combined-2026-12-16.md)): Untiered home rows at his time categories `--ut-homes` (SB-01, world.json loot rows' `homes_per_1000`, written by tools/valuation/ut_sources.py), boss loot option B+C `--boss-redistribution` (SB-02, `progression::BC_BOSS_PCT`/`BC_OPEN_PCT`), forge F1 `--forge-f1` (SB-03, needs `--divine-catalyst`; catalysts by tier `F1_CATALYSTS`, `CATALYST_X_F1`, x2 at danger 10-15 `F1_CATALYST_DANGER_PCT`; the catalyst's own chance table `CATALYST_PPM`); Untiered forge by acquisition category `--ut-forge-categories` (D-BASE-3, needs `--forge-f1`; items.json `ut_category`, `progression::UT_FORGE_BY_CATEGORY`, [forge-categories-2026-12-19.md](forge-categories-2026-12-19.md)); cheaper tiered steps to Uncommon and Rare (and their scrap) `--forge-low-steps` (`progression::FORGE_LOW_STEP_PCT`, same doc); candidate Bear form claws Daze 1 s `--bear-daze` (CLASS-001; not economy, same path; world.json form `bear-daze`); candidate Inspired weapon damage +20% `--inspired-dmg` (CLASS-002, `progression::INSPIRED_DMG_PCT`; same as the dev knob `inspired_dmg` at 20) and targeted Druid form rows `--druid-wolf-c` / `--druid-bear-c` (CLASS-001, world.json forms `wolf-c` / `bear-c`; not the whole `druid_forms_c` rework); older dungeons' own rows, their forge plans and Abyss stage pieces `--older-dungeon-loot` (PC-02/PC-04, off; world.json `older_loot` rows and `candidate` blueprints, `progression::ABYSS_STAGE_PIECE`; [older-dungeon-rewards-2026-12-17.md](older-dungeon-rewards-2026-12-17.md)); Abyss last boss finale row `--abyss-finale` (`progression::FINALE_OWN`/`FINALE_OTHER`, [abyss-finale-rev012-2026-12-16.md](abyss-finale-rev012-2026-12-16.md)) (REV-011, [egg-sources-rev011-2026-12-16.md](egg-sources-rev011-2026-12-16.md))). Investigation, alternatives and measurements: [pet-economy-investigation.md](pet-economy-investigation.md) | Code; server flags for the experimental options |
| Currency sources | Knobs "Starting gold", "Gold Pouch" ("Daily gold" pays residents only: players get the login calendar instead); pouch size, mission, pass and calendar gold in code (`item::GOLD_POUCH_*`, `journey.rs`); gold packs `town::GOLD_PACKS` | Knobs and code |
| Currency sinks | Market tax (knob); shop prices (above); bank upgrade, pet and station fees (insurance removed 2026-12-14) in code (`town.rs`, `pet.rs`, `workshop.rs`) | Knob and code |

## Telemetry (`kernel/src/econ.rs`)

The world counts, per character mode, what its players did. Residents are not counted here
(since S48 they have their own counters: see "Residents' economy" below). A
character that has had god mode on or was given anything from the admin free shop is a
**tester** from then on (`Character.tester`, saved as `test=1`): nothing it does is counted,
and its kills, clears and finds stay off the account record. Admin gold (`World::admin_gold`)
also makes the receiver a tester (since 2026-12-14; finding 3 of the economy audit).

The server appends the running totals to `economy.tsv` in the world's data folder every ten
minutes, one line per mode: `unix_time, world_secs, mode`, then

| Column | Meaning |
|---|---|
| played_secs | Seconds its players were online. With `levels`: progression time |
| levels, kills, deaths | Levels gained, enemies killed (as the killer), deaths |
| gold_made | Pouches, mission, pass and calendar gold, gold packs (residents' daily gold is not counted: residents are not) |
| gold_removed | Shop purchases, fees, Market tax, upgrades, coins destroyed by a softcore death |
| gear_dropped, rare_dropped | Gear dropped for them; of it, T7 and above, untiered and set pieces |
| lost_to_death | Things destroyed by a death (softcore: the pack; permadeath: worn, carried, quick slots) |
| used_in_crafting | Pack items and materials used up at a station or the anvil |
| clears, clear_secs | Dungeons cleared, and the summed seconds each had stood open |
| market_units, market_gold | Market trades their offers started |
| gathered | Units taken from veins and fishing spots |
| gear_held | Item supply now: gear worn, carried and banked by the mode's characters in this world |
| calendar_gold | The part of `gold_made` the login calendar paid (counted since 2026-12-14; finding 1) |
| held_carried, held_bank, held_escrow | ECON-012 (2026-12-16): where `gear_held` is (worn or carried, bank), and gear the Market holds for the mode's sell offers |
| consumed | ECON-012: pack items used up by using them (potions, elixirs, food, pouches, plans); an egg moved to the basket is not |
| destroyed | ECON-012: worn gear in a loot bag that expired or was pushed out unopened (coins in it are burned in the ledger, as before) |
| normalized | ECON-012: gear listed on the Market with its rarity or enchantments wiped (`town::plain`) |

The six ECON-012 columns come after `calendar_gold` and before the egg and pet columns. A server
that finds `economy.tsv` with another header rotates it to `economy.tsv.1` and starts a new file,
so no file mixes two layouts. Every server log is capped and rotated (REV-028; sizes in
operations.md "Log files"). Items held by residents are on the resident line
(`economy-residents.tsv`, `gear_held`). Items introduced by admin tools are the `admin` line.
There is no restoration procedure yet, so nothing is counted as restored.

After the two mode lines comes an `admin` line: admin gold in `gold_made`, admin-made items in
`gear_dropped`, every other column 0. They are in the ledger and never in a mode's counters.

Rates per hour are the difference between two lines divided by the hours between them (or by
`played_secs` for a rate per hour played). Totals restart with the server; the file keeps the
history. Limits: a made item traded from a tester to a player is not traced; Market volume is
credited to whoever's offer completed the trade; gold given by an admin is not in `gold_made`
(it is on the `admin` line).

### Egg and pet columns (`kernel/src/pet_econ.rs`, since 2026-12-15, S46)

Austin's directive of 2026-12-15 §3: complete egg and pet lifecycle telemetry. Kept apart
from `econ.rs` (its own struct, `PetEcon`; its own ledger section, `Ledger::eggs`) and written
as **31 columns appended at the end of every `economy.tsv` line, after every column `econ.rs`
writes** (whatever their number; `World::economy_lines`). Each `ByRarity` value is written
`C/U/R/L/D`: five integers, Common to Divine.

Rows: the existing `permadeath`, `softcore` and `admin` lines get the columns; two new lines
follow, **`resident`** (residents, bots: they find eggs and only sell them) and **`tester`**
(characters marked tester), whose `econ.rs` columns are all 0. Residents, testers and admin
grants are never in a player row. Admin-made eggs are on the `admin` row (and the receiver is
a tester from then on, as before).

Column order (after `econ.rs`'s columns):

| # | Column | Meaning |
|---|---|---|
| 1-6 | egg_kill, egg_boss, egg_loot, egg_journey, egg_incubator, egg_admin | Eggs made, by source: the killing blow's roll on an ordinary kill / on a boss (`pets_on_kill`); a loot roll naming an egg (a world event boss's looter egg, a dungeon table row); battle pass, calendar or mission; bought from the Pet Sitter; admin tools |
| 7 | egg_incubator_gold | Gold paid for incubator eggs (burned) |
| 8 | egg_no_room | A resident's find with a full egg basket (rolled, never made) |
| 9 | egg_listed | Eggs offered on the Market (basket eggs, or egg items from the pack); a relisted egg counts again |
| 10-11 | egg_sold, egg_sold_gold | Eggs sold on the Market (on the seller's row), gold before tax |
| 12-13 | egg_bought, egg_bought_gold | Eggs bought on the Market (on the buyer's row), gold paid |
| 14-15 | egg_traded_out, egg_traded_in | Egg items handed over / received in a player-to-player trade |
| 16-18 | egg_hatched, egg_hatched_up, pet_hatched | Eggs hatched (by the egg's rarity); of those, hatched a rarity higher; the pets that came out (by the pet's rarity) |
| 19 | pet_released | Pets released (destroyed, nothing back) |
| 20-23 | pet_rerolls, pet_reroll_gold, pet_levels, pet_level_gold | Rerolls and level-ups (by the pet's rarity) and the gold each burned |
| 24-25 | egg_lost_to_death, egg_destroyed | Egg items destroyed by a death; in a loot bag that expired, was pushed out or went with its realm |
| 26-29 | egg_restored, egg_evicted, pet_restored, pet_evicted | Eggs and pets that came in with a character restored from a save, or left with one going to another world: transfers, not production or loss |
| 30-31 | eggs_held, pets_held | Stock now: every egg (basket, incubator, egg items worn, carried, banked or in bags, Market escrow) and pet of the row's characters in this world |

There is no "sold to an NPC" column: the shop never buys anything back (`town::default_price`),
eggs included. An existing `economy.tsv` keeps the header it was created with: lines written
after this change carry the 31 extra columns after the old ones (header names above).

The ledger: every egg and pet made or restored is minted in `Ledger::eggs`, every one hatched,
lost, destroyed or evicted is burned, by rarity; `World::pet_audit` checks the eggs and pets
held against it (tests `pet_config.rs`; it is not part of `World::audit`). Limits: an egg item
put in a pack by hand (a test, a damaged save) is outside the books until a restore; a bag with
no owner (`PUBLIC`) counts on the permadeath row; `egg_listed` counts listings, not distinct eggs.

## Market history (`server/src/market_log.rs`, since 2026-12-14)

- `market-trades.tsv`: every completed trade, written within a second: `unix_time, world_secs,
  code (hex), item, qty, price_each, total, tax, buyer, seller` (accounts). Taken from
  `Exchange::trades`; a crash can lose at most the last second's trades.
  MKT-003 (2026-12-16, P121 §29) appends: `trade_id` (`<run start unix>-<number>`, unique across
  restarts; each trade leaves the kernel once, so no line is written twice), `def` (the design's
  stable key), `net_to_seller` (total less tax), `buy_order` and `sell_order` (`character:slot`),
  `buy_placed_secs` and `sell_placed_secs` (blank for an offer restored from a save),
  `buy_completed_secs` and `sell_completed_secs` (blank if this trade did not complete it),
  `taker` (`buy` or `sell`: the side that arrived and took the resting offer), `buyer_kind` and
  `seller_kind` (`human`, `resident`, `admin`), `world`, `build` and `econ` (the economy flags).
  A file with an older header is rotated to `market-trades.tsv.1` on start (caps: operations.md
  "Log files").
  The file names accounts, so it is private server data, not public analytics.
- `market-stats.tsv` (MKT-005/006, 2026-12-16, P121 §30-§31): per thing, at the end of each
  5-minute (`5m`), hourly (`1h`) and daily (`1d`) window of the run: `trades, qty, gross, vwap,
  median` (unit-weighted), `low, high, volatility_pct` (unit-weighted standard deviation over the
  VWAP), `last_buy_taker, last_sell_taker` (the last trade each side initiated), `human_qty,
  resident_qty, admin_qty` (a resident or admin-touched side makes the trade that kind),
  `fill_secs_avg` (placing to completion of the offers completed in the window), then from the book
  at the window's end `bid, ask, spread, bid_depth, ask_depth`, and `data` (`ok`, `thin` under
  `THIN_TRADES` = 5 trades, `none`). Hourly and daily lines also list things with offers waiting but
  no trade (`none`). Price columns come only from completed trades, so one unrealistic waiting
  offer shows only in the book columns. The aggregates are kept in memory a window at a time and
  written through the logging thread, so nothing rescans the trade file and the simulation never
  waits on disk. Windows restart with the server.
- Reports from these: `tools/market-report/market_report.py` (MKT-007/008: spread and flipping, shocks and dips).
- `market-events.tsv`: one `start` line each time the world starts, with the build, protocol and
  economy flags. Loot, recipe, balance, resident and currency changes arrive with a build or a flag
  change, so this is what the Market history is read against.
- `market-prices.tsv`: each hour, one line per thing that traded: `unix_time, code, item,
  trades, qty, low, high, avg, guide` (the guide price at the end of the hour).
- Both only grow and are never read by the game. Prices are 64-bit everywhere (kernel i64,
  wire u64 since protocol 107, decimal text in saves); the game's cap was
  `town::MAX_PRICE` (2B) until S48 (2026-12-15), which raised it to the technical limit
  `i64::MAX / MAX_QTY` (protocol 120; see economy.md, Market).

## Pricing configuration (S48, 2026-12-15)

| What | Where | Kind |
|---|---|---|
| Per-item guide-price override | `items.json` row `"guide"` (1..`MAX_PRICE`); empty by default | Content. Validity against the S62 recipes: [guides-econ002-2026-12-16.md](guides-econ002-2026-12-16.md) |
| Guide band 1/4..4x of the default | `Exchange::drift`; `--guide-unbounded` (off) removes it | Code, server flag (candidate) |
| Price limit | `town::MAX_PRICE` = `i64::MAX / MAX_QTY` (technical) | Code |
| Default-worth cap | `town::VALUE_CAP` = 2,000,000,000 | Code (content decision) |
| Gold baseline, stage targets | `pricing::GOLD_PER_DOLLAR`, `pricing::GOLD_TARGETS` (reporting only) | Code |
| Abuse thresholds | `watch::THRESHOLDS` (below; provisional) | Code |

## Residents' economy (`kernel/src/watch.rs`, since S48)

Residents' counters are kept apart from players' (`World::watch.residents`). Every ten
minutes the server appends one line to `economy-residents.tsv`: `unix_time, world_secs`, then
`who` (`residents`), the `econ.rs` columns `played_secs, levels, kills, gold_made,
gold_removed, gear_dropped, rare_dropped, lost_to_death, used_in_crafting, deaths, clears,
clear_secs, market_units, market_gold, gathered`, then stock and Market columns:

| Column | Meaning |
|---|---|
| online | Residents online now |
| gold_held | Gold in residents' packs and banks now |
| gear_held | Gear residents wear, carry and bank now |
| offers_live | Residents' open Market offers now |
| sold_units, sold_gold, sold_tax | Residents' units sold on the Market, gold received, tax paid |
| bought_units | Units residents bought (the kernel refuses resident buys: always 0) |
| gold_from_loot | RES-004: gold residents' own commands created (Gold Pouches opened; they get no grants) |
| gold_from_sales | RES-004: Market takings after tax (`sold_gold - sold_tax`) |
| gold_granted | RES-004: start gold minted for residents (`RESIDENT_GOLD`, 0 since S60; residents are not saved, so no earlier grant survives a restart) |
| listed_units | RES-004: units residents put up for sale |
| sold_to_humans_units, sold_to_humans_gold | RES-004: completed human-to-resident purchases (a player bought from a resident) |
| unsold_units | RES-004: units still waiting in residents' live sell offers |
| sequestered_gold | RES-004: the same as `gold_held`, reported as sequestered: residents never buy, so it is out of circulation but not destroyed |

`coins-by-danger.tsv` (SB-06): `unix_time, world_secs, mode, danger, rolls, stacks, gold_won, gold_expected`, one line per mode and danger that has rolled, running totals; players only (residents and testers are not counted). Collected coins = `mint_dungeon_coins` - `burn_bag_coins` in currency.tsv.

Running totals since the server started, like `economy.tsv`. Kill loot dropped for residents
is now counted in `gear_dropped` (it bypassed the drop path before). Since S60 (P121 §14)
residents get no issued gold: `RESIDENT_GOLD` is 0, no daily gold, no journey gold, and they
never buy (Market buy offers and Shop purchases are refused); their gold comes only from loot
and sales. Measurements: [gold-generation-model.md](gold-generation-model.md).

## Currency accounting (`kernel/src/econ.rs`, `currency.tsv`, ECON-011, since S69)

Every gold the ledger mints or burns goes through `World::mint_gold`/`burn_gold` with a named
flow (`econ::FLOWS`). The mint flows sum to `ledger.gold_minted` and the burn flows to
`ledger.gold_burned`; `asset_paths.rs` checks that after every step of its random abuse, so a
new gold path that skips the flows fails the tests. Every ten minutes the server appends one
line to `currency.tsv`: `unix_time, world_secs`, the flows (running totals from the world's
start, all characters: players, residents and testers), then where the gold is now:

| Column | Meaning |
|---|---|
| mint_start_gold, mint_daily_login, mint_calendar, mint_missions, mint_pass_free, mint_pass_premium, mint_pouch, mint_dungeon_coins, mint_gold_packs, mint_admin | New gold by source (missions include the daily bonus; there are no weekly missions or membership yet) |
| mint_restored, mint_escrow_restored, burn_restored, burn_escrow_evicted | Gold coming into or leaving this world with a character (restore from a save, a hand-over to another world): transfers between worlds, not creation |
| mint_insurance_refund | Old insurance repaid when a save is restored (insurance was removed 2026-12-14) |
| burn_market_tax, burn_shop, burn_upgrade, burn_bank_expansion, burn_pass_purchase, burn_pet_fees, burn_station_fees | Sinks: Market tax, NPC purchases, anvil upgrades, bank chests, the premium pass, the Pet Sitter, station fees (enchanting) |
| burn_death_coins, burn_bag_coins, burn_start_gold_back | Coins lost to a death, coins in a loot bag that expired or was pushed out, start gold handed back by a second character |
| burn_other | Reserved (0) |
| human_carried, human_bank, human_escrow | Players' (not testers') gold in packs, banks, and held by the Market for their offers |
| human_active | The part of that held by characters online now or within 7 days (actively circulating) |
| resident_carried, resident_bank, resident_escrow | Residents' gold (sequestered: they never buy) |
| tester_held | Gold held by testers (admin gold, god mode, free shop): apart from statistics |
| on_ground | Coins in loot bags on the ground |
| supply | Minted minus burned |
| unreconciled | Supply minus everything held above: 0 unless a bug (the same check as `World::audit`) |
| wealth_players, wealth_p25, wealth_median, wealth_p75, wealth_p90, wealth_p99, wealth_max | ECON-014: players' (not testers') gold per character (carried, bank, escrow): count and percentiles |
| top1_share_permille, top10_share_permille, gini_permille | ECON-014: share the richest 1% / 10% hold, and the Gini coefficient, in per-mille |
| rare_held | ECON-014: rare gear players hold (T7+, Untiered, set pieces; worn, carried, banked) |

`tools/econ-report` reads this file (and the others) into the administrative report (ECON-014).

Not separate yet because they do not exist in the game: weekly missions, membership rewards,
direct paid currency other than the gold packs (`--free-gold` only), refunds. Each gets its own
flow when it is built.

## Abuse telemetry (`kernel/src/watch.rs`, `abuse.tsv`, since S48)

Logging only: nothing is blocked, refused or changed. Rate signals watch players only
(residents and testers are never flagged by them). The server appends each flag within a
second to `abuse.tsv` in the world's data folder: `unix_time, world_secs, signal, who, other,
code, qty, value, reference` (`who`/`other` are account names, or `resident:<id>` /
`char:<id>`; `code` in hex, 0 when none). Every ten minutes it checks the hourly rates over
the time online since the last check (at least 600 s). At most 10,000 flags are kept between
writes (`watch.flags_dropped` counts the rest). Thresholds are provisional (Claude's first
pass), in `watch::THRESHOLDS`:

| Signal | Raised when | value / reference |
|---|---|---|
| gold_rate | Gold created for a player per hour online above 100,000 (missions, pass, calendar, pouches; purchases excluded) | gold/hour, threshold |
| kill_rate | Kills per hour online above 3,000 | kills/hour, threshold |
| long_session | Online 12 hours without a break (once per session) | seconds, threshold |
| received | Gold from Market sales (after tax) and barters per hour online above 50M | gold/hour, threshold |
| one_sided_barter | A barter where one side gave 100,000+ in value for at most a tenth of it back, the 3rd time or more between the same pair since the last check | value given, value got |
| new_transfer | 1M+ in value moved by a trade or barter between two new characters (below level 10, never prestiged) | value, value back (barter) or guide value (Market) |
| price_outlier | A Market trade at 10x its guide or more, or a tenth or less, where the total or the guide total is 1M+ (not resident to resident) | price, guide |
| payment | Every gold pack granted | gold, pack index in `qty` |
| payment_velocity | More than 3 packs in a day for one character | gold, threshold (count in `qty`) |

Value: coins at their amount, anything else at `pricing::equipment_value` (barters) or the
trade's price (Market). Limits: Market trades made between ticks (a purse handed over at
sign-in) are not scanned; "new account" is approximated by character level; flags are not
read back by the game.

## Economy candidates (off by default; test servers only)

S59 `--rarity-candidate`, `--gather-candidate`, `--upgrade-candidate`
([economy-progression-2026-12-16.md](economy-progression-2026-12-16.md)); S61 `--rarity-b`,
`--egg-formula-d`, `--recipe-candidate`, `--scrap-candidate`
([economy-s61-2026-12-16.md](economy-s61-2026-12-16.md)); S62 `--kill-ore-candidate`, and all crafting costs in bars + essence ([crafting-hours-s62-2026-12-16.md](crafting-hours-s62-2026-12-16.md)). Tables and multipliers live in
`crates/shared/src/progression.rs` and `pet.rs` (`D_QUALITY`).
