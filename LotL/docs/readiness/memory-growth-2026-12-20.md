# Server memory growth (MEM, 2026-12-20)

Asked by the readiness lead after GitHub soak run 50530069752 (readiness report section 7):
the main world, with 150 bots (`--rtt 90 --jitter 10 --loss 0.5 --drops 30`), went from 142 to
287 MB RSS in about 3.7 h (about 20 MB/h); the child world grew 4-7 MB/h; the live VPS on
59817a6 with 0 players grew about 15 MB/h. The budget is under 1 MB/h after warm-up. The earlier
guess (audit-server-security-2026-12-19.md section 3) was warm-up plus glibc arenas.

**Result.** Two causes, both in how memory went back to the allocator, neither a leak of game
data. Both are fixed on branch `prr-mem` (MEM-01, MEM-02). After the fixes the RSS of a world
follows the bytes in use, and what is still in use grows only through bounded structures warming
up. No wire, kernel, gameplay or economy change; no ops step; it needs a release (server binary).

## 1. Method

- Same 4-core box for every run, two worlds per server as in `tools/soak.sh` (main `--seats 150
  --mature`, child `150-200`), each tree's own `deploy/server.args`, fresh data folder. Bots: 150,
  `--rtt 90 --jitter 10 --loss 0.5`, with or without `--drops 30`. The child world gets no bots,
  so it is the residents-only phase in every run. RSS sampled every 30 s.
- Candidate = main at 9c76784 (before) and with MEM-01 + MEM-02 (after); live = 59817a6 (worktree
  built with its own bots). Runs of the same round ran side by side (`nice`), so they shared the
  same box conditions.
- What grows: glibc `malloc_info` every 5 minutes through gdb (heap size, free bytes inside the
  heap, mapped bytes, bytes in use), so RSS could be split into "in use" and "kept free". Big
  allocations (256 KB and up) traced with an `LD_PRELOAD` shim that logs a backtrace; live heap by
  call site with a sampling `LD_PRELOAD` heap profiler (one sample per 128 KB allocated, live
  samples written by stack every 5-10 minutes, diffed over time). The shims were investigation
  tools in a scratch folder, not part of the game. valgrind was not needed: the shims ran at full
  speed with 150 bots.
- A/B of allocator settings without code: `MALLOC_ARENA_MAX=2`, `MALLOC_MMAP_THRESHOLD_=262144`,
  and `malloc_trim(0)` called through gdb on running servers.

## 2. What the measurements showed

**Bytes in use stay flat; RSS grows with free memory the heap keeps.** Candidate before the fix,
drops run, 99 minutes, main world: in use 205 -> 189 MB while the heap's free bytes went 15 -> 97
MB and RSS 164 -> 245 MB. Live 59817a6, same run: in use 203 -> 194 MB, free 10 -> 83 MB, RSS
160 -> 236 MB. `malloc_trim(0)` on the 48-minute servers of the first round gave back 51 MB
(candidate, 228 -> 177 MB) and 73 MB (live, 267 -> 194 MB) at once.

**Cause 1, the join burst (MEM-01).** Every join writes the welcome and `S_REALMS` (about 250 KB
each: both carry every camp) into the connection's send buffer, which grew to about 495 KB and
kept that room for as long as the connection lived. The trace: every recurring big allocation in
a 15-minute churn run was `ws::write_frame <- net::worker` at 495 KB, 1,094 of them; nothing else
recurred. The heap profile: 54 MB live in those buffers for 150 bots (about 74 MB by count), so a
1,000-player world would hold about 0.5 GB just for that. With reconnect churn each cut freed one
such block in its worker's heap and the next join cut a new one, leaving holes.

**Cause 2, glibc's moving mmap threshold (MEM-02).** When no free room in a heap fits a block of
128 KB or more, glibc maps it on its own and unmaps it when freed; but the first time such a block
is freed it raises that threshold to the block's size (up to 32 MB) and the trim threshold to
twice that, for good. A world frees
multi-MB blocks in its first half hour (grid and dormancy growth, event and instance carving), so
afterwards large short-lived blocks come from the heaps and the freed room stays resident. Seen as
a +10-14 MB RSS step in every world, residents-only ones too, at about 30 minutes (when the first
world event ends) with bytes in use unchanged (heap profile: +0.4 MB across the step), and again
at about 85-95 minutes in the before and live children. It also turns cause 1's holes into kept
memory.

**Allocator A/B, drops runs, MB at 38 minutes (second round, side by side):**

| Build | Main world | Child world | 30-min step |
|---|---|---|---|
| before + `MALLOC_ARENA_MAX=2` | 191 (+68 from start) | 138 (+15) | yes |
| MEM-01 only | 148 (+24) | 122 (+12) | yes |
| MEM-01 + `MALLOC_ARENA_MAX=2` | 145 (+19) | 138 (+15) | yes |
| MEM-01 + mmap threshold 256 KB (= MEM-02) | 134 (+11) | 128 (+5) | no |

`MALLOC_ARENA_MAX=2` does not help (arena count stayed 25-30 in every run; arenas were not the
problem). MEM-01 removes the held buffers; MEM-02 removes the retention.

## 3. Final A/B (at least 60 minutes)

MB/h of RSS fitted from minute 10 to the end, and over the last 40 minutes (in brackets).
Round C ran 99 minutes, four servers side by side; the "bots, no drops" rows for before and live
come from round A (46 minutes, cut before the trim test), when those two ran side by side.

| Phase | Candidate before | Candidate after | Live 59817a6 |
|---|---|---|---|
| Residents only (child world) | +15.9 (+17.0); 126 -> 148 MB | +4.9 (+3.1); 110 -> 116 MB (second run +5.0 (+2.8)) | +13.6 (+13.4); 111 -> 129 MB |
| 150 bots, no drops (main) | +30.6 (+28.4) over 46 min; 160 -> 173 MB | +6.5 (+3.5); 130 -> 138 MB | +36.5 (+33.3) over 46 min; 179 -> 196 MB |
| 150 bots, `--drops 30` (main) | +26.4 (+12.6); 202 -> 241 MB | **+0.2 (0.0)**; 131 -> 131 MB | +24.0 (+5.8); 204 -> 237 MB |

Absolute RSS of the main world with drops after 99 minutes: 241 MB before, 131 MB after, 237 MB
live. After the fix RSS tracks the bytes in use (heap free bytes stay at 3-4 MB in every after
run, against 22-97 MB before).

**Does it flatten?** A third after-fix run with drops went 170 minutes (main 89k monsters, so a
lower base). RSS fitted per hour, main / child: minutes 10-60 +9.5 / +6.5 MB/h, 60-120 +2.8 /
+3.0, 120-170 +1.4-1.5 / +1.4 (main 116 -> 127 MB, child 110 -> 118 MB; heap free bytes 3-5 MB
throughout). The rate halves each hour, as the grid buckets in section 4 fill; it is not yet
under 1 MB/h at hour 3, so the 24 h GitHub soak on the fixed build is what proves the budget.
Before the fix the main world was still at +12.6 MB/h in its second hour, and the soak saw
20 MB/h over 3.7 h.

## 4. Classification

What is still in use after the fixes grows by about 7 MB in the first 99 minutes of a world (in
use 127 -> 134 MB in residents-only children, 149 -> 158 MB with bots) and slows down. The heap
profile over 95 minutes puts all of it in the rows below.

| Grower | Kind | Cap | Seen |
|---|---|---|---|
| Connection send buffers (`net.rs` `Conn::out`) | bounded before (connections x 495 KB), now small | `OUT_KEEP` 64 KB of room per connection once drained (MEM-01) | 54-74 MB for 150 bots before; 0.1-0.25 MB after |
| Free memory kept by glibc after its threshold moves | the growth the soak saw; grows with churn and with each big transient block | fixed threshold 256 KB (MEM-02): blocks of 256 KB and up that no free room fits are mapped and unmapped when freed | heap free 15 -> 97 MB before, 4 -> 4 MB after |
| Enemy grid, dormant part (`kernel/grid.rs` `fixed`) | bounded warm-up: a bucket keeps its room after its monsters wake | 2^18 buckets x each bucket's peak; about 13-20 MB if every bucket is ever used (48-80 B a bucket) | 1 -> 6 MB in 95 min (residents world), +2.6 MB in the last 40 min, slowing |
| Enemy grid, rebuilt part (`Grid::rebuild`) | bounded | bucket count clamped at 2^20 (4 B each, two arrays: 8 MB) | +0.75 MB once |
| Dormancy chunk lists (`dormancy.rs`, SEC-12) | bounded | one entry per monster | +0.6 MB |
| Arenas | bounded | 8 x cores by glibc; 25-30 seen, flat | no growth |
| Realm rebuilds, event and instance carving | transient | after MEM-02 mapped and unmapped (child: +10 MB mapped at the event end, back 5 minutes later) | none kept |
| Market: books (offer slots), fills (`RECENT_FILLS` 20 a character), buy limits (characters x things bought; residents never buy), hourly `market_log` totals (taken each hour), 1-day trade stats | bounded / 24 h sawtooth (audit section 3) | by design | under the profiler's resolution in 95 min |
| Sign-in failures and new-account counts (`users.rs` `FAILS_CAP`), refused-request log (`reports.rs` `DENIALS_CAP`), report desk (`RECENT`), chat log (64), `items.log` events (8,192) | capped (SEC-05, OPS-03) | constants named | not seen growing |
| Per-character maps of the game loop (`pilots`, `links`, `layout_sent`, `place_sent`, `last_mates`, social `sent`) | bounded | character slots | in use flat through about 4,500 reconnects an hour |

No unbounded grower of game data was found: bytes in use stayed flat (or fell) through about
7,000 cuts and rejoins in 99 minutes (150 bots, 30 cuts each an hour). The two fixes are in the server process only.

## 5. Fixes

| Id | Commit | What | Test |
|---|---|---|---|
| MEM-01 | fe43648 | `Conn::write` empties a sent buffer through `drained`: room over 64 KB goes back to the allocator whole; steady snapshots reuse one block (no allocation per pass) | `net::tests::a_send_buffer_gives_back_the_join_burst_and_keeps_its_steady_room` |
| MEM-02 | 9c1a55f | `memory::fix_mmap_threshold` at the top of `main`: `mallopt(M_MMAP_THRESHOLD, 256 KB)` from the libc already linked (Linux/glibc only; Windows and musl unchanged). Setting it also stops the trim threshold from moving | `memory::tests::large_blocks_stay_mapped_after_a_bigger_one_is_freed` (in a fresh child process, with a control run that shows the default cuts them from the heap) |

Not done, on purpose: a periodic `malloc_trim` (not needed once RSS tracks use; it would lock
each arena in turn), `MALLOC_ARENA_MAX` (measured, no effect), and shrinking empty grid buckets
(bounded, and it would add allocations to the tick).

## 6. Ops and release

- Needs a release of the server binary (the normal `LotL release` workflow). No env var, no
  systemd change, no root on the VPS, no save or data change.
- Until then the old build keeps growing as it does; a restart resets it. A stopgap without a
  release would be `Environment=MALLOC_MMAP_THRESHOLD_=262144` in the unit (root, MEM-02 only);
  not recommended over releasing.
- The release gate is still the GitHub soak: rerun `tools/soak.sh` on the fixed build. Pass line
  as before: main and child under 1 MB/h after warm-up; expect a few MB in the first hours from
  the grid buckets above.
- Follow-up for the protocol owner (not done, it is a wire change): each join sends every camp
  twice, in the welcome and in the first `S_REALMS`, about 250 KB each; one of them is enough.
  That is about 0.5 MB per join or reconnect.
