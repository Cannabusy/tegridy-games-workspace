# ECON-010: dungeon clear coin stacks instead of kill gold pouches (candidate `--dungeon-coins`, off) (2026-12-16)

P121 §16: replace renewable gold pouch drops with dungeon-only physical coin stacks. Keep the
pouches players already own. The first configuration rolls a personal coin stack for each
eligible player when they complete a dungeon boss. The register's conflict C6 (Austin's "no gold
from kills, an ultra-rare pouch" against §16) was settled as: §16 wins as a disabled candidate,
and existing pouches are kept.

## What the flag does

`--dungeon-coins` (`EconConfig::dungeon_coins`, off by default; with every flag off the game is
byte-for-byte live):

- **No pouches from kills.** The kill roll for a Gold Pouch is skipped. Pouches already owned
  still open as before (`Command::UseItem`, 1K-100K into the pack).
- **Clear coin stacks.** The boss whose death clears an ordinary dungeon (the last of its cast,
  the same test that closes the instance; never a miniboss and never the Abyss) gives each
  player who loots it their own roll (`progression::dungeon_coins_roll`). The roll is against
  `DUNGEON_COINS` for the dungeon's danger, with a uniform whole amount from the least to the
  most. The table is exactly §16's: danger 1-2 5% for 500-5,000, up to danger 20 15% for
  40,000-420,000. Expected at danger 20: 34,500 a clear (tested).
- **No luck.** The roll ignores Fortunate, the Elixir of Fortune, Pet Forager and the loot knobs:
  it uses the kill's own seed only.
- **Character mode.** The stack is currency (`tune::M_GOLD`, like a pouch), so the mode
  multiplier applies once, as the chance it is kept or doubled.
- **Residents** get no coin roll. Ordinary dungeon enemies get no coin table (§16 asks for one to
  be possible later, off; not built).

## Safety (the §16 list)

A coin stack is the existing coin item (`item::coins`, id 250): the bag icon and quantity label
already exist, and so does pickup onto the pack's coin stack (`carry_coins`, the bank past
`COIN_MAX`).

- **Ledger.** The gold is minted (`ledger.gold_minted`) the moment the stack lands in the player's
  own bag. A bag that expires or is pushed out by a newer one burns its coins (`bag_coins`, as for
  any coins in a bag). The test checks `World::audit` after every clear.
- **Server ownership.** Bags are personal (owner id), server-side.
- **Exactly-once collection.** Collection uses the existing bag pickup.
- **Checked arithmetic.** The amount is at most 420,000, far under `COIN_MAX`.
- **Replay and reconnect.** The roll happens once, at the kill. The bag waits for its owner for
  its usual time.
- **Crash.** Loot bags are not saved, so a server restart loses an unpicked stack, as it loses any
  bag loot. Crash recovery for loot on the ground is not built; this is the one §16 item still
  open.

## Tests (`kernel/tests/dungeon_coins.rs`)

- `the_flag_parses_and_is_off_live`.
- `the_table_is_the_directives`: the 34,500 expectation; the rows rise; 200,000 rolls land on each
  row's chance within 0.3 points and on its mean within 2%.
- `a_dungeon_clear_pays_coin_stacks_only_with_the_flag`: 120 real clears (every ordinary dungeon
  without an objective, a Knight striking the last boss). With the flag, coin stacks land in the
  player's bag and the ledger audits. Without it, none do.

## Measured: gold an hour against the organic gold targets

Ignored `measure_gold_per_hour`. Median clear times are from encounter-benchmarks.md. The stage
is chosen by danger (1-4 beginner, 5-8 early, 9-12 midgame, 13-16 late, 17-20 endgame).

| Dungeon | Danger | Chance | Stack | Expected a clear | Clears/h (clear only) | Gold/h (clear only) | Gold/h (5 min between clears) | Stage target (gold/h) |
|---|---:|---:|---|---:|---:|---:|---:|---|
| Forgotten Hamlet | 1 | 5% | 500-5000 | 138 | 116 | 15968 | 1495 | beginner 1000-5000 |
| Quarantine Sector | 4 | 6% | 1000-20000 | 630 | 63 | 39789 | 6353 | beginner 1000-5000 |
| Witchmire | 6 | 7% | 5000-35000 | 1400 | 32 | 44800 | 12218 | early 5000-15000 |
| Bunker 17 | 7 | 8% | 10000-50000 | 2400 | 32 | 77838 | 21022 | early 5000-15000 |
| Titan's Breach | 8 | 8% | 10000-50000 | 2400 | 65 | 157091 | 24338 | early 5000-15000 |
| Crimson Monastery | 8 | 8% | 10000-50000 | 2400 | 54 | 128955 | 23542 | early 5000-15000 |
| Demon Pit | 5 | 7% | 5000-35000 | 1400 | 59 | 82623 | 13961 | early 5000-15000 |
| Rimefather's Hall | 9 | 9% | 15000-75000 | 4050 | 62 | 251379 | 40726 | midgame 10000-25000 |
| The Everspring | 9 | 9% | 15000-75000 | 4050 | 52 | 209784 | 39459 | midgame 10000-25000 |
| The Last Noon | 9 | 9% | 15000-75000 | 4050 | 63 | 255789 | 40840 | midgame 10000-25000 |
| The Hollow Fields | 9 | 9% | 15000-75000 | 4050 | 70 | 283107 | 41479 | midgame 10000-25000 |
| Primordial Grove | 11 | 10% | 20000-120000 | 7000 | 92 | 646154 | 74336 | midgame 10000-25000 |
| Crownless Keep | 13 | 11% | 25000-180000 | 11275 | 57 | 644286 | 111818 | late 20000-40000 |
| Deadman's Crossing | 14 | 11% | 25000-180000 | 11275 | 51 | 579857 | 109703 | late 20000-40000 |
| Blacksite | 15 | 12% | 30000-240000 | 16200 | 57 | 918425 | 160440 | late 20000-40000 |
| Broken Hour | 16 | 12% | 30000-240000 | 16200 | 43 | 690178 | 151678 | late 20000-40000 |
| Hollow Prison | 17 | 13% | 35000-320000 | 23075 | 35 | 806505 | 206129 | endgame 30000-60000 |
| Reflection | 18 | 13% | 35000-320000 | 23075 | 33 | 755182 | 202610 | endgame 30000-60000 |
| Uncreation | 19 | 14% | 40000-380000 | 29400 | 30 | 889412 | 252601 | endgame 30000-60000 |
| Convergence | 20 | 15% | 40000-420000 | 34500 | 29 | 993600 | 292235 | endgame 30000-60000 |

- **§16's table pays far above the gold targets.** With five minutes between clears (finding a
  portal or a key and walking in), it gives 1.5K-6K at beginner dungeons (in band). From danger 7
  up it gives 1.4-5x the stage's top target: 21-24K early against 15K, 40K midgame against 25K,
  110-160K late against 40K, 200-290K endgame against 60K. On clear time alone it is 10-17x.
- Clears per hour are limited by keys and portals, which this does not model. The gap between
  clears is the uncertain input.
- So the candidate stays off. Switching it on would roughly triple to quintuple organic gold from
  the midgame up. Scaling the table (fewer stacks or smaller stacks) is a number for Austin
  (ECON-006/025): the table is one constant (`DUNGEON_COINS`).

## 2026-12-16 17:05 UTC: Table B replaces §16's table (DR-05)

Austin, 17:01 UTC: "gold coin drops can be enabled". `DUNGEON_COINS` now holds Table B from the
decision package (`decision-package/3588ee7/data/09_dungeon_coin_candidates.csv`): 2% at danger
1-8, 3% at 9-20, stacks from 1,000-17,500 (danger 1) to 14,500-280,000 (danger 20). Nothing
else changed: the flag, its behaviour, no kill or overworld coins, no luck multiplier, no coins
for residents, existing pouches kept. Server-side table only (the client never rolls it), so no
protocol change.

Measured (`measure_gold_per_hour`, 5 min between clears): beginner 2.0K, early 7.5-8.7K,
midgame 13.3-14.5K, late 25.0-25.5K, endgame 37.4-37.6K gold/h, each inside its stage band
(1-5K, 5-15K, 10-25K, 20-40K, 30-60K). Expected a clear at danger 20: 4,418 gold.
