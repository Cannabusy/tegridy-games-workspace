# Progression economy audit: loot rarity, gathering, forge upgrades, residents (2026-12-16)

Amendment A (`DIRECTIVE-AMENDMENT-P121-A.md`) §2-§7 and P121 §14. Branch `p121b/econ`.
Everything here except the resident corrections is a **candidate, off by default**, for
Austin's review. Live behaviour is unchanged unless a section says "live".

Labels: **exact** (closed form from the tables), **measured** (kernel simulation; counts and
seeds given), **projected** (measured per kill or per run x a measured kill or clear rate).

## 1. Summary

| Finding | Cause | Candidate (off) |
|---|---|---|
| Legendary and Divine far too common in danger 1-10 | **Bosses**, not ordinary monsters: every boss rolls the boss profile (Legendary 11.5%, Divine 0.735% of its gear, exact) at every danger and drops about 1.5 pieces; a dungeon run is mostly boss pieces. A back-to-back Wolf Den Knight takes about **45 Legendary and 2.8 Divine an hour** (projected). Ordinary monsters add Legendary 3.43% / Divine 0.07% of their gear at every danger: Austin's danger-20 target, already at danger 1 | `rarity-a`: Austin's §3 table for ordinary monsters. `rarity-b`: that plus a boss table by danger. Only **B** fixes low dungeons (Wolf Den: 0.5 Legendary an hour, a Divine every ~47 h) |
| Supply or valuation? | **Supply** first: quantity is fine (tiered pieces per hour unchanged), quality is flat across danger. Valuation then multiplies it: a Legendary or Divine is worth many times a Common piece in the guide | Guide prices not touched (A §2: not solved by price cuts) |
| Ore far too fast | Measured **1,900-6,700 ore an hour** by metal (6-15x the target): 15 ore a working, 3 s a working, 600 s per-player respawn; the route is respawn-bound, not walking-bound | `ore-a`: 3-5 ore a working, 24-48 s workings by metal; advanced miners land mid-band (248-475/h), optimized +15-23% |
| Hideout upgrades reach Divine too easily | Forge rarity steps cost the old **Iron Ore material** only: `10 x step^2 x (tier + 2)`, Common to Divine 300 x (tier + 2), **3,600 Iron Ore for a T10** (under 2 h of live iron mining, plus monster drops). Ingots are used only by the workbench from T3, tools and blueprints | `bars-a`: steps paid in ingots of the tier's metal, 3 ore an ingot, fitted to Austin's hour bands at `ore-a` rates (T10 Common to Divine 2,511 riftsteel ingots, ~37.5 h) |
| Residents create demand and gold | Residents started with 300K and got daily gold | **Live-able, approved (P121 §14)**: 0 start gold, no daily gold, no reward gold, never buy |

## 2. Loot: the acquisition pipeline (A §2)

What a kill gives a looter (`world.rs` loot, `loot::LootConfig`): an ordinary gear roll (chance
by ring row, `gear_bp`), its tier, then its rarity by a quality profile, then enchantments;
potions; materials (bosses also `boss_materials`); pools (Untiered, set, event, megarare) by place;
eggs, elixirs, plans, keys, gold pouches. Luck (Fortunate gear, Elixir of Fortune, the max-luck
build) raises the **chance** of a drop, not its rarity. Rarity profiles (exact, conditional on a
gear drop):

| Profile | Common | Uncommon | Rare | Legendary | Divine |
|---|---|---|---|---|---|
| Ordinary monster (live, every danger) | 60% | 26% | 10.5% | 3.43% | 0.07% |
| Boss (live, every danger) | 30% | 35% | 22.75% | 11.5% | 0.735% |
| Austin's §3 danger 1-2 | 85% | 13% | 1.95% | 0.049% | 0.001% |
| Austin's §3 danger 20 | 35% | 38% | 23.2% | 3.5% | 0.3% |

Supply by source, **measured** (20,000 kills an enemy, bosses 10,000; one Knight looter,
permadeath, plain build; every enemy of one opening per dungeon run). Full CSV:
`docs/results/loot-rarity-by-danger-2026-12-16.csv` (also the max-luck build).

| Source | Legendary per kill/run live / A / B | Divine per kill/run live / A / B |
|---|---|---|
| realm boss danger 1 | 0.1753 / 0.1753 / 0.0032 | 0.01000 / 0.01000 / 0.00000 |
| realm boss danger 5 | 0.1688 / 0.1688 / 0.0074 | 0.01210 / 0.01210 / 0.00010 |
| realm boss danger 10 | 0.1684 / 0.1684 / 0.0156 | 0.00990 / 0.00990 / 0.00050 |
| realm boss danger 15 | 0.1650 / 0.1650 / 0.0384 | 0.01100 / 0.01100 / 0.00290 |
| realm boss danger 20 | 0.1754 / 0.1754 / 0.1054 | 0.01120 / 0.01120 / 0.01050 |
| wolf-den | 0.2112 / 0.1716 / 0.0025 | 0.01320 / 0.01080 / 0.00010 |
| goblin-warren | 0.2050 / 0.1708 / 0.0050 | 0.01070 / 0.01070 / 0.00010 |
| orc-stronghold | 0.2091 / 0.1737 / 0.0059 | 0.00950 / 0.00950 / 0.00020 |
| renegade-keep | 0.2048 / 0.1748 / 0.0064 | 0.01160 / 0.01100 / 0.00010 |
| demon-pit | 0.2267 / 0.1823 / 0.0101 | 0.01110 / 0.00990 / 0.00020 |
| overgrown-crypt | 0.2315 / 0.1834 / 0.0251 | 0.01030 / 0.00990 / 0.00090 |
| riftbloom-hollow | 0.2357 / 0.1781 / 0.0235 | 0.01140 / 0.01080 / 0.00100 |
| quarantine-sector | 0.3696 / 0.3401 / 0.0135 | 0.02265 / 0.02190 / 0.00010 |
| dead-observatory | 0.4064 / 0.3580 / 0.0711 | 0.02370 / 0.02300 / 0.00300 |
| convergence | 0.4055 / 0.4103 / 0.2791 | 0.02410 / 0.02765 / 0.02415 |
| primordial-grove | 0.4054 / 0.3585 / 0.0693 | 0.02125 / 0.02080 / 0.00220 |
| crownless-keep | 0.3994 / 0.3592 / 0.0846 | 0.02265 / 0.02260 / 0.00340 |
| titans-breach | 0.3814 / 0.3452 / 0.0241 | 0.02115 / 0.01990 / 0.00140 |
| dread-court | 0.3805 / 0.3461 / 0.0254 | 0.02400 / 0.02345 / 0.00185 |
| prime-foundry | 0.3952 / 0.3590 / 0.0253 | 0.02325 / 0.02215 / 0.00105 |
| rimefathers-hall | 0.3770 / 0.3404 / 0.0411 | 0.02445 / 0.02400 / 0.00220 |
| the-broken-vow | 0.3827 / 0.3482 / 0.0423 | 0.02075 / 0.02055 / 0.00145 |
| the-everspring | 0.3955 / 0.3549 / 0.0432 | 0.02310 / 0.02200 / 0.00180 |
| the-last-noon | 0.3841 / 0.3474 / 0.0418 | 0.02390 / 0.02330 / 0.00110 |
| the-hollow-fields | 0.3869 / 0.3414 / 0.0420 | 0.02165 / 0.02010 / 0.00160 |
| deadmans-crossing | 0.4098 / 0.3664 / 0.0898 | 0.02245 / 0.02185 / 0.00535 |
| blacksite | 0.3974 / 0.3697 / 0.1169 | 0.02295 / 0.02350 / 0.00750 |
| broken-hour | 0.4120 / 0.3825 / 0.1417 | 0.02170 / 0.02195 / 0.00935 |
| hollow-prison | 0.4197 / 0.3993 / 0.2605 | 0.02500 / 0.02525 / 0.02005 |
| reflection | 0.3982 / 0.3795 / 0.2497 | 0.02410 / 0.02560 / 0.02160 |
| uncreation | 0.3951 / 0.3821 / 0.2472 | 0.02375 / 0.02585 / 0.01805 |
| forgotten-hamlet | 0.3807 / 0.3544 / 0.0072 | 0.02155 / 0.02110 / 0.00020 |
| witchmire | 0.3805 / 0.3458 / 0.0199 | 0.02040 / 0.01960 / 0.00080 |
| bunker-17 | 0.3891 / 0.3532 / 0.0279 | 0.02290 / 0.02240 / 0.00060 |
| crimson-monastery | 0.3878 / 0.3527 / 0.0270 | 0.02485 / 0.02410 / 0.00120 |

Realm ordinary kills by danger, **measured** (per 1,000 kills):

| Danger | Tiered/kill | Legendary per 1,000 kills live / A | Divine per 1,000 kills live / A |
|---|---|---|---|
| 1 | 0.051 | 1.50 / 0.05 | 0.050 / 0.000 |
| 2 | 0.048 | 1.40 / 0.00 | 0.050 / 0.000 |
| 3 | 0.059 | 1.80 / 0.05 | 0.000 / 0.000 |
| 4 | 0.060 | 1.90 / 0.05 | 0.000 / 0.000 |
| 5 | 0.070 | 2.35 / 0.20 | 0.100 / 0.000 |
| 6 | 0.071 | 2.20 / 0.15 | 0.000 / 0.000 |
| 7 | 0.080 | 2.30 / 0.15 | 0.100 / 0.000 |
| 8 | 0.092 | 3.45 / 0.45 | 0.200 / 0.050 |
| 9 | 0.097 | 3.25 / 0.80 | 0.100 / 0.050 |
| 10 | 0.110 | 3.80 / 0.40 | 0.050 / 0.000 |
| 11 | 0.109 | 2.70 / 0.60 | 0.000 / 0.000 |
| 12 | 0.109 | 4.00 / 0.90 | 0.050 / 0.000 |
| 13 | 0.110 | 3.45 / 1.25 | 0.150 / 0.150 |
| 14 | 0.109 | 4.10 / 1.75 | 0.050 / 0.000 |
| 15 | 0.112 | 3.60 / 1.95 | 0.050 / 0.100 |
| 16 | 0.108 | 3.20 / 1.30 | 0.000 / 0.100 |
| 17 | 0.108 | 4.05 / 2.60 | 0.050 / 0.100 |
| 18 | 0.110 | 4.30 / 3.05 | 0.100 / 0.200 |
| 19 | 0.104 | 3.25 / 2.45 | 0.000 / 0.100 |
| 20 | 0.106 | 3.35 / 4.00 | 0.100 / 0.250 |

Per active hour, **projected** (measured loot per kill or run x the Knight's measured
back-to-back kill or clear rate from `loot-candidate-comparison.md`; no travel or downtime, so
upper bounds):

| Place | Knight kills or runs/h | Config | Tiered/h | Rare/h | Legendary/h | Divine/h | Hours per Legendary | Hours per Divine |
|---|---|---|---|---|---|---|---|---|
| realm danger 1 | 5586 | live | 286 | 26.3 | 8.38 | 0.279 | 0.12 | 3.6 |
| realm danger 1 | 5586 | rarity-a | 286 | 5.0 | 0.28 | 0.000 | 3.58 | inf |
| realm danger 1 | 5586 | rarity-b | 286 | 5.0 | 0.28 | 0.000 | 3.58 | inf |
| realm danger 5 | 1790 | live | 126 | 11.4 | 4.21 | 0.179 | 0.24 | 5.6 |
| realm danger 5 | 1790 | rarity-a | 126 | 4.7 | 0.36 | 0.000 | 2.79 | inf |
| realm danger 5 | 1790 | rarity-b | 126 | 4.7 | 0.36 | 0.000 | 2.79 | inf |
| realm danger 10 | 1810 | live | 199 | 19.3 | 6.88 | 0.091 | 0.15 | 11.0 |
| realm danger 10 | 1810 | rarity-a | 199 | 16.5 | 0.72 | 0.000 | 1.38 | inf |
| realm danger 10 | 1810 | rarity-b | 199 | 16.5 | 0.72 | 0.000 | 1.38 | inf |
| realm danger 15 | 1473 | live | 164 | 18.2 | 5.30 | 0.074 | 0.19 | 13.6 |
| realm danger 15 | 1473 | rarity-a | 164 | 27.8 | 2.87 | 0.147 | 0.35 | 6.8 |
| realm danger 15 | 1473 | rarity-b | 164 | 27.8 | 2.87 | 0.147 | 0.35 | 6.8 |
| realm danger 20 | 1251 | live | 133 | 13.3 | 4.19 | 0.125 | 0.24 | 8.0 |
| realm danger 20 | 1251 | rarity-a | 133 | 30.3 | 5.00 | 0.313 | 0.20 | 3.2 |
| realm danger 20 | 1251 | rarity-b | 133 | 30.3 | 5.00 | 0.313 | 0.20 | 3.2 |
| wolf-den | 212 | live | 516 | 90.9 | 44.77 | 2.798 | 0.02 | 0.4 |
| wolf-den | 212 | rarity-a | 516 | 75.2 | 36.38 | 2.290 | 0.03 | 0.4 |
| wolf-den | 212 | rarity-b | 516 | 19.8 | 0.53 | 0.021 | 1.89 | 47.2 |
| goblin-warren | 112 | live | 291 | 50.8 | 22.96 | 1.198 | 0.04 | 0.8 |
| goblin-warren | 112 | rarity-a | 291 | 41.7 | 19.13 | 1.198 | 0.05 | 0.8 |
| goblin-warren | 112 | rarity-b | 291 | 14.1 | 0.56 | 0.011 | 1.79 | 89.3 |
| renegade-keep | 114 | live | 293 | 51.2 | 23.35 | 1.322 | 0.04 | 0.8 |
| renegade-keep | 114 | rarity-a | 293 | 41.2 | 19.93 | 1.254 | 0.05 | 0.8 |
| renegade-keep | 114 | rarity-b | 293 | 14.6 | 0.73 | 0.011 | 1.37 | 87.7 |
| demon-pit | 95 | live | 260 | 44.2 | 21.54 | 1.054 | 0.05 | 0.9 |
| demon-pit | 95 | rarity-a | 260 | 38.2 | 17.32 | 0.941 | 0.06 | 1.1 |
| demon-pit | 95 | rarity-b | 260 | 17.8 | 0.96 | 0.019 | 1.04 | 52.6 |
| quarantine-sector | 82 | live | 326 | 64.0 | 30.31 | 1.857 | 0.03 | 0.5 |
| quarantine-sector | 82 | rarity-a | 326 | 57.8 | 27.89 | 1.796 | 0.04 | 0.6 |
| quarantine-sector | 82 | rarity-b | 326 | 18.2 | 1.11 | 0.008 | 0.90 | 122.0 |
| dead-observatory | 39 | live | 188 | 33.9 | 15.85 | 0.924 | 0.06 | 1.1 |
| dead-observatory | 39 | rarity-a | 188 | 34.4 | 13.96 | 0.897 | 0.07 | 1.1 |
| dead-observatory | 39 | rarity-b | 188 | 26.8 | 2.77 | 0.117 | 0.36 | 8.5 |
| primordial-grove | 53 | live | 255 | 46.8 | 21.49 | 1.126 | 0.05 | 0.9 |
| primordial-grove | 53 | rarity-a | 255 | 47.4 | 19.00 | 1.102 | 0.05 | 0.9 |
| primordial-grove | 53 | rarity-b | 255 | 36.2 | 3.67 | 0.117 | 0.27 | 8.6 |

Reading it: under live, the danger 1-5 dungeons give a Legendary every 1-3 minutes and a Divine
every 25-50 minutes, which with guide values in the millions explains the 200M in 5 minutes.
Candidate A (ordinary monsters only) changes dungeons little because their pieces are mostly
boss pieces. Candidate B brings low dungeons below danger-20 realm farming (Legendary 0.5-1/h,
Divine every 50-120 h) while danger 15-20 stays rewarding (realm danger 20: 5 Legendary, a
Divine every ~3 h; Hollow Prison, Reflection, Uncreation runs keep 0.24-0.27 Legendary a run).
Ordinary equipment per hour (quantity) is unchanged in both: new players still get gear.

Not changed or not yet measured here: Untiered/set/signature pools (their finish is unchanged in
A and B), elite rewards past the boss rule, resident-generated equipment (residents loot by the
same rules), softcore (rare loot x25% applies on top, P121 categories), the forge route (§4).
Acquisition-time percentiles for single items are the valuation work (P3).

Selecting: `lotl-server --loot-config=rarity-a` or `rarity-b` (test servers only; the client
shows what it receives). Data: `loot::AMD_A3_ORDINARY`, `loot::AMD_A3_BOSS` (Claude's: a boss
rolls Austin's table four dangers up; danger 17-20 bosses twice danger 20's Legendary/Divine).
`Quality` odds are now parts per million (`loot::ODDS_SCALE`), bit for bit the same rolls for
every existing profile (`below(r,100) < p` equals `below(r,1e6) < p x 10,000`).

## 3. Gathering (A §4)

Node facts (`shared/src/gather.rs`): one vein per 600 open tiles, metal by ring (three rings a
metal), one vein in seven is coal from ring 9; per-player respawn 600 s; live 3 s a working,
5-25 ore or coal, 1-3 fish. **Measured** with `crates/kernel/tests/gathering_rates.rs` on three
generated realms (seeds 5, 11, 23; greedy nearest unspent vein, straight-line walking: an upper
bound on the route). Ordinary SPD 0 (4.0 tiles/s), advanced SPD 40 (7.0), optimized SPD 75
(9.6) + Prospector two pieces (+15% ore; its speed bonus not counted). Mean of the three seeds:

| Metal | Austin's band | Live ordinary / advanced / optimized | ore-a ordinary / advanced / optimized | ore-a hours per 999 (advanced) |
|---|---|---|---|---|
| Copper | 450-500 | 2990 / 3120 / 3588 | 431 / 475 / 567 | 2.1 |
| Iron | 425-475 | 1980 / 2040 / 2346 | 381 / 451 / 553 | 2.2 |
| Silver | 400-450 | 3160 / 3555 / 4192 | 368 / 424 / 515 | 2.4 |
| Gold | 375-425 | 3895 / 4980 / 6009 | 359 / 400 / 480 | 2.5 |
| Cobalt | 350-400 | 3775 / 5365 / 6566 | 333 / 373 / 451 | 2.7 |
| Crimsonite | 275-350 | 3140 / 3805 / 4623 | 279 / 311 / 371 | 3.2 |
| Riftstone | 200-300 | 2410 / 2640 / 3036 | 223 / 248 / 299 | 4.0 |
| Coal | (300-400, Claude) | 2625 / 3120 / 3789 | 299 / 352 / 432 | 2.8 |

Full table: `docs/results/ore-rates-2026-12-16.md`. Live rates are capped by the respawn (veins
x 6 an hour x 15 ore): faster walking barely matters, so "optimized" is no real progression
today. `ore-a` makes the working the cost (3-5 ore for 24-48 s), so speed and Prospector help
by 15-25% without trivializing. Iron has the fewest veins (21-24) and still fits.

Not changed: fishing (P121 §18: measure, do not nerf on guide value alone; its yield is the
S47-corrected 1-3), herbs (monster drops only; no herb nodes exist), residents (they do not
mine). Long workings (24-48 s standing at a vein in the realm) are a play-feel question for
Austin. Selecting: `--gather-config=ore-a`.

## 4. Crafting dependency graph and forge upgrades (A §5-§7)

| Resource | Made by | Used by |
|---|---|---|
| Herb (Ditch Weed, material 0) | monster drops, boss materials, scrap | workbench gear, potions and brews, station upgrades |
| Iron Ore (material 1; also mined iron) | monster drops, boss materials, iron veins, scrap | **forge rarity steps (live)**, workbench gear, station upgrades, iron smelting |
| Essence (material 2) | monster drops, boss materials, scrap | enchanting reroll, workbench gear, station upgrades, brews, blueprints |
| Copper, silver, gold, cobalt, crimsonite, riftstone ore | veins | smelting only |
| Coal | coal seams | smelting cobalt and up |
| Ingots (7 metals) | smelting (2 ore, +1 coal from cobalt) | workbench gear T3+ (4-150 of one metal), tools (3-5), blueprints (Untiered) |
| Fish | fishing | cooking |

Unused or weak: copper and silver ingots beyond tools and T3-T4 bench pieces; no recipe consumes
ingots in quantity except T7-T10 bench gear and blueprints; the forge (the main sink a player
returns to) ignores every new metal. That is the playtest's "new ores and bars unused".

Live forge cost, Common to Divine (exact, Iron Ore): T0 600, T3 1,500, T5 2,100, T7 2,700,
T10 3,600. At live iron rates (1,900-2,400/h) that is 0.3-1.9 h, before monster ore.

`bars-a` (off): every step in ingots of the item tier's metal (T0-T2 copper, T3 iron, T4 silver,
T5 gold, T6 cobalt, T7-T8 crimsonite, T9-T10 riftsteel), 3 ore an ingot, steps 10:30:120:350:

| Item tier | Metal | U / R / L / D ingots | Total | Ore (+coal) | Hours at ore-a advanced | Austin's band |
|---|---|---|---|---|---|---|
| T0 | copper | 6 / 19 / 74 / 217 | 316 | 948 | 2.0 | (T1-T3) 2-4 |
| T1 | copper | 8 / 23 / 93 / 272 | 396 | 1,188 | 2.5 | 2-4 |
| T2 | copper | 9 / 28 / 112 / 326 | 475 | 1,425 | 3.0 | 2-4 |
| T3 | iron | 10 / 31 / 124 / 361 | 526 | 1,578 | 3.5 | 2-4 |
| T4 | silver | 14 / 42 / 166 / 485 | 707 | 2,121 | 5.0 | 4-8 |
| T5 | gold | 16 / 47 / 188 / 549 | 800 | 2,400 | 6.0 | 4-8 |
| T6 | cobalt | 13 / 38 / 151 / 441 | 643 | 1,929 + 643 coal | 7.0 | 4-8 |
| T7 | crimsonite | 16 / 47 / 188 / 550 | 801 | 2,403 + 801 | 10.0 | 8-15 |
| T8 | crimsonite | 20 / 61 / 245 / 714 | 1,040 | 3,120 + 1,040 | 13.0 | 8-15 |
| T9 | riftsteel | 26 / 79 / 315 / 919 | 1,339 | 4,017 + 1,339 | 20.0 | 15-25 |
| T10 | riftsteel | 49 / 148 / 591 / 1,723 | 2,511 | 7,533 + 2,511 | 37.5 | 25-50 |

The forge tier still caps rarity; no failure chance; no timer as the cost. Combat drops versus
forging: under `rarity-b` a danger 20 realm farmer finds a Divine every ~3 h of any tier the ring
drops; forging a chosen T10 to Divine takes ~37.5 h of mining, so each route has its use. Scrap
(15% of making cost) still returns Iron Ore for the rarity share: under `bars-a` that is a small
Iron Ore payout for ingot work, not a loop (it returns less than it cost). Selecting:
`--forge-config=bars-a`. **Limit:** the client prices forge steps from the live rule, so under the
candidate its forge window shows the live cost text; showing ingot costs needs a protocol field,
left for when Austin picks a candidate.

Gathering, refining and upgrading are meant to be read together: `bars-a` assumes `ore-a`
rates; at live ore rates it would take about a tenth of the hours.

## 5. Resident corrections (P121 §14, approved; live-able)

- `RESIDENT_GOLD` 300K to 0: new residents start with nothing (no gold issued).
- No daily gold for residents (`grant_daily` refuses them; the daily loop is gone).
- Residents never buy: `trade` refuses a resident's Market buy offer and Shop purchase (their
  brain only ever sold; this makes it a rule).
- No mission, calendar or pass gold for residents (`give_reward`).
- Existing residents keep what they hold (no balance deleted; reported as previously granted,
  sequestered gold).
Tests: `crates/kernel/tests/resident_economy.rs` (4), `econ_watch.rs` and `kernel.rs` updated.
