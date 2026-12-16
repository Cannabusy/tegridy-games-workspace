# Market normalization review (S48, 2026-12-15)

Austin's Economy Architecture directive (2026-12-15), "Market normalization": review the
behaviour that removes both rarity and enchantments when equipment is listed; evaluate the
alternative that keeps identity, tier and rarity and removes only enchantments, with a
separate order book per rarity and no enchantment-specific listings; keep direct trading of
enchanted equipment; and report migration, UI, save compatibility and escrow **before** any
change. **Nothing was changed.** This is the report. No prototype was built: the change
touches the Offer handler, restore, collect, the guide file and the client's sell screen
together, so a switch would not be isolated or cheap (see "Size of the change").

References are `file:line` at commit S48 (protocol 120); symbols are given too, since lines move.

## 1. What happens today

| Step | Where | What it does |
|---|---|---|
| The listing code | `crates/shared/src/town.rs:403` `town::plain` | Gear becomes `item::plain_gear`; a material stack its stackable code; ores, ingots and fish the item itself; anything else as is |
| Stripping | `crates/shared/src/item.rs:1103` `item::plain_gear` | Keeps the base id (design), the weapon variant and the tier byte (`EXT_MASK`); drops the rarity bits (bits 8-9 and 32) and every enchantment |
| A sell offer | `crates/kernel/src/world.rs:6191` `Command::Offer`, `:6199` | The code is made plain first; `:6257` any pack item whose plain code matches will do; `:6261` the one offered first, then the lowest rarity; the item is taken out of the pack (escrow) and **its rarity, enchantments and instance id are gone** |
| The book | `crates/kernel/src/exchange.rs` `Exchange::place`, `books: BTreeMap<u64, Book>` | One book per plain code: every rarity of a design trades in one book at one price |
| A buy offer | same handler | Buys the plain code; what is collected is a plain (Common, unenchanted) piece |
| Collecting | `crates/kernel/src/world.rs:6277` `Command::Collect`, `:6315` | The plain code goes into the pack; `copies.rs:267` `settle_instances` gives it a new instance id |
| Guide prices | `world.rs:6386` `restore_guides`, `exchange.rs:364` | One guide per plain code; `guides.tsv` keys are plain codes |
| A restart | `exchange.rs:391` `Exchange::restore` (`plain(o.code)`), `world.rs:2301`, `:2339` `pay_out_offer` | A saved offer is read back under its plain code; an offer paid out returns plain pieces |
| Saves | `exchange.rs:534` `offer_text` | `code:buy:qty:done:price:value:gold:items:aborted`, the code as decimal u64 |
| Client | `crates/client/src/trade.rs:415` `sell_from_pack`, `:1040` sell list, `:73` held count, `:1187` the warning "Enchantments are wiped when listed." | The client lists the plain code and warns when the pack holds an enchanted copy |
| Direct trades | `crates/kernel/src/barter.rs` `barter_finish` | The full `Gear` changes hands: rarity and enchantments kept (not affected by any of this) |

**Found while reviewing (not changed, reported):** residents price their listings by the item
they list, not by what the listing is. `brain.rs:721` asks `Senses::price` (`world.rs:6694`,
`World::guide`) for the pack item's own code; the Market keeps guides only for plain codes,
so an enchanted copy falls back to its own stock worth, rarity included (Legendary 20x,
Divine 100x, unique x3). The listing itself is plain. So a resident's Legendary-rolled sword
is listed as a plain sword at twenty times the plain guide, where no player will buy it, and
holds one of the resident's offer slots. It changes no player's price and creates no value;
it does make resident supply of rare-rolled drops effectively absent. Under the alternative
below this mismatch disappears (the listing would carry the rarity the price assumes). Today
it could be fixed on its own by pricing `town::plain(code)`; that is a live change to resident
behaviour and is left for Austin.

## 2. The proposed alternative

Keep the design (identity), tier (and weapon variant) and **rarity**; strip **only**
enchantments. One order book per (design, variant, tier byte, rarity): five books per design
(Common, Uncommon, Rare, Legendary, Divine). No listing ever names an enchantment. Direct
trading of enchanted equipment stays exactly as it is.

Mechanically it is one new function, `town::listing(code)`, which is `plain_gear(g)` with the
rarity bits put back (`(g & (3 << 8 | 1 << 32))`), used everywhere `town::plain` is used for
gear today. Because `Exchange` keys books and guides by the code, separate books per rarity
follow with no change to the matching engine.

### What changes for each part

| Part | Today | Proposed | Work |
|---|---|---|---|
| Listing code | design + variant + tier byte | + rarity bits | `town::listing`; every gear `town::plain` call site above (kernel 6, client 4, server tests 1) |
| Books | one per design | one per design and rarity (x5) | none in `exchange.rs`; the board shows up to five rows per design |
| Matching | any rarity of a design fills | only the same rarity fills; a buyer wanting "Rare or better" places separate offers | none |
| "Any of this item will do" (`world.rs:6257`) | lowest rarity first | the same rarity, unenchanted copies first (so a player who has two keeps the enchanted one) | sort key |
| Escrow | the item is taken and its enchantments destroyed | the same: the offer holds a count of one code, so enchantments are still destroyed at listing; rarity is kept in the code | none |
| What a buyer collects | a Common piece | a piece of the listed rarity, unenchanted, with a new instance id | none |
| Guide prices | one per design | one per design and rarity; a rarity's initial guide is the design's guide times `RARITY_PRICE_PCT` (`pricing::initial_guide` already does this for a rarity code) | none in pricing; `guides.tsv` gains rows |
| Tax | 2% per item, capped at 5M per item | the same; dearer rarities reach the cap sooner | none (a decision whether the cap should stay) |
| Residents | list rare drops plain at their rarity's price (finding above) | list them in their rarity's book at that price, which is consistent | none |
| Instance ids | end at listing, new at collect | the same | none |
| Direct trades | full item | full item | none |

### Save compatibility and migration

- **No data migration is needed.** Every saved offer today holds a plain code, which is
  rarity 0: under the new rule it is the Common book's offer, and that is what its escrow
  holds (the rarity was destroyed when it was listed). Buy offers for a plain code buy
  Common pieces, as they did.
- `guides.tsv` rows are plain codes: they become the Common book's guide, unchanged.
- **Offer restoration** must use `town::listing` in `Exchange::restore` (`exchange.rs:391`),
  `World::restore_trade` (`world.rs:2301`), `pay_out_offer` (`world.rs:2339`) and
  `restore_guides` (`world.rs:6386`); with `town::plain` left in any of them, a Rare offer
  would be read back as Common after a restart (a silent loss). The persist audit test
  (`server/src/persist.rs:391`) must list one code per rarity.
- **Rollback** (Austin keeps rollback builds): a build from before the change reads a Rare
  offer's code through `town::plain` and puts it in the Common book. Nothing is lost from the
  ledger, but the rarity of every listed piece is. So either the change ships with a note that
  rolling back past it strips listed rarities, or the rollback build first gets the same
  `restore` change (a point release that only reads rarity listings).
- No wire change: codes are already full 64-bit `Gear` values on the wire (`TradeReq.code`,
  `QuoteRec.code`, `OfferRec.code`). A shared-rule change, so a protocol bump.

### UI implications

- The Market search and the sell list (`trade.rs:1040`) show one row per rarity a player
  holds; the buy screen needs a rarity picker (five chips, coloured like the item frames) and
  shows that rarity's guide, last price and book.
- The warning `trade.rs:1187` becomes "Enchantments are wiped when listed; rarity is kept."
- Offer slots and the board show the rarity frame colour.
- Selling: `sell_from_pack` lists the clicked piece's rarity; "All" counts only that rarity.

### Size of the change and why no prototype

About 12 call sites across kernel, client and server, one new shared function, the client's
rarity picker, the board's rows, and tests (one per rarity book, restore round trip, rollback
behaviour, resident listings). A switch that is off by default would have to thread through
restore and collect and the guide file, so an "off" world could still meet rarity-keyed
offers written by an "on" world. That is not isolated, so no prototype is built until Austin
decides.

## 3. Decisions for Austin

1. **Adopt rarity-keyed books?** The figure that decides it: how much rarity is worth. At
   today's stock values a Legendary piece is reckoned at 20x and a Divine at 100x its plain
   worth (`town::RARITY_PRICE_PCT`), and all of that is destroyed by listing today; players
   who want to sell a rolled piece must barter.
2. **If adopted: the rollback note or a reader-only point release** (above).
3. **The resident pricing mismatch** (section 1): fix on its own now (price the plain code),
   or let the new books fix it.
4. **The 5M tax cap per item**: with rarity books, Divine pieces trade far above it.

## 4. Coordinated migration plan (DR-02, protocol 127)

Austin approved the direction on 2026-12-16 at 14:56 UTC. He asked for one coordinated migration
plan at 15:09 UTC. Stream A approved the format with changes A-E; they are folded in below. Stream
A has priority on persistence, protocol and server authority. Stream A agreed to this plan at
15:12 UTC. It owns the rollback check, and its loot-bag save (D4, an additive `bags=` field) rides
the same private release.

**One release, protocol 127.** It carries:
- Market rarity, behind `--market-rarity` (off);
- the D2 material unit-price fix;
- the uncapped-guide candidate flag (off);
- any compatible change stream A has waiting.

Nothing is activated by the release itself.

**Existing listings.** Nothing is converted or destroyed.
- Every open offer today holds a plain code, which is rarity 0. It stays in the Common book with
  the same escrow, count, price and owner.
- Items listed before this release already lost their rarity when they were listed (live rule
  since the Market began). That cannot be undone, and this release does not touch it.
- `guides.tsv` plain rows stay the Common guides. The D2 fix only changes the default for rows
  with no live guide, so live guides are never overwritten.

**Server authority.**
- With the flag on, the Offer handler takes the listing code from the escrowed pack item
  (`town::listing` of the piece actually taken), never from the client's code.
- With the flag off, it uses `town::plain` exactly as live does.
- Resident listings at rarity books sit behind the same flag.

**Backward compatibility.**
- These read rarity-keyed codes in every build from 127 on, whatever the flag:
  - `Exchange::restore`, `World::restore_trade`, `pay_out_offer`, `collect` and
    `restore_guides` use `town::listing` unconditionally;
  - an offer written while the flag was on reads back correctly after the flag is turned off.
- The save format is unchanged, because codes are already 64-bit.
- market-trades and market-stats rows get rarity as their last column. A row without it reads as
  Common, so old logs and reports still parse.
- If the client must learn the flag, that is one bit in an existing message inside the 127 bump.
  The 127 bump also keeps clients older than 127 out.

**Rollback and recovery.**
1. The first rollback is to turn the flag off, not to swap the binary. Open rarity offers stay in
   their books with their rarity. Their sellers can abort and collect them (a Rare piece comes
   back). No new rarity offers or rarity bids are made, so they fill again only once the flag is
   back on. This is tested in `a_rare_offer_reads_back_rare_with_the_switch_off`.
2. Rolling the binary back to 126 is safe only while the flag has never been on: until then no
   rarity code exists. After the flag has been on, a 126 build would read a Rare offer as Common.
   So the release workflow's rollback step runs `server --rollback-check` with the 127 binary
   (stream A builds it). The check reads the saved offers and exits 1 if any code carries rarity
   bits. Recovery is then the backup the release keeps, not a conversion.
3. A listed piece is traced through the market-trades rows (with the new rarity column) and the
   saved offers. items.log records gear instance events, not each escrowed code.

**Tests before the reviewer can pass it** (stream A's C and D included):
- one book per rarity;
- flag off behaves exactly like live (golden test against current matching);
- flag on: the client cannot forge a rarity it did not escrow;
- instance ids: a listed Rare retires its id at escrow, and exactly one new id appears at collect.
  This also holds for a double collect in one tick, a disconnect and reconnect, and a full pack
  (the goods stay in the offer);
- a Rare offer survives a real save-text restart, and a world hand-over and back;
- a flag on → off → restart round trip;
- old market-trades rows without the column;
- the persist audit lists one code per rarity;
- D2 prices with a live guide present (kept) and absent (fixed default).

**Client** (stream C reviews the screens):
- a rarity picker on buy;
- rarity frames on offers and the board;
- before listing an enchanted piece, the confirmation "Enchantments will be removed. Rarity is
  kept."

Built by stream C (2026-12-16, client only, no protocol change; everything below shows only
when the world sends `market_rarity`):
- offer cards: the rarity's name at the top right and a rim in its colour round the picture;
  the offer detail has a Rarity row;
- pick screen: buying, five rarity chips under the gear tabs choose which book the catalogue
  shows; selling, All + five chips narrow the pack list;
- offer screen: rarity chips in the header (selling: only rarities held; the rest are off), and a
  table of every rarity's guide, last sale, cheapest sell, best buy and traded count. The client
  asks for each rarity's quote one at a time (the server watches one book per player) and ends
  on the book being set up;
- listing an enchanted piece opens a dialog: how many of the pieces held carry enchantments,
  "Listing removes them for good", "Rarity is kept: <rarity>", Cancel / List anyway (Esc
  cancels);
- checked end to end on a local server with the flag on: list (enchanted Rare), abort and
  collect (back as Rare), buy and collect (Rare), and the Rare book trading while the others
  stay at their own guides. Shots in project files previews/dr02/.
- History: once stream A added `S_MARKET_HISTORY` (af45792), the footer of the offer slots got
  a History button that opens the player's last 20 fills, newest first. Each fill shows when,
  bought or sold, the item, its rarity, the quantity, the price each and the total. The client
  asks for the fills (`ACT_MARKET_HISTORY`) when the Market opens and when History is clicked.
  Checked with a real fill; the fills were still there after logging back in.
- Found: `exchange.buy_room` subtracts from `NO_LIMIT` for gear with no buy limit, so the quote
  says 4294967293 after one buy. The client now shows "none" for anything near `NO_LIMIT`; the
  server-side fix is the economy thread's.

**Activation.** Turning `--market-rarity` on is an economic activation, so it waits for Austin.
The reviewer verifies; Austin approves.

### Built (S70, protocol 127, flag off)

- `town::listing` and `town::listing_rarity`, and `World::market_key` (the flag picks `listing` or
  `plain`).
- The Offer handler keys every offer, bid and ask by `market_key`. With the flag on, a sale takes
  only pieces whose listing code is the code asked, so the listed rarity is that of the escrowed
  pieces. Asking for any other rarity is refused (`REFUSE_TOO_FEW`) and the piece stays.
- These paths use `listing` unconditionally:
  - `Exchange::restore`;
  - `pay_out_offer`;
  - `restore_guides`;
  - collect, which hands out the offer's own code.
- Logs: `market-trades.tsv` and `market-stats.tsv` end in a `rarity` column (blank for non-gear).
  The header change rotates the old files. tools/market-report labels non-Common books
  "Item (Rare)", and a row without the column reads as Common.
- The client learns the flag from craft byte bit 5. Under the flag:
  - sell lists group by rarity;
  - the buy screen has five rarity chips;
  - names show the book's rarity;
  - listing an enchanted piece needs a second click under "Enchantments will be removed. Rarity is
    kept."

  With the flag off, the client is unchanged.
- Tests:
  - kernel/tests/market_rarity.rs (8 tests): flag, listing, off equals live, one book per
    rarity, forgery refused, rollback read-back and pay-out, instance ids (escrow, full pack,
    double collect, reconnect), residents;
  - server `a_rare_offer_survives_a_restart_and_a_handover_there_and_back`;
  - the persist audit lists rarity codes;
  - market_log tests check the column.
- Riding along:
  - the D2 material unit-price fix (`code_price` for MATERIAL rows; live guides untouched);
  - `--uncapped-values` (off: `town::value_cap`, process-wide). Test: kernel/tests/value_cap.rs.

### REV-046 fixes (same release)

- No self-trades. A player's offers, and those of another character of the same account, never
  fill each other (`Exchange::owner`, `link_owner` from `World::move_purse`). A wash trade can no
  longer move a guide.
- "No buy limit" stays no limit after a buy. The quote showed 4294967293.
