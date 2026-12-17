# Server pauses of 0.65-1.1 s in "status+friends" (S49, 2026-12-15)

**2026-12-17 follow-up.** Release run 50019712987 (live ba074d2) printed these same four lines
again (ticks 1,016,820 and 311,580). They are not new: they carry no "(of which friends N)",
which every build since the S49 fix writes, and they are the exact lines in the table below.
`slow.log` is never cleared by a release, so its tail keeps showing them. No slow tick has been
logged since the fix. To stop this misleading again, the server now writes
`started build <commit> at unix <t>` when it starts and puts `unix <t>` at the start of every
slow line (game.rs).

## 2026-12-17: PB-01 / STAB-015, the "freezes with 11-14 players" and tick diagnostics

Austin's private beta directive (§1) asked for the live freezes "of 0.6-1 s with only 11-14
connected players" to be reproduced, instrumented and fixed.

**What those freezes were.** The only evidence was the four lines that release run
50059092736's health step printed from `slow.log`. They are the STAB-001 lines of 2026-12-15
(table below, same ticks, no `unix` stamp, no `(of which friends N)`), fixed by 44f1e41. Both
worlds' `slow.log` held nothing after them but the start lines of 236f3de, f617352 and
843f307. Their "11 players" and "14 players" were never people online either: the line printed
`accounts.len()`, the characters this world holds (saved and online), which is why the world
with nobody on said 0. The reviewer's ops report (14:08 UTC, 8ddac4a up 42 min, 0 players)
found 75,150 ticks a world, p99.9 about 9.5 ms, max 31-33 ms, 0 ticks over 50 ms; human play
over the previous 72 h was about 30 minutes in all. So no freeze since the S49 fix has been
seen on the test server, and there has been very little human play to see one in.

**Diagnostics (STAB-015, always on, aggregates only).** `crates/server/src/tickstats.rs`:

- every tick's whole work (all nine phases: input, sim, brains, frame, status, social, save,
  logs, handover) and the gap between tick starts (what a player feels) go into histograms;
  p50/p95/p99/p99.9/max and counts at 50/100/250/500 ms and over;
- since the start on `/status` (`ticks`), and the last finished five minutes (`ticks5m`);
  `/status` is public, so a browser reads the live numbers without SSH;
- `data/tickstats.log`: one line per five minutes per world with those numbers, each phase's
  worst, players online, residents, monsters, connections, snapshots skipped, kicks, KB/s out,
  machine CPU busy / iowait / steal, the process's CPU, pressure stalls (cpu, io, memory) where
  the kernel has them, how often the game thread waited for a CPU (involuntary context
  switches), memory and load, and the commands handled by kind (count, total ms, worst tick).
  1 MB, two old files (3 MB a world);
- `slow.log` now logs ticks with 50 ms of work or a 100 ms gap (was 100/250), with the nine
  phases, players online (`visitors_online`) and what the tick did: commands by kind with their
  time (the live editor's ops are their own kind, `edit`), the save batch, the social refresh,
  economy and Market lines, instances opened in the step;
- `tools/ops-report.sh` (reviewer's read-only pull) prints `tickstats.log` with its header and
  the new 50/100 ms counts.

Cost: a few additions per tick and six small `/proc` reads every five minutes.

**Measurements (this build machine: a 4-vCPU Firecracker VM, about 2x slower per tick than
the VPS; server pinned to 2 CPUs like the KVM 2, bots on the other 2).** Two worlds with the
live `server.args`, 192 and 169 residents, 102,973 monsters each:

| Run | Ticks | Work p50 / p95 / p99 / p99.9 / max | Gap p99 / p99.9 / max | Work >=50 / 100 / 250 / 500 | Gap >=100 / 250 / 500 |
|---|---:|---|---|---|---|
| 15 min, 14 + 4 clients at 70 ms +-10 ms, cuts 2/h, world 1 | 28,829 | 8.3 / 11 / 14 / 19 / 97 | 35 / 39 / 101 | 2 / 0 / 0 / 0 | 1 / 0 / 0 |
| same, world 2 | 28,829 | 8.0 / 11 / 13 / 20 / 72 | 35 / 39 / 75 | 2 / 0 / 0 / 0 | 0 / 0 / 0 |
| same, the 10 minutes after the first five, both worlds | 36,000 | 8.0-8.5 / 11-12 / 13 / 17-20 / 34 | 35 / 36-38 / 49 | 0 / 0 / 0 / 0 | 0 / 0 / 0 |

The ticks over 50 ms in the first five minutes are tick 31 of every start (a one-off sim
warm-up, 63-97 ms) and one tick in each world in the same second (frame 30-54 ms, nothing
handled that tick), when four clients switched worlds and a new process started on the machine.
Two processes slowed together in the same second is the machine, not a code path; the same was
seen twice earlier in the session when a third server or a build ran on the same cores.

Felt by the clients (bots measure it): snapshot gap p99 78 ms (15 a second, so 66 ms is
normal), worst 118-124 ms; input to acknowledgement p99 151 ms at a 70 ms round trip; portal
to inside p99 167 ms. With 0.5% segment loss (4 min, 14 clients): input to acknowledgement p99
333 ms, max 539 ms while server ticks stayed at p99 14.5 ms. **A player on a lossy connection
feels sub-second hitches that are TCP retransmissions, not server stalls.**

Each suspected path, measured:

- Live editing (`layouts.rs` `editing_cost_on_a_full_world`, ignored test): a realm place edit
  re-laid at its 40 sites, worst of 6 edits/undos 7.4 ms (10.2 ms rerun after merging EDIT-010); its save 0.2-0.3 ms; a dungeon edit 0.3-0.4 ms.
- Login bursts: 60 logins at once on a quiet machine, no tick over 50 ms. Logins measured 3-15
  ms each only while other work (a build, a third world process) shared the two CPUs; alone,
  0.3 ms mean, 2.9 ms worst. STAB-014's 110-160 ms join ticks came from persist-suite, which
  runs the bots and the server on the same cores.
- Commands in the 15-minute run (per five minutes): inputs ~20,000-26,000 at 37-61 ms in all,
  worst tick 2.5 ms; roster 16 at 2.9 ms worst; join 16 at 1.8 ms worst; Market and shop 32-131.
- Save snapshot, status, social, logs, handover: worst 6 ms in any tick.

**Synthetic versus live.** The 1,000-player test (performance-1000-report.md) ran one world on
four cores. The VPS runs two worlds on two vCPUs, shared with the host (steal). And a world now
costs more at rest: since dungeon expansion (DUNG-001) a world has ~89,000-103,000 monsters
(31,000 on 12-15), and the frame phase walks every one each tick, so an empty world's tick is
4-4.6 ms on the VPS (0.6 ms on 12-11; 6-8 ms on this machine). That is well inside the 33 ms
budget and no freeze, but it is most of the work, and the first thing to shrink if capacity
or contention ever matters (not changed: no measured stall comes from it).

**No code path stall was reproduced, so nothing was "fixed" beyond the diagnostics and the
players count.** The remaining unknown is the VPS under real play; the new lines will name a
stall's phase, what the tick did, and whether the machine (steal, pressure, preemption) or our
code took the time.

Austin's P0 (directive of 2026-12-15 19:33 UTC): reproduce the pauses, find the cause before
any fix, and make sure social systems cannot block the simulation thread.

## What the test server logged

The release of fdbfb36 (GitHub Actions run 49576232081) printed both worlds' `slow.log`
before restarting them:

| World | Tick | Work | status+friends | Players | Monsters |
|---|---|---|---|---|---|
| main | 1,016,820 | 651 ms | 649 ms | 11 | 31,013 |
| main | 311,580 | 1,087 ms | 1,085 ms | 14 | 26,706 |
| us-north-east-2 | 1,016,820 | 666 ms | 664 ms | 0 | 31,009 |
| us-north-east-2 | 311,580 | 1,047 ms | 1,045 ms | 0 | 31,009 |

Every other phase took 0-2 ms in those ticks. These are the only slow ticks in both files.

## Findings, in order

1. **Two separate processes stopped at the same tick for almost the same time.** Each world
   is its own process (`main.rs` starts the others with `--child`); they start together and
   tick at 30 Hz, so their tick numbers line up. Something shared by the whole machine stopped
   both at once.
2. **The world with nobody on stopped as long as the one with 11-14 players.** So it is not
   per-player work: not account lookups, not the friends lists, not the minimap mates.
3. **Both ticks are multiples of 90** (every 3 s at 30 Hz): the ticks of the full friends and
   clans refresh, the only ticks where the game thread *writes* a file (this world's
   presence file), besides reading the presence, mail and clans folders.
4. **The work itself is tiny.** Measured here (`dev.rs` `pause_probe`, `cargo test --release
   -p lw-server pause_probe -- --ignored --nocapture`): the status document's live-tuning
   check 0.000 ms, a content rebuild 0.4 ms, an ended boost 0.6 ms, another world's tuning
   change 0.7 ms, friends + clans mail + refresh for 50 players 0.13 ms.
5. **Locks are not it.** The phase takes two in-process locks (status text, chat log) that
   the network threads hold only to copy bytes in memory, and a lock in one process cannot
   stop the other.
6. **What the two worlds share is the disk**, and the presence folder in particular. The
   saver threads write every account with `fsync` (every 20 s, `store.rs` `write_whole`), and
   on the VPS a slow journal commit or storage hiccup makes any write on the same file system
   wait. A small file write on the game thread then waits with it.

**Cause**: the friends, whispers and clans code did its file reads and writes on the game
thread (presence write and folder read every 3 s, mail folders every 0.5 s, clans folder
every 3 s and on every clan command, friends and ignore lists on first use, list saves and
outgoing whispers on request). When the disk stalls, the tick stalls.

Not reproducible here as a disk stall: this machine's disk answers a small write in 0.3 ms
(p99 1.5 ms, max 2.3 ms) even with 4 MB fsync'd writes running beside it. What is reproduced
is the mechanism and the fix: a test stops the disk thread for 2 s and checks that the game
keeps going.

## Fix (off the game thread, no change to what players see)

`crates/server/src/sidedisk.rs`: a thread for the friends and one for the clans that do all
their file work. The game thread hands over writes (whole files, written to a temporary and
renamed, in order) and asks for reads (presence, mail, the clans folder, a list for someone
who just came on); the answers are picked up on a later refresh, never waited for. One read
of each kind is in flight at a time, so a stuck disk queues nothing up.

What changes, in effect:
- whispers and clan lines from another world arrive up to 0.5 s later than before;
- a friends list shows up one refresh (3 s at most) after joining, as it is read meanwhile;
- clan commands work on the clans as of the last scan (at most 3 s old) instead of reading
  the folder on the spot; a clan changed here is never overwritten by an older scan;
- the presence file is now written whole and renamed, so another world never reads half.

Still read on the spot, on a request only: the account-name check of `/add` and `/ignore`
(`users.tsv`), an admin rename, and a list asked for in the moment between joining and its
preload arriving.

Other disk reads left on the game thread (not social, and not seen in any slow tick): the
handover `wants` folder (every 0.5 s), the restart and update files (every 1 s) and the
tuning file's modified time (every 1 s). Candidates for the same treatment if a slow tick
ever shows them.

The slow-tick line now also says how much of status+friends was the friends part
(`(of which friends N)`), so the next pause, if any, names itself.

Tests: `social.rs` `friends_and_whispers_between_worlds`, `a_stuck_disk_does_not_hold_the_game`
(20 refreshes with the disk stopped for 2 s take under 200 ms); `clans.rs` existing test.

## Phase A follow-up (S57, 2026-12-16)

The account claim, take-over and hand-over, the hand-over requests listing, roster reads and
the restart, update and tuning files moved off the tick thread too (`claims.rs`; claim pending
until the claims thread confirms the file is on disk; hand-over in two steps with no wait). See
[phase-a-stability.md](phase-a-stability.md) part 2.
