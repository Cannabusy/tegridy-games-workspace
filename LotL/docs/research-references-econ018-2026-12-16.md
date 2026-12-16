# Research references (ECON-018, P121 §43), 2026-12-16

This is Austin's reference list from P121 §43, with each reference matched to the LotL work that
uses its method. These are references for **methods only**. No price, buy limit, item-to-gold
conversion or other number from them is used (§43, and §13 "do not copy OSRS numbers").

The pages were **not fetched again for this record**: this session's network allows package and
GitHub hosts only. The "Method used" column describes how LotL applies the idea named in each
title, as the directive describes it. When someone can open them, check that the descriptions
still match the pages.

| Reference | Topic | Method used in LotL | Where |
|---|---|---|---|
| https://prices.osrs.cloud/ | Price analytics site | Per-item time windows (latest, 5m, 1h, 24h), volume next to price | MKT-005/006 `market-stats.tsv` windows; MKT-009 endpoint list |
| https://oldschool.runescape.wiki/w/Money_making_guide | Money-making methods | Value per active hour by activity, compared across activities | ECON-005 [profitability-econ005-2026-12-16.md](profitability-econ005-2026-12-16.md); P121 §17 targets |
| https://prices.runescape.wiki/api/v1/osrs/latest | Real-time price API | Read-only JSON with item mapping plus latest/5m/1h, cached, rate-limited, no account data | MKT-009 [market-api-mkt009-2026-12-16.md](market-api-mkt009-2026-12-16.md) |
| https://www.reddit.com/r/OSRSflipping/comments/1bvvp65/data_analytics_and_ge_reporting_strategies_using/ | Community analytics | Reports built from trade logs offline, not inside the game | tools/market-report (MKT-007/008) |
| https://poignanttech.com/2024/01/16/virtual-markets-part-one-an-introduction-to-the-grand-exchange/ | Exchange fundamentals | Order book with price matching at the resting price, tax as a sink, guide price that follows trades | kernel `exchange.rs`; [economy.md](economy.md) |
| https://poignanttech.com/2024/03/01/virtual-markets-part-two-market-fundamentals-and-the-high-low-spread/ | High-low spread | Buy at best bid + 1, resell at best ask - 1, net after tax, quantity capped by depth and volume | MKT-007 `market_report.py` flips() |
| https://poignanttech.com/2024/03/09/virtual-markets-part-three-price-floors/ | Price floors | A floor exists where an item can always be turned into something else. LotL has no NPC buyback (the shop never buys), so floors come only from recipes (inputs vs outputs) | CRAFT-006 margins; ECON-023 |
| https://poignanttech.com/2024/03/18/virtual-markets-part-four-shocks-and-dip-detection/ | Shocks and dips | Latest price against the item's own history in units of its own volatility; persistent vs temporary; volume and depth beside it | MKT-008 `market_report.py` shocks() |
| https://poignanttech.com/2024/04/03/virtual-markets-part-five-low-effort-processing/ | Low-effort processing | Margin per recipe at market prices, after tax | CRAFT-006 `econ_loops::measure_recipe_margins`; MKT-009 `processing` |
| https://poignanttech.com/projects/osrs-high-low-spread-report/ | Spread report | Report layout: item, buy, sell, margin, ROI, volume | MKT-007 table |
| https://poignanttech.com/projects/osrs-dippeditems/ | Dip report | Report layout: item, move, volume, history | MKT-008 table |
| https://poignanttech.com/projects/osrs-alchableitems/ | Alchemy profitability report | **Not adopted.** §43 forbids an NPC item-to-gold conversion. Recorded for completeness only | - |
| https://poignanttech.com/projects/osrs-loweffortprocessing/ | Processing report | Same as part five, as a table | CRAFT-006; ECON-016 recipe calculator |

## Rules kept from §43 and §13

- No High-Level-Alchemy-style conversion: the NPC shop never buys (ECON-023). Gold enters only
  from the faucets in [gold-generation-model.md](gold-generation-model.md).
- No economic buy limits. The Market buy limits were removed (equipment on 2026-12-14, the rest
  on 2026-12-15; [economy.md](economy.md)).
- Flipping is legitimate. Reports describe it and restrict nothing (MKT-007).
- The research numbers are not LotL numbers. LotL prices are Austin's (ECON-006), on the
  1M gold = $1 scale.
