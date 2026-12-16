# Crafting in bars and essence, measured in hours (S62, REV-004 return, 2026-12-16)

Austin, 2026-12-16 07:04 UTC: "crafting cost still says iron ore instead of ingots same as
upgrading tier should just cost a shit ton of essence, upgrading any of these shouldnt be easy it
should take dedication to repeatedly playing the game farming loot and resources. 15 essence is
like a couple drops bro." Reviewer return REV-004 and REVIEW-CHARTER §3.0/§3.4.

**Candidates, off by default** (the reviewer switches them in `deploy/server.args`). Live is
byte for byte unchanged (`switches_off_are_the_live_game`, `live_rolls_are_unchanged`).

| Flag | Now |
|---|---|
| `--upgrade-candidate` | Forge rarity steps: bars of the item tier's metal and essence; 60% of Austin's §6 hours in bars, 40% in essence at the payer's essence income; no step under 20 essence (`UPGRADE_TOTAL_BARS`, `UPGRADE_TOTAL_ESSENCE`, `ESSENCE_MIN`) |
| `--recipe-candidate` | Workbench: 15% of the tier's Divine path in bars and essence, no herb, no Iron Ore. Station tier 2: 1,000 essence + 600 iron bars; tier 3: 4,000 essence + 1,500 gold bars; no herb, no ore. Blueprints: ingots x5 and essence for 40% of the hours (at least x10 of the row). Tools: tier 0 20 herb; tier t 25t bars and 40t essence. No recipe takes raw ore; ore only feeds smelting |
| `--scrap-candidate` | 5% of the item's own recipe (unchanged) |
| `--kill-ore-candidate` (new) | Kills drop Iron Ore a fifth as often and bosses' big stacks keep a fifth of their ore (`KILL_ORE_PCT` 20) |

**Who pays (the reading of "the player who pays it").** Gear of a tier is paid by an at-level
character: 700 kills an hour at the ring where that tier drops (rings 5-20; ring 5 is the floor
because rings 1-4 drop essence on 0-8% of kills). Station tier 2 by a ring 5 character, tier 3 by
a ring 10 character. Every table also shows the endgame rate (2,600 kills an hour at the same
ring): an endgame farmer pays the same things in fewer hours, as drop boosts do; the lines are set
for the at-level payer. Bars are self-farmed at the S59 advanced gathering rate (two ore a bar, a
coal a bar from cobalt up); herb at ring 1 (12% a kill).

Reproduce: `cargo test --release -p lw-kernel --test econ_progression measure_recipes_and_scrap -- --ignored --nocapture`.

Screenshots at 2560x1369 with `--upgrade-candidate --recipe-candidate --scrap-candidate
--kill-ore-candidate` (plus rarity B and the ore candidate) on a local server, Hideout tier 1:
`/mnt/project-files/previews/crafting-costs-s62/` (forge, scrap, scrap-slot1 and scrap-slot2
(the T6 and T10 pieces picked; new headless `--station scrap@K`), smelt, plans, bench, tools,
enchant, alchemy, cook). Every cost row reads Essence and an Ingot; no row says Iron Ore except
the Smelt tab, which turns ore into ingots.


### Forge rarity upgrades (whole Common to Divine path, and each step)
| Cost | Bars | Essence | Herb | Payer | Bar hours | Essence hours fresh / endgame | Herb hours | Total hours fresh / endgame | Essence share fresh / endgame | Raw ore |
|---|---|---:|---:|---|---:|---|---:|---|---|---|
| T0 Common to Divine | 292 Copper bars | 103 | 0 | ring 5 | 1.2 | 1.3 / 0.4 | 0.0 | **2.5** / 1.6 | 53% / 23% | none |
| T1 Common to Divine | 364 Copper bars | 113 | 0 | ring 5 | 1.5 | 1.5 / 0.4 | 0.0 | **3.0** / 1.9 | 49% / 21% | none |
| T2 Common to Divine | 438 Copper bars | 125 | 0 | ring 5 | 1.8 | 1.6 / 0.4 | 0.0 | **3.4** / 2.2 | 47% / 20% | none |
| T3 Common to Divine | 471 Iron bars | 139 | 0 | ring 5 | 2.1 | 1.8 / 0.5 | 0.0 | **3.9** / 2.6 | 46% / 19% | none |
| T4 Common to Divine | 646 Silver bars | 182 | 0 | ring 5 | 3.0 | 2.4 / 0.6 | 0.0 | **5.4** / 3.6 | 44% / 17% | none |
| T5 Common to Divine | 719 Gold bars | 241 | 0 | ring 6 | 3.6 | 2.6 / 0.7 | 0.0 | **6.2** / 4.3 | 42% / 17% | none |
| T6 Common to Divine | 482 Cobalt bars | 366 | 0 | ring 9 | 4.2 | 2.9 / 0.8 | 0.0 | **7.1** / 5.0 | 41% / 16% | none |
| T7 Common to Divine | 628 Crimsonite bars | 597 | 0 | ring 12 | 6.0 | 4.1 / 1.1 | 0.0 | **10.1** / 7.1 | 40% / 15% | none |
| T8 Common to Divine | 817 Crimsonite bars | 877 | 0 | ring 15 | 7.8 | 5.2 / 1.4 | 0.0 | **13.0** / 9.2 | 40% / 15% | none |
| T9 Common to Divine | 1081 Riftstone bars | 1513 | 0 | ring 18 | 12.0 | 8.0 / 2.2 | 0.0 | **20.0** / 14.2 | 40% / 15% | none |
| T10 Common to Divine | 2027 Riftstone bars | 3150 | 0 | ring 20 | 22.5 | 15.0 / 4.0 | 0.0 | **37.5** / 26.5 | 40% / 15% | none |
| T1 to Uncommon | 7 Copper bars | 20 | 0 | ring 5 | 0.0 | 0.3 / 0.1 | 0.0 | **0.3** / 0.1 | 90% / 71% | none |
| T1 to Rare | 21 Copper bars | 20 | 0 | ring 5 | 0.1 | 0.3 / 0.1 | 0.0 | **0.3** / 0.2 | 75% / 45% | none |
| T1 to Legendary | 86 Copper bars | 20 | 0 | ring 5 | 0.4 | 0.3 / 0.1 | 0.0 | **0.6** / 0.4 | 42% / 16% | none |
| T1 to Divine | 250 Copper bars | 53 | 0 | ring 5 | 1.0 | 0.7 / 0.2 | 0.0 | **1.7** / 1.2 | 40% / 15% | none |
| T6 to Uncommon | 9 Cobalt bars | 20 | 0 | ring 9 | 0.1 | 0.2 / 0.0 | 0.0 | **0.2** / 0.1 | 67% / 35% | none |
| T6 to Rare | 28 Cobalt bars | 21 | 0 | ring 9 | 0.2 | 0.2 / 0.0 | 0.0 | **0.4** / 0.3 | 41% / 16% | none |
| T6 to Legendary | 114 Cobalt bars | 83 | 0 | ring 9 | 1.0 | 0.7 / 0.2 | 0.0 | **1.6** / 1.2 | 40% / 15% | none |
| T6 to Divine | 331 Cobalt bars | 242 | 0 | ring 9 | 2.9 | 1.9 / 0.5 | 0.0 | **4.8** / 3.4 | 40% / 15% | none |
| T10 to Uncommon | 40 Riftstone bars | 62 | 0 | ring 20 | 0.4 | 0.3 / 0.1 | 0.0 | **0.7** / 0.5 | 40% / 15% | none |
| T10 to Rare | 119 Riftstone bars | 185 | 0 | ring 20 | 1.3 | 0.9 / 0.2 | 0.0 | **2.2** / 1.6 | 40% / 15% | none |
| T10 to Legendary | 477 Riftstone bars | 741 | 0 | ring 20 | 5.3 | 3.5 / 0.9 | 0.0 | **8.8** / 6.2 | 40% / 15% | none |
| T10 to Divine | 1391 Riftstone bars | 2162 | 0 | ring 20 | 15.4 | 10.3 / 2.8 | 0.0 | **25.7** / 18.2 | 40% / 15% | none |

### Workbench, a Common piece
| Cost | Bars | Essence | Herb | Payer | Bar hours | Essence hours fresh / endgame | Herb hours | Total hours fresh / endgame | Essence share fresh / endgame | Raw ore |
|---|---|---:|---:|---|---:|---|---:|---|---|---|
| T0 piece | 43 Copper bars | 20 | 0 | ring 5 | 0.2 | 0.3 / 0.1 | 0.0 | **0.4** / 0.2 | 59% / 28% | none |
| T1 piece | 54 Copper bars | 20 | 0 | ring 5 | 0.2 | 0.3 / 0.1 | 0.0 | **0.5** / 0.3 | 54% / 24% | none |
| T2 piece | 65 Copper bars | 20 | 0 | ring 5 | 0.3 | 0.3 / 0.1 | 0.0 | **0.5** / 0.3 | 49% / 21% | none |
| T3 piece | 70 Iron bars | 20 | 0 | ring 5 | 0.3 | 0.3 / 0.1 | 0.0 | **0.6** / 0.4 | 45% / 18% | none |
| T4 piece | 96 Silver bars | 23 | 0 | ring 5 | 0.4 | 0.3 / 0.1 | 0.0 | **0.7** / 0.5 | 40% / 15% | none |
| T5 piece | 108 Gold bars | 32 | 0 | ring 6 | 0.5 | 0.4 / 0.1 | 0.0 | **0.9** / 0.6 | 39% / 15% | none |
| T6 piece | 72 Cobalt bars | 52 | 0 | ring 9 | 0.6 | 0.4 / 0.1 | 0.0 | **1.0** / 0.7 | 40% / 15% | none |
| T7 piece | 94 Crimsonite bars | 88 | 0 | ring 12 | 0.9 | 0.6 / 0.2 | 0.0 | **1.5** / 1.1 | 40% / 15% | none |
| T8 piece | 122 Crimsonite bars | 131 | 0 | ring 15 | 1.2 | 0.8 / 0.2 | 0.0 | **1.9** / 1.4 | 40% / 15% | none |
| T9 piece | 162 Riftstone bars | 226 | 0 | ring 18 | 1.8 | 1.2 / 0.3 | 0.0 | **3.0** / 2.1 | 40% / 15% | none |
| T10 piece | 304 Riftstone bars | 472 | 0 | ring 20 | 3.4 | 2.2 / 0.6 | 0.0 | **5.6** / 4.0 | 40% / 15% | none |

### Station tier upgrades (every station the same), plus the build timer
| Cost | Bars | Essence | Herb | Payer | Bar hours | Essence hours fresh / endgame | Herb hours | Total hours fresh / endgame | Essence share fresh / endgame | Raw ore |
|---|---|---:|---:|---|---:|---|---:|---|---|---|
| Any station to tier 2 (timer 2 min) | 600 Iron bars | 1000 | 0 | ring 5 | 2.7 | 13.0 / 3.5 | 0.0 | **15.7** / 6.2 | 83% / 57% | none |
| Any station to tier 3 (timer 10 min) | 1500 Gold bars | 4000 | 0 | ring 10 | 7.5 | 30.1 / 8.1 | 0.0 | **37.6** / 15.6 | 80% / 52% | none |

### Blueprints (Untiered pieces; payer at ring 20)
| Cost | Bars | Essence | Herb | Payer | Bar hours | Essence hours fresh / endgame | Herb hours | Total hours fresh / endgame | Essence share fresh / endgame | Raw ore |
|---|---|---:|---:|---|---:|---|---:|---|---|---|
| Patient Zero | 100 Gold bars | 200 | 0 | ring 20 | 0.5 | 1.0 / 0.3 | 0.0 | **1.5** / 0.8 | 66% / 34% | none |
| Containment Suit | 100 Gold bars | 200 | 0 | ring 20 | 0.5 | 1.0 / 0.3 | 0.0 | **1.5** / 0.8 | 66% / 34% | none |
| Carrier's Seal | 125 Silver bars | 150 | 0 | ring 20 | 0.6 | 0.7 / 0.2 | 0.0 | **1.3** / 0.8 | 55% / 25% | none |
| Dead Star | 150 Riftstone bars | 400 | 0 | ring 20 | 1.7 | 1.9 / 0.5 | 0.0 | **3.6** / 2.2 | 53% / 24% | none |
| Robes of the Observatory | 150 Riftstone bars | 400 | 0 | ring 20 | 1.7 | 1.9 / 0.5 | 0.0 | **3.6** / 2.2 | 53% / 24% | none |
| Orbit of Eternity | 150 Crimsonite bars | 300 | 0 | ring 20 | 1.4 | 1.4 / 0.4 | 0.0 | **2.9** / 1.8 | 50% / 21% | none |
| Riftwalker | 300 Riftstone bars | 800 | 0 | ring 20 | 3.3 | 3.8 / 1.0 | 0.0 | **7.1** / 4.4 | 53% / 24% | none |
| Event Horizon | 200 Riftstone bars | 500 | 0 | ring 20 | 2.2 | 2.4 / 0.6 | 0.0 | **4.6** / 2.9 | 52% / 22% | none |
| Heart of the Wild | 150 Crimsonite bars | 300 | 0 | ring 20 | 1.4 | 1.4 / 0.4 | 0.0 | **2.9** / 1.8 | 50% / 21% | none |
| Kingsbane | 175 Riftstone bars | 350 | 0 | ring 20 | 1.9 | 1.7 / 0.4 | 0.0 | **3.6** / 2.4 | 46% / 19% | none |
| Ring of the Colossus | 125 Gold bars | 250 | 0 | ring 20 | 0.6 | 1.2 / 0.3 | 0.0 | **1.8** / 0.9 | 66% / 34% | none |
| Crown of the Unbowed | 125 Gold bars | 250 | 0 | ring 20 | 0.6 | 1.2 / 0.3 | 0.0 | **1.8** / 0.9 | 66% / 34% | none |
| Unbroken Wall | 125 Gold bars | 250 | 0 | ring 20 | 0.6 | 1.2 / 0.3 | 0.0 | **1.8** / 0.9 | 66% / 34% | none |
| Yesterday | 125 Gold bars | 250 | 0 | ring 20 | 0.6 | 1.2 / 0.3 | 0.0 | **1.8** / 0.9 | 66% / 34% | none |
| Oathkeeper | 125 Gold bars | 250 | 0 | ring 20 | 0.6 | 1.2 / 0.3 | 0.0 | **1.8** / 0.9 | 66% / 34% | none |
| Heart of the Elder Oak | 125 Gold bars | 250 | 0 | ring 20 | 0.6 | 1.2 / 0.3 | 0.0 | **1.8** / 0.9 | 66% / 34% | none |
| Shattered Sky | 125 Gold bars | 250 | 0 | ring 20 | 0.6 | 1.2 / 0.3 | 0.0 | **1.8** / 0.9 | 66% / 34% | none |
| Witching Hour | 125 Gold bars | 250 | 0 | ring 20 | 0.6 | 1.2 / 0.3 | 0.0 | **1.8** / 0.9 | 66% / 34% | none |
| Frontier Justice | 175 Riftstone bars | 350 | 0 | ring 20 | 1.9 | 1.7 / 0.4 | 0.0 | **3.6** / 2.4 | 46% / 19% | none |
| Final Directive | 175 Riftstone bars | 350 | 0 | ring 20 | 1.9 | 1.7 / 0.4 | 0.0 | **3.6** / 2.4 | 46% / 19% | none |
| The Final Second | 175 Riftstone bars | 350 | 0 | ring 20 | 1.9 | 1.7 / 0.4 | 0.0 | **3.6** / 2.4 | 46% / 19% | none |
| Covenant | 175 Riftstone bars | 350 | 0 | ring 20 | 1.9 | 1.7 / 0.4 | 0.0 | **3.6** / 2.4 | 46% / 19% | none |
| Silence | 175 Riftstone bars | 350 | 0 | ring 20 | 1.9 | 1.7 / 0.4 | 0.0 | **3.6** / 2.4 | 46% / 19% | none |
| Book of Unwritten Names | 175 Riftstone bars | 350 | 0 | ring 20 | 1.9 | 1.7 / 0.4 | 0.0 | **3.6** / 2.4 | 46% / 19% | none |
| Broken Compass | 100 Gold bars | 200 | 0 | ring 20 | 0.5 | 1.0 / 0.3 | 0.0 | **1.5** / 0.8 | 66% / 34% | none |
| The Liar's Facet | 125 Gold bars | 250 | 0 | ring 20 | 0.6 | 1.2 / 0.3 | 0.0 | **1.8** / 0.9 | 66% / 34% | none |
| Legionbreaker | 125 Gold bars | 250 | 0 | ring 20 | 0.6 | 1.2 / 0.3 | 0.0 | **1.8** / 0.9 | 66% / 34% | none |
| Dishonor | 125 Gold bars | 250 | 0 | ring 20 | 0.6 | 1.2 / 0.3 | 0.0 | **1.8** / 0.9 | 66% / 34% | none |

### Gathering tools
| Cost | Bars | Essence | Herb | Payer | Bar hours | Essence hours fresh / endgame | Herb hours | Total hours fresh / endgame | Essence share fresh / endgame | Raw ore |
|---|---|---:|---:|---|---:|---|---:|---|---|---|
| Pickaxe T0 | - | 0 | 20 | ring 5 | 0.0 | 0.0 / 0.0 | 0.2 | **0.2** / 0.2 | 0% / 0% | none |
| Pickaxe T1 | 25 Iron bars | 40 | 0 | ring 5 | 0.1 | 0.5 / 0.1 | 0.0 | **0.6** / 0.3 | 82% / 56% | none |
| Pickaxe T2 | 50 Silver bars | 80 | 0 | ring 5 | 0.2 | 1.0 / 0.3 | 0.0 | **1.3** / 0.5 | 82% / 55% | none |
| Pickaxe T3 | 75 Gold bars | 120 | 0 | ring 9 | 0.4 | 1.0 / 0.3 | 0.0 | **1.3** / 0.6 | 72% / 41% | none |
| Pickaxe T4 | 100 Cobalt bars | 160 | 0 | ring 15 | 0.9 | 1.0 / 0.3 | 0.0 | **1.8** / 1.1 | 52% / 23% | none |
| Pickaxe T5 | 125 Crimsonite bars | 200 | 0 | ring 20 | 1.2 | 1.0 / 0.3 | 0.0 | **2.1** / 1.4 | 44% / 18% | none |
| Pickaxe T6 | 150 Riftstone bars | 240 | 0 | ring 20 | 1.7 | 1.1 / 0.3 | 0.0 | **2.8** / 2.0 | 41% / 16% | none |

### Scrap: what comes back, against the item's own recipe
| Item | Recipe (materials, making bars, forge bars) | Back (live) | Back (candidate, 5%) |
|---|---|---|---|
| T1 Common | ([0, 0, 20], Some((0, 54)), None) | ([2, 7, 2], [None, None]) | ([0, 0, 1], [Some((0, 2)), None]) |
| T6 Rare | ([0, 0, 93], Some((4, 72)), Some((4, 37))) | ([29, 148, 22], [None, None]) | ([0, 0, 4], [Some((4, 4)), None]) |
| T10 Divine | ([0, 0, 3622], Some((6, 304)), Some((6, 2027))) | ([73, 758, 54], [None, None]) | ([0, 0, 181], [Some((6, 116)), None]) |

### Iron Ore dropped by kills against the iron mining band (425-475 an hour)
| Ring | Kill ore chance live | Fresh 700 kills/h live / candidate | Endgame 2,600 kills/h live / candidate |
|---:|---:|---|---|
| 1 | 8% | 56 / 11 | 208 / 42 |
| 3 | 14% | 98 / 20 | 364 / 73 |
| 5 | 15% | 105 / 21 | 390 / 78 |
| 8 | 14% | 98 / 20 | 364 / 73 |
| 10 | 13% | 91 / 18 | 338 / 68 |
| 15 | 11% | 77 / 15 | 286 / 57 |
| 20 | 8% | 56 / 11 | 208 / 42 |

## Against REVIEW-CHARTER §3.4 (materials and dedication)

| Line | Result | Pass |
|---|---|---|
| Ingots/bars and essence, never raw ore | Every forge, bench, station, blueprint and tool cost under the candidates: "Raw ore: none" in every row above; tests assert ore 0 (`upgrade_hours_are_in_austins_bands`, `recipe_candidate_*`) and the screenshots show no Iron Ore row | Yes |
| Essence at least a third of the hours | Forge paths 40-53% for the payer; bench 39-73%; stations 80-83%; blueprints 46-66%; tools 41-96% (tier 0 is herb only: no essence drops at ring 1) | Yes for the at-level payer; the endgame column is lower by the kill-rate ratio |
| Station tier 2 >= 10 h, tier 3 >= 30 h, plus the timer | Tier 2 15.7 h, tier 3 37.6 h (timers 2 and 10 min unchanged) | Yes |
| Every cost in hours of income of each input | Tables above, fresh and endgame | Yes |
| Kill-dropped ore does not undercut GATH-002 | Live: 56-105 iron ore an hour fresh, 208-390 endgame from kills, next to the 425-475 iron band. With `--kill-ore-candidate`: 11-21 fresh, 42-78 endgame (`kill_ore_candidate_cuts_kill_ore`: 488 to 78 in the same world) | Yes with the new flag on |
| Rarity upgrades 2-4 h T1-T3 up to 25-50 h T10 | 2.5-37.5 h for the payer (test) | Yes |
| Scrap <= ~10% of its own recipe | 5%; a T10 Common Endbringer gives back 23 essence and 15 riftsteel ingots | Yes |
