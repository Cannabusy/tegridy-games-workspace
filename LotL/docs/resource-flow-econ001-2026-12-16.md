# ECON-001: one resource flow, source to sink (2026-12-16)

A §7 asks for one connected analysis of every resource before the valuation registry (ECON-006)
is built. For each resource it covers where it comes from, how much, what refines and consumes
it, what destroys it, what residents do with it, and how long it takes to get.

The numbers are the deployed candidates, as live in `deploy/server.args` after release 49757691317,
plus the switched-on `--divine-catalyst` and `--abyss-finale`. Each figure comes from a measured
report; that report is linked in the row. **Values** are the provisional reference prices in
`town::resource_price` / `town::default_price`. They are Austin's to set (ECON-006/019), and
nothing here is a final price.

Kill rates: fresh 700 kills an hour, endgame 2,600. Gatherers are ordinary / advanced / optimized
(GATH-004).

## Materials

| Resource | Sources (per active hour) | Refined into / consumed by | Destroyed by | Residents | Value (reference) | Report |
|---|---|---|---|---|---|---|
| **Ditch Weed** (herb) | Kills only: 12% a kill at ring 1, about 1% from ring 7. 84/h fresh at ring 1, then 7/h; 26/h endgame. No herb nodes | Alchemy brews (5-12 each), cooking (2-4), first pickaxe/rod (20) | Brewing, cooking, softcore death (pack), scrap returns none | Sell at stock price, never buy | 169 | [GATH-003](gathering-audit-gath003-2026-12-16.md) |
| **Iron Ore** (kill drop) | Kills at 20% of live (`--kill-ore-candidate`): 11-21/h fresh, 41-78/h endgame; boss stacks at 20% | Smelting (2 ore a bar) | Smelting, softcore death | Sell | 196 | GATH-003, GATH-009 |
| **Ores, 7 metals** | Mining (`--gather-candidate`): copper 389/486/514 ... riftstone 203/255/268 an hour; each node per player, 600 s respawn | **Only** smelting: 2 ore a bar, plus 1 coal from cobalt up | Smelting, softcore death | Residents do not gather; all ore is player supply | 120 / 196 / 400 / 900 / 2,000 / 5,000 / 12,000 | GATH-003, [GATH-004](gathering-gath004-2026-12-16.md) |
| **Coal** | Mining from ring 9: 229/307/330 an hour | Smelting cobalt and up (1 a bar), one cooked food | Smelting, cooking, death | - | 150 | GATH-003 |
| **Ingots (bars), 7 metals** | Smelting only: half the ore rate (copper about 243/h advanced) | Forge rarity steps (tier's metal, S62: T6 Common to Divine 482 cobalt bars + 366 essence, 7.1 h fresh), bench pieces, station tiers (600 iron / 1,500 gold), blueprints (100-300 bars), tools (25 a tier) | **Every recipe** (main sink), scrap returns 5% of a recipe, death | - | 2.5x the ore | [crafting-hours-s62](crafting-hours-s62-2026-12-16.md), [UPG-002](upgrade-paths-upg002-2026-12-16.md) |
| **Essence** | Kills from ring 3: 35/h fresh at ring 3, 210/h at ring 20 fresh, 780/h endgame | Forge steps (about 1/3+ of each path's hours), bench, stations (1,000 / 4,000), blueprints, tools (40 a tier), enchant rerolls (12 x (tier+1) x (rarity+1)), two brews and two foods | Every recipe, rerolls, death | Sell | stack price | GATH-003, S62 |
| **Fish, 8 kinds** | Fishing: 561/878/1,080 an hour, 2 a working; the rod tier sets the species | Cooking only (food buffs) | Cooking, death | - | 100 ... 20,000; route-limited T6 about 1.37M/h | [GATH-006](fishing-value-gath006-2026-12-16.md) |
| **Divine Catalyst** | Kills and bosses at 10x rarity B's Divine gear chance: one in 13 h at D20 endgame (3 h), 144 h at D10 fresh | **Only** the forge's Legendary to Divine step (1) | That step, death; scrap never returns one | - | 25M (provisional) | [REV-010](divine-catalyst-rev010-2026-12-16.md) |

## Equipment

| Category | Sources | Rate (deployed) | Sinks | Report |
|---|---|---|---|---|
| Ordinary T0-T10, Common to Rare | Ordinary kills (gear chance by ring), bosses, the bench | Most gear; per-hour value at D20 about 160M guide/h endgame | Scrap (5% of the recipe back), Market tax, softcore death (pack), permadeath (all) | [LOOT-003](loot-sources-loot003-2026-12-16.md) |
| Legendary | Rarity B ordinary and boss rows; the forge's R to L step; the Abyss finale (0.10 a clear) | D20 endgame 0.20/h (5 h mean); D1-10 at most 0.1/h | As above | LOOT-021, [REV-012](abyss-finale-rev012-2026-12-16.md) |
| Divine | Rarity B rows (D20 endgame 1 in 35 h; D10 fresh 1 in 1,443 h); the forge's L to D step with a catalyst (T6 at D10 152 h fresh); the Abyss finale (0.015 a clear) | Crafting 2.3-10x faster than dropping, still weeks at D1-10 | As above | REV-010, REV-012 |
| Untiered | Home-dungeon rows (4-8 per 1,000 boss kills: about 1.4-5 h of clears); blueprints (2-7 h); the general pool (event bosses 1 in 400, Abyss 1 in 1,000; `--ut-exclusive` candidate: 1 in 713 / 1,782) | Hours per named piece | As above | [CRAFT-005](crafting-craft004-005-2026-12-16.md), [LOOT-011](ut-exclusive-loot011-2026-12-16.md) |
| Eggs and pets | Kills and bosses on Formula D; event bosses; pass and calendar capped at Rare; the Pet Sitter sells up to Rare | Legendary/Divine eggs as rare as the same gear rarity | Hatching, death | [egg sources](egg-sources-rev011-2026-12-16.md) |

## Gold

Gold is minted only by the login calendar (500K a month), the battle pass (1M a month), gold
pouches (1 in `GOLD_POUCH_ODDS` kills) and payments (off). Kills, the Shop's buyback (none) and
residents (they never buy) mint none.

It leaves through Market tax (2%, capped at 5M an offer), enchant gold rerolls
(`enchant_gold`), the Pet Sitter, and insurance. Accounting is in `economy.tsv` (ECON-011).

## Loops and leaks checked

- No profitable loop and no arbitrage under the deployed flags (UPG-006, `econ_loops.rs`). The
  scrap rows return 5% and never a catalyst.
- Every recipe input trades on the Market (CRAFT-004, `crafting_trade.rs`), so specialisation
  works. Residents add supply only, never demand.
- Ore has one consumer (smelting) and bars feed every recipe, so the mining band sets the pace
  of crafting. Kill ore is under 5% of mining.

## Imbalances to bring to ECON-002 / ECON-006

1. **Untiered pieces are the most common top reward.** A named piece takes hours from its home
   row or its blueprint, against weeks for a Divine. This is with the reviewer (CRAFT-005).
2. **Herb is scarce past ring 3** (7/h fresh, 26/h endgame). Brews cost 5-12 herbs, so potions
   from the alchemy table cost hours above ring 6. Watch it in play.
3. **The guide prices predate the rebalance.** The Legendary x20 and Divine x100 multipliers, and
   T7-T10, were set before rarity B made those pieces 10-100x rarer. ECON-002 should recompute the
   guides from these acquisition times before ECON-006 freezes a registry.
4. Early fishing (T0 tools) is worth 1.2-1.8x early mining. That's fine for now (GATH-006).

**ECON-001: Done** as the flow analysis. Valuation (ECON-002/006) builds on it.
