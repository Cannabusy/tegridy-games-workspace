Found while preparing this package, read in the code at the exported commit. Status after the stability pass is marked **[Status]** on each line (Register 3 S-items in docs/consolidated-requirements.md). Code references are relative to `LotL/`.

1. **Calendar gold is not in the economy telemetry.** `kernel/src/journeys.rs::World::login_day` runs from `server/src/game.rs::enter`, outside `World::step`, so econ `gold_made` never sees it (up to 500K a player per 28 days). **[Fixed 2026-12-14, S12: test `calendar_gold_counts_as_gold_made`.]**
2. **The daily gold knob, its boost and the mode's Currency multiplier only reach residents** (`World::grant_daily` runs for `Kind::Resident`). The docs present them as player levers.
3. **Admin gold does not mark the receiver a tester.** `AD_GOLD` (up to 1,000,000 a request) leaves `tester` unset; AD_ITEM, AD_GOD and AD_GIVE set it. Such a player stays in the player statistics. **[Fixed 2026-12-14, S11: `World::admin_gold`; test `admin_grants_stay_out_of_player_statistics`.]**
4. **Possible unrecorded Market tax** when offers move between a player's characters (`World::move_purse` → `Exchange::hand_over` does not burn the `taxed` delta). Read in code, not reproduced. **[Reproduced and fixed 2026-12-14, S13: a 1,200 gold gap; test `a_purse_move_that_trades_burns_its_tax`.]**
5. **Possible barter swap after accept** (`barter.rs::barter_finish` only `debug_assert`s the offered slot). Needs a test. **[Fixed 2026-12-14, S6: reproduced by `a_barter_never_hands_over_a_substitute`, then fixed in `barter_finish`.]**
6. **A server crash inside the 20 s save window can undo a Softcore death** (`fall_soft` sets no `save_now`). **[Fixed 2026-12-14, S1: `World::save_soon`; test `a_softcore_death_is_saved_at_once`.]**
7. **Permadeath drops stay recoverable for 300 s** in public bags (`PUBLIC_BAG_TTL`); the directive says they are lost. **[Fixed 2026-12-14, S7, Austin's ruling: permadeath destroys worn and carried items, no bags; test `a_permadeath_destroys_what_was_worn_and_carried`.]**
8. **Insurance keeps insured pack items through a Softcore death**, against the directive's "no protected slots". **[Fixed 2026-12-14, S8, Austin's ruling: insurance removed, old cover paid back; test `insurance_is_removed_and_old_cover_is_paid_back`.]**
9. **Mode conversion has no server-side location check** (`World::switch_mode`; the confirmation is client-only) and no dated history entry.
10. **The Market keeps no transaction or price history**; `World::restore_trade` silently drops offers it cannot restore. **[Restore fixed 2026-12-14, S2: test `restoring_market_offers_never_loses_what_they_hold`. History done, S14: `market-trades.tsv`, `market-prices.tsv`. History: see the P1 items.]**
11. **No economic segregation by character mode exists** anywhere in Market, barter, bank, purse, shop or tax, as the directive asks. No test covers a cross-mode trade.
12. **Bank Expansion is obtainable three ways**: the 1-in-a-million boss drop, the shop (750,000 gold) and premium pass tiers 15 and 25.
13. **Seasons replace the normal world event rotation**: Titan's Breach, Dread Court, Prime Foundry and plans 11-13 come only on non-season days; Rimefather's Hall and plan 14 only in Frostfall.
14. **Likely bug:** `kernel/src/journeys.rs::World::key_for` gives Overgrown dungeon keys for levels 15-20.
15. **Realm drop tables stop growing at ring 10**: `GEAR_DROP_PCT` and `POTION_DROP_PCT` have 10 entries and `World::roll_loot` clamps, so rings 11-20 use ring 10's gear and potion chances (materials, elixirs, eggs and gear tiers do keep scaling).
16. **Docs vs code:** economy.md stack prices (200/400/2500/800) differ from `town::STACK_PRICES` [169, 196, 420, 800]; feat counts and dungeon instance capacity in the docs are stale; several code comments are out of date (listed in notes_gold_market_death.md).
17. **Dungeon tables drop plain items** (Common, unenchanted, `item::def_gear`), while realm and boss gear rolls carry rarity and enchantments.

## Found during the stability pass

18. **[Fixed, S3] Hand-over duplication.** An account leaving for another world was written alone while the accounts it had just traded with stayed in memory until the next timed save; a crash in between left traded gold or items in both files. Reproduced by `a_handover_saves_the_other_side_of_a_trade_with_it` (600 gold in two files).
19. **[Fixed, S4] Take-over of a crashed world's half-written batch.** Its journal was only finished at that world's own restart; another world taking over an account first read the half-written files.
