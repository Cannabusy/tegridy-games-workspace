# UPG-002, UPG-005, CRAFT-006: upgrade paths, drops against crafting, recipe margins (2026-12-16)

All figures use the deployed flags (REV-007). They come from ignored tests in
`kernel/tests/econ_loops.rs`:

    cargo test --release -p lw-kernel --test econ_loops -- --ignored --nocapture

## UPG-002: every upgrade path

| Path | What it does | Restrictions | Cost and hours |
|---|---|---|---|
| Forge rarity step | One step up (Common to Uncommon ... Legendary to Divine), adds an enchantment slot, grows one enchantment a grade | Worn piece; forge tier 1 up to Rare, tier 2 Legendary, tier 3 Divine (`forge_cap`); never past Divine | Bars of the tier's metal + essence; per step and per path in [crafting-hours-s62](crafting-hours-s62-2026-12-16.md): Common to Divine 2.5 h (T0) to 37.5 h (T10) for the at-level payer |
| Direct rarity | No path skips steps. A holiday event boss's drop comes one rarity up (`forge_rarity` on the drop) | Event bosses only | Loot, not a recipe |
| Tier | None: a piece never changes tier. A higher tier is a new piece (drop, bench, Market) | - | Bench: 0.4 h (T0) to 5.6 h (T10) |
| Special (awakened) | A weapon made Divine at the forge gets its family's awakened signature | Weapons of the eight families | Included in the Divine step |
| Enchant reroll | Rerolls the enchantments, keeps rarity, tier and the awakened one (`econ_loops::no_rarity_bypass`) | Rarity at least Uncommon | Gold or essence by tier and rarity |
| Set pieces | Drop from dungeon tables only; forge like any piece | - | Forge path as for their tier |
| Untiered | Blueprint (learned from boss kills or a plan) + bars + essence (+ a component on some rows) | Forge tier from the row | 1.3-7.1 h ([crafting-hours-s62](crafting-hours-s62-2026-12-16.md)) |
| Station tiers (one-time, account-wide) | Unlocks Legendary (forge tier 2) and Divine (tier 3) | One upgrade at a time, 2 and 10 min timers | 15.7 h + 37.6 h fresh |

## UPG-005: dropping a Legendary or Divine against making one

Crafting includes the bench piece. Drops are rarity B, an ordinary piece of any slot or class at
that danger (for one particular slot, multiply by about 4). Boss kills are rarity B's boss table,
at 1.5 pieces a kill.

| Tier (danger) | Craft to Legendary, fresh / endgame | Craft to Divine, fresh / endgame | Drop a Legendary (any piece), fresh / endgame | Drop a Divine (any piece), fresh / endgame | Boss kills per Legendary / Divine |
|---|---|---|---|---|---|
| T1 (D3) | 1.7 h / 1.0 h | 3.4 h / 2.2 h | 361 h / 97 h | 11905 h / 3205 h | 5797 / 166667 |
| T3 (D5) | 2.1 h / 1.3 h | 4.5 h / 3.0 h | 235 h / 63 h | 6803 h / 1832 h | 4386 / 95238 |
| T6 (D10) | 3.3 h / 2.3 h | 8.1 h / 5.7 h | 74 h / 20 h | 1443 h / 389 h | 2193 / 28986 |
| T8 (D15) | 6.0 h / 4.3 h | 15.0 h / 10.6 h | 37 h / 10 h | 433 h / 117 h | 1095 / 8547 |
| T10 (D20) | 17.4 h / 12.3 h | 43.1 h / 30.5 h | 19 h / 5 h | 130 h / 35 h | 546 / 2525 |

**Finding: crafting is the main route to Legendary and Divine.** It is 3x (T10) to 3,500x (T1)
faster than waiting for a drop. A drop is a lucky bonus, not a route. Both routes still matter:
- A drop skips the hours, and its enchantments are rolled differently.
- The crafter first pays 53 h of station tiers, once per account.
- §6's bands (T1-3 2-4 h ... T10 25-50 h) are Austin's own targets for the upgrade investment,
  and the forge meets them.

If the reviewer wants drops to stay a real route at low tiers, the lever is the forge's
Legendary and Divine steps (or a component that only drops). Austin's §6 bands for those steps
would then need to rise. That is a choice about his targets.

## CRAFT-006: every recipe's margin at guide prices

Inputs and output are valued at `town::default_price`. Iron ore is the stock material at 196, so
iron smelting is +25% like the rest. The row printed for iron reads the unused resource id.

| Recipe | Inputs at guide | Output at guide | Margin |
|---|---:|---:|---:|
| Smelt Copper Ingot ingot | 240 | 300 | +25% |
| Smelt Silver Ingot ingot | 800 | 1000 | +25% |
| Smelt Gold Ingot ingot | 1800 | 2250 | +25% |
| Smelt Cobalt Ingot ingot | 4150 | 5000 | +20% |
| Smelt Crimsonite Ingot ingot | 10150 | 12500 | +23% |
| Smelt Riftsteel Ingot ingot | 24150 | 30000 | +24% |
| Bench T0 weapon | 21300 | 1000 | -95% |
| Forge T0 weapon to rarity 4 (guide gain) | 78060 | 80000 | +2% |
| Bench T1 weapon | 24600 | 6000 | -76% |
| Bench T2 weapon | 27900 | 30000 | +8% |
| Bench T3 weapon | 42700 | 120000 | +181% |
| Forge T3 weapon to rarity 4 (guide gain) | 189350 | 9600000 | +4970% |
| Bench T4 weapon | 105660 | 400000 | +279% |
| Bench T5 weapon | 256440 | 1200000 | +368% |
| Bench T6 weapon | 381840 | 3500000 | +817% |
| Forge T6 weapon to rarity 4 (guide gain) | 1756640 | 280000000 | +15840% |
| Bench T7 weapon | 1211960 | 8000000 | +560% |
| Bench T8 weapon | 1580020 | 18000000 | +1039% |
| Bench T9 weapon | 4954920 | 40000000 | +707% |
| Forge T9 weapon to rarity 4 (guide gain) | 22695960 | 280000000 | +1134% |
| Bench T10 weapon | 9318240 | 90000000 | +866% |
| Forge T10 weapon to rarity 4 (guide gain) | 42638040 | 280000000 | +557% |
| Brew Health Potion | 845 | 800 | -5% |
| Brew Mana Potion | 1265 | 800 | -37% |
| Brew Tincture of Fury | 3708 | 4000 | +8% |
| Brew Tincture of Warding | 3708 | 4000 | +8% |
| Cook Grilled Perch | 200 | 300 | +50% |
| Cook Smoked Trout | 850 | 1000 | +18% |
| Cook Fisherman's Stew | 1318 | 1600 | +21% |
| Cook Spiced Salmon | 4107 | 4500 | +10% |
| Cook Abyssal Fish Fillet | 40420 | 45000 | +11% |
| Cook Hunter's Feast | 14096 | 16000 | +14% |
| Tool Copper Pickaxe | 3380 | 1800 | -47% |
| Tool Iron Pickaxe | 29050 | 2940 | -90% |
| Tool Gold Pickaxe | 219150 | 13500 | -94% |
| Tool Cobalt Pickaxe | 567200 | 30000 | -95% |
| Tool Rift Pickaxe | 4600800 | 180000 | -96% |
| Tool Rift Rod | 4600800 | 180000 | -96% |
| Blueprint Patient Zero | 309000 | 250000000 | +80806% |
| Blueprint Dead Star | 4668000 | 250000000 | +5256% |
| Blueprint Riftwalker | 9336000 | 15000000 | +61% |
| Blueprint Kingsbane | 5397000 | 250000000 | +4532% |
| Blueprint Yesterday | 386250 | 250000000 | +64625% |
| Blueprint Broken Compass | 309000 | 15000000 | +4754% |

Findings:
- **Smelting** gains 20-25%, because an ingot's guide is 2.5 ore and the recipe takes two.
  Processing pays a little, as it should.
- **Potions, tinctures and food** are within -37% to +50%: near break-even, so the inputs are
  priced sensibly.
- **Tools** sell for 5-50% of their inputs. They are made to be used, not sold, and the shop and
  residents never buy them.
- **The bench from T3 and the forge's last steps make guide value far above their inputs.** The
  T6 Divine step costs 1.8M of bars and essence and adds 280M of guide value. A T3 blueprint
  piece costs 0.3-0.4M for a 200-250M guide. This is not a supply defect: the inputs are now
  hours of play (UPG-005). The cause is the guide multipliers (`RARITY_PRICE_PCT` 20x and 100x;
  Untiered 250M), which LOOT-003 also found. Guide values are Austin's (ECON-006). Real Market
  prices for crafted Divines will settle on trades, and the guide follows them.
