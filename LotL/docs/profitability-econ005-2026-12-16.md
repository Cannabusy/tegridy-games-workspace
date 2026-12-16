# ECON-005: value per active hour by activity against P121 §17's targets (2026-12-16)

P121 §17 sets OSRS-inspired targets for net gold-equivalent value per active hour, by activity, for
a mature economy. This report measures what the deployed configuration gives at today's guide
prices. **It is a report only: no number changes.** Prices are Austin's (ECON-006).

Reproduce combat: `cargo test --release -p lw-kernel --test econ_progression measure_combat_value_per_hour -- --ignored --nocapture`.
Gathering comes from GATH-004/GATH-006 (`measure_gathering`, [fishing-value-gath006-2026-12-16.md](fishing-value-gath006-2026-12-16.md)).

## Ordinary combat (deployed: rarity B, kill ore at a fifth, Divine Catalyst)

Gear is valued two ways. "Market" is what a Market listing can sell it for: the listing wipes
rarity and enchantments (`town::plain`), so this is the plain guide. "Full" is the guide with its
rarity multipliers. Materials and catalysts are at their guides. Potions, consumables, deaths,
travel and Market tax are not subtracted, so this is gross value.

| Danger | Gear a kill | Mean piece: Market (plain) / full guide | Materials a kill | Catalyst a kill | Value/h fresh 700 kills: Market / full | Value/h endgame 2,600: Market / full | Share from catalysts (Market, endgame) |
|---:|---:|---|---:|---:|---|---|---:|
| 1 | 5.0% | 3K / 3K | 23 | 12 | 117K / 138K | 433K / 514K | 8% |
| 2 | 5.0% | 3K / 3K | 27 | 12 | 118K / 137K | 439K / 510K | 7% |
| 4 | 6.0% | 31K / 40K | 45 | 30 | 1.35M / 1.72M | 5.02M / 6.39M | 2% |
| 6 | 7.0% | 103K / 143K | 64 | 52 | 5.11M / 7.10M | 18.98M / 26.37M | 1% |
| 8 | 9.0% | 337K / 503K | 74 | 112 | 21.35M / 31.79M | 79.30M / 118.09M | 0% |
| 10 | 11.0% | 2.03M / 3.23M | 87 | 248 | 156.34M / 248.74M | 580.67M / 923.90M | 0% |
| 12 | 11.0% | 5.24M / 9.02M | 95 | 385 | 403.72M / 695.23M | 1499.54M / 2582.27M | 0% |
| 14 | 11.0% | 11.26M / 20.80M | 103 | 632 | 867.73M / 1602.48M | 3223.00M / 5952.07M | 0% |
| 16 | 11.0% | 10.90M / 21.40M | 111 | 1045 | 839.97M / 1648.75M | 3119.90M / 6123.93M | 0% |
| 18 | 11.0% | 23.81M / 51.51M | 119 | 1705 | 1834.98M / 3967.78M | 6815.63M / 14737.47M | 0% |
| 20 | 11.0% | 47.67M / 112.53M | 131 | 2750 | 3672.96M / 8667.14M | 13642.44M / 32192.23M | 0% |

| §17 activity | Target | Measured (danger, rate) | Against target |
|---|---|---|---|
| Beginner combat | 50K-150K | 117-118K (D1-2, 700 kills/h) | in band |
| Midgame combat | 400K-1M | 21M-404M (D8-12, 700) | 20-400x over |
| Late-game combat | 1M-2.5M | 0.87-1.83B (D14-18, 700) | 350-730x over |

- **Combat is in band only at danger 1-2.** The value climbs with the plain gear guide ladder
  (`WEAPON_PRICES`, 3-5x a tier). A T6-T10 piece is guided at 3.5M-90M, and danger 10+ drops one
  every 9 kills. Rarity adds 1.3-2.4x on top.
- **Catalysts** add 7-8% at danger 1-2 and almost nothing past danger 6.

## Gathering (deployed gathering candidate, advanced gatherer, route included)

| §17 activity | Target | Measured | Against target |
|---|---|---|---|
| Early gathering | 100K-350K | copper 58K, iron 88K mining; T0-T1 fishing 106-136K | 0.6-0.9x low end, fishing in band |
| Midgame gathering | 350K-800K | silver 172K, gold 360K; T2-T3 fishing 189-278K | 0.5-1.0x |
| Advanced gathering | 750K-1.5M | cobalt 736K, crimsonite 1.59M; T4-T5 fishing 460-743K | about in band |
| Endgame gathering | 1.25M-2.5M | riftstone 3.06M; T6 fishing 1.37M | mining 1.2x over, fishing in band |

Gathering sits near §17 on its own guide prices.

## Not measured yet

- **Specialized crafting** (800K-2.5M): its margin is the gear guide minus the inputs. ECON-002
  shows a crafted T6 Legendary guides 16x its inputs, so crafting is over the target on the same
  ladder.
- **Endgame and pinnacle bossing** (1.5M-6M): boss loot runs on the same gear ladder, so it is far
  over, like late combat. Not measured per boss.
- **Net columns** §17 lists (consumables, entry keys, deaths, tax, unsold stock): not subtracted.
  They lower everything, but not by 100x.

## Finding for ECON-006

Gathering and early combat sit near §17. Combat from danger 4 up is 9-730x over (D4 1.35M against the beginner 150K), and that comes
from the plain gear guide ladder, not from how much drops. Together with ECON-002 (materials and
recipes sit on a different scale from gear), the numbers point at the gear ladder as the outlier
if §17 is the anchor. Bringing combat into band would need plain gear guides about 100-1,000x
lower from T6 up. Austin sets those numbers.

**ECON-005: Partial.** Combat and gathering are measured against §17. Crafting and bossing per
boss, and the net-of-costs columns, are open.
