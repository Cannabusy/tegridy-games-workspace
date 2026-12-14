Found while preparing this package, read in the code at the exported commit. Nothing was changed: each is for Austin to decide. Code references are relative to `LotL/`.

1. **Calendar gold is not in the economy telemetry.** `kernel/src/journeys.rs::World::login_day` runs from `server/src/game.rs::enter`, outside `World::step`, so econ `gold_made` never sees it (up to 500K a player per 28 days).
2. **The daily gold knob, its boost and the mode's Currency multiplier only reach residents** (`World::grant_daily` runs for `Kind::Resident`). The docs present them as player levers.
3. **Admin gold does not mark the receiver a tester.** `AD_GOLD` (up to 1,000,000 a request) leaves `tester` unset; AD_ITEM, AD_GOD and AD_GIVE set it. Such a player stays in the player statistics.
4. **Possible unrecorded Market tax** when offers move between a player's characters (`World::move_purse` → `Exchange::hand_over` does not burn the `taxed` delta). Read in code, not reproduced.
5. **Possible barter swap after accept** (`barter.rs::barter_finish` only `debug_assert`s the offered slot). Needs a test.
6. **A server crash inside the 20 s save window can undo a Softcore death** (`fall_soft` sets no `save_now`).
7. **Permadeath drops stay recoverable for 300 s** in public bags (`PUBLIC_BAG_TTL`); the directive says they are lost.
8. **Insurance keeps insured pack items through a Softcore death**, against the directive's "no protected slots".
9. **Mode conversion has no server-side location check** (`World::switch_mode`; the confirmation is client-only) and no dated history entry.
10. **The Market keeps no transaction or price history**; `World::restore_trade` silently drops offers it cannot restore.
11. **No economic segregation by character mode exists** anywhere in Market, barter, bank, purse, shop or tax, as the directive asks. No test covers a cross-mode trade.
12. **Bank Expansion is obtainable three ways**: the 1-in-a-million boss drop, the shop (750,000 gold) and premium pass tiers 15 and 25.
13. **Seasons replace the normal world event rotation**: Titan's Breach, Dread Court, Prime Foundry and plans 11-13 come only on non-season days; Rimefather's Hall and plan 14 only in Frostfall.
14. **Likely bug:** `kernel/src/journeys.rs::World::key_for` gives Overgrown dungeon keys for levels 15-20.
15. **Realm drop tables stop growing at ring 10**: `GEAR_DROP_PCT` and `POTION_DROP_PCT` have 10 entries and `World::roll_loot` clamps, so rings 11-20 use ring 10's gear and potion chances (materials, elixirs, eggs and gear tiers do keep scaling).
16. **Docs vs code:** economy.md stack prices (200/400/2500/800) differ from `town::STACK_PRICES` [169, 196, 420, 800]; feat counts and dungeon instance capacity in the docs are stale; several code comments are out of date (listed in notes_gold_market_death.md).
17. **Dungeon tables drop plain items** (Common, unenchanted, `item::def_gear`), while realm and boss gear rolls carry rarity and enchantments.
