# Older dungeon rewards and Abyss stage rewards: candidate for review (2026-12-17)

Austin's continuation decisions of 2026-12-17 18:00 UTC, sections 2 and 4
([continuation-decisions-2026-12-17.md](continuation-decisions-2026-12-17.md), register PC-02 and
PC-04). **Built and tested; the flag is off and nothing is active.** This file is what the reviewer
needs before activation. Every number is in config or content and is Austin's to tune.

- One server flag: `--older-dungeon-loot` (`EconConfig::older_dungeon_loot`, listed in
  `EconConfig::FLAGS`). It is not in `deploy/server.args`.
- Protocol 137: the content pack gains seven plan items and seven blueprint rows, dungeons gain an
  `"older_loot"` list, and the workshop's switch byte uses its last free bit.
- With the flag off the game is the live game: `switches_off_are_the_live_game` (the pinned
  `LIVE_HASH` in `kernel/tests/econ_progression.rs`) passes with no re-pin.
- No new equipment. Seven new plan items (`plan-forge-plan-29` .. `35`), each for an existing piece.
- CSVs: `/mnt/project-files/older-dungeon-rewards/` (written by
  `python3 tools/valuation/older_dungeons.py --out <dir>`; `--test` checks the claims below).

## 1. What is built

**Content (`content/world.json`).** Each of the seven dungeons has an `"older_loot"` list: rows in
the same form as `"loot"`, rolled only when the flag is on, on rolls of their own after the
dungeon's table and against the same scale (`EconConfig::table_scale`). Seven blueprint rows are
marked `"candidate": true`: with the flag off they cannot be learned, forged, listed in the Plans
tab, found in a Market search or counted by the source register, and scrapping returns what it
does today.

| Dungeon | Danger | Candidate rows on the boss | Blueprint the plan teaches (forge level, materials) |
|---|---|---|---|
| Wolf Den | 2 | Wild Hunt Garb, Plate, Vestment 39 each; plan 4 | Wild Hunt Garb (forge 2; 20 silver ingots, 20 essence, one Cuir Bouilli) |
| Goblin Warren | 3 | plan 2 | Ring of the Wanderer (forge 2; 25 silver ingots, 15 essence, one Silver Ring of Speed) |
| Orc Stronghold | 3 | plan 4 | Nullguard Garb (forge 2; 25 silver ingots, 20 essence, one Studded Leather) |
| Renegade Keep | 4 | plan 4 | Iron Vanguard Plate (forge 2; 20 gold ingots, 20 essence, one Plate Harness) |
| Demon Pit | 5 | plan 4 | Revenant Vestment (forge 2; 20 gold ingots, 20 essence, one Magister's Robe) |
| The Overgrown Crypt | 9 | plan 4 | Benediction (forge 2; 25 gold ingots, 25 essence, one Wand of the Deep) |
| Riftbloom Hollow | 10 | plan 2 | Star of the Rift (forge 3; 30 crimsonite ingots, 30 essence, one Jade Star) |

The weights are per 1,000 before the live `--ut-rare` scale (pieces roll against 25,000, plans
against 20,000). 27 of the 28 live plan rows use weight 4, so a candidate plan is as rare a clear
as a live one. All seven blueprints are plan-only (`"kills": 0`), like the live rare recipes.

**The Abyss (`progression::ABYSS_STAGE_PIECE`).** With the flag on, each player who loots a stage
boss before the throne gets one piece for their class at the throne's tier (T8), with no
Legendary and no Divine: Gatekeeper Vorthak 90% Uncommon / 10% Rare, Drakhar 40% Uncommon / 60%
Rare. The throne's reward (`--abyss-finale`, `FINALE_OWN` / `FINALE_OTHER`) is not read, changed
or rolled differently: a real clear by eight gives the same finale pieces with the flag on or off
(`stage_rewards_leave_the_real_finale_alone`). A stage's `older_loot` rows would roll for that
stage's boss; none are shipped for the Abyss.

**What I did not add, and why.**
- No Legendary or Divine anywhere. Table rows give the plain copy; stage pieces stop at Rare.
- No new Untiered homes except Wolf Den's. Six of the seven already have a home under live
  `--ut-homes`; a second source in each would be exactly the "too many extra sources" SB-01 warns of.
- No coins, catalysts or materials rows. Table B coins (`--dungeon-coins`) and catalysts
  (`--forge-f1`) are live and already scale by danger; adding to them here would move gold and
  forged Divine supply, which the observation period forbids.
- No rows on the loot-neutral minibosses DUNG-007 added. They stay loot-neutral, so nobody is paid
  for killing the miniboss and leaving.

## 2. Clear rates used

420 bot runs from DUNG-007 (`tools/valuation/measured/dung007_clears.csv`), after the rebuild.
`Clears/h` counts failed runs' time and 5 minutes between runs; `Used here` applies SB-01's 0.8
for a group being ready. `SB-01 basis` is the rate SB-01 set the categories with.

| Dungeon | Danger | Party | Runs | Cleared | Median clear | Deaths a run | Clears/h | Used here | SB-01 basis |
|---|---|---|---|---|---|---|---|---|---|
| Wolf Den | 2 | solo | 10 | 100% | 53.5 s | 0.0 | 10.18 | 10.18 | 7.2 |
| Wolf Den | 2 | two | 10 | 100% | 53.0 s | 0.1 | 10.22 | 8.18 | 7.2 |
| Wolf Den | 2 | four | 30 | 100% | 31.5 s | 0.33 | 10.53 | 8.43 | 7.2 |
| Wolf Den | 2 | eight | 10 | 100% | 31.5 s | 0.2 | 10.83 | 8.67 | 7.2 |
| Goblin Warren | 3 | solo | 10 | 90% | 62 s | 0.1 | 9.01 | 9.01 | 7.2 |
| Goblin Warren | 3 | two | 10 | 90% | 63 s | 0.8 | 8.93 | 7.14 | 7.2 |
| Goblin Warren | 3 | four | 30 | 97% | 46 s | 0.9 | 9.89 | 7.91 | 7.2 |
| Goblin Warren | 3 | eight | 10 | 100% | 47.5 s | 1.1 | 10.4 | 8.32 | 7.2 |
| Orc Stronghold | 3 | solo | 10 | 80% | 59.0 s | 0.2 | 8.16 | 8.16 | 7.2 |
| Orc Stronghold | 3 | two | 10 | 90% | 58 s | 0.3 | 9.05 | 7.24 | 7.2 |
| Orc Stronghold | 3 | four | 30 | 97% | 44 s | 0.83 | 10.05 | 8.04 | 7.2 |
| Orc Stronghold | 3 | eight | 10 | 100% | 37.0 s | 0.2 | 10.68 | 8.54 | 7.2 |
| Renegade Keep | 4 | solo | 10 | 90% | 105 s | 0.0 | 7.13 | 7.13 | 7.2 |
| Renegade Keep | 4 | two | 10 | 100% | 96.5 s | 0.0 | 9.07 | 7.26 | 7.2 |
| Renegade Keep | 4 | four | 30 | 100% | 65.0 s | 0.37 | 9.77 | 7.82 | 7.2 |
| Renegade Keep | 4 | eight | 10 | 90% | 58 s | 0.3 | 7.82 | 6.26 | 7.2 |
| Demon Pit | 5 | solo | 10 | 10% | 174 s | 0.9 | 1.04 | 1.04 | 8.0 |
| Demon Pit | 5 | two | 10 | 50% | 104 s | 1.3 | 4.78 | 3.82 | 8.0 |
| Demon Pit | 5 | four | 30 | 67% | 79.5 s | 2.87 | 6.48 | 5.19 | 8.0 |
| Demon Pit | 5 | eight | 10 | 90% | 67 s | 4.6 | 8.82 | 7.05 | 8.0 |
| The Overgrown Crypt | 9 | solo | 10 | 90% | 84 s | 0.1 | 8.57 | 8.57 | 7.2 |
| The Overgrown Crypt | 9 | two | 10 | 90% | 69 s | 0.5 | 8.69 | 6.95 | 7.2 |
| The Overgrown Crypt | 9 | four | 30 | 97% | 43 s | 0.53 | 9.99 | 7.99 | 7.2 |
| The Overgrown Crypt | 9 | eight | 10 | 100% | 38.0 s | 0.1 | 10.64 | 8.51 | 7.2 |
| Riftbloom Hollow | 10 | solo | 10 | 50% | 99 s | 0.3 | 2.73 | 2.73 | 8.64 |
| Riftbloom Hollow | 10 | two | 10 | 70% | 85 s | 1.4 | 5.3 | 4.24 | 8.64 |
| Riftbloom Hollow | 10 | four | 30 | 93% | 45.0 s | 0.83 | 9.65 | 7.72 | 8.64 |
| Riftbloom Hollow | 10 | eight | 10 | 100% | 36.5 s | 1.3 | 10.65 | 8.52 | 8.64 |

## 3. Per-dungeon tables

The reason to finish each dungeon is on its boss: every candidate row drops from the boss that
clears the dungeon, never from a monster on the way. Each plan is for a piece that is at home in
that dungeon, so the dungeon keeps one identity instead of gaining a second.

Hours are active hours for one player to see the row once, from the measured DUNG-007 clears (section 2): mean / median / p90. `per 1,000` is the row's weight; it rolls against the scale shown (live `--ut-rare`: 25,000 for an Untiered piece, 20,000 for a plan), once per looter per boss kill. p99 and the SB-01 basis are in `pc02_rows.csv`.

### Wolf Den (danger 2)

The first dungeon a new character meets, and the only one of the seven with no Untiered home. It becomes the early, slower second home of the three Wild Hunt armours (their main home stays The Everspring, danger 6), plus the plan for the Garb. Reason to clear it: the first named set a fresh character can chase, at a danger they can solo.

| Item | Source | Weight | A clear, a looter | Solo | Two | Four | Eight |
|---|---|---|---|---|---|---|---|
| Wild Hunt Garb | candidate | 39 in 25,000 | 0.156% | 62.9 / 43.6 / 145 | 78.4 / 54.3 / 180 | 76.1 / 52.7 / 175 | 74.0 / 51.3 / 170 |
| Wild Hunt Plate | candidate | 39 in 25,000 | 0.156% | 62.9 / 43.6 / 145 | 78.4 / 54.3 / 180 | 76.1 / 52.7 / 175 | 74.0 / 51.3 / 170 |
| Wild Hunt Vestment | candidate | 39 in 25,000 | 0.156% | 62.9 / 43.6 / 145 | 78.4 / 54.3 / 180 | 76.1 / 52.7 / 175 | 74.0 / 51.3 / 170 |
| Plan: Wild Hunt Garb | candidate | 4 in 20,000 | 0.02% | 491 / 340 / 1131 | 611 / 424 / 1408 | 593 / 411 / 1366 | 577 / 400 / 1328 |

### Goblin Warren (danger 3)

Home of the Prospector armours and the Ring of the Wanderer. Adds the plan for the ring, the piece every class can wear. Reason to clear it: the only plan for a ring below danger 9.

| Item | Source | Weight | A clear, a looter | Solo | Two | Four | Eight |
|---|---|---|---|---|---|---|---|
| Ring of the Wanderer | live home row | 58 in 25,000 | 0.232% | 47.9 / 33.2 / 110 | 60.3 / 41.8 / 139 | 54.5 / 37.8 / 125 | 51.8 / 35.9 / 119 |
| Prospector Plate | live home row | 58 in 25,000 | 0.232% | 47.9 / 33.2 / 110 | 60.3 / 41.8 / 139 | 54.5 / 37.8 / 125 | 51.8 / 35.9 / 119 |
| Prospector Vestment | live home row | 58 in 25,000 | 0.232% | 47.9 / 33.2 / 110 | 60.3 / 41.8 / 139 | 54.5 / 37.8 / 125 | 51.8 / 35.9 / 119 |
| Prospector Garb | live home row | 58 in 25,000 | 0.232% | 47.9 / 33.2 / 110 | 60.3 / 41.8 / 139 | 54.5 / 37.8 / 125 | 51.8 / 35.9 / 119 |
| Plan: Ring of the Wanderer | candidate | 2 in 20,000 | 0.01% | 1110 / 770 / 2556 | 1400 / 970 / 3223 | 1264 / 876 / 2911 | 1202 / 833 / 2767 |

### Orc Stronghold (danger 3)

Home of the Nullguard armours. Adds the plan for the Garb. Reason to clear it: the Nullguard set, and a forge route to its leather piece.

| Item | Source | Weight | A clear, a looter | Solo | Two | Four | Eight |
|---|---|---|---|---|---|---|---|
| Nullguard Plate | live home row | 87 in 25,000 | 0.348% | 35.2 / 24.4 / 81.1 | 39.7 / 27.5 / 91.4 | 35.7 / 24.8 / 82.3 | 33.6 / 23.3 / 77.4 |
| Nullguard Vestment | live home row | 87 in 25,000 | 0.348% | 35.2 / 24.4 / 81.1 | 39.7 / 27.5 / 91.4 | 35.7 / 24.8 / 82.3 | 33.6 / 23.3 / 77.4 |
| Nullguard Garb | live home row | 87 in 25,000 | 0.348% | 35.2 / 24.4 / 81.1 | 39.7 / 27.5 / 91.4 | 35.7 / 24.8 / 82.3 | 33.6 / 23.3 / 77.4 |
| Plan: Nullguard Garb | candidate | 4 in 20,000 | 0.02% | 612 / 425 / 1410 | 691 / 479 / 1590 | 622 / 431 / 1432 | 585 / 406 / 1348 |

### Renegade Keep (danger 4)

Home of the Iron Vanguard armours (Accessible, the fastest named set in the game). Adds the plan for the Plate. Reason to clear it: the set drops fast here; the plan is the long-tail prize for players who keep running it.

| Item | Source | Weight | A clear, a looter | Solo | Two | Four | Eight |
|---|---|---|---|---|---|---|---|
| Iron Vanguard Plate | live home row | 231 in 25,000 | 0.924% | 15.2 / 10.5 / 35.0 | 14.9 / 10.3 / 34.3 | 13.8 / 9.6 / 31.9 | 17.3 / 12.0 / 39.8 |
| Iron Vanguard Vestment | live home row | 231 in 25,000 | 0.924% | 15.2 / 10.5 / 35.0 | 14.9 / 10.3 / 34.3 | 13.8 / 9.6 / 31.9 | 17.3 / 12.0 / 39.8 |
| Iron Vanguard Garb | live home row | 231 in 25,000 | 0.924% | 15.2 / 10.5 / 35.0 | 14.9 / 10.3 / 34.3 | 13.8 / 9.6 / 31.9 | 17.3 / 12.0 / 39.8 |
| Plan: Iron Vanguard Plate | candidate | 4 in 20,000 | 0.02% | 702 / 486 / 1616 | 689 / 477 / 1586 | 640 / 443 / 1473 | 799 / 554 / 1840 |

### Demon Pit (danger 5)

Home of the Revenant armours; the hardest of the five early dungeons and a group dungeon in practice (a solo clears 1 run in 10). Adds the plan for the Vestment. Reason to clear it: the Revenant set, and the first plan that needs gold bars.

| Item | Source | Weight | A clear, a looter | Solo | Two | Four | Eight |
|---|---|---|---|---|---|---|---|
| Revenant Plate | live home row | 78 in 25,000 | 0.312% | 310 / 215 / 713 | 83.8 / 58.1 / 193 | 61.8 / 42.8 / 142 | 45.4 / 31.5 / 105 |
| Revenant Vestment | live home row | 78 in 25,000 | 0.312% | 310 / 215 / 713 | 83.8 / 58.1 / 193 | 61.8 / 42.8 / 142 | 45.4 / 31.5 / 105 |
| Revenant Garb | live home row | 78 in 25,000 | 0.312% | 310 / 215 / 713 | 83.8 / 58.1 / 193 | 61.8 / 42.8 / 142 | 45.4 / 31.5 / 105 |
| Plan: Revenant Vestment | candidate | 4 in 20,000 | 0.02% | 4831 / 3348 / 11123 | 1308 / 907 / 3012 | 964 / 668 / 2219 | 709 / 491 / 1632 |

### The Overgrown Crypt (danger 9)

Home of the healer pieces (Benediction, Testament of Grace, Saint's Vestments, Halo of Mercy, Buda's Blessing). Adds the plan for Benediction. Reason to clear it: the only forge route to a healer weapon.

| Item | Source | Weight | A clear, a looter | Solo | Two | Four | Eight |
|---|---|---|---|---|---|---|---|
| Buda's Blessing | live home row | 17 in 25,000 | 0.068% | 172 / 119 / 395 | 212 / 147 / 487 | 184 / 128 / 424 | 173 / 120 / 398 |
| Benediction | live home row | 29 in 25,000 | 0.116% | 101 / 69.7 / 232 | 124 / 86.0 / 286 | 108 / 74.8 / 248 | 101 / 70.2 / 233 |
| Testament of Grace | live home row | 29 in 25,000 | 0.116% | 101 / 69.7 / 232 | 124 / 86.0 / 286 | 108 / 74.8 / 248 | 101 / 70.2 / 233 |
| Saint's Vestments | live home row | 29 in 25,000 | 0.116% | 101 / 69.7 / 232 | 124 / 86.0 / 286 | 108 / 74.8 / 248 | 101 / 70.2 / 233 |
| Halo of Mercy | live home row | 29 in 25,000 | 0.116% | 101 / 69.7 / 232 | 124 / 86.0 / 286 | 108 / 74.8 / 248 | 101 / 70.2 / 233 |
| Plan: Benediction | candidate | 4 in 20,000 | 0.02% | 583 / 404 / 1343 | 719 / 499 / 1656 | 626 / 434 / 1440 | 588 / 407 / 1353 |

### Riftbloom Hollow (danger 10)

Home of the Star of the Rift (Exceptional). Adds its plan at half the usual plan weight, because the piece itself is the rarest of the seven. Reason to clear it: the only source of the Star and the only route to forging it.

| Item | Source | Weight | A clear, a looter | Solo | Two | Four | Eight |
|---|---|---|---|---|---|---|---|
| Star of the Rift | live home row | 14 in 25,000 | 0.056% | 654 / 453 / 1505 | 421 / 292 / 970 | 231 / 160 / 532 | 210 / 145 / 483 |
| Plan: Star of the Rift | candidate | 2 in 20,000 | 0.01% | 3661 / 2538 / 8430 | 2358 / 1635 / 5430 | 1295 / 897 / 2981 | 1174 / 813 / 2702 |

## 4. Combined odds across all sources

One player who wants the piece and uses every source in its home dungeon (drop row plus plan), on the SB-01 basis (the clear rate SB-01 set the categories with), and again at the measured rate for an organised four. `Before` is live; `after` is with the flag. A plan makes the plain copy only and is used up by the forging.

| Dungeon | Piece | Category (mean h) | Before | After | Change | In band | Plan wait / piece target | Measured four, after |
|---|---|---|---|---|---|---|---|---|
| Wolf Den | Wild Hunt Plate | Uncommon 20-50 | 50.4 | 50.4 | 0.0% | yes | - | 76.1 h |
| Wolf Den | Wild Hunt Vestment | Uncommon 20-50 | 50.4 | 50.4 | 0.0% | yes | - | 76.1 h |
| Wolf Den | Wild Hunt Garb | Uncommon 20-50 | 50.4 | 50.4 | 0.0% | yes | 13.89 | 67.4 h |
| Goblin Warren | Ring of the Wanderer | Rare 50-150 | 59.9 | 57.4 | -4.1% | yes | 23.15 | 52.2 h |
| Orc Stronghold | Nullguard Garb | Uncommon 20-50 | 39.9 | 37.7 | -5.4% | yes | 17.36 | 33.8 h |
| Renegade Keep | Iron Vanguard Plate | Accessible 5-20 | 15.0 | 14.7 | -2.1% | yes | 46.3 | 13.5 h |
| Demon Pit | Revenant Vestment | Uncommon 20-50 | 40.1 | 37.7 | -6.0% | yes | 15.62 | 58.1 h |
| The Overgrown Crypt | Benediction | Rare 50-150 | 120 | 102 | -14.7% | yes | 5.79 | 92.0 h |
| Riftbloom Hollow | Star of the Rift | Exceptional 150-350 | 207 | 175 | -15.2% | yes | 5.79 | 196 h |
- Every piece stays in its category on SB-01's basis. The largest moves are the two pieces whose
  plan shares a slow home row: Benediction (120 to 102 h, band 50-150) and Star of the Rift (207
  to 175 h, band 150-350).
- `Plan wait / piece target` is how many times the piece's target time one plan takes. SB-04 found
  live plans at 1.1x to 10x; these are 5.8x to 46x, so no plan is a faster route than its drop.
- Wolf Den's rows are for Wolf Den alone (76.1 h for a four). The Everspring stays the faster home
  of the Wild Hunt armours (50.4 h), so the pieces' category time does not move.
- The pieces not listed (the other home rows of the seven dungeons) do not change at all.

## 5. Legendary and Divine supply at danger 1-10

Per looter per active hour, upper bound (12 monsters and the boss every clear, all looted). Live and candidate are the same number: every candidate row gives a plain copy or a plan, with no rarity roll. The table shows solo and four; two and eight are in
`pc02_supply_d1_10.csv`. The highest of all 28 rows is Riftbloom Hollow by eight: 6.84% of the
Legendary line and 2.67% of the Divine line.

| Dungeon | Party | Clears/h | Legendary/h (live = candidate) | Share of the 0.1/h line | Divine/h (live = candidate) | Share of the 1 per 60 h line | Untiered plain copies/h live -> candidate | Plans/h candidate | Hours a plan |
|---|---|---|---|---|---|---|---|---|---|
| Wolf Den | solo | 10.18 | 0.00205 | 2.05% | 0.000055 | 0.33% | 0.0000 -> 0.0477 | 0.00204 | 491 |
| Wolf Den | four | 8.43 | 0.00170 | 1.7% | 0.000046 | 0.27% | 0.0000 -> 0.0394 | 0.00169 | 593 |
| Goblin Warren | solo | 9.01 | 0.00220 | 2.2% | 0.000074 | 0.44% | 0.0836 -> 0.0836 | 0.00090 | 1110 |
| Goblin Warren | four | 7.91 | 0.00193 | 1.93% | 0.000065 | 0.39% | 0.0734 -> 0.0734 | 0.00079 | 1264 |
| Orc Stronghold | solo | 8.16 | 0.00199 | 1.99% | 0.000067 | 0.4% | 0.0852 -> 0.0852 | 0.00163 | 612 |
| Orc Stronghold | four | 8.04 | 0.00196 | 1.96% | 0.000066 | 0.39% | 0.0839 -> 0.0839 | 0.00161 | 622 |
| Renegade Keep | solo | 7.13 | 0.00200 | 2.0% | 0.000069 | 0.41% | 0.1975 -> 0.1975 | 0.00143 | 702 |
| Renegade Keep | four | 7.82 | 0.00219 | 2.19% | 0.000076 | 0.45% | 0.2167 -> 0.2167 | 0.00156 | 640 |
| Demon Pit | solo | 1.04 | 0.00035 | 0.35% | 0.000015 | 0.09% | 0.0097 -> 0.0097 | 0.00021 | 4831 |
| Demon Pit | four | 5.19 | 0.00175 | 1.75% | 0.000074 | 0.44% | 0.0486 -> 0.0486 | 0.00104 | 964 |
| The Overgrown Crypt | solo | 8.57 | 0.00575 | 5.75% | 0.000339 | 2.04% | 0.0456 -> 0.0456 | 0.00171 | 583 |
| The Overgrown Crypt | four | 7.99 | 0.00536 | 5.36% | 0.000316 | 1.9% | 0.0425 -> 0.0425 | 0.00160 | 626 |
| Riftbloom Hollow | solo | 2.73 | 0.00219 | 2.19% | 0.000143 | 0.86% | 0.0015 -> 0.0015 | 0.00027 | 3661 |
| Riftbloom Hollow | four | 7.72 | 0.00620 | 6.2% | 0.000404 | 2.42% | 0.0043 -> 0.0043 | 0.00077 | 1295 |

Catalysts and Table B coins do not change (same kills, same rows; `pc02_supply_d1_10.csv` has
them per dungeon and party: for example Riftbloom Hollow, a four: a catalyst every 416 h and
10,542 gold an hour in coin stacks against a 30,000-60,000 stage target).

Forged Legendary and Divine do not change either. A plan makes the plain copy; raising it is
paid in catalysts, and the catalyst supply is the same. Wolf Den is a new early source of plain
Untiered copies (0 to 0.039-0.048 a looter an hour); each is one of three armours whose main home
is 1.5 times faster.

## 6. Abyss stage rewards against the finale

Stage times are from 20 real clears with the flag on (10 by five, 10 by eight;
`tools/valuation/measured/pc04_abyss_stage_times.csv`). Worth is the default worth of what one
looter gets (`pc04_abyss_worth.csv`, 2,000 rolls a stage).

| Party | Through | Stage time | Time so far | Worth of this stage | Worth per second of this stage | Worth per hour, leaving here | Legendary so far | Divine so far |
|---|---|---|---|---|---|---|---|---|
| 5 | gate | 49 s | 49 s | 27,454,434 (13.4% of the finale) | 560,295 | 2,017,060,457 | 0.0 | 0.0 |
| 5 | halls | 74 s | 123 s | 45,350,061 (22.2% of the finale) | 612,839 | 2,130,863,268 | 0.0 | 0.0 |
| 5 | throne | 81 s | 204 s | 204,345,653 (100.0% of the finale) | 2,522,786 | 4,890,884,965 | 0.1 | 0.015 |
| 8 | gate | 41.0 s | 41.0 s | 27,454,434 (13.4% of the finale) | 669,620 | 2,410,633,229 | 0.0 | 0.0 |
| 8 | halls | 58.0 s | 99.0 s | 45,350,061 (22.2% of the finale) | 781,898 | 2,647,436,182 | 0.0 | 0.0 |
| 8 | throne | 60.5 s | 159.5 s | 204,345,653 (100.0% of the finale) | 3,377,614 | 6,255,426,538 | 0.1 | 0.015 |

- Both stage pieces together are worth 35.6% of the finale's three pieces, and carry none of its
  Legendary or Divine chance.
- Worth per second rises at every stage (five: 560K, 613K, 2.52M), so each stage is better paid
  than the one before and the throne pays four times the Halls for about the same time.
- Leaving after any stage gives a lower worth per hour of Abyss time than staying.

**Farming early stages and leaving.** The Abyss opens only when a realm collapses (about every
50 minutes a realm, 25 across the world), so the stages cannot be repeated on demand. The
question is whether to stay for the throne or go back to farming. Measured in Legendary and Divine
per hour, with the time not spent in the Abyss spent on danger 20 farming (0.2002 Legendary and
0.0286 Divine an hour, REV-012's baseline):

| Party | Cycle | Plan | Legendary/h | Divine/h | x danger 20 farming (L) | x danger 20 farming (D) |
|---|---|---|---|---|---|---|
| 5 | one realm's cycle (50 min) | finish the throne | 0.2998 | 0.04363 | 1.5 | 1.53 |
| 5 | one realm's cycle (50 min) | leave after the Halls | 0.1925 | 0.0275 | 0.96 | 0.96 |
| 5 | one realm's cycle (50 min) | leave after the Gate | 0.1971 | 0.02816 | 0.98 | 0.98 |
| 5 | one realm's cycle (50 min) | leave at once | 0.2002 | 0.0286 | 1.0 | 1.0 |
| 5 | every collapse in the world (25 min) | finish the throne | 0.3875 | 0.05687 | 1.94 | 1.99 |
| 5 | every collapse in the world (25 min) | leave after the Halls | 0.1857 | 0.02654 | 0.93 | 0.93 |
| 5 | every collapse in the world (25 min) | leave after the Gate | 0.1944 | 0.02778 | 0.97 | 0.97 |
| 5 | every collapse in the world (25 min) | leave at once | 0.2002 | 0.0286 | 1.0 | 1.0 |
| 8 | one realm's cycle (50 min) | finish the throne | 0.304 | 0.04425 | 1.52 | 1.55 |
| 8 | one realm's cycle (50 min) | leave after the Halls | 0.1939 | 0.0277 | 0.97 | 0.97 |
| 8 | one realm's cycle (50 min) | leave after the Gate | 0.1976 | 0.02823 | 0.99 | 0.99 |
| 8 | one realm's cycle (50 min) | leave at once | 0.2002 | 0.0286 | 1.0 | 1.0 |
| 8 | every collapse in the world (25 min) | finish the throne | 0.3979 | 0.05839 | 1.99 | 2.04 |
| 8 | every collapse in the world (25 min) | leave after the Halls | 0.1883 | 0.02689 | 0.94 | 0.94 |
| 8 | every collapse in the world (25 min) | leave after the Gate | 0.1953 | 0.02789 | 0.98 | 0.98 |
| 8 | every collapse in the world (25 min) | leave at once | 0.2002 | 0.0286 | 1.0 | 1.0 |

Finishing is the best plan in every row (1.50x to 2.04x plain farming); every way of leaving
early is at or below 1.0x, because the stage pieces carry no Legendary or Divine and the time in
the Abyss is time not farming. The finish rows are REV-017's numbers: the flag does not move them.

Default worth cannot be used for this comparison: it prices an hour of danger 20 open-world
farming far above any Abyss clear (9.28M a second against 2.52M for the throne). That is an
existing property of the guide values, not of this candidate, and guide values are frozen during
observation. The tests therefore hold the rule in Legendary and Divine.

## 7. Findings that are not caused by the candidate

1. **Demon Pit's Revenant set is outside its category at the measured clear rate.** SB-01 placed
   it at 40 h (Uncommon, 20-50 h) on 8.0 clears an hour; a four clears 67% of runs, so the measured
   time is 61.8 h (solo 310 h). The cause is the clear rate, which PC-06 owns. The candidate plan
   moves the Vestment to 58.1 h; it does not fix the other two.
2. **Ring of the Wanderer sits near the bottom of Rare.** Live, a four reaches it in 54.5 h (band
   50-150), a solo in 47.9 h, because Goblin Warren clears faster than SB-01's basis. For that
   reason its plan has half the usual weight (2): 54.5 h becomes 52.2 h.
3. **Wild Hunt's live row is 50.4 h against a band top of 50 h** (SB-01's own rounding). The
   candidate does not move it.
4. **The drop calculator had drifted from the kernel**: DUNG-007's loot-neutral minibosses
   (`"boss_loot": false`) still rolled as bosses in the calculator, and its exactness test failed
   on this branch. Fixed here. The calculator still does not model `--ut-homes`, which is live.

## 8. Checks

- `kernel/tests/older_dungeon_loot.rs` (6): the flag parses and is off live; every older dungeon
  has rows and its own plan, on its boss, for a piece at home there; candidate blueprints exist
  only with the flag; rows roll only with the flag (30,000 boss kills each way); stage bosses pay
  and the throne does not; the finale stays dominant and leaving early never pays.
- `kernel/tests/abyss_finale.rs`: `stage_rewards_leave_the_real_finale_alone`.
- `kernel/tests/econ_progression.rs`: 13 pass, `LIVE_HASH` unchanged.
- `tools/drop-calc`: an "older dungeon rows" switch; `exact_match_dungeons_older` holds the rows
  to the kernel kill for kill.
- `python3 tools/valuation/older_dungeons.py --test`.

## 9. Open questions for Austin

1. **Wolf Den's identity.** Chosen: an early second home of the Wild Hunt armours at 1.5 times
   the Everspring's wait, plus the Garb's plan. The alternative is the plan alone.
2. **Which piece each plan makes, and the plan weights** (4, and 2 for Goblin Warren and
   Riftbloom Hollow). At the usual weight a plan is a 600-700 hour item for a four.
3. **Should Abyss stages carry any Legendary chance?** None in this candidate. Any amount raises
   what a player who chases every collapse earns above the 2.0x in section 6.
4. **Who gets a stage piece.** Chosen: each player who earns a loot share on the stage boss, as
   for every boss. The alternative is everyone in the room.
5. **One flag or two.** PC-02 and PC-04 share `--older-dungeon-loot`. They can be split if the
   review wants to activate one without the other.
