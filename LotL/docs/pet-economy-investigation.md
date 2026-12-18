# Pet economy investigation (2026-12-15, Register 3 S41)

Austin's "Protocol 107 Completion Review and Balancing Authorization", section 11: investigate
the rarity formula that gives only Divine eggs at danger 19-20, prepare alternatives that keep
egg frequency and egg quality apart, keep Divine eggs and exceptional pets rare and worth
having, measure pet progression costs, duplicate use, acquisition rates and economic effects,
and **change nothing before the balancing audit**.

> **Second pass, 2026-12-15 (S46): see §11.** Formula C is now built into the kernel as an
> experimental egg configuration (off by default), with options to take Legendary and Divine
> eggs out of the incubator and to cap or stop hatching up, all measured side by side with the
> live rules; and eggs and pets are now in the ledger and in `economy.tsv`. Text below that
> this changed is marked *superseded*. The live game rolls exactly as before.

**Nothing in the game changed** (in S41). Every number here comes from the game's own functions or
from seeded runs of the kernel; the three alternatives are models in a test file
(`crates/kernel/tests/pet_economy.rs`) that the game never calls. All proposals are
**provisional, for the balancing audit**. "Measured" means a seeded kernel simulation (no human
play); "exact" means worked out from the code; "projected" means it needs an assumption (a
player's kill rate, a Market buyer, a price) and is labelled as such.

## Findings

1. **One number decides both how often and how good.** A kill's egg chance and the egg's
   rarity both go by the monster's `tier` (`pet::egg_chance`, `pet::found_rarity`). The rarity
   roll is `0-999 + 60 x tier (+300 for a boss)` against fixed thresholds made for tiers 1-10.
2. **Why 19-20 give only Divine:** at tier 19 the lowest the roll can be is 0 + 60 x 19 =
   1,140, already past the Divine threshold (1,100). Every egg from an ordinary kill at tier 19
   or 20 is Divine (exact, and measured: 12,365 eggs in 200,000 kills, all Divine). Tier 18 is
   98% Divine, tier 17 92%.
3. **Bosses get there sooner:** every egg a boss finds is Divine from tier 14 (13: 98%).
4. **It is not only 19-20.** Divine is already the most likely egg from tier 7 (32%), half of
   all eggs at tier 10, and 26% of a tier 1 boss's eggs. Residents hunting rings 2-5 found
   **106-118 Divine eggs an hour** per 100 residents (measured, two seeds).
5. **Frequency also grows to 20:** 0.7% of kills at tier 1, +0.3% a tier, 6.4% at tier 20;
   bosses 25% at every tier. A Forager pet multiplies the chance by up to 3.39 (Divine, level
   10, quality 100): measured 21.6% of ring-20 kills gave a Divine egg with one.
6. **Dungeons go by tier, not danger.** The four danger 11-20 dungeons are tier 10, so their
   eggs roll as tier 10 (minions 50% Divine, bosses 80%). "Danger 19-20, only Divine" is the
   open realm's rings 19-20, where a monster's tier is its ring.
7. **The incubator sells Divine eggs for 6M gold** (burned). Whatever the drop rate, that
   price is a ceiling on what a Divine egg can be worth, and at 1M = about $1 it is low for
   "exceptional". Legendary is 1.5M.
8. **Duplicates have one use each:** hatch (a free new roll of species and abilities, worth at
   most a reroll: 3.75M for a Divine) or sell on the Market (default guide 4.8M, buy limit 10
   per account per 4 hours). Pets cannot be traded, sold or fused, there is no feeding, and
   releasing one gives nothing back.
9. **The faucet is large.** At ring 20 today an ordinary kill is worth 307,000 gold of eggs at
   default guide prices (6.4% x 4.8M); a player at a projected 600 kills an hour would find 38
   Divine eggs an hour (184M gold at the default guide). Residents (bots) found 848 eggs an
   hour per 100 residents, 115 of them Divine, and offer all of them on the Market.
10. *[Superseded 2026-12-15, S46: eggs and pets are now in the ledger (`Ledger::eggs`,
    `World::pet_audit`) and in `economy.tsv` (31 columns, resident and tester rows), §11.]*
    **Eggs are not in the books.** The ledger (`Ledger.minted/burned`) and the economy
    telemetry (`economy.tsv`) count gold and four stackables, not eggs or pets: egg creation and
    destruction cannot be measured on a live server today.
11. **gameplay.md was out of date** ("0.7% at danger 1 up to 1.9% at danger 5"): corrected to the
    full curve in this round.

## 1. The current formula, exactly

Code: `crates/shared/src/pet.rs` `egg_chance`, `found_rarity`; called from
`crates/kernel/src/pets.rs` `World::pets_on_kill`, once per kill, for the character that landed
the killing blow (not every looter). Roll: `roll(world seed ^ monster index << 8, tick, 1702)`.

- **Frequency** (per 10,000 kills): ordinary `40 + 30 x tier`; boss `2,500`. Times
  `(100 + Forager%) / 100` for the killer's active pet.
- **Quality**: `x = below(roll, 1000) + 60 x tier + (300 if boss)`; 0-699 Common, 700-899
  Uncommon, 900-1,019 Rare, 1,020-1,099 Legendary, 1,100 and up Divine.
- **Hatching** (`pet::hatch`): one egg in twelve hatches one rarity higher (a Legendary egg
  gives a Divine pet 8.3% of the time).
- **Tier**: realm monsters, their ring (1-20, `config::MAX_TIER` = 20 rings). Dungeon monsters,
  their dungeon's `tier` (1-10; `danger` 11-20 dungeons are tier 10). World event bosses, 6.

Exact table (worked out by running `found_rarity` on all 1,000 values of its roll; the test
`current_egg_formula_exactly` also checks it against the thresholds written out):

| Tier | Egg / 10,000 kills | Common | Uncommon | Rare | Legendary | Divine (per 1,000 eggs) | Boss egg / 10,000 | Boss C / U / R / L / D (per 1,000) |
|---|---|---|---|---|---|---|---|---|
| 1 | 70 | 640 | 200 | 120 | 40 | 0 | 2,500 | 340 / 200 / 120 / 80 / 260 |
| 2 | 100 | 580 | 200 | 120 | 80 | 20 | 2,500 | 280 / 200 / 120 / 80 / 320 |
| 3 | 130 | 520 | 200 | 120 | 80 | 80 | 2,500 | 220 / 200 / 120 / 80 / 380 |
| 4 | 160 | 460 | 200 | 120 | 80 | 140 | 2,500 | 160 / 200 / 120 / 80 / 440 |
| 5 | 190 | 400 | 200 | 120 | 80 | 200 | 2,500 | 100 / 200 / 120 / 80 / 500 |
| 6 | 220 | 340 | 200 | 120 | 80 | 260 | 2,500 | 40 / 200 / 120 / 80 / 560 |
| 7 | 250 | 280 | 200 | 120 | 80 | 320 | 2,500 | 0 / 180 / 120 / 80 / 620 |
| 8 | 280 | 220 | 200 | 120 | 80 | 380 | 2,500 | 0 / 120 / 120 / 80 / 680 |
| 9 | 310 | 160 | 200 | 120 | 80 | 440 | 2,500 | 0 / 60 / 120 / 80 / 740 |
| 10 | 340 | 100 | 200 | 120 | 80 | 500 | 2,500 | 0 / 0 / 120 / 80 / 800 |
| 11 | 370 | 40 | 200 | 120 | 80 | 560 | 2,500 | 0 / 0 / 60 / 80 / 860 |
| 12 | 400 | 0 | 180 | 120 | 80 | 620 | 2,500 | 0 / 0 / 0 / 80 / 920 |
| 13 | 430 | 0 | 120 | 120 | 80 | 680 | 2,500 | 0 / 0 / 0 / 20 / 980 |
| 14 | 460 | 0 | 60 | 120 | 80 | 740 | 2,500 | 0 / 0 / 0 / 0 / 1,000 |
| 15 | 490 | 0 | 0 | 120 | 80 | 800 | 2,500 | 0 / 0 / 0 / 0 / 1,000 |
| 16 | 520 | 0 | 0 | 60 | 80 | 860 | 2,500 | 0 / 0 / 0 / 0 / 1,000 |
| 17 | 550 | 0 | 0 | 0 | 80 | 920 | 2,500 | 0 / 0 / 0 / 0 / 1,000 |
| 18 | 580 | 0 | 0 | 0 | 20 | 980 | 2,500 | 0 / 0 / 0 / 0 / 1,000 |
| 19 | 610 | 0 | 0 | 0 | 0 | **1,000** | 2,500 | 0 / 0 / 0 / 0 / 1,000 |
| 20 | 640 | 0 | 0 | 0 | 0 | **1,000** | 2,500 | 0 / 0 / 0 / 0 / 1,000 |

(`below` spreads its 2^32 values over 1,000 buckets of 4,294,967 or 4,294,968: equal to within
one in four million, so these per-1,000 figures are exact for any purpose here.)

Other egg sources, fixed (not by danger): a world event boss gives every looter a 35% egg
chance (holiday boss 60%): Uncommon 70%, Rare 25%, Legendary 5% (`World::roll_loot`); its
killing blow also gets the ordinary tier 6 boss roll above (25%, of which 56% Divine). Battle
pass: free track Uncommon (tier 10), Rare (20), Legendary (30); premium Legendary (10, 20),
Divine (30). Login calendar: Uncommon (day 14), Rare (day 28). The incubator sells all five.

## 2. Why danger 19-20 give only Divine

The rarity thresholds were set when tiers went 1-10: the whole 0-999 roll plus 60 a tier
slides up the scale, and the thresholds do not move. At tier 10 the roll covers 600-1,599, so
half of it is past 1,100 (Divine). Each tier slides it 60 further. At tier 19 it covers
1,140-2,139: no value of the roll is below 1,100, so Common to Legendary cannot happen. A boss
adds 300, so the same is true from tier 14 (1,140-2,139 again). When the world grew to 20 rings
the formula kept its slope, so frequency and quality kept climbing together.

The same single `tier` drives the egg chance (`40 + 30 x tier`), so the danger that makes eggs
more common also makes them better: there is no way to tune one without the other.

## 3. Measured against exact (seeded simulation)

`egg_drops_measured`: real kills through the kernel (`World::strike` into
`World::hurt_monster`, `World::pets_on_kill`, `World::roll_loot`), a permadeath Visitor killer
whose eggs land in its bag as items. Grey wolf for ordinary kills (100,000 a row), Old Grizzly
for bosses (20,000 a row), seeds 4100-4114. Measured (kernel simulation).

| Enemy | Tier | Kills | Eggs measured / 10,000 | Exact | z | Divine share measured (per 1,000 eggs) | Exact |
|---|---|---|---|---|---|---|---|
| grey-wolf | 1 | 100,000 | 68.5 | 70 | -0.57 | 0 | 0 |
| grey-wolf | 5 | 100,000 | 195.9 | 190 | +1.37 | 200.1 | 200 |
| grey-wolf | 10 | 100,000 | 340.9 | 340 | +0.16 | 491.6 | 500 |
| grey-wolf | 15 | 100,000 | 491.2 | 490 | +0.18 | 791.1 | 800 |
| grey-wolf | 18 | 100,000 | 574.3 | 580 | -0.77 | 979.3 | 980 |
| grey-wolf | 19 | 100,000 | 608.1 | 610 | -0.25 | **1,000** | 1,000 |
| grey-wolf | 20 | 100,000 | 628.4 | 640 | -1.50 | **1,000** | 1,000 |
| grey-wolf, best Forager (+239%) | 20 | 100,000 | 2,163.1 | 2,169 | -0.45 | **1,000** | 1,000 |
| old-grizzly (boss) | 1 | 20,000 | 2,462.5 | 2,500 | -1.22 | 252.0 | 260 |
| old-grizzly | 5 | 20,000 | 2,479.5 | 2,500 | -0.67 | 507.2 | 500 |
| old-grizzly | 10 | 20,000 | 2,484.5 | 2,500 | -0.51 | 802.6 | 800 |
| old-grizzly | 15, 18, 19, 20 | 20,000 each | 2,473.5-2,549.5 | 2,500 | -0.87 to +1.62 | **1,000** | 1,000 |

The full rarity split of every row agrees with the exact table (chi-square at most 6.3 on 3
degrees of freedom; most under 3). The CSV has every count.

## 4. Pet progression costs (exact)

All burned (`World::pay`: bank first, then pack; `ledger.gold_burned`).

| Rarity | Incubator egg | Level 1 to 10 (total) | Last step (9 to 10) | One reroll (all abilities) | Egg's default Market guide |
|---|---|---|---|---|---|
| Common | 30,000 | 11,400,000 | 3,240,000 | 150,000 | 24,000 |
| Uncommon | 100,000 | 22,800,000 | 6,480,000 | 600,000 | 80,000 |
| Rare | 400,000 | 34,200,000 | 9,720,000 | 1,350,000 | 320,000 |
| Legendary | 1,500,000 | 45,600,000 | 12,960,000 | 2,400,000 | 1,200,000 |
| Divine | 6,000,000 | 57,000,000 | 16,200,000 | 3,750,000 | 4,800,000 |

Formulas: level up `40,000 x level² x (rarity + 1)` (`pet::upgrade_price`); reroll
`150,000 x (rarity + 1)²` (`pet::reroll_price`). Hatching is free and takes 60 s (a testing
value, `HATCH_SECS`). There is no feeding, no food cost, no upkeep and no material cost.
Release (`PET_RELEASE`) destroys the pet and returns nothing.

What a level is worth: every ability's strength is `base x (50 + quality)% x rarity% x
(100 + 10 per level above 1)%`, so level 10 is 1.9 times level 1. Rarity multiplies by 100 / 120
/ 145 / 175 / 210%. Forager, the egg ability, at level 1 quality 50 and level 10 quality 100:
Common +40% / +114%, Uncommon +48% / +136%, Rare +58% / +165%, Legendary +70% / +199%, Divine
+84% / +239% more eggs.

Rerolls: ten abilities can be rolled (Fortune is retired), all different. A one-slot pet has a
given ability 10% of the time, two slots 20%, three slots (Legendary, Divine) 30% (checked by
200,000 seeded rolls of `roll_skills`: Forager on 30.0%). One exact set of three is 1 roll in
120: 450M gold of Divine rerolls on average, before quality (each 0-100, uniform).

## 5. Duplicates (exact rules)

| Duplicate | What it can do | Worth |
|---|---|---|
| Egg, any rarity | Hatch (free, 60 s, one at a time); sell on the Market (stack by rarity, 2% tax burned, buyer limit 10 per 4 h); trade as an item in a pack (player trading) | Default guide 4/5 of the incubator price. Sell-only pressure pulls a guide to half its default (the drift rule: `+(default - guide)/50` against `-2%` a step settles at default / 2, e.g. 2.4M for Divine) (projected); floor a quarter of default |
| Egg of a lower rarity than one's pets | Hatch for a 1-in-12 chance of one rarity higher | Little; most are sold |
| Divine egg when one has a Divine pet | A new Divine roll (species and three abilities): the same as a 3.75M reroll, but keeps the old pet | At most ~3.75M to its owner; its default guide (4.8M) is above that, so holding to hatch is worth less than selling at the default (projected) |
| Pet | Follow, level, reroll, release | Cannot be traded, sold, fused or fed; release gives nothing. Up to 30 pets, 30 eggs |

So a duplicate's only value outside its owner's own rolls is the Market, and the Market's egg
price is capped from above by the incubator (6M for Divine) and pushed down by residents, who
only ever sell eggs (`Brain::trade_goods`).

## 6. Acquisition rates

### Measured: residents (bots), per simulated hour

`residents_kills_and_eggs`: 100 residents, matured, 300 s warm-up, then 3,600 s; no players,
no admin activity, no pets (so no Forager). Kills counted every tick by tier, boss and open
realm or dungeon; eggs are what residents hold (basket plus live Market offers: they never hatch
or buy). Expected eggs are the measured kills times the exact tables.

| Seed | Kills / h (all residents) | Per resident-hour | Bosses / h | Tiers hunted | Eggs found / h (C / U / R / L / D) | Expected from the kills |
|---|---|---|---|---|---|---|
| 107 | 62,409 | 624 | 342 | 1-11 (95% of kills at 1-5) | 449 / 168 / 103 / 57 / **106** | 404 / 170 / 103 / 66 / 114 |
| 108 | 61,132 | 611 | 332 | 1-10 (94% of kills at 1-5) | 394 / 139 / 101 / 62 / **118** | 393 / 166 / 101 / 64 / 115 |

Residents never hunted past ring 11 (5 kills an hour at 11, none above), though the realm has
monsters at every ring to 20 (4,000-4,060 at ring 20 on these maps). Their dungeon kills were
all tier 10 (199-279 an hour, 22-31 bosses).

### Projected: a player at danger 19-20

Nothing measured hunts at ring 19-20 (residents do not go there; the class benchmarks give
kill times but no farming rate). So the hour figures below are **projections**, at 300, 600
and 1,200 kills an hour. The middle one is close to the residents' measured 611-624 kills per
resident-hour at rings 1-5. One enemy at danger 20 has 3,300 base health against 790-4,830 DPS
at T10 (class-benchmarks.md): seconds to kill, so travel and enemy density set the rate.

| Today, ordinary kills | Ring 5 | Ring 10 | Ring 15 | Ring 19 | Ring 20 |
|---|---|---|---|---|---|
| Kills per egg | 53 | 29 | 20 | 16 | 16 |
| Kills per Divine egg | 263 | 59 | 26 | 16 | 16 |
| Kills per Divine pet (Divine egg, or a Legendary hatching up) | 255 | 58 | 25 | 16 | 16 |
| Divine eggs per hour at 300 / 600 / 1,200 kills (projected) | 1.1 / 2.3 / 4.6 | 5.1 / 10.2 / 20.4 | 11.8 / 23.5 / 47.0 | 18.3 / 36.6 / 73.2 | 19.2 / 38.4 / 76.8 |
| Same with the best Forager (x3.39) | 3.9 / 7.7 / 15.5 | 17.3 / 34.6 / 69.2 | 39.9 / 79.7 / 159 | 62.0 / 124 / 248 | 65.1 / 130 / 260 |

At ring 19-20 the 30-egg basket fills in under an hour at the middle rate.

## 7. Economic effects

| Flow | Today | Measured or exact |
|---|---|---|
| Gold made by pets | None (Fortune, the gold ability, is retired; saves load it as Static) | Exact (code) |
| Gold burned | Incubator eggs, level-ups (11.4M-57M a pet to level 10), rerolls (150K-3.75M each), 2% Market tax on egg sales | Exact prices; volumes need live data (not in telemetry) |
| Items made | Eggs from kills, event bosses, battle pass, calendar, incubator | Residents: 848 eggs / h per 100, 115 Divine (measured) |
| Items destroyed | Hatching (egg to pet), release (pet to nothing), eggs past a full basket (a resident's are dropped; a player's stay in the loot bag until it expires) | Not measurable: eggs and pets are not ledgered |
| Egg worth made per 1,000 ordinary kills at default guide | 0.8M at ring 1, 21M at 5, 87M at 10, 195M at 15, 293M at 19, **307M at 20** | Exact chance x default price (the price is projected: no buyer is modelled) |
| Residents' eggs at default guide | ~685M gold an hour per 100 residents, all listed for sale | Measured eggs x default price (projected value) |

For scale: the login calendar pays 500K a month and the battle pass 1M a month
(`journey.rs`); the residents burned 5.75M an hour in weapon fees (class-benchmarks.md). The
incubator's Divine price (6M) is the most a Divine egg can fetch while it is for sale there,
and the Market buy limit (10 a rarity per account per 4 h, measured here) limits how many any one buyer can
take. (That limit was removed later the same day, S34: buyers are no longer capped.) So the projected value above will not all be realised as gold: what it shows is that eggs
are made far faster than anything takes them out, and that Divine eggs are not scarce.

## 8. Alternatives (provisional, for the balancing audit)

All three split the roll in two: an **egg chance by danger** (frequency) and a **rarity table
by danger** (quality, per 10,000 eggs), with bosses on their own rows. Forager still scales the
chance only. Each is written as integer tables in basis points, rolled with two
`below(.., 10_000)` draws (`roll_alt` in the test shows how a kernel would do it; the test
checks 400,000 draws of each against its tables). **None is built into the game.** *[Superseded
for C, 2026-12-15, S46: Formula C is built as an experimental egg configuration, off by default
(`pet::EggConfig`, `--egg-formula-c`), by encounter danger; test `alt_c_is_what_the_kernel_runs`
pins the kernel's tables to the model below. A and B remain models only. §11.]* The
directive's tests on every proposal (in `alternatives_separate_frequency_from_quality`): Divine
never above 2% of ordinary eggs or 4% of a boss's at any danger, Common never rises and Divine
never falls with danger, the chance never falls with danger.

- **A, quality ladder, frequency unchanged.** Keep today's chance (70 to 640 per 10,000;
  bosses 2,500). Quality climbs linearly between anchor rows at danger 1, 10 and 20 (and a
  virtual 25 that bosses reach: a boss uses the row five dangers up). Divine 0 at danger 1, 1%
  at 10, 2% at 20 (bosses up to 4%). The smallest change that fixes the finding.
- **B, five bands, flatter frequency.** Four dangers to a band, one fixed table each; bosses use
  the band above. Divine 0 at 1-4, then 0.2%, 0.5%, 1%, 1.5% (bosses to 3%). The chance grows
  more gently, 60 + 15 a danger (0.6% to 3.45%), and bosses drop to 15%. The strictest: the
  fewest eggs and the rarest Divine; easy to read in a tooltip ("Danger 17-20: ...").
- **C, weighted tilt, Divine never zero.** Each rarity has a weight that grows by its own
  factor a danger (Common 10,000 flat; Uncommon 3,000 x1.08; Rare 800 x1.15; Legendary 150
  x1.20; Divine 10 x1.25; integer thousandths), normalised to 10,000. Divine is possible
  everywhere but rare everywhere: 0.07% of eggs at danger 1, 0.37% at 10, 1.74% at 20 (bosses
  four dangers on, 2.86% at 20). The chance grows to danger 10 and then stays at 3.4%, like the
  gear and potion chance (S18): danger 11-20 pays in quality alone.

### Results side by side

| | Today | A | B | C |
|---|---|---|---|---|
| Divine share of eggs at 19 / 20 (ordinary) | 100% / 100% | 1.9% / 2.0% | 1.5% / 1.5% | 1.5% / 1.7% |
| Divine share of a boss's eggs at 20 | 100% | 4.0% | 3.0% | 2.9% |
| Kills per Divine egg at 20 | 16 | 781 | 1,932 | 1,690 |
| Kills per Divine pet at 20 (incl. Legendary hatching up) | 16 | 507 | 1,104 | 1,072 |
| Projected hours per Divine egg at 20 (600 kills / h) | 1.6 minutes | 1.3 h | 3.2 h | 2.8 h |
| Same with the best Forager | 0.5 minutes | 23 minutes | 57 minutes | 50 minutes |
| Egg worth per 1,000 ordinary kills at 20, default guide | 307M | 23.9M | 11.9M | 11.9M |
| Residents' measured kill mix (rings 1-11), eggs / h | 848 (115 Divine) | 848 (2.7 Divine) | 586 (0.4 Divine) | 848 (1.1 Divine) |
| Residents' eggs at default guide, gold / h | 685M | 97M | 41M | 74M |

The residents' row applies each formula to the kills residents were measured making (average
of seeds 107 and 108): the kills are measured, the eggs and their worth are exact expectations
from those kills, and the worth uses default guide prices (projected).

The three are also tougher than today at low and middle danger, where Divine is common today
(26% of eggs at tier 6). That is deliberate (finding 4) but changes ring 5-10 play the most:
for example, kills per Divine egg at ring 10 go from 59 to 2,941 (A), 10,256 (B), 7,949 (C).

#### Kills to a Divine egg (mean), ordinary kills / boss kills

| Danger | Today | A | B | C |
|---|---|---|---|---|
| 1 | never / 15 | never / 727 | never / 3,333 | 204,082 / 2,667 |
| 2 | 5,000 / 12 | 90,909 / 606 | never / 3,333 | 125,000 / 2,222 |
| 5 | 263 / 8 | 11,962 / 400 | 41,667 / 1,333 | 35,088 / 1,290 |
| 10 | 59 / 5 | 2,941 / 267 | 10,256 / 667 | 7,949 / 548 |
| 15 | 26 / 4 | 1,361 / 200 | 3,704 / 444 | 3,460 / 263 |
| 18 | 18 / 4 | 958 / 125 | 2,116 / 222 | 2,228 / 178 |
| 19 | 16 / 4 | 863 / 111 | 2,020 / 222 | 1,935 / 157 |
| 20 | 16 / 4 | 781 / 100 | 1,932 / 222 | 1,690 / 140 |

#### Projected hours to a Divine egg (ordinary kills; 300 / 600 / 1,200 kills an hour)

| Danger | Today | A | B | C |
|---|---|---|---|---|
| 5 | 53 min / 26 min / 13 min | 39.9 h / 19.9 h / 10.0 h | 138.9 h / 69.4 h / 34.7 h | 117.0 h / 58.5 h / 29.2 h |
| 10 | 12 min / 6 min / 3 min | 9.8 h / 4.9 h / 2.5 h | 34.2 h / 17.1 h / 8.5 h | 26.5 h / 13.2 h / 6.6 h |
| 15 | 5 min / 3 min / 1 min | 4.5 h / 2.3 h / 1.1 h | 12.3 h / 6.2 h / 3.1 h | 11.5 h / 5.8 h / 2.9 h |
| 19 | 3 min / 2 min / 1 min | 2.9 h / 1.4 h / 43 min | 6.7 h / 3.4 h / 1.7 h | 6.4 h / 3.2 h / 1.6 h |
| 20 | 3 min / 2 min / 1 min | 2.6 h / 1.3 h / 39 min | 6.4 h / 3.2 h / 1.6 h | 5.6 h / 2.8 h / 1.4 h |

#### Egg worth created per 1,000 ordinary kills, at the default guide prices (projected value)

| Danger | Today | A | B | C |
|---|---|---|---|---|
| 1 | 0.8M | 0.5M | 0.3M | 0.5M |
| 5 | 21.3M | 2.5M | 1.3M | 1.8M |
| 10 | 86.8M | 7.2M | 3.4M | 5.0M |
| 15 | 194.7M | 14.3M | 6.9M | 7.9M |
| 19 | 292.8M | 21.8M | 11.4M | 11.0M |
| 20 | 307.2M | 23.9M | 11.9M | 11.9M |

### The full tables (basis points: egg chance per 10,000 kills; rarities per 10,000 eggs)

#### A: quality ladder, frequency unchanged

| Danger | Egg chance (per 10,000 kills) | Common | Uncommon | Rare | Legendary | Divine | Boss egg chance | Boss Common | Boss Uncommon | Boss Rare | Boss Legendary | Boss Divine |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 70 | 7000 | 2200 | 700 | 100 | 0 | 2500 | 5613 | 2644 | 1311 | 377 | 55 |
| 2 | 100 | 6724 | 2288 | 822 | 155 | 11 | 2500 | 5335 | 2733 | 1433 | 433 | 66 |
| 3 | 130 | 6446 | 2377 | 944 | 211 | 22 | 2500 | 5058 | 2822 | 1555 | 488 | 77 |
| 4 | 160 | 6169 | 2466 | 1066 | 266 | 33 | 2500 | 4780 | 2911 | 1677 | 544 | 88 |
| 5 | 190 | 5891 | 2555 | 1188 | 322 | 44 | 2500 | 4500 | 3000 | 1800 | 600 | 100 |
| 6 | 220 | 5613 | 2644 | 1311 | 377 | 55 | 2500 | 4300 | 3020 | 1900 | 670 | 110 |
| 7 | 250 | 5335 | 2733 | 1433 | 433 | 66 | 2500 | 4100 | 3040 | 2000 | 740 | 120 |
| 8 | 280 | 5058 | 2822 | 1555 | 488 | 77 | 2500 | 3900 | 3060 | 2100 | 810 | 130 |
| 9 | 310 | 4780 | 2911 | 1677 | 544 | 88 | 2500 | 3700 | 3080 | 2200 | 880 | 140 |
| 10 | 340 | 4500 | 3000 | 1800 | 600 | 100 | 2500 | 3500 | 3100 | 2300 | 950 | 150 |
| 11 | 370 | 4300 | 3020 | 1900 | 670 | 110 | 2500 | 3300 | 3120 | 2400 | 1020 | 160 |
| 12 | 400 | 4100 | 3040 | 2000 | 740 | 120 | 2500 | 3100 | 3140 | 2500 | 1090 | 170 |
| 13 | 430 | 3900 | 3060 | 2100 | 810 | 130 | 2500 | 2900 | 3160 | 2600 | 1160 | 180 |
| 14 | 460 | 3700 | 3080 | 2200 | 880 | 140 | 2500 | 2700 | 3180 | 2700 | 1230 | 190 |
| 15 | 490 | 3500 | 3100 | 2300 | 950 | 150 | 2500 | 2500 | 3200 | 2800 | 1300 | 200 |
| 16 | 520 | 3300 | 3120 | 2400 | 1020 | 160 | 2500 | 2380 | 3160 | 2860 | 1360 | 240 |
| 17 | 550 | 3100 | 3140 | 2500 | 1090 | 170 | 2500 | 2260 | 3120 | 2920 | 1420 | 280 |
| 18 | 580 | 2900 | 3160 | 2600 | 1160 | 180 | 2500 | 2140 | 3080 | 2980 | 1480 | 320 |
| 19 | 610 | 2700 | 3180 | 2700 | 1230 | 190 | 2500 | 2020 | 3040 | 3040 | 1540 | 360 |
| 20 | 640 | 2500 | 3200 | 2800 | 1300 | 200 | 2500 | 1900 | 3000 | 3100 | 1600 | 400 |

#### B: five bands, flatter frequency

| Danger | Egg chance (per 10,000 kills) | Common | Uncommon | Rare | Legendary | Divine | Boss egg chance | Boss Common | Boss Uncommon | Boss Rare | Boss Legendary | Boss Divine |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 60 | 7500 | 2000 | 450 | 50 | 0 | 1500 | 6000 | 2700 | 1000 | 280 | 20 |
| 2 | 75 | 7500 | 2000 | 450 | 50 | 0 | 1500 | 6000 | 2700 | 1000 | 280 | 20 |
| 3 | 90 | 7500 | 2000 | 450 | 50 | 0 | 1500 | 6000 | 2700 | 1000 | 280 | 20 |
| 4 | 105 | 7500 | 2000 | 450 | 50 | 0 | 1500 | 6000 | 2700 | 1000 | 280 | 20 |
| 5 | 120 | 6000 | 2700 | 1000 | 280 | 20 | 1500 | 4800 | 3000 | 1600 | 550 | 50 |
| 6 | 135 | 6000 | 2700 | 1000 | 280 | 20 | 1500 | 4800 | 3000 | 1600 | 550 | 50 |
| 7 | 150 | 6000 | 2700 | 1000 | 280 | 20 | 1500 | 4800 | 3000 | 1600 | 550 | 50 |
| 8 | 165 | 6000 | 2700 | 1000 | 280 | 20 | 1500 | 4800 | 3000 | 1600 | 550 | 50 |
| 9 | 180 | 4800 | 3000 | 1600 | 550 | 50 | 1500 | 3800 | 3100 | 2100 | 900 | 100 |
| 10 | 195 | 4800 | 3000 | 1600 | 550 | 50 | 1500 | 3800 | 3100 | 2100 | 900 | 100 |
| 11 | 210 | 4800 | 3000 | 1600 | 550 | 50 | 1500 | 3800 | 3100 | 2100 | 900 | 100 |
| 12 | 225 | 4800 | 3000 | 1600 | 550 | 50 | 1500 | 3800 | 3100 | 2100 | 900 | 100 |
| 13 | 240 | 3800 | 3100 | 2100 | 900 | 100 | 1500 | 3000 | 3000 | 2500 | 1350 | 150 |
| 14 | 255 | 3800 | 3100 | 2100 | 900 | 100 | 1500 | 3000 | 3000 | 2500 | 1350 | 150 |
| 15 | 270 | 3800 | 3100 | 2100 | 900 | 100 | 1500 | 3000 | 3000 | 2500 | 1350 | 150 |
| 16 | 285 | 3800 | 3100 | 2100 | 900 | 100 | 1500 | 3000 | 3000 | 2500 | 1350 | 150 |
| 17 | 300 | 3000 | 3000 | 2500 | 1350 | 150 | 1500 | 2400 | 2900 | 2800 | 1600 | 300 |
| 18 | 315 | 3000 | 3000 | 2500 | 1350 | 150 | 1500 | 2400 | 2900 | 2800 | 1600 | 300 |
| 19 | 330 | 3000 | 3000 | 2500 | 1350 | 150 | 1500 | 2400 | 2900 | 2800 | 1600 | 300 |
| 20 | 345 | 3000 | 3000 | 2500 | 1350 | 150 | 1500 | 2400 | 2900 | 2800 | 1600 | 300 |

#### C: weighted tilt, Divine never zero

| Danger | Egg chance (per 10,000 kills) | Common | Uncommon | Rare | Legendary | Divine | Boss egg chance | Boss Common | Boss Uncommon | Boss Rare | Boss Legendary | Boss Divine |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 70 | 7165 | 2148 | 573 | 107 | 7 | 2500 | 6325 | 2580 | 884 | 196 | 15 |
| 2 | 100 | 6969 | 2257 | 641 | 125 | 8 | 2500 | 6092 | 2684 | 979 | 227 | 18 |
| 3 | 130 | 6763 | 2366 | 715 | 146 | 10 | 2500 | 5851 | 2784 | 1082 | 261 | 22 |
| 4 | 160 | 6549 | 2474 | 796 | 169 | 12 | 2500 | 5603 | 2879 | 1191 | 301 | 26 |
| 5 | 190 | 6325 | 2580 | 884 | 196 | 15 | 2500 | 5349 | 2968 | 1308 | 344 | 31 |
| 6 | 220 | 6092 | 2684 | 979 | 227 | 18 | 2500 | 5089 | 3050 | 1431 | 393 | 37 |
| 7 | 250 | 5851 | 2784 | 1082 | 261 | 22 | 2500 | 4826 | 3123 | 1560 | 447 | 44 |
| 8 | 280 | 5603 | 2879 | 1191 | 301 | 26 | 2500 | 4558 | 3187 | 1695 | 507 | 53 |
| 9 | 310 | 5349 | 2968 | 1308 | 344 | 31 | 2500 | 4291 | 3239 | 1835 | 573 | 62 |
| 10 | 340 | 5089 | 3050 | 1431 | 393 | 37 | 2500 | 4023 | 3280 | 1979 | 645 | 73 |
| 11 | 340 | 4826 | 3123 | 1560 | 447 | 44 | 2500 | 3757 | 3309 | 2126 | 723 | 85 |
| 12 | 340 | 4558 | 3187 | 1695 | 507 | 53 | 2500 | 3496 | 3324 | 2274 | 807 | 99 |
| 13 | 340 | 4291 | 3239 | 1835 | 573 | 62 | 2500 | 3240 | 3326 | 2423 | 897 | 114 |
| 14 | 340 | 4023 | 3280 | 1979 | 645 | 73 | 2500 | 2989 | 3315 | 2571 | 993 | 132 |
| 15 | 340 | 3757 | 3309 | 2126 | 723 | 85 | 2500 | 2746 | 3290 | 2717 | 1095 | 152 |
| 16 | 340 | 3496 | 3324 | 2274 | 807 | 99 | 2500 | 2513 | 3251 | 2859 | 1203 | 174 |
| 17 | 340 | 3240 | 3326 | 2423 | 897 | 114 | 2500 | 2290 | 3200 | 2996 | 1316 | 198 |
| 18 | 340 | 2989 | 3315 | 2571 | 993 | 132 | 2500 | 2079 | 3136 | 3127 | 1433 | 225 |
| 19 | 340 | 2746 | 3290 | 2717 | 1095 | 152 | 2500 | 1879 | 3062 | 3251 | 1554 | 254 |
| 20 | 340 | 2513 | 3251 | 2859 | 1203 | 174 | 2500 | 1692 | 2977 | 3366 | 1679 | 286 |

## 9. Decisions for the balancing audit

None of these is made here.

1. **Which formula**, or another shape, and its numbers (the anchors, bands and factors above
   are first passes, chosen so Divine stays under 2% of eggs at every danger).
2. **Tier or danger.** Today eggs go by tier, so danger 11-20 dungeons roll as tier 10. The
   alternatives are written by danger; using the dungeon's danger would make Convergence
   (danger 20) eggs danger-20 eggs, like its gear (`item::gear_tier_for`). *(2026-12-15,
   S46: Formula C as built goes by danger; the live formula stays by tier. §11.1, §11.10.)*
3. **The incubator's prices.** While it sells Divine eggs for 6M (and Legendary for 1.5M), a
   rare Divine drop is worth at most 6M. Options: raise those prices, stop selling Legendary
   and Divine, or keep them as a deliberate gold sink with a known ceiling. *(S46: built as
   the option `--egg-incubator-top`, off; evaluated in §11.6.)*
4. **Forager.** It multiplies the egg chance up to 3.39 and is found on eggs it makes more of.
   Keep it on frequency only (as all three proposals do), cap it, or lower its base (400).
   *(S46: measured in §11.4.)*
5. **Hatching up.** One egg in twelve hatches a rarity higher: under A, a third of all
   Divine pets at danger 20 come from Legendary eggs. Keep, lower, or stop it at Divine.
   *(S46: built as the option `--egg-hatch-up`, off; measured in §11.5.)*
6. **Duplicates.** Today a duplicate is a free reroll or a Market sale. A sink for them
   (fusion, feeding, release for a refund or a material) would give eggs a use besides
   the Market; none is proposed in numbers here. *(S46: options set out in §11.9; none built.)*
7. **Residents' eggs.** Residents find eggs at the same odds and only sell them. Whether bots
   should feed the egg market at all, and at which price, is an economy decision.
8. **Telemetry.** Add eggs (made, hatched, sold, lost) and pets (hatched, released, levels,
   rerolls) to the ledger and `economy.tsv`, so the audit can see live flows. Code change,
   not made. *[Done 2026-12-15, S46 (approved addition, live): §11.5.]*

## 10. What could not be measured

- **A player's kill rate**, at any danger, and anything at ring 12-20: residents do not hunt
  there and no scripted farming run exists. Hours are projected at 300 / 600 / 1,200 kills an
  hour.
- **Live egg and pet flows** (hatched, released, sold, lost): not ledgered or in telemetry.
  *[Superseded 2026-12-15, S46: they are now; a live server's `economy.tsv` will show them.]*
- **Market prices of eggs with players buying**: a residents-only world has no buyers, so egg
  offers do not trade. Gold figures for eggs use the default guide and are projected.
- **Gross gold burned by pet services** per hour: needs live play; the prices are exact.
- **Pet combat value** (Pounce, Guard, Mend...) was not part of this measurement.

## How to reproduce

From `LotL/` (CSVs go to `LOTL_BENCH_OUT`, default `target/pet-economy`; not committed):

```
cargo test --release -p lw-kernel --test pet_economy -- --nocapture          # exact tables, alternatives, costs (fast)
cargo test --release -p lw-kernel --test pet_economy egg_drops_measured -- --ignored --nocapture        # 940,000 kills, about 10 s
cargo test --release -p lw-kernel --test pet_economy residents_kills_and_eggs -- --ignored --nocapture  # 2 seeds x 1 h, about 6 min
```

`LOTL_PET_RESIDENTS` and `LOTL_PET_SECS` change the residents run (default 100 and 3,600).
The fast test `alternatives_separate_frequency_from_quality` writes `egg_tables.csv` (today
and A-C, every danger, ordinary and boss).

## 11. Second pass: built as options, measured, and counted (2026-12-15, Register 3 S46)

Austin's directive of 2026-12-15 13:39 UTC, §3 Pets: prepare Formula C as an experimental egg
configuration; use danger rather than dungeon tier; evaluate removing Legendary and Divine eggs
from direct NPC sales; measure Forager's maximum effect; evaluate hatching up's contribution to
Divine pets; document duplicate sinks without building them; keep resident supply apart from
player supply in every measurement; add complete egg and pet lifecycle telemetry. All prices,
drop rates and rarity multipliers stay **provisional** until the economic audit.

**What changed in the live game: only the telemetry** (an approved addition: §11.8). Every egg
roll, price and hatch is as before (test `the_live_configuration_rolls_exactly_as_before`
checks the live roll against the old expression on 60,000 rolls and every hatch rule). The three
balancing options are **off by default**, each its own switch, each measured on its own.

"Exact" means worked out from the code's own functions, "measured" a seeded kernel simulation
(no human play), "projected" needs an assumption (a kill rate, a buyer, a price) and says which.
Outputs: `/home/claude/bench-p119/pets` (CSVs and logs; not committed).

### 11.1 The egg configuration (`pet::EggConfig`, experimental, off by default)

| Switch | Server flag | Live default | What it does |
|---|---|---|---|
| Formula | `--egg-formula-c` | `EggFormula::Live` | Kill eggs roll by Formula C (§8 C, unchanged numbers): chance `pet::c_egg_chance(danger)`, rarity `pet::c_quality(danger)` (bosses four dangers up), by **encounter danger** |
| Incubator | `--egg-incubator-top=<Common..Divine or 0-4>` | Divine (4) | The rarest egg the Pet Sitter sells. `Rare` (2) takes Legendary and Divine off the shelf; `Legendary` (3) only Divine |
| Hatching up | `--egg-hatch-up=live\|no-divine\|off` | `live` | `no-divine`: a Legendary egg never hatches Divine (lower rarities still hatch up); `off`: every egg hatches at its own rarity |

`World::egg_cfg` holds it (`pet::EGG_LIVE` unless the server sets it; `game.rs` prints it when
it is not live). The flags are passed on to worlds a primary server starts.

**Why its own flags and not `--loot-candidate`.** `loot::CANDIDATE` is documented and tested as
changing no egg chance (`loot.rs`: "no table row, pool, elixir, egg or plan chance differs from
`LIVE`"), and its live-versus-candidate measurements (class_bench, loot-candidate-comparison.md)
would silently change if eggs moved with it. Austin asked for each adjustment's impact
separately: three switches can be measured one at a time and combined with the loot candidate
or not.

**Danger, not tier.** A kill's egg danger is `Monster::danger` or its tier when higher (the
same value `KillLoot::danger` gives the loot candidate's `Select::Danger`): a realm monster's
ring (1-20); a dungeon monster's dungeon danger (the four danger 11-20 dungeons are tier 10, so
the live formula rolls their eggs as tier 10, Formula C as danger 11-20); a world event boss's
own danger. The live formula keeps going by tier, unchanged. Formula C covers the killing
blow's roll only: the world event boss's looter egg (35%, holiday 60%: Uncommon 70%, Rare 25%,
Legendary 5%), the battle pass, the calendar and the incubator are unchanged by it.

Code: `crates/shared/src/pet.rs` (`EggConfig`, `EggFormula`, `HatchUp`, `c_quality`,
`c_egg_chance`, `c_found_rarity`, `hatch_with`, `hatched_rarity`), `crates/kernel/src/pets.rs`
(`pets_on_kill` takes the danger; `PET_BUY` asks `sells`; hatching uses `hatch_with`),
`crates/server/src/main.rs` (`egg_config`). No protocol change: nothing on the wire or in saves.

### 11.2 Exact tables by danger, live and Formula C

Live by realm ring (tier = danger). For a danger 11-20 **dungeon**, the live formula uses the
tier 10 row (340 a 10,000; Divine 50% of eggs, bosses 80%); Formula C uses the danger row below
either way. Full CSV: `egg_tables_exact.csv` (also the live dungeon rows).

**Ordinary kills** (exact):

| Danger | Live: egg / 10,000 kills | Live: C / U / R / L / D (per 10,000 eggs) | Live: Divine eggs / 10,000 kills | C: egg / 10,000 kills | C: C / U / R / L / D | C: Divine eggs / 10,000 kills |
|---|---|---|---|---|---|---|
| 1 | 70 | 6,400 / 2,000 / 1,200 / 400 / 0 | 0.00 | 70 | 7,165 / 2,148 / 573 / 107 / 7 | 0.049 |
| 2 | 100 | 5,800 / 2,000 / 1,200 / 800 / 200 | 2.00 | 100 | 6,969 / 2,257 / 641 / 125 / 8 | 0.080 |
| 3 | 130 | 5,200 / 2,000 / 1,200 / 800 / 800 | 10.40 | 130 | 6,763 / 2,366 / 715 / 146 / 10 | 0.130 |
| 4 | 160 | 4,600 / 2,000 / 1,200 / 800 / 1,400 | 22.40 | 160 | 6,549 / 2,474 / 796 / 169 / 12 | 0.192 |
| 5 | 190 | 4,000 / 2,000 / 1,200 / 800 / 2,000 | 38.00 | 190 | 6,325 / 2,580 / 884 / 196 / 15 | 0.285 |
| 6 | 220 | 3,400 / 2,000 / 1,200 / 800 / 2,600 | 57.20 | 220 | 6,092 / 2,684 / 979 / 227 / 18 | 0.396 |
| 7 | 250 | 2,800 / 2,000 / 1,200 / 800 / 3,200 | 80.00 | 250 | 5,851 / 2,784 / 1,082 / 261 / 22 | 0.550 |
| 8 | 280 | 2,200 / 2,000 / 1,200 / 800 / 3,800 | 106.40 | 280 | 5,603 / 2,879 / 1,191 / 301 / 26 | 0.728 |
| 9 | 310 | 1,600 / 2,000 / 1,200 / 800 / 4,400 | 136.40 | 310 | 5,349 / 2,968 / 1,308 / 344 / 31 | 0.961 |
| 10 | 340 | 1,000 / 2,000 / 1,200 / 800 / 5,000 | 170.00 | 340 | 5,089 / 3,050 / 1,431 / 393 / 37 | 1.258 |
| 11 | 370 | 400 / 2,000 / 1,200 / 800 / 5,600 | 207.20 | 340 | 4,826 / 3,123 / 1,560 / 447 / 44 | 1.496 |
| 12 | 400 | 0 / 1,800 / 1,200 / 800 / 6,200 | 248.00 | 340 | 4,558 / 3,187 / 1,695 / 507 / 53 | 1.802 |
| 13 | 430 | 0 / 1,200 / 1,200 / 800 / 6,800 | 292.40 | 340 | 4,291 / 3,239 / 1,835 / 573 / 62 | 2.108 |
| 14 | 460 | 0 / 600 / 1,200 / 800 / 7,400 | 340.40 | 340 | 4,023 / 3,280 / 1,979 / 645 / 73 | 2.482 |
| 15 | 490 | 0 / 0 / 1,200 / 800 / 8,000 | 392.00 | 340 | 3,757 / 3,309 / 2,126 / 723 / 85 | 2.890 |
| 16 | 520 | 0 / 0 / 600 / 800 / 8,600 | 447.20 | 340 | 3,496 / 3,324 / 2,274 / 807 / 99 | 3.366 |
| 17 | 550 | 0 / 0 / 0 / 800 / 9,200 | 506.00 | 340 | 3,240 / 3,326 / 2,423 / 897 / 114 | 3.876 |
| 18 | 580 | 0 / 0 / 0 / 200 / 9,800 | 568.40 | 340 | 2,989 / 3,315 / 2,571 / 993 / 132 | 4.488 |
| 19 | 610 | 0 / 0 / 0 / 0 / 10,000 | 610.00 | 340 | 2,746 / 3,290 / 2,717 / 1,095 / 152 | 5.168 |
| 20 | 640 | 0 / 0 / 0 / 0 / 10,000 | 640.00 | 340 | 2,513 / 3,251 / 2,859 / 1,203 / 174 | 5.916 |

**Bosses** (exact):

| Danger | Live: egg / 10,000 kills | Live: C / U / R / L / D (per 10,000 eggs) | Live: Divine eggs / 10,000 kills | C: egg / 10,000 kills | C: C / U / R / L / D | C: Divine eggs / 10,000 kills |
|---|---|---|---|---|---|---|
| 1 | 2,500 | 3,400 / 2,000 / 1,200 / 800 / 2,600 | 650.00 | 2,500 | 6,325 / 2,580 / 884 / 196 / 15 | 3.750 |
| 2 | 2,500 | 2,800 / 2,000 / 1,200 / 800 / 3,200 | 800.00 | 2,500 | 6,092 / 2,684 / 979 / 227 / 18 | 4.500 |
| 3 | 2,500 | 2,200 / 2,000 / 1,200 / 800 / 3,800 | 950.00 | 2,500 | 5,851 / 2,784 / 1,082 / 261 / 22 | 5.500 |
| 4 | 2,500 | 1,600 / 2,000 / 1,200 / 800 / 4,400 | 1,100.00 | 2,500 | 5,603 / 2,879 / 1,191 / 301 / 26 | 6.500 |
| 5 | 2,500 | 1,000 / 2,000 / 1,200 / 800 / 5,000 | 1,250.00 | 2,500 | 5,349 / 2,968 / 1,308 / 344 / 31 | 7.750 |
| 6 | 2,500 | 400 / 2,000 / 1,200 / 800 / 5,600 | 1,400.00 | 2,500 | 5,089 / 3,050 / 1,431 / 393 / 37 | 9.250 |
| 7 | 2,500 | 0 / 1,800 / 1,200 / 800 / 6,200 | 1,550.00 | 2,500 | 4,826 / 3,123 / 1,560 / 447 / 44 | 11.000 |
| 8 | 2,500 | 0 / 1,200 / 1,200 / 800 / 6,800 | 1,700.00 | 2,500 | 4,558 / 3,187 / 1,695 / 507 / 53 | 13.250 |
| 9 | 2,500 | 0 / 600 / 1,200 / 800 / 7,400 | 1,850.00 | 2,500 | 4,291 / 3,239 / 1,835 / 573 / 62 | 15.500 |
| 10 | 2,500 | 0 / 0 / 1,200 / 800 / 8,000 | 2,000.00 | 2,500 | 4,023 / 3,280 / 1,979 / 645 / 73 | 18.250 |
| 11 | 2,500 | 0 / 0 / 600 / 800 / 8,600 | 2,150.00 | 2,500 | 3,757 / 3,309 / 2,126 / 723 / 85 | 21.250 |
| 12 | 2,500 | 0 / 0 / 0 / 800 / 9,200 | 2,300.00 | 2,500 | 3,496 / 3,324 / 2,274 / 807 / 99 | 24.750 |
| 13 | 2,500 | 0 / 0 / 0 / 200 / 9,800 | 2,450.00 | 2,500 | 3,240 / 3,326 / 2,423 / 897 / 114 | 28.500 |
| 14 | 2,500 | 0 / 0 / 0 / 0 / 10,000 | 2,500.00 | 2,500 | 2,989 / 3,315 / 2,571 / 993 / 132 | 33.000 |
| 15 | 2,500 | 0 / 0 / 0 / 0 / 10,000 | 2,500.00 | 2,500 | 2,746 / 3,290 / 2,717 / 1,095 / 152 | 38.000 |
| 16 | 2,500 | 0 / 0 / 0 / 0 / 10,000 | 2,500.00 | 2,500 | 2,513 / 3,251 / 2,859 / 1,203 / 174 | 43.500 |
| 17 | 2,500 | 0 / 0 / 0 / 0 / 10,000 | 2,500.00 | 2,500 | 2,290 / 3,200 / 2,996 / 1,316 / 198 | 49.500 |
| 18 | 2,500 | 0 / 0 / 0 / 0 / 10,000 | 2,500.00 | 2,500 | 2,079 / 3,136 / 3,127 / 1,433 / 225 | 56.250 |
| 19 | 2,500 | 0 / 0 / 0 / 0 / 10,000 | 2,500.00 | 2,500 | 1,879 / 3,062 / 3,251 / 1,554 / 254 | 63.500 |
| 20 | 2,500 | 0 / 0 / 0 / 0 / 10,000 | 2,500.00 | 2,500 | 1,692 / 2,977 / 3,366 / 1,679 / 286 | 71.500 |


### 11.3 Measured: the real kill path matches the exact numbers

`kill_path_measured` (`crates/kernel/tests/pet_config.rs`): real kills through `World::strike`,
`hurt_monster` and `pets_on_kill` under each formula, a permadeath player killer, two seed sets
(4600+ and 4700+); 3,680,000 kills in all. "Tier 10, danger 20" is a monster of a danger 20
dungeon. Every row also checks the **telemetry**: the eggs counted on the player row equal the
eggs that dropped, and the resident row stays at zero. Measured (kernel simulation).

| Formula | Enemy | Tier | Danger | Forager | Kills (2 seed sets) | Eggs / 10,000 measured | Exact | z (each set) | Divine per 1,000 eggs measured | Exact | Chi-square of the rarity split (each set, 4 df) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| live | grey-wolf | 1 | 1 | - | 200,000 | 74.7 | 70 | +2.84, +0.72 | 0.0 | 0.0 | 1.41, 4.41 |
| live | old-grizzly | 1 | 1 | - | 40,000 | 2511.8 | 2500 | +0.36, +0.41 | 259.6 | 260.0 | 9.65, 4.23 |
| live | grey-wolf | 5 | 5 | - | 200,000 | 194.3 | 190 | +1.09, +0.90 | 210.8 | 200.0 | 17.00, 2.75 |
| live | old-grizzly | 5 | 5 | - | 40,000 | 2457.0 | 2500 | -1.32, -1.49 | 502.0 | 500.0 | 1.32, 2.00 |
| live | grey-wolf | 10 | 10 | - | 200,000 | 341.7 | 340 | +0.03, +0.56 | 514.6 | 500.0 | 19.73, 7.12 |
| live | old-grizzly | 10 | 10 | - | 40,000 | 2491.5 | 2500 | -0.62, +0.07 | 802.2 | 800.0 | 3.52, 0.70 |
| live | grey-wolf | 15 | 15 | - | 200,000 | 489.1 | 490 | -0.56, +0.31 | 798.8 | 800.0 | 0.36, 0.16 |
| live | old-grizzly | 15 | 15 | - | 40,000 | 2531.2 | 2500 | +0.13, +1.91 | 1000.0 | 1000.0 | 0.00, 0.00 |
| live | grey-wolf | 20 | 20 | - | 200,000 | 638.6 | 640 | +0.27, -0.62 | 1000.0 | 1000.0 | 0.00, 0.00 |
| live | old-grizzly | 20 | 20 | - | 40,000 | 2464.5 | 2500 | -2.04, -0.28 | 1000.0 | 1000.0 | 0.00, 0.00 |
| live | grey-wolf | 10 | 20 | - | 200,000 | 336.1 | 340 | -0.02, -1.33 | 501.9 | 500.0 | 5.96, 1.95 |
| live | old-grizzly | 10 | 20 | - | 40,000 | 2526.0 | 2500 | +1.11, +0.59 | 805.5 | 800.0 | 5.82, 0.18 |
| live | grey-wolf | 10 | 10 | +239% | 200,000 | 1149.7 | 1152 | -0.09, -0.37 | 500.0 | 500.0 | 1.83, 1.93 |
| live | grey-wolf | 20 | 20 | +239% | 200,000 | 2174.8 | 2169 | -0.69, +1.57 | 1000.0 | 1000.0 | 0.00, 0.00 |
| C | grey-wolf | 1 | 1 | - | 200,000 | 72.0 | 70 | +0.64, +0.83 | 0.0 | 0.7 | 1.73, 1.15 |
| C | old-grizzly | 1 | 1 | - | 40,000 | 2477.2 | 2500 | -0.65, -0.83 | 1.7 | 1.5 | 2.89, 5.74 |
| C | grey-wolf | 5 | 5 | - | 200,000 | 190.4 | 190 | -0.23, +0.42 | 1.6 | 1.5 | 5.46, 6.51 |
| C | old-grizzly | 5 | 5 | - | 40,000 | 2466.2 | 2500 | -0.52, -1.68 | 3.4 | 3.1 | 1.14, 2.01 |
| C | grey-wolf | 10 | 10 | - | 200,000 | 339.8 | 340 | +0.21, -0.30 | 4.1 | 3.7 | 2.71, 15.12 |
| C | old-grizzly | 10 | 10 | - | 40,000 | 2472.8 | 2500 | -0.88, -0.90 | 7.8 | 7.3 | 6.45, 3.27 |
| C | grey-wolf | 15 | 15 | - | 200,000 | 341.8 | 340 | +0.96, -0.33 | 8.6 | 8.5 | 3.27, 3.57 |
| C | old-grizzly | 15 | 15 | - | 40,000 | 2501.5 | 2500 | +0.38, -0.28 | 13.9 | 15.2 | 4.18, 2.48 |
| C | grey-wolf | 20 | 20 | - | 200,000 | 342.9 | 340 | -0.12, +1.15 | 16.9 | 17.4 | 4.51, 4.73 |
| C | old-grizzly | 20 | 20 | - | 40,000 | 2509.8 | 2500 | +1.62, -0.98 | 29.9 | 28.6 | 2.21, 2.65 |
| C | grey-wolf | 10 | 20 | - | 200,000 | 341.6 | 340 | -0.58, +1.15 | 19.3 | 17.4 | 1.53, 3.54 |
| C | old-grizzly | 10 | 20 | - | 40,000 | 2475.8 | 2500 | -0.23, -1.36 | 26.1 | 28.6 | 3.81, 1.92 |
| C | grey-wolf | 10 | 10 | +239% | 200,000 | 1153.0 | 1152 | -0.60, +0.80 | 3.4 | 3.7 | 3.65, 0.31 |
| C | grey-wolf | 20 | 20 | +239% | 200,000 | 1156.0 | 1152 | +0.23, +0.57 | 17.7 | 17.4 | 1.05, 1.94 |

Every egg rate is within 3 standard errors of exact (the largest, +2.84, is one of 56 rows and
its other seed set gives +0.72). Rarities whose exact share is 0 never appeared. Three rarity
splits (live tier 5 and tier 10 wolves, Formula C danger 10 wolf) have chi-square 15-20 in one
seed set and 2.7-7.1 in the other (4 df; 56 tests, so a few high values are expected noise); the
Formula C one turns on a cell of about 13 expected Divine eggs. The fast test
`formula_c_goes_by_danger_in_the_kill_path` asserts the danger-20 dungeon case on every run:
Formula C gives the danger 20 boss table, the live formula the tier 10 one.

### 11.4 Forager's maximum effect

Only the killer's **active** pet counts, a pet rolls each ability once (no two Forager slots),
and nothing else raises the egg chance (`World::pets_on_kill` reads only Forager; the loot
luck knobs do not apply to eggs). So the most there is is one Divine pet, level 10, quality 100:
**+239%, the chance times 3.39** (exact, `Pet::power`). It multiplies frequency only, under both
formulas (and caps at 100% only for a boss under a stronger bonus than exists: 2,500 x 3.39 =
8,475).

| Forager (exact) | Level 1, quality 50 | Level 10, quality 100 |
|---|---|---|
| Common | +40% | +114% |
| Uncommon | +48% | +136% |
| Rare | +58% | +165% |
| Legendary | +70% | +199% |
| Divine | +84% | **+239%** |

| Best Forager, ordinary kills (exact) | Live egg / 10,000 | with Forager | Live Divine eggs / 10,000 | with Forager | C egg / 10,000 | with Forager | C Divine eggs / 10,000 | with Forager |
|---|---|---|---|---|---|---|---|---|
| Danger 5 | 190 | 644 | 38.0 | 128.8 | 190 | 644 | 0.29 | 0.97 |
| Danger 10 | 340 | 1,152 | 170.0 | 576.0 | 340 | 1,152 | 1.26 | 4.26 |
| Danger 15 | 490 | 1,661 | 392.0 | 1,328.8 | 340 | 1,152 | 2.89 | 9.79 |
| Danger 20 | 640 | 2,169 | 640.0 | 2,169.0 | 340 | 1,152 | 5.92 | 20.04 |
| Boss, any danger | 2,500 | 8,475 | 650-2,500 | 2,204-8,475 | 2,500 | 8,475 | 3.75-71.5 | 12.7-242.4 |

Measured (§11.3): with the best Forager at danger 20, 2,174.8 eggs per 10,000 kills live (exact
2,169) and 1,156.0 under C (exact 1,152); at danger 10, 1,149.7 and 1,153.0 (exact 1,152).
Projected, at 600 kills an hour at danger 20 with the best Forager: live 130 Divine eggs an hour;
Formula C 69 eggs an hour of which 1.2 Divine. Under C, Forager stays the strongest egg lever
(x3.39) but cannot make Divine common: Divine is still 1.74% of the eggs it adds.

### 11.5 Hatching up and Divine pet supply

Exact: one hatch in twelve goes a rarity higher (live). Measured: 240,000 hatches of each egg
rarity through `pet::hatch_with` under each rule (live 0.0830-0.0844 up below Divine; `no-divine`
gives 0 Legendary to Divine and keeps the others; `off` gives 0 everywhere), and 600 Legendary
eggs through the world's incubator (live: 52 Divine pets, 0.0867; the telemetry's
`egg_hatched_up` counted the same 52). `hatching_up_measured.csv`.

Divine pets per 10,000 kills if every egg found is hatched (exact: Divine eggs + Legendary eggs
/ 12), and the part hatching up gives:

| Danger | Live: Divine pets / 10,000 ordinary kills | from hatching up | C: Divine pets / 10,000 ordinary kills | from hatching up | C bosses: Divine pets / 10,000 | from hatching up |
|---|---|---|---|---|---|---|
| 1 | 0.23 | 100% (no Divine eggs at tier 1) | 0.111 | 56.0% | 7.83 | 52.1% |
| 5 | 39.27 | 3.2% | 0.595 | 52.1% | 14.92 | 48.0% |
| 10 | 172.27 | 1.3% | 2.372 | 46.9% | 31.69 | 42.4% |
| 15 | 395.27 | 0.8% | 4.939 | 41.5% | 60.81 | 37.5% |
| 19 | 610.00 | 0% | 8.271 | 37.5% | 95.88 | 33.8% |
| 20 | 640.00 | 0% | 9.325 | 36.5% | 106.48 | 32.9% |

Under the live formula hatching up hardly matters (Divine eggs are already common). **Under
Formula C it is a third to a half of all Divine pets from kills**: `no-divine` or `off` cuts
Divine pets from kills by 33-56% (exact, by danger). It also matters for the incubator: while
Legendary eggs are sold at 1.5M and hatch up 1 in 12, a Divine *pet* can be bought for 18M
gold on average (12 x 1.5M; projected expectation, with the usual luck spread), whether or not
Divine eggs are sold (§11.6).

### 11.6 Legendary and Divine eggs out of the incubator

Built as `--egg-incubator-top` (off by default); test
`the_incubator_option_keeps_legendary_and_divine_off_the_shelf` (refused purchases cost
nothing; sold eggs are burned and counted). Evaluated, nothing decided:

| | Today (incubator sells all five) | Top = Rare (no Legendary, no Divine) | Top = Legendary (no Divine) |
|---|---|---|---|
| Divine egg value ceiling (exact rule) | 6M: no buyer pays more on the Market while the Sitter sells one for 6M (default guide 4.8M) | None from an NPC: the Market alone sets it (hard cap `town::MAX_PRICE`, 2,000M a unit) | None for Divine eggs; a Divine **pet** stays buyable at about 18M on average through Legendary eggs hatching up (projected; 0 with `--egg-hatch-up=no-divine`) |
| Legendary ceiling | 1.5M | Market only | 1.5M |
| Gold sink volume (projected) | Live formula: about 0 from Divine eggs, because residents list 106-121 Divine eggs an hour per 100 residents (measured §11.7) and sell at the Market guide (default 4.8M) or lower, so a buyer rarely needs the 6M one. Formula C: residents list 0-2 an hour (measured), so the incubator becomes the main Divine source and each sale burns 6M | Lost: 6M a Divine and 1.5M a Legendary bought. Projected at 1 / 10 / 100 Divine eggs a day that buyers would have taken from the Sitter: 6M / 60M / 600M gold a day not burned (plus 1.5M a Legendary) | Lost: 6M a Divine. Legendary sales may rise (the hatch-up route) |
| Supply (exact) | Unlimited for gold, plus drops | Divine eggs only from kills (§11.2), the premium pass (tier 30, one a season) and admin; Legendary from kills, the world event boss looter egg (5% of its eggs), the free pass (tier 30) and the premium pass (tiers 10, 20) | As left, plus Legendary eggs for 1.5M |
| Supply, projected per player hour (600 kills an hour, danger 20) | Live: 38.4 Divine eggs; C: 0.35 | Same drops: live 38.4 Divine eggs an hour, C 0.35 (and 2.45 Legendary, 0.20 more Divine pets by hatching up) | Same |

The demand figures in the gold-sink row are assumptions, not measurements: no buyer is modelled
and the live server's incubator sales were never counted. They are now (`egg_incubator`,
`egg_incubator_gold`): a week of live telemetry gives the real volume this option would remove.

### 11.7 Resident supply apart from player supply

`residents_and_players_measured`: a matured world, 300 s warm-up, then one simulated hour, under
the live formula and Formula C (same seed: the same kills, only the eggs differ). Every figure
is read from the new telemetry rows, so residents and players are never mixed. Measured
(kernel simulation, no human play); worth at default guide prices is projected.

| Seed | World | Formula | Row | Eggs made / h (C / U / R / L / D) | Of which boss kills (C / U / R / L / D) | Eggs listed / h | Worth at default guide / h (projected) |
|---|---|---|---|---|---|---|---|
| 107 | 100 residents | live | resident | 391 / 179 / 114 / 59 / **120** | 12 / 14 / 12 / 1 / 29 | 2,205 | 707M |
| 107 | 100 residents | C | resident | 571 / 213 / 58 / 19 / **2** | 38 / 20 / 6 / 3 / 1 | 2,393 | 82M |
| 108 | 100 residents | live | resident | 391 / 158 / 92 / 63 / **121** | 22 / 12 / 8 / 6 / 35 | 1,472 | 708M |
| 108 | 100 residents | C | resident | 530 / 202 / 72 / 21 / **0** | 45 / 24 / 11 / 3 / 0 | 1,527 | 77M |
| 107 | 100 residents + 20 stand-in player accounts | live | resident | 361 / 167 / 106 / 66 / **106** | 23 / 12 / 13 / 8 / 30 | 1,943 | 644M |
| 107 | same | live | permadeath (players) | 66 / 14 / 16 / 4 / **4** | 0 / 0 / 0 / 1 / 0 | 0 | 32M |
| 107 | same | C | resident | 528 / 208 / 64 / 6 / **0** | 57 / 18 / 10 / 1 / 0 | 2,119 | 57M |
| 107 | same | C | permadeath (players) | 76 / 22 / 5 / 1 / **0** | 1 / 0 / 0 / 0 / 0 | 0 | 6M |

Notes: residents hunt rings 1-11 and dungeons of danger 10 only (kills by danger are in the CSVs),
so they rolled no danger 11-20 dungeon eggs in either run; the same kills give 825-863 eggs an
hour under both formulas (the chance is the same to danger 10), and Formula C turns 120 Divine
eggs an hour into 0-2. Residents' eggs go to their basket and they list them all ("listed"
counts listings: a relisted egg counts again); with no player buying, none sold. The stand-in
players (resident brains in player characters) do not pick up loot, so their eggs expired with
their bags: the `destroyed` column on their row matched their eggs found (65/12/14/4/4 of
66/14/16/4/4 live; the rest still on the ground), the egg books balanced (`pet_audit`) at the
end of every run. Real players' kill rates and pickup are not modelled.

### 11.8 Lifecycle telemetry (live, approved)

`crates/kernel/src/pet_econ.rs`: `PetEcon` (counters by row: permadeath, softcore, resident,
tester, admin) and `EggLedger` (`Ledger::eggs`: eggs and pets minted and burned by rarity),
`World::pet_audit` (held = minted - burned), `World::egg_stock`, and `World::economy_lines`,
which appends 31 columns to every `economy.tsv` line and adds `resident` and `tester` lines.
Columns and their order: [economy-config.md](economy-config.md#egg-and-pet-columns-kernelsrcpet_econrs-since-2026-12-15-s46).

Counted where it happens: eggs made (kill, boss, loot table or event, journey, incubator,
admin), a resident's find with a full basket, Market listings, sales and purchases (from the
exchange's own fills, `Exchange::egg_fills`, so trades matched when a player comes back are
counted too), egg items traded hand to hand, hatches and hatch-ups, pets released, rerolled
and levelled (with gold), egg items lost to a death or destroyed with a bag, and eggs and pets
restored from or evicted to a save. There is no NPC buy-back of eggs in the game. Saves are
unchanged (the counters run from the world's start, like `econ.rs`): no new persisted fields,
no protocol change. Tests: `egg_and_pet_lifecycle_is_counted_by_who` (every flow on its row,
`pet_audit` after each step, the TSV shape), `residents_eggs_are_counted_apart`.

### 11.9 Possible sinks for duplicate pets and eggs (documented only; nothing built)

Today a duplicate is a free reroll (hatch) or a Market sale; releasing gives nothing (§5).
Options for the balancing audit, each with what it would take out and its risk:

| Sink | What it removes | Risks and notes | What to measure first (now in telemetry) |
|---|---|---|---|
| **Fusion**: N pets or eggs of one rarity make one of the next | Eggs and pets of every rarity | A new Divine faucet: at N = 5, five Legendary eggs make a Divine; under Formula C that would outrun drops (Legendary is 7x Divine at danger 20). N must exceed what hatch-up already gives (12 Legendary eggs give one Divine pet on average) | `egg_hatched`, `egg_hatched_up`, `pets_held` by rarity |
| **Feeding**: a duplicate egg or pet as experience for another pet | Eggs, pets | Competes with the gold level-up sink (11.4M-57M a pet to level 10): every level fed is gold not burned. A partial credit (one egg = part of a level) keeps both | `pet_levels`, `pet_level_gold` |
| **Release for a refund in gold** | Pets | Creates gold: a new source to ledger and cap; against "no unauthorized currency creation" unless it is below what was burned for the pet | `pet_released` |
| **Release for a material** (a token used for rerolls or the incubator) | Pets | No gold made; needs an item (content freeze: needs approval) | `pet_released`, `pet_rerolls` |
| **Trade-in at the Pet Sitter**: duplicate eggs toward a reroll discount | Eggs | Lowers the reroll sink (3.75M a Divine reroll) by the discount | `pet_rerolls`, `pet_reroll_gold`, `egg_listed` |

None changes the game until Austin chooses one; each would need its own ledger flow and test.

### 11.10 Impact of each adjustment, separately

| Adjustment (each alone, against live) | Status | Measured or exact impact |
|---|---|---|
| Formula C (kill eggs by danger, Divine never above 1.74% of ordinary eggs, 2.86% of a boss's) | Built, off (`--egg-formula-c`) | Divine eggs per 10,000 ordinary kills: danger 10, 170 to 1.26; danger 20, 640 to 5.92 (exact; matched by 3.68M measured kills). Residents (100, one hour): 106-121 Divine eggs to 0-2; 707M to 77-82M of eggs at default guide (measured eggs, projected worth). Total eggs unchanged to danger 10, flat 3.4% after (was up to 6.4%) |
| Danger instead of dungeon tier (inside Formula C) | Built with C | A danger 20 dungeon's ordinary eggs: Divine 1.26 a 10,000 kills if C went by its tier 10, 5.92 by its danger 20 (exact; measured 19.3 vs 17.4 per 1,000 eggs). Residents measured no danger 11-20 dungeon kills: 0 measured impact on them |
| Legendary and Divine off the incubator | Built, off (`--egg-incubator-top=Rare`) | Divine ceiling 6M to none (Market only). Sink: about 0 lost under the live formula (residents' Market supply undercuts 6M; projected), 6M per Divine and 1.5M per Legendary otherwise (volume unmeasured: now in telemetry). Supply from the Sitter: unlimited to 0 |
| Divine only off the incubator | Built, off (`--egg-incubator-top=Legendary`) | As above for Divine; a Divine pet remains buyable at about 18M on average via Legendary eggs hatching up (projected) |
| Hatching up capped below Divine | Built, off (`--egg-hatch-up=no-divine`) | Divine pets from kills: live -0% to -3.2% from danger 5 up (at danger 1-2 it is most of a tiny number: 0.23 and 2.67 a 10,000 kills); Formula C -33% to -56% (exact); measured 0 of 240,000 Legendary hatches went Divine |
| Hatching up off | Built, off (`--egg-hatch-up=off`) | Same Divine effect as above; every rarity hatches as its egg (measured 0 of 240,000 at each rarity) |
| Forager (no change proposed) | Measured | Maximum x3.39 egg chance (one active Divine pet, level 10, quality 100); best case 2,169 eggs a 10,000 kills at danger 20 live, 1,152 under C (measured 2,175 and 1,156) |
| Egg and pet telemetry | **Live** (approved) | No gameplay effect: no roll, price or save changed; 31 columns and 2 rows in `economy.tsv` |

### 11.11 Decisions only Austin can make

1. **Formula C as is, or other numbers** (its anchors are first passes): it decides 0.07-1.74%
   Divine by danger; the figure that decides is Divine eggs per 10,000 kills at danger 20
   (5.92 under C against 640 today).
2. **Danger for dungeons** (C does by default): whether a danger 20 dungeon's eggs are danger 20
   eggs (5.92 Divine a 10,000) or tier 10 (1.26).
3. **The incubator**: keep (a known 6M ceiling and gold sink), take Divine off, or take
   Legendary and Divine off. Deciding figure: the live `egg_incubator` / `egg_incubator_gold`
   volume, which telemetry now records; and whether 18M via Legendary eggs is an acceptable
   route to a Divine pet.
4. **Hatching up** under Formula C: keep (a third to a half of Divine pets from kills), cap
   below Divine, or stop it.
5. **Forager**: keep at x3.39, cap, or lower its base (it stays on frequency only in C).
6. **Duplicate sink**, if any, from §11.9.
7. **Residents' eggs**: residents make about 800-860 eggs an hour per 100 (all listed for sale);
   whether bots should feed the egg Market, and at which price (economy decision).

### 11.12 How to reproduce

From `LotL/` (CSVs to `LOTL_BENCH_OUT`, default `target/pet-config`):

```
cargo test --release -p lw-kernel --test pet_config -- --nocapture                                         # fast tests
cargo test --release -p lw-kernel --test pet_config egg_tables_exact -- --ignored --nocapture                # exact tables
cargo test --release -p lw-kernel --test pet_config kill_path_measured -- --ignored --nocapture              # 1.84M kills, ~15 s (LOTL_PET_SEED_BASE=4700 for the second set)
cargo test --release -p lw-kernel --test pet_config hatching_up_measured -- --ignored --nocapture            # ~5 s
cargo test --release -p lw-kernel --test pet_config residents_and_players_measured -- --ignored --nocapture  # 2 seeds x 2 formulas x 1 h, ~13 min
LOTL_PET_VISITORS=20 LOTL_PET_SEEDS=107 cargo test --release -p lw-kernel --test pet_config residents_and_players_measured -- --ignored --nocapture
```

## Egg families (UX-139, Austin 2026-12-18)

Each egg's picture hints at what it hatches. Families: dinosaur, cat, animal, mystery (any).
Stored in the egg item's variant bits (`item::egg_item_of`, 0 = mystery, so every older egg is
a mystery egg) and, in the basket and incubator, as the egg's picture (`pet::EGG_LOOKS` by
family). `pet::hatch` picks a species of the egg's family; rarity odds and hatching-up are
unchanged. Monster and dungeon drops roll a family (a quarter mystery); the Pet Sitter, the
Market (which trades eggs by rarity) and journey rewards give mystery eggs.
