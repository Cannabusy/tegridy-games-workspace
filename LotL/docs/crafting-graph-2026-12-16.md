# Crafting and upgrade graph (S59, 2026-12-16)

Amendment P121-A §5-6. Read from the code (`crates/shared/src/workshop.rs`,
`crates/kernel/src/stations.rs`, `content/world.json` `blueprints`, `item.rs`, `gather.rs`,
`loot.rs`), live unless marked candidate. Measurements and times:
[economy-progression-2026-12-16.md](economy-progression-2026-12-16.md).

## Producers

| Resource | Produced by | Rate (live) |
|---|---|---|
| Copper, Silver, Gold, Cobalt, Crimsonite, Riftstone ore | Veins (`gather.rs`), each metal over nine danger rings; pickaxe of the metal before or better | 4,000-8,400 an hour (advanced miner) |
| Iron Ore (the old material, stock count, ledger) | Iron veins; kills (ring material chance, `loot::MATERIALS`); scrapping (15% of bench ore + forge ore) | 6,700 an hour from veins |
| Coal | Coal seams (1 vein in 7 from ring 9) | 5,000 an hour |
| Ingots (Copper ... Crimsonite, Riftsteel) | Smelting at the forge: 2 ore an ingot, + 1 coal from cobalt up; forge tier 1 (copper, iron), 2 (silver, gold), 3 (the rest) | ore rate / 2 |
| Fish (8 kinds) | Fishing spots, 1-3 a working, rod tier sets the kinds | 560-1,375 an hour |
| Ditch Weed (herb), Essence | Kills only (ring material chances); no herb nodes | with kills |
| Equipment | Kills, bosses, dungeon tables, events (part 1), the workbench, blueprints | part 1 |

## Consumers (every recipe)

| Station | Recipe | Takes | Gives |
|---|---|---|---|
| Any | Station upgrade to tier 2 / 3 | herb, **iron ore**, essence (forge 60/180 ore + 15/45 essence; bench 30/90 herb + 50/150 ore; table 20/60 ore + 40/120 essence; alchemy 60/180 herb + 15/45 essence), 2 / 10 min | station tier |
| Forge | **Rarity upgrade** (`forge_plan`) | **iron ore only**: 10 x r^2 x (tier + 2) for rarity r (Common to Divine 300 x (tier + 2)); forge tier caps at Rare / Legendary / Divine | rarity + 1, one enchantment grade + 1, a new enchantment (a Divine weapon's Awakened); always succeeds |
| Forge | Smelt | 2 ore (+1 coal cobalt up) | 1 ingot |
| Forge | Scrap | a pack piece | 15% of its bench cost and of its forge ore |
| Forge | Blueprint (28 rows) | ingots (gold 14 rows, riftsteel 11, crimsonite 2, silver 1; 20-60 each), essence, a component piece | one Untiered piece |
| Workbench | Gear T0-T10 | herb 4(t+1)^2, iron ore 12(t+1)^2, essence 3(t+1)^2, and ingots from T3: iron 4, silver 5, gold 6, cobalt 8, crimsonite 40 / 80 (T7 / T8), riftsteel 60 / 150 (T9 / T10) | a Common piece |
| Workbench | Pickaxe / rod tier t | t 0: herb and iron ore; t >= 1: 5 (rod 3) ingots of metal t | a tool |
| Enchanting table | Reroll | gold (`forge_cost`) or essence 12 (tier + 1)(rarity + 1) | new enchantments, same rarity |
| Alchemy table | Brew (4) | herb 5-12, essence 0-4 | potions, tinctures |
| Alchemy table | Cook (6) | fish 1-2 of a kind, herb 0-4, essence 0-1, coal 0-1 | foods |

## Findings

- **Unused: Copper ingots.** Nothing consumes them: tools of tier t take metal t from tier 1
  (iron), the bench takes no ingots below T3, no blueprint uses copper. Copper ore's only use
  is smelting into an ingot nothing needs; copper is Market-only.
- **Barely used: Cobalt ingots** (bench T6 8 a piece, the tier-4 pickaxe and rod; no
  blueprint); **Silver** (bench T4 5, tools, one blueprint). Coal: smelting cobalt and up and one
  cook.
- **Obsolete: the forge's rarity upgrade** takes only the old iron ore, at 1/10 to 1/30 of an
  hour of live mining per tier (`measure_upgrades`): it bypasses every new ore, bar and
  smelting step, and is the cheapest path to Divine in the game. Station upgrades and the bench
  also run on iron ore and herb: iron ore is the one material every recipe wants, the other
  six metals feed only tools, bench T3+ and blueprints.
- **Missing dependencies:** equipment upgrades take no refined material; no recipe consumes
  ore except smelting and (iron) the old recipes; no recipe consumes fish but cooking.
- **Disproportionate:** bench T7-T10 ingots jump 8 to 40 to 150 while the forge's whole
  Divine path at T10 is 3,600 iron ore (32 minutes of mining). A T10 Divine is worth 100x its
  Common at guide (capped at 2B) for half an hour of ore.
- **Untiered and set pieces** can be forged to Divine like any piece (iron ore by their tier):
  a rarity path beside their drop tables; the candidate charges them the T10 bars. To be set
  one by one (§6 "individually evaluated").
- **Loops and arbitrage (checked):** no profitable loop: scrapping returns 15% of making and
  forging, every forge step costs more than the last, rarity never goes down or repeats
  (`no_profitable_forge_and_scrap_loop`, live and candidate). No item multiplication path found
  in the forge, scrap, smelt, bench or blueprint handlers (each burns before it gives, refuses
  when the pack lacks room, and the material ledger audit balances in the workshop tests).
  The large gap between forge cost and guide value is a balance gap, not an implementation
  defect. No real defect was found or fixed in S59.

## Candidate (`--upgrade-candidate`, off by default)

The forge raises rarity for **bars of the item tier's metal and essence**, no iron ore
(`progression::upgrade_metal`, `upgrade_bars`, `upgrade_essence`): copper T0-T2, iron T3,
silver T4, gold T5, cobalt T6, crimsonite T7-T8, riftsteel T9-T10 (and Untiered). Each tier's
total follows Austin's §6 shape 10 / 30 / 120 / 350 (of 510), sized to the §6 hours at the
candidate's advanced gathering rate, two ore a bar (live smelting; Austin's example assumed
three) and a coal a bar from cobalt; essence a fifth of the bars. Always succeeds: no failure
gambling, no paid shortcut; bars bought from other players shorten it. Scrapping a piece gives
back 15% of the bars its rarity took (no iron ore for the forge share) under the candidate.
Tests: `forge_candidate_through_the_world`, `upgrade_hours_are_in_austins_bands`,
`no_profitable_forge_and_scrap_loop`. Copper ingots get their first consumer.

Not changed (proposals): the bench's gear recipes (already ingots from T3; T0-T2 could take
copper ingots), station upgrades on iron ore, blueprint ingot counts against the new ore
rates, cobalt and silver blueprints.
