# Phase A: stability (directive P121 §2, §44)

Branch `p121/phase-a`, from main `bcabea4` (protocol 121). Two parts, each its own commit.

## Part 1 (S56): bounded monster sprite cache, dungeon preloading (client)

### Cause

Built sprites (`crates/draw/src/atlas.rs`) sat in `OnceLock` cells for the whole session: a
skin built once stayed built. S55 stopped building every skin at start (7.7 GB to 0.7 GB), but
every monster met afterwards stayed in memory, up to the old 5 GB after meeting every monster.
A dungeon's monsters were only queued for the side builders once they were in the snapshot, so
the first frames inside a dungeon could build a monster on the spot (a 28-33 ms frame here).

### Changes

- `atlas.rs`: each cell is a `Mutex<Option<Option<Frames>>>` (locked while it is built, so a
  sprite is still built once when the drawing thread and a builder want it together). Drawing
  takes an `Arc` of the frames it draws, so letting a cell go never pulls sprites from under a
  draw. The atlas counts the bytes of built sprites (`held`), stamps each skin with the frame it
  was last drawn or built in (`next_frame`), and `trim(idle)` lets go of the skins drawn longest
  ago, never a pinned one (the classes always; the client pins its first batch, the classes and
  the town's keepers), never one drawn or built in the last `idle` frames (so never one drawn
  this frame), until 7/8 of the budget. Sprites shared with a skin still held stay. A cell being
  built at that moment is left alone (`try_lock`).
- Budget: `SPRITE_MB` = 1024 MB, `LOTL_SPRITE_MB` overrides it. `IDLE_FRAMES` = 600 (10 s at
  60 fps).
- `assets.rs`: `Art::end_frame` (called once a frame from `main.rs`) advances the atlas's frame
  and trims; skins let go are un-asked, so the next `want` (a monster in the snapshot) builds
  them again on the side builders. One drawn before then is built on the spot, as before: never
  invisible. `Art::want_dungeon` queues a dungeon's roster (minion, minions, elites, boss).
- `game.rs` `dungeons_near`: the dungeon you are in and those whose portals are within 18 tiles;
  `main.rs` queues their rosters each frame (`want` is once per skin). `LOTL_PRELOAD=0` turns
  this off, to measure without it.
- Headless report: `dungeon entry: first 120 frames inside, slowest ... ms` and `sprites: N MB
  built, budget M MB; VmHWM, VmRSS` (Linux).

### Tests

`crates/draw/tests/sprite_budget.rs`: under a tight budget, 120 monsters met one a frame: skins
are let go, held stays near the budget, the classes and a pinned skin are never let go, the
skin drawn this frame is not let go, a skin let go draws again (on the spot and through
`build_skin`); under budget nothing is let go; two builder threads beside a drawing and
trimming thread (no panic, everything drawn shows).

### Measurements (Linux build machine, 4 cores, headless, `--dungeon`, local server with `LOTL_KEY=demon-pit`, 1280x720)

| Run | Slowest of the first 120 frames inside the dungeon | Over 50 ms | Sprites built | Peak RSS |
|---|---|---|---|---|
| no preload, no budget (`LOTL_PRELOAD=0 LOTL_SPRITE_MB=100000`), run 1 | 28.1 ms | 0 | 499 MB | 1.05 GB |
| same, run 2 | 32.8 ms | 0 | 542 MB | 1.09 GB |
| preload, default budget, run 1 | 12.2 ms | 0 | 511 MB | 1.06 GB |
| preload, default budget, run 2 | 11.3 ms | 0 | 511 MB | 1.07 GB |

Long session (5,000 frames, town, realm and dungeon): with no budget the built sprites grew to
619 MB (RSS 1.15 GB); with `LOTL_SPRITE_MB=400` they stayed at 503 MB (RSS 1.07 GB peak; the
pinned first batch alone is close to 400 MB, so the budget then holds the first batch plus the
monsters of the last 10 s). The base build (`bcabea4`) on the same run: peak RSS 1.11 GB, whole
session slowest frame 30.1 ms (it has no dungeon-entry figure). One 133 ms frame in the
no-budget long run is outside the dungeon entry window and not tied to sprite building.

Windows numbers still come from a player's `startup.log`.
