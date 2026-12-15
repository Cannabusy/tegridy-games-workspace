# Loot configuration (2026-12-15)

Austin's directive "Protocol 107 Stability Review and Next Development Authorization", §2. The
loot rules are now one explicit configuration for danger rings 1-20, in
`crates/shared/src/loot.rs`. **No probability changed except one the directive asked for** (the
Untiered pool listing 15 rings twice, §5). Everything else drops exactly as before: a world run
for four minutes on two seeds gives the same state hash, gear and minted totals before and after,
and the drop calculator's kill-for-kill match against the game passes for every realm ring 1-20,
every lair elite and every dungeon.

## 1. The steps, kept apart

| Step | What decides it | Where |
|---|---|---|
| Probability | Ring table (`RINGS`, rings 1-20), fixed odds (pouch, elixirs, Bank Expansion, Untiered), dungeon table rows, pool rolls | `loot::RINGS`, `item::*_ODDS`, `dungeon::Loot::per_1000`, `loot::PoolRoll` |
| Selection | Tier from danger, slot from loot theme, class; potion kind; pools by weight | `item::drop_for`, `potion_drop`, `loot::pick`, `Pool::draw` |
| Quantity | One of each material, bosses' stacks, a boss's second piece | `config::boss_materials`, `World::roll_loot` |
| Quality | Rarity distributions, named | `loot::Quality`, `QUALITIES` |
| Enchantment eligibility | Full, no unique, none | `loot::Enchants` |
| Character mode | One multiplier per reward category | `loot::loot_category`, `loot::mode_copies`, `Tune::mode_pct` |
| Loot bonuses | Looter's luck, Loot boost, Dungeon loot knob | `loot::chance_per_1000`, `loot::table_per_1000` |

**Tier and danger stay independent.** A monster's tier (its realm ring, or its dungeon's tier)
picks its row of the ring table. Its danger (its ring, or its dungeon's danger when higher)
picks the gear tier it drops (`item::gear_tier_for`).

## 2. The ring table

`loot::RINGS` has a row for every ring 1-20: ordinary gear chance, ordinary potion chance,
herb, ore and essence chances. The code no longer clamps anything to ring 10. Rings 11-20 hold
ring 10's gear and potion chances (11% and 6%), which is what the clamp gave them, so nothing
changed. Materials were already per ring and are unchanged.

## 3. Dungeon equipment: quality and enchantments

A dungeon loot row in `content/world.json` can now say how its item comes out:

| Field on the row | Meaning |
|---|---|
| (none) | Plain: Common, no enchantments. What every row gives today. |
| `"quality": "boss"` (or `ordinary`, `untiered`, `final-own`, `final-other`, `common`, or four percentages) | Rarity rolled by that distribution |
| `"least": 2` | With `quality`: start from this rarity |
| `"rarity": 3` | Fixed rarity (a fixed-quality exception) |
| `"enchants": "full"`, `"no-unique"`, `"none"` | Which enchantments the rarity's slots take. Default `full`: the game's rule for every rolled drop (uniques only on Legendary and up) |

A dungeon can set `"loot_finish": {...}` for all its rows; a row's own fields win. No row in the
pack uses any of this yet, so every dungeon item still drops plain.

## 4. Pools

`"loot_pools"` in world.json: `{"id", "kind", "items": [{"item", "weight"}], ...finish}`. Kinds:
`untiered`, `region`, `dungeon`, `boss`, `event`, `exceptional`. A weight is explicit; an item is
never listed twice to weigh more.

`"pool_rolls"`: where a pool is rolled, each row on its own for every looter, per thousand before
luck: `{"pool", "enemy" | "region" | "dungeon" | "event" ("any", "world", "holiday") | "anywhere":
true, "per_1000", "bosses_only"}`. A dungeon loot row may name `"pool"` instead of `"item"`.

The general Untiered pool is the code's own (`item::ut_pool`), drawn by world event bosses and
the Abyss's last boss. The pack defines no content pools yet.

## 5. The one change: the Untiered pool lists each item once

Fifteen shared rings with their own effect were listed twice in every class's Untiered pool
(once as a shared ring, once as "a set of one"), so each was drawn twice as often as any other
Untiered item. The directive asked for duplicated entries to be corrected. Each item is now
listed once, weight 1.

| | Share of all Untiered drops, before | After |
|---|---:|---:|
| Each of the 15 rings (Architect's Seal, Riftwalker, Ring of the Hunt, Echo Chamber, Ring of Equilibrium, Nullstone, Black Sun, Bloodstone, Endless Circuit, Last Breath, Broken Compass, Crown of Thorns, Ring of the Familiar, Twin Soul, Unbroken Promise) | 3.02% | 1.95% |
| Each other shared ring (example: Heart of the Mountain) | 1.51% | 1.95% |

Every Untiered item's share moved, because each class's pool shrank by 15 entries (Rogue 65 to
50). The full list is `loot_config.json` in the audit package. How often an Untiered item drops
at all (1 in 400 world event boss kills, 1 in 200 holiday, 1 in 1,000 at the Abyss) did not
change.

## 6. Decisions for Austin (nothing below is applied)

1. **Ring 11-20 gear and potion chances.** They hold ring 10's 11% and 6%. Whether they should
   rise past ring 10 is a balancing decision.
2. **Which row a dungeon uses.** The row is picked by the dungeon's tier, as before. Six event
   dungeons have danger 8-9 but tier 6-7, so they use rings 6-7's chances; the four dungeons of
   danger 11-20 (Primordial Grove, Dead Observatory, Crownless Keep, Convergence) are tier 10 and
   use ring 10's. Picking by danger instead would raise those chances.
3. **Dungeon table items' quality.** All rows drop plain. Options now available per row or per
   dungeon: the boss profile (Common 30%, Uncommon 35%, Rare 17.5%, Legendary 16.4%, Divine
   1.1%), the Untiered profile (at least Rare), or a fixed rarity.
4. **Exclusive items.** 174 of 177 Untiered items, including the six unique rewards and every
   class set piece, can also come from the general pool. Boss-exclusive pools now exist; moving
   items out of the general pool into them would change their odds and is not done.
5. **Region, seasonal and megarare pools.** Supported, none defined.

## 7. Tests

- `loot::tests`: ring table equals the old tables (1-10) and the clamp's values (11-20); the
  chance helper equals the old expression; weighted pick equals the old uniform pick with unit
  weights; the Untiered pool lists each item once; shipped dungeon rows are plain; pools, rolls
  and finishes survive writing and reading world.json; finishes do what they say; pool rolls
  match only their place.
- `tools/drop-calc/sim`: `exact_match_realm` (rings 1-20), `exact_match_lair_elites`,
  `exact_match_dungeons`: the calculator and the game give the same items kill for kill.
