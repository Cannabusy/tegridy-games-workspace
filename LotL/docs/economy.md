# Economy

Checked against the code on 2026-12-12 (commit `8fd6b42`). Austin's economy rules are in
[vision-and-rules.md](vision-and-rules.md#economy). **Two threads are changing this area right
now** (stackable gold coins with repricing; death costs removed); update this file when they land.

## Gold

- One currency, **account-wide**. Held as a number per character (`Character::gold` carried,
  `bank` banked); the account's characters' gold, bank, offers, pets and stations are moved to
  whichever character joins (`World::move_purse`). The HUD's top-left counter shows the total.
- **Sources** (the only ones):
  - Real money: Esc > Shop > Purchase Gold, six packs (`town::GOLD_PACKS`): $5 = 500, $10 =
    1,050, $20 = 2,200, $40 = 4,600, $60 = 7,200, $100 = 13,000 (so roughly **1 gold = 1 US
    cent**). **No payment backend yet**: `TR_BUY_GOLD` mints the gold, and only on servers
    started with `--free-gold` (local yes, live VPS no).
  - Market sales to other players.
  - The login calendar: 25 gold a day for logging in (once per account per UTC day,
    `data/<world>/daily.tsv`), more on days 14 and 28 (`journey::calendar_reward`).
  - Daily missions: 15 gold each, 30 for finishing all three (`journey::MISSION_GOLD`, `BONUS`).
  - Battle pass tiers: some free and premium tiers pay gold (`journey::pass_reward`).
  - Gold Pouch item (1 in 500,000 kills, 1-100 gold into the bank).
  - 300 starting gold once per account (`START_GOLD`).
- **Never** from kills of any kind, by anyone.
- **Sinks**: the premium battle pass (1,000 gold a month, `journey::PASS_PRICE`), Market tax, bank upgrades, Shop purchases, pet services, enchanting rerolls, and
  (to be removed) death losses and repair fees.
- **Planned (in progress)**: gold as a **stackable coin item** in inventory (OSRS-style
  amounts: under 100K yellow, 100K-9,999K white "K", 10M+ green "M"; coin icon by stack size,
  over 1M the biggest pile from Austin's coin icons), HUD keeps the account total. Gold is
  still not tradeable player-to-player unless it becomes an item, then it trades like one.

## Bank (hideout chest, `World::vaults`)

- Starts at 8 slots, +8 per upgrade up to 160: 500 gold (burned) or a Bank Expansion token.
  Full `Gear` values, so enchantments survive.
- Drag between bank and sidebar; drag bank gear onto the Gear tab to wear it (`VaultWear`).
  Toolbar: search, filters (All/Gear/Keys/Materials/Other), Sort. Materials and consumables
  stack to 999 in the bank too.

## Shop (Pocket Dim, south-west)

- Sells **everything** plain (`town::shop_catalogue`): potions, tinctures, every weapon /
  ability / armour / ring of every tier for every class (My class / All classes toggle), every
  non-legendary key, the Bank Expansion. Not: Gold Pouch, eggs, materials.
- Prices (`town::shop_cost`): gear and rings 2x their worth, keys 1.5x, potions 25, tinctures
  120, bank expansion 750. Always above the Market default. Up to 100 consumables at a time.
- **Never buys** anything.

## Market (Pocket Dim, east; `kernel/src/exchange.rs`)

After the OSRS Grand Exchange:

- 12 offer slots per account. Buy and sell offers match best price first, then oldest, at the
  price of the offer that was there first; your own offers match each other. Escrow on placing;
  offers trade while you are offline; collect takings and change from the slot; abort refunds.
- **Tax**: sellers pay 2% per item, rounded down, none under 50 gold, capped at 5M; burned.
- **Plain listings**: gear loses rarity and enchantments when listed (`item::plain_gear` keeps
  base id and weapon variant), so listings stack.
- **Guide price** per item (`Exchange::guides`): seeded at its default worth, each trade pulls
  it 1/10 toward the price (max 5%), every 5 min drifts up to 2% toward the side with more
  waiting and 1/50 back toward the default, clamped 1/4..4x. Saved in `data/<world>/guides.tsv`.
- **Buy limits** per character per item per 4 h (`town::buy_limit`: gear 8, keys 25, eggs 10,
  materials 2,000...).
- **Paused offers**: offers of someone offline 3 days are skipped until they return.
- Stackable commodities: herbs, ore, essence, health potions (`town::STACKABLE`); pet eggs by
  rarity (`town::egg_code`, "Eggs" tab).
- **Residents only sell** (Austin 2026-12-12: the kernel refuses a resident buy offer), at the
  guide price: materials, potions, spare realm loot, keys, eggs. They never buy gear; they wear
  the best of their own realm loot.

## Default prices today (`shared/src/town.rs` `default_price`)

| Thing | Worth (gold) |
|---|---|
| Herb / Ore / Essence / Potion | 5 / 10 / 50 / 20 |
| Weapons T0..T6 | 40, 200, 700, 1,800, 4,000, 8,000, 15,000 |
| Abilities and armour | 4/5 of the weapon of their tier |
| Rings T0..T3 | 300, 1,200, 3,500, 9,000 |
| Rarity multiplier | Common 100%, Uncommon 150%, Rare 250%, Legendary 400%; x2 for a unique |
| Keys | 100 x tier², x1.5 if monsters never drop that dungeon's portal |
| Gold Pouch / Bank Expansion | 60 / 50,000 |
| Eggs | 4/5 of the incubator price (150 / 450 / 1,200 / 3,000 / 7,500 by rarity) |

At ~1 cent a gold, a T6 weapon is worth ~$150 and costs ~$300 in the Shop. Austin
(2026-12-12) wants **every price redone** so ordinary items cost a reasonable amount of real
money (OSRS/RotMG as reference, a GE-tracker-style live price history as the reference sheet),
leaving room for genuinely rare, expensive items. In progress with the coin-item work.

## Player-to-player trading (`kernel/src/barter.rs`, `client/src/barter.rs`)

- Pocket Dim only, players only. Right-click a player (or a name in chat) > Trade; the other
  gets a purple chat line and a card (30 s). Ask from up to 16 tiles; the trade opens within 3.
- 12 slots each side, **items only, no gold**. Any change clears both accepts; changed items
  pulse red; accept is greyed 1.5 s after the other side changes and names the revision it saw.
  Both accept, then everything swaps at once or not at all.
- Ends if more than 3 tiles apart, leaving Pocket Dim, logout, death or decline.
- Nothing is minted or burned (tests in `kernel/tests/barter.rs`).

## The ledger

Every mint and burn goes through `World::ledger`; tests audit gold and goods on every step.
Any new gold source, sink or item flow (coins, missions, battle pass, permadeath drops) must
use it and be covered by the audit tests.
