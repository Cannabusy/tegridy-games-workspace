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
(`tools/session-report.sh`, workflow "LotL session report") could not reach the VPS from GitHub
in three tries (DEPLOY-008); it is pending.

## 2. Ordinary equipment generation by source (measured, live flags)

| Source | Ordinary pieces today | Under `--fewer-drops` |
|---|---|---|
| Open-world ordinary kill | 5-11% a kill (`GEAR_PCT` by ring): ~30/h at D1, ~110/h at D20 | `FEWER_DROPS_OPEN_PCT` keeps 60% (D1-2), 50, 40, 30, 25, 20, 17, 15% (D15-20): ~18/h at D1, ~17/h at D20 |
| Ordinary kill in a dungeon or the Abyss | same rows | `FEWER_DROPS_DUNGEON_PCT`: 100% below D10, 50% from D10 |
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
1,000-2,145 to 300-650; dungeon clears pay about the same as the realm hour at their danger
(Austin's D2 decision asked ~1.25x for an organised four; solo controller here).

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
  dropped (plain) piece; Uncommon and Rare add the forge steps. Set pieces as SB-05.
- **Ores**: 75% of the target hour at the metal's danger / ore an hour (GATH-011 rates). Bars,
  tools, food, potions: inputs + 10% (smelt), 15% (tools), 25% (cooking), 20% (brewing).
  **Fish**: solved so each rod's hour pays 75% of the target at its metal's danger.
- **Keys**: 35% of one clear's expected value, never above the shop's price (a ceiling the shop
  already sets). **Plans**: half of (the Untiered it makes - other inputs).
- **Abundant drops**: herb 40, essence 120, HP/MP potion 400, tinctures 2,000, recall 10,000,
  Fortune 25,000, stat elixir 40,000, found eggs C/U/R 2,500/8,000/30,000, Legendary/Divine
  eggs SB-05.

## 4. Hours by activity (measured drops x baseline prices; 800 resampled hours)

"Typical" leaves out Legendary, Divine, Untiered, set pieces, catalysts and plans; the last
column adds them (their sample is small, so that mean is noisy for dungeons).

| activity | D | target | live median | baseline median / mean / p90 / p99 (typical) | baseline mean incl. jackpots |
|---|---|---|---|---|---|
| realm | 1 | 40K | 438K | 72K / 76K / 108K / 139K | 76K |
| realm | 2 | 53K | 553K | 88K / 91K / 124K / 164K | 91K |
| realm | 3 | 69K | 1.06M | 100K / 103K / 142K / 186K | 103K |
| realm | 4 | 91K | 2.79M | 123K / 131K / 169K / 331K | 132K |
| realm | 5 | 120K | 2.78M | 134K / 143K / 186K / 340K | 144K |
| realm | 6 | 180K | 9.06M | 276K / 292K / 391K / 767K | 293K |
| realm | 7 | 222K | 25.56M | 334K / 590K / 1.47M / 2.82M | 1.33M |
| realm | 8 | 275K | 27.50M | 349K / 418K / 673K / 1.51M | 423K |
| realm | 9 | 340K | 67.91M | 379K / 763K / 783K / 7.42M | 850K |
| realm | 10 | 420K | 176.81M | 553K / 1.09M / 3.92M / 7.41M | 2.69M |
| realm | 11 | 600K | 311.69M | 715K / 1.02M / 988K / 7.82M | 1.15M |
| realm | 12 | 728K | 326.40M | 741K / 1.41M / 1.22M / 7.97M | 3.47M |
| realm | 13 | 883K | 349.87M | 793K / 809K / 1.04M / 1.32M | 833K |
| realm | 14 | 1.07M | 689.73M | 1.26M / 1.30M / 1.78M / 2.26M | 1.35M |
| realm | 15 | 1.30M | 675.25M | 1.21M / 1.25M / 1.75M / 2.13M | 5.49M |
| realm | 16 | 1.70M | 804.18M | 1.49M / 1.53M / 2.09M / 2.66M | 6.02M |
| realm | 17 | 1.98M | 1.59B | 2.22M / 2.24M / 3.03M / 3.88M | 6.12M |
| realm | 18 | 2.31M | 1.58B | 2.21M / 2.23M / 2.95M / 3.62M | 10.44M |
| realm | 19 | 2.70M | 1.71B | 2.44M / 2.46M / 3.26M / 3.96M | 6.63M |
| realm | 20 | 3.00M | 3.10B | 2.87M / 2.95M / 3.90M / 5.11M | 10.63M |
| dungeon:blacksite | 15 | 1.30M | 736.88M | 1.18M / 1.20M / 1.67M / 2.25M | 1.20M |
| dungeon:broken-hour | 16 | 1.70M | 564.16M | 920K / 946K / 1.42M / 1.89M | 1.49M |
| dungeon:bunker-17 | 7 | 222K | 34.64M | 207K / 321K / 989K / 1.46M | 1.40M |
| dungeon:convergence | 20 | 3.00M | 2.24B | 2.02M / 2.05M / 2.84M / 3.65M | 88.89M |
| dungeon:crimson-monastery | 8 | 275K | 34.68M | 205K / 362K / 511K / 3.72M | 362K |
| dungeon:crownless-keep | 13 | 883K | 323.09M | 639K / 675K / 944K / 1.28M | 16.05M |
| dungeon:dead-observatory | 12 | 728K | 234.21M | 447K / 456K / 643K / 746K | 9.60M |
| dungeon:deadmans-crossing | 14 | 1.07M | 810.27M | 1.34M / 1.36M / 1.85M / 2.39M | 17.86M |
| dungeon:demon-pit | 5 | 120K | 1.74M | 60K / 65K / 99K / 138K | 65K |
| dungeon:forgotten-hamlet | 1 | 40K | 435K | 55K / 56K / 85K / 110K | 561K |
| dungeon:goblin-warren | 3 | 69K | 613K | 39K / 44K / 76K / 116K | 385K |
| dungeon:hollow-prison | 17 | 1.98M | 1.43B | 1.76M / 1.81M / 2.49M / 3.27M | 98.12M |
| dungeon:orc-stronghold | 3 | 69K | 594K | 39K / 45K / 68K / 101K | 202K |
| dungeon:overgrown-crypt | 9 | 340K | 51.69M | 175K / 508K / 1.37M / 3.75M | 5.47M |
| dungeon:primordial-grove | 11 | 600K | 317.54M | 607K / 627K / 853K / 995K | 627K |
| dungeon:quarantine-sector | 4 | 91K | 3.41M | 112K / 121K / 182K / 271K | 197K |
| dungeon:reflection | 18 | 2.31M | 1.10B | 1.38M / 1.46M / 2.08M / 2.80M | 6.84M |
| dungeon:renegade-keep | 4 | 91K | 1.81M | 49K / 71K / 96K / 460K | 72K |
| dungeon:riftbloom-hollow | 10 | 420K | 84.83M | 213K / 219K / 299K / 356K | 985K |
| dungeon:uncreation | 19 | 2.70M | 1.05B | 1.26M / 1.30M / 1.90M / 2.52M | 3.01M |
| dungeon:witchmire | 6 | 180K | 9.99M | 121K / 128K / 181K / 251K | 609K |
| dungeon:wolf-den | 2 | 53K | 271K | 32K / 38K / 61K / 100K | 1.32M |

"Live median" is today's prices on the same drops. Mining and fishing pay 75% of the fighting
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

- **D-BASE-1 (Austin): launch gold.** The free faucets cannot pay baseline prices in the first
  days (finding 1). Options: accept low early trade prices; lower low-danger targets further;
  or more gold from play (e.g. dungeon coins below danger 5). Not changed here.
- Austin's session telemetry: retry the session report when the runners reach the VPS.
- 81 rows have no route and keep today's guide (marked "review" in the registry): legendary and
  event dungeon keys, a few resident goods.
- Untiered Common/Uncommon prices are derived (Rare less forge steps); SB-05 never priced them.
- Bench overcharge bug: `OP_CRAFT` accepts a T9/T10 ability request, charges that recipe and
  gives the T8 ability (`bench_overtier` rows); reported, not fixed here.
- The dashboard and acquisition calculator still read today's tables; they gain a baseline
  column once Austin picks the direction.
