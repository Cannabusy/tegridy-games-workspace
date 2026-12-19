# Performance pass: 1,000 players a world (2026-12-15)

> **Status (Austin, Protocol 107 completion review section 1, 2026-12-15).** The 1,000 players
> a world milestone is **accepted**. The 24-hour soak is **deferred, not waived**: it must pass
> before production. Future load tests must also cover **two 1,000-player worlds on one
> machine**, **dungeons** and **world transfers** under load, and the **intended production
> hardware** (section 5 lists what these runs did not cover). Commands are in section 6.

Austin's directive "Protocol 107 Stability Review and Next Development Authorization", priority 1:
1,000 concurrent active players per world at 30 Hz, the tick averaging at most 20 ms, P95 at
most 25 ms, P99 at most 30 ms, without lowering gameplay quality, server authority, simulation
correctness or economic integrity. Profile first, then change only what the profile shows.

Everything below was measured on the build machine. Nothing is projected unless it says so.

## Machine

| | |
|---|---|
| CPU | 4 vCPU, Intel Xeon (cloud container, 2.1-2.3 GHz as reported) |
| Memory | 15.7 GB |
| Build | `--release`, the same binaries for every run |
| Server and bots | **on the same machine**: the bots' own work competes with the server for the four cores, so these numbers are if anything pessimistic for the server |

## 1. Profile first

`crates/kernel/src/prof.rs` (feature `profile`, off in every normal build) times the 18 phases
of one step. `cargo test --release -p lw-kernel --features profile --test stress profile_phases
-- --ignored --nocapture` runs it (`LOTL_PLAYERS`, default 1,000).

The worst case the kernel can be given: one world with 1,000 seats all filled by the built-in AI
players (`Harness::for_seats(11, 1000)`, 539,033 monsters across the realms), every one of them
fighting, walking and thinking on the server.

| Phase, ms a step | Before | After |
|---|---:|---:|
| Monsters | 25.6 | 5.5 |
| Resident AI (thinking for the AI players) | 23.2 | 26.8 |
| Monster grid | 18.6 | 0.65 |
| Damage over time | 5.3 | 0.02 |
| Everything else | 2.2 | 3.3 |
| **Total** | **74.9** | **37.3** |

What the profile showed:

- **Monsters, grid and damage over time (about 50 ms)**: every step walked all 539,033
  monsters, rebuilt the spatial grid with all of them in it and scanned them all for poison,
  although about 420,000 were standing still, unhurt, with nobody near.
- **Resident AI (about 23-27 ms)**: the built-in players thinking. This cost exists only for
  AI players. A real player's thinking happens on their own computer; the server only applies
  their input. In production a world runs 150-200 residents and visitors take their seats
  (`WORLD_CAP` 1,000), so at 1,000 real players the resident AI cost is close to zero (the
  networked run below: 0.06 ms).

So with real players the step itself, without resident AI, is about **10.5 ms at 1,000
characters all in combat**.

## 2. What changed

Two changes, both following the profile. Neither changes any rule of play.

1. **Sleeping enemies** (`crates/kernel/src/dormancy.rs`). A monster that is fully settled (alive,
   at full health, no target, no status, no damage over time, not walking, not stunned, not
   commanded) in a chunk with no character near is put to sleep. A sleeping monster is skipped
   by the monster loop, sits in a fixed layer of the spatial grid instead of being re-inserted
   every step, and is skipped by the poison scan. It wakes the moment anything could matter:
   its chunk warms, it is hurt or poisoned, its encounter, dungeon or realm opens or closes, a
   world event moves it. The idle stroll it would have taken while asleep is replayed exactly.
   - **Proof it changes nothing**: `dormancy_changes_nothing` (60 players, 90 s) and
     `dormancy_changes_nothing_at_scale` (400 players, 300 s, ignored) run the same world twice,
     with and without sleeping, and compare every monster's whole state and the world's state
     hash: identical. `dormancy_first_divergence` steps both in lock step and names the first
     difference if one ever appears.
   - **Bounded lists** (SEC-12, 2026-12-19): each chunk keeps a list of the monsters asleep in
     it, emptied when the chunk warms. A monster woken by a realm or instance cycle and asleep
     again in a chunk nobody visits used to be listed again every time (one stale entry per
     monster per cycle, without bound: about 130 entries per cycle on a 5-seat test world). Now
     a monster is listed at most once per chunk (`listed_in`), and once the lists hold more than
     twice as many entries as there are monsters the stale ones are dropped (`compact`). Test
     `waking_and_sleeping_again_does_not_grow_the_chunk_lists` (50 cycles, entries <= monsters);
     `dormancy_changes_nothing` still passes.
2. **The snapshot builder writes only what a player can be sent** (`crates/server/src/frame.rs`).
   Each tick the server built a record for every character and monster in the world, then each
   connection picked the ones in its view. Now it marks the cells some player can see (5 x 5
   around each), writes records only there, and reuses a sleeping monster's record unchanged.
   - **Proof**: `partial_frames_send_the_same` builds both ways for 900 steps with players
     moving through the world and compares the bytes every connection is sent: identical.

## 3. Networked load test

`crates/bots` logs real clients in over WebSocket with the real protocol. Each bot:

- **Fighters** (7 in 10): walk to a camp, fight with weapons and abilities, drink potions,
  rearrange their pack, die and come back.
- **Delvers** (2 in 10): go through dungeon portals they find, fight inside, recall after
  2 minutes.
- **Traders** (1 in 10): stay in the lobby, ask the Market for quotes, place and cancel buy
  offers, buy from the shop.
- **All**: go back to the lobby every 4-6 minutes and out again.

Every step started a fresh server (seed 42, mature world, 164 residents), waited 30 s, logged
the bots in at 50 a second and measured 120 s. Tick times are the server's own histogram
(0.25 ms buckets, upper bounds). The commands are in §6.

| Players | Tick mean | P50 | P95 | P99 | Max | Missed 33.3 ms | Snapshot gap p99 | Server CPU | Memory | Out | In |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 100 | 4.67 | 4.50 | 7.00 | 8.50 | 14.75 | 0 | 71 ms | 17% of a core | 100 MB | 0.77 MB/s | 44 KB/s |
| 250 | 5.01 | 5.00 | 7.00 | 8.25 | 11.75 | 0 | 71 ms | 21% | 132 MB | 2.08 MB/s | 109 KB/s |
| 500 | 5.97 | 5.75 | 9.00 | 11.50 | 17.50 | 0 | 71 ms | 29% | 186 MB | 4.28 MB/s | 221 KB/s |
| 750 | 5.84 | 5.75 | 8.50 | 10.00 | 15.50 | 0 | 72 ms | 33% | 240 MB | 7.25 MB/s | 329 KB/s |
| 1,000 | 4.57 | 4.50 | 6.75 | 9.75 | 16.50 | 0 | 76 ms | 38% | 284 MB | 10.08 MB/s | 444 KB/s |

At every step: every bot got in, none was dropped, skipped or kicked, 15 snapshots a second
reached each bot, and memory at the end of the window was within 1 MB of its start.

Per player at 1,000: 10.2 KB/s down, 0.44 KB/s up, 23.5 entity records a snapshot.

What happened in the 1,000-player window (120 s): 271 deaths, 7,007 abilities, 3,984 pack
moves, 190 trips to the lobby, 131 dungeon entries, 452 Market and shop requests.

Why 1,000 is cheaper than 750: at 1,000 visitors every resident seat is taken by a player, so
the resident AI (0.42 ms at 750) drops to 0.06 ms, and the 164 residents' fights stop.

**The directive's budgets at 1,000: mean 4.57 of 20 ms, P95 6.75 of 25, P99 9.75 of 30. Met,
with about four times the headroom.**

## 4. Sustained run

Two 60-minute runs at 1,000 bots, each on a fresh server (seed 42, mature world), measured
for 3,572 s after the ramp. Memory is the server process's resident memory, read every minute.

| | Run 2 (03:13-04:14 UTC) | Run 1 (01:17-02:18 UTC) |
|---|---:|---:|
| Players in | **1,000** (0 refused, 0 dropped) | 940 (60 refused, 0 dropped) |
| Ticks measured | 107,160 | 107,130 |
| Tick mean | **5.05 ms** | 7.09 ms |
| P50 / P95 / P99 | 4.50 / **9.75** / **12.25 ms** | 6.75 / 11.25 / 14.50 ms |
| Max tick | 33.50 ms | 100.25 ms |
| Missed the 33.3 ms deadline | 1 of 107,160 | 11 of 107,130 |
| Snapshot gap p50 / p99 / worst | 66 / 79 / 156 ms | 66 / 80 / 184 ms |
| Server CPU | 35% of one core | 43% |
| Memory | 294.9 MB at the start, 298.3 MB from minute 9 to the end (flat for 51 minutes) | 274 MB at the start, 290 MB at the end, flat at 284 MB for most of the hour |
| Out / in | 9.88 MB/s / 447 KB/s | 10.08 MB/s / 420 KB/s |
| In the window | 7,739 deaths, 41,917 abilities, 119,725 pack moves, 10,778 recalls, 2,650 dungeon entries, 150,316 Market and shop requests | 8,992 deaths, 250,182 abilities, 112,607 pack moves, 9,727 recalls, 1,585 dungeon entries, 141,359 Market and shop requests |

**Run 2 is the result: every budget met for the whole hour, with all 1,000 players in.**

Run 1 is kept because it is less clean. During it, test builds and the class measurement runs
were using the same four cores (at low priority); its slow ticks and its higher mean are most
likely from that, but this is not proven. 60 of its 1,000 logins were turned away; the load
tool did not yet record why, and 60 residents were still in play, filling the world's 1,000
places. The tool now records the reason for every refusal (run 2 had none).

Memory did not grow without bound in either run: it rises while the world fills in the first
minutes and then stays flat. A 24-hour soak was not run: this machine is a shared build machine
and a day-long run would block all other work on it. It is the next test to run on a dedicated
machine (commands in section 6).

## 5. Limits of these tests

- **Same machine**: the bots ran on the same four cores as the server.
- **Not exercised by the bots**: world transfers (moving to another world), pets (hatching,
  feeding), crafting stations. These run in the same kernel step and are covered by the
  kernel tests, but not under networked load.
- **24-hour soak**: not run (see section 4). The 60-minute run is what was measured; a
  24-hour run should be the first job on a dedicated test machine.
- **One world at a time**: two worlds on one machine (the 2,000 a machine target) were not run
  together. At 38% of one core and 284 MB for 1,000 players, two should fit on four cores; that
  is a projection, not a measurement.
- **The AI-filled worst case** (§1) is still 37 ms a step, because 1,000 AI players thinking on
  the server cost about 27 ms. That does not happen in production (residents give up their
  seats to players), but it is why `load_report` in `stress.rs` still shows more than 33 ms at
  1,000 AI players.
- Bandwidth is the server's own count of bytes written to sockets on the loopback interface;
  TCP and WebSocket framing overhead on a real network adds a few percent.

## 6. How to rerun

```
cargo build --release -p lw-server -p lw-bots
# a fresh world each time
target/release/server --port 7801 --data /tmp/lr/data --worlds /tmp/lr/worlds.cfg \
    --web web --content content --seed 42 --mature &
sleep 30
target/release/bots --host 127.0.0.1:7801 --count 1000 --seconds 120 --ramp 50 --threads 2 \
    --json results.jsonl
```

`bots` prints PASS or FAIL against each budget and exits 1 on a FAIL. The kernel profile:
`cargo test --release -p lw-kernel --features profile --test stress profile_phases -- --ignored --nocapture`.

## 7. Save cost by accounts held (SEC-11, 2026-12-19)

Every 20 s the tick builds the save text of every account the world holds, and a world never
lets go of an account it has held (only a hand-over moves one), so the count grows with every
player who ever played there. Measured with `save_cost_by_accounts_held` (server, ignored;
`cargo test --profile ci-test -p lw-server save_cost -- --ignored --nocapture`): two characters
an account, each with a full pack and 120 bank items (about 2.4 KB a character). This 4-core box
was shared with two other builds and a soak (load about 8), so the times are high, but the
shape is what matters:

| Accounts held | Characters | Tick before (ms) | Tick after (ms) | Text (MB) | Saver compare (ms) |
|---|---|---|---|---|---|
| 250 | 500 | 9.5 | 8.8 | 1.2 | 0.1 |
| 500 | 1,000 | 24.3 | 16.8 | 2.4 | 0.4 |
| 1,000 | 2,000 | 61.6 | 33.2 | 4.8 | 0.7 |
| 2,000 | 4,000 | 214.5 | 71.4 | 9.7 | 2.2 |
| 4,000 | 8,000 | 1,156.6 | 153.1 | 19.4 | 5.2 |

- **Before**: `account_text` was called for each account, and each call walked every character
  loaded here (`Owners::mine`): the save grew with the square of the accounts held, about 1.2 s
  of one tick every 20 s at 4,000 accounts. Fixed: `account_texts` groups the characters by
  account in one pass (same texts, test `grouped_save_texts_match_one_by_one`); also used by a
  hand-over's batch.
- **Left, linear**: about 17 us a character (building and formatting its line), every 20 s: one
  tick of about 33 ms per 1,000 accounts on this loaded box. With a few hundred accounts (today)
  it is under one tick budget. The next step when a world holds thousands, measured first on the
  VPS: rebuild only the accounts whose characters changed since the last save (per-character
  revisions), or let go of accounts idle for days. Not done now: missing one source of change
  would lose a save, so it needs its own review.
- **Memory**: the saver keeps the last text of every account it wrote (`last`), the same size as
  the text column (about 4.8 MB per 1,000 such accounts), plus one batch in flight.
