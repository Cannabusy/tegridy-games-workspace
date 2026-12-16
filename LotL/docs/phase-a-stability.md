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

## Part 2 (S57): account claims, hand-overs and the release's files off the tick thread (server)

### Cause

The friends, whispers and clans disk work moved to `sidedisk.rs` (S49), but the tick thread
still did this itself (see [server-pause-investigation.md](server-pause-investigation.md)):

- claiming a new account (`Store::claim_new`), and taking one over from a world that is not
  running (`take_over_read`, then `write` with `sync_all` of the file and its folder);
- handing an account to another world: it read the file, sent the batch to the saver and then
  **waited up to 30 s** for the saver's answer (`handover`, `recv_timeout`);
- reading the account file for every roster request and on every claim attempt;
- `store.wants()`: listing `characters/wants` and reading each request, twice a second (every tick since STAB-003, 2026-12-16: `claims::HANDOVER_EVERY`; a hand-over between running worlds now takes about 5 ticks, 170 ms, instead of up to a second);
- the restart and update files (read once a second) and the live tuning file's date
  (`LiveStore::tick`, once a second).

On a slow disk any of these was a slow tick for everyone on the world, at the moment one player
entered or changed world.

### Changes

- `crates/server/src/claims.rs` (new): a "claims disk" thread with the `SideDisk` pattern.
  Jobs: `Acquire` (the old `acquire` rules: claim new, load if this world is named holder, take
  over from a world not running, else ask the holder), `Want`/`Unwant`, `Wants` (each request
  with whether the file names this world), `Roster` (read an account's file to show it),
  `Files` (restart and update files, tuning date). `Claims` on the tick side keeps one claim per
  account in flight (`ask` returns false while one is pending), and one `Wants` and one `Files`
  read in flight.
- A claim is pending until the claims thread answers; the Join or Delete waits in `waiting`
  and is let in only on `Claimed`, `Have` or `TookOver`, which are answered only after the file
  naming this world is written and flushed. Other players keep ticking.
- `Store::claim_new` is now durable and race-free: the header is written and flushed under a
  name of the world's own (`<account>.claim-<world>`) and hard-linked into place (fails if the
  file exists), so two worlds claiming at once cannot both win and no reader ever sees an empty
  file. Before this, a reader between the create and the header write saw an empty file, which
  reads as held by nobody and would have been taken over (found by the new race test). Where
  links are not supported it falls back to the old create-in-place.
- Hand-over is in two steps (`game.rs` `handover_start`, `Transit`, `handover_undo`): the
  batch (the leaving account named for the other world, plus the newest state of every other
  account here) goes to the saver and the account's characters leave the world at once, so
  nothing can change them meanwhile; nothing waits. Each tick polls the saver's answer: written,
  done; refused by the disk, the characters come back as they left. With no answer (a stuck
  disk) it simply keeps waiting, never puts them back, so they can never be in two places. A
  crash before the write leaves the file as last saved, naming this world; after it, naming the
  other world. An account with a claim pending is not handed over, and one in transit is not
  claimed back until its hand-over has an answer. An account with nothing loaded here is
  composed by the saver from its file (`SaveJob::hand`), and only if the file still names this
  world (the saver checks under the store lock, as before).
- Rosters of accounts not loaded here are read on the claims thread and answered when read.
- The restart and update files and the tuning date are read on the claims thread; the tick uses
  the last answer (`LiveStore::tick_stamped`; the tuning file itself is read only when its date
  changed, which is another world's edit).
- Shutdown is unchanged: a restart announced by the release saves everyone 3 s before; a
  hand-over in transit is already in the saver's queue ahead of that save; a pending claim's
  file names this world, so the account loads here at the next start.

Left on the tick thread (start-up only, not during play): `recover`, `held`, `take_over_read`
of orphans, `duplicate_ids` and their writes, before the first tick.

### Tests

- `claims::two_logins_to_one_new_account_one_wins`: two worlds claim the same new account at
  the same moment, 40 rounds: exactly one claims it, the other asks it for the account, and only
  the winner lists itself as able to hand it over.
- `claims::a_reconnect_during_a_pending_claim_waits_for_the_same_claim`: disk stalled; a
  reconnect and a third try send no second claim; no answer before the disk has done it; the one
  answer is `Claimed` with the file on disk naming this world.
- `claims::a_take_over_answers_once_the_file_is_this_worlds`.
- `claims::a_stuck_disk_does_not_hold_the_ticks`: 2 s stall; 40 ticks of claims, request
  listings, file reads and roster reads take under 200 ms; afterwards one answer per account.
- `game::an_interrupted_handover_keeps_the_account_whole`: the disk refuses the hand-over;
  the character comes back with what it carried since the last save, the file still names this
  world, one copy; the next hand-over goes through once.
- `game::a_handover_cut_short_leaves_the_last_save_in_one_place`: the server stops before the
  saver writes: the file names this world with the last save and loads here at the next start;
  a hand-over of an account another world took meanwhile is not written.
- `game::a_handover_saves_the_other_side_of_a_trade_with_it` (kept, now two-step).

### Measurements

Two local worlds sharing one accounts folder (Linux, fast local disk): sign in on world 1 (a new
account claimed), then world 2 (hand-over 1 to 2), then world 1 again, then world 2. Every
hand-over went through (`hopper went to play on test-2`, `test-1`, `test-2`); no slow ticks
were logged. On world 2's last entry the client went from connecting to the world to in the
world in 0.57 s, the world map included. On this disk the old synchronous writes took well
under a millisecond, so the gain is in the worst case (a slow or stuck disk: the 0.65-1.1 s
stops of `server-pause-investigation.md`), which the stall test covers; the VPS's
`data/slow.log` after deploy is the field check.
