# Monetization architecture (proposal only)

S48, 2026-12-15. Economy Architecture directive, task F. **This is a design proposal. Nothing
here is built, no price is set, and no payment provider is integrated.** Prices, pack sizes,
membership contents and season rewards are Austin's to decide; this document only describes
the machinery each offer would need and what the code already has.

Out of scope by the directive: paid randomized equipment (no loot boxes that contain gear or
anything that changes combat power by chance). Every paid offer below either grants a known,
listed thing or a fixed quantity of gold.

## What exists today (code, protocol 120)

| Piece | Where | State |
|---|---|---|
| Gold packs (6 cards, cents and gold amounts) | `town::GOLD_PACKS` (shared/src/town.rs), Esc menu Shop | **Placeholder.** The server refuses `TR_BUY_GOLD` with "Gold purchases are not open yet." unless started with `--free-gold`, which grants the gold for nothing (private tests). No payment backend. |
| Grant path | `Command::BuyGold` (kernel world.rs) | Visitors only; adds the pack's gold to the bank, counts it in `ledger.gold_minted`, and since S48 logs a `payment` line in `abuse.tsv` (and `payment_velocity` past 3 a day). There is no receipt, order id or idempotency key. |
| Premium battle pass | `journey::PASS_PRICE` = 10,000,000 gold, `OP_PASS_BUY` | Bought with in-game gold (burned). The doc comment says real money comes later with Steam (Austin, 2026-12-12). Free track 400K gold a month, premium 600K. |
| Login calendar | `journey::CALENDAR` | Free; 500K gold a month in daily steps. |
| Daily missions | `journey` | Free; 16,000 gold a day. |
| Membership, cosmetics, conveniences | none | No membership flag, no cosmetic item class, no account-level entitlement store. |
| Persistence | character save line (`persist.rs`; `journey=` extra field) | Journey state is saved per character. There is no account-level ledger of purchases. |
| Audit | `ledger.gold_minted`, `market-trades.tsv`, `economy.tsv`, `abuse.tsv` (S48) | Gold minting is counted but not attributed to an order. |

## Proposed model: entitlements

Every paid thing becomes an **entitlement**: a server-side record that an account owns
something, created only by the server after a payment provider confirms payment, and never
by a client message.

```
Entitlement {
    id:          u64,          // server-assigned, unique, never reused
    account:     AccountId,    // account-level, not character-level
    sku:         SkuId,        // what was bought (catalogue row, see below)
    kind:        Gold | Membership | PassSeason | Calendar | Cosmetic | Convenience,
    granted_at:  unix secs,
    expires_at:  Option<unix secs>,   // membership, season pass
    source:      Purchase { provider, order_id, amount_cents, currency } | Grant { admin, reason },
    state:       Active | Consumed | Expired | Revoked { reason, at },
}
```

- **SKU catalogue**: a data file (like `items.json`), not constants, so offers can change
  without a code change. Each row: id, kind, what it grants (gold amount, cosmetic item id,
  months, season id), display text, and whether it can be bought more than once. No prices in
  code: the price lives with the payment provider's product.
- **Account level**: entitlements belong to the account (`users.tsv` identity), and each
  character reads the ones that apply. Gold entitlements are consumed into one chosen
  character's bank, once.
- **Idempotency**: the provider's order id is a unique key. A second notification for the same
  order grants nothing. This replaces the current direct `BuyGold` grant.

## Server authority

- The client only asks to **start** a purchase (opens the provider's checkout). It never
  reports success. The grant comes from the server's provider callback (webhook or Steam
  microtransaction finalisation), verified with the provider's signature or API.
- The kernel stays deterministic: the server turns a confirmed entitlement into a kernel
  command (`BuyGold`-like, carrying the entitlement id) applied at a tick, so replays and the
  ledger see it like any other command. The kernel records `gold_minted` per entitlement.
- Membership and conveniences are read by the server when a character signs in and passed to
  the kernel as flags; the kernel never decides whether an account paid.
- Prices shown in the Shop come from the provider's catalogue (Steam shows its own prices),
  so `GoldPack.cents` would be removed or become display-only.

## Offers the directive names

| Offer | Entitlement kind | Needs | Notes |
|---|---|---|---|
| Direct gold purchase | Gold (consumed) | provider, entitlement store, per-order grant command | The $1 : 1M gold baseline (docs/economy.md) is the reference rate; pack sizes are Austin's. Purchased gold is ordinary gold once in a bank (tradeable), so chargebacks need the reversal rules below. |
| Monthly membership | Membership (expires) | expiry, renewal callbacks, sign-in flag | Contents undecided. Must not sell combat power. Candidates: conveniences below, calendar bonus row. |
| Premium seasonal battle pass | PassSeason (expires at season end) | season id in `journey`, account-level flag | Today bought with 10M gold. A real-money path would grant `premium = true` for the season; the gold path could stay as an alternative. |
| Daily reward calendars | Calendar (per month) | a second calendar track | Today's calendar is free. A paid track would sit beside it, not replace it. |
| Guaranteed cosmetics | Cosmetic (permanent) | a cosmetic item class with no stats, a wardrobe, art | Nothing exists. Cosmetics must be listed, fixed items (no random rolls). Whether they can be traded on the Market is a decision (tradeable cosmetics turn real money into gold through the Market). |
| Account conveniences | Convenience (permanent or expiring) | per-feature checks | Examples in the code today that are paid with gold: bank expansions (`VAULT_UPGRADE_PRICE`), Market offer slots (`OFFER_SLOTS`). Selling these for money changes gold sinks; see "Interaction with the gold economy". |

## Fraud, chargebacks and refunds

- **Chargeback / refund** marks the entitlement `Revoked`. For unconsumed entitlements that is
  enough. For consumed gold the options are (decision for Austin):
  1. Debit the gold back from the account, allowing a negative balance that blocks Market
     buying until repaid.
  2. Debit what is left and flag the account; ban on repeat.
  3. Ban outright.
  The Market makes purchased gold leave the account quickly, so option 1 or 2 needs
  `abuse.tsv`'s transfer history to see where it went.
- **Velocity**: S48's telemetry already logs every grant (`payment`) and more than 3 in a day
  (`payment_velocity`). A real backend would add provider risk scores and a per-account daily
  cap.
- **New-account transfers**: `new_transfer` (a character under level 10 receiving more than
  1M gold of value in one trade or barter) and `one_sided` (repeated gifts between the same two
  characters) are the signals for gold being moved out after a stolen-card purchase.
- **Account sharing and resale** are out of scope for the telemetry; they need the account
  system.

## Audit trail

- `entitlements.tsv` (append-only, one line per state change): unix time, entitlement id,
  account, sku, kind, state, provider, order id, amount and currency (from the provider), gold
  granted, character consumed into, admin and reason for grants and revocations.
- The kernel's `ledger.gold_minted` gains a split: purchased gold vs gameplay gold, so
  `World::audit` can still prove conservation and the economy log can show the purchased share.
- Reconciliation: a daily job compares provider settlement reports with `entitlements.tsv`.
- Admin grants (compensation, tests) go through the same table with `source = Grant`, never by
  editing saves.

## Interaction with the gold economy (for Austin's decisions)

- Purchased gold enters through the same bank as gameplay gold. With the measured gameplay
  faucets (docs/gold-generation-model.md: about 46,000 gold a day from time-gated sources and
  about 0.1 gold a kill from Gold Pouches), one 1M-gold dollar equals roughly 22 days of an
  active player's free time-gated gold. That ratio decides how much purchased gold moves
  Market prices.
- Selling conveniences that are gold sinks today (bank slots, offer slots, the premium pass)
  removes those sinks for paying players. Each such offer should be listed with the sink it
  replaces.
- The premium pass costs 10M gold today, so it already converts purchased gold into a season
  of rewards at the baseline rate of $10.

## What would have to be built (order of work)

1. Account-level entitlement store and `entitlements.tsv` (server only; no protocol change).
2. Provider integration (Steam microtransactions are the stated plan) and the callback that
   creates entitlements.
3. Kernel grant command carrying an entitlement id; ledger split (protocol bump: new command).
4. Replace `--free-gold` direct grants with admin `Grant` entitlements for tests.
5. Membership and season flags at sign-in; cosmetic item class and wardrobe (content, art).
6. Chargeback handling per Austin's chosen option; reconciliation job.

## Decisions only Austin can make

- Which offers to sell at all, their contents and prices (none are set here).
- Whether cosmetics and purchased conveniences can be traded on the Market.
- Chargeback policy for gold already spent (options 1-3 above).
- Whether the premium pass keeps a gold price beside a money price.
- Whether a membership exists and what it may contain without selling power.
