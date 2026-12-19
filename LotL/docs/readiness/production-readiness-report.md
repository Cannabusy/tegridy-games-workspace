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
| 1 | SEC-02 | Character import name clash must never drop a character from disk | Test: two accounts with the same name+class; both characters survive a save/reload; the clash is logged | - | Open |
| 2 | SEC-01 | Delete/re-create must not re-mint the starter key | Test: create, delete, create again: second character has no new key; first-ever character unchanged | - | Open |
| 3 | SEC-07 / DIST-02 | Panics are never silent: server aborts on a dead side thread (saver), client and server write a crash log | Test: saver panic ends the process non-zero; client panic writes `crash.log` | - | Open |
| 4 | SEC-04/05/06 | Connection caps, handshake deadline, acceptor back-off, sign-in limits, bounded failed-login map, authorize before scanning | Tests per limit; existing net tests pass | - | Open |
| 5 | NPE-01/02 | Softcore death shows the Softcore screen; death texts say what really happens to gear | Client test on the overlay text per mode; strings match `fall_for_good` | - | Open |
| 6 | GPL-01, 05, 06, 09, 11 | Tooltips that disagree with the kernel | Test per tooltip against the kernel number | - | Open |
| 7 | GPL-02, 03, 04, 08 | Telegraphs: diverging orbs marked as cones, delayed scorch, hard-CC warnings, the 16 bosses with none | Content test: every boss hard-CC attack has a telegraph; scorch hazard delay >= 30 ticks; no damage numbers change | - | Open |
| 8 | OPS-01, 03, 04, 05 | No auto-admin on a fresh data folder; refused admin requests logged; readable, longer admin log; dev announcements logged | Server tests | - | Open |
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

(none yet)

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
| D-PRR-08 (SEC-01) | Starter kit after delete/re-create: key once per account (built as the bug fix) vs whole kit once | a) key only once; b) whole kit once | a |

## 6. Regression results by batch

| Date | Commit | Suite | Result |
|---|---|---|---|
| 2026-12-19 | 6789171 | ci_tests --full (local) | 702 passed, 0 failed, 107 ignored |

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
