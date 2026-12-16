# DR-12: dungeon progression at danger 10-20, measured (2026-12-16)

Directive: DR-12 "D11-20 loot scaling from real measurements" (continuation CD-06); register
LOOT-013, DUNG-002, BENCH-004. **Measurement only: no rate, table or encounter changed.** The
loot rates are the deployed ones (rarity B, boss row 4 dangers up) from the economy thread's
decision package (`decision-package/3588ee7/data/03_dungeon_boss_rates.csv`,
`03_legendary_divine_by_danger.csv`); this thread adds the measured clear rates and times.

Method: every non-Abyss dungeon of danger 10+ (12 dungeons), a mixed four (Knight, Paladin,
Archer, Mage) and a mixed eight (+ Warrior, Necromancer, Hunter, Wizard), level 20, T10 kit, 6
worlds each, 900 s limit, with the resident brain alone, with the human-like dodge laid over it
(266 ms reaction, 10% lapses) and with the perfect dodge. Kernel at this commit (piercing re-hit
fix included). `combat_investigation.rs` `dr12_dungeons`, 216 runs in 65 s on 4 threads. Raw
CSV `dr12_dungeons.csv` (project files `dr12/`).

## 1. Clears and time by danger

| Dungeon | Danger | Controller | Four: cleared | median s | deaths/run | Eight: cleared | median s | deaths/run |
|---|---|---|---|---|---|---|---|---|
| riftbloom-hollow | 10 | brain | 5/6 | 55 | 1.33 | 6/6 | 40 | 0.50 |
| riftbloom-hollow | 10 | brain + human-like dodge | 5/6 | 46 | 1.33 | 6/6 | 36 | 0.50 |
| riftbloom-hollow | 10 | brain + perfect dodge | 6/6 | 52 | 0.00 | 6/6 | 42 | 0.00 |
| primordial-grove | 11 | brain | 6/6 | 51 | 1.17 | 6/6 | 35 | 0.33 |
| primordial-grove | 11 | brain + human-like dodge | 6/6 | 54 | 0.67 | 6/6 | 33 | 0.67 |
| primordial-grove | 11 | brain + perfect dodge | 6/6 | 60 | 0.00 | 6/6 | 41 | 0.00 |
| dead-observatory | 12 | brain | 6/6 | 92 | 2.00 | 6/6 | 54 | 0.50 |
| dead-observatory | 12 | brain + human-like dodge | 6/6 | 94 | 0.67 | 6/6 | 58 | 0.17 |
| dead-observatory | 12 | brain + perfect dodge | 6/6 | 114 | 0.00 | 6/6 | 83 | 0.00 |
| crownless-keep | 13 | brain | 6/6 | 79 | 2.00 | 6/6 | 53 | 0.50 |
| crownless-keep | 13 | brain + human-like dodge | 6/6 | 87 | 1.33 | 6/6 | 54 | 0.50 |
| crownless-keep | 13 | brain + perfect dodge | 6/6 | 86 | 0.17 | 6/6 | 65 | 0.00 |
| deadmans-crossing | 14 | brain | 6/6 | 87 | 0.83 | 6/6 | 52 | 0.00 |
| deadmans-crossing | 14 | brain + human-like dodge | 6/6 | 87 | 1.17 | 6/6 | 57 | 0.00 |
| deadmans-crossing | 14 | brain + perfect dodge | 6/6 | 97 | 0.00 | 6/6 | 62 | 0.00 |
| blacksite | 15 | brain | 2/6 | 87 | 3.33 | 6/6 | 56 | 1.17 |
| blacksite | 15 | brain + human-like dodge | 5/6 | 75 | 1.83 | 6/6 | 50 | 1.33 |
| blacksite | 15 | brain + perfect dodge | 6/6 | 95 | 0.00 | 6/6 | 57 | 0.00 |
| broken-hour | 16 | brain | 6/6 | 119 | 1.33 | 6/6 | 66 | 1.00 |
| broken-hour | 16 | brain + human-like dodge | 6/6 | 106 | 0.67 | 6/6 | 71 | 0.67 |
| broken-hour | 16 | brain + perfect dodge | 6/6 | 110 | 0.00 | 6/6 | 71 | 0.00 |
| hollow-prison | 17 | brain | 5/6 | 123 | 2.50 | 6/6 | 82 | 1.50 |
| hollow-prison | 17 | brain + human-like dodge | 5/6 | 133 | 3.17 | 6/6 | 81 | 0.67 |
| hollow-prison | 17 | brain + perfect dodge | 6/6 | 158 | 0.00 | 6/6 | 92 | 0.00 |
| reflection | 18 | brain | 6/6 | 130 | 2.17 | 5/6 | 87 | 2.83 |
| reflection | 18 | brain + human-like dodge | 3/6 | 127 | 2.83 | 6/6 | 89 | 1.00 |
| reflection | 18 | brain + perfect dodge | 6/6 | 156 | 0.00 | 6/6 | 99 | 0.17 |
| uncreation | 19 | brain | 5/6 | 139 | 2.00 | 6/6 | 90 | 0.67 |
| uncreation | 19 | brain + human-like dodge | 5/6 | 169 | 1.33 | 6/6 | 98 | 0.83 |
| uncreation | 19 | brain + perfect dodge | 5/6 | 171 | 0.00 | 5/6 | 106 | 0.00 |
| convergence | 20 | brain | 0/6 | - | 4.33 | 1/6 | 131 | 7.67 |
| convergence | 20 | brain + human-like dodge | 0/6 | - | 3.83 | 2/6 | 124 | 6.67 |
| convergence | 20 | brain + perfect dodge | 5/6 | 259 | 1.83 | 6/6 | 161 | 0.83 |

- Clear time rises with danger as it should: the mixed eight's median goes from 33-40 s at
  danger 10-11 to 90-100 s at 18-19 and 124-161 s at 20; the four from about 50 s to 130-170 s.
- Every danger 10-19 dungeon is cleared by the eight in at least 5 of 6 runs with any controller.
  The hardest below 20 for a four are Reflection (18; 3/6 with the human-like dodge), Blacksite
  (15; 2/6 brain alone) and Hollow Prison and Uncreation (17, 19; 5/6).
- **Convergence (20) stays the pinnacle**: the four never clears it without perfect dodging
  (0/6 brain, 0/6 human-like, 5/6 perfect), the eight 1-2/6 (6/6 perfect). Same picture as
  S53; the Architect was not touched. A route-planning human-like controller (DUNG-002) is
  still not built: the figure that would decide whether its trash is too hard for real parties.

## 2. Loot per hour: dungeon bosses against open-world farming at the same danger

Attempts an hour = 3,600 / (mean attempt seconds + 300 s between runs: finding a key or
portal, walking, selling; the economy package's convention). Boss pieces only, per player
(deployed rarity B boss row). Open world: the package's endgame 2,600 kills an hour at that
danger. Human-like controller.

| Dungeon | Danger | Party | Cleared (human-like) | Median clear s | Clears/h (5 min between) | Boss Legendary/h | Boss Divine/h | Open-world D same danger, 2,600 kills/h: Legendary/h | Divine/h |
|---|---|---|---|---|---|---|---|---|---|
| riftbloom-hollow | 10 | mixed four | 5/6 | 46 | 8.8 | 0.0040 | 0.00030 | 0.0500 | 0.00257 |
| riftbloom-hollow | 10 | mixed eight | 6/6 | 34.0 | 10.8 | 0.0049 | 0.00037 | 0.0500 | 0.00257 |
| primordial-grove | 11 | mixed four | 6/6 | 54.0 | 10.2 | 0.0053 | 0.00046 | 0.0575 | 0.00315 |
| primordial-grove | 11 | mixed eight | 6/6 | 32.5 | 10.8 | 0.0057 | 0.00049 | 0.0575 | 0.00315 |
| dead-observatory | 12 | mixed four | 6/6 | 91.0 | 9.2 | 0.0055 | 0.00052 | 0.0658 | 0.00400 |
| dead-observatory | 12 | mixed eight | 6/6 | 57.5 | 10.1 | 0.0061 | 0.00058 | 0.0658 | 0.00400 |
| crownless-keep | 13 | mixed four | 6/6 | 86.5 | 9.2 | 0.0064 | 0.00067 | 0.0758 | 0.00515 |
| crownless-keep | 13 | mixed eight | 6/6 | 54.0 | 10.2 | 0.0070 | 0.00073 | 0.0758 | 0.00515 |
| deadmans-crossing | 14 | mixed four | 6/6 | 84.5 | 9.3 | 0.0074 | 0.00086 | 0.0869 | 0.00658 |
| deadmans-crossing | 14 | mixed eight | 6/6 | 55.0 | 10.1 | 0.0080 | 0.00094 | 0.0869 | 0.00658 |
| blacksite | 15 | mixed four | 5/6 | 75 | 8.1 | 0.0074 | 0.00094 | 0.1001 | 0.00858 |
| blacksite | 15 | mixed eight | 6/6 | 48.5 | 10.3 | 0.0094 | 0.00121 | 0.1001 | 0.00858 |
| broken-hour | 16 | mixed four | 6/6 | 105.0 | 8.7 | 0.0091 | 0.00131 | 0.1150 | 0.01087 |
| broken-hour | 16 | mixed eight | 6/6 | 70.5 | 9.7 | 0.0102 | 0.00146 | 0.1150 | 0.01087 |
| hollow-prison | 17 | mixed four | 5/6 | 133 | 6.9 | 0.0083 | 0.00132 | 0.1318 | 0.01373 |
| hollow-prison | 17 | mixed eight | 6/6 | 80.5 | 9.5 | 0.0114 | 0.00181 | 0.1318 | 0.01373 |
| reflection | 18 | mixed four | 3/6 | 127 | 3.6 | 0.0050 | 0.00088 | 0.1516 | 0.01773 |
| reflection | 18 | mixed eight | 6/6 | 87.0 | 9.3 | 0.0129 | 0.00227 | 0.1516 | 0.01773 |
| uncreation | 19 | mixed four | 5/6 | 169 | 5.6 | 0.0088 | 0.00172 | 0.1742 | 0.02231 |
| uncreation | 19 | mixed eight | 6/6 | 97.5 | 9.0 | 0.0143 | 0.00279 | 0.1742 | 0.02231 |
| convergence | 20 | mixed four | 0/6 | - | 0.0 | 0.0000 | 0.00000 | 0.2002 | 0.02860 |
| convergence | 20 | mixed eight | 2/6 | 123.5 | 2.9 | 0.0054 | 0.00117 | 0.2002 | 0.02860 |

Findings:

- **Inside the dungeons, rewards climb with danger** (boss Legendary an hour 0.004-0.005 at 10
  to 0.013-0.014 at 18-19 for an eight; Divine 0.0003 to 0.0028): progression from 11 to 19 is
  monotonic once clear time is counted, because the boss row climbs faster than clear time.
- **But a dungeon boss pays about a tenth of open-world farming at the same danger per hour**
  (0.004-0.014 Legendary an hour against 0.05-0.17). Even counting the 12-14 trash kills a
  clear (about 130 ordinary kills an hour, 5% of the open-world 2,600) dungeons are the slower
  route for gear at every danger 10-20. That inverts "harder content pays more"
  (project instructions §10): the open world at the same danger is lower risk, has no key, and
  pays roughly ten times as much an hour.
- **Convergence pays the least of all danger 10-20 dungeons per hour** for a party that can
  clear it at all (eight: 0.005 Legendary an hour), because it is rarely cleared.
- The open-world figure is a model input (2,600 kills an hour, from S59 resident runs), not a
  human measurement; a person kills fewer. If real endgame players kill a third as fast, the gap
  is about 3x, still the wrong way round.

What this does **not** decide: the rates are the economy thread's (§3, LOOT-004/005/021) and
Austin's. Options for the decision package (proposals only, nothing built):

| # | Option | Effect |
|---|---|---|
| a | Keep; dungeons are for the boss's own exclusive rows (Untiered homes, plans, materials), not gear rarity | Gear per hour stays open-world first |
| b | A dungeon clear multiplier on the boss row for danger 11-20 (about 5-10x, set from this table), so a clear at the measured rate matches or beats an hour's share of open-world farming | Harder content pays; Convergence then pays most per hour for a party that can clear it |
| c | Lower open-world ordinary rates at 11-20 instead | Moves the whole endgame supply; needs the economy model rerun |

Recommendation from gameplay: (b) as an off-by-default candidate built by the economy thread,
measured against these clear rates.

## 3. Not covered

- The Abyss stages (BENCH-004): measured through a real collapse by `abyss_finale.rs`
  (docs/abyss-finale-rev012-2026-12-16.md, clear 156-203 s); not repeated here.
- Dungeon table rows (Untiered homes, plans) and keys: the economy thread's CD-02 tables.
- Human play.
