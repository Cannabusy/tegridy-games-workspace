# Agent A: economy audit notes (LotL @ f22b704)

Scope: gold sources and sinks, Market (Exchange) and barter configuration, and death rules. Every claim in
docs/economy.md, economy-config.md, gameplay.md (death sections), softcore-economy-directive-2026-12-14.md
and consolidated-requirements.md was checked against code where it touched these areas. Refs are
`path::symbol` relative to `LotL/`. Nothing in the repo was modified and no tests were run.

Files: `gold_sources.json`, `gold_sinks.json`, `market_config.json`, `death_rules.json`, this file.

## Units
Gold is coins (item id 250, `item::COINS`). One gold equals 1 coin. `town::GOLD_SCALE` = 1000 is the
factor applied to the pre-2026-12-12 prices (`persist::migrate_economy`). `Character.bank` is an i64 with
no cap. Pack coin stacks are capped at `item::COIN_MAX` (2,147,483,647) each. `Character::pay` takes
from the bank first, then from the pack.

## Findings (most important first)

1. **Calendar gold is not counted in telemetry.** `journeys.rs::World::login_day` is called from
   `server/src/game.rs::enter`, outside `World::step`, so it never reaches econ `gold_made`.
   Directive section 7 asks for currency generated per hour by mode, so economy.tsv undercounts by
   up to 500K per player per 28 days.
2. **The daily-gold knob, the boost and Currency multiplier act only on residents.**
   `World::grant_daily` runs only for `Kind::Resident`. The `daily_gold` knob, the Daily gold boost
   (B_GOLD) and the `pd_gold`/`sc_gold` effect on daily gold do nothing for players, yet
   economy-config.md and the gameplay.md multiplier table ("the daily gold") present them as player
   levers.
3. **Admin gold is not tracked as tester activity.** `game.rs::admin_request` AD_GOLD puts up to
   `protocol::admin::GOLD_MAX` (1,000,000) per request into the bank without setting `tester`.
   AD_ITEM, AD_GOD and AD_GIVE all set it. Admin gold is minted in the ledger but is not in econ
   `gold_made`, and the recipient stays in the player statistics.
4. **Ledger gap when offers move between characters.** In `World::move_purse`, which runs at
   `game.rs::enter` for every sibling character, `exchange::Exchange::hand_over` calls `fill` when
   the old character was paused (away 3 or more days) and the new one is not. Unlike
   `World::trade` and `World::set_online`, `move_purse` does not burn the `exchange.taxed` delta.
   That tax leaves holdings without a `gold_burned` entry, so `World::audit` should report a
   mismatch. I read this in the code but did not reproduce it. Separately, when the receiving
   character has no free offer slot, `hand_over` returns false and the remaining offers stay on
   the old character.
5. **Possible barter bait-and-switch (unverified).** `barter.rs::World::barter_finish` takes whatever
   sits in the offered pack slot and only `debug_assert`s that it matches the offer. The re-check
   in `barter_step` runs after the tick's commands. A MoveItem followed by BarterAccept in the same
   tick may swap or remove an item after the other side accepted. This needs a test.
6. **A server crash can undo a softcore death.** `fall_soft` sets no `save_now`; only a permadeath
   does (`game.rs::run`). A crash within the 20 s save window restores the destroyed pack and coins.
   That breaks directive section 3 ("not recoverable ... reconnecting") under "server interruption"
   (section 9), and gameplay.md lists that case as untested.
7. **Permadeath drops stay recoverable.** `fall_for_good` drops worn and carried items plus coins
   into PUBLIC bags that last 300 s (`PUBLIC_BAG_TTL`, not tunable, not persisted). Anyone can loot
   them, including the same player at level 1 via Potion of Recall (`mark_recall` runs at death).
   Directive section 4 says those items "are lost". Coins are burned only if the bag expires.
8. **Insurance vs the directive.** Insured pack items survive a softcore death (`fall_soft`).
   Directive section 3 says all unequipped items are lost, with no protected slots. Cover on worn
   items is used up in softcore although worn items are kept anyway. `town::insurance_cost` prices
   a resource/food stack as one unit (`price_in` of the stack code).
9. **Conversion is not gated server-side.** `World::switch_mode` checks Visitor, alive, in town
   and not already soft, with no Insurance Agent proximity check. `game.rs::act` ACT_MODE calls it
   directly; the "asked twice" confirmation lives only in the client. Only the `converted` flag is
   kept, with no dated history entry (directive section 8). Permadeath does not reset
   `Character.luck` or `food`.
10. **Market facts.**
    - Listing wipes rarity and enchantments (`town::plain` -> `item::plain_gear`), so value is
      destroyed.
    - There is one book per world process.
    - No transaction or price history exists; only guides, which drift (`Exchange::drift`).
    - There are no admin Market tools.
    - `World::restore_trade` silently drops any saved offer it cannot restore, together with its
      escrow.
    - `Book.last`/`volume` and `Exchange.traded`/`taxed` are in memory only.
    - Offers, buy limits and away time persist in each account's save line every 20 s, in a
      journalled batch.
11. **No mode segregation anywhere** in the Market, barter, bank, purse, shop or tax.
    `Character.soft` is read only for rewards, death, telemetry and display. This matches the
    directive, but no test covers Market trades across modes (gameplay.md).
12. **Docs vs code mismatches.**
    - economy.md stack prices 200/400/2500/800 vs `town::STACK_PRICES` [169,196,420,800].
    - Stale comments:
      - The death branch in `World::hurt_character_by` says "never any gold".
      - The town.rs module doc says carried coins drop in part and bank by themselves.
      - The barter.rs doc says "Gold is not traded".
      - The `item::GOLD_POUCH` doc says "1 to 100" (the code gives 1,000..100,000).
      - `item::KEYED_PACK_SLOTS` belongs to the superseded softcore design.
    - `journey::describe` prints the pass-points line twice.
13. **Telemetry attribution.**
    - Market tax lands in the econ bucket of whoever's command caused the match.
    - `econ.rs::World::gear_held` ignores gear in Market escrow and in bags.
    - `store::merge` (a one-time migration) sums the gold of duplicate character copies.
14. **Herb, ore and essence counters** (`inv[HERB/ORE/ESSENCE]`) are halved on every death in both
    modes and are never dropped or destroyed beyond that. Permadeath therefore keeps half of them.

## Values that could not be fixed to a number
- Gold Pouch yield per hour, and every other source's flow rate, depend on kill rates. The JSON
  gives odds and amounts only.
- The Market price of an item depends on players. Its seed is `town::price_in`, and `content/items.json`
  has no `value` overrides at this commit.
- Live knob values come from `tuning.cfg` (`server/src/dev.rs`), which is not in the repo. The JSON
  gives code defaults.
