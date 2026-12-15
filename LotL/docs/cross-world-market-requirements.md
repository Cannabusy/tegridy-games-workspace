# Global Market: design (design only; implementation not authorized)

First written 2026-12-14 (stability pass, phase 3) as requirements; expanded 2026-12-15 into a
design for Austin's Protocol 107 review, section 4. **Nothing here is built.** Austin's answers
to the two earlier questions: **one Market for every world on every machine**, and when a world
cannot reach it the Market **fails closed** (the window closes; nothing is queued).

Austin's rules that bind it, kept exactly: unrestricted player trading; one shared economy for
Permadeath and Softcore; listings normalized as today (enchantments removed when listed, so
every listing of a thing is the same thing); durable escrow; price-time priority; every request
idempotent; one global trade history; 64-bit gold and prices; the 2% sale tax burned; **no buy
limits, price bands, ceilings or other economic limits added**. A world never blocks its tick on
the Market.

## 1. Today

- Each world process runs its own `Exchange` (kernel `exchange.rs`): its own order books,
  guides, offers and trade history files (`market-trades.tsv`, `market-prices.tsv`). Two worlds
  are two Markets, so prices drift apart and a thin world has a thin Market.
- An account is held by one world at a time (`server/store.rs`: the `#holder` line of
  `characters/<account>.tsv`, presence files, `wants/` requests, `take_over_read`). Its offers
  live in its save and travel with it on a hand-over.
- Escrow is taken when an offer is placed and is checked by `World::audit`: every coin and item
  in a world's offers belongs to an account that world holds.
- The current code still has per-character buy limits on non-equipment things
  (`town::buy_limit`: eggs 10, stacks 500 or 2,000, tokens 2 per four hours). Equipment has
  none since the stability pass. The global Market keeps whatever Austin decides for these; this
  design adds none.

## 2. The parts

| Part | What it is | Owns |
|---|---|---|
| **Market service** | One process (one primary, one standby) on one machine, reached by every world over the network | The order books, guides, offers and their escrow, collected-goods slots, trade ids, history, the Market ledger |
| **World** | A world process as today | Its accounts' purses, packs and banks; sends Market requests; applies answers |
| **Directory** | The account directory of ARCHITECTURE-SPEC 4b step 3 (one per cluster) | Which world holds each account, with a fencing number (section 4) |
| **Market journal** | An append-only file the Market writes and fsyncs before it answers | Every accepted request and every fill, in order |

The Market's matching code is `exchange.rs` moved into the service unchanged: same matching,
same rounding, same tax, same guide drift, same paused-offer rule. Only who calls it changes.

## 3. Requests and answers

Every request a world sends carries `(account, request_id, fence)`; `request_id` is a 64-bit
number the world never reuses for that account (saved with the account). Requests:

- **Place** (side, code, quantity, price, the escrow it carries)
- **Abort** (slot)
- **Collect** (slot)
- **Snapshot** (the account's slots and the books' guide prices, for the window)

The Market answers each request once and keeps the answer: a repeated `request_id` gets the same
answer and changes nothing (idempotency). Fills against an account that is not online are
recorded in its slots as today and wait for **Collect**.

**The world never waits.** `World::step` puts requests in an outbox; a network thread sends
them; answers come back to an inbox the world reads at the start of a later step, in an order
recorded in its journal so a replay is the same. While a request is in flight the slot shows
"pending" to the player.

## 4. Account ownership and fencing

The danger with many machines is two worlds both believing they hold one account (a stale
holder after a network cut), both sending Market requests, and both crediting what comes back.

- The directory gives each holding a **fence**: a number that rises by one every time the
  account changes holder (hand-over, take-over, first claim).
- Every Market request carries the fence the world holds. The Market keeps the highest fence it
  has seen per account and **refuses** any request with a lower one.
- A world that gets a fence refusal logs the account out and applies nothing for it. The new
  holder's requests, with the higher fence, are the only ones served.
- Collected goods and refunds are only ever credited by the world whose fence the Market
  accepted for that Collect. So an item or coin goes to exactly one purse even when two worlds
  briefly disagree about who holds the account.

## 5. Escrow and the ledgers

- On **Place**, the world takes the gold or goods out of the character (as today) and records
  them in its ledger as "sent to the Market, request R". The Market records them as escrow for
  slot S. Both sides are journaled before the player sees the offer.
- If the Market refuses (fence, malformed, full slots) the world puts the escrow back when the
  refusal arrives. If no answer arrives, see section 7.
- On **Collect**, the Market moves the slot's coins and goods to "out to world W, request R" and
  the world credits the character when the answer arrives.
- **The global ledger**: gold minted minus gold burned (summed over every world and the Market,
  the tax counted as the Market's burn) equals the gold held in purses, banks, offers, slots and
  in-flight requests. The same for every item instance. Reconciliation (section 9) checks it.

## 6. Settlement recovery

Every state change in the Market is a journal line written and fsynced before the answer goes
out. On restart the Market replays the journal and is exactly where it was.

A fill is one journal line naming both slots, the price, the quantity, the tax and a trade id.
It is written once; nothing else moves gold between slots. So a crash in the middle of a fill
either happened before the line (no fill) or after it (the fill stands, and both sides see it
on their next Snapshot or Collect).

On the world side, a request is in the world's journal before it is sent, with its escrow out
of the character. After a crash the world reads its unanswered requests and sends them again
with the same `request_id`; the Market's stored answers make that safe.

## 7. When the Market cannot be reached (fail closed)

- A world that has no answer from the Market within a few seconds (or cannot connect) marks the
  Market **closed**: the window shows it closed and refuses new Place, Abort and Collect.
  Nothing is queued for later.
- Requests already sent keep their escrow out of the character, shown as pending. When the
  Market comes back the world re-sends them (same ids) and applies the answers. No escrow comes
  back to a character until the Market has said what happened to it, so nothing can be both
  refunded and filled.
- The world itself keeps running: combat, loot, deaths, banks, barter trades and everything
  else are untouched. Only the Market window closes.
- A world that cannot reach the directory cannot take over accounts held elsewhere (it cannot
  get a fence) and does not. Accounts it holds keep playing.

## 8. Service failure, standby and backups

- **Standby**: a second Market process on another machine follows the journal; the primary
  answers a request only after the standby has the line. If the primary dies, an operator (or a
  lease) promotes the standby, which then has everything that was acknowledged.
- A promotion raises a **Market epoch**; worlds talk only to the newest epoch they have seen,
  so an old primary that comes back cannot serve.
- **Backups**: the journal and an hourly snapshot (books, slots, guides, ledger, highest fence
  and request id per account) are copied off the machine. Restoring is: load the newest
  snapshot, replay the journal after it. A restore drill is part of the tests.
- The history files are written from the journal, so they can always be rebuilt from it.

## 9. Reconciliation

A job (hourly and on demand) reads every world's ledger and the Market's and checks:

- The global gold and item equations in section 5.
- Every in-flight request on a world has a matching journal line or none (never two).
- Every slot's escrow matches the offer's remaining quantity and price.
- No account is fenced by two worlds.

A mismatch is reported to the operators with the accounts and request ids involved; it is
never fixed automatically.

## 10. Migration from one Market per world

1. Release a build with the Market service running beside the worlds but unused, and the
   request plumbing switched off.
2. Close every world's Market window (fail closed) for the switch and back up every save.
3. For each account, in one journaled step: move its offers and slot contents from its save
   into the Market with their escrow, keeping each offer's placement time so price-time order
   holds across worlds. Run the world and Market audits before and after.
4. Merge guide prices of the same code across worlds once, weighted by traded volume.
5. Merge the history files into one, each line keeping the world it came from.
6. Open the Market. Rollback restores the saves taken in step 2.

## 11. Tests before any release

- Two worlds and one Market in one test process: fills across worlds, every request repeated,
  answers lost and re-sent.
- Kill the Market, either world, or the network at every step of Place, fill and Collect; after
  recovery the ledger equations hold and nothing is counted twice.
- Fencing: two worlds claiming one account; the stale one gets nothing applied.
- Fail closed: Market down for minutes, then back; pending requests settle; no refunds before
  answers.
- Standby promotion with the old primary coming back.
- Backup restore drill.
- `kernel/tests/asset_paths.rs` (random abuse of every gold and item path) run against two
  worlds and one Market.
- **Across machines**: the same suite with worlds on two machines and the Market on a third,
  with clock skew and packet loss.
- Load: matching and journaling at the trading rates of 2,000 players per machine and several
  machines, with each world's tick budget still met.

## 12. Open for Austin

- The non-equipment buy limits that remain today (section 1): keep them, or remove them under
  "no limits or ceilings".

Effort is not estimated; this is the design for review. Implementation waits for authorization.
