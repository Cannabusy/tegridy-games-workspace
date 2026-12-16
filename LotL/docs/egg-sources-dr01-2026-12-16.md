# DR-01: hatching up off, every egg source, per-pet acquisition (2026-12-16)

Austin's decision response (docs/decision-response-2026-12-16.md, decision 1) approves disabling
egg hatch-up. The rule becomes: **egg rarity decides pet rarity**, and the species is random
within that rarity's pool.

The switch `--egg-hatch-up=off` was already built (S46). DR-01 verifies it under the deployed
configuration and audits every route to a pet. **Activation** means replacing
`--egg-hatch-up=no-divine` with `--egg-hatch-up=off` in `deploy/server.args`. That edit is the
reviewer's, under Austin's decision 1. Nothing else changes, and no save is touched.

## Verified (`kernel/tests/egg_hatch_off.rs`)

| Test | What it checks |
|---|---|
| `the_flag_parses_to_off` | `off` is a server value. 20,000 rolls per egg rarity hatch at the egg's own rarity. |
| `every_egg_hatches_at_its_own_rarity_in_the_world` | Deployed eggs (Formula D, Sitter and guaranteed rewards up to Rare) with hatching up off. 30 incubator hatches of every egg rarity give a pet of exactly that rarity, from that rarity's live pool. Telemetry `hatched_up` stays 0, and the gold and egg ledgers audit. |
| `pets_owned_before_the_switch_are_kept` | A book with a Legendary and a Divine pet that hatched up earlier is saved, loaded into a hatch-up-off world and stepped. Species, rarity, level and abilities are unchanged, and the pets field saves byte for byte the same. |
| `a_bought_rare_egg_hatches_rare` | The Pet Sitter sells Common to Rare only, and a bought Rare egg hatches Rare. This closes defect D1 (Legendary pets for about 4.8M gold). |

Existing coverage stays: `pet_config.rs` `the_hatching_up_option_caps_or_stops_it` (rules and
world) and `egg_sources.rs` (guaranteed rewards capped at Rare).

## Every route to an egg or a pet (deployed configuration + hatching up off)

| Route | Rarity it can give | Rule |
|---|---|---|
| Ordinary kills | Common to Divine | Formula D: 0.7-3.4% of kills by danger 1-10 (flat after). Legendary 100-2,000 ppm and Divine 1-300 ppm of eggs over danger 1-20. Forager raises the egg chance, not the rarity. |
| Boss kills (realm, dungeon) | Common to Divine | 25% of boss kills. Formula D read 4 dangers up. |
| World event bosses | Common to Divine | 35% per looter, 60% on holiday events. Formula D boss row at the event's danger. A holiday raises gear rarity, never the egg. |
| Abyss last boss | none | The finale row gives gear only. |
| Pet Sitter (incubator shop) | Common, Uncommon, Rare | `--egg-incubator-top=Rare`. Legendary and Divine are not sold, and the window does not offer them. |
| Battle pass (free and premium), login calendar | up to Rare | `--egg-guaranteed-top=Rare` (REV-012) |
| Daily missions, prestige, mastery, collection log | none | |
| Market and player trades | any rarity someone found | Eggs trade as stackable items by rarity. Residents list the eggs they find and never buy. |
| Hatching | the egg's rarity only | **Hatching up off**: no route from a cheap egg to a rarer pet. |
| Reroll, level up, release | none | These change abilities, level or ownership, never rarity or species. |
| Admin grants | any | Counted on the admin row and kept out of statistics. |

**Result:** Legendary and Divine pets come only from found eggs (kills, bosses, event bosses), or
from other players who found them. Nothing that can be bought from an NPC or guaranteed
produces them.

## Pools: which species a pet of each rarity can be

A pet of rarity r is a live species of rarity r or r-1, chosen uniformly.

| Pet rarity | Pool | Only at this rarity or above |
|---|---:|---|
| Common | 13 | |
| Uncommon | 27 | |
| Rare | 26 | Grey Wolf, Brown Bear, Chimp, Stag, Lioness, Jaguar, Zebra, Fae Bunny and others first appear here |
| Legendary | 23 | Tiger, Lion, Polar Bear, Grizzly, Rhino, Arabian Horse, Demon Bunny, Red Raptor, Triceratops, Brachiosaurus, Snowpuff Cat |
| Divine | 19 | **Divine only:** Sphynx Cat, T-Rex, Armored T-Rex, Armored Triceratops, White Tiger, Dire Wolf, Mammoth, Elephant |

## A specific pet, from found eggs alone (ordinary kills, no Forager)

Exact from the game's tables (`per_pet_acquisition`). Every species in a pool has the same rate,
so one row stands for its rarity. All 680 rows are in decision-package data
`dr01_specific_pet_acquisition.csv`.

| Pet (species at rarity) | D10 fresh (700 kills/h): mean / median / p90 / p99 | D20 fresh | D20 endgame (2,600/h) |
|---|---|---|---|
| A specific Rare pet (e.g. Rare Grey Wolf) | 7.6 / 5.3 / 18 / 35 h | 3.8 / 2.6 / 8.8 / 18 h | 1.0 / 0.7 / 2.4 / 4.7 h |
| A specific Legendary pet (e.g. Legendary Tiger) | 2,340 / 1,622 / 5,388 / 10,776 h | 483 / 335 / 1,113 / 2,225 h | 130 / 90 / 300 / 599 h |
| A specific Divine pet (e.g. Divine Dire Wolf) | 53,221 / 36,890 / 122,547 / 245,093 h | 2,661 / 1,845 / 6,127 / 12,255 h | 716 / 497 / 1,650 / 3,299 h |

- **Bought eggs, gold for one specific species:** Common 390K, Uncommon 2.7M, Rare 10.4M
  (13 / 27 / 26 eggs at 30K / 100K / 400K).
- **Any** Legendary or Divine pet is the pool size faster (23x and 19x). At D20 endgame that is a
  Legendary pet in 5.7 h and a Divine pet in 38 h.
- Boss and event-boss eggs add to these rates. They are higher per kill and fewer per hour, so
  the combined rates for each play pattern are part of DR-08.
- **Reading:** a named Divine pet (Dire Wolf, White Tiger, Mammoth) takes hundreds to thousands
  of endgame hours, or a Market purchase from someone who found one. That is the jackpot class
  Austin describes. Under the old rule a Rare egg made one of 23 Legendary species in about
  3.4 h. That route is gone.
