# REV-011: no guaranteed or bought Legendary/Divine eggs (2026-12-16)

Candidate `--egg-guaranteed-top=<rarity>` (off by default), alongside the existing
`--egg-incubator-top=Rare` (already in `deploy/server.args` since REV-002).

## What it changes

- **Battle pass and login calendar:** with `--egg-guaranteed-top=Rare`, a guaranteed reward's egg
  is never rarer than Rare. Free pass tier 30 and premium tiers 10, 20 and 30 give a Rare egg.
  Gold, keys and every other reward stay the same (`journey::cap_egg`, applied in
  `kernel/src/journeys.rs`).
- **Pet Sitter:** the server already refused Legendary and Divine purchases under
  `--egg-incubator-top=Rare`, but the Pets window still offered them at 1.5M and 6M. The server now
  sends both tops to the client (protocol 123: one byte appended to `S_WORKSHOP` after the craft byte,
  `EggConfig::client_byte`; the pet book is not sent to a player with no pets or eggs, the
  station message always is). The window lists only the eggs this world sells, and the pass and
  calendar pages show the capped egg.
- Tests in `kernel/tests/egg_sources.rs`:
  - premium tiers 10/20/30 give Legendary, Legendary, Divine live, and three Rare eggs capped,
    with the gold unchanged and the ledger balanced;
  - only rarer eggs are touched;
  - the client byte round-trips.

To switch on: add `--egg-guaranteed-top=Rare` to `deploy/server.args`.

## Every guaranteed or bought source of Legendary/Divine, per player per year

| Source | Live, a year | With the candidates (as deployed + this flag) |
|---|---|---|
| Battle pass, free track (tier 30 Legendary egg, monthly) | 12 Legendary eggs | 0 (Rare) |
| Battle pass, premium (tiers 10 and 20 Legendary, 30 Divine egg) | 24 Legendary + 12 Divine eggs | 0 (Rare) |
| Login calendar (day 14 Uncommon, day 28 Rare egg) | 0 | 0 |
| Pet Sitter (Legendary 1.5M, Divine 6M gold, unlimited) | as many as gold buys | 0: not sold (`--egg-incubator-top=Rare`), and the window no longer offers them |
| Daily missions and the all-three bonus | gold, materials, keys: no eggs or gear | 0 |
| Prestige, mastery ranks, collection log | stats only | 0 |
| World event bosses | not guaranteed: eggs 35% (holiday 60%) on Formula D rarity; gear on the boss table, a holiday boss's gear one rarity up | Formula D and rarity B boss rows apply |
| **Abyss last boss** (the realm's collapse) | **every player in the throne room gets three pieces on `Q_FINAL_*`: about 0.69 Legendary and 0.16 Divine per clear** (own piece at least Rare: Legendary 37.5%, Divine 12.5%; two others: Legendary 15.75%, Divine 1.75% each) | **unchanged: not covered by rarity B** |

The Abyss is the one source left. A realm collapses after `ELITES_TO_CLOSE` (90) elites from ring 2
out. With residents killing about 320 elites an hour per realm, that is roughly one collapse every
17 minutes per realm plus its closed time. A player who clears the Abyss once a day collects
about 250 Legendary and 58 Divine pieces a year, all guaranteed. Recommendation: put the Abyss
last boss on rarity B's boss row at danger 20 (Legendary 0.12%, Divine 0.026% a piece), or on a row
of its own, as one more candidate flag. I have not built it: it changes a guaranteed reward, so it
is your call.
