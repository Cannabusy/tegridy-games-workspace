# LotL pre-alpha production readiness report

Living report for Austin's 2026-12-19 18:08 UTC directive "Autonomous Pre-Alpha Production
Readiness and Polish Phase" (register PRR-001..012). Updated with every batch; newest status at
the top of each section. The register (`../requirements-register.md`) stays the source of truth
for row statuses; this file is the phase view.

## 1. Baseline (established 2026-12-19 18:30 UTC)

| Item | Value | Evidence |
|---|---|---|
| `main` | 6789171 (docs only after 59817a6) | `git log` |
| Live private build | 59817a6, protocol 146 | release run 50467686423 (success, 08:54 UTC); ops report run 50486904215 prints `build 59817a6` |
| Live flags | `deploy/server.args` at 6789171 (REV-002 .. REV-110: rarity B, Formula D eggs, gather/upgrade/recipe/scrap/kill-ore candidates, divine catalyst, Abyss finale, UT exclusive/rare/homes/forge categories, boss redistribution, forge F1, low forge steps, Bear Daze, Inspired damage, regen-after-hurt, older dungeon loot, fewer drops, market rarity, dungeon coins) | file |
| Pending review or deploy | none: every commit on main up to 59817a6 is live; 6789171 is a register note | release runs |
| Regression suite (local, 4 cores) | `tools/ci_tests.py --full`: 87 binaries, **702 passed, 0 failed, 107 ignored** (ignored = measurement helpers), 370 s run + 83 s build | /tmp log, summarised here |
| Nightly full tests (GitHub) | run 50470131494 at 6789171: success | Actions |
| Live server health (6 h to 12:23 UTC, 0 players) | world :7777 tick p50 4.0 / p95 6.0 / p99 7.0 / max 37 ms, 0 over 50 ms; :7778 p50 4.5 / p95 6.75 / p99 8.0 / max 115 ms, 1 over 100 ms (sim phase, 19 instances opened); host CPU idle 84%, steal 0 | ops report |
| Live memory | RSS 168->183 MB (:7777) and 187->204 MB (:7778) during 1 h with 0 players; cause not yet known (warm-up or leak): soak test below | ops report |
| Human play | about 30 minutes of human play in the 72 h to 2026-12-17; no representative economy telemetry | ops-tools notes |

## 2. Audits done this phase

| Audit | File | Findings |
|---|---|---|
| Server security and integrity | [audit-server-security-2026-12-19.md](audit-server-security-2026-12-19.md) | SEC-01..13 (2 P0, 6 P1, 5 P2) + 24 h soak plan |
| Gameplay consistency | [audit-gameplay-consistency-2026-12-19.md](audit-gameplay-consistency-2026-12-19.md) | GPL-01..18 (12 defects, 6 design questions) |
| New player, ops, distribution | [audit-npe-ops-distribution-2026-12-19.md](audit-npe-ops-distribution-2026-12-19.md) | NPE-01..11, OPS-01..16, DIST-01..11 |

All three were static code reads (no build); each finding is re-verified with a test before it
is fixed.

## 3. Backlog (priority order; dependencies and acceptance criteria)

Status: Open, In progress, Done (commit + test), Decision (in section 5).

| # | ID | Work | Acceptance criteria | Depends | Status |
|---|---|---|---|---|---|
| 1 | SEC-02 | Character import name clash must never drop a character from disk | Test: two accounts with the same name+class; both characters survive a save/reload; the clash is logged | - | Done 349629a |
| 2 | SEC-01 | Delete/re-create must not re-mint the starter key | Test: create, delete, create again: second character has no new key; first-ever character unchanged | - | Done db6d68a (D-PRR-08) |
| 3 | SEC-07 / DIST-02 | Panics are never silent: server aborts on a dead side thread (saver), client and server write a crash log | Test: saver panic ends the process non-zero; client panic writes `crash.log` | - | Done c13515e, 7b9136d |
| 4 | SEC-04/05/06 | Connection caps, handshake deadline, acceptor back-off, sign-in limits, bounded failed-login map, authorize before scanning | Tests per limit; existing net tests pass | - | Done dac2e54, 54254c3, 364f93b, cef6b8f |
| 5 | NPE-01/02 | Softcore death shows the Softcore screen; death texts say what really happens to gear | Client test on the overlay text per mode; strings match `fall_for_good` | - | Done c21985d, b622a24, 64681ed |
| 6 | GPL-01, 05, 06, 09, 11 | Tooltips that disagree with the kernel | Test per tooltip against the kernel number | - | Done except GPL-11 (naming, D-PRR-09) |
| 7 | GPL-02, 03, 04, 08 | Telegraphs: diverging orbs marked as cones, delayed scorch, hard-CC warnings, the 16 bosses with none | Content test: every boss hard-CC attack has a telegraph; scorch hazard delay >= 30 ticks; no damage numbers change | - | Done 13ff4f8, 2597678, f3319e5, 9e6cf6b, 26bb9cf |
| 8 | OPS-01, 03, 04, 05 | No auto-admin on a fresh data folder; refused admin requests logged; readable, longer admin log; dev announcements logged | Server tests | - | Done e1996c4, fee3ce2 |
| 9 | SEC-03 | Fence a paused world whose accounts were taken over | Test with a stale presence file | - | Done 09a4035, a94e335 |
| 10 | SEC-08 | Remaining blocking disk writes off the tick thread | Test or slow.log check | - | Done 7b9223a (live layout save stays on the tick; graveyard read on roster replies found, open) |
| 11 | SOAK | Local 24 h soak (memory, fds, threads, ticks, crash drill, restore drill) per the audit plan | Budgets in the server audit section 5 | 1-4 ideally | In progress: tools/soak.sh + LotL soak workflow (195a9a0); 24 h local run and 5.5 h runner run started 19:29-19:30 UTC |
| 12 | QA-BOTS | Behaviour profiles in `bots`: beginner, casual, experienced, hardcore, gatherer, merchant, completionist, adversarial; lifecycle report | Report: progression bottlenecks, deaths, resource use, gear, failed interactions, unreachable content | - | Done 887a15d, 9159a5d, a30ce2c (qa-agents-2026-12-19.md); findings QA-01..07 |
| 13 | UI-AUDIT | Rendered audit at several resolutions and UI scales: long text, large gold, empty states, full packs | Screenshots + ledger rows in docs/ui/ | 5, 6 | Done aff97b9..5330f56 (ui/readiness-audit-2026-12-19.md): 14 of 17 fixed, UIA-14..16 (S4) open |
| 14 | DIST-03/04/05 | Static CRT on Windows, toolchain pin, `--locked`, visible build string | Release workflow green; exe has no VCRUNTIME import | - | Done: static CRT (.cargo/config.toml), rust-toolchain.toml 1.97.0, --locked release builds with a VCRUNTIME import check, "LotL windows check" workflow, build string on the sign-in screen (debug symbols still open) |
| 15 | DIST-01 | Protocol byte headroom (146 of 255) | Plan + guard test; wire change scheduled with Austin | Decision D-PRR-05 | Decision |
| 16 | NPE-04/05/07/08/09 | First launch on Create account, name rule hint, controls page, danger on portal prompts, gathering hint | Client checks | - | Done (batches 1 and 3): 5b8c9c0, 5282d47, 01a7532 |
| 17 | OPS-06/07/08/10/11/13 | Offline account inspection, item log causes, trade log, ban reasons, maintenance mode, per-account restore tool | Server tests + operations.md | - | Done e2ff1c0, a8ed821, 9444a34, c5516ff, 6b8f7d3, e06e9d4, d3b9e7a (CLI and files; panel buttons would need a protocol bump) |
| 18 | SEC-09/10/12/13 | Catch-up movement rules, users.tsv race, dormancy list dedupe, consistent backups + restore drill | Tests | - | Done 7e91d66, e142cbf, 80941e2, 2e9b531; SEC-11 6c0b81d |

## 4. Fixes implemented

**Batch 1 (2026-12-19, merged to main, not deployed).** 26 commits, no protocol bump, no damage,
drop, price or reward number changed.

| Finding | Fix | Commit | Test |
|---|---|---|---|
| SEC-02 (P0 data loss) | A character name clash on import refuses the account whole and logs it; its file is never rewritten | 349629a | `handover_tests::an_import_name_clash_never_drops_a_character_from_disk` |
| SEC-01 (P0 mint) | Starter key and start gold once per account (`kit=1` in the account file; old files with a character count as had). Also fixed: deleting the last character never rewrote the file, so it came back | db6d68a | `recreating_a_character_does_not_mint_a_second_starter_key` |
| SEC-07 (P1) | Panic on any thread: one line to stderr and capped `crash.log`, then abort (systemd `Restart=always` brings it back); the main world restarts a child world that stops | c13515e | `a_panicking_side_thread_ends_the_process_and_leaves_a_crash_line` |
| SEC-04 (P1 DoS) | 16 connections per address (loopback exempt), 4,096 total (`--conns-per-ip`, `--max-conns`); deadlines for silent sockets; accept back-off; `/status` counters `refused`, `expired` | dac2e54, 54254c3 | `idle_and_excess_sockets_are_closed_and_their_places_given_back` |
| SEC-05 (P1 DoS) | Sign-in reads only the new tail of users.tsv; failures per (name, address), capped; 5 creations an hour per address, 60 a minute in all | 364f93b | `sign_ins_are_bounded_and_locks_are_per_address` |
| SEC-06 (P1 DoS) | Admin requests authorised before any scan; trade asks look up two players, 1 a second | cef6b8f | `unauthorised_requests_build_no_list_of_everyone` |
| OPS-01 (S1) | A missing admins.txt is written naming nobody; existing files untouched; no hard-coded owner name | e1996c4 | `admin::tests::lists_default_persist_and_ignore_case` |
| OPS-03/04/05 | DENIED lines for refused admin/dev requests (rate limited), second-resolution admin.log with op names, 16 MB cap, every dev op logged | fee3ce2 | `admin_lines_are_readable_and_refusals_are_rate_limited`, `every_op_has_a_log_name` |
| NPE-01 (S1) | Softcore deaths show the Softcore screen ("Your pack is lost. Worn gear and level stay") | c21985d | `softcore_death_is_not_for_good`, `death_screen_matches_the_mode` |
| NPE-02 (S1) | Every permadeath text says the gear is destroyed (matches `fall_for_good` and Austin's 2026-12-14 ruling) | b622a24, 64681ed | `death_texts_say_gear_is_destroyed`, `mode_line_says_gear_is_destroyed` |
| NPE-04/05/07 | First launch opens Create account; name hint is the server's `NAME_RULE`; Controls page lists mouse actions and /dps | d4fb226, a93d703, b411688 | front/ui tests |
| DIST-02 (client) | Client `crash.log` (panic, file:line, build, OS, boot steps), 64 KB + one old copy; last `lag.log` kept | 7b9136d | `crash::tests::*` |
| GPL-01/05/06/07/09 | Skull tooltip uses viewer's class; Ballad text follows the world (`--inspired-dmg` sent as bit 2 of the second crafting byte; older clients ignore it); heal +15%/tier; status hover one-liners; ability/class text fixes | d2f5082, 9aa0b92, 5e2aeaa, a55067a, 38158b8 | ui/class tests |
| GPL-02/03/04/08/12 | Cone marks for split orbs; delayed `scorch-mark` device row 108 (append-only, reuses art); hard-CC attacks telegraphed (plus Herald of the Void, missed by the audit); 38 marks on 16 bosses outside dungeons; content report guards it | 2597678, f3319e5, 13ff4f8, 9e6cf6b, 26bb9cf | `every_boss_attack_with_hard_cc_is_telegraphed`, `every_hazard_dropped_on_a_target_warns_before_it_hurts`, `bosses_outside_dungeons_telegraph_their_heavy_attacks` |

Measured effect of the telegraphs (`dungeon_runs`, bot parties): Prime Foundry 49.0 -> 48.5 s,
Last Noon 45.0 s unchanged, Hollow Prison 73% cleared either way, **Overgrown Crypt 99% -> 92%
cleared over 12 seeds** (mostly the solo knight: Mordrake's cone covers more ground and shows
0.67 s ahead instead of 0.8 s). Bots react to marks differently from people: needs human
validation, not a tuning change. `econ_progression` LIVE_HASH re-pinned on purpose (content hash).

Ops-visible changes: a fresh data folder has no admin (the live file exists and is untouched);
new connection and account-creation limits; a panic now restarts the service instead of leaving a
half-alive world.

**Batch 2 (2026-12-19, merged to main, not deployed).** 20 commits; no protocol, save-format or
gameplay change.

| Finding | Fix | Commit | Test / evidence |
|---|---|---|---|
| SEC-03 (P1 dupe) | Account lease (`lease.rs`): a world acts only while its own presence file is fresh; after a lapse it re-reads every held account, lets go of taken ones unsaved and kicks their players; takeover waits 60 s (was 12 s); saver refuses batches from an old lease | 09a4035, a94e335 | `a_world_paused_past_its_lease_lets_go_of_a_taken_account_and_saves_no_copy`; local `kill -STOP` 8 s: lapse logged, whole again 2.0 s later |
| SEC-08 | daily.tsv, deleted.tsv, admin lists, tuning.cfg writes on a disk thread; lists read once a second off the tick | 7b9223a | `a_stuck_disk_does_not_hold_the_ticks_file_work` |
| SEC-12 | Sleeping monsters listed once per chunk, stale entries dropped | 80941e2 | test failed at cycle 11 before (1,742 entries for 1,668 monsters) |
| SEC-09 | Catch-up input step uses the kernel's own `world::walk` | 7e91d66 | `the_catch_up_step_follows_confusion_form_and_the_speed_knob` |
| SEC-10 | Two worlds creating one name: first line in users.tsv wins | e142cbf | `two_worlds_making_one_name_at_once_one_wins` |
| SEC-13 | `deploy/backup.sh`: copy under a cross-process store lock, unpack and `--scan-items` before replacing, keep 2; installed by the next release's crontab | 2e9b531 | `a_backup_under_the_store_lock_holds_whole_batches` (fails at copy 157 without the lock) |
| SEC-11 | Save text built in one pass (was quadratic in accounts held) | 6c0b81d | save build at 1,000 / 2,000 / 4,000 accounts: 61.6 -> 33.2, 214.5 -> 71.4, 1,156.6 -> 153.1 ms |
| PRR-003 | `bots --profile` (beginner, casual, experienced, hardcore, gatherer, merchant, completionist, adversarial, mix; localhost only) + `tools/qa-agents.sh`; kernel `lifecycle.rs` (stations reachable, bounded progression, gatherer-to-Market chain, death and recovery both modes) | 887a15d, 9159a5d, a30ce2c | mixed run 40 bots 492 s: PASS, item scan clean, 0 panics, tick mean 4.1 ms p99 11 ms; adversarial 3,536 hostile messages + 5,874 input floods: no gold or items made, speed capped |
| PRR-005 | Stress fixtures (`gold=`, `fullpack`, `fullbank`, `longnames`, `empty`, `refuse=`); gold past i64 showed -1 (UIA-03); labels K/M/B/T/Q/Qi (UIA-04/10); long names clipped (UIA-01/02/05/17); scrolling social lists (UIA-06/07); chip pips (UIA-08); long chat words (UIA-09); 2560x1080 ran off screen (UIA-11); create screen centred (UIA-12); control hints removed from tooltips and empty states (UIA-13) | aff97b9..5330f56 | 444 shots, 47 screens x 6 sizes; client tests |

**Batch 3 (2026-12-19, merged to main, not deployed).** 15 commits; no protocol bump (new
refusal values only; unknown values read "That did not go through" on older clients).

| Finding | Fix | Commit | Test |
|---|---|---|---|
| OPS-06 | `server --inspect ACCOUNT --data DIR`: offline account view (holder world, last write, ban/mute, characters, gear with instance ids, offers, bags); read-only, never reads passwords | e2ff1c0 | `inspect_shows_an_offline_account_and_never_its_password` |
| OPS-07 | Every item event has a cause and a link (forge old->new id, Market code); bags destroyed with gear now log it; `server --item-history ID` follows an id across worlds, rotated logs, forge and Market | a8ed821, 9444a34 | `every_event_carries_its_cause`, `item_history_follows_an_id_through_the_forge_and_the_market` |
| OPS-08 | Player trades in `trades.tsv` (both sides, ids), own thread, 4 MB + 2 old | c5516ff | `player_trades_are_lines_with_both_sides_and_ids` |
| OPS-10 | Bans/mutes with reason and optional length (`30m/12h/7d/perm`); `bans.tsv` details, `bans.txt` kept for older builds | 6b8f7d3 | `bans_carry_a_reason_and_temporary_ones_end` |
| OPS-11 | Maintenance mode: a `maintenance` file beside users.tsv lets only admins sign in; logged | e06e9d4 | `maintenance_lets_only_admins_in` |
| OPS-13 | `server --restore-account NAME --from BACKUP --data DIR` for stopped worlds, with duplicate-id and journal checks, `.bak` kept, runbook in operations.md | d3b9e7a | `restore_account_checks_the_backup_and_keeps_the_old_file` |
| SEC-08 follow-up | Graveyard read for roster replies moved off the tick | ea9f177 | `the_roster_graveyard_is_read_off_the_tick` |
| QA-02 | Station and service refusals say why ("Not enough Iron Bars", "Station busy", "Pack full", ...) in the existing toast; checks and costs unchanged | 20dd948 | `a_refused_station_job_says_why` |
| NPE-08/09/10 | Dungeon portal prompt shows "Danger N" in the minimap colour; a node without a tool says "Needs Copper Pickaxe (Workbench)"; Iron Ore is one item (tooltip aligned) | 5b8c9c0, 5282d47, 01a7532 | ui/gather/item tests |
| UIA-14/15/16 | Badges inside cells; world list scrolls; Market offer cards "583K/999K" | 9141f89, 4ada715, a9097d2 | client tests + shots |

QA findings (docs/readiness/qa-agents-2026-12-19.md): **QA-01** with default rules (no
server.args) the first pickaxe needs Iron Ore that nothing gives a new account (live is fine:
`--recipe-candidate` makes it 20 herbs); **QA-02** failed station/service requests send no
reason (wire change); **QA-03** too little copper near the start for tier 0-1 bench weapons;
**QA-04** no bot gatherer made its first tool in 8 minutes (about an hour of early fighting for
20 herbs; a Softcore death destroys carried herbs); **QA-05** login gate said "busy" 24 times on
an overloaded host at tick mean 4 ms; **QA-07** the starter key is lost at the first death,
usually before any dungeon. QA-01/03/04/07 are economy or design questions (section 5).

**Memory fix (2026-12-20, merged to main, not deployed).** The GitHub soak run 50530069752
(5.5 h, 150 bots, bad network, hand-overs, crash and restore drills) passed every check except
memory: the main world grew about 20 MB/h. Investigation (docs/readiness/memory-growth-2026-12-20.md):
not leaked game data (in-use memory flat through ~7,000 reconnects) but memory never handed back.

| Finding | Fix | Commit | Test |
|---|---|---|---|
| MEM-01 | Each join writes ~495 KB (welcome + realm list) into the connection's send buffer, which kept it for the connection's life (54-74 MB for 150 bots, ~0.5 GB at 1,000 players); a drained buffer now keeps at most 64 KB | fe43648 | `a_send_buffer_gives_back_the_join_burst_and_keeps_its_steady_room` |
| MEM-02 | glibc's dynamic mmap threshold rose after the first large free, so freed blocks stayed resident; fixed at 256 KB at start (`memory.rs`, `mallopt`, Linux only) | 9c1a55f | `large_blocks_stay_mapped_after_a_bigger_one_is_freed` |

RSS growth, MB/h, 99-minute local A/B runs: residents only 15.9 -> 4.9 (live 13.6); 150 bots no
drops 30.6 -> 6.5 (live 36.5); 150 bots with 30 drops/h **26.4 -> 0.2** (live 24.0). A 170-minute
run after the fix slowed hour by hour: +9.5, +2.8, +1.5 MB/h (the sleeping-monster grid index is
capped at about 13-20 MB). GitHub soak 50593149720 on the fix: main world ended at 141 MB after
5.5 h (the failed run ended at 287 MB), worst slope over the last third 0.86 MB/h. **VPS 24 h check (production
hardware, residents only, build 481f31e, no restart since 2026-12-20 13:18 UTC):** world :7777
138 MB at +17 h and 139 MB at +23 h; world :7778 122 MB at both (about +0.2 and 0 MB/h; ops reports
50744433772 and 50800360349; two reports in between failed to reach the VPS, DEPLOY-008). The old
build 59817a6 sat at 283 and 250 MB after 27 h (ops report 50624671306). Memory is flat: PASS. Follow-up (wire change, not made): every join sends each camp twice.

## 5. Decision queue for Austin (non-urgent; work continues around them)

| ID | Question | Options | Recommendation |
|---|---|---|---|
| D-PRR-01 (NPE-03) | New characters default to Permadeath and nothing says Softcore can be chosen or converted later | a) default Softcore; b) keep Permadeath default, add one line on the create screen; c) ask on first create | b |
| D-PRR-02 (OPS-02) | One flat admin role: any admin can remove the owner and mint without limit | a) owner role that cannot be removed + per-admin daily mint cap; b) roles (owner, admin, moderator); c) keep | a now, b before public |
| D-PRR-03 (OPS-09/12/14/15) | Chat log + report player; staff event controls; admin traffic encryption; password change/recovery | each: build now / before public / later | chat log + report before wider beta; rest before public |
| D-PRR-04 (NPE-06/11) | Onboarding: "First steps" missions on the existing mission system vs a short hint strip vs nothing | a) first-steps missions; b) hint strip; c) none | a |
| D-PRR-05 (DIST-01) | Protocol is a u8 at 146; widening it is a one-time wire change that forces every client to update | a) widen to u16 in the next planned release; b) wait until ~230 | a |
| D-PRR-06 (DIST-07/08/09) | Steam: exact-build check vs staged rollout, code signing cost, overlay with the GDI window | decide at Steam prep | later |
| D-PRR-07 (GPL-13..18) | Duplicate abilities, misleading names, Paladin greatsword dominated, unspawned bosses, Goblin Warren boss | see gameplay audit section 2 | per item |
| D-PRR-09 (GPL-11) | Two items share the name "Last Breath" (katana def 8486, ring def 14785) | a) rename the ring "Last Breath Band"; b) rename the katana; c) keep | a |
| D-PRR-10 (telegraphs) | Overgrown Crypt bot clear rate fell 99% -> 92% after Mordrake's new cone mark | a) keep, judge in human play; b) narrow the cone | a |
| D-PRR-11 (QA-01/03/04) | Early gathering: default-rules pickaxe deadlock, little copper near the start, first tool takes about an hour | a) leave for human testing (live flags already avoid the deadlock); b) economy thread proposes a candidate; c) make the live recipe the default | a, and c for the default only |
| D-PRR-12 (QA-07) | New characters lose the starter key at their first death, usually before a dungeon | a) keep (rule); b) key goes to the bank at creation; c) key not lost on death | a until human testers say otherwise |
| D-PRR-13 (UI D1) | Remaining control hints ("Press Enter to chat", "Click to teleport", "Click again to delete"); batch 2 removed hints from tooltips | a) remove all; b) chat line only until first use, keep armed labels; c) keep | b |
| D-PRR-14 (UI D2/D5) | Gold past billions now K/M/B/T/Q/Qi; coin stacks "2.1B" instead of "2147M" | a) keep; b) cap at "999T+" | a |
| D-PRR-15 (UI D3) | 1920x1080 and 2560x1080 draw at 1x and look small; there is no UI scale setting | a) whole-step UI scale setting; b) keep; c) 1.5x (blurs pixels) | a |
| D-PRR-16 (UI D4) | Long names clip on character cards | a) keep clipping; b) name as card title, class small | b |
| D-PRR-08 (SEC-01) | Starter kit after delete/re-create: key once per account (built as the bug fix) vs whole kit once | a) key only once; b) whole kit once | a |

## 6. Regression results by batch

| Date | Commit | Suite | Result |
|---|---|---|---|
| 2026-12-19 | 6789171 | ci_tests --full (local) | 702 passed, 0 failed, 107 ignored |
| 2026-12-20 | 50593149720 GitHub soak 5.5 h on 7d8d908 | soak | PASS on the reviewer's pre-set line (last-third slope <= 2 MB/h, falling, growth within the grid-index cap): worst last-third slope 0.86 MB/h, after-25% 1.9-2.8 MB/h (strict < 1 line missed, warm-up), main world 126 -> 145 max -> 141 MB (was 142 -> 287), 8 scans clean, 0 panics, tick p99 5.4 ms, max 27 ms |
| 2026-12-20 | memory fix merge | ci_tests (gate, by the agent) | 761 passed, 0 failed |
| 2026-12-19 | 50530069752 GitHub soak 5.5 h | soak | FAIL memory (+19.6 MB/h main world); drills, 8 scans, ticks (p99 7.5 ms, max 28 ms), panics all pass |
| 2026-12-19 | batch 3 merge | ci_tests (gate) | 759 passed, 0 failed, 66 ignored |
| 2026-12-19 | 19a4d7b | LotL windows check (GitHub, run 50540756007) | success: LotL.exe and launcher build with the pinned toolchain, --locked, no VCRUNTIME140 import |
| 2026-12-19 | batch 2 merge | ci_tests (gate) | 742 passed, 0 failed, 66 ignored |
| 2026-12-19 | batch 1 merge | ci_tests (gate, benches skipped) | 724 passed, 0 failed, 64 ignored |

## 7. Performance before and after

Baseline: section 1.

| Measure | Before | After | Source |
|---|---|---|---|
| Save text build, 1,000 / 4,000 accounts held | 61.6 / 1,156.6 ms | 33.2 / 153.1 ms | SEC-11, performance-1000-report.md section 7 |
| Dormancy chunk list entries after 11 wake/sleep cycles | 1,742 for 1,668 monsters (growing) | bounded at monsters | SEC-12 test |
| Mixed 40-bot profile run (shared 4-core box) | - | tick mean 4.1 ms, p99 11 ms | qa-agents doc |
| Client frame time, 2560x1369, busy box | - | p50 5-10 ms, p95 12-27 ms; full bank = empty bank | UI audit |
| VPS RSS after 24 h, residents only | 59817a6: 283 / 250 MB after 27 h | 481f31e: 139 / 122 MB after 23 h, flat (< 0.3 MB/h) | ops reports |
| Soak RSS (local 24 h run, first 2.7 h) | live: +15 MB/h in hour 1 with 0 players | child world (residents only): 122 -> 137 -> 147 -> 150 MB by hour (+15, +10, +3): slowing, consistent with warm-up, not yet proven; main world +25 MB in hour 3 when 150 bots joined | soak, interim 22:15 UTC |
| Soak ticks (local, box shared with 2-3 building agents) | - | p99 median 16.4 ms, max 40 ms, 0 panics, item scans clean | interim; contended box, not a regression signal |

## 8. Known limitations and risks

- No representative human telemetry; automated agents cannot judge fun or balance.
- This container cannot reach the VPS; live checks come from the ops report workflow.
- Tick numbers measured on this 4-core box while builds run are noisy; memory and correctness
  results are not affected.

## 9. Deployment and rollback status

**Live since 2026-12-20 13:19 UTC: 481f31e** (batches 1-3 + MEM-01/02, release run 50627540248,
released by the reviewer under REV-111; rollback = the release's kept copy of 59817a6). Before that, live was 59817a6. Batches 1-3 were approved by the standing
reviewer as REV-111 (2026-12-19 22:16 UTC, UI OK included); the private release waits only on the
GitHub soak run 50530069752 passing. Reviewer note: D-PRR-15 (UI scale setting) is the real fix for
small windows at 2560x1080 and stays high on the list. Ops notes
for that release: a fresh admins.txt names nobody (live file unaffected); `deploy/backup.sh` joins
the crontab, the old root `/etc/cron.d/lotl-backup` tar keeps running until root removes it;
connection limits `--conns-per-ip 16`, `--max-conns 4096`. Releases of this phase's fixes follow
the standing reviewer process (REVIEW-CHARTER.md); rollback is the release workflow's kept copy
(DEPLOY-004 rehearsal passed).

## 10. Readiness assessment (2026-12-20 13:00 UTC)

Honest labels: **ready for a closed human playtest on the private server** (batches 1-3 and the
memory fix approved as REV-111, soak passed); not ready for an open or Steam test.

| Area | State | What still stands between it and wider testing |
|---|---|---|
| Server integrity | Strong: 13 audit findings fixed or measured; adversarial bots made no gold or items; item scans clean; lease fences paused worlds | 5.5 h soak passed after the memory fix (MEM-01/02); 24 h confirmation on the VPS after release and 72 h (NET-004) still to do; no real multi-machine load test (NET-007) |
| Persistence and recovery | Crash drill and restore drill pass in the soak tool; consistent backup script with scan; per-account restore tool | Old root backup cron on the VPS; off-site backups (Austin) |
| Security | Connection and sign-in limits, no default admin, authorise-before-work, logged refusals | Game and admin traffic unencrypted (OPS-14), single admin role (OPS-02), no password change/recovery (OPS-15) |
| Ops | Inspect, item history, trade log, timed bans, maintenance mode, restore runbook | Chat log/report player (OPS-09), staff event controls (OPS-12), panel buttons for the CLI tools |
| Gameplay consistency | Telegraph standard enforced by tests for every boss; tooltips match the kernel | Design questions D-PRR-07; Overgrown Crypt bot clear rate 92% (D-PRR-10) needs people |
| New players | Correct death screens, refusal reasons, portal danger, gathering hint, Create account first | No onboarding path (D-PRR-04); Permadeath default (D-PRR-01); early gathering slow (D-PRR-11) |
| UI | 47 screens x 6 sizes audited, 17 defects fixed | UI scale setting (D-PRR-15); remaining hints (D-PRR-13) |
| Distribution | Static runtime, pinned toolchain, locked builds, build string, crash logs | Protocol byte headroom (D-PRR-05), user files beside the exe (DIST-06), code signing and Steam rollout (D-PRR-06), debug symbols storage |
| Economy | Unchanged by this phase, as directed | Representative human telemetry still missing |

## 11. Human playtest checklist (prioritized)

Each line needs a person; automated agents cannot judge fun, readability or fairness.

1. **New account, first hour** (most important): create an account, pick a class and mode (note
   whether Permadeath vs Softcore was understood), reach danger 3, make a first tool, use one
   station, list one item on the Market. Note every moment you did not know what to do.
2. **Deaths in both modes**: die once in Softcore and once in Permadeath; does the screen say
   what happened? Was the starter key loss expected (D-PRR-12)?
3. **Telegraphs**: fight Sir Mordrake (Overgrown Crypt), Golem Prime (Prime Foundry), Solgarath
   (Last Noon), a world event boss and an Abyss elite. Are the new cone marks and the delayed
   scorch readable? Is anything still unavoidable? (D-PRR-10)
4. **Refusals**: try a forge step without materials, a full pack, a busy station: is the toast
   clear and short?
4b. **Mouse actions without hints** (UIA-13 removed "Right-click to ..." from tooltips): did you
   find right-click use, double-click equip and drag on your own? They are now taught only on the
   Esc > Controls page (NPE-07).
5. **Gathering to crafting chain**: copper and iron near the start, smelting, first bench weapon;
   how long did it take (D-PRR-11)?
6. **Group dungeon** with 2-4 people at danger 6+: loot bags, shared XP, boss phases, leaving.
7. **Network**: play from far away or on Wi-Fi for 30 minutes; reconnect after pulling the cable;
   switch worlds.
8. **UI at your resolution**: Market, bank (full), trade with another player, Social lists,
   Settings; anything clipped, overlapping or too small (D-PRR-15)?
9. **Long session**: 2+ hours; note stutter, memory (Task Manager), and send `crash.log` /
   `lag.log` if anything goes wrong; quote the build string from the sign-in screen.
10. **Economy feel** (no tuning yet): did gold feel scarce, did items feel worth picking up, did
    the Market have what you wanted?
