> **Status (2026-12-14, stability pass part 4).** Fixed since this was written: the tooltip
> stat line (T1, `Item::describe` keeps the tier byte), kill-proc conditions in tooltips (T2),
> the device name clash (T3, now "Hex Circle"), the gameplay.md wording in T4-T9 and T11, and
> `key_for` (1c, finding 14). Everything else here is a report for Austin's decision: no drop
> rate, loot table or price was changed. Line numbers are against commit 468377b.

# P2 investigation: danger 11-20 loot, UT item sources, item descriptions

Read-only investigation of `LotL` at HEAD `468377b`. The working tree has uncommitted changes from another thread, and none of them touch loot code. Nothing in the repo was changed.

**How numbers are tagged**
- **[M]** = measured. The number was computed by running real kernel or shared code from a scratch crate at `/home/claude/p2scratch/` (outside the repo).
- **[C]** = read from code or content.

**Paths**
- All code paths are relative to the repo root.
- `item.rs` is `crates/shared/src/item.rs`.
- `world.rs` is `crates/kernel/src/world.rs`.

**Scope.** This report only describes what the code does. It makes no proposals about drop rates, prices or loot tables.

---

## Q1. Loot scaling at danger 11-20

### Summary

- **Confirmed.** `GEAR_DROP_PCT` and `POTION_DROP_PCT` have 10 entries (item.rs:2253, 2255). `roll_loot` clamps the index with `(tier).clamp(1,10)-1` (world.rs:4179), so rings 11-20 use ring 10's chances.
  - Gear: about 11% per ordinary kill [M].
  - Potions: about 6% per ordinary kill [M].
- **What still scales from 11 to 20:**
  - Gear *tier* (`gear_tier_for`).
  - Materials (`DROPS` and `boss_materials`, both with 20 entries).
  - Egg chance and egg rarity.
- **What does not scale:**
  - Gear and potion chance.
  - Rarity and enchant odds.
  - Potion contents.
  - Elixirs (flat from tier 6). The note in finding 15 that elixirs scale is wrong.
  - Gold, keys, UT items and set pieces (no ring source at all).
  - Bank Expansion.
  - Portal odds, which stop rising after each dungeon's `from_ring` threshold (11, 12 or 13).
- **`key_for` is a bug.** It omits `!overgrown()`. Levels 15-16 get an Overgrown Crypt key and levels 17-20 a Riftbloom Hollow key [M]. Using a key refuses Overgrown dungeons (world.rs:5408), so those keys are dead.
- **Finding 17 confirmed.** Every dungeon table drop is a plain Common item with no enchants, made by `def_gear` (world.rs:4253) [M]. In the same kills, ordinary boss rolls had rarity and enchants [M].

### 1a. Gear and potion chance per kill

**Code [C]:**
- item.rs:2253: `GEAR_DROP_PCT: [u32;10] = [5,5,6,6,7,7,8,9,10,11]`.
- item.rs:2255: `POTION_DROP_PCT = [9,9,8,8,8,7,7,7,6,6]`.
- world.rs:4239 and 4242 index both arrays with `ring`, set at world.rs:4179.
- world.rs:4180: dungeons multiply by `DUNGEON_LOOT` (default 150, tune.rs:173). A dungeon's `tier` is at most 10, so Convergence (danger 20) also uses index 9.

**Realm ordinary kills [M]** (100k kills per ring, Knight, real `World` via `spawn_monster` + `strike`):

| Ring | Gear % | Potion % |
|---|---|---|
| 8 | 8.88 | 6.93 |
| 9 | 10.04 | 6.08 |
| 10 | 10.96 | 5.95 |
| 11-20 | 10.75-11.18 (flat, noise only) | 5.75-6.14 (flat) |

**Lair boss kills [M]** (50k per ring, rings 8-20):
- Gear: 150% per kill.
- Potions: about 96% per kill. The other ~4% are Elixirs of Fortune.
- Both are flat across rings 10-20.

### 1b. Every category, danger 11 to 20

| Category | Scales 11→20? | Evidence |
|---|---|---|
| Gear chance | **No.** Clamped to ring 10. | world.rs:4179, 4239 [C]; flat 11% [M] |
| Potion chance | **No.** Clamped to ring 10. | world.rs:4242 [C]; flat 6% [M] |
| Gear tier | **Yes.** | `gear_tier_for` (item.rs:2225). Ordinary drops: danger 11-13 T6 25 / T7 65 / T8 10%; 14-16 T7/T8/T9; 17-19 T8/T9/T10; 20 T9 25 / T10 75 [M]. Bosses: 60% base tier / 40% one tier higher (item.rs:2319). Danger 20 bosses give T10 100% [M]. The tier cap goes from 6 (8 for bosses) to MAX_TIER above danger 10 (item.rs:2326) [C]. |
| Rarity | **No.** Same odds at every danger. | `drop_for` item.rs:2313. Ordinary drops about 60/26/10.5/3.5/0.1% C/U/R/L/D; bosses about 30/35/22.8/11.5/0.7%, identical at danger 1-20 [M] (200k samples per danger) |
| Enchant grade | **No** (through item tier only). | `max_grade` (item.rs:1199) depends on the item's tier and reaches IV at T5, so it no longer changes in rings 11-20 [C] |
| Potion contents | **No.** | `potion_drop` (item.rs:2417) is flat from tier 4 onward (the Warding tincture is added at tier 4) [C] |
| Materials | **Yes** (realm only). | `DROPS` has 20 entries (config.rs:80, used at world.rs:4145). `boss_materials` is clamped to 20 (config.rs:97-99, world.rs:4160). Essence per ordinary kill: 0.19 at ring 10, 0.30 at ring 20 [M]. Lair boss essence: 15.25 → 45.17 [M]. In dungeons `tier` is at most 10, so Convergence gives ring-10 materials [C]. |
| Elixirs | **No.** Flat 1/400 from tier 6 (`ELIXIR_ODDS` item.rs:469-470, world.rs:4188). Bosses ×10, dungeons ×1.5 [C]. | About 0.22-0.27% per ordinary kill at every ring 8-20 [M]. Finding 15's note that elixirs scale is wrong. |
| Eggs | **Yes.** | `egg_chance` = 40+30·tier per 10,000 (pet.rs:412). 2.84% at ring 8, 6.49% at ring 20 [M]. Rarity comes from `found_rarity` (pet.rs:400): x = r1000 + 60·tier + 300·boss, and x ≥ 1100 gives Divine. From ring 12 there are no Common eggs [M]. Rings 19-20 give 100% Divine eggs [M]. Lair bosses: 25% eggs, all Divine from ring 14 [M]. Dungeons use `tier` ≤ 10 [C]. |
| Gold | **No.** | Kills give no gold. Gold Pouch is flat 1/500,000 (item.rs:339, world.rs:4184) [C]; observed about 1 in 500k [M]. |
| Keys | n/a | Monsters never drop keys. Reward keys follow the player's level band, not danger (see 1c) [C]. |
| UT items | **No ring source at all.** | Only event bosses (fixed tier 6, journeys.rs:25), the Abyss (`UT_FINAL_ODDS`) and dungeon tables give them [C]. 0 UT items in 2,000,000 `drop_for` samples + 600,000 `drop_final_boss` samples, and 0 from 1.3M realm kills [M]. |
| Set pieces | Same as UT. | They are in `ut_for` (item.rs:1534-1553) and in dungeon tables [C]. |
| Bank Expansion | **No.** | 1/1,000,000 for bosses of tier ≥ 9 (item.rs:329-330, world.rs:4193) [C] |
| Dungeon portals | **Thresholds only.** | Flat per-1000 `dropped_by` rolls (world.rs:4086). `realm_elites` rolls `elite && tier >= from_ring`: Grove from 11 at 6/1000, Observatory from 12 at 5/1000, Keep from 13 at 5/1000 (world.json:331, 278, 358). Nothing rises after the threshold. Convergence has no realm source; it drops from demon-lord, sir-mordrake and tomb-king at 30/1000 [C]. |
| Lair boss kind | **No.** | world.rs:1440 uses `tier.min(10)` [C] |
| Mode multiplier | Changes category | `loot_category` (world.rs:6361) counts T7+ as M_RARE. From ring 11, most realm gear drops fall into that category [C]. |
| XP in dungeons | No (dungeons) | Dungeons use `tier` ≤ 10 (config.rs:180 `xp_per_kill`) [C] |

### 1c. `journeys.rs::World::key_for`: a bug

**Code [C]:** journeys.rs:285-289.
- Filter: `!legendary && !event && tier <= band+1`.
- Pick: `max_by_key((tier, Reverse(d)))`.
- `band` = 1+(level-1)/2, clamped to 1-10 (journey.rs:56).

**Measured [M]** (real `World`, `login_day` ×7):

| Level | Key given |
|---|---|
| 1-2 | Wolf Den |
| 3-4 | Goblin Warren |
| 5-6 | Renegade Keep |
| 7-14 | Demon Pit |
| 15-16 | **The Overgrown Crypt** (portal overgrown) |
| 17-20 | **Riftbloom Hollow** (portal overgrown) |

**Why it is a bug [C]:**
- `Dungeon::keyed()` (dungeon.rs:108-110) is `!legendary && !overgrown() && !event`. Its doc comment names the reward "key for your level". `key_for` copies the first and last conditions but drops `!overgrown()`.
- world.md:168 says of Overgrown dungeons: "No key or drop leads there".
- Using a key refuses an Overgrown kind (world.rs:5408: `!self.content.dungeon(kind).overgrown()`), so the reward cannot be used.
- Tie-break: dead-observatory, convergence, primordial-grove and crownless-keep are also tier 10. `Reverse(d)` picks the lowest index, which is riftbloom-hollow (index 9).
- `key_for` reads `tier`, not `danger`, and `band` stops at 10.
- `KEY_FOR_LEVEL` is used for BONUS rewards, pass tiers that are multiples of 5, and calendar days 7 and 21 (journeys.rs:300) [C].

### 1d. Finding 17: dungeon tables drop plain Common items

**Measured [M].** In-memory content with every loot row forced to `per_1000 = 1000`, then `open_instance` and a boss kill, in 12 dungeons:
- Every table item, UT items and plans alike, came out rarity 0 with 0 enchants.
- Ordinary boss rolls in the same kills had rarity and enchants (example: Coat of Plates T2, rarity 3, 3 enchants).

**Code [C]:**
- Table items: world.rs:4253 `own.push(item::def_gear(l.def))`. `def_gear` (item.rs:1603) builds a plain copy.
- The same UT item from `drop_untiered` is at least Rare (item.rs:2404-2412).
- Blueprint forging also gives `def_gear` (stations.rs:313).

**Verdict: confirmed.**

---

## Q2. "Exclusive" UT items in unintended pools

### Summary

- **`drop_untiered` pool.** It draws from `ut_for(class)`: the killer's class 3 times in 5, otherwise a random playable class (item.rs:2404-2412). `ut_for` adds every UT item of that class, the rings of every set the class can wear whole, and all shared rings (item.rs:1534-1553).
  - Result: **174 of 177 UT items are in the generic pool**, including all six "unique rewards" and every class-set and shared-set piece [M].
  - Only the retired Order's End, Riftbolt Case and The Last Barricade are absent [M].
- **What feeds the generic pool [C]:**
  - Every event boss, at 1/400 (`UT_EVENT_ODDS`, world.rs:4225), divided by the event's own factor.
  - The Abyss final boss, at 1/1000 per rewarded player (`UT_FINAL_ODDS`, world.rs:4201 and 4458).
- **Flags:**
  - 86 items whose docs name a specific source (the six uniques and the 80 class-set pieces) **also drop from the generic pool**.
  - 11 of those also have a table row at a dungeon other than their design source.
- **15 effect rings are counted twice** in every class's list, so each takes about 3.0% of all UT drops, against about 1.5% for other shared rings [M].
  - Architect's Seal is one of the 15: it is 3.01% of all UT drops [M]. It is the single most common UT item.
- **Other sources [C]:**
  - The shop sells no UT (town.rs:177).
  - Pass, calendar and mission rewards contain no gear (89 rows checked) [M].
  - Admin `AD_ITEM` (game.rs:1475), `AD_GIVE` and the admin free shop can give anything and mark the receiver a tester.
  - 17 blueprints craft plain copies.

### 2a. The six unique rewards

**What the docs say [C]:**
- integration-review-3:43-60 and consolidated-requirements.md:54 call them "Unique rewards".
- content-design:553 lists the Convergence boss drops: Seal, Realitybreaker, Origin, Mantle.
- gameplay.md:1459-1463 lists one source dungeon each.
- consolidated-requirements.md:58 approves "exclusive recipes". Event Horizon is the plan-only recipe; the docs say the *recipe* is exclusive, not the item itself.

| Item | Intended source (docs) | Actual sources (code) | Share of UT drops [M] | Verdict |
|---|---|---|---|---|
| Vial of Black Rot | Quarantine Sector boss, 6/1000 (gameplay.md:1459) | Quarantine boss table 6/1000; generic pool | 0.074% | **Also in generic pool** |
| Event Horizon | Dead Observatory boss 5/1000; plan-only recipe (blueprint 8) | Observatory table; blueprint 8; generic pool | 0.50% | **Also in generic pool.** "Exclusive recipe" holds for the recipe, but the item does not depend on it. |
| Realitybreaker | Convergence boss (content-design:553) | Convergence table 6/1000; generic pool | 0.31% | **Also in generic pool** |
| The Origin | Convergence boss | Convergence table 6/1000; generic pool | 0.072% | **Also in generic pool** |
| Mantle of Creation | Convergence boss | Convergence table 6/1000; generic pool | 0.51% | **Also in generic pool** |
| Architect's Seal | Convergence boss | Convergence table 6/1000; generic pool, **counted twice** (shared ring + `effect-*` one-piece set) | 3.01% | **Also in generic pool, at double weight** |

**Architect's Seal per-looter odds (derived from [C] odds × [M] share):**
- Ordinary event boss: about 1 in 13,300.
- Holiday event boss: about 1 in 6,650.
- Abyss final boss: about 1 in 33,200 per rewarded player.
- For comparison, the Convergence table gives 6/1000.

**Budget mismatch [C].** gameplay.md:879 says UT items in no class set come from "event bosses and the Abyss" and are budgeted as danger 16. Vial of Black Rot is budgeted at danger 4 (gameplay.md:1459) yet sits in the same generic pool.

### 2b. Class-set pieces

**What the docs say [C]:**
- content-design gives one "Source:" dungeon per set (lines 34-337).
- gameplay.md:727 and 1449-1450 already say "set pieces also still drop from the old Untiered rolls". This is known and documented as not built yet.
- Most design sources do not exist in `world.json`. Missing: Reflection, Cathedral of Ash, Cinderworks, Nameless Crypt, Broken Hour, Witchmire, Crimson Monastery, Hamlet, Hollow Prison, Grimhollow, Deadman's Crossing, Blacksite, Bunker 17. For sets whose design dungeons are all missing, the generic pool and event tables are the only live sources.

**Table rows at a dungeon other than the design source [C]:**

| Item (set) | Design source | Table row |
|---|---|---|
| Warlord's Helm, Signet of Conquest (Iron Legion) | Cinderworks | Dread Court boss 5 and 6 |
| Shroud of Mourning (Pale Shepherd) | Nameless Crypt | Rimefather's Hall boss 5 |
| Yesterday, Tomorrow (Timekeeper) | Broken Hour | Rimefather's Hall mini 6, boss 6 |
| Unbroken Wall (Eternal Bastion) | Cinderworks / Keep | Prime Foundry boss 4 |
| Eternal Plate (Eternal Bastion) | Cinderworks / Keep | Rimefather's Hall boss 5 |
| Sacred Flame, Ashen Plate (Ashen Crusade) | Cathedral of Ash | Broken Vow boss 5 |
| Dustwalker Coat (Last Lawman) | Deadman's Crossing | Last Noon boss 5 |
| Command Insignia (Black Division) | Blacksite / Bunker 17 | Prime Foundry mini 8 |

These are event dungeons. lore-and-progression-plan.md:104 and main-chat-work-log.md:587 describe event-dungeon drops, and no doc claims those items are exclusive. So these rows conflict only with the "Source:" lines.

### 2c. Generic pool shape [M]

2M `drop_untiered` samples:

| Slot | Share | Docs (gameplay.md:915-916) |
|---|---|---|
| Weapon | 10.3% | 35 |
| Ability | 3.3% | 20 |
| Armour | 30.6% | 30 |
| Ring | 55.8% | 15 |

- The code has no slot weights; the shares come from how many items of each slot are in the class lists [C].
- Rarity: Rare 60%, Legendary 36.1%, Divine 4.0% [M]. Minimum is Rare (least=2) [C].
- Pool size per class: 61-71 entries, 46-56 distinct items [M].

**The 15 rings counted twice [M]:** Endless Circuit, Bloodstone, Last Breath, Broken Compass, Crown of Thorns, Riftwalker, Ring of the Familiar, Twin Soul, Ring of the Hunt, Nullstone, Black Sun, Echo Chamber, Unbroken Promise, Ring of Equilibrium, Architect's Seal.

Cause [C]: item.rs:1549 adds the rings of every set that is wholly wearable (an `effect-*` one-piece set counts as wearable), and item.rs:1552 adds every shared ring again.

### 2d. Full per-item source table (177 UT items)

**Column notes:**
- "Dungeon rows" come from `world.json` `dungeons[].loot` [C]. "boss" means the dungeon boss, "mini" means another `from` monster, and the number is per_1000.
- "plan N" is a blueprint row [C]. "plan only" means 0 kills required.
- Pool share is the share of all generic UT drops, from 4M samples [M].
- "Intended source" is the content-design "Source:" line for set pieces, or gameplay.md:1459-1463 / content-design:553 for the uniques. Shared sets name no source.
- The dev catalogue (`client/src/catalogue.rs`) lists only event bosses and the Abyss as UT sources. It omits dungeon tables and blueprints, and is not player-facing.

| Item | Set | Intended source (docs) | Dungeon rows (per 1000) / blueprint | Generic pool share per UT drop (measured) | Verdict |
|---|---|---|---|---|---|
| Crownbreaker | - | - | Titan boss 4 | 0.32% | event/table source, no exclusivity claimed in docs |
| Worldsplitter | - | - | Titan boss 4 | 0.16% | event/table source, no exclusivity claimed in docs |
| Shattered Sky | - | - | Noon boss 5 / plan 17, 10 kills | 0.16% | event/table source, no exclusivity claimed in docs |
| Paradox | - | - | - | 0.08% | generic pool only |
| Riftreaver | - | - | - | 0.32% | generic pool only |
| Voidstring | - | - | - | 0.24% | generic pool only |
| Order's End | - | - | - | no (retired) | retired: no source in code |
| Heart of the Incursion | - | - | - | 0.08% | generic pool only |
| Disc of Ra | - | - | Noon boss 6 | 0.08% | event/table source, no exclusivity claimed in docs |
| Singularity | - | - | - | 0.08% | generic pool only |
| Quiver of Falling Stars | - | - | Noon mini 6 | 0.08% | event/table source, no exclusivity claimed in docs |
| Hand of Fate | - | - | - | 0.08% | generic pool only |
| Budas Blessing | - | - | - | 0.15% | generic pool only |
| Riftbolt Case | - | - | - | no (retired) | retired: no source in code |
| The Last Barricade | - | - | - | no (retired) | retired: no source in code |
| Riftforged Plate | - | - | Titan boss 5 | 0.39% | event/table source, no exclusivity claimed in docs |
| Wanderer's Shroud | - | - | - | 0.60% | generic pool only |
| Staff of the Shattered Veil | - | - | - | 0.51% | generic pool only |
| Thousand Cuts | - | - | - | 0.23% | generic pool only |
| Riftfang | - | - | - | 0.29% | generic pool only |
| The Living Tome | - | - | - | 0.07% | generic pool only |
| Star of the Rift | - | - | - | 0.08% | generic pool only |
| Lyre of Legends | - | - | - | 0.08% | generic pool only |
| Mantle of Nobody | - | - | - | 0.08% | generic pool only |
| Wand of the Last Word | - | - | - | 0.50% | generic pool only |
| Book of Unwritten Names | - | - | - | 0.07% | generic pool only |
| Crown of the Unbowed | - | - | Dread boss 4 / plan 12, 10 kills | 0.08% | event/table source, no exclusivity claimed in docs |
| Widow's Tear | - | - | - | 0.07% | generic pool only |
| Eye of Nowhere | - | - | - | 0.07% | generic pool only |
| The Liar's Facet | - | - | - | 0.07% | generic pool only |
| Skybreaker | - | - | Noon boss 5 | 0.07% | event/table source, no exclusivity claimed in docs |
| The Shepherd's Bell | - | - | - | 0.07% | generic pool only |
| Sheath of the Empty Hand | - | - | - | 0.08% | generic pool only |
| Heart of the Elder Oak | - | - | Ever boss 6 / plan 16, 10 kills | 0.07% | event/table source, no exclusivity claimed in docs |
| Mantle of the First Mage | - | - | - | 0.51% | generic pool only |
| Silence | The Unseen | Reflection (18) | - | 0.29% | also in generic UT pool |
| Veil of Nothing | The Unseen | Reflection (18) | - | 0.08% | also in generic UT pool |
| Shadowstitched Vest | The Unseen | Reflection (18) | - | 0.61% | also in generic UT pool |
| The Missing Finger | The Unseen | Reflection (18) | - | 0.08% | also in generic UT pool |
| Dead Star | The Last Astronomer | Dead Observatory (12) | Obs boss 5 / plan 4, 10 kills | 0.50% | also in generic UT pool |
| Celestial Collapse | The Last Astronomer | Dead Observatory (12) | Obs boss 5 | 0.07% | also in generic UT pool |
| Robes of the Observatory | The Last Astronomer | Dead Observatory (12) | Obs boss 5 / plan 5, 10 kills | 0.51% | also in generic UT pool |
| Orbit of Eternity | The Last Astronomer | Dead Observatory (12) | Obs mini 8 / plan 6, 15 kills | 0.07% | also in generic UT pool |
| Benediction | The Forgotten Saint | Cathedral of Ash (10) | - | 0.50% | also in generic UT pool |
| Testament of Grace | The Forgotten Saint | Cathedral of Ash (10) | - | 0.07% | also in generic UT pool |
| Saint's Vestments | The Forgotten Saint | Cathedral of Ash (10) | - | 0.51% | also in generic UT pool |
| Halo of Mercy | The Forgotten Saint | Cathedral of Ash (10) | - | 0.07% | also in generic UT pool |
| Legionbreaker | The Iron Legion | Cinderworks (5) | - | 0.32% | also in generic UT pool |
| Warlord's Helm | The Iron Legion | Cinderworks (5) | Dread boss 5 | 0.08% | also in generic UT pool; also a table row at a non-design dungeon: Dread |
| Legionnaire Plate | The Iron Legion | Cinderworks (5) | - | 0.40% | also in generic UT pool |
| Signet of Conquest | The Iron Legion | Cinderworks (5) | Dread boss 6 | 0.08% | also in generic UT pool; also a table row at a non-design dungeon: Dread |
| Patient Zero | The Black Plague | Quarantine (4) | Quar boss 6 / plan 1, 10 kills | 0.29% | also in generic UT pool |
| Final Infection | The Black Plague | Quarantine (4) | Quar boss 6 | 0.07% | also in generic UT pool |
| Containment Suit | The Black Plague | Quarantine (4) | Quar boss 6 / plan 2, 10 kills | 0.61% | also in generic UT pool |
| Carrier's Seal | The Black Plague | Quarantine (4) | Quar mini 8 / plan 3, 15 kills | 0.07% | also in generic UT pool |
| Shepherd's Crook | The Pale Shepherd | Nameless Crypt (3) | - | 0.50% | also in generic UT pool |
| Skull of the Nameless | The Pale Shepherd | Nameless Crypt (3) | - | 0.15% | also in generic UT pool |
| Shroud of Mourning | The Pale Shepherd | Nameless Crypt (3) | Rime boss 5 | 0.51% | also in generic UT pool; also a table row at a non-design dungeon: Rime |
| Soulkeeper's Band | The Pale Shepherd | Nameless Crypt (3) | - | 0.07% | also in generic UT pool |
| Yesterday | The Timekeeper | Broken Hour (16) | Rime mini 6 / plan 14, 10 kills | 0.50% | also in generic UT pool; also a table row at a non-design dungeon: Rime |
| The Final Second | The Timekeeper | Broken Hour (16) | - | 0.07% | also in generic UT pool |
| Chronomancer's Mantle | The Timekeeper | Broken Hour (16) | - | 0.51% | also in generic UT pool |
| Tomorrow | The Timekeeper | Broken Hour (16) | Rime boss 6 | 0.07% | also in generic UT pool; also a table row at a non-design dungeon: Rime |
| Witching Hour | The Hollow Coven | Witchmire (6) | - | 0.30% | also in generic UT pool |
| False Idol | The Hollow Coven | Witchmire (6) | - | 0.07% | also in generic UT pool |
| Coven Mother's Robe | The Hollow Coven | Witchmire (6) | - | 0.60% | also in generic UT pool |
| Binding Circle | The Hollow Coven | Witchmire (6) | - | 0.07% | also in generic UT pool |
| Thunderstrike | The Living Storm | Dead Observatory (12) | Obs boss 5 | 0.50% | also in generic UT pool |
| Eye of the Tempest | The Living Storm | Dead Observatory (12) | Obs boss 5 | 0.07% | also in generic UT pool |
| Stormcaller's Mantle | The Living Storm | Dead Observatory (12) | Obs boss 5 | 0.51% | also in generic UT pool |
| Charged Halo | The Living Storm | Dead Observatory (12) | Obs mini 8 | 0.07% | also in generic UT pool |
| Moonless Blade | The Silent Moon | Crimson Monastery (8) | - | 0.23% | also in generic UT pool |
| Falling Star | The Silent Moon | Crimson Monastery (8) | - | 0.07% | also in generic UT pool |
| Nightwalker Garb | The Silent Moon | Crimson Monastery (8) | - | 0.60% | also in generic UT pool |
| Eclipse Band | The Silent Moon | Crimson Monastery (8) | - | 0.07% | also in generic UT pool |
| Final Verse | The Last Ballad | Hamlet (1) / Crownless Keep (13) | Keep boss 3 | 0.16% | also in generic UT pool |
| Instrument of Echoes | The Last Ballad | Hamlet (1) / Crownless Keep (13) | Keep boss 3 | 0.08% | also in generic UT pool |
| Wandering Maestro's Coat | The Last Ballad | Hamlet (1) / Crownless Keep (13) | Keep boss 3 | 0.51% | also in generic UT pool |
| Ring of Harmony | The Last Ballad | Hamlet (1) / Crownless Keep (13) | Keep boss 3 | 0.08% | also in generic UT pool |
| Covenant | The Otherworldly Pact | Hollow Prison (17) | - | 0.50% | also in generic UT pool |
| Mace of the Gatekeeper | The Otherworldly Pact | Hollow Prison (17) | - | 0.07% | also in generic UT pool |
| Pactbound Robes | The Otherworldly Pact | Hollow Prison (17) | - | 0.51% | also in generic UT pool |
| Otherworld Seal | The Otherworldly Pact | Hollow Prison (17) | - | 0.07% | also in generic UT pool |
| Dishonor | The Exiled Shogun | Crimson Monastery (8) | - | 0.23% | also in generic UT pool |
| Empty Sheath | The Exiled Shogun | Crimson Monastery (8) | - | 0.08% | also in generic UT pool |
| Exile's Armor | The Exiled Shogun | Crimson Monastery (8) | - | 0.39% | also in generic UT pool |
| Broken Crest | The Exiled Shogun | Crimson Monastery (8) | - | 0.08% | also in generic UT pool |
| Ancient Root | The First Wild | Primordial Grove (11) | Grove boss 6 | 0.50% | also in generic UT pool |
| Heart of the Wild | The First Wild | Primordial Grove (11) | Grove boss 6 / plan 9, 10 kills | 0.07% | also in generic UT pool |
| Primordial Hide | The First Wild | Primordial Grove (11) | Grove boss 6 | 0.61% | also in generic UT pool |
| Circle of Life | The First Wild | Primordial Grove (11) | Grove boss 6 | 0.07% | also in generic UT pool |
| Huntsman's Oath | The Last Hunt | Grove (11) / Grimhollow (2) | Grove mini 5 | 0.15% | also in generic UT pool |
| Endless Quiver | The Last Hunt | Grove (11) / Grimhollow (2) | - | 0.08% | also in generic UT pool |
| Stalker's Hide | The Last Hunt | Grove (11) / Grimhollow (2) | - | 0.61% | also in generic UT pool |
| Hunter's Mark | The Last Hunt | Grove (11) / Grimhollow (2) | Grove mini 8 | 0.08% | also in generic UT pool |
| Oathkeeper | The Eternal Bastion | Cinderworks (5) / Keep (13) | plan 15, 10 kills | 0.32% | also in generic UT pool |
| Unbroken Wall | The Eternal Bastion | Cinderworks (5) / Keep (13) | Foundry boss 4 / plan 13, 10 kills | 0.08% | also in generic UT pool; also a table row at a non-design dungeon: Foundry |
| Eternal Plate | The Eternal Bastion | Cinderworks (5) / Keep (13) | Rime boss 5 | 0.39% | also in generic UT pool; also a table row at a non-design dungeon: Rime |
| Guardian's Signet | The Eternal Bastion | Cinderworks (5) / Keep (13) | - | 0.08% | also in generic UT pool |
| Sacred Flame | The Ashen Crusade | Cathedral of Ash (10) | Vow boss 5 | 0.32% | also in generic UT pool; also a table row at a non-design dungeon: Vow |
| Seal of Redemption | The Ashen Crusade | Cathedral of Ash (10) | - | 0.08% | also in generic UT pool |
| Ashen Plate | The Ashen Crusade | Cathedral of Ash (10) | Vow boss 5 | 0.39% | also in generic UT pool; also a table row at a non-design dungeon: Vow |
| Ring of Faith | The Ashen Crusade | Cathedral of Ash (10) | - | 0.08% | also in generic UT pool |
| Kingsbane | The Fallen King | Crownless Keep (13) | Keep boss 6 / plan 10, 10 kills | 0.31% | also in generic UT pool |
| Heart of the Fallen | The Fallen King | Crownless Keep (13) | Keep boss 6 | 0.15% | also in generic UT pool |
| Usurper's Plate | The Fallen King | Crownless Keep (13) | Keep boss 6 | 0.39% | also in generic UT pool |
| Crownless Signet | The Fallen King | Crownless Keep (13) | Keep mini 8 | 0.08% | also in generic UT pool |
| Frontier Justice | The Last Lawman | Deadman's Crossing (14) | - | 0.08% | also in generic UT pool |
| Badge of the Marshal | The Last Lawman | Deadman's Crossing (14) | - | 0.08% | also in generic UT pool |
| Dustwalker Coat | The Last Lawman | Deadman's Crossing (14) | Noon boss 5 | 0.61% | also in generic UT pool; also a table row at a non-design dungeon: Noon |
| Outlaw's End | The Last Lawman | Deadman's Crossing (14) | - | 0.08% | also in generic UT pool |
| Final Directive | The Black Division | Blacksite (15) / Bunker 17 (7) | - | 0.16% | also in generic UT pool |
| Project Overkill | The Black Division | Blacksite (15) / Bunker 17 (7) | - | 0.08% | also in generic UT pool |
| Black Division Carrier | The Black Division | Blacksite (15) / Bunker 17 (7) | - | 0.61% | also in generic UT pool |
| Command Insignia | The Black Division | Blacksite (15) / Bunker 17 (7) | Foundry mini 8 | 0.08% | also in generic UT pool; also a table row at a non-design dungeon: Foundry |
| Heart of the Mountain | Iron Vanguard | (shared set: no source named) | Titan boss 6; Foundry boss 4 | 1.51% | event/table source, no exclusivity claimed in docs |
| Band of the Berserker | - | - | Titan mini 8 | 1.52% | event/table source, no exclusivity claimed in docs |
| Glass Halo | - | - | Rime boss 6 | 1.51% | event/table source, no exclusivity claimed in docs |
| Endless Circuit | Astral Conductor | (shared set: no source named) | Obs boss 3 | 3.01% | event/table source, no exclusivity claimed in docs |
| Ring of the Wanderer | Prospector | (shared set: no source named) | - | 1.50% | generic pool only |
| Bloodstone | Bloodbound | (shared set: no source named) | Dread mini 8 | 3.03% | event/table source, no exclusivity claimed in docs |
| Soulstone | - | - | - | 1.52% | generic pool only |
| Last Breath | Survivor | (shared set: no source named) | Quar boss 3 | 3.03% | event/table source, no exclusivity claimed in docs |
| Broken Compass | - | - | - | 3.02% | generic pool only |
| Crown of Thorns | - | - | Vow boss 6 | 3.02% | event/table source, no exclusivity claimed in docs |
| Riftwalker | Riftwalker | (shared set: no source named) | Conv boss 8 / plan 7, 5 kills | 3.03% | event/table source, no exclusivity claimed in docs |
| Ring of the Colossus | - | - | Titan boss 6 / plan 11, 10 kills | 1.51% | event/table source, no exclusivity claimed in docs |
| Ring of the Familiar | Soulbound | (shared set: no source named) | - | 3.02% | generic pool only |
| Twin Soul | - | - | Vow mini 6 | 3.02% | event/table source, no exclusivity claimed in docs |
| Ring of the Hunt | Wild Hunt | (shared set: no source named) | Ever mini 6 | 3.02% | event/table source, no exclusivity claimed in docs |
| Nullstone | Nullguard | (shared set: no source named) | Conv boss 8 | 3.02% | event/table source, no exclusivity claimed in docs |
| Black Sun | Revenant | (shared set: no source named) | Conv boss 8 | 3.00% | event/table source, no exclusivity claimed in docs |
| Echo Chamber | Mechanist | (shared set: no source named) | Conv mini 8 | 3.03% | event/table source, no exclusivity claimed in docs |
| Unbroken Promise | - | - | Vow boss 6 | 3.02% | event/table source, no exclusivity claimed in docs |
| Ring of Equilibrium | Alchemist | (shared set: no source named) | - | 3.02% | generic pool only |
| Riftwalker Vestment | Riftwalker | (shared set: no source named) | Conv boss 8 | 0.51% | event/table source, no exclusivity claimed in docs |
| Riftwalker Plate | Riftwalker | (shared set: no source named) | Conv boss 8 | 0.39% | event/table source, no exclusivity claimed in docs |
| Riftwalker Garb | Riftwalker | (shared set: no source named) | Conv boss 8 | 0.60% | event/table source, no exclusivity claimed in docs |
| Bloodbound Vestment | Bloodbound | (shared set: no source named) | Dread boss 5 | 0.52% | event/table source, no exclusivity claimed in docs |
| Bloodbound Plate | Bloodbound | (shared set: no source named) | Dread boss 5 | 0.40% | event/table source, no exclusivity claimed in docs |
| Bloodbound Garb | Bloodbound | (shared set: no source named) | Dread boss 5 | 0.61% | event/table source, no exclusivity claimed in docs |
| Prospector Vestment | Prospector | (shared set: no source named) | - | 0.51% | generic pool only |
| Prospector Plate | Prospector | (shared set: no source named) | - | 0.40% | generic pool only |
| Prospector Garb | Prospector | (shared set: no source named) | - | 0.61% | generic pool only |
| Survivor Vestment | Survivor | (shared set: no source named) | - | 0.51% | generic pool only |
| Survivor Plate | Survivor | (shared set: no source named) | - | 0.40% | generic pool only |
| Survivor Garb | Survivor | (shared set: no source named) | Quar boss 3 | 0.61% | event/table source, no exclusivity claimed in docs |
| Nullguard Vestment | Nullguard | (shared set: no source named) | - | 0.51% | generic pool only |
| Nullguard Plate | Nullguard | (shared set: no source named) | - | 0.39% | generic pool only |
| Nullguard Garb | Nullguard | (shared set: no source named) | - | 0.61% | generic pool only |
| Astral Conductor Vestment | Astral Conductor | (shared set: no source named) | Obs boss 3 | 0.51% | event/table source, no exclusivity claimed in docs |
| Astral Conductor Plate | Astral Conductor | (shared set: no source named) | - | 0.40% | generic pool only |
| Astral Conductor Garb | Astral Conductor | (shared set: no source named) | - | 0.60% | generic pool only |
| Iron Vanguard Vestment | Iron Vanguard | (shared set: no source named) | - | 0.51% | generic pool only |
| Iron Vanguard Plate | Iron Vanguard | (shared set: no source named) | - | 0.39% | generic pool only |
| Iron Vanguard Garb | Iron Vanguard | (shared set: no source named) | - | 0.61% | generic pool only |
| Wild Hunt Vestment | Wild Hunt | (shared set: no source named) | Ever boss 5 | 0.51% | event/table source, no exclusivity claimed in docs |
| Wild Hunt Plate | Wild Hunt | (shared set: no source named) | Ever boss 5 | 0.39% | event/table source, no exclusivity claimed in docs |
| Wild Hunt Garb | Wild Hunt | (shared set: no source named) | Ever boss 5 | 0.60% | event/table source, no exclusivity claimed in docs |
| Soulbound Vestment | Soulbound | (shared set: no source named) | - | 0.51% | generic pool only |
| Soulbound Plate | Soulbound | (shared set: no source named) | - | 0.40% | generic pool only |
| Soulbound Garb | Soulbound | (shared set: no source named) | - | 0.60% | generic pool only |
| Revenant Vestment | Revenant | (shared set: no source named) | - | 0.51% | generic pool only |
| Revenant Plate | Revenant | (shared set: no source named) | - | 0.39% | generic pool only |
| Revenant Garb | Revenant | (shared set: no source named) | - | 0.61% | generic pool only |
| Mechanist Vestment | Mechanist | (shared set: no source named) | Foundry boss 5 | 0.51% | event/table source, no exclusivity claimed in docs |
| Mechanist Plate | Mechanist | (shared set: no source named) | Foundry boss 5 | 0.40% | event/table source, no exclusivity claimed in docs |
| Mechanist Garb | Mechanist | (shared set: no source named) | Foundry boss 5 | 0.60% | event/table source, no exclusivity claimed in docs |
| Alchemist Vestment | Alchemist | (shared set: no source named) | - | 0.51% | generic pool only |
| Alchemist Plate | Alchemist | (shared set: no source named) | - | 0.39% | generic pool only |
| Alchemist Garb | Alchemist | (shared set: no source named) | - | 0.61% | generic pool only |
| Vial of Black Rot | - | Quarantine boss (Patient Zero) | Quar boss 6 | 0.07% | also in generic UT pool |
| Event Horizon | - | Dead Observatory boss; plan-only recipe | Obs boss 5 / plan 8, plan only | 0.50% | also in generic UT pool |
| Realitybreaker | - | Convergence boss (Architect) | Conv boss 6 | 0.31% | also in generic UT pool |
| The Origin | - | Convergence boss (Architect) | Conv boss 6 | 0.07% | also in generic UT pool |
| Mantle of Creation | - | Convergence boss (Architect) | Conv boss 6 | 0.51% | also in generic UT pool |
| Architect's Seal | - | Convergence boss (Architect) | Conv boss 6 | 3.01% | also in generic UT pool |

---

## Q3. Item descriptions vs mechanics

### Summary

- **Biggest text bug:** the tooltip stat line shows the wrong stats on **45 of the 101 UT armour/ring items** that carry stats [M]. `Item::describe` rebuilds the item without its `ext` byte (item.rs:2017: `let plain = Item { mods: Mods::default(), ..*self };` builds from `Gear` only), so every UT ring, robe or leather shows the stats of the *first* UT item with the same id.
  - Every UT ring on `UT_RING_ID` shows "+8 SPD +6 DEX" (The Missing Finger).
  - Every UT ring on `UT_RING_ID_2` shows "+180 HP +8 DEF" (Heart of the Mountain).
  - Robes show "+40 MP +9 DEF +8 WIS". Leathers show "+14 DEF +8 DEX".
  - The real stats come from `bonus()` (item.rs:1962), which keeps `ext`. The other 56 items match only because they are the first item of their id or happen to share its numbers.
  - The tooltip prints this line at ui.rs:1693.
- **Kill-proc conditions are not shown.** `Threshold::lines` (set.rs:83) prints "Every {n} kill" and ignores the proc's `status`. Black Sun, Widow's Tear and the Black Plague 4-piece really fire only on Cursed or Poisoned kills.
- **Name clash.** The device `set-hex-circle` is named "Binding Circle" (world.json:835), the same name as the Hollow Coven ring. So the tooltip reads "Every ability: Binding Circle" or "Every kill: Binding Circle".
- **Docs number and wording errors in gameplay.md:** spread degrees, the UT damage %, slot weights, set stat counts, and "repeats as an echo" (see the 3a table).
- **The six approved unique identities** (integration-review-3:43-60, consolidated-requirements.md:54) **are not implemented as described.** Each of the six has a simpler generic proc or stat. This is a design difference for the owner to decide, not a text error.

### 3a. Text errors (fix the words)

| # | Where | Text says | Code/content does | Evidence |
|---|---|---|---|---|
| T1 | Tooltip stat line, every UT ring/robe/leather (45 items wrong) [M] | e.g. Architect's Seal "+180 HP +8 DEF"; Mantle of Creation "+40 MP +9 DEF +8 WIS" | Real: Seal HP 120 ATT 7; Mantle MP 50 DEF 11 WIS 10 | item.rs:2017 drops `ext`; `design()` (item.rs:1920) and `bonus()` (item.rs:1962) keep it; printed at ui.rs:1693. Full list below. |
| T2 | Tooltip, kill procs with a status condition | Black Sun "Every kill: Binding Circle"; Widow's Tear and Black Plague 4pc "Every kill: Contamination" | Fire only when the dying enemy is Cursed (Black Sun) or Poisoned (Widow's Tear, Black Plague 4pc) | set.rs:83 ignores `status`; world.json rows effect-black-sun, effect-widow-s-tear, the-black-plague [C] |
| T3 | Device name | "Binding Circle" (device `set-hex-circle`) | Same name as the Hollow Coven ring "Binding Circle". The docs call it a cursing burst / hex circle. It bursts 150 ticks (5 s) after being placed (fuse), with 12 spell-sparks that inflict cursed. The tooltip does not show the delay. | world.json:835 [C] |
| T4 | gameplay.md:1460 | Event Horizon bolts "leave 18 degrees apart" | `spread_deg` 36; `class.rs` defines spread as the angle between neighbouring shots, so there are 36° between the 2 shots | content/items.json Event Horizon pattern [C] |
| T5 | gameplay.md:1462 | The Origin: "Every second cast repeats as an echo (60%)" | Spawns the `set-echo` device: a burst of 12 spell-sparks at 60% after 1 s (30 ticks). It does not repeat the cast. Tooltip: "Every 2nd ability: Echo". | world.json:826, 945 [C] |
| T6 | gameplay.md:611 | UT damage "+385%" | Power is 8-10, so the tooltip shows +280% / +315% / +350% (e.g. Event Horizon +280%, Realitybreaker +350%) | [M] tooltip output |
| T7 | gameplay.md:915-916 | UT slot weights "weapon 35, armour 30, ability 20, ring 15" | No slot weights in code. Measured 10.3 / 30.6 / 3.3 / 55.8% (weapon/armour/ability/ring) | item.rs:2404-2412 [C]; [M] 2M samples |
| T8 | gameplay.md:711 | Every class set: "2 pieces two stats, 3 pieces two more" | Black Plague 3pc (ATT, SPD, HP), Timekeeper 2pc (WIS, SPD, HP) and Hollow Coven 2pc (MP, WIS, HP) each give three stats | world.json:876, 878, Hollow Coven row [C] |
| T9 | gameplay.md:785 vs 839 | 785: "Players cannot yet read an effect"; 839: tooltips say what an item does | `effect_lines` is shown (ui.rs:1696), so line 785 is out of date | [C] |
| T10 | Item name | Docs: "Buda's Blessing" (gameplay.md:827) | items.json:165 name "Budas Blessing" | [C] |
| T11 | gameplay.md:716 | Hollow Coven fires "when the decoy's time is up" | The proc fires on every ability use (`on: ability, every 1`). The only delay is the device's 150-tick fuse, not decoy expiry. Mostly a precision issue in the text. | Hollow Coven 4pc row [C] |
| T12 | Tooltip, Ring of Equilibrium (`equalize`) | `fx_text`: "Raises your lowest stat" | Matches (it raises the lowest stat; it does not convert). Listed only because the design identity differs (3c) | set.rs `fx_text` [C] |
| T13 | Dev catalogue (not player-facing) | UT sources: event bosses + Abyss only. "Not dropped yet (needs danger 11-20)" | Omits dungeon tables and blueprints. Its danger loop checks 1-10 only | client/src/catalogue.rs `gear_sources` [C] |

**T1 full list: tooltip line vs real stats [M]**

| Item | Tooltip shows | Real (`bonus()`) |
|---|---|---|
| Shadowstitched Vest | +14 DEF  +8 DEX | DEF17 DEX10 |
| Orbit of Eternity | +8 SPD  +6 DEX | MP120 ATT6 |
| Halo of Mercy | +8 SPD  +6 DEX | HP120 WIS8 |
| Signet of Conquest | +8 SPD  +6 DEX | HP140 ATT7 |
| Carrier's Seal | +8 SPD  +6 DEX | MP80 DEX8 |
| Soulkeeper's Band | +8 SPD  +6 DEX | MP120 WIS7 |
| Chronomancer's Mantle | +40 MP  +9 DEF  +8 WIS | MP45 DEF10 WIS9 |
| Tomorrow | +8 SPD  +6 DEX | SPD5 WIS8 |
| Binding Circle | +8 SPD  +6 DEX | MP140 WIS6 |
| Charged Halo | +8 SPD  +6 DEX | ATT6 DEX7 |
| Eclipse Band | +8 SPD  +6 DEX | ATT7 SPD7 |
| Ring of Harmony | +8 SPD  +6 DEX | VIT7 WIS7 |
| Pactbound Robes | +40 MP  +9 DEF  +8 WIS | MP50 DEF11 WIS10 |
| Otherworld Seal | +8 SPD  +6 DEX | MP160 WIS5 |
| Broken Crest | +8 SPD  +6 DEX | ATT8 SPD5 |
| Circle of Life | +8 SPD  +6 DEX | HP140 VIT8 |
| Hunter's Mark | +8 SPD  +6 DEX | ATT5 DEX8 |
| Guardian's Signet | +8 SPD  +6 DEX | HP160 DEF8 |
| Ring of Faith | +8 SPD  +6 DEX | DEF7 WIS6 |
| Crownless Signet | +8 SPD  +6 DEX | ATT7 VIT7 |
| Dustwalker Coat | +14 DEF  +8 DEX | DEF15 DEX9 |
| Outlaw's End | +8 SPD  +6 DEX | SPD4 DEX9 |
| Black Division Carrier | +14 DEF  +8 DEX | DEF15 DEX9 |
| Command Insignia | +8 SPD  +6 DEX | HP150 ATT6 |
| Band of the Berserker | +180 HP  +8 DEF | ATT8 DEX8 |
| Glass Halo | +180 HP  +8 DEF | ATT12 DEF-10 |
| Endless Circuit | +180 HP  +8 DEF | MP140 WIS8 |
| Ring of the Wanderer | +180 HP  +8 DEF | SPD10 VIT4 |
| Bloodstone | +180 HP  +8 DEF | ATT6 VIT8 |
| Soulstone | +180 HP  +8 DEF | MP220 WIS4 |
| Last Breath | +180 HP  +8 DEF | DEF10 VIT6 |
| Broken Compass | +180 HP  +8 DEF | SPD8 DEX5 |
| Crown of Thorns | +180 HP  +8 DEF | ATT6 DEF8 |
| Riftwalker | +180 HP  +8 DEF | MP80 SPD9 |
| Ring of the Colossus | +180 HP  +8 DEF | HP260 SPD-6 |
| Ring of the Familiar | +180 HP  +8 DEF | MP100 WIS8 |
| Twin Soul | +180 HP  +8 DEF | VIT6 WIS9 |
| Ring of the Hunt | +180 HP  +8 DEF | ATT5 DEX9 |
| Nullstone | +180 HP  +8 DEF | HP140 DEF7 |
| Black Sun | +180 HP  +8 DEF | ATT9 WIS4 |
| Echo Chamber | +180 HP  +8 DEF | MP60 DEX10 |
| Unbroken Promise | +180 HP  +8 DEF | VIT8 WIS7 |
| Ring of Equilibrium | +180 HP  +8 DEF | ATT5 DEF5 |
| Mantle of Creation | +40 MP  +9 DEF  +8 WIS | MP50 DEF11 WIS10 |
| Architect's Seal | +180 HP  +8 DEF | HP120 ATT7 |

### 3b. Approved unique identities that differ from the code (owner's decision)

Identities are from integration-review-3:55-60 and consolidated-requirements.md:54. The code column is read from world.json:943-947, items.json and the devices at world.json:826-849 [C].

| Item | Approved identity | What the code does | Closest existing mechanic |
|---|---|---|---|
| Vial of Black Rot | Contagious poison; spreads a limited number of times when an infected enemy dies | Every ability use leaves a Contamination pool (50%): 150 ticks, pulses every 15 ticks, radius 1.8, 20% dmg, Poisoned 3 s | Widow's Tear (Poisoned kill → Contamination) and Black Plague 4pc are closer. gameplay.md:727 says a pool-death does not chain, so a recursion guard exists |
| Event Horizon | Converging celestial shots plus a singularity near maximum range | Two piercing curving bolts that cross, 110% each, 120% range. No singularity, no effect row | (none) |
| Realitybreaker | Heavy sweeps with delayed dimensional fractures | Piercing swing at 130% range, 85% rate. Every 5th attack spawns "Arc" (`secondary-arc`): 4 chain-bolts at 80% after 5 ticks | The delay exists (5 ticks), but it is chain-bolts, not a fracture |
| The Origin | Temporal anomaly, enemy control, boss vulnerability | Every 2nd ability spawns an Echo burst at 60%. No control, no vulnerability | (none) |
| Mantle of Creation | Mana spent builds up to a protective pulse | MP 50, DEF 11, WIS 10, status resist 25% ("Debuffs 25% shorter") | (none) |
| Architect's Seal | Reduced-strength ability echoes, strict internal cooldown, recursion prevention | HP 120, ATT 7, status resist 15%, every 3rd **kill** a Discharge burst (6 chain-bolts) at 60%. Not tied to abilities; no internal cooldown beyond the every-3rd count. Kills by devices do not fire procs (generic recursion guard) | Echo Chamber (`on: ability, every 2, set-echo 40%`) matches this identity more closely |

**Other owner-catalogue identities not met (content-design, lower priority) [C]:**

| Item / set | content-design identity | Code |
|---|---|---|
| Prospector, Alchemist, Nullguard sets | Gathering / consumables / resistance | Stats only |
| Ring of the Hunt | Elite damage | Boss damage % |
| Echo Chamber | Secondary shot | Ability echo |
| Riftwalker | Proc on movement ability | Proc on any ability |
| Ring of Equilibrium | Stat conversion | Raises lowest stat, lowers none |
| Black Sun | Damage to cursed targets | Kill proc on Cursed kill. The docs already record this change (gameplay.md:771) |

**Checked and matching:** all other effect rows against gameplay.md:760-773 and 823-834, and the UT weapon patterns other than T4.

---

## Method notes

- Scratch crate: `/home/claude/p2scratch/`. It has path dependencies on `lw-shared` and `lw-kernel` and its own `[workspace]`. Modes:
  - `realm` / `lair`: real kills.
  - `pure`: `drop_for` sampling.
  - `key`: `login_day`.
  - `dungeon`: forced loot rows.
  - `ut`, `dups`, `utslots`: pool analysis.
  - `rewards`: reward rows.
  - `tips`: `describe` / `bonus` / `effect_lines`.
- Raw outputs: `realm.txt`, `lair.txt`, `dungeon.txt`, `ut.txt`, `tips.txt`.
- Pitfall: the "max enchant grade seen" column read 4 even at danger 1, because Divine weapons carry an awakened grade-4 enchant. The grade cap is therefore cited from `max_grade` (item.rs:1199), not measured.
- The exact UT shares first ignored the duplicate `ut_for` entries. The doubled share of the effect rings is real and was confirmed with the `dups` mode.
