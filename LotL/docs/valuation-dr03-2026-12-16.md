# DR-03: candidate valuation of all 741 items (2026-12-16)

Austin's decision response, decision 2, approves an individual valuation revision. **This is a
candidate. No live price changes, and nothing in the game reads it.**
- The registry is `valuation_candidate.csv` in the audit package: 2,841 rows, one per item and per
  obtainable rarity of each equipment piece.
- The dashboard's Items tab shows the candidate and its band beside the live guide, for the
  rarity chosen in the filter.
- Tool: `tools/valuation/valuation.py`. Its inputs come from `kernel/tests/valuation.rs`
  (ignored): `design_shares` uses the game's own drop function, and `craft_hours` uses the bench
  and forge costs. `build_package.py` runs it as step 4b.

## The method: replacement cost through the cheapest route

value = min over routes (hours of the route × gold-equivalent value of an active hour where the
route is played)

| Item kind | Routes |
|---|---|
| **Tiered equipment, each rarity** | (a) **Drop:** that design at that rarity, at the best danger. The rate is supplier kills/h × gear chance × the design's share of drops (exact, from `drop_for_ppm`) × rarity B share. (b) **Make:** a Common from the workbench, then forge steps from the rarity below (bars + essence hours, plus a Divine Catalyst on the last step). A dropped Rare can be forged to Legendary, so each rarity takes the cheaper of dropping it or forging it from the one below. |
| **Untiered, each rarity** | The register chance of its home row under `--ut-rare` at 9 clears an hour (time between clears included). A rarer copy serves as well, so Rare = one drop of any rarity, Legendary ÷ 40%, Divine ÷ 4%. Items only in the general pool use 0.5 world event boss kills an hour. |
| **Ores, ingots, coal** | Hours to mine one at the candidate rates, at the danger where that metal is mined. An ingot is 2 ore (+1 coal from cobalt). |
| **Essence, herb, Divine Catalyst, Legendary and Divine eggs** | Hours to find one at the best danger. Eggs up to Rare are priced at the Pet Sitter. |
| **Keys, potions, elixirs, food, tools, plans, tokens, fish** | The live guide, marked "kept". These are not equipment or gathered units and are not revalued here. |

**Inputs (knobs in `CONFIG`, Austin's to set):**
- The supplier plays at 2,600 kills an hour. The cheapest supplier sets a Market price.
- Hour value by danger, from the middle of P121 §17's bands:

  | Danger | Hour value |
  |---|---:|
  | D1-4 | 100K |
  | D5-8 | 300K |
  | D9-12 | 700K |
  | D13-16 | 1.75M |
  | D17-20 | 2.5M |

- Clears an hour and event boss kills an hour, as above.

The method does not force anything into a band. Each value is computed first, and only then
labeled with Austin's provisional band.

## What it gives

| Example | Live guide | Candidate | Band | Route |
|---|---:|---:|---|---|
| Broadsword T1 Common / Legendary / Divine | 6K / 120K / 600K | 48K / 250K / 9.4M | Abundant / Useful / Desirable | drop at D3; forge; forge + catalyst |
| Knightly Longsword T6 Common / Legendary / Divine | 3.5M / 70M / 350M | 170K / 1.3M / 12M | Useful / Desirable / Scarce | 0.25 h drop; forge; forge + catalyst |
| Sword of Ages T10 Common / Legendary / Divine | 90M / 1.8B / 2.0B (capped) | 1.0M / 17M / 72M | Desirable / Scarce / Exceptional | 0.42 h at D20; forge 232 h cheaper than drop; forge |
| Broken Compass (UT, D1) Rare / Legendary / Divine | 75M / 300M / 1.5B | 45M / 110M / 1.1B | Exceptional / Exceptional / Mega-rare | 453 h of D1 clears |
| Riftwalker (UT, D20) Rare / Legendary / Divine | 75M / 300M / 1.5B | 850M / 2.1B / 21B | Mega-rare / Mythical / beyond | 342 h of D20 clears |
| Divine Catalyst | 25M | 8.7M | Desirable | 3.5 h at D20 |
| Legendary / Divine egg | 500K / 500K | 14M / 94M | Scarce / Exceptional | found eggs, Formula D |
| Iron Ore / Riftstone Ore / Riftsteel Ingot | 800 (row) or 196 (stack) / 12K / 30K | 670 / 9.8K / 25K | Below abundant / Abundant | mining |

Rows by band, across 2,841 rows (after the retired-design fix below):

| Band | Rows | Mostly |
|---|---:|---|
| Abundant ordinary, 1K-100K | 309 | T0-T5 Commons and Uncommons, gathered units |
| Useful progression, 100K-1M | 1,189 | T0-T5 Rare and Legendary; T6-T10 Commons and Rares |
| Desirable endgame, 1M-10M | 496 | low-tier Divines, T6-T10 Legendaries |
| Scarce specialist, 10M-40M | 224 | T6-T10 Divines, T10 Legendaries |
| Exceptional, 40M-150M | 89 | T10 Divines, early Untiered pieces |
| Rare best-in-slot, 150M-500M | 97 | mid-danger Untiered pieces |
| Mega-rare, 500M-1.5B | 101 | late Untiered pieces, Divine Untiered from early dungeons |
| Mythical jackpot, 1.5B-20B | 128 | late Untiered Legendary and Divine |
| Beyond 20B (review) | 184 | the 49 general-pool-only Untiered pieces, and late Untiered Divines |
| Below 1K | 24 | single ore units, herbs, low fish |

## What it says (for Austin)

1. **Tiered gear's value is set by the forge, not by the old ladder.** From T6 up, a specific
   design's Common drops in well under an hour at its best danger. A Legendary or Divine is
   cheapest to forge from one. So the T6-T10 Legendary and Divine candidate values (1-85M) sit
   far below the old ×20/×100 guides (70M-2B). Common T6-T10 pieces land at 0.2-2.4M, not
   3.5-90M. This is the evidence-based version of "the 867M an hour", with no blanket cut: each
   number comes from its own route.
2. **The jackpots sit in Untiered gear and Divine eggs, not in tiered gear.** A named Untiered
   piece at a realistic cadence takes hundreds of hours. REV-019's 36-127 h counted clear time
   only. Its Divine copy takes thousands. These land in Austin's top four bands without any
   adjustment.
3. **Low-tier Divine pieces are catalyst-bound.** A T0-T5 Divine costs a Divine Catalyst (8.7M)
   whatever its use. The candidate prices the cost, not the usefulness. That is a utility
   question for Austin, marked in each row's note.
4. **49 Untiered pieces exist only in the general pool** (world event bosses, the Abyss). One
   specific piece is about 1 in 100,000 event boss kills, so effectively unobtainable. Either
   that is intended (mythical), or they need home rows. Listed for DR-08.
5. **Unit vs stack price (D2).** The Ditch Weed, Iron Ore and Essence item rows read 800 from
   the code price fallback, while their Market stacks read 169/196/420
   (`town::STACK_PRICES`). The candidate gives one unit value each (320 / 670 / 480).
   - **The code fix:** `town::code_price` reads the stack price for the material item rows,
     which makes one price for both forms. It is a shared rule, so it goes in the protocol 127
     batch with DR-02.
   - **Who uses the row price:** residents pricing their pack items read it today.
6. **Value cap.** The candidate is uncapped. Removing `VALUE_CAP` from the live guide is a
   separate candidate flag. It is not built yet and goes with the 127 batch.

Nothing here changes live prices. Austin picks individual values, or the knobs, and the
reviewer applies the agreed rows as `items.json` `value` overrides.

**Correction (S70, after REV-037).** The 24 designs of the retired families (Baton, Bolt Pouch
and Riot Shield) are now "kept (retired: nothing makes it)" at their old reference price. The
first build valued the tiered ones as if the workbench could make them, and it cannot. The new
kernel/tests/retired_never_drop.rs checks that no drop pool, dungeon row or blueprint can make a
retired design. The band counts above are after this fix.
