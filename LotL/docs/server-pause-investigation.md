# Server pauses of 0.65-1.1 s in "status+friends" (S49, 2026-12-15)

**2026-12-17 follow-up.** Release run 50019712987 (live ba074d2) printed these same four lines
again (ticks 1,016,820 and 311,580). They are not new: they carry no "(of which friends N)",
which every build since the S49 fix writes, and they are the exact lines in the table below.
`slow.log` is never cleared by a release, so its tail keeps showing them. No slow tick has been
logged since the fix. To stop this misleading again, the server now writes
`started build <commit> at unix <t>` when it starts and puts `unix <t>` at the start of every
slow line (game.rs).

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
