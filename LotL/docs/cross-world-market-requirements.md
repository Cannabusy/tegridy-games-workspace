# Cross-world Market: architecture requirements (design only, 2026-12-14)

Stability pass, phase 3. Nothing here is built. It states what a Market shared by every world
(and later every machine) must guarantee, so the decision can be made before players depend on
one Market per world. Austin's rules that bind it: one unified economy for Permadeath and
Softcore, unrestricted player trading, existing Market normalization kept, no arbitrary
economic limits, no deploy without approval.

## Today

- Each world process runs its own `Exchange` (kernel `exchange.rs`): its own order books,
  guides, offers and, since S14, its own trade history files. Two worlds on one machine are two
  separate Markets.
- An account is held by one world at a time (store holder line). Its offers live in its own
  save, so they travel with the account when it moves worlds (`hand_over`), and only rest in
  the book of the world that holds it.
- Escrow is taken when an offer is placed and is part of `World::audit`; a world's ledger only
  balances because every coin in its offers belongs to accounts it holds.

So a player in world 1 never meets an offer from world 2. Prices can drift apart between
worlds, and a thin world has a thin Market.

## Requirements

1. **One book per item code, shared by all worlds.** A buy in any world can fill against a
   sell from any world. Matching rules, price-time priority, plain listings, tax, guide nudges
   and drift stay exactly as `exchange.rs` does them now.
2. **Exactly-once fills.** Every fill is decided in one place (the Market service or directory
   in ARCHITECTURE-SPEC 4b step 3), gets a unique trade id and is applied to both accounts once,
   even if a world crashes, a message is repeated or a connection drops mid-fill. Repeated
   requests carry a request id and are ignored the second time.
3. **Escrow stays real.** Gold and items in an offer leave the player's purse or pack when the
   offer is accepted by the Market and stay out until it trades, is aborted or is collected.
   The Market's holdings are part of the global ledger, and `minted - burned = holdings`
   must still hold across all worlds plus the Market at every save point.
4. **Durability before acknowledgement.** An offer, a fill, an abort and a collect are written
   (journaled, fsynced) by the Market before the world tells the player it happened. A crash of
   any one process loses no gold or item and copies none (the same guarantees S1-S6 give one
   world today).
5. **Worlds keep their tick.** The world never waits on the Market inside `World::step`.
   Requests go out as messages and answers come back in a later tick, in a fixed order, so a
   world's simulation stays deterministic given its inputs.
6. **Account moves.** An account moving between worlds keeps its offers where they are (in the
   Market, not the save), so a move no longer carries Market state.
7. **History and telemetry in one place.** `market-trades.tsv` and `market-prices.tsv` are
   written once by the Market, with the world each side traded from; per-mode statistics
   (`econ`) still split Permadeath and Softcore on read, never by separating the books.
8. **Abuse protection without economic limits.** Per-account request rate limits and
   malformed-request rejection at the Market, as today per world. No new buy limits, taxes or
   price bands.
9. **Migration.** At the switch, every saved offer moves from its owner's save into the Market
   with its escrow, in one journaled step per account, checked by an audit before and after.
   Guides of the same code in different worlds are merged (traded-volume weighted) once.
10. **Tests before release.** Two-world fill and crash tests (kill either world or the Market at
    every step of a fill), repeated-message tests, a ledger audit across processes, and the
    random-abuse test (`kernel/tests/asset_paths.rs`) run against two worlds and one Market.

## Open questions for Austin

- Should all worlds on all machines share one Market, or one Market per machine first?
- When a player trades from a world that is cut off from the Market, should the Market window
  close (simplest, safest) or queue requests?

Effort is not estimated here; this is a requirements statement for the design step.
