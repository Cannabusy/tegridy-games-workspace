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
| 9 | SEC-03 | Fence a paused world whose accounts were taken over | Test with a stale presence file | - | Open |
| 10 | SEC-08 | Remaining blocking disk writes off the tick thread | Test or slow.log check | - | Open |
| 11 | SOAK | Local 24 h soak (memory, fds, threads, ticks, crash drill, restore drill) per the audit plan | Budgets in the server audit section 5 | 1-4 ideally | Open (baseline soak first) |
| 12 | QA-BOTS | Behaviour profiles in `bots`: beginner, casual, experienced, hardcore, gatherer, merchant, completionist, adversarial; lifecycle report | Report: progression bottlenecks, deaths, resource use, gear, failed interactions, unreachable content | - | Open |
| 13 | UI-AUDIT | Rendered audit at several resolutions and UI scales: long text, large gold, empty states, full packs | Screenshots + ledger rows in docs/ui/ | 5, 6 | Open |
| 14 | DIST-03/04/05 | Static CRT on Windows, toolchain pin, `--locked`, visible build string | Release workflow green; exe has no VCRUNTIME import | - | Open |
| 15 | DIST-01 | Protocol byte headroom (146 of 255) | Plan + guard test; wire change scheduled with Austin | Decision D-PRR-05 | Decision |
| 16 | NPE-04/05/07/08/09 | First launch on Create account, name rule hint, controls page, danger on portal prompts, gathering hint | Client checks | - | Open |
| 17 | OPS-06/07/08/10/11/13 | Offline account inspection, item log causes, trade log, ban reasons, maintenance mode, per-account restore tool | Server tests + operations.md | - | Open |
| 18 | SEC-09/10/12/13 | Catch-up movement rules, users.tsv race, dormancy list dedupe, consistent backups + restore drill | Tests | - | Open |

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
| D-PRR-08 (SEC-01) | Starter kit after delete/re-create: key once per account (built as the bug fix) vs whole kit once | a) key only once; b) whole kit once | a |

## 6. Regression results by batch

| Date | Commit | Suite | Result |
|---|---|---|---|
| 2026-12-19 | 6789171 | ci_tests --full (local) | 702 passed, 0 failed, 107 ignored |
| 2026-12-19 | batch 1 merge | ci_tests (gate, benches skipped) | 724 passed, 0 failed, 64 ignored |

## 7. Performance before and after

Baseline: section 1. Soak results go here.

## 8. Known limitations and risks

- No representative human telemetry; automated agents cannot judge fun or balance.
- This container cannot reach the VPS; live checks come from the ops report workflow.
- Tick numbers measured on this 4-core box while builds run are noisy; memory and correctness
  results are not affected.

## 9. Deployment and rollback status

Nothing from this phase is deployed. Live stays 59817a6. Releases of this phase's fixes follow
the standing reviewer process (REVIEW-CHARTER.md); rollback is the release workflow's kept copy
(DEPLOY-004 rehearsal passed).

## 10. Human playtest checklist

Written at the end of the phase.
