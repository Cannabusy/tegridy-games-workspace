# LotL server security and integrity audit (pre-alpha, 2026-12-19)

Scope: crates/protocol, crates/server, crates/kernel as of `6789171` (live build 59817a6 + docs).
Method: code reading only (no build, no tests run: a suite was running on the box). Every
finding names a symbol; line numbers drift. "Guess" marks anything not proven from code.

## 1. Already covered (do not redo)

| Area | What holds | Proof |
|---|---|---|
| Client authority | Client sends intents only; every message ends in a kernel check | docs/server-authority-audit-stab012.md (STAB-012); kernel `hostile_commands_never_crash_or_mint` (kernel.rs) |
| Malformed/duplicated trade requests | Nothing taken, prices checked | economic_integrity.rs `duplicated_and_malformed_market_requests_take_nothing`, `the_price_limit_is_technical_and_checked` |
| Asset paths under abuse | 3 seeds x 3,000 steps, books balanced, no copies | kernel asset_paths.rs (PERSIST-010), stress.rs `extremes_hold` (PERSIST-011) |
| Currency accounting | Every mint/burn named, books reconcile | currency_accounting.rs `every_flow_is_named_and_the_books_reconcile`; currency.tsv "does not reconcile" column |
| Loot bags | Exactly-once pickup, crash/restart/hand-over | bag_persistence.rs (PERSIST-014), server `unopened_loot_bags_survive_a_restart_and_a_failed_handover` |
| Barter substitution | No swap after accept | economic_integrity.rs `a_barter_never_hands_over_a_substitute` (PERSIST-007) |
| Crash atomicity of saves | Journal batch, flush+rename+dir fsync, recovery idempotent | store.rs `commit`/`recover_as`/`write_whole`; server `a_crash_at_any_tick_restores_a_whole_economy`, `repeated_crashes_during_recovery_never_replay_or_duplicate`, `taking_over_from_a_crashed_world_finishes_its_half_written_batch` |
| Claims and hand-over | One claim in flight, race-free new-account claim, two-step hand-over | claims.rs tests (`two_logins_to_one_new_account_one_wins`, `a_stuck_disk_does_not_hold_the_ticks`), game.rs `an_interrupted_handover_keeps_the_account_whole`, `a_handover_cut_short_leaves_the_last_save_in_one_place` (PERSIST-001..003) |
| Duplicate detection | Start-up scan of every save location, quarantine, `--scan-items` | store.rs `instance_ids`/`duplicates_in`, operations.md "Item duplicates" (PERSIST-008) |
| Softcore/permadeath in save window | Saved at once | `a_softcore_death_is_saved_at_once`, `a_permadeath_in_the_tick_the_server_stops_stays_a_death` |
| Timers across downtime | Wall-clock completion | `timers_count_wall_clock_time_while_the_server_is_down` (STAB-010) |
| Save migration | Unknown fields kept, old formats read | persist.rs `saves_survive_new_fields_old_versions_and_round_trips` |
| Latency/jitter/loss/reconnect | 30-300 ms, 0.1-3% loss, 50 reconnects/min: tick unaffected | docs/network-latency-report.md (NET-003 partial) |
| Flood/slow client | 300 msg/s kick; 256 KB skip, 4 MB kick (players only); 4 inputs/tick; 6-input queue; 1% clock credit | net.rs `FLOOD_PER_SECOND`, `SLOW_SKIP/SLOW_KICK`, `INPUTS_PER_TICK`; game.rs `Pilot`, `CLOCK_SLACK` |
| WebSocket parsing | 256-byte message cap, unmasked/fragmented frames close | protocol ws.rs `parse`, net.rs `frames` |
| Logs capped | Every analysis log rotated | persist.rs `rotating`, `capped_logs_rotate_and_keep_their_header` (PERSIST-013) |
| Disk off the tick (claims, friends, bury) | Claims/wants/roster/files and graveyard on side threads | STAB-001/002/004, docs/phase-a-stability.md part 2 |
| 1,000-player memory | Flat after minute 9 over 60 min | docs/performance-1000-report.md section 4 |

Not covered anywhere: connection-level abuse (no net.rs tests at all), account-creation abuse,
character create/delete churn, liveness fencing between worlds, thread-panic behaviour,
backup restore, 24 h soak (NET-004 deferred).

## 2. New findings

### SEC-01 (P0, mint) Character delete/re-create re-mints the starter kit
- Where: `crates/server/src/game.rs` `join` (new-character branch) and `Cmd::Delete`;
  `crates/kernel/src/world.rs` `World::add_character` (pack slot 0 = `item::key(3)`,
  `equip: item::starter(class)`, `inv[POTION] = START_POTIONS`), `World::move_purse`.
- Reasoning: every new visitor character gets a Renegade Keep key (dungeon index 3, tier 4,
  `in_world: false`; `town::key_price` = 5,000 x 4 x 4 = 80,000 units, Shop 120,000;
  economy-baseline-2026-12-18.md lists the key around 91K), three T0 pieces and 5 potions. Nothing records that the account already got
  a kit. Delete needs only "not online"; `SLOTS` = 8 limits concurrent characters, not
  creations. The key is barterable, bankable and Market-listable (`town::shop_catalogue`
  lists keyed dungeons; Vault takes any pack item).
- Reproduction (one account, solo): keep character A. Loop: `C_PLAY PLAY_NEW` class X ->
  in town, `C_TRADE TR_OFFER` the slot-0 key (escrowed) -> disconnect, sign in ->
  `C_DELETE` X (heir A receives X's offers via `move_purse` -> `exchange.hand_over`) ->
  play A -> `TR_ABORT` -> key in A's pack (or barter it to an alt before deleting). Seconds
  per cycle, unbounded. Unverified step: that `Offer` accepts the key's listing code (keys are
  priced by `town::price_in`; the barter route needs no Market at all). The key is not in
  the gold ledger and carries no instance id, so `World::audit`, currency.tsv and items.log
  do not see it (`ledger.minted` counts only the potions).
- Same hole for gold, latent: `forfeit_start_gold` runs only when `!first`, and `first` is
  "no character of this account loaded now", so delete-all-then-create re-pays `start_gold`.
  The knob is 0 today (`tune` test pins it) but is live-tunable up to 100,000 G.
- Fix (keeps Austin's 2026-12-13 rule "starting gold is the account's, once", extended to
  the kit): persist `kit=1` in the account header next to `daily=` (`store::header`/`parse`,
  migrate forward: absent = given if the account has any character or a `deleted.tsv` line);
  a character created on an account with `kit=1` gets no key and forfeits start gold. Leave
  starter gear (needed to play) but consider marking it unsellable later (economy call).
- Test: server test `recreating_a_character_does_not_mint_a_second_starter_key`: create,
  escrow key, delete with heir, create again; count `key(3)` over pack+bank+offers of the
  account == 1; with `start_gold`=100, delete-all + create keeps account gold at 100.

### SEC-02 (P0, data loss) Name collision on import silently erases a character from disk
- Where: `game.rs` `import` (`"... already here under another account; not loaded"`),
  `account_text` (writes only `owners.mine`, i.e. loaded characters), `rename_character`,
  `characters.rs` `Owners::name_taken` (checks only accounts loaded on this world).
- Reasoning: `accounts` is keyed by `name#class` (case-sensitive). If two accounts' files hold
  the same `name#class` and both come to one world, the second import skips that character;
  at the next 20 s save its account file is rewritten without it (saver `last` is empty for
  it, so the text differs and is written). Gone from disk; only items.log remembers its ids.
- Triggers: admin `AD_RENAME` to a name free on this world but used by an account held on
  the other world; legacy characters that kept pre-account names. Low frequency, permanent.
- Fix: in `import`, on any collision import nothing of that account, do not mark it held,
  log loudly, and answer the claim `Failed` (file untouched); make `rename_character` refuse
  names present in any `characters/*.tsv` (read on the claims thread). Longer term key
  `accounts` by `(account, name, class)`.
- Test: two account files each with `Zed` class 1; import both into one Sim; run a save; both
  files still contain a `name=Zed` line and the second account is not held here.

### SEC-03 (P1, duplication risk) A live world can be taken over; it is never fenced
- Where: `claims.rs` `acquire` (takes over when `!store.alive(holder)`), `store.rs`
  `Store::alive` (presence mtime < 12 s), `Store::commit` (silently skips accounts another
  world now holds), `social.rs` `Social::refresh` (presence written through the sidedisk
  queue every 3 s, one in flight, behind friends/mail/clan jobs), `net.rs` worker (`gap >
  STALL` credits the stall to `heard`, so connections survive the pause).
- Reproduction (local, two worlds): X plays on w2. `kill -STOP <w2>` 13 s (or stall w2's
  sidedisk thread: VPS IO stalls of 0.65-1.1 s are documented; the 05:00 `tar czf` of all of
  `data/` is a candidate for longer ones). Sign X in on w1 from a second client ->
  `Got::TookOver`. `kill -CONT <w2>`: client 1 is still playing X on w2 and barters an item to
  Y. w2 saves Y with the item; w2's save of X is dropped by `commit`; w1 holds X with the item.
  One copy in two accounts; the start-up duplicate scan catches only gear ids, not stackables
  or gold.
- Fix: (a) lease self-check: the tick records when its last presence write succeeded (sidedisk
  answers it); if that is older than 6 s, stop applying commands for held accounts until the
  claims thread re-reads their files; (b) the saver returns accounts it refused as "lost" and
  the tick evicts them at once (kick `REFUSED_REPLACED`, drop in-memory state, no save);
  (c) write presence from the claims thread (not behind social jobs) and take over only after
  60 s of staleness. All within "fix reproducible bugs"; no rule changes.
- Test: game test with two Sims sharing a dir: w1 holds X online, w1's presence file removed
  (reads not alive), w2 acquires X; w1's next tick must evict X and apply no command for X;
  item count over both worlds' files == 1.

### SEC-04 (P1, DoS) No connection caps, no handshake deadline, acceptor spins on EMFILE
- Where: `net.rs` `acceptor` (`listener.incoming().flatten()`), `worker` (`SILENT_DROP` only
  for `c.ch.is_some()`), `Conn::http`, `State::Closing`.
- Reasoning: a socket that never sends, sends 1 byte a minute (`MAX_REQUEST` only caps size),
  upgrades to WS and only pings, signs in and idles on the roster, or requests `/status` and
  never reads (Closing waits for a write that never completes) lives forever. No per-IP or
  total cap. With `LimitNOFILE=65535` (setup-vps.sh), one host can hold ~65k sockets: the
  single network worker on the 2-vCPU VPS (`--workers` default cores-1 = 1) does one `read`
  per socket per 12 ms pass, so player snapshots slip; at the fd limit `accept` errors and
  `incoming().flatten()` retries in a tight loop (a core at 100%).
- Repro: `python3 -I -c "import socket,time;s=[socket.create_connection(('127.0.0.1',7801)) for _ in range(20000)];time.sleep(600)"`
  then watch `/status` `net.conns`, worker CPU, `tickMs`, snapshot gaps from `bots`.
- Fix: per-IP cap (8) and total cap (config, default 4,096) at accept; deadlines: Http 10 s,
  Ws without account 30 s, account without character 15 min of silence, Closing 5 s;
  acceptor sleeps 50 ms after an accept error. Needs `peer_addr` in `Conn`.
- Test: net.rs unit test over loopback: an idle socket is closed after the Http deadline;
  the 9th socket from 127.0.0.1 is closed at once; `net.conns` returns to 0.

### SEC-05 (P1, DoS) Sign-in thread: unlimited account creation, quadratic re-read, unbounded `fails`
- Where: `users.rs` `Users::check`, `create`, `refresh`, `fail`; `net.rs` `C_LOGIN` arm.
- Reasoning: (1) `LOGIN_CREATE`/`LOGIN_ANY` with fresh names creates accounts without any
  limit; each appends to users.tsv but `create` does not update `self.stamp`, so the next
  `check` re-reads and re-parses the whole file: O(N) per sign-in, O(N^2) for a creation
  run, all on the single sign-in thread behind an unbounded channel. Each account that plays
  also gets a characters file, is held forever, and is serialised every 20 s (SEC-11).
  (2) `fails` grows by one entry per unknown username and is never pruned; unknown names skip
  PBKDF2, so this is fast (and leaks which names exist by timing). (3) 5 wrong tries a minute
  lock any name; the admin account name is in the public docs/operations.md.
- Fix: set `stamp` after our own append (or read only the appended tail); per-IP creation
  limit (3/hour) plus a global one (60/min); prune `fails` older than `LOCK_SECS` when it
  exceeds 10k and cap it; PBKDF2 against a dummy salt for unknown names; lock per (name, IP).
- Test: users.rs: 2,000 creations do at most 1 full re-read; 200k unknown-name failures
  leave `fails.len()` <= cap; a lock from IP A does not lock IP B.

### SEC-06 (P1, DoS) Unauthorised requests do O(all held characters) work, 120 times a second
- Where: `game.rs` `Cmd::Admin` (calls `online_players` before `admins.has`), `Cmd::Trade`
  with `TR_P_ASK` (calls `online_players` for every ask), `online_players` (iterates every
  character ever loaded here, cloning two Strings each).
- Reasoning: any signed-in player may send `C_ADMIN` or `TR_P_ASK` 4 times a tick
  (`INPUTS_PER_TICK`): 120 scans a second per connection, plus a `stat()` of admins.txt.
  Accounts are free (SEC-05), so a few dozen connections cost a whole tick budget once the
  world has thousands of held characters.
- Fix: resolve the requester with `owners.of.get(&ch)` and check `admins.has` first; for
  `TR_P_ASK` look up both characters by `ch`; 1 ask a second per connection in net.rs.
- Test: Sim with 5,000 held characters: 120 non-admin `C_ADMIN` in one tick add < 1 ms to
  the input phase (tickstats per-kind time), and nothing is built for them.

### SEC-07 (P1, integrity) A panicking side thread leaves a half-alive world that stops saving
- Where: `Cargo.toml` `[profile.release]` (default `panic = "unwind"`); `store.rs`
  `Store::saver` thread; `claims.rs` `work`; `sidedisk.rs`; `net.rs` `worker`;
  `game.rs` save block (`let _ = char_saver.send(...)` ignores a dead saver).
- Reasoning: if the saver panics (or any `expect`/index bug), the world keeps running, players
  keep trading, and every later save is dropped; the loss surfaces at the next restart. A dead
  net worker strands its players (no `Leave`, characters stay "online") and silently drops
  every new socket routed to it (`acceptor` uses `n % workers`). A dead claims thread makes
  every first login hang.
- Fix: a panic hook in `main` that writes the message to slow.log and calls
  `std::process::abort()` (or `panic = "abort"` for the server); treat a failed
  `char_saver.send` as fatal. systemd (`Restart=always`) restarts within 5 s and the
  established contract applies (at most 20 s lost, journal recovery at start).
- Test: run the server binary with a test-only env (`LOTL_PANIC_THREAD=saver`) in a child
  process; assert non-zero exit within 1 s.

### SEC-08 (P1, tick stall) Blocking disk work still on the tick thread
- Where: `characters.rs` `Owners::claim_daily` (rewrites the whole `daily.tsv`, one line per
  account ever seen, on the first login of each UTC day per account), `Owners::bury` (append
  on `Cmd::Delete`), `layouts::request` save/backup (admin), `dev.rs` `LiveStore::save`
  (admin knob), `admin.rs` `NameList::has`/`MuteList::left` (`stat()` per chat line and admin
  request).
- Reasoning: STAB-002 says no blocking disk operations in normal play. After 00:00 UTC every
  returning player's login rewrites a file that grows with the player base; on a stalled disk
  that is the 0.65-1.1 s stop class of server-pause-investigation.md.
- Fix: a `sidedisk::Job::WriteWhole { path, body }` for daily.tsv (the account header already
  carries `daily=`, so a lagging file is safe), deleted.tsv and admin writes; cache the
  admins/mutes file stamp from the claims thread's `Files` job instead of `stat()` per use.
- Test: extend `a_stuck_disk_does_not_hold_the_game`: 100 first-of-day logins and 50 chat
  lines with the side disk stalled 2 s; every tick < 50 ms.

### SEC-09 (P2) The catch-up input step does not follow the kernel's movement rules
- Where: `game.rs` Pilot loop, `c.pos = walk_step(c.pos, input.mv, c.speed(), map)`; kernel
  `world.rs` uses `walk_step(c.pos, status::steer(mv, smask), form::speed(tune.move_speed(c.speed()), form), ..)`.
- Effect: once a second when two or more inputs are queued (lag, or a client that bunches its
  inputs), one step ignores Confused steering, form speed and the live move-speed knob. Not a
  speed hack (credit bounds the count) but a rule divergence the client cannot predict.
- Fix: one kernel function `World::extra_step(ch, mv)` used by both. Test: Confused character
  with 3 queued inputs moves along the rotated direction on the catch-up tick.

### SEC-10 (P2) users.tsv creation race between worlds
- Where: `users.rs` `Users::create` (`map.insert` after append), `refresh` (`or_insert`).
- Two worlds creating the same name inside one refresh window both answer OK; each keeps its
  own hash in memory, so two people control one account key until restart, then the later one
  is locked out of characters it made. Fix: claim the name with an O_EXCL marker
  (`users.d/<name>`), as `Store::claim_new` does, or re-read after append and accept only if
  the first line is ours. Test: two `Users` on one file, interleaved create: exactly one Ok.

### SEC-11 (P2, scaling and memory) Every save serialises every account ever held
- Where: `game.rs` 20 s save block and `handover_start` (`account_text` for all `owners.of`
  accounts, on the tick), `store.rs` saver `last` (full text of every account kept).
- With a 420-slot bank a character's line is several KB; held accounts are never unloaded,
  so tick time every 20 s and resident memory grow with every account that ever played here.
  Fix (later): serialise only accounts whose revisions moved (`inv_rev`, `exchange.rev`,
  pets/workshop revs) and keep a hash, not the text, in `last`. Measure first (section 4).

### SEC-12 (P2, slow leak) Dormancy chunk lists keep stale entries in chunks nobody visits
- Where: `kernel/src/dormancy.rs` `maybe_sleep` (pushes to `by_chunk[chunk]` whenever the
  dormant bit is clear), drained only in `dormancy_prologue` for warm chunks; `wake_range`
  from `retire_realm`, `take_island`, `wake_realm`, `open_pocket`, `close_instance` clears the
  bit but leaves the entry.
- Each realm rebuild or instance cycle adds one stale u32 per monster in never-warm chunks
  (guess: ~15-18k per realm cycle, tens of KB; MB a day, unbounded). Fix: skip the push when
  the monster is already listed (one more bit set) or compact a list when it exceeds twice its
  live dormant count. Test: 50 realm cycles with nobody near; total listed <= monsters.len().

### SEC-13 (P2, recovery) Daily backup is not a consistent snapshot and is never restore-tested
- Where: `deploy/setup-vps.sh` cron: `tar czf ... -C /home/lotl/live data` while the saver
  writes; comment says 14 kept, the command keeps 2; it also tars up to ~240 MB of logs per
  world. A trade's two account files can be captured from different batches, so a restore can
  duplicate or lose the traded item. No restore drill exists (operations.md has none).
- Fix: the saver writes a snapshot of one batch boundary (its `last` map, plus guides/nodes)
  to `backups/<ts>/` on a trigger file read by the claims thread; cron tars that and excludes
  logs; a weekly drill untars into /tmp and runs `server --scan-items --data` and a start on a
  spare port. Test: saver test: a snapshot taken during a stream of batches equals exactly one
  batch. (Retention numbers are ops policy: confirm with the lead, not Austin.)

## 3. The VPS memory curve (168->183 MB, 187->204 MB in one hour, 0 players)

- "monsters" in `/status` is `world.monsters.len()`: a slab laid out at start (realm blocks
  `block_cap` = n + n/4 + 16, fixed instance blocks, `world.rs` `lay_block`, `open_pocket`).
  It does not grow with time; it differs between the worlds because each start picks seats
  from 150-200 and `WorldConfig::for_seats` sizes the map from seats. Only boss adds can push
  (`world.rs` add spawning reuses a fallen add's slot first; adds never sleep, so they always
  free themselves) and the one event-boss slot is reused. Bounded.
- Searched and bounded: chat log (64), `items.log` events (8,192), watch flags, Market
  trades/egg fills (drained each second), per-character fills (`RECENT_FILLS` = 20), Market
  books (offer slots), `nodes_taken` (pruned to live realm seeds), `helped`/`dealt`, barter
  asks, server per-ch maps (`pilots`, `links`, `layout_sent`, `place_sent`; bounded by seats).
- Grows by design, resets: `market_log::Stats` keeps every trade's (price, qty) for the 1 d
  window (and 1 h, 5 m): a sawtooth with a 24 h period, size = resident trades a day x 16 B x 3.
- Grows without bound but slowly: SEC-12 (dormancy lists), SEC-11 (held accounts), SEC-05
  `fails` (only under attack).
- Verdict (guess, needs the soak): with 0 players nothing found grows at 15 MB/h for long.
  The likeliest explanation is warm-up after the release restart (Market books and Stats
  filling from resident trading, dormancy/grid vectors sizing, and glibc arenas: each realm
  rebuild allocates a whole island on a fresh `std::thread::spawn` thread, whose arena keeps
  its pages; glibc allows up to 8 x cores arenas, so this plateaus). The 1,000-player run
  rose for 9 minutes then stayed flat for 51 (performance-1000-report.md). Decide from the
  soak: slope after hour 6 < 1 MB/h is warm-up; a steady slope is a leak. A cheap A/B on the
  VPS needs no code: `Environment=MALLOC_ARENA_MAX=2` in the unit for one release.

## 4. Recommended fix order (all "fix a reproducible bug / add missing validation")

1. SEC-02 import collision: refuse the account instead of dropping a character (P0 loss).
2. SEC-01 starter kit once per account (`kit=` header, forfeit key and start gold) (P0 mint).
3. SEC-07 abort on any thread panic; fatal on dead saver (P1 silent loss).
4. SEC-04 connection caps, handshake deadlines, acceptor back-off (P1 DoS).
5. SEC-05 sign-in thread: stamp after append, creation limits, bounded `fails` (P1 DoS).
6. SEC-06 authorise before scanning; TR_P_ASK by ch, 1/s (P1 DoS).
7. SEC-03 lease self-check + evict on "lost" + presence off the social queue (P1 dupe).
8. SEC-08 daily.tsv, deleted.tsv, admin writes to the side disk (P1 stalls).
9. SEC-12 dormancy list dedupe (P2 leak).
10. SEC-09 shared catch-up step (P2 rules).
Then SEC-10, SEC-13, SEC-11 (measure first). Each fix: PROTOCOL bump only if the wire changes
(none of the above needs one; SEC-04/05 only close sockets and refuse with existing codes).

## 5. Local 24 h soak plan (this 4-core box, after the running test suite finishes)

Build (outside /mnt/project-files, nothing else building):
```
export CARGO_TARGET_DIR=/tmp/soak-target T=/tmp/soak-target/release
cd /home/user/tegridy-games-workspace/LotL
cargo build --release -p lw-server -p lw-bots
mkdir -p /tmp/soak/run /tmp/soak/samples && cp deploy/server.args /tmp/soak/run/
printf 'Local | Soak 1 | :7801 | 150-200 |\nLocal | Soak 2 | :7802 | 150-200 |\n' > /tmp/soak/worlds.cfg
```
Run like the VPS (live flags via server.args in the working dir, `--mature`, no `--free-gold`):
```
cd /tmp/soak/run && nohup $T/server --port 7801 --seats 150 --mature \
  --data /tmp/soak/data --worlds /tmp/soak/worlds.cfg \
  --web /home/user/tegridy-games-workspace/LotL/web --content /home/user/tegridy-games-workspace/LotL/content \
  > /tmp/soak/server.out 2>&1 &
```
Phases (bots and server share the box: `nice -n 10` the bots, `--threads 2`):
- h0-h2: 0 bots (reproduces the VPS curve: residents only).
- h2-h22: `nice -n 10 $T/bots --host 127.0.0.1:7801 --count 150 --seconds 72000 --threads 2 --rtt 90 --jitter 10 --loss 0.5 --drops 30 --json /tmp/soak/samples/bots.jsonl`
- every 30 min from h2: `$T/bots --host 127.0.0.1:7802 --count 20 --seconds 60 --json ...`
  (same `bot0..19` names: forces 20 hand-overs each way per cycle).
- h8: crash drill: `kill -9` the child world, then the main; restart; check the start log for
  "finished an interrupted save", `--scan-items` exit 0, bots reconnect.
- h12: backup/restore drill: `tar czf /tmp/soak/b.tgz -C /tmp/soak data`; untar to
  /tmp/soak/restore; `$T/server --scan-items --data /tmp/soak/restore/data` must exit 0;
  start it on :7811 for 2 min and check every account loads.
- h22-h24: 0 bots again (does memory come back down or hold).

Sample every 60 s into /tmp/soak/samples/*.tsv (one line per world process):
```
for p in $(pgrep -f "$T/server"); do
  printf '%s\t%s\t%s\t%s\t%s\n' "$(date +%s)" "$p" \
    "$(awk '/VmRSS|VmHWM/{printf "%s ",$2}' /proc/$p/status)" \
    "$(ls /proc/$p/fd | wc -l)" "$(ls /proc/$p/task | wc -l)"; done >> /tmp/soak/samples/proc.tsv
curl -s 127.0.0.1:7801/status >> /tmp/soak/samples/status1.jsonl; echo >> /tmp/soak/samples/status1.jsonl
curl -s 127.0.0.1:7802/status >> /tmp/soak/samples/status2.jsonl; echo >> /tmp/soak/samples/status2.jsonl
```
Hourly: `du -s /tmp/soak/data/*` (logs and saves), `$T/server --scan-items --data /tmp/soak/data`,
last line of each world's `currency.tsv` (the "does not reconcile" columns), `grep -c DUPLICATE`
items.log, `grep -ci panic /tmp/soak/server.out`, line count of `market-trades.tsv` (sizes the
Stats 1 d window), tail of slow.log and tickstats.log.

Budgets (fail the soak if any is missed):
| Measure | Budget | Source |
|---|---|---|
| RSS slope per world after h6 | < 1 MB/h; h24 RSS within 10% of h6 | this audit (section 3) |
| fds, threads per world | flat +-5 after h1 (bots at steady count) | SEC-04 |
| Tick (150 bots, this box) | mean < 8 ms, p99 < 12 ms, none > 250 ms outside the h8 drill | network-latency-report.md (p99 10.25 ms at 200 bots) |
| Snapshot gap p99 | < 150 ms at 0.5% loss | ENGINE-RULES `GAP_P99_MS` |
| Duplicates, unreconciled gold | 0 every hour | `--scan-items`, currency.tsv |
| Hand-overs | every `bot0..19` cycle completes; no "kept here" lines | server.out |
| Crash drill | recover, scan 0, all bots back within 60 s | store.rs `recover` |
| Disk | logs within the operations.md caps (about 242 MB/world) | PERSIST-013 |
| Panics, kicks | 0 panics; `net.kicked` only from drops | server.out, /status |

Report: one table per budget in docs/ (soak report), raw samples under docs/results/, register
NET-004 row with evidence; the VPS version (production hardware) still owes NET-004.
