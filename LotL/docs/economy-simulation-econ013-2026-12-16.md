# Economy simulation (ECON-013, P121 §38), 2026-12-16

**Everything here is MODELED, not measured.** The tool is `tools/econ-sim/econ_sim.py` (Python
standard library only). It is a weekly cohort model. Every assumption is a named number in its
`DEFAULTS`, and any of them can be overridden with `--config file.json`. The measured inputs come
from [gold-generation-model.md](gold-generation-model.md) (live faucets 46,000 gold a day; Gold
Pouch about 80 gold an hour; residents drop about 55 gear an hour) and
[dungeon-coins-econ010-2026-12-16.md](dungeon-coins-econ010-2026-12-16.md) (coins per dungeon hour
by stage). The rest are first picks for Austin to replace: retention, play time, monetization
shares, sinks, velocity and death rates. Nothing in the game changes.

```
python3 tools/econ-sim/econ_sim.py --test                       # checks (conservation, 30/75 ratio, ...)
python3 tools/econ-sim/econ_sim.py --out report.md --csv all.csv # report + every run (about 90 s)
```

## How the model works

- **Population.** Active players are held at N. New players replace those who leave. Survival
  after w weeks is 35% x w^-0.55. Acquisition is an output: about 13,000 players a year for
  1,000 active.
- **Stage.** A player's stage comes from their cumulative active hours (8 hours a week). The
  stages start at 0, 10, 40, 120 and 300 hours.
- **Issued gold:**
  - Recurring rewards, under one of three readings:
    - `live`: 46,000 gold a day.
    - `monthly` (§19 A): 15M free or 30M for members, per month.
    - `seasonal` (§19 B): the same budget per 75-day season.

    Players earn 60% of the budget.
  - Premium pass: 7.5M a season, 70% of it earned.
  - Bought gold: buyers x dollars x 1M gold.
  - Dungeon coins: off, the ECON-010 table, or a quarter of it.
  - The Gold Pouch.
- **Removed gold.** Shop spending, by stage and capped by the gold a player holds, plus the 2%
  Market tax.
- **Moved gold.** Each week 25% of an active player's gold is spent on the Market, mostly
  between players. 30% of that spending buys resident listings. That gold is sequestered,
  because residents never buy. Players who leave keep their gold, which becomes dormant.
- **Spend per good.** Active gold x velocity / goods reaching the Market that week. Gold that is
  dormant or held by residents does not count. This is a price level, not a forecast, and it
  does not assume prices follow total supply. The price index is the same figure against week 1
  of the same run, to the power 0.5.
- **Conservation is tested:** issued - removed = active + dormant + resident gold.

## Results (defaults, medium monetization: 5% members, 8% pass, 3% buyers at $15 a month)

The full tables are in [economy-simulation-econ013-report.md](economy-simulation-econ013-report.md).
Key figures at 1,000 active players after one year:

| Rewards | Issued | Removed (shop + tax) | Held by active players | Dormant + residents | Per active player | Spend per good | 10-year spend per good |
|---|---:|---:|---:|---:|---:|---:|---:|
| live (46K/day) | 17.1B | 1.8B (10%) | 2.1B (12%) | 13.2B (77%) | 2.1M | 7.5K | 9.2K |
| seasonal (§19 B) | 53.4B | 2.8B (5%) | 7.3B (14%) | 43.3B (81%) | 7.3M | 25.6K | 32.9K |
| monthly (§19 A) | 122.2B | 4.7B (4%) | 17.1B (14%) | 100.3B (82%) | 17.1M | 59.9K | 77.9K |

## Findings

1. **Reading A issues about 7x today's gold and reading B about 3x.** Spending power per good
   scales the same way: 8x and 3.4x the live level. The choice between monthly and seasonal sets
   the price level of the whole Market more than any other knob in the model.
2. **Total supply overstates inflation.** After one year about 80% of all gold ever issued sits
   with players who left or with residents. Gold held per active player levels off. Spend per
   good rises about 1.8-2x over the first year and only to about 2.1x by year ten. Totals like
   "1.2T gold issued in 10 years" are mostly dormant gold.
3. **Sinks are small.** Shop spending and Market tax remove 4-10% of issued gold. The real
   drains on active gold are player churn and purchases from residents. If residents ever buy
   (option 2 in gold-generation-model.md), the sequestered pool (50B a year under reading A)
   would come back as spending.
4. **Dungeon coins (ECON-010)** add 6.4B a year at 1,000 players: +37% over live issuance, but
   only +5% under reading A. A quarter of the table adds 1.6B. The coins matter a lot under
   today's rewards and little under the §19 budgets. This feeds Austin's ECON-025 decision.
5. **Membership is worth more in gold than it costs under reading A.** Members earn 15M a month
   more, or 9M at 60% completion, which is about $9 of gold at the 1M = $1 baseline, for $7.99.
   That undercuts direct gold sales. Under reading B the extra is about 3.6M a month (about
   $3.60). The premium pass returns 75% by design (§20).
6. **Bought gold is 1-13% of issuance.** That is 1.1% at low, 4.5% at medium and 12.8% at high
   monetization, against modeled revenue of $380, $1,169 and $2,898 a month per 1,000 active
   players. Bought gold does not dominate supply at these participation rates.
7. **Population size barely changes the per-player results.** The model is per capita, and
   residents scale with the number of worlds (175 per 1,000 players). Population would matter
   for Market depth and fill times, which this model does not capture. MKT-005/006 statistics
   from a live world are the input for that.
8. **Items.** At 1,000 players over one year: 17.3M gear dropped, 2.6M kept, 1.2M destroyed on
   death, 10M consumables used. Residents sold about 0.8M items and held about 1.4K unsold
   offers at their cap.

## Limits

- Retention, play time, monetization shares, velocity and the resident share are assumptions.
  Replace them with live numbers from economy.tsv, market-stats.tsv and economy-residents.tsv
  when players exist.
- There is no per-item market and no wealth distribution within a cohort: everyone of the same
  age is the same. Exceptional players are not modeled.
- Rewards are spread evenly over the period, with no missed-day penalty.
- Items have no prices of their own. "Spend per good" treats all goods alike.
