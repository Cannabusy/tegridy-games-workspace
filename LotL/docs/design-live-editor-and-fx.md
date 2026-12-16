# Design: live dungeon and world editor for admins, and effects from the art packs

Written 2026-12-15 from Austin's playtest message ("we should have a way to edit dungeons
levels/world/instances in realtime as admins and save it to production ... add more environment
objects or cleanup objects sprites or improve the layout of a dungeon or swap the wall textures
floor textures"; "we shouldnt have these placeholders like a simple circle for grenades ...
special UT variants should have their own selected fx"). Not built yet: this is the plan for the
next session. Both are tooling and art wiring inside the content freeze: no new items, classes,
dungeons or economy changes. Austin also noted most dungeons are small; making them larger is a
layout decision he wants to make with this editor, not a generator change made for him.

## Part A: live editor (admin only)

### What exists today

- `crates/editor` (`lotl-editor`) edits the content pack (`content/*.json`: shots, enemies and
  boss phases, skins and rigs, and the prefab places the realm generator scatters) and previews
  them in an arena running the real kernel. It has no network code; its work reaches a server
  only as files read at start.
- Dungeons are data (`crates/shared/src/dungeon.rs`, `DungeonDef`), but each opening's map is
  generated from a seed when the instance opens. There is no stored, hand-made layout.
- Admin commands exist in the client and server (`crates/client/src/admin.rs`, server admin
  handling), so an admin role and an authenticated channel already exist.

### Design

1. **Layout overlays, not hand-built maps.** Keep the generator. Add, per dungeon id (and per
   realm prefab), an optional overlay file `content/layouts/<dungeon-id>.json`: a list of edits
   applied after generation, in order:
   - `tile` set floor or wall kind at (x, y) or over a rectangle (texture swap = kind swap);
   - `prop` place or remove an environment object (sprite id, position, blocking or not);
   - `grow` extend the generated map by rooms or corridors at named anchors (bigger dungeons);
   - `spawn` move or add a spawn point for an existing enemy group (no new enemy kinds).
   Edits are addressed relative to the generator's anchors (entrance, boss room, room index),
   so they survive a seed change. The overlay is part of the content hash, so clients and
   server agree on it.
2. **In-game edit mode for admins.** An admin in a dungeon or realm presses a key (admin only,
   server-checked) to open an edit palette in the existing client: tile brush, prop picker
   (from the art catalogue's environment sheets), eraser, undo. Each action is sent as an
   admin message; the server validates it (admin, inside the instance, known sprite, not
   blocking the entrance-to-boss path), applies it to the live instance at once for everyone
   inside, and appends it to the instance's pending overlay.
3. **Save to production.** "Save layout" writes the pending overlay to
   `content/layouts/<id>.json` on the server (with a dated backup of the previous file, like the
   release backups). It applies to new openings of that dungeon. A matching "export" writes the
   same file into the repository through a pull request made by the release tooling, so the
   repo stays the source of truth and the next release does not overwrite the live edit.
4. **Safety:** admin-only on both ends; a path check (entrance to boss reachable, portal tiles
   kept clear); size limits; every save logged with the admin's name; one-click revert to the
   previous file.

### Build order (estimate: 2-3 working sessions)

1. Overlay format, apply-after-generation in `shared`, tests that an empty overlay changes no
   generated map and seeded hashes stay equal. **Built 2026-12-16 (EDIT-002)**:
   `shared/src/layout.rs`, `Terrain::carve_with`, `Content::layouts`; ops `tile`, `prop`
   (place or remove, looks only) and `spawn` (move a home). Left for later: `grow` (needs a
   larger instance slot), blocking props (use a wall or lava `tile`), adding spawn points
   (an instance's monster count is fixed), the Abyss. Format in world.md "Layout overlays".
   Note for step 3: the release workflow `rsync --delete`s `content/`, so a layout saved live
   on the server is overwritten by the next release unless it is exported to the repo first.
2. Editor (`lotl-editor`) support first, offline: open a dungeon, edit the overlay, preview.
   This alone lets Austin improve layouts and textures without the live mode. **Built
   2026-12-16 (EDIT-003)**: Dungeons tab (`crates/editor/src/layouts.rs`), world.md "Editing
   overlays". Props show as markers in the editor, as sprites in the game.
3. Live admin mode: wire messages (protocol bump), server validation, live apply, save and
   revert.

## Part B: effects from the art packs (no placeholders)

### What exists today

- `crates/client/src/vfx.rs` and `props.rs` draw short effects; about 60 of the PVFX Foundry
  pack's effects are in use (`docs/art-catalogue-2d-art.md`, "Effects, projectiles, items,
  places": 22 groups, many unused). The grenade blast is `props::GRENADE_BLAST`, a simple burst.
- Austin's rule (2026-12-14): use the repository's art, no placeholder sprites.

### Plan

1. **Audit:** list every shot, ability and item effect whose art is a placeholder (plain
   circle, ring or burst), with the content id. Grenades and sentries first.
2. **Map each to art:** grenade icons and throw sprite, explosion from the "explosions" group;
   sentries from the sentry sprite sheets; each ability from the matching PVFX group (fire, ice,
   lightning, holy, shadow, telegraphs). Record the choice in a table in the art catalogue.
3. **Special uniques (UT) get their own effect,** chosen by how special the item is and what
   its effect does (for example Event Horizon's Singularity from the arcane/shadow vortex,
   Echo Chamber's echo as a faint repeat of the base shot, the Vial's poison chain from the
   nature/acid strips). Tiered gear keeps the shared effects.
4. Wire it through `content/shots.json` and `vfx.rs` (client only; no rules change), with a
   headless screenshot per effect for review.

Estimate: one working session for grenades, sentries and the uniques; a second for the rest.
