# Day-zero economy baseline (ECON-BASE, 2026-12-18)

Austin's directives of 2026-12-18 (20:56, 20:58 and 22:17-22:18 UTC, word for word in
[day-zero-economy-directive-2026-12-18.md](day-zero-economy-directive-2026-12-18.md)): rebuild
the default economy from day zero at 1M gold = $1, cut ordinary equipment generation where needed
AND give every item and rarity a substantially cheaper, individually balanced default price,
validate both together, and present the configuration for review. **Everything here is a
candidate, off by default. Nothing is live.** Register rows ECON-BASE-01..12.

Labels: **measured** = the kernel killed real monsters / cleared real dungeons under
`deploy/server.args` (+ the flag named); **modeled** = an assumption-driven model (named).

## 1. Why Austin's 12 items came to 129M (measured)

The live guide is `town::WEAPON_PRICES`/`RING_PRICES` by tier times `RARITY_PRICE_PCT`
1/2/5/20/100 (no `items.json` value or guide overrides; the SB-05 registry was never wired in).
All 12 listings match that formula to within Market drift. Live prices value one D20 realm hour
(1,000 kills, 6 elites) at about 13B and a D10 hour at about 418M, against Austin's 2-4M and
150-500K. The candidate registry (SB-05) is not the fix by itself: it prices each item as if a
whole farming hour produced only it, so an hour's sum is still far over the targets.

Under the baseline the same 12 items are worth **231K** (Common Warbow T6 2.2K, Rare Duster T4
12K, Rare Thermite Grenade T6 17K, Rare Exo Rig T8 170K, Rare Platinum Ring of VIT T4 13K, ...;
`decision-package/day-zero-2026-12-18/baseline_registry.csv`). His session telemetry
(`tools/session-report.sh`, run 50402290059, aggregates in
`decision-package/day-zero-2026-12-18/austin_session_2026-12-18.txt`): 27 pieces dropped into
his bags in about 20 minutes on world :7778 (two per minute of ordinary equipment, the
oversupply this baseline cuts). His characters are testers, so `economy.tsv` leaves them out by
design. `mint_restored` 401M (:7778) and `burn_restored` 201M (:7777) are not new gold: they
count gold carried and banked by characters entering a world (`World::restore`, and coins in
restored bags) and leaving it, so a character moving between worlds is minted in one and burned
in the other. Across worlds they cancel; this one exceeds the other because staff accounts
carried admin-granted gold.

## 2. Ordinary equipment generation by source (measured, live flags)

| Source | Ordinary pieces today | Under `--fewer-drops` |
|---|---|---|
| Open-world ordinary kill | 5-11% a kill (`GEAR_PCT` by ring): ~30/h at D1, ~110/h at D20 | `FEWER_DROPS_OPEN_PCT` keeps 60% (D1-2), 50, 40, 30, 25, 20, 17, 15% (D15-20): ~18/h at D1, ~17/h at D20 |
| Ordinary kill in a dungeon or the Abyss | same rows | `FEWER_DROPS_DUNGEON_PCT`: all 100% (no cut: dungeons need it to pay ~1.25x the realm, REV-102) |
| Elites (lair and region bosses) | 1.5 pieces each (~9/h at 6 an hour) | unchanged |
| Dungeon bosses, dungeon table rows | 1-2 pieces a clear + rows | unchanged |
| Abyss stage bosses (REV-087) | one T8 Uncommon/Rare a stage per looter | unchanged |
| Abyss throne, event bosses | finale / event rows | unchanged |
| Found eggs (open world) | 40 + 30 x tier per 10,000 kills (~34/h) | same keep percent as gear |
| Guaranteed rewards (pass, calendar, missions) | gold and eggs; no ordinary equipment | unchanged |

Every cut piece or egg is replaced by nothing, and each surviving one is 100/keep times likelier
Legendary or Divine (`progression::thin_top`, `pet::EggConfig::kill_egg_thinned`), so
**Legendary and Divine per kill are exactly unchanged** (tested from the rows). Uncommon and Rare
keep their share of what drops. Measured with the flag: realm pieces per 20,000 kills fall from
1,000-2,145 to 300-650. For an organised four, danger 10-20 dungeons pay 0.78-1.91x the realm
hour (median about 1.2x, Austin's D2 asked ~1.25x); danger 1-9 dungeons mostly 0.6-0.8x
(Wolf Den, Goblin Warren, Orc Stronghold, Renegade Keep, Demon Pit, Witchmire, Overgrown Crypt;
Forgotten Hamlet 1.19x, Quarantine Sector 1.29x). Raising those needs their boss or table rows,
a loot decision (open item D-BASE-2).

**Correction (REV-103):** the eight rifle and pistol designs first reported here as retired
(`rifle-awp`, `rifle-hk417`, `rifle-scar-l`, `rifle-famas`, `rifle-karabiner-98k`, `pistol-ap-9`,
`pistol-desert-eagle-mark-xix`, `pistol-flare-gun`) are not retired. They are weapon variants
(`item::WEAPON_VARIANTS`): the same Rifle or Pistol of that tier with another name and picture,
worn by Soldiers and Gunslingers, dropping 1 weapon in 8 where the tier has one. Nothing was
wrong with the drops. Two real gaps were behind the report: the Market's search catalogue
(`town::catalogue`) left variants out, so a variant could be offered for sale but no one could
place a buy offer for it; and the baseline therefore had no row for them and priced them 0,
while the "live" comparison priced them at today's guide. Fixed: `town::catalogue` lists each
variant right after its standard gun (test in town.rs), and the baseline prices a variant
exactly like its standard gun at every rarity (40 more rows, 3,107 Market codes). Realm hours
moved by 1-4% only (all still within the bands).

## 3. Prices (registry, `tools/valuation/baseline.py`)

Median default price by tier and rarity (ordinary equipment):

| Tier | Common | Uncommon | Rare | Legendary | Divine |
|---|---|---|---|---|---|
| T0 | 170 | 600 | 2,100 | 15,000 | 60,000 |
| T2 | 440 | 1,100 | 3,500 | 40,000 | 160,000 |
| T4 | 1,100 | 2,700 | 8,700 | 120,000 | 480,000 |
| T6 | 2,100 | 5,200 | 17,000 | 1,000,000 | 6,000,000 |
| T8 | 14,000 | 35,000 | 110,000 | 2,500,000 | 15,000,000 |
| T10 | 42,000 | 110,000 | 340,000 | 10,000,000 | 75,000,000 |

How each line is set (the registry's `route` column says it for every row):
- **Ordinary gear**: a base by tier, fitted so the typical realm + elite hour at each danger
  meets the target (geometric between Austin's bands: D1 40K, D5 120K, D10 420K, D15 1.3M, D20
  3.0M), times a rarity factor (measured scarcity^0.75, at least 2.5x Uncommon and 8x Rare:
  "a meaningful upgrade", "rewarding"), times reach (classes that wear it, 0.8-1.3).
- **Legendary / Divine gear**: the tier's median on Austin's scale (T6-T8 Legendary 1-2.5M,
  T9-T10 6-10M; T6-T8 Divine 6-15M, T9-T10 40-75M; T0-T5 far lower, outgrown in hours), each
  piece keeping SB-05's spread. Drop rates unchanged.
- **Untiered**: SB-05's per-item acquisition-category value (Austin's SB-01 categories) on the
  dropped (plain) piece; Uncommon and Rare add the forge steps. Set pieces as SB-05. Forging a
  plain Untiered up to Rare costs only essence and ingots (a few million), so a plain piece is
  worth 40-99% of its Rare (median 96%; 15 pieces with no forge route equal their Rare). If
  Austin wants plain Untiered clearly cheaper, the Untiered forge steps must cost more: a forge
  decision, not a price.
- The game has one catalyst item (Divine Catalyst; "intermediate catalysts" are the same item at
  danger 10-15) and no pet items besides eggs; both are in the registry.
- **Ores**: 75% of the target hour at the metal's danger / ore an hour (GATH-011 rates). Bars,
  tools, food, potions: inputs + 10% (smelt), 15% (tools), 25% (cooking), 20% (brewing).
  **Fish**: solved so each rod's hour pays 75% of the target at its metal's danger.
- **Keys**: 35% of one clear's expected value, never above the shop's price (a ceiling the shop
  already sets); event and Abyss dungeons by the measured dungeon of the nearest danger; key ids
  no dungeon uses yet (33-63) keep today's guide. **Plans**: half of (the Untiered it makes - other inputs).
- **Abundant drops**: herb 40, essence 120, HP/MP potion 400, tinctures 2,000, recall 10,000,
  recall (Potion of Recall) 10,000, Fortune 25,000, stat elixir 40,000, found eggs C/U/R 2,500/8,000/30,000, Legendary/Divine
  eggs SB-05.

## 4. Hours by activity (measured drops x baseline prices; 800 resampled hours)

"Typical" leaves out Legendary, Divine, Untiered, set pieces, catalysts and plans; the last
column adds them (their sample is small, so that mean is noisy for dungeons).

| activity | D | target | today's prices, median | baseline median / mean / p90 / p99 (typical) | baseline mean incl. jackpots | vs realm |
|---|---|---|---|---|---|---|
| realm | 1 | 40K | 438K | 72K / 76K / 108K / 139K | 76K |  |
| realm | 2 | 53K | 553K | 88K / 90K / 124K / 164K | 90K |  |
| realm | 3 | 69K | 1.06M | 99K / 103K / 141K / 183K | 103K |  |
| realm | 4 | 91K | 2.79M | 122K / 126K / 165K / 206K | 127K |  |
| realm | 5 | 120K | 2.78M | 133K / 137K / 181K / 223K | 137K |  |
| realm | 6 | 180K | 9.06M | 267K / 269K / 360K / 454K | 270K |  |
| realm | 7 | 222K | 25.56M | 303K / 311K / 416K / 537K | 1.05M |  |
| realm | 8 | 275K | 27.50M | 333K / 337K / 437K / 524K | 342K |  |
| realm | 9 | 340K | 67.91M | 363K / 367K / 468K / 593K | 455K |  |
| realm | 10 | 420K | 176.81M | 526K / 533K / 668K / 830K | 2.13M |  |
| realm | 11 | 600K | 311.69M | 703K / 722K / 941K / 1.15M | 849K |  |
| realm | 12 | 728K | 326.40M | 727K / 732K / 945K / 1.17M | 2.79M |  |
| realm | 13 | 883K | 349.87M | 793K / 809K / 1.04M / 1.32M | 833K |  |
| realm | 14 | 1.07M | 689.73M | 1.26M / 1.30M / 1.78M / 2.26M | 1.35M |  |
| realm | 15 | 1.30M | 675.25M | 1.21M / 1.25M / 1.75M / 2.13M | 5.49M |  |
| realm | 16 | 1.70M | 804.18M | 1.49M / 1.53M / 2.09M / 2.66M | 6.02M |  |
| realm | 17 | 1.98M | 1.59B | 2.22M / 2.24M / 3.03M / 3.88M | 6.12M |  |
| realm | 18 | 2.31M | 1.58B | 2.21M / 2.23M / 2.95M / 3.62M | 10.44M |  |
| realm | 19 | 2.70M | 1.71B | 2.44M / 2.46M / 3.26M / 3.96M | 6.63M |  |
| realm | 20 | 3.00M | 3.10B | 2.87M / 2.95M / 3.90M / 5.11M | 10.63M |  |
| dungeon:blacksite | 15 | 1.30M | 1.29B | 2.03M / 2.06M / 2.65M / 3.34M | 2.06M | 1.68x |
| dungeon:broken-hour | 16 | 1.70M | 974.87M | 1.57M / 1.63M / 2.30M / 2.85M | 2.66M | 1.05x |
| dungeon:bunker-17 | 7 | 222K | 52.29M | 294K / 300K / 389K / 468K | 1.89M | 0.97x |
| dungeon:convergence | 20 | 3.00M | 3.90B | 3.46M / 3.49M / 4.59M / 5.64M | 155.63M | 1.21x |
| dungeon:crimson-monastery | 8 | 275K | 53.03M | 298K / 306K / 393K / 472K | 306K | 0.90x |
| dungeon:crownless-keep | 13 | 883K | 584.52M | 1.11M / 1.13M / 1.46M / 1.76M | 15.02M | 1.40x |
| dungeon:dead-observatory | 12 | 728K | 424.16M | 811K / 806K / 995K / 1.24M | 21.09M | 1.11x |
| dungeon:deadmans-crossing | 14 | 1.07M | 1.44B | 2.42M / 2.42M / 3.00M / 3.60M | 32.06M | 1.91x |
| dungeon:demon-pit | 5 | 120K | 2.45M | 81K / 87K / 127K / 164K | 87K | 0.61x |
| dungeon:forgotten-hamlet | 1 | 40K | 688K | 85K / 88K / 127K / 162K | 877K | 1.19x |
| dungeon:goblin-warren | 3 | 69K | 918K | 66K / 69K / 105K / 134K | 545K | 0.66x |
| dungeon:hollow-prison | 17 | 1.98M | 2.62B | 3.14M / 3.15M / 4.13M / 4.88M | 146.02M | 1.42x |
| dungeon:orc-stronghold | 3 | 69K | 1.02M | 70K / 74K / 106K / 133K | 254K | 0.70x |
| dungeon:overgrown-crypt | 9 | 340K | 83.77M | 282K / 290K / 385K / 470K | 8.26M | 0.78x |
| dungeon:primordial-grove | 11 | 600K | 563.35M | 1.05M / 1.05M / 1.33M / 1.56M | 1.05M | 1.49x |
| dungeon:quarantine-sector | 4 | 91K | 5.00M | 157K / 160K / 211K / 245K | 272K | 1.29x |
| dungeon:reflection | 18 | 2.31M | 2.04B | 2.69M / 2.73M / 3.70M / 4.41M | 9.87M | 1.22x |
| dungeon:renegade-keep | 4 | 91K | 2.74M | 77K / 81K / 109K / 162K | 83K | 0.63x |
| dungeon:riftbloom-hollow | 10 | 420K | 171.87M | 408K / 414K / 529K / 633K | 1.73M | 0.78x |
| dungeon:uncreation | 19 | 2.70M | 1.99B | 2.51M / 2.60M / 3.61M / 4.16M | 5.00M | 1.03x |
| dungeon:witchmire | 6 | 180K | 14.82M | 185K / 190K / 249K / 315K | 1.06M | 0.69x |
| dungeon:wolf-den | 2 | 53K | 519K | 58K / 61K / 91K / 125K | 2.80M | 0.66x |
| abyss (one run/kill) | 20 | - | 227.46M | 438K / 440K / 584K / 717K | 774K |  |
| event (one run/kill) | 6 | - | 969K | 12K / 19K / 39K / 70K | 19K |  |

"Today's prices" is today's guide on the same drops. Dungeons: clears an hour of a measured mixed four (clear time incl. failed runs + 5 min between runs, `measured/dung007_clears.csv`), 9 where unmeasured. Mining and fishing pay 75% of the fighting
hour at their danger by construction; refining and crafting add their margins (section 5). The
Abyss is a bonus visit (~3.5 min a run, opens when a realm closes); event bosses are danger 6.

## 5. Production chains (measured recipes x baseline prices)

`tools/valuation/chains.py` over the 6,036 conversions of `day_zero_chains.rs`: **0 loops that
pay**. Smelting +10%, tools +15%, cooking -23% median, the bench -99% (a bench piece costs far
more than a dropped one: it is a progression convenience, not a profit), forging -82% median
(forging up is how players spend materials for an item they want, never a money machine),
scrapping -90% median (the sink for unsold gear). Blueprints show +97% median because a plan is
valued at half the margin it unlocks. Full lists: `production_chains.md/.csv`.

## 6. Fresh-economy simulation (MODELED, `tools/econ-sim/day_zero_sim.py`)

N players start at 0 gold; launch day 4 h each, then 1.5 h a day; 12% weekly churn replaced by
new players; danger by active hours (D10 at 40 h, D20 at 300 h); hours split realm 55%,
dungeons 25%, mining 10%, fishing 5%, crafting 5%. Gold only from the game's real faucets
(missions + calendar + free pass 46K a day, claimed at 70%; dungeon coins Table B and pouches as
measured); burned by the Market's 2% tax and shop potions. Market spending is capped by the gold
that exists (velocity once a day). Full table: `fresh_economy_sim.md/.csv`.

Findings:
1. **Gold, not items, limits the launch Market.** A player holds ~1K gold after 1 h, ~33K after
   a day, ~225K after a week, while an hour's loot is worth 70K (D1) to 3M (D20) at the
   baseline. In the first day the Market can pay ~10-20% of the guide for what players want to
   sell; by day 30 it clears at the guide. Prices are not forced: this says players will trade
   lower than the guide at launch. Raising the faucets is a monetization/reward decision, not
   part of this candidate.
2. **Ordinary gear still outnumbers demand** even with the cuts (thousands of pieces a player a
   year against a few dozen worn). The sink is scrapping and the shop never buys (Austin's rule),
   so Commons trade near their scrap materials once a band is mature. With 1,000 players the
   cuts leave about a third fewer unsold ordinary pieces after day 1 (63K to 43K) and 40% fewer
   after a week (273K to 162K). Day 1 is mostly danger 1-6, where the cut is deliberately small
   (Austin: don't slow early progression) and those pieces are priced 170-5,000. If launch-day
   saturation of low tiers matters more than early pace, lower the first six entries of
   `FEWER_DROPS_OPEN_PCT`; that is the one knob.
3. **Jackpots stay scarce**: about one Legendary per ten players in the first week and ~15 per
   player-year (small samples: Legendary/Divine counts come from the measured units); Divine none in the first 90 days of a fresh world (players reach D16+ after ~160 h).

## 7. Configuration (all off; switching on needs the reviewer and Austin)

| Change | Where | Off by default |
|---|---|---|
| `--fewer-drops` | `progression::FEWER_DROPS_OPEN_PCT`, `FEWER_DROPS_DUNGEON_PCT`, `thin_top`; `world::roll_loot`; `pets.rs` + `pet::kill_egg_thinned`; drop-calc mirror | yes (`EconConfig::fewer_drops`, in `FLAGS`) |
| `--baseline-prices` | `content/economy/baseline-prices.tsv` (3,060 codes, generated), `pricing::set_baseline_prices`/`initial_guide`; saved guides start again from the table once per table (`data/baseline-prices.applied`) | yes (server flag, forwarded to child worlds) |

`--baseline-prices` changes only where the Market's guide starts and drifts back to: shop
prices, insurance, stock worths, listings, offers and every player's price are untouched, and
nothing limits a price. No save is wiped and no item removed. No protocol bump: both flags are
server-side rolls and guides; the client's own estimate (`price_in`) still shows today's tables
(known limitation). Regenerate:

```
LOTL_EXTRA=--fewer-drops LOTL_OUT=/tmp/units.tsv LOTL_TRASH=20000 LOTL_ELITES=2000 LOTL_CLEARS=150 LOTL_ABYSS=200 LOTL_EVENTS=2000 \
  cargo test --release -p lw-kernel --test day_zero_loot day_zero_units -- --ignored
LOTL_OUT=/tmp/catalogue.tsv cargo test --release -p lw-kernel --test day_zero_loot day_zero_catalogue -- --ignored
LOTL_OUT=/tmp/chains.tsv cargo test --release -p lw-kernel --test day_zero_chains -- --ignored
python3 tools/valuation/baseline.py --units /tmp/units.tsv --catalogue /tmp/catalogue.tsv --chains /tmp/chains.tsv \
  --sb05 <decision-package>/3588ee7/data/sb/sb05_valuation_registry.csv --counts '{"trash":20000,...}' --out DIR
python3 tools/valuation/chains.py --chains /tmp/chains.tsv --prices PRICES.csv --out chains.md --csv chains.csv
python3 tools/econ-sim/day_zero_sim.py --units /tmp/units.tsv --registry DIR/baseline_registry.csv --out sim.md
```

## 8. Open items and decisions

- **D-BASE-1 (Austin): launch gold. ANSWERED 2026-12-18 23:15 UTC** (word for word in
  day-zero-economy-directive-2026-12-18.md, register ECON-BASE-13): no new early gold source.
  Gold must be much harder to get than items; it comes mainly from higher-danger content,
  end-game group bosses, harvesting and the existing rewards, fine-tuned after verification.
  Tiered items stay cheap, expensive only at T9-T10, Untiered, Legendary and Divine (the
  baseline's shape). Low early trade prices (finding 1) are the intended gold scarcity.
- **Exceptional equipment correction (ECON-BASE-16, Austin 23:29 UTC):** no default value over
  1.2B; Untiered by his categories; see docs/exceptional-valuation-2026-12-18.md (and D-BASE-3).
- **Stat elixirs on every dungeon boss (ECON-BASE-15, Austin's card "Yes, per boss, more at
  higher danger", 23:18 UTC, via the reviewer):** each of the 30 ordinary and event dungeons'
  bosses has two stat-elixir rows of its own (two of the eight stats, rotated so neighbours
  differ), rolled per looter: 100 in 1000 at danger 1-5, 120 at 6-9, 140 at 10-14, 160 at 15-19,
  180 at 20 (half each). The Abyss is untouched, as are Legendary, Divine and Untiered.
  Measured (mixed four, `--fewer-drops`, 150 clears each): low dungeons rise from 0.59-0.69x
  the realm hour to 0.74-1.09x; D10-20 move 1-5%.

| dungeon | danger | elixirs (boss) | per 1000 each looter | typical hour before | after | realm hour | ratio before | after |
|---|---|---|---|---|---|---|---|---|
| forgotten-hamlet | 1 | attack, dexterity | 100 | 79K | 108K | 71K | 1.11 | 1.52 |
| wolf-den | 2 | health, defense | 100 | 58K | 85K | 84K | 0.69 | 1.01 |
| goblin-warren | 3 | magic, speed | 100 | 67K | 97K | 100K | 0.67 | 0.97 |
| orc-stronghold | 3 | attack, dexterity | 100 | 68K | 109K | 100K | 0.68 | 1.09 |
| quarantine-sector | 4 | wisdom, attack | 100 | 159K | 189K | 125K | 1.27 | 1.51 |
| renegade-keep | 4 | defense, vitality | 100 | 77K | 107K | 125K | 0.62 | 0.86 |
| demon-pit | 5 | speed, wisdom | 100 | 80K | 100K | 135K | 0.59 | 0.74 |
| witchmire | 6 | defense, vitality | 120 | 184K | 227K | 264K | 0.70 | 0.86 |
| bunker-17 | 7 | speed, wisdom | 120 | 307K | 346K | 305K | 1.01 | 1.13 |
| crimson-monastery | 8 | dexterity, health | 120 | 302K | 344K | 332K | 0.91 | 1.04 |
| overgrown-crypt | 9 | dexterity, health | 120 | 284K | 317K | 358K | 0.79 | 0.89 |
| riftbloom-hollow | 10 | vitality, magic | 140 | 409K | 464K | 522K | 0.78 | 0.89 |
| primordial-grove | 11 | attack, dexterity | 140 | 1050K | 1090K | 704K | 1.49 | 1.55 |
| dead-observatory | 12 | health, defense | 140 | 804K | 844K | 714K | 1.13 | 1.18 |
| crownless-keep | 13 | defense, vitality | 140 | 1130K | 1170K | 796K | 1.42 | 1.47 |
| deadmans-crossing | 14 | speed, wisdom | 140 | 2380K | 2450K | 1260K | 1.89 | 1.94 |
| blacksite | 15 | dexterity, health | 160 | 2050K | 2090K | 1240K | 1.65 | 1.69 |
| broken-hour | 16 | vitality, magic | 160 | 1570K | 1620K | 1490K | 1.05 | 1.09 |
| hollow-prison | 17 | wisdom, attack | 160 | 3110K | 3160K | 2220K | 1.40 | 1.42 |
| reflection | 18 | health, defense | 160 | 2590K | 2650K | 2210K | 1.17 | 1.20 |
| uncreation | 19 | magic, speed | 160 | 2570K | 2590K | 2420K | 1.06 | 1.07 |
| convergence | 20 | magic, speed | 180 | 3540K | 3590K | 2960K | 1.20 | 1.21 |

Not measured in the harness (event dungeons, danger 8-9): titans-breach (speed, wisdom, 120), dread-court (dexterity, health, 120), prime-foundry (vitality, magic, 120), rimefathers-hall (wisdom, attack, 120), the-broken-vow (health, defense, 120), the-everspring (magic, speed, 120), the-last-noon (attack, dexterity, 120), the-hollow-fields (defense, vitality, 120).

- **D-BASE-2: early dungeons** pay 0.6-0.8x the realm hour at their danger for a four (section 2).
  **ANSWERED 2026-12-18 23:16 UTC** (word for word in day-zero-economy-directive-2026-12-18.md,
  register ECON-BASE-14): no loot change; their value is meant to come from per-boss stat potions,
  better potions at higher danger and the existing Untiered tables. **Discrepancy found:** stat
  elixirs are counted in the hours at 40K, but no boss table has elixir rows; they come only
  from the general roll at monster tier 6+ (random stat), so the eight dungeons below tier 6 drop
  none and there is no better-potion tier. Per-boss stat potions would be a content change
  (dungeon loot rows) that waits on Austin.
- **ACTIVATED (Austin "OK." 2026-12-18 23:18 UTC to switching the new prices and fewer drops
  on, reviewer thread):** the table is now the default in every build (`pricing::SHIPPED_BASELINE`,
  embedded from `content/economy/baseline-prices.tsv`). The server uses its content folder's
  copy when present (same file), with or without `--baseline-prices` (still accepted, no
  effect). The client's item viewer (`catalogue.rs`) and the Market's nothing-traded-yet price
  (`trade.rs fallback_price`) show `pricing::initial_guide`, so they match the server. Order: an
  `items.json` row `guide` (hand edit) > baseline table > stock worth. Shop prices, insurance and
  stock worths keep today's tables. No protocol bump. `--fewer-drops` is a server.args flag the
  reviewer sets.
- **`--baseline-prices` resets saved guides once per table** (the stamp file). Turning the flag
  off does not undo that: guides then drift back to today's defaults at 1/50 a drift step.
- Every registry row has a route; 31 reserved key ids keep today's guide (no dungeon uses them).
- Untiered Common/Uncommon prices are derived (Rare less forge steps); SB-05 never priced them.
- Drop calculator (fixed, REV-103 fix 3): exact checks failed on egg family bits; it now
  matches the deployed flags and `--fewer-drops` kill for kill (tools/drop-calc/README.md).
- Bench overcharge bug (fixed, REV-103 fix 2): `OP_CRAFT` accepted a T9/T10 ability request,
  charged that recipe and gave the T8 ability. It now charges the tier of what it makes
  (`stations.rs`; test `bench_charges_the_tier_it_makes` in econ_progression.rs fails without
  the fix); the `bench_overtier` chain rows now cost T8.
- The dashboard and acquisition calculator still read today's tables; they gain a baseline
  column once Austin picks the direction.
