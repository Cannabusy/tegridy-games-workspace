# Economy

Checked against the code on 2026-12-12 (gold-as-coins and repricing). Austin's economy rules are in
[vision-and-rules.md](vision-and-rules.md#economy).

## Gold is coins (2026-12-12)

- One currency, **account-wide**, and since 2026-12-12 an **item**: `item::COINS` (base id
  250, slot `item::COIN`), one stack holding up to `item::COIN_MAX` (2,147,483,647). The amount
  is every bit above the base id (`item::coins(n)`, `item::coins_of(g)`).
- **Where gold lives**: coin stacks in the pack (carried), and the bank's own coin stack
  (`Character::bank`), drawn as a slot of its own above the bank's grid that takes no bank
  room. Coins never take a bank slot.
- **Spending** (`Character::pay`): the bank first, then the pack's coins. `Character::purse()`
  is both. Gold coming in (Market takings, daily reward, bought packs) goes to the bank; a Gold
  Pouch opens into the pack.
- **Moving it**: at the chest, drag a pack coin stack onto the bank (`Vault { into_bank }`) or
  take coins out with the 1K/10K/100K/1M/All buttons, drag, or double-click (`TR_COINS` ->
  `Command::BankCoins`). Two stacks dropped together merge. Coins can't be put on the ground.
- **Account purse**: when a character joins, its siblings' bank and carried coins all go to
  its bank (`World::move_purse`), so the playing character holds the whole account's gold.
  The HUD counter shows `purse()` (sent as a u64, protocol 39).
- **Labels** (`item::coin_label`, Austin): under 100,000 as is in yellow; 100K-9,999K white;
  10M+ green "M". Same rule on the HUD counter. **Icons** (`item::coin_look`, Austin's art in
  `art-src/coins`, `tools/make_props.py --coins-only`): one coin under 100, then piles at 100,
  10K, 100K, and the big heap from 1M.
- **Splitting**: right-click a carried stack: split off half, 1K, 10K, 100K, 1M or 10M into a
  free pack slot (`ACT_SPLIT`, `Command::SplitCoins`), or offer it whole on an open trade.
- **Player trades**: coins trade like any item, a stack at a time (split one to give an exact
  amount). Received coins join the carried stack.
- **Death**: costs no gold (no carried-gold loss, no repair fee). A permadeath (any level since 2026-12-13) drops
  the carried coins with the rest of the pack into public bags; the bank's coins are safe.
  Coins in a bag that runs out are burned in the ledger.
- **Old saves** (no `econ=2` field): carried gold is banked and every amount (bank, offer
  prices, takings) multiplied by `town::GOLD_SCALE` (1,000) as they load (`persist::migrate_economy`).
  `guides.tsv` keeps its prices; they drift back toward the new defaults.

### Sources (the only ones)

- Real money: Esc > Shop > Purchase Gold (`town::GOLD_PACKS`): $5 = 5M, $10 = 10.5M, $20 =
  22M, $40 = 46M, $60 = 72M, $100 = 130M (**1M gold is about $1**, like OSRS). **No payment
  backend yet**: `TR_BUY_GOLD` mints the gold, only on servers started with `--free-gold`.
- Market sales to other players.
- The login calendar: 500K gold a month (15K a day, more on days 14 and 28; once per account
  per UTC day, `data/<world>/daily.tsv`, `journey::calendar_reward`). The battle pass: 1M a
  month (400K free, 600K premium).
- **Gold labels** (Austin 2026-12-13): every amount on show is short, `item::short_gold` (2.5K,
  160K, 1.25M, 418M), through `trade::gold_text`. Exact numbers stay only where they matter:
  the coin stack's tooltip, the bank's total line and a Market quantity/price being typed.
- Daily missions: 4K gold each, 4K more for finishing all three, at most ~500K a month (Austin 2026-12-13; `journey::MISSION_GOLD`,
  `BONUS`); battle pass tiers pay gold too (`journey::pass_reward`). All through
  `World::give_reward` (into the bank).
- Gold Pouch (1 in 500,000 kills): 1,000-100,000 coins into the pack.
- The starter kit (the Renegade Keep key, and start gold when the knob is above 0) comes once
  per account, kept as `kit=1` in the account file (SEC-01, 2026-12-19; D-PRR-08 for Austin).
  Every character still starts with T0 gear and potions.
- No starting gold (`START_GOLD` 0, Austin 2026-12-13): gold comes from lucky drops sold on the Market, the boss and battle-pass grind, and the small login-calendar bonuses; it should feel worth buying with real money.
- **Never** from kills.

Gifts and sinks (daily, start, pouch, bank slots, pet and enchanting fees) are Austin's old
numbers times `town::GOLD_SCALE`; item worths have their own table below.

**Sinks**: the premium battle pass (10M a month, about $10, `journey::PASS_PRICE`), Market tax, bank upgrades, Shop purchases, pet services, enchanting rerolls, insurance (15% of an item's stock value per death covered, `town::insurance_cost`).

## Bank (hideout chest, `World::vaults`)

- Starts at 8 slots, +8 per upgrade up to 420 (the last step +4; raised from 160 by Austin 2026-12-19, existing banks keep their size): 500,000 gold (burned) or a Bank Expansion token.
  Full `Gear` values, so enchantments survive.
- Drag between bank and sidebar; drag bank gear onto the Gear tab to wear it (`VaultWear`).
  Toolbar: search, filters (All/Gear/Keys/Materials/Other), Sort. Materials and consumables
  stack to 999 in the bank too.

## Shop (Pocket Dim, south-west)

- Sells **everything** plain (`town::shop_catalogue`): potions, tinctures, every weapon /
  ability / armour / ring of every tier for every class (My class / All classes toggle), every
  non-legendary key, the Bank Expansion. Not: Gold Pouch, eggs, materials.
- The Shop sells tiered equipment from T0 to T3 only (`town::SHOP_GEAR_MAX_TIER`, Austin 2026-12-14) and never Untiered items; consumables and utility goods are unchanged, and so are prices. Every price is capped at `VALUE_CAP` (2B; the legacy cap on default worths, `MAX_PRICE` until S48).
- Prices (`town::shop_cost`): gear and rings 2x their worth, keys 1.5x, potions 1,000,
  tinctures 5,000, bank expansion 750,000. Always above the Market default. Up to 100 consumables at a time.
- **Never buys** anything.

## Market (Pocket Dim, east; `kernel/src/exchange.rs`)

After the OSRS Grand Exchange:

- 12 offer slots per account. Buy and sell offers match best price first, then oldest, at the
  price of the offer that was there first; your own offers never match each other, nor those of another character of your account (REV-046, 2026-12-16: a self-trade moved the guide). Escrow on placing;
  offers trade while you are offline; collect takings and change from the slot; abort refunds.
- **Tax**: sellers pay 2% per item, rounded down, none under 50 gold, capped at 5M; burned.
- **Plain listings**: gear loses rarity and enchantments when listed (`item::plain_gear` keeps
  base id and weapon variant), so listings stack.
- **Guide price** per item (`Exchange::guides`): seeded at its default worth, each trade pulls
  it 1/10 toward the price (max 5%), every 5 min drifts up to 2% toward the side with more
  waiting and 1/50 back toward the default, clamped 1/4..4x. Saved in `data/<world>/guides.tsv`. The guide is advice only: it never
  limits the price a player asks or bids (test `guide_prices_never_limit_player_prices`). The
  1/4..4x band is live; `--guide-unbounded` (server flag, off by default, S48 candidate) lets
  the guide follow trades without it (`Exchange::guide_unbounded`).
- **Price limit** (S48, 2026-12-15): `town::MAX_PRICE` = `i64::MAX / MAX_QTY` =
  922,337,203,685,477 gold each, the largest price whose total for a full offer fits in 64-bit
  gold; it was 2,000,000,000, a leftover of the old 32-bit wire. Arithmetic on totals and tax
  is checked or saturating. Coin stacks stay capped at `item::COIN_MAX` (2^31-1, technical);
  default worths stay capped at `town::VALUE_CAP` (2B, a content decision). A world rolled
  back to protocol 119 reads offers above 2B as closed and refunds them.
- **Trade history** (S48): `Exchange::history`, per code: trades, units, gold, low, high,
  last (`pricing::TradeStats`), in memory; the server's `market-prices.tsv` is the lasting copy.
- **Buy limits**: none. Gear has been unlimited since 2026-12-14 (Austin's ruling in the
  stability pass) and every other category since 2026-12-15 (Protocol 107 completion review,
  section 9, S34): `town::buy_limit` returns no limit for anything. The per-account window
  machinery below stays in the code, unused. The counts move with the account's purse (`Exchange::move_limits` from
  `World::move_purse`), so a new or other character never gets fresh room (Austin 2026-12-13:
  limits were bypassed by making a character, buying, banking, deleting).
- **Paused offers**: offers of someone offline 3 days are skipped until they return.
- Stackable commodities: herbs, ore, essence, health potions (`town::STACKABLE`); pet eggs by
  rarity (`town::egg_code`, "Eggs" tab).
- **Residents only sell** (Austin 2026-12-12: the kernel refuses a resident buy offer), at the
  guide price: materials, potions, spare realm loot, keys, eggs. They never buy gear; they wear
  the best of their own realm loot.

## Pricing layers (`shared/src/pricing.rs`, S48 2026-12-15)

Prices are kept as separate layers so one can change without the others (Economy
Architecture directive): base value (`base_value`), individual equipment value with rarity and
unique enchantments (`equipment_value`), the Market's initial guide (`initial_guide`, from an
optional per-item override), the NPC purchase price (`npc_purchase_price` = Shop price), the
NPC sell value (`npc_sell_value`: none, the Shop never buys), the current market guide
(`Exchange::guides`), historical trade stats (`Exchange::history`) and acquisition and utility
inputs (`valuation_inputs`: tier, class eligibility, acquisition class, set, renewable).
`World::valuation(code)` returns them together. With no overrides every layer equals the price
before S48 (unit tests).

**Guide overrides**: an `items.json` row may carry `"guide": <gold>` (1..`MAX_PRICE`). It sets
only the Market's starting guide for that item (scaled by rarity for gear); the Shop price,
insurance and reference worth keep coming from `"value"`. No row sets one (the table is empty).
`"value"` must be 0..`VALUE_CAP`.

## Gold baseline and targets (S48)

$1 = 1,000,000 gold (`pricing::GOLD_PER_DOLLAR`). Organic gold targets per active hour by
stage are reporting data in `pricing::GOLD_TARGETS`; the model and measurements are in
[gold-generation-model.md](gold-generation-model.md). Monetization proposals:
[monetization-architecture.md](monetization-architecture.md). Plain-listing review:
[market-normalization-review.md](market-normalization-review.md). Abuse telemetry and the
residents' own counters: [economy-config.md](economy-config.md).

## Default prices (`shared/src/town.rs` `default_price`, 2026-12-12 scale)

| Thing | Worth (gold) | About |
|---|---|---|
| Herb / Ore / Essence / Potion | 200 / 400 / 2,500 / 800 | fractions of a cent |
| Tinctures | 4,000 (shop 5,000) | |
| Weapons T0..T6 | 1K, 6K, 30K, 120K, 400K, 1.2M, 3.5M | up to $3.50 |
| Weapons T7..T10, UT (2026-12-13, Claude's first pass) | 8M, 18M, 40M, 90M; UT 250M | up to $90 / $250 |
| Rings T4, T5 (Platinum, Mythril) | 5M, 15M | |
| Abilities and armour | 4/5 of the weapon of their tier | |
| Rings T0..T3 | 8K, 50K, 300K, 1.5M | |
| Rarity multiplier | Common 1x, Uncommon 2x, Rare 5x, Legendary 20x, Divine 100x; x3 for a unique | a Divine unique T6 weapon ~1B ($1,000); every default worth is capped at `VALUE_CAP` 2B |
| Keys | 5,000 x tier², x1.5 if monsters never drop that dungeon's portal | |
| Elixirs | 250,000 | |
| Gold Pouch / Bank Expansion | 50,500 / 500,000 | |
| Eggs | 4/5 of the incubator price (30K / 100K / 400K / 1.5M / 6M by rarity) | |

The Shop asks 2x for gear (a plain T6 weapon is 7M, about $7). Wide on purpose: plain gear is
cheap in real money, rare rolls are where the wealth is. No price-history page (Austin,
2026-12-12: not needed).

## Both modes, one economy (Austin, 2026-12-15)

Permadeath and Softcore characters share every economic path: the Market (one book, the same
2% tax), direct trades, an account's bank, vault, purse and Market offers across its characters
of either mode, and the Shop at the same prices. This is intentional (directives of 2026-12-15:
"Preserve unrestricted cross-mode trading and shared economic access"; "Treat the absence of
economic segregation as intentional, not a defect"); third-party trading is not a defect
either. Protection is aimed at duplication, exploits, account theft, fraudulent payment and
unauthorised currency creation. Regression tests: `crates/kernel/tests/cross_mode.rs` (S47).
Telemetry still counts each mode apart (`econ.rs`), residents and testers left out.

## Player-to-player trading (`kernel/src/barter.rs`, `client/src/barter.rs`)

- Pocket Dim only, players only. Right-click a player (or a name in chat) > Trade; the other
  gets a purple chat line and a card (30 s). Ask from up to 16 tiles; the trade opens within 3.
- 12 slots each side, items only; coins are items, so stacks of them trade too. Any change clears both accepts; changed items
  pulse red; accept is greyed 1.5 s after the other side changes and names the revision it saw.
  Both accept, then everything swaps at once or not at all.
- Ends if more than 3 tiles apart, leaving Pocket Dim, logout, death or decline.
- Nothing is minted or burned (tests in `kernel/tests/barter.rs`).

## The ledger

Every mint and burn goes through `World::ledger`; tests audit gold and goods on every step.
The audit counts coins in packs, the bank, offers and bags on the ground. Any new gold source,
sink or item flow (missions, battle pass) must
use it and be covered by the audit tests.

Eggs and pets have their own section of the ledger since 2026-12-15 (S46, `Ledger::eggs`,
`kernel/src/pet_econ.rs`): made, restored, hatched, lost, destroyed and evicted by rarity,
checked by `World::pet_audit`. Their flows are in `economy.tsv` (31 columns after the
others, with `resident` and `tester` rows of their own): see
[economy-config.md](economy-config.md#egg-and-pet-columns-kernelsrcpet_econrs-since-2026-12-15-s46).
