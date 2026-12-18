# Performance on low-end hardware (PERF-001, 2026-12-18)

Austin, 2026-12-18 14:35 UTC: check performance benchmarks and make sure nothing adds overhead
or client/server lag; the game should be extremely smooth and playable on all hardware,
including low-end machines. The coordinator asked for client frame time as well as server
ticks. This pass profiled first and changed only what the profile showed. Every change keeps
the output identical, and tests check that.

Everything was measured on the build machine: a 4-vCPU cloud VM at 2.1-2.3 GHz, about half
the speed per core of the test VPS. "Low-end" here means the client limited to one or two
cores with `taskset`. The software renderer splits work over `available_parallelism`, which
respects that limit. There is no GPU, the same as the shipped renderer, which draws every
pixel on the CPU.

## Client frame time

The headless client (`--headless`) now prints frame-time percentiles of the frames drawn in
the world (`frame time: N world frames on T threads, p50 .. p95 .. p99 .. max ..; over 16.7 ms,
over 33 ms, over 50 ms`). The run signs in to a local server and walks the autopilot route
from the Pocket Dim into the realm. Scenes differ a little from run to run, so compare runs
side by side, not against a single number.

**Profile before** (1920x1080, 2 threads, steady state):
- 37% ground pass (`Canvas::ground`): a texture lookup with a `%` division per pixel.
- 22% wall pass 1 (`Canvas::walls`): a float floor per pixel, which on x86-64 without SSE4.1
  is a libm `floorf` call (17% on its own).
- The rest is sprites, the HUD, and art built ahead as monsters come into view.

**Changes** (crates/draw/src/gfx.rs):
- Ground: the four corner textures are resolved once per tile (`Ground::quad`), and each
  pixel does one lookup (`mixed_quad`). Test `quad_matches_mixed` compares 600,000 random
  texels in every mode, with and without water drift, against the old `mixed`: they are
  identical.
- Wall pass 1 steps in 16.16 fixed point, exactly as the ground does. The wall mask now lines
  up with the ground's own tiles, and a pixel costs integer adds only. The top and side
  passes use `floor_i32` in place of `f32::floor`. Test `floor_i32_matches_floor` shows they
  agree.

**Measured** (same server, same route, old and new binaries back to back):

| Size, cores | Old p50 / p95 / p99 | New p50 / p95 / p99 | Frames over 33 ms, old to new |
|---|---|---|---|
| 1280x720, 1 | 25.5 / 36.9 / 150 ms | 13.5 / 21.9 / 83 ms | 29 to 11 |
| 1280x720, 2 | 12.8 / 17.8 / 28 ms | 7.6 / 11.5 / 16 ms | 6 to 4 |
| 1920x1080, 1 | 32.7 / 71.0 / 87 ms | 16.2 / 28.4 / 37 ms | 183 to 6 |
| 1920x1080, 2 | 22.0 / 37.0 / 47 ms | 13.4 / 18.5-22.5 / 20-30 ms | 63 to 0-5 |

At 1080p on two cores the client now mostly holds 60 fps; before, it ran at 30-45 fps.

**What is left.** On two cores, 0-2 frames per run reach 50-58 ms, at the moment a new kind of
monster first comes into view. Its art is built ahead on a side thread (`Assets::want`).
With two cores that thread shares the machine with the draw. On one core the same moment
costs 60-170 ms. Building art at a lower priority, or ahead of time from the snapshot's wider
ring, would smooth this further. It is left as is because the build-ahead design is
deliberate (S55) and single-core PCs are rare.

Built sprites start at about 504 MB, and the process holds about 1.1-1.2 GB. That is fine on
8 GB machines and heavy on 4 GB ones. The sprite budget (`LOTL_SPRITE_MB`, default 1024)
caps growth. A smaller default for low-memory machines would be a later step and is not
changed here.

## Server tick overhead

**Profile before** (idle world, residents only, 1 core): 33% `Tracker::build` (the per-tick
frame build), 17.5% `World::lair_alive`, 19% `World::step`. Both of the first two walked all
~100k monsters every tick. The frame build already skipped dormant monsters, but not
*asleep* ones (`respawn_at == u32::MAX`: realms not open, spent slots). Those are about three
in four monsters in a matured world. It read each one's record, a cache miss every 496 bytes.
That one load was 67% of the function.

**Changes:**
- `Dormancy::parked(i)` (kernel, read-only). The frame build passes over an asleep monster
  that is already written off as gone, or was never seen, without reading it. `note` would do
  nothing for it anyway.
- `World::lair_alive` is read only by the portals message, which goes out once a second
  (`frame::portals_due`, now shared with net.rs). It is worked out only on those ticks.
- The test `partial_frames_send_the_same` (900 steps, 6 moving visitors, partial frames
  against full frames) now also compares every portals message byte for byte. It passes.

**Measured** (idle world, one core pinned, fresh data, 100 s each, `/status` `ticks`):

| | Old | New |
|---|---|---|
| Work p50 / p95 / p99 / p99.9 | 5.7 / 7.9 / 9.7 / 13.0 ms | 2.3 / 4.5 / 6.1 / 10.0 ms |
| Frame phase mean | 4.10 ms | 0.88 ms |
| Ticks over 50 ms | 1 (startup) | 0 |

The VPS is about 2x faster per tick than this machine, so the idle live tick should fall from
about 4-4.6 ms to about 1.5-2 ms. Read `/status` after the next release to confirm.

## How to rerun

```
# server for the client runs (one core)
taskset -c 3 target/release/server --child --port 27800 --seats 165 --data /tmp/cb/data \
  --worlds <worlds.cfg> --users /tmp/cb/users.tsv --content content --web web
# client on one or two cores
taskset -c 0,1 target/release/lotl --headless --server 127.0.0.1:27800 --user perfa \
  --pass <test password> --class 3 --frames 900 --size 1920x1080 | grep "frame time"
# idle server: start on one core, read /status after 100 s
curl -s http://127.0.0.1:<port>/status
```

Never compile or run anything else on the same cores during a measurement
(server-performance notes, 2026-12-17).

## PERF-002: hitches when things appear (2026-12-18, Austin's playtest notes)

Austin, 2026-12-18 20:56 UTC: brief lag spikes when many entities appear at once (bots
teleporting into the Pocket Dim or a dungeon, many enemies coming on screen), new in the last
2-3 days, and a short freeze the first time the incubator opens, sometimes again on returning
to the hideout. "No lag should ever happen in this game."

**Entities appearing: the root cause.** Monster and character art is built per skin, clip
and size: the PNG is read, decoded, cut, tinted, resized and outlined, 8-15 ms a set here.
Side threads build a skin as soon as it enters the snapshot, and a dungeon's roster as its
portal comes near. Anything drawn before its builder got to it was still built on the draw
thread, all in that frame. Drawing also waited on the lock of a set a builder was making at
that moment. Entering a dungeon froze one frame for 408-550 ms (2 of the runs). A crowd of
summoned bots arriving gave 61-268 ms frames. Rosters had grown in the last days: DUNG-007
minibosses and boss adds were not in the roster built ahead.

**Changes** (crates/draw/src/atlas.rs, crates/client/src/assets.rs):
- With builders on the side (`Atlas::set_defer`, on in the game client), drawing never builds
  a set and never waits on one (`frames_drawn`: `try_lock`). A set not built yet is left out
  for the few frames its builder takes, and the skin is listed once (`take_missed`). The
  client sends it to the builders again at the end of the frame. As a safety net, a set still
  missing after `WAIT_FRAMES` (120, about 2 s) is built on the spot, one a frame. The editor
  and tools keep the old behaviour, built on the spot and never missing. `LOTL_DEFER=0` turns
  this off for measuring.
- `Art::want_dungeon` also builds ahead the minibosses (loot-row enemies) and every add that
  the roster calls in.
- Test `deferred_drawing_asks_instead_of_building` (lw-draw sprite_budget) covers this.

Trade-off: a monster whose art is not ready shows a few frames late instead of freezing the
game. This happens only when build-ahead missed it, which the measurements below force.

**Measured** (1920x1080, 2 cores, the same binary with `LOTL_DEFER` 0 and 1):

| Run | Before (worst frame, frames over 33 / 50 ms) | After |
|---|---|---|
| Realm route, build-ahead off (`LOTL_PRELOAD=0`), 3000 frames | 38-57 ms, 2-4 / 0-1 | 23-26 ms, 0 / 0 |
| 100 bots summoned beside the player | 61-268 ms, 9-49 / 2-4 | 33-41 ms, 0-7 / 0 |
| Dungeon entry (earlier runs, before the change) | 408-550 ms in one frame | not reproduced since; the path is gone |

**Incubator freeze.** A pet's art (four 512x512 sheets, 256 outlined frames) was read on the
draw thread the first time anything drew it, about 20 ms per kind here. The window shows
every pet you own, so the first open paid for all of them. Pets in the hideout paid for
theirs when first seen. Now `PetArt::want` reads each kind on a "pet art" side thread as soon
as a pet of that kind is known (`pets::warm`: your pet book, and pets near you). The idle
sheet is read once instead of twice. If the window opens before the read finishes, it waits
only for what is left. A newly hatched kind is read when the hatch arrives.

**Left open.** The realm island is rebuilt on a side thread when a realm reopens, and on
2-core machines it competes with drawing (a few 35-40 ms frames). Thousands of entities on
one screen have not been measured; the summon test had about 100 bots in the area.
