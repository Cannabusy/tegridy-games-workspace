# Gold generation model

S48, 2026-12-15. Economy Architecture directive, tasks C and D. Reporting only: nothing in
this document changes a faucet, a price or a drop rate.

Labels: **exact** = read from the reward functions at this commit; **projected** = exact
figures divided by an assumed play time; **measured** = from a kernel simulation (residents,
the game's bots, as a labelled proxy for players; no players, no admin or tester activity).

Raw outputs (not committed; machine-local): `/home/claude/bench-p119/econ/`
`gold_sources_exact.csv`, `time_gated_per_hour.csv`, `gold_by_stage_measured.csv`,
`resident_economy_measured.csv`, `gold_by_stage_measured.log`.

Reproduce from `LotL/`:

```
cargo test --release -p lw-kernel --test gold_generation gold_sources_exactly -- --nocapture
LOTL_BENCH_THREADS=1 LOTL_BENCH_OUT=<dir> LOTL_GOLD_SECS=1800 LOTL_GOLD_SEEDS=48,49 \
  cargo test --release -p lw-kernel --test gold_generation gold_by_stage_measured -- --ignored --nocapture
```

(`LOTL_GOLD_RESIDENTS`, default 120, sets the world size. 1800 s x 2 seeds x fresh and
matured worlds took 203 s wall on one thread.)

## The baseline and the targets

- **Baseline (Austin): $1 = 1,000,000 gold.** `pricing::GOLD_PER_DOLLAR`. Kept as the
  reference rate for gold packs, the premium pass (10M gold = $10 at the baseline) and any
  future direct gold sale (docs/monetization-architecture.md).
- **Organic gold targets per active hour** (`pricing::GOLD_TARGETS`, reporting data only; no
  code reads them to change gameplay):

| Stage | Levels (proxy) | Target gold/hour |
|---|---|---|
| beginner | 1-4 | 1,000-5,000 |
| early | 5-8 | 5,000-15,000 |
| midgame | 9-12 | 10,000-25,000 |
| late | 13-16 | 20,000-40,000 |
| endgame | 17-20 | 30,000-60,000 |
| exceptional | 17-20, top tenth of performers | 60,000-100,000 |

The level bands are S48's proxy (`pricing::stage_of`); the directive names stages, not
levels. Austin may want a different mapping (for example by gear tier or dungeon reached).

## Gold that the game creates for a player (exact)

From `gold_generation.rs::gold_sources_exactly` (a month = 30 days):

| Source | Gold a day | Gold a month | Kind |
|---|---|---|---|
| Daily missions (3 + bonus) | 16,000 | 480,000 | time-gated |
| Login calendar | 16,667 | 500,000 | time-gated |
| Battle pass, free track | 13,333 | 400,000 | time-gated, needs points |
| Battle pass, premium track | 20,000 | 600,000 | costs 10,000,000 gold (a net sink of 9.4M) |
| Gold Pouch | 0.1010 a kill | - | per kill: 1 in 500,000, 1,000-100,000 gold |
| Kill coins | 0 | 0 | none exist |
| Selling loot to NPCs | 0 | - | the Shop never buys |
| Gathering | 0 | 0 | materials only |

Free time-gated total: **46,000 gold a day** for a player who claims everything. It does not
depend on stage or skill. Gold packs are disabled (`--free-gold` only) and are not gameplay.
Residents get none of these. Before S60 their gold was the `RESIDENT_GOLD` purse (300,000) at
each spawn and `DAILY_GOLD` (25,000) once per day of uptime; since S60 (P121 §14) both are 0
and residents earn only from loot and sales.

### Per active hour (projected)

The time-gated gold is per day, so per hour it depends only on how long a player plays:

| Hours played a day | Gold/hour (time-gated) | + Gold Pouch at ~800 kills/h | Within which targets |
|---|---|---|---|
| 1 | 46,000 | ~46,080 | endgame (above beginner-late, below exceptional) |
| 2 | 23,000 | ~23,080 | midgame, late |
| 4 | 11,500 | ~11,580 | early, midgame |
| 8 | 5,750 | ~5,830 | early |

So the free faucets **already meet or exceed the beginner and early targets for any play
time**, and **fall below the late, endgame and exceptional targets for anyone playing more
than about an hour a day**. Nothing grows with stage or skill: a level-20 player and a
level-1 player get the same gold per day.

## Gold from fighting, by stage (measured, residents as proxy)

Kernel simulation, 120 residents, 1800 s measured per world, seeds 48 and 49. "Fresh" =
20 s warm-up (everyone in the beginner band); "matured" = 300 s warm-up after `mature()`
(residents spread over levels 5-20). Stage by level at the start of the measurement. Values
are the mean of the two seeds (each seed's figure in brackets where they differ much).

| Stage | Residents (48/49) | Kills/hour | Gold Pouch gold/hour (expectation) | Loot reference worth/hour, plain | Loot worth/hour, with rarity |
|---|---|---|---|---|---|
| beginner (fresh) | 120/120 | 696 | 70 | 496,000 | 2.49M |
| early | 25/22 | 814 | 82 | 16.7M | 174M (75M / 273M) |
| midgame | 33/40 | 789 | 80 | 41.5M | 224M (111M / 337M) |
| late | 28/26 | 660 | 67 | 22.2M | 159M |
| endgame | 34/32 | 401 | 40 | 26.5M | 168M |
| exceptional | 3/3 | 712 | 72 | too few (1.4M / 27M) | too few (6.6M / 433M) |

- **Gold Pouch** is the only gold that fighting creates: about 40-82 gold an hour, well under
  1% of every target. Pouch drops counted in the runs: 0 (about 160,000 kills in all, against
  odds of 1 in 500,000: consistent).
- **Loot worth** is *not* gold. It is the reference price (`pricing::base_value`, plain;
  `pricing::equipment_value`, with rarity and unique enchantments) of everything that dropped
  for the resident, a measure of how much **player-market income** the loot could bring if
  other players bought it at reference prices. It is reported separately from gold creation on
  purpose: Market sales move gold between players and create none. In these runs no resident
  sold anything (residents never buy, and there were no players), so realised Market income
  was 0.
- The reference worths are the unreviewed defaults (docs/economy.md); the gap between loot
  worth (tens of millions an hour) and gold creation (tens of thousands an hour) means Market
  prices will settle far below reference worth once players trade. The worth figures are an
  upper bound on market income, not a forecast.
- The "exceptional" row has three residents per seed and is not meaningful. Residents do not
  play like top players; a real exceptional-player measurement needs player telemetry
  (`economy.tsv` and `abuse.tsv` on a live server).
- The beginner band is short for residents (they pass levels 1-4 in minutes), so the fresh
  world measures the first 30 minutes, mostly levels 1-6.

### Organic gold per active hour vs target (projected + measured)

`gold_by_stage_measured.csv` combines the two: time-gated gold per hour (projected, for 2, 4
and 8 hours a day) plus measured Gold Pouch gold per hour. Verdict at 4 hours a day:

| Stage | Organic gold/hour | Target | Verdict |
|---|---|---|---|
| beginner | 11,570 | 1,000-5,000 | above |
| early | 11,582 | 5,000-15,000 | within |
| midgame | 11,580 | 10,000-25,000 | within |
| late | 11,567 | 20,000-40,000 | below |
| endgame | 11,540 | 30,000-60,000 | below |
| exceptional | 11,572 | 60,000-100,000 | below |

## Residents' economy, measured separately (task D)

Residents' counters no longer go into any player figure. Since S48 they are kept in
`World::watch.residents` (kernel `watch.rs`) and written every 10 minutes as one line of
`economy-residents.tsv` (columns in docs/economy-config.md). Per run (120 residents x 1800 s =
60 resident hours; seeds 48 / 49):

| Measure | Fresh world | Matured world |
|---|---|---|
| Kills per resident hour | 700 / 691 | 675 / 640 |
| Gear dropped (items) | 3,283 / 3,230 | 3,568 / 3,752 |
| Rare, UT or set drops | 0 / 0 | 77 / 102 |
| Consumed (potions, crafting inputs) | 2,685 / 2,601 | 1,968 / 1,863 |
| Destroyed on death | 0 / 0 | 0 / 0 |
| Deaths | 123 / 142 | 157 / 184 |
| Gold created (faucets) | 0 | 0 |
| Gold removed (shop, fees, tax) | 21.5M / 21.0M | 7.0M / 5.0M |
| Gold held at the end (all residents) | 14.5M / 15.0M | 64.75M / 66.75M |
| Market offers live at the end | 963 / 1,005 | 774 / 761 |
| Market units sold, gold, tax | 0 | 0 |
| Market units bought | 0 (the kernel refuses resident buys) | 0 |

Residents create items (drops), consume and remove gold, list items for sale, but neither buy
nor sell without players: **all resident Market demand is zero by construction**.

### Finite resident purchasing budgets (evaluation; not built)

The directive asks whether residents should buy from the Market with finite budgets, without
fabricated demand. Findings:

- Residents already hold real gold: the spawn purse and `DAILY_GOLD`, both counted in the
  ledger (`gold_minted`). In a matured 120-resident world they held about 65M gold (about
  540,000 each). That gold exists; spending it is not fabrication. A budget drawn **only from
  gold a resident holds** keeps the ledger honest.
- What would be fabricated: a budget refilled by a separate allowance, or purchases that
  remove items from the game without a buyer using them.
- Options for Austin (each would be an OFF-by-default knob; none is built):
  1. Keep residents sell-only (today). Players are the only buyers; resident listings are
     supply and a price reference.
  2. Residents buy upgrades they can wear, from their own gold, capped per day (for example a
     share of gold held). This makes residents a demand sink that turns player loot into
     gold paid by residents, i.e. resident spawn gold flows to players: a hidden faucet sized
     by `RESIDENT_GOLD` x respawns.
  3. Residents buy only consumables (potions) at or below the shop price, from their own gold.
     Smallest effect; mainly gives potion sellers a floor.
- The deciding figure: resident gold reaching players under option 2 would be bounded by
  resident gold creation, about 300,000 per resident spawn plus 25,000 a resident day. With
  120 residents that is several million gold an hour of resident deaths and respawns, which
  is larger than all player faucets combined for a small player population. That is why it
  is not built without a decision.
- Resident pricing finding (docs/market-normalization-review.md): residents list enchanted
  gear at a rarity-inflated guide, so their listings overstate prices for rare items.

## Value per active hour by activity (ECON-005)

Gold-equivalent value at guide prices against P121 §17's activity targets (different from the
newly created gold above): [profitability-econ005-2026-12-16.md](profitability-econ005-2026-12-16.md).

## Decisions only Austin can make

- Whether time-gated issuance should scale with stage (today it is flat, which is above the
  beginner target and below late, endgame and exceptional for anyone playing more than about
  an hour a day), and whether kill gold or NPC selling should exist at all.
- The level-to-stage mapping used for reporting.
- Whether residents buy (options 1-3 above), and from what gold.
