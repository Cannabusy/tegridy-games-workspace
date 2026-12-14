# Work done from Austin's main chat (outside the "Land of the Lost" project)

Austin, 2026-12-14 15:51 UTC: phase 8 dungeon work continues from his main Claude chat while
the "Land of the Lost" project's "Rebuild classes and gear" thread waits for its usage limit
(it resumes Wed 2026-12-16, 10 PM Central). His instruction: **when work resumes there, audit
everything listed here before touching anything**, and keep every change clearly logged and in
step with the master project. Each entry: what changed, where, how it was tested, what is left.
Newest at the end. The matching dated sections are in `HANDOFF.md`.

## 1. Primordial Grove (phase 8, danger 11), 2026-12-14

Picks up the step the main thread had reached ("Dungeon Primordial Grove (danger 11)"),
following `docs/content-design-2026-12-14.md` (Primordial Grove entry).

**Content (append-only rows, nothing renumbered):**
- `content/enemies.json` rows 109-116: Dire Wolf, Thornbeast, Wild Guardian, Sky Predator,
  The Ancient Stag (miniboss), The First Beast in three forms (`the-first-beast` wolf,
  `the-first-beast-bear` below 70%, `the-first-beast-avian` below 40%), the first shipped use
  of enemy forms (`becomes`). Stand-in skins: dire-wolf, beast-boar, golem, imp, war-rhino,
  beast-brown-bear.
- `content/shots.json`: `thorn`, `feather` (shapes, no picture yet).
- `content/world.json`: devices `bramble-thicket` (Brambles: hurts and slows, can be broken)
  and `elder-root` (the objective: three to restore before the boss can be hurt); dungeon
  `primordial-grove` (tier 10, danger 11, den style, verdant portal, status
  `automated-tests-passed`), its loot table (7 rows), blueprint row 9 (Heart of the Wild) and
  its forge plan, feats `grove-25` (title Wildborn) and `first-beast-50` (title Beastbane);
  `every-dungeon` raised to 14.
- `content/items.json`: registry row for `plan-forge-plan-9` (`lotl --item-registry content`).
- Portal source: Frostfang Reach's Rimeclaw Bear, Frostbite Hound and Old Tuskfrost drop it
  (10 in 1,000).

**Code (server-only, no protocol bump; still protocol 96):**
- `crates/kernel/src/world.rs` (monster death in `hurt_monster`): an enemy that changed form is
  credited as the row it began the fight as (`first_kind`), so loot tables, kill counts,
  blueprints, missions and feats name The First Beast whatever form it dies in.
- `crates/shared/src/content.rs` `remove_enemy`: refuses to remove an enemy another one
  becomes, and shifts `becomes` references when rows move (the editor would otherwise break
  the pack).
- `crates/shared/src/item.rs`: `PLANS` 8 -> 9.

**Tests:** `cargo test --release --no-fail-fast`: 324 passed, 0 failed. New or extended:
`encounters.rs` `the_primordial_grove_bosses_play_their_phases_and_forms`,
`a_boss_that_changed_form_leaves_its_own_rows` (fails without the credit change),
Grove added to `the_slice_dungeons_open_with_their_casts` and
`slice_dungeons_drop_their_own_tables`; `dungeon_runs.rs` real-damage runs (level 20, tier 10):
cleared by 5 of 6 parties (the knight + paladin pair lost); `content.rs`
`removing_keeps_every_reference_true` covers forms. `docs/content-status.md` regenerated:
14 dungeons, 3 meet the phase 8 standard. `cargo build --release` adds no warnings (the three
left were there before). A local server loaded the pack (117 enemies, 89 shots, 14 dungeons)
and a headless client joined and played 300 frames.

**Not done (left for the main thread or Austin):**
- The region outside the dungeon (terrain, populations, rare enemy): the open world has danger
  rings 1-10 only, so a danger 11 region needs the "danger past 10" world work the main thread
  owns. The dungeon is reached by portal from Frostfang Reach for now.
- Art: thorn and feather shot pictures, bramble and elder-root device pictures, real skins for
  the five new enemies and the bear and bird forms (all stand-ins). Listed in
  `docs/asset-mapping.md`.
- Pre-existing gap seen, not changed: `remove_enemy` does not shift dungeon loot `from`,
  blueprint `boss` or journey `boss` references either (editor only; the shipped pack is fine).
- Numbers (health, damage, odds, forge costs) are Claude's provisional picks for Austin's tuning.
- Not released: Austin decides when.

## 2. Lore and progression plan for danger 11-20, 2026-12-14

Austin (16:15 UTC) asked for specific enemies, sprites and biomes per level from the art we
have, some lore dungeons with lore-tied drops, and hidden story touches. Written as
`docs/lore-and-progression-plan.md` (a proposal; docs only, no code or content changed).
Linked from docs/README.md and Register 3 item 14. Order of work from here: 13 Crownless Keep,
14 Deadman's Crossing, 15 Blacksite, 16 Broken Hour, 17 Hollow Prison, 18 Reflection,
19 Uncreation, then fragments and rare wanderers, then danger 1, 6, 7, 8.

## 3. Drop rate calculator, 2026-12-14

Austin asked for a local tool to check loot without grinding. `tools/drop-calc/` (tools only,
no game code or content changed): `python tools/drop-calc/build.py --test` compiles the
game's loot code and content pack to WebAssembly and writes `tools/drop-calc/drop-calc.html`
(not committed). `sim/src/lib.rs` `Sim::one_kill` mirrors `World::roll_loot`; its test
`matches_the_real_world` compares it with kills in a real `World`. **To audit:** after any
change to `roll_loot`, update `one_kill` and rerun `build.py --test`; after each new dungeon,
rerun `build.py` so the page lists it. Limits: tools/drop-calc/README.md.
