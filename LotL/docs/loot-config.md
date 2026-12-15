# Loot configuration (2026-12-15)

> **Update, same day (S38, S42):** Austin's "Protocol 107 Completion Review" §2-4. Loot is now
> run by a named configuration (`loot::LootConfig`): **live** (`loot::LIVE`, what every world
> runs) and **candidate** (`loot::CANDIDATE`, experimental, off). Chances are in basis points;
> encounter danger, equipment tier and reward profile are three separate inputs, each
> overridable per dungeon and per boss; every Untiered item has an acquisition class; and the
> six signature uniques left the general Untiered pool, the one live change (§6). Sections 8-9
> are new; [loot-candidate-comparison.md](loot-candidate-comparison.md) compares the two
> configurations; [untiered-source-register.md](untiered-source-register.md) lists every
> Untiered item's sources.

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
| Probability | Ring table (`RINGS`, rings 1-20; the configuration's `gear_bp`/`potion_bp`, basis points), fixed odds (pouch, elixirs, Bank Expansion, Untiered), dungeon table rows, pool rolls | `loot::RINGS`, `LootConfig::ring_bp`, `item::*_ODDS`, `dungeon::Loot::per_1000`, `loot::PoolRoll` |
| Selection input | Which input picks the ring row and the gear tier: tier or encounter danger, per configuration, dungeon and boss | `loot::Select`, `LootConfig::kill_rules`, `LootRule` |
| Selection | Tier from danger, slot from loot theme, class; potion kind; pools by weight | `item::drop_for`, `potion_drop`, `loot::pick`, `Pool::draw` |
| Quantity | One of each material, bosses' stacks, a boss's second piece | `config::boss_materials`, `World::roll_loot` |
| Quality | Rarity distributions, named | `loot::Quality`, `QUALITIES` |
| Enchantment eligibility | Full, no unique, none | `loot::Enchants` |
| Character mode | One multiplier per reward category | `loot::loot_category`, `loot::mode_copies`, `Tune::mode_pct` |
| Loot bonuses | Looter's luck, Loot boost, Dungeon loot knob | `loot::chance_per_10000` (ring chances), `loot::table_per_1000` (table rows) |

**Tier and danger stay independent.** A monster's tier (its realm ring, or its dungeon's tier)
and its encounter danger (its ring, or its dungeon's danger when higher) are both passed to
`LootConfig::kill_rules`, which says which of them picks the ring row (`chances_by`) and which
picks the gear tier (`gear_tier_by`), and how the gear comes out (the reward profile). Live:
the row by tier, the gear tier by danger, as before. Materials, the potion's kind, stat elixirs,
eggs and boss materials still go by tier under every configuration.

## 2. The ring table

`loot::RINGS` has a row for every ring 1-20: ordinary gear chance, ordinary potion chance,
herb, ore and essence chances. The code no longer clamps anything to ring 10. Rings 11-20 hold
ring 10's gear and potion chances (11% and 6%), which is what the clamp gave them, so nothing
changed. Materials were already per ring and are unchanged.

Since S42 the gear and potion chances a kill uses are the configuration's, in **basis points**
(per 10,000): `LIVE` holds `RINGS` times 100. The roll is `below(r, 10000) <
chance_per_10000(bp, ...)`, which for a whole per-mille chance is the same comparison as the old
`below(r, 1000) < chance_per_1000(...)` on the same roll (both reduce to the roll's top 32 bits
against `ceil(c x 2^32 / 1000)`), so live drops are bit for bit what they were
(`loot::tests::basis_points_roll_as_before`). The bonuses are applied to the whole per mille and
to the tenths apart, each floored as before: 11.5% under 150% luck is 172 + 0 = 1720 in 10,000.

## 3. Dungeon equipment: quality and enchantments

A dungeon loot row in `content/world.json` can now say how its item comes out:

| Field on the row | Meaning |
|---|---|
| (none) | **Auto**: the next rule that says decides (the boss's `boss_loot` rule, the dungeon's rule, the row's pool, then the running configuration's profile for what the item is). Live: plain, what every row gives today. |
| `"quality": "plain"` | Plain under every configuration: Common, no enchantments |
| `"quality": "boss"` (or `ordinary`, `untiered`, `final-own`, `final-other`, `common`, or four percentages) | Rarity rolled by that distribution |
| `"least": 2` | With `quality`: start from this rarity |
| `"rarity": 3` | Fixed rarity (a fixed-quality exception) |
| `"enchants": "full"`, `"no-unique"`, `"none"` | Which enchantments the rarity's slots take. Default `full`: the game's rule for every rolled drop (uniques only on Legendary and up) |

A dungeon can set its own rule, every field optional (S38):

| Field on the dungeon | Meaning | Default |
|---|---|---|
| `"chances_by": "tier"` or `"danger"` | What picks the ring row of its monsters' gear and potion chances | the configuration's (live: tier) |
| `"gear_tier_by": "tier"` or `"danger"` | What picks the tier of the gear they drop | the configuration's (live: danger) |
| `"potions_by": "tier"` or `"danger"` | What picks the ring row of their potion chance alone (S45) | the configuration's; where no level sets it, the same row as the gear chance (`chances_by`) |
| `"gear_finish": {...}` | How its monsters' (not bosses') tiered gear comes out: a `quality` or `rarity` with `enchants`, as on a row | the configuration's (live: ordinary profile, full enchantments) |
| `"loot_finish": {...}` | How its table rows come out when a row says nothing | the configuration's profile by item |
| `"boss_loot": [{"enemy": ..., ...}]` | The same four fields for one boss of the dungeon: its own gear, and the rows it leaves | the dungeon's, then the configuration's |

Bosses' gear comes from the boss's own rule or the configuration's boss profile (a dungeon's
`gear_finish` is for its monsters that are not bosses). Every field is written back to
world.json only when set, so the shipped pack, its content hash and the protocol are unchanged.
No dungeon in the pack sets any of them; the dungeon branch's rows load and drop as today.

## 4. Pools

`"loot_pools"` in world.json: `{"id", "kind", "items": [{"item", "weight"}], ...finish}`. Kinds:
`untiered`, `region`, `dungeon`, `boss`, `event`, `exceptional`. A weight is explicit; an item is
never listed twice to weigh more.

`"pool_rolls"`: where a pool is rolled, each row on its own for every looter, per thousand before
luck: `{"pool", "enemy" | "region" | "dungeon" | "event" ("any", "world", "holiday") | "anywhere":
true, "per_1000", "bosses_only"}`. A dungeon loot row may name `"pool"` instead of `"item"`.

The general Untiered pool is the code's own (`item::ut_pool`: every Untiered item a class can
wear, less those assigned another acquisition class, §8), drawn by world event bosses and the
Abyss's last boss. The pack defines no content pools yet. A pool's `finish` defaults to auto
(the configuration's profile for what is drawn).

## 5. The one change (S26): the Untiered pool lists each item once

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

## 6. Decisions (updated 2026-12-15, Completion Review §2-4)

The five open questions of the stability review, and what the completion review decided:

1. **Ring 11-20 gear and potion chances.** Live: unchanged (11% and 6%). The candidate holds
   Austin's proposal, 11%, 11.5%, 12% ... 14.5%, 15%, 15% and potions 6%, in basis points (§9).
   Measured against live in [loot-candidate-comparison.md](loot-candidate-comparison.md); not
   approved for production.
2. **Which row a dungeon uses.** Now an input (`chances_by`), global per configuration and
   overridable per dungeon and per boss. Live: by tier, as before. Candidate: by encounter
   danger, so the four danger 11-20 dungeons use rings 11, 12, 13 and 20 instead of 10, and the
   seven event dungeons of danger 8-9 use rings 8-9 instead of 6-7.
3. **Dungeon table items' quality.** Profiles by what the item is (`RowProfiles`, §9), per
   configuration, with per-dungeon, per-boss and per-row overrides and per-item exceptions
   (`LootConfig::items`). Live: every row plain, as before. Candidate: the §3 profiles.
4. **Exclusive items.** Every Untiered item has an acquisition class (§8). The six signature
   uniques are assigned boss-exclusive and **left the general pool: the only live probability
   change** (below). Every other item stays where it is; 119 items whose class looks accidental (75 before the dungeon integration)
   are flagged with a proposed class in the register, proposals only.
5. **Region, seasonal and megarare pools.** Supported, still none defined. Megarares and
   seasonal items get their finish one by one (the candidate leaves both plain until each is
   set).

### S45 update (2026-12-15, protocol 119 loot directive)

- **Candidate potions held on the tier row.** The directive keeps the 10.5% potion chance in
  the event dungeons the candidate moved. The candidate now sets `potions_by: tier`
  (`LootConfig::potions_by`, also a dungeon and boss rule field, §3), so its gear chance follows
  danger and its potion chance stays where live has it. Exact, with the Dungeon loot knob at
  150%: five danger 9 event dungeons (Rimefather's Hall, The Broken Vow, The Everspring, The
  Last Noon, The Hollow Fields) go from 9% in the old candidate back to 10.5%, and Witchmire
  (tier 5, danger 6; not an event dungeon) from 10.5% back to 12%. Every dungeon's potion chance
  under the candidate now equals live (table in
  [loot-candidate-comparison.md](loot-candidate-comparison.md), "S45 update"); the gear chances
  of the old candidate are untouched. Live is unchanged (`potions_by` not set, `kill_bp` equals
  `ring_bp`). **For Austin:** Witchmire's restore follows from the rule; if potions should be
  held only in event dungeons, Witchmire can take `"potions_by": "danger"` in world.json (a
  content change, so not made here).
- **Boss Divine 0.758% against 0.735%: sampling noise, no RNG defect.** The S42 figure is one
  pick out of thousands of measured cells, and its "4.7 sigma over every mode" counted the same
  pieces several times. All 58 boss cells pooled give 0.7447% (z 1.67). A dedicated audit of 96
  million boss pieces through the kernel's own rolls gives 0.7358% and 0.7340% (z 0.67 and
  -0.84) and finds no correlation between rolls (details in the comparison doc,
  `kernel/tests/loot_rng.rs`).
- **The 119 flagged items reviewed one by one**: [acquisition-review.md](acquisition-review.md),
  seven batches, recommendations only, nothing applied. Decisions for Austin there: which
  batches to apply, and whether a batch's share is redistributed over the rest of the pool or
  left blank (the pool's odds fall instead).

### The live change: six uniques out of the general pool (exact)

Vial of Black Rot, Event Horizon, Realitybreaker, The Origin, Mantle of Creation and
Architect's Seal (`acquisition::ASSIGNED`) are no longer drawn by `item::drop_untiered`. Their
own boss table rows are untouched (and Event Horizon's plan recipe), so their only sources are
their bosses. How often the general pool drops anything did not change: 1 in 400 world event
boss kills, 1 in 200 in a holiday season, 1 in 1,000 for each player rewarded by the Abyss's
last boss. Shares are of all general-pool drops, the mean over the 20 playable classes as
looter (`sources::general_shares`); per-kill figures multiply them by those odds.

| Item | Share before | After | Before, per world event boss kill | Holiday | Abyss's last boss | After |
|---|---:|---:|---:|---:|---:|---|
| Architect's Seal | 1.9544% | 0 | 1 in 20,467 | 1 in 10,233 | 1 in 51,166 | never from the pool |
| Mantle of Creation | 0.6530% | 0 | 1 in 61,256 | 1 in 30,628 | 1 in 153,139 | never |
| Event Horizon | 0.6419% | 0 | 1 in 62,318 | 1 in 31,159 | 1 in 155,795 | never |
| Realitybreaker | 0.4082% | 0 | 1 in 97,980 | 1 in 48,990 | 1 in 244,949 | never |
| Vial of Black Rot | 0.0943% | 0 | 1 in 424,000 | 1 in 212,000 | 1 in 1,060,000 | never |
| The Origin | 0.0893% | 0 | 1 in 448,000 | 1 in 224,000 | 1 in 1,120,000 | never |

Together they were 3.84% of general-pool drops. Their share goes to the other 168 items in the
pool, each by its class pools' shrinkage: every one rises by a factor between 1.019 (The Liar's
Facet, 0.0926% to 0.0943%) and 1.077 (Eye of Nowhere, 0.0893% to 0.0962%). Class pools shrank by
0 to 4 items (Mage 56 to 52; Wizard, Priest, Sorcerer and Summoner 55 to 52; Knight 46 to 45).
Every item's before and after is in the register
([untiered-source-register.md](untiered-source-register.md), "General pool share") and, with
its per-kill chance at each source, in the audit package's `loot_config.json`
(`signature_uniques_out_of_general_pool`). Nothing else changed:
`loot::tests::live_is_todays_loot`, the drop calculator's kill-for-kill tests and a four-minute
residents world (the same state hashes on two seeds before and after) say so.

## 7. Tests

- `loot::tests`: ring table equals the old tables (1-10) and the clamp's values (11-20); the
  chance helper equals the old expression; weighted pick equals the old uniform pick with unit
  weights; the Untiered pool lists each item once; shipped dungeon rows are plain; pools, rolls
  and finishes survive writing and reading world.json; finishes do what they say; pool rolls
  match only their place.
- `tools/drop-calc/sim`: `exact_match_realm` (rings 1-20), `exact_match_lair_elites`,
  `exact_match_dungeons`: the calculator and the game give the same items kill for kill, under
  live and under the candidate.
- Since S38/S42: `loot::tests::basis_points_roll_as_before`, `live_is_todays_loot` (the live
  configuration is the ring table, tier and danger as before, the old profiles, plain rows),
  `drop_for_q_is_drop_for_with_the_old_profiles`, `candidate_is_the_directive`,
  `rules_override_in_order_and_round_trip`, `rule_fields_are_checked`,
  `signature_uniques_are_out_of_the_general_pool`; `kernel/tests/source_register.rs` (every
  Untiered item has a class, the six stay with their bosses, no duplicate rows, the register doc
  is current); `class_bench::candidate_changes_only_what_it_says` (the same kills give the same
  loot where the candidate changes nothing, and never less where it raises a chance) and the
  `#[ignore]` measurement `loot_live_vs_candidate`.
- Since S45: `loot::tests::candidate_potions_follow_tier_not_gear_danger` (every dungeon and
  monster kind: the candidate's potion chance equals live, its gear row is the danger);
  `kernel/tests/loot_rng.rs` (`emulation_is_the_kernel`, `boss_rolls_are_unbiased_and_independent`,
  `no_shifted_below_on_loot_paths`, and the `#[ignore]` audit `loot_rng_audit`);
  `source_register::every_flagged_item_is_reviewed_once`, `review_doc_is_current`.

## 8. Acquisition classes (S38)

`crates/shared/src/acquisition.rs`. Every Untiered item has one class:

| Class | Meaning |
|---|---|
| general | the general Untiered pool (world event bosses, the Abyss's last boss) |
| regional | a region's pool out in the realm |
| dungeon | one dungeon's monsters (table rows or a dungeon pool) |
| boss-exclusive | named bosses only (their table rows or pools) |
| event | world events (an event pool) |
| seasonal | a holiday season; fixed identity |
| megarare | exceptional drops, each set on its own |
| crafted-exclusive | only made at the Forge |
| legacy | no source today |

A class is **assigned** by intent (`acquisition::ASSIGNED`: today the six signature uniques,
boss-exclusive) or **derived** from the item's sources (`acquisition::class_of`): in the general
pool, general; else a region pool, regional; an event pool, event; an exceptional pool,
megarare; a dungeon pool or a row left by a monster that is not a boss, dungeon; rows or pools
of bosses only, boss-exclusive; a recipe only, crafted-exclusive; nothing, legacy. An item
assigned any class but general is kept out of the general pool (`item::ut_pool`), so a later
item assigned elsewhere leaves it by data, not by code. The general pool's weights are explicit
(1 each) and no item is listed twice (S26's correction holds:
`source_register::no_duplicate_entries` checks the pool and every dungeon table).

Today: general 168, boss-exclusive 6 (the six, assigned), legacy 3 (Order's End, Riftbolt Case
and The Last Barricade: pieces of retired classes' families, which still load from old saves),
every other class 0. Approved alternate paths are kept: Event Horizon's plan recipe and every
other Forge recipe of an Untiered item stay as they are.

[untiered-source-register.md](untiered-source-register.md) is generated from code and content
(`lw_kernel::sources`; rewritten by `LOTL_WRITE_REGISTER=1 cargo test --release -p lw-kernel
--test source_register`, and the test fails when it is stale, so items added later appear). It
lists all 177 definitions with id, key, name, class, and every source with its exact per-kill or
per-run chance (general pool, dungeon table rows with their live and candidate finish, pools,
recipes with how they are learnt, shop, battle pass, calendar), and flags 119 items with a
proposed class (after the danger 1-20 dungeons were integrated; 75 before): 94 general items
that also have rows of their own on bosses only (proposed boss-exclusive) and 25 with rows of
monsters that are not bosses (proposed dungeon). Proposals
only; nothing moved. The audit package carries it as `untiered_source_register.csv`, `.json`
and `.md`. Each flagged item's review (S45) is in [acquisition-review.md](acquisition-review.md).

## 9. Configurations: live and candidate (S42)

`loot::LootConfig`, in `crates/shared/src/loot.rs`. A configuration is data:

| Field | Live (`LIVE`) | Candidate (`CANDIDATE`, experimental) |
|---|---|---|
| Ordinary gear, rings 1-10 (bp) | 500 500 600 600 700 700 800 900 1000 1100 | as live |
| Ordinary gear, rings 11-20 (bp) | 1100 each | 1100 1150 1200 1250 1300 1350 1400 1450 1500 1500 |
| Potions, rings 11-20 (bp) | 600 each | 600 each |
| Ring row picked by (`chances_by`) | tier | encounter danger |
| Potion row picked by (`potions_by`, S45) | not set: the gear chance's row (tier) | tier: potions stay on today's row while the gear chance follows danger |
| Gear tier by (`gear_tier_by`) | danger | danger |
| Realm monsters' gear | ordinary profile, full enchantments | the same |
| Dungeon monsters' gear (not bosses) | ordinary profile | boss profile ("tiered dungeon equipment: Boss") |
| Bosses' gear | boss profile | the same |
| Table rows: tiered gear | plain | boss profile |
| Table rows: ordinary Untiered | plain | Untiered profile (at least Rare) |
| Table rows: set pieces | plain | set profile `Q_SET` (Rare 70%, Legendary 28.5%, Divine 1.5%) |
| Table rows: signature uniques | plain | fixed Rare, no unique enchantments (each may be set alone in `items`) |
| Table rows: megarares, seasonal | plain | plain until each is set (fixed identity) |
| Table rows: consumables, materials, plans, keys, eggs | plain | plain (their category's rule) |
| Named Untiered, set, elixir, egg, blueprint chances | as they are | **not raised**: identical to live |

The switch: a server started with `--loot-candidate` runs the candidate (`World::loot`); it is
off by default, so every world runs live. It is a server flag and not a tune knob because knobs
go on the wire and a new one would change the protocol. Tests pick either (`World::loot`), the
drop calculator has a Live / Candidate / Side by side switch, and the audit package exports both
(`loot_tables.json` `configurations`, `loot_live_vs_candidate_exact.json`).

Enchant eligibility (`loot::Enchants`: full, no-unique, none) is part of every profile, so it is
set per configuration, per dungeon, per boss, per row and per item. Quality profiles: ordinary
(Common 60%, Uncommon 26%, Rare 10.5%, Legendary 3.4%, Divine 0.07%), boss (30%, 35%, 22.75%,
11.5%, 0.74%), Untiered (Rare 60%, Legendary 36%, Divine 4%), set (Rare 70%, Legendary 28.5%,
Divine 1.5%), final-own, final-other, common.

**Decided by the implementer, for Austin to confirm:** the set profile's numbers (`Q_SET`,
provisional); signature uniques' candidate finish (fixed Rare, no unique enchantments);
megarares and seasonal items plain until set one by one; a dungeon's `gear_finish` applies to
its monsters, not its bosses; the selection input moves only the ring row's gear and potion
chances (materials, potion kind, stat elixirs, eggs and boss materials stay on tier); the
candidate's dungeon monsters take the boss profile. Increased endgame quantities are not
finalized: the comparison measures them.
