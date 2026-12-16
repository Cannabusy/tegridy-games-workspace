# Missing-art register (FX-013)

Every kind of art the game draws, with what is still a stand-in, drawn in code, or missing.
Update the matching row whenever art lands. Sources and licences for what *is* in place are in
[asset-mapping.md](asset-mapping.md). Last audit: 2026-12-16 (S58 tech-art stream).

Status words: **real** (artist art from Austin's packs or a licensed pack), **stand-in** (real
art standing in for something it is not), **code** (pixels drawn by a script), **missing**.

## Effects (ability stages, shots, bursts, statuses)

| What | Status | Evidence / where |
|---|---|---|
| Every ability stage (88 abilities) | real | [fx-coverage-matrix.md](fx-coverage-matrix.md): 0 PLACEHOLDER, 0 PROCEDURAL |
| Every shot in `shots.json` (98 + 22 unique looks) | real | all have a `sprite`; gun rounds from PVFX `scifi/bullet-tracer` since FX-008 |
| Every device (grenades, traps, turrets, summons) | real | `render.rs` test `every_device_has_art` |
| Bursts, status loops, status marks, HUD status icons | real | PVFX Foundry (CC0); `previews/fx-006/` in project files |
| Warp beam, potion/heal sparkle | real | PVFX since FX-008 (were code) |
| Telegraph rings (reach, blast, warning) | code, kept | geometric on purpose (FX-005) |

## Characters and enemies

| What | Status | Evidence / where |
|---|---|---|
| The 14 newer classes | stand-in | Herosmith characters (asset-mapping "Class stand-ins"); real class sprites wait on Austin |
| Druid forms Wolf, Bear | real, shared | the animal pack's Grey Wolf and Brown Bear (same art as those enemies), gold-tinted so they read as a player |
| Druid Hawk form | stand-in | `sky-predator` (black grouse) |
| Sky Predator (Grove enemy) | stand-in | black grouse; Austin has not answered grouse or imp |
| Rot Crawler (id `rot-spider`) | real | renamed from Rot Spider (Austin 2026-12-16: no spider art, pick something unused): 2D Zombie pack 2 Decay 03 on its crawl clips |
| Sentry turret | real | ballista for Grenades T0-T2, then one of Austin's AI turrets per Grenade (`world.json` `turret-*` rows, `tools/slice_turrets.py`); evidence `render.rs` test `turret_looks_draw` |
| Spare turrets (29 of Austin's 36) | spare | sliced on demand by `tools/slice_turrets.py --all DIR`: heavy-cannon, rail, flak, rocket, gauss, sniper, artillery, gatling, emp, tesla, minigun, mortar, bomber, repair, shield, scanner, sentry, anti-air, anti-vehicle, spotlight, jammer, hack, drone, burst, cryo, toxin, acid, nuke, experimental (same design as laser). Free for later turret abilities; content freeze, so none added now |

## Items

| What | Status | Evidence / where |
|---|---|---|
| Sheath icons (Samurai ability) | real (derived) | No pack has a scabbard: pack katanas with the blade drawn as a lacquered scabbard (`tools/make_sheath_icons.py`, CD-07) |
| Forge plans (`plan`) | real | craftpix scroll pack (`tools/import_ut_icons.py`; run it after `make_plan.py`) |
| Potion of Recall (`recall`) | real | craftpix magic potions pack (`tools/import_ut_icons.py`) |
| Early grenades T0-T2 (clay, black-powder, stick) and the cluster bomb or bomblet | code | `make_props.py make_grenade`; kept because they read better than the pack grenades (checked 2026-12-16) |
| Food icons | real | `import_food_icons.py` (Claude's picks, Austin may swap) |
| Tier icons T7-T10, UT | real | Claude's picks, Austin may swap |

## World props

| What | Status | Evidence / where |
|---|---|---|
| Hideout bank chest | code, kept | `make_props.py make_chest`. The only chest art (2D Fantasy Dungeon wooden chest) is isometric and reads worse at 1 tile; compared 2026-12-16, `previews/fx-006/fx014-before-after.png` |
| Old Market and Shop stalls | code, unused | replaced by Austin's keepers |
| Untiered item icons | real | every Untiered item has its own picture of its own kind (checked one by one, CD-07): 47 earlier picks plus 127 craftpix icons, 55 re-chosen 2026-12-16 (`tools/import_ut_icons.py`, `art-src/icons/ut/picked.json`); Austin swaps any in the item viewer |
| Megarare and collectible distinct art | none needed yet | no megarare or collectible item exists (content freeze, P121 §24); they get art when they are made |
