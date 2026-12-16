# LotL permanent requirements traceability register

Created 2026-12-16 for §1 of Austin's amendment `docs/DIRECTIVE-AMENDMENT-P121-A.md` (A). This is
the one checklist of everything Austin has asked for that is still in force, partly built, open,
deferred or replaced. Baseline checked: `main` 6a56d85 (live build 8bf5ec9, protocol 121).

## How to use it

1. **Every session updates it** in the same commit as the work: status, files, commit, evidence,
   limits. Add a row for every new requirement Austin gives (his words in your own, with the date
   and message id). Never delete a row: replaced requirements move to the Superseded table.
2. **Nothing is Done without verification evidence** in the repo: a commit plus a test, a
   measurement in a doc, or a code reference that shows the behaviour. A claim in a handoff is not
   evidence; check the code with grep.
3. **Partial stays Partial** until every acceptance criterion is met. Do not mark a feature family
   done because one part works.
4. **Conflicts are recorded**, not silently resolved (see "Conflicts between sources"). Precedence:
   **amendment A (2026-12-16) > P121 consolidated directive (2026-12-15 23:42 UTC) > the
   2026-12-15 13:39 UTC directives (where "Economy Architecture and Private Deployment
   Clarification" wins over "Integrated Build Review") > older directives, reviews and rulings**,
   newest first. A later ruling replaces an earlier one only where they really conflict.
5. Statuses: **Done**, **Partial**, **Open**, **Experimental-off** (built, off by default, waiting
   for review), **Deferred** (explicitly postponed by Austin or by a rule), **Superseded**.
   State column: active, experimental, deferred, superseded. Priorities are A §9: **P0**
   correctness, stability, transaction integrity, reconciliation; **P1** ability visuals, loot
   rarity, gathering, refining and crafting recipes, upgrade investment, approved resident economy
   corrections; **P2** editor, equipment measurements, Druid and Bard, Convergence and Demon Pit,
   Abyss; **P3** dungeon coins, recurring rewards, membership and pass, valuations, simulations,
   market analytics; **P4** integration, load tests, real-client validation, release preparation.
6. Long notes go in the numbered notes under each table. Cross-reference old register numbers
   (S1-S57, M1-M13, Register 3 #1-#23, sections A-O of `consolidated-requirements.md`) in the
   Source column; that file stays as history.

## Summary

Counts at this commit (239 requirement rows; 18 more in the Superseded table). "Open" includes
rows marked "Open (in progress, branch)": work started on an unmerged branch is not Done.
Recount with the script in note 2 of DOC when rows change.

| Priority | Done | Partial | Open | Experimental-off | Deferred | Superseded | Total |
|---|---:|---:|---:|---:|---:|---:|---:|
| P0 | 57 | 10 | 1 | 0 | 0 | 0 | 68 |
| P1 | 49 | 9 | 6 | 3 | 0 | 0 | 67 |
| P2 | 12 | 6 | 19 | 0 | 0 | 0 | 37 |
| P3 | 12 | 15 | 21 | 2 | 1 | 1 | 52 |
| P4 | 4 | 6 | 4 | 0 | 1 | 0 | 15 |
| **All** | **134** | **46** | **51** | **5** | **2** | **1** | **239** |

Most important open or partial work (A §9 order): FX-002, LOOT-001, LOOT-002, GATH-001,
CRAFT-001, CRAFT-002, RES-001, STAB-003, PERSIST-008.

## Sources and abbreviations

| Abbrev. | Source | Read in this pass |
|---|---|---|
| A | `docs/DIRECTIVE-AMENDMENT-P121-A.md` (Austin, 2026-12-16 04:34 UTC; message cmsg_01K7Wr6VohgkS7Jbx2dnC6rQHd2WSE41gPiYTx8rjGB8eF) | in full |
| P121 | `docs/DIRECTIVE-CONSOLIDATED-P121.md` (2026-12-15 23:42 UTC; cmsg_01K7Wr6VohgkS7Jbx2dnC6rQ9K7TKbWp1GdG51kzDYGT4f) | in full, §1-§46 |
| D1339 | `docs/directives-2026-12-15-1339.md` (Integrated Build Review + Economy Architecture clarification; cmsg_01K7Wr6VohgkS7Jbx2dnC6rQArmc3pCZD9tgRNFDjH5wvx) | in full |
| CR | `docs/consolidated-requirements.md` (Register 3: sections A-O, rows #1-#23, M1-M13, S1-S57) | in full |
| HP | `docs/HANDOFF-P119.md` (resume guide, phase table, streams, open decisions) | Start here, phases, streams, decisions |
| H | `HANDOFF.md` (dated history) | header rules, dated sections from 2026-12-14, grep for not done/deferred |
| UD | `tools/audit-export/manual/unresolved_decisions.md` (items 1-30) | in full |
| PCM | `tools/audit-export/manual/proposed_changes_and_migrations.md` | in full |
| PAS | `docs/phase-a-stability.md` | grep for leftovers |
| DES | `docs/design-live-editor-and-fx.md` | headings and plan steps |
| MEM | This project's memory `/channel_private/MEMORY.md` (Austin's rulings with dates, CT times) | in full |
| LMEM | Memory of Austin's "Land of the Lost" project (chan_01BssPmY4QZfWAregew4C54X), read with read_memory | in full (index lines; linked sub-files not opened) |
| CODE | Source at `main` 6a56d85, checked by grep: loot.rs, pet.rs, gather.rs, workshop.rs, render.rs, ui.rs, record.rs, tests | per row |
| Other design docs | roadmap.md, lore-and-progression-plan.md, economy-config.md, operations.md and the other docs/ files | cited by name only; headings not all read (credit) |
| T-... | Austin's own messages in this project's timeline, by date and time | see note below |

Austin's messages read directly: the first 50 timeline messages (2026-12-14 15:38-16:40 UTC) and
the newest 12 (to 2026-12-16 04:34 UTC, including the amendment message). The middle pages were
not fetched, to save credit; Austin's messages there are covered by MEM (which records each ruling
with its date and message id) and by the verbatim copies in the repo (`docs/main-chat-work-log.md`
§5, §10, §12; the directive files). The other project's timeline cannot be read from this tool
set (fetch_project_timeline takes no project_id); its memory was read instead. Message aliases:

| Alias | Message id | What |
|---|---|---|
| T-1214-1551Z | cmsg_01K7Wr6VohgkS7Jbx2dnC6rQ7Zd3iTjmFCMTUjohWfBrYH | audit before touching; all progress logged and synced |
| T-1214-1609Z | cmsg_01K7Wr6VohgkS7Jbx2dnC6rQGeZef5UGJZwfVxadnCBHnm | drop rate calculator |
| T-1214-1615Z | cmsg_01K7Wr6VohgkS7Jbx2dnC6rQE1NAAk1Bo1UzatXugtyyzb | dungeons per danger, lore drops, easter eggs |
| T-1214-1624Z | cmsg_01K7Wr6VohgkS7Jbx2dnC6rQDZBQbq7whBqUDe3aPp7AZW | M1-M6: hold release, no placeholders, world to 20, event dungeons, elites |
| T-1215-1333CT | cmsg_01K7Wr6VohgkS7Jbx2dnC6rQS8S2mDttro17xLuT5oM4Ed | proceed S49/S51/S50/S52; no economy changes; clean stale decisions |
| T-1215-1527CT | cmsg_01K7Wr6VohgkS7Jbx2dnC6rQ7rjeDF8i4gMgSxR2nA8ZxJ | playtest: invisible enemies, Recall, double-click |
| T-1215-1540CT | cmsg_01K7Wr6VohgkS7Jbx2dnC6rQBztpMzh3YjaSqcVah1tVBL | client start, loading, placeholder FX, dungeons too small, live editor |
| T-1215-1737CT | (MEM; id not recorded) | effects rule; huge blue dome |
| T-1216-0434Z | cmsg_01K7Wr6VohgkS7Jbx2dnC6rQHd2WSE41gPiYTx8rjGB8eF | amendment A with playtest notes |

---

## DOC: requirements reconciliation and documentation

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| DOC-001 | Permanent requirements traceability register, granular, every source reconciled, kept current every session | A §1; T-1216-0434Z | P0 | Partial | docs/requirements-register.md | this commit | Every requirement from A, P121, D1339, CR, HP, H, UD, PCM, MEM, LMEM, playtests has a row with all 13 fields; statuses grep-checked | Review rows against sources | This file | Note 1 | - | active |
| DOC-002 | Consolidated directive's execution order updated to A §9 priorities | A §9, §10 | P0 | Done | docs/DIRECTIVE-CONSOLIDATED-P121.md | 6a56d85 | P121 carries a note that A §9 replaces §44 order | Read P121 lines 1-9 | Note at top of P121 | - | - | active |
| DOC-003 | Handoff updated before continuing development (register pointer, open count) | A §10 last line; P121 §46 | P0 | Done | docs/HANDOFF-P119.md, HANDOFF.md | this commit | Start here names the register and its open count; dated H section | Read both files | HP Start here line; H 2026-12-16 section | Refresh count each session | DOC-001 | active |
| DOC-004 | Audit what was worked on before touching anything when work resumes; all progress logged and synced for threads | T-1214-1551Z; H header | P0 | Done | HANDOFF.md, docs/main-chat-work-log.md | - | Audit-first note at top of H; work log current | Read H lines 1-8 | H header note | Ongoing rule | - | active |
| DOC-005 | One authoritative architecture spec all threads follow; no competing versions | LMEM 2026-12-14 01:38 UTC | P0 | Done | docs/ARCHITECTURE-SPEC.md | c80f5d6 (LMEM) | Spec on main, linked from CLAUDE.md | ls docs | File exists | No more redesigns (LMEM 06:10) | - | active |
| DOC-006 | Remove stale unresolved findings and old protocol-96 metadata from the audit package; keep history apart | T-1215-1333CT; P121 §42 | P3 | Partial | tools/audit-export/manual/unresolved_decisions.md | - | No settled item listed as open; history section separate | Read UD | UD has "Settled since the previous package" section | Recheck at next package build | AUDIT-006 | active |

Notes:
1. Limits of this first pass: statuses for rows taken from CR/HP were checked by grep for the
   P1 areas (loot, gathering, crafting, upgrades, residents, devices, hand-over); other Done rows
   rely on the cited test file or doc existing, not on rerunning tests. Middle timeline pages
   not read (see Sources).
2. Recount: `python3` over this file, taking lines that start with `| XXX-000 |`, splitting on
   `|`, and counting column 5 (text before " (") by column 4. The 2026-12-16 counts were made so.

## PROC: standing process rules

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| PROC-001 | Dated HANDOFF.md section plus matching doc in every commit | H header; LMEM 2026-12-12 | P0 | Done | HANDOFF.md | - | Each commit's work has a dated section | git log vs H headers | H sections through 2026-12-16 S57 | Ongoing | - | active |
| PROC-002 | Do not report a requirement complete without verification evidence | A §10; A §1 | P0 | Done | this file | this commit | Rule 2 above applied to every Done row | Review | How-to-use rule 2 | Ongoing | - | active |
| PROC-003 | Message Austin only for a decision or the final report with rebuilt package and calculator | MEM 2026-12-14 16:06 CT; HP (D1339 reporting rule) | P0 | Done | - | - | No per-step relays | Timeline | MEM | Ongoing | - | active |
| PROC-004 | Report per P121 §46 list (completed, findings, live changes, disabled changes, failures, risks, decisions, credit, artifacts) | P121 §46 | P0 | Done | docs/HANDOFF-P119.md | a5c565e | Each stop leaves that list in HP | Read HP | HP Start here, decisions | Ongoing | - | active |
| PROC-005 | Conserve credit: reuse valid results, no repeated full benchmarks or audit exports; earlier priorities first; clean repo and precise continuation | P121 §1, §46; A §9 | P0 | Done | - | - | Each stop leaves main clean with a resume point | git status, HP | HP "Start the next session at" | Ongoing | - | active |
| PROC-006 | Pause for irreversible changes, destructive migrations, significant conflicts or large credit; not for minor decisions | P121 §1, §45 | P0 | Done | - | - | Decisions collected with evidence and recommendation | HP decisions list | HP "Open decisions" | Ongoing | - | active |
| PROC-007 | Reuse completed work; do not restart completed phases | A §9; P121 §44 G | P0 | Done | - | - | No rebuild of existing systems | Review | S48 reused by later work | Ongoing | - | active |
| PROC-008 | No PRs for Claude's work; push to the repo (branches merged to main by the working session) | LMEM 2026-12-09 | P0 | Done | - | - | Work pushed, no PRs | git remote | branches p121/*, p121a/* | Ongoing | - | active |
| PROC-009 | Never mention RotMG in game text | LMEM | P0 | Done | content/*.json | - | No "RotMG" or "Realm of the Mad God" in content | grep content | grep of content/ for RotMG: none (2026-12-16) | Recheck on text changes | - | active |
| PROC-010 | Distinguish modeled results from measured live data; scripted controllers are not human play | P121 §4, §38; UD limits | P0 | Done | docs | - | Reports label measured vs projected | Read reports | equipment-measurements.md keeps them apart (S39) | Ongoing | - | active |
| PROC-011 | A standing reviewer checks finished work for Austin against a written charter, approves or returns it, may switch on candidates meeting his targets and release privately; only real forks, money, wipes and public releases reach him | Austin 2026-12-16 06:07 UTC (cmsg_01K7Wr6VohgkS7Jbx2dnC6rQ6YDRKV3CrEXkEWcwMcdxS5) | P0 | Done | docs/REVIEW-CHARTER.md | this commit | Charter in repo; every verdict logged in REV | Read charter and REV | REVIEW-CHARTER.md; REV section below | Ongoing | - | active |
| PROC-012 | A dev team of role agents, each tuned for its role | Austin 2026-12-16 06:08 UTC (cmsg_01K7Wr6VohgkS7Jbx2dnC6rQUj5VdMmW7uQcc3tUjp5Lw6) | P0 | Done | .claude/agents/lotl-*.md, docs/TEAM.md | this commit | Nine roles with scope, binding rules, handoffs | ls .claude/agents | 9 agents; TEAM.md roster | Austin's Claude-Code-Game-Studios / awesome-gamedev-agent-skills repos not reachable from this project | - | active |
| PROC-013 | The reviewer releases reviewer-approved builds to the private VPS without asking each time (tests on, no wipe; never payments or public/Steam) | Austin 2026-12-16 06:36 UTC, decision card "Release now, and future ones too" in the reviewer thread | P0 | Done | .github/workflows/lotl-release.yml | this commit | Each release follows a REV verdict | REV rows vs release runs | REV-002 released by run 49736316012 | Ongoing | PROC-011 | active |
| PROC-014 | UI is reviewed as one whole-client design system to MMO release quality: fixed-size buttons, requirement lists that scale to 5-6+ entries, one hub window for pass/calendar/missions/shop behind an icon button, a professional Settings window, every window up to the right-side HUD's standard | Austin 2026-12-16 07:04 and 07:09 UTC (cmsg_01BssPmY4QZfWAregew4C54XBsUD8RkDcVYm4vckzBm2eP, cmsg_01BssPmY4QZfWAregew4C54XJi51RKaKU1khAXSpHQsQ2m) | P1 | Done | docs/REVIEW-CHARTER.md 3.2b, docs/ui/ | - | All windows pass charter 3.2b on screenshots | Reviewer reads every window screenshot | Sent to the "Overhaul the game client UI" thread | Whole client | UI-005 | active |
| PROC-015 | While Austin is away the reviewer holds his authority to approve or deny all work, including UI batches that pass charter 3.2b and the UI checklist; nothing should wait on him. Wipes, payments, real-money prices and public/Steam release stay out (standing rules A §10) | Austin 2026-12-16 07:20 UTC (cmsg_01BssPmY4QZfWAregew4C54XAmTamE4QybRop2HULa5Tgr) | P0 | Done | docs/REVIEW-CHARTER.md | this commit | Every verdict in REV with reasons | REV rows | REV section | Until Austin says otherwise | PROC-011 | active |
| PROC-016 | The reviewer may do the public release once every vital checklist, task and roadmap item in force is finished; no large update before current plans are done. Payments stay off (no ruling changes that) | Austin 2026-12-16 07:22 UTC (cmsg_01BssPmY4QZfWAregew4C54X41xKxJJwufbpz9ExaMpyJt) | P4 | Open | docs/REVIEW-CHARTER.md | - | Register has no P0-P3 row Open or Partial (Deferred and Superseded excepted), full regression and load tests green, real-client check done, rollback drill done (DEPLOY-004) | Register summary counts and a release review REV row | Not met at this commit: 80 Open, 47 Partial | Gate, checked by the reviewer | DEPLOY-005 | active |

## STAB: server stability and gameplay correctness

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| STAB-001 | Server pauses of 0.65-1.1 s in status+friends: root cause, fix; friends/whispers/clans disk work off the game thread | T-1215-1333CT (P0); HP S49 | P0 | Done | crates/server/src/sidedisk.rs | 44f1e41 | No slow ticks from that phase | VPS slow.log; report | docs/server-pause-investigation.md; HP: slow.log after release held only pre-S49 entries | - | - | active |
| STAB-002 | No blocking disk operations on the simulation thread during normal gameplay | P121 §2; §44 A | P0 | Done | crates/server/src/claims.rs, game.rs | 8bf5ec9 | Claims, take-overs, wants listing, roster reads, restart/update/tuning files off the tick | Tests and PAS | PAS part 2; S57 | Start-up recovery still runs before the first tick by design (PAS) | - | active |
| STAB-003 | World transition responsiveness: hand-over without polling waits | P121 §2, §44 A; HP row 2 | P0 | Partial | crates/server/src/game.rs (wants block ~1142) | 8bf5ec9 | A hand-over completes without the 0.5 s list/re-ask wait on either side | Timing test of hand-over latency | game.rs unchanged since 8bf5ec9 (git log); HP | Holder lists wants and asker re-asks every 0.5 s (up to ~0.5 s each side) | - | active |
| STAB-004 | Small remaining disk reads on the game thread (wants folder 0.5 s, restart/update files, tuning date) | UD 29 | P0 | Done | crates/server/src/claims.rs | 8bf5ec9 | Not read on the tick thread | Read PAS | S57: wants listing and restart/update/tuning files moved to claims thread | - | - | active |
| STAB-005 | Recall rules: no recall into expired, completed, full or inaccessible instance; no bypass of restrictions/objectives/combat; no extra boss roll; retry limit | CR D, #8 | P0 | Partial | crates/kernel | - | Each rule has a test | Tests | CR #8: tests for expired instances only | Completed/full instance, combat, objectives, second roll, retry limit untested | - | active |
| STAB-006 | Death validation: server stopped mid-death; Market trades across modes; save and reload of converted character | CR #3; D1339 §5 | P0 | Partial | crates/kernel/tests/cross_mode.rs | 6466f4e | All three scenarios tested | Tests | Cross-mode trading tests (S47) | Server stop mid-death and converted-character reload still untested (CR #3) | - | active |
| STAB-007 | Mode conversion validated by the server at the Fatekeeper, dated history | D1339 §5; CR A3 | P0 | Done | crates/kernel, saves `modes=` | 6466f4e | Conversion only at Fatekeeper, once, recorded | Tests | S47 | - | - | active |
| STAB-008 | Item descriptions match mechanics (39 Untiered tooltips, proc conditions, Hex Circle) | CR S17 | P0 | Done | content/items.json, client tooltips | 02030e2 | Tooltips show each item's own stats | Tests | S17 | Six uniques' identity gaps handled by S27 | - | active |
| STAB-009 | "Key for your level" gives only keys that open something | CR S20 | P0 | Done | crates/kernel | 02030e2 | No unusable keys at 15-20 | Test | S20 | - | - | active |
| STAB-010 | Hatch and crafting-station timers run on the server, saved as completion times, progress offline | CR K, #17 | P0 | Open | crates/shared/src/workshop.rs:383 | - | Timer survives logout and restart and completes offline | Test with save/reload across completion time | CR #17 "To audit"; workshop.rs stores a kernel tick | Not audited: a tick is not a wall-clock completion time | - | active |
| STAB-011 | Aim assist optional, configurable, off by default for mouse and keyboard; accessibility settings stay | CR K, #18 | P0 | Partial | crates/client/src/ui.rs:1873-1925 | - | Setting exists, default off | grep client settings | Setting `aim_assist` exists and is read from lotl.cfg; default in `Settings` is `true` | Default is on: fails "off by default" (note 1) | - | active |
| STAB-012 | Client prediction never authorizes damage, movement exploits, item or currency creation | P121 §3 | P0 | Partial | crates/server | - | Written audit of client-sent inputs shows server authority | Code review | Server-authoritative design (ARCHITECTURE-SPEC) | No written audit of prediction paths | NET-002 | active |

Notes:
1. Found in this pass (grep of `crates/client/src/ui.rs`, `Settings` defaults). A one-line
   client change; not made here (docs-only pass). Mouse-and-keyboard vs controller split not checked.

## PERSIST: persistence and transaction integrity

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| PERSIST-001 | Atomic account claims and world transfers preserved | P121 §2 | P0 | Done | crates/server/src/claims.rs | 8bf5ec9 | Claim pending until confirmed, one per account in flight; hand-over in two steps | Tests (PAS) | S57; PAS part 2 | - | - | active |
| PERSIST-002 | No duplicate sessions, duplicate inventories or stale ownership (incl. dual claim of a new account) | P121 §2; CR S3, S4 | P0 | Done | claims.rs, store.rs | a8859c3, 8bf5ec9 | Tests reproduce and pass | Tests | S3 (600 gold in two files reproduced), S4, S57 dual-claim fix | - | - | active |
| PERSIST-003 | No item or gold loss on interrupted transfers; test reconnects, interruptions, concurrent access | P121 §2 | P0 | Done | claims.rs, game.rs | 8bf5ec9 | Interrupted hand-over returns character as left | Tests (PAS) | PAS: refused by the disk, characters come back as they left | - | - | active |
| PERSIST-004 | Recoverable persistence, orderly shutdown; saves durable against power loss | P121 §2; CR S5 | P0 | Done | store.rs | a8859c3 | Flush before rename, folder flushed | Code | S5 | No power-cut test possible | - | active |
| PERSIST-005 | Softcore death not undone by a crash in the save window | CR S1 | P0 | Done | kernel `World::save_soon` | a8859c3 | Test | Test | S1 | - | - | active |
| PERSIST-006 | Market escrow never lost on restore | CR S2 | P0 | Done | kernel exchange | a8859c3 | Tests per restore path | Tests | S2 | - | - | active |
| PERSIST-007 | Barter: no substitution after accept | CR S6 | P0 | Done | kernel barter | a8859c3 | Test reproduced swap, now passes | Test | S6 | - | - | active |
| PERSIST-008 | Duplicate scan over every stored item location (Graveyard, mail); instance ids to client; interruption tests per transaction type (Market buy/cancel, crafting, bank, death, conversion, rewards, multi-account saves) | CR M, #20 | P0 | Partial | crates/kernel/tests/economic_integrity.rs, asset_paths.rs | 55b57f7 | Scan covers all locations; one interruption test per transaction type | Tests | CR #20: saves tested; asset_paths fuzz (S21) | Graveyard and mail in scan, client ids, per-type interruption tests open | - | active |
| PERSIST-009 | Combined integration suite: latency, disconnects, simultaneous boss deaths, full instances, effect stacking, swapping, reward replay, projectile stress, softcore deaths, Recall, transfers, crash recovery, real sockets | CR N, #21 | P0 | Partial | crates/kernel/tests/integration.rs | - | All listed scenes in one suite | Tests | Eight scenes (CR #21) | Softcore deaths, Recall, swapping, crash recovery, real sockets missing | - | active |
| PERSIST-010 | Asset paths under abuse (disconnects, deaths, replays, malformed and extreme requests) | CR S21 | P0 | Done | crates/kernel/tests/asset_paths.rs | 55b57f7 | Fuzz every gold and item path; books checked | Tests | S21 | - | - | active |
| PERSIST-011 | Stress extremes: largest balances and prices, save and reload | CR S22 | P0 | Done | crates/kernel/tests/stress.rs | 55b57f7 | Extremes pass | Tests | docs/stability-pass-load-report.md | - | - | active |
| PERSIST-012 | All death item removal and persistence decided by the server, transactional | CR A6 | P0 | Done | kernel | a8859c3 | Tests | Tests | S1, S7, S8 | - | - | active |

## CLIENT: client performance and loading

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| CLIENT-001 | Client launch 10-25 s with no loading screen; lag on log in, log out, quit; client must be measured, not only the server | T-1215-1540CT; CR S55 | P0 | Done | crates/client/src/boot.rs | bc14a3f | Window opens at once, menu under 1 s, no freeze on login/switch/quit | startup.log, `--relog` | docs/client-smoothness-2026-12-15.md: window 16.4 s to 0.02 s, memory 7.7 GB to 0.6-0.75 GB, quit 0.03 s | Windows numbers still wanted (CLIENT-007) | - | active |
| CLIENT-002 | Real loading screen styled like the launcher splash (portal, progress bar) | MEM 2026-12-15 17:32 CT | P0 | Done | crates/client | bcabea4 | Shown until classes and keepers built | Run client | HP: 2.4 s held, three builders; client-smoothness doc "S55b" | - | - | active |
| CLIENT-003 | Preserve recent client memory and startup improvements | P121 §2 | P0 | Done | crates/client, crates/draw | 8bf5ec9 | No regression in startup and memory | Headless report lines | PAS | Recheck after FX work | - | active |
| CLIENT-004 | Bounded monster sprite cache: configurable memory budget, eviction of unused assets, safe with active references | P121 §2 | P0 | Done | crates/draw/src/atlas.rs | 8bf5ec9 | Budget respected; drawn skin never evicted | crates/draw/tests/sprite_budget.rs | S56; `LOTL_SPRITE_MB` default 1024 | - | - | active |
| CLIENT-005 | Asynchronous sprite preparation, no repeated decoding, no main-thread stalls, preload dungeon monsters | P121 §2 | P0 | Done | atlas.rs, client builders | 8bf5ec9 | Dungeon first-entry frames not spiking | Headless `dungeon entry:` line | PAS: Demon Pit slowest frames 28-33 ms to 11-12 ms | - | - | active |
| CLIENT-006 | No invisible hostile entities while assets prepare; fallback rendering | P121 §2 | P0 | Done | atlas.rs | 8bf5ec9 | Unbuilt skin built on the spot | Test | S56 | - | BUG-001 | active |
| CLIENT-007 | Measure cold/warm startup, time to menu, login, world and character selection, world transitions, first dungeon entry, frame spikes, long-session memory, shutdown; collect Windows startup.log | P121 §2 | P0 | Partial | client boot.rs | 8bf5ec9 | All measures recorded incl. a Windows startup.log | Read docs | client-smoothness doc; PAS (dungeon entry, long-session memory) | Austin's Windows startup.log not received; warm vs cold not split | Austin | active |

## BUG: playtest bugs reported by Austin

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| BUG-001 | Dungeon enemies invisible (only projectiles) in Rimefather's Hall and Wolf Den; he died to them | T-1215-1527CT; CR S54 | P0 | Done | crates/server (snapshot rows by real position) | 4ab2493 | Enemies sent past the 4,096-tile wrap | Test `enemies_in_a_dungeon_are_sent` | S54; docs/live-bugfixes-2026-12-15.md | Live since protocol 121 | - | active |
| BUG-002 | Potion of Recall does nothing and cannot go in a consumable slot | T-1215-1527CT; CR S54 | P0 | Done | client, kernel quick slot kind 4 | 4ab2493 | Usable and slottable | Tests `a_potion_of_recall_sits_in_a_quick_slot` and the use test | S54 | - | - | active |
| BUG-003 | Double-click's first click starts a drag; right-click use preferred | T-1215-1527CT; CR S54 | P0 | Done | crates/client/src/ui.rs (`ui::Grab`) | 4ab2493 | Drag starts only after 5 px or 0.25 s | Client test | S54 | - | - | active |
| BUG-004 | Huge blue dome blocking the screen in a dungeon (Aura of Warding) | T-1215-1737CT | P0 | Done | crates/client/src/render.rs (alpha for stretched art) | bcabea4 | Small see-through dome; reach by ground ring | Run client | render.rs comment "Austin, 2026-12-15"; HP | Rule generalised: art stretched over its reach is see-through | FX-011 | active |
| BUG-005 | Thrown grenade lying on the ground is a plain circle (explosion has art); other classes the same | T-1216-0434Z; A §8 | P1 | Open | crates/client/src/render.rs (Draw::Device fallback) | - | See FX-001 | See FX-001 | render.rs: devices without art draw "a plain marker in the row's colour" | Tracked as FX-001 | FX-001 | active |
| BUG-006 | Boss Divine rate 0.758% measured vs 0.735% exact | D1339 §1; UD 5; CR S45 | P0 | Partial | docs/acquisition-review.md | fff9967 | Shown to be sampling error with a stated test, or the defect fixed | Exact binomial test on the recorded sample | HP S45 "sampling noise, no RNG defect" | UD 5 still says not shown within sampling error: conflict C1 | - | active |
| BUG-007 | Always-zero `below` draws in world layout (world.rs, dormancy.rs) | UD 27 (C2) | P2 | Open | crates/kernel/src/world.rs, dormancy.rs | - | Decision: fix (changes generated worlds) or keep | Review | UD 27 | Austin's decision | Austin | active |
| BUG-008 | Mage survives worse with the dodge at end gear (42.6 to 25.1 s) unexplained | UD 13 | P2 | Open | crates/kernel/tests/class_bench.rs | - | Explained or shown as noise on more seeds | Multi-seed rerun | UD 13 | One seed only | BENCH-003 | active |

## NET: networking and capacity

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| NET-001 | Preserve server architecture; no unnecessary networking rewrite; no extra regional VPS | P121 §3; D1339 Networking | P4 | Done | - | - | No rewrite | Review | None done | - | - | active |
| NET-002 | Investigate and document interpolation, bounded extrapolation, local prediction, reconciliation, correction frequency and size, ability responsiveness, projectile sync, enemy visibility, loss and jitter, TCP head-of-line, reliable vs snapshot channels | P121 §3; D1339 Networking | P4 | Partial | crates/bots | cb61ea2 | One report covers every listed topic | Read report | docs/network-latency-report.md (latency, jitter, loss, cuts, head-of-line effect) | Prediction, reconciliation, extrapolation, correction sizes, projectile sync not documented | - | active |
| NET-003 | Validation at 30/90/150/200/300 ms with jitter, loss, interruptions, reconnects, transfers, dungeon transitions, concurrent combat, simultaneous worlds, real clients | P121 §3; D1339 §6 | P4 | Partial | crates/bots (`--rtt --jitter --loss --drops`) | cb61ea2 | All listed cases measured with bots and a real client | Bot runs | S51 200 bots 30-300 ms | Transfers, dungeon transitions, simultaneous worlds, real clients under emulation missing | - | active |
| NET-004 | 24-hour soak on representative hardware before public testing or production | P121 §3, §44 H; D1339 §6; UD 28; T-1215-1333CT | P4 | Deferred | - | - | 24 h with no fault | Soak run | Deferred by Austin 2026-12-15 13:33 CT, not waived | Must pass before production | - | deferred |
| NET-005 | Snapshot gaps on lossy links (TCP head-of-line); UDP or unreliable snapshot channel would be a larger change | UD 30 | P4 | Open | crates/protocol, net | - | Decision recorded with measurements | Review | UD 30: p99 gap 285-573 ms at 1% loss, 150-300 ms | Austin's decision; no rewrite without it | Austin | active |
| NET-006 | 1,000 players a world within the tick budget | CR S25 | P4 | Done | kernel, server | - | 100-1,000 networked players within 20/25/30 ms; 60 min soak | Load run | docs/performance-1000-report.md | - | - | active |
| NET-007 | Load tests: two 1,000-player worlds on one machine, dungeons and transfers under load, production hardware; up to 2,000 players per machine | UD 28; D1339 §6; CR M13 | P4 | Open | - | - | Measured on production hardware | Load run | CR M13 "Designed (4b.7, stage L)" | Not run | NET-006 | active |
| NET-008 | Every realm, Pocket Dim and dungeon its own instance; scale toward 20,000+ players | CR M7 | P4 | Partial | ARCHITECTURE-SPEC 4b | - | Instances movable to threads, then processes | Review | CR M7 "stage B built" | Later stages open | - | active |
| NET-009 | No arbitrary world cap; limits come from load results | CR J, #16 | P4 | Partial | kernel load scenes | - | Measured limits published | Load report | CR #16 engine foundation | No network or persistence measurements in that row | NET-007 | active |

## FX: ability visual effects and artwork

Work on FX-001 to FX-007 started 2026-12-16 on branch `p121a/fx` (no commits on it when this
register was written, checked with `git log main..p121a/fx`). Until merged with evidence, these stay Open.

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| FX-001 | Thrown grenade lying on the ground shows a real sprite (existing icon or throw art), not a plain circle; its blast-radius ring stays as the indicator | A §8; T-1216-0434Z; BUG-005 | P1 | Done | crates/client/src/render.rs, tools/import_vfx.py | S58 | Grenade object drawn with art at correct scale, layer, lifetime; ring kept as telegraph | Headless screenshot per stage; client test | dv-frag-grenade (Grenade icon) upright over the fuse ring; test no_physical_object_is_a_circle | Note 1 | FX-007 | active |
| FX-002 | Every class and every ability family has art for each applicable stage: icon, cast, activation, thrown object, projectile, ground object, deployed device, summon, persistent effect, warning, impact, explosion, status, expiry, destruction | A §8 | P1 | Done | crates/client/src/render.rs, game.rs, vfx.rs, props.rs, tools/import_vfx.py | S58 | Every applicable stage of every ability inspected and drawn with fitting art | Coverage matrix (FX-003) with a screenshot per stage | fx-coverage-matrix.md: 0 PLACEHOLDER, 0 PROCEDURAL (S58 review round 1: element hits and casts, muzzle art, self auras, protocol 122 status marks on enemies and players, Bolt Case icons); sheets previews/fx-006/; awaiting reviewer | All 20 classes | FX-003 | active |
| FX-003 | Per-ability visual coverage matrix | A §8 | P1 | Done | docs/fx-coverage-matrix.md, crates/client/src/fx_matrix.rs | S58 | Matrix lists class x ability x stage with art id or "placeholder" | Read the matrix; spot-check in client | Generated from code and content (LOTL_FX_MATRIX) | - | - | active |
| FX-004 | Every remaining placeholder recorded explicitly | A §8; DES B step 1 | P1 | Done | docs/fx-coverage-matrix.md | S58 | List of every placeholder circle/ring/burst with content id | grep render.rs fallbacks vs matrix | Remaining placeholders table at the top of the matrix | - | FX-003 | active |
| FX-005 | Keep circles that show range, blast radius, area or warning; keep physical object and indicator distinct | A §8 | P1 | Done | crates/client/src/render.rs | S58 | No useful telegraph removed | Review screenshots | Telegraph rings kept and listed as geometric (kept) in the matrix | - | FX-002 | active |
| FX-006 | Verify scale, position, orientation, animation, transparency, lifetime, layering, sync, visibility, performance, readability per effect | A §8 | P1 | Done | render.rs, vfx.rs | S58 | Each item checked per effect in the matrix | Screenshots and frame-time line | render.rs fx_sheet_draws (LOTL_FX_SHOTS) draws every burst, loop and mark on a body at its game anchor and layer, 5 moments each; fixes: blank tail frames dropped (loops blinked), marks moved to the feet, Holy Nova/Dark Burst/Heaven's Fury flat blobs replaced by PVFX. REV-005: big bursts are drawn under the bullets and thin out (test big_bursts_leave_bullets_visible, at least 64% of bullet pixels under them still show); Weak and Cursed now differ; frame-time line from `lotl --headless --fx-storm`: 12.5-12.9 ms with the storm against 11.3-12.4 ms without; awaiting reviewer | - | FX-003 | active |
| FX-007 | Inspect existing repo art first; use existing sprites (grenades, mines, drones, turrets, sentries, traps) or the ability icon as the object sprite | A §8; MEM 2026-12-14 (no placeholders, use unused repo art) | P1 | Done | tools/import_vfx.py, docs/asset-mapping.md | S58 | Each mapping cites an art file from the repo or Cannabusy/2d-art | Read mapping table | Grenade icons, training dummy decoy, Fantasy Dungeon turret, PVFX effects from 2d-art effects.zip; mapping in asset-mapping.md | - | - | active |
| FX-008 | Replace placeholder effects with real repo art (P121 Phase B) | P121 §9; T-1215-1540CT; DES Part B | P1 | Open | content/shots.json, vfx.rs | - | No placeholder effect left in live content | FX-003 matrix | HP: Phase B "placeholder audit not done" | - | FX-004 | active |
| FX-009 | Special uniques (UT) get their own fitting effect; tiered gear keeps shared effects | T-1215-1540CT; DES B step 3 | P1 | Open | vfx.rs | - | Each signature unique has its own effect | Screenshots | - | - | FX-008 | active |
| FX-010 | Every effect picked or altered to suit this game; drop or alter one that does not fit | T-1215-1737CT (MEM) | P1 | Partial | render.rs | bcabea4 | Applied to every effect chosen | Review per effect in matrix | Applied once (Aura of Warding, BUG-004) | Standing rule for all FX work | - | active |
| FX-011 | Art stretched over an effect's reach is drawn see-through; reach shown by the ground ring | T-1215-1737CT; BUG-004 | P1 | Done | crates/client/src/render.rs | bcabea4 | Aura of Warding small and see-through | Client run; code comment | render.rs comment "Austin, 2026-12-15"; HP | - | - | active |
| FX-012 | Headless screenshot per effect for review | DES B step 4 | P1 | Done | crates/client/src/render.rs device_art_tests | S58 | One image per effect | Files exist | LOTL_DEVICE_SHOTS=dir writes a sheet of every device; LOTL_FX_SHOTS=dir every burst, status loop and mark (S58 review) | - | FX-002 | active |
| FX-013 | Missing-art register for everything in CR L (classes, monsters, items, effects) | CR L, #19 | P1 | Partial | docs/asset-mapping.md | - | Register covers all art kinds | Read | Items only (CR #19) | Effects, monsters missing | FX-003 | active |
| FX-014 | No placeholder sprites anywhere; distinctive art later for megarares and collectibles | MEM 2026-12-14 (M-rules); MEM 16:03 CT | P1 | Partial | content, assets | - | No placeholder sprite in live content | Art audit | Icons accepted for now (MEM) | Rot Spider zombie stand-in, Sky Predator grouse vs imp unanswered (MEM) | FX-013 | active |

Notes:
1. Playtest (T-1216-0434Z): the explosion has art, the object on the ground does not; Austin
   reports other classes have the same gap. FX-001 is the first case of FX-002.

## LOOT: equipment loot and rarity progression

Work on LOOT-001 to LOOT-008 started 2026-12-16 on branch `p121a/econ` (no commits when written).

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| LOOT-001 | Early rarity progression: Legendary and Divine genuinely rare in danger 1-10, while ordinary loot stays enjoyable | A §2, §3; T-1216-0434Z | P1 | Done | crates/shared/src/loot.rs | fc88a29 | Candidate by danger, off by default, measured per active hour against live | Kernel measurement + calculator | Live on the private VPS (--rarity-b in deploy/server.args; release run 49736316012 (0a60184, REV-002), still live in 49757691317 (eb7cf3e)). S59: live rarity flat at every danger (3.43% Legendary, 0.07% Divine a piece); `--rarity-candidate` (§3 table) measured per active hour (docs/economy-progression-2026-12-16.md §1) | Candidate numbers await Austin; bosses unchanged (LOOT-005) | LOOT-003 | live |
| LOOT-002 | D1-D10 profitability: no 200M-in-5-minutes; progression-appropriate value per hour | A §2, §3; T-1216-0434Z | P1 | Partial | loot.rs, shared/src/pricing.rs | fc88a29 | Measured sellable value and direct gold per hour per danger fall in the targets | Measurement doc | S59 guide value per active hour by danger, live and candidate (docs/economy-progression-2026-12-16.md §1) | Guide prices after rebalance open | LOOT-001, ECON-005 | active |
| LOOT-003 | Investigate the whole acquisition pipeline (base drops, kill rate, boss, elite, conditional rarity, independent rolls, class weighting, luck, Fortunate gear, Fortune consumables, set, UT, completion rewards, residents, upgrading, guide multipliers); say whether supply, guide value or both | A §2 | P1 | Done | loot.rs, kernel | S63 | Report attributes the excess to each source | Read report | `World::loot_log` + `kernel/tests/loot_sources.rs` (30 world-minutes, live vs deployed): realm elites are 66% of live guide value, both supply and multipliers; deployed flags 0 Legendary/Divine ([loot-sources-loot003-2026-12-16.md](loot-sources-loot003-2026-12-16.md)) | Residents rarely reach dungeons/events; those sources come from the per-kill tables | - | active |
| LOOT-004 | Danger-dependent ordinary rarity table (A §3 candidate: e.g. D1-2 Legendary 0.049%, Divine 0.001%) as a disabled candidate | A §3 | P1 | Done | loot.rs | fc88a29 | Table in config, off by default, selectable in calculator | Test and calculator | Live on the private VPS (--rarity-b in deploy/server.args; release run 49736316012 (0a60184, REV-002), still live in 49757691317 (eb7cf3e)). `progression::RARITY_P121A`, server `--rarity-candidate`, off pinned byte for byte (`econ_progression.rs`); calculator Economy panel | Values are candidates, not approved | - | live |
| LOOT-005 | Boss, elite, set and signature UT rarity tables evaluated separately; no universal multiplier that makes low bosses beat high ordinary farming | A §3 | P1 | Done | loot.rs | 77efed2 | Separate tables measured | Measurement | Live on the private VPS (--rarity-b in deploy/server.args; release run 49736316012 (0a60184, REV-002), still live in 49757691317 (eb7cf3e)). Austin approved B 2026-12-16 ("approve b"); `--rarity-b`: bosses by `RARITY_B_BOSS` (ordinary row 4 dangers up). Measured in docs/economy-s61-2026-12-16.md | Structure approved; numbers candidates | LOOT-004 | live |
| LOOT-006 | Measure per active hour: drops, each rarity, mean/median/percentile intervals, sellable value, direct currency; new and endgame characters, both modes, luck builds; live vs candidate | A §3 | P1 | Partial | crates/kernel/tests | fc88a29 | All figures in one report | Read report | S59 per-hour tables, fresh 700 and endgame 2,600 kills/h, mean/median/p90/p99 waits (docs/economy-progression-2026-12-16.md §1) | Softcore and luck builds as multipliers, not separate runs | LOOT-004 | active |
| LOOT-007 | Do not fix by guide price cuts alone; keep ordinary gear for new players | A §2, §3 | P1 | Open | - | - | Candidate changes supply, not only prices | Review | Constraint | - | - | active |
| LOOT-008 | Explicit loot ring table 1-20, steps apart, per-dungeon quality, pool types | CR S26 | P1 | Done | crates/shared/src/loot.rs | - | Effective odds unchanged | Tests | S26; loot-config.md | - | - | active |
| LOOT-009 | LootConfig with quality profiles, acquisition classes, six signature uniques out of the general pool | CR S38 | P1 | Done | loot.rs | - | Per-dungeon/boss rules | Tests | S38 | Acquisition classes proposed only (UD 4) | - | active |
| LOOT-010 | Candidate loot configuration (`loot::CANDIDATE`, `--loot-candidate`) | CR S42, S45; UD 1-3 | P1 | Experimental-off | loot.rs:514 | - | Off by default; calculator side by side | grep server flags | loot.rs:514 `pub const CANDIDATE`; MEM 2026-12-15 "candidate loot stays off" | Raises Rare+ 18-52%: conflicts with A (C3) | - | experimental |
| LOOT-011 | Acquisition classes and review batches A-G: which to apply, redistribute or keep odds | UD 4; CR S45 | P1 | Experimental-off | docs/acquisition-review.md | S68 | Austin's decision applied | Review | `--ut-exclusive` built: batches A+B+C+E+F (95 items) roll a blank in the general pool, no redistribution; event boss Untiered 1 in 400 to 1 in 713, Abyss 1 in 1,000 to 1 in 1,782; others unchanged ([ut-exclusive-loot011-2026-12-16.md](ut-exclusive-loot011-2026-12-16.md)). Proposals only | Reviewer decides switch-on (Austin's authority delegated) | Austin | experimental |
| LOOT-012 | Witchmire potions 12% or 10.5% | UD 2; HP decisions | P3 | Open | loot.rs | - | Decision recorded | Review | Live 12% | Austin | Austin | active |
| LOOT-013 | Danger 11-20 loot scaling (gear and potion chance stop at ring 10) | CR S18 | P1 | Open | loot.rs | - | Decided under A §3 table | Measurement | Investigated, nothing changed | Folded into LOOT-004 | LOOT-004 | active |
| LOOT-014 | Exclusive Untiered items also in generic pools (174 of 177); effect rings counted twice | CR S19; PCM 5 | P1 | Experimental-off | loot.rs | S68 | Decision on exclusivity | Review | Untiered pool deduplicated (S26); `--ut-exclusive` takes the 95 review-recommended exclusives off the general pool without redistribution (see LOOT-011) | Reviewer decides switch-on | Austin | experimental |
| LOOT-015 | Six signature uniques behave as designed; measured | CR S27, S43 | P1 | Done | kernel, tests/unique_utility.rs | - | 8 + 12 tests | Tests | S27, S43 | Numbers provisional (UD 10) | - | active |
| LOOT-016 | Unique rewards reviewed against identities; budgets; acquisition time per mode; slower routes | CR E, #9 | P1 | Partial | docs/unique-rewards.md | - | All uniques reviewed | Review | First definitions tested | Remaining uniques | - | active |
| LOOT-018 | Loot simulation from the real implementation: enemies, bosses, elites, dungeons, modes, luck, sets, UT | P121 §25 | P3 | Partial | tools/drop-calc, crates/kernel/tests | - | Simulation uses exact tables | Calculator test `build.py --test` | Drop calculator live/candidate (S42) | A §3 candidates not in it yet (A §10) | LOOT-004 | active |
| LOOT-019 | Personal loot by damage threshold, independent rolls, personal bags | LMEM 2026-12-12 | P1 | Done | kernel loot | - | - | Tests | Built before 2026-12-14 (H §7) | Not rechecked this pass | - | active |
| LOOT-020 | Drop rate calculator refreshed after each new dungeon | T-1214-1609Z; MEM | P3 | Partial | tools/drop-calc | - | Matches current content | `build.py --test` | Rebuilt with package a3bdb64 | Add A candidates (A §10) | LOOT-004 | active |
| LOOT-021 | Legendary and Divine really rare: some players days or weeks without a Legendary, Divine weeks to a full month; rates rise with tier, difficulty and drop boosts | Austin 2026-12-16 (T-1216-0603Z) | P1 | Done | crates/shared/src/progression.rs (`RARITY_B`, `RARITY_B_BOSS`) | 77efed2 | Per active hour, all sources, inside REVIEW-CHARTER §3.4 | `measure_rarity_b`; `rarity_b_rows_sum_climb_and_bosses_lead` | Live on the private VPS (--rarity-b in deploy/server.args; release run 49736316012 (0a60184, REV-002), still live in 49757691317 (eb7cf3e)). Danger 20 endgame: Legendary 5 h, Divine 35 h mean (p90 81 h); danger 1-10 worst route Legendary 0.09/h, Divine 1 per 145 h (docs/economy-s61-2026-12-16.md) | Numbers are candidates | LOOT-005 | live |
| LOOT-022 | Abyss last boss on its own finale row: about 0.10-0.20 Legendary and 0.015-0.03 Divine a clear, at most 2x danger-20 endgame ordinary farming per hour | REV-012 (reviewer for Austin) 2026-12-16 | P1 | Done | progression.rs `FINALE_OWN`/`FINALE_OTHER`, item.rs `drop_final_boss_with`, world.rs both throne paths | S66 | Per clear inside targets; per hour against D20 ordinary on the measured clear and collapse cycle | `abyss_finale.rs` (flag, rows, real clear); drop-calc `build.py --test` | 0.10 L / 0.015 D a clear (REV-017; first build 0.12 / 0.018); clear 203 s (5) / 156 s (8); collapse about every 50 min a realm; cycle 1.53x / 1.56x D20 ordinary; [abyss-finale-rev012-2026-12-16.md](abyss-finale-rev012-2026-12-16.md); live in release 49767484756 (df28be3) | Hopping every collapse in a world ~2.1x; clear minutes alone ~9x | LOOT-021 | live |

Notes:
1. Playtest of the live build 8bf5ec9 (T-1216-0434Z): over 200M of guide value in about five minutes
   in D1-10; D14-20 feels closer to right. Both supply and guide value must be examined (LOOT-003).

## PET: pets and eggs

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| PET-001 | Formula C kept as main experimental pet candidate; live baseline kept | P121 §26; D1339 §3; CR S46 | P3 | Experimental-off | crates/shared/src/pet.rs:436-470 | - | `--egg-formula-c` off by default | grep server flags | pet.rs comment; MEM 2026-12-15 | Activation is Austin's (P121 §45) | Austin | experimental |
| PET-002 | Incubator, hatch-up, Forager, duplicate sinks as options | P121 §26; CR S46; UD 16 | P3 | Done | pet.rs | - | Each an option, off | Tests pet_config.rs | Live on the private VPS (--egg-incubator-top=Rare, --egg-hatch-up=no-divine in deploy/server.args; release run 49736316012 (0a60184, REV-002), still live in 49757691317 (eb7cf3e)). S46 | Austin's decisions | Austin | live |
| PET-003 | Egg and pet lifecycle telemetry; overlap of resident/tester egg columns | CR S46; UD 17 | P3 | Partial | kernel pet_econ, economy.tsv | - | Columns without overlap | Read TSV | Telemetry live (S46) | Overlap open (UD 17) | - | active |
| PET-004 | Only Divine eggs at danger 19-20 (rarity roll passes Divine from tier 19) | CR S41 | P3 | Open | pet.rs | - | Decided via Formula C | Measurement | Investigated, nothing changed | - | PET-001 | active |
| PET-005 | Hi-res pets only; pets live in the Hideout | LMEM 2026-12-12 | P3 | Done | content, client | - | - | Not rechecked | LMEM | - | - | active |
| PET-006 | Legendary and Divine eggs incredibly rare (at least as rare per hour as the same gear rarity) | Austin 2026-12-16 (T-1216-0603Z) | P1 | Done | pet.rs `D_QUALITY`, `--egg-formula-d`; world.rs event-boss eggs | 77efed2 | Per hour rarer than gear at every danger | `formula_d_rows_sum_and_are_far_rarer_than_c`; `measure_rarity_b` | Live on the private VPS (--egg-formula-d in deploy/server.args; release run 49736316012 (0a60184, REV-002), still live in 49757691317 (eb7cf3e)). Danger 20: Legendary egg 21 h, Divine 140 h at 700 kills/h; live Divine is 51% of eggs at tier 10 | Pet Sitter and hatch-up: use existing `--egg-incubator-top=Rare --egg-hatch-up=no-divine` | PET-001, PET-002 | live |
| PET-007 | No guaranteed or bought Legendary/Divine eggs (pass, calendar, Pet Sitter) | REV-011 (reviewer for Austin) 2026-12-16 | P1 | Done | journey.rs `cap_egg`, pet.rs `EggConfig::guaranteed_top`, client pets/missions | S64 | Pass and calendar eggs at most Rare; Pet Sitter window shows only what it sells | `egg_sources.rs` | Live on the private VPS (--egg-guaranteed-top=Rare in deploy/server.args; release run 49757691317 (eb7cf3e, REV-007/REV-012)). `--egg-guaranteed-top=Rare` + `--egg-incubator-top=Rare`; source list in [egg-sources-rev011-2026-12-16.md](egg-sources-rev011-2026-12-16.md) | Abyss last boss still guaranteed ~0.69 L / 0.16 D per clear (decision) | PET-006 | live |

## GATH: gathering and resource production

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| GATH-001 | Ordinary ore 333-500 an active hour: 2-3 h per 999 stack; higher tiers slower | A §4; T-1216-0434Z | P1 | Done | crates/shared/src/gather.rs, kernel/src/gather.rs | fc88a29 | Measured ore/h per metal inside the targets for ordinary, advanced, optimized setups | Kernel measurement doc | Live on the private VPS (--gather-candidate in deploy/server.args; release run 49736316012 (0a60184, REV-002), still live in 49757691317 (eb7cf3e)). S59 live 4,000-13,000 ore an active hour; `--gather-candidate` advanced miner inside every §4 band (docs/economy-progression-2026-12-16.md) | Candidate, not approved | - | live |
| GATH-002 | Per-metal candidate targets: Copper 450-500, Iron 425-475, Silver 400-450, Gold 375-425, Cobalt 350-400, Crimsonite 275-350, Riftstone 200-300 an hour | A §4 | P1 | Done | gather.rs | fc88a29 | Disabled candidate config reaching these | Measurement | Live on the private VPS (--gather-candidate in deploy/server.args; release run 49736316012 (0a60184, REV-002), still live in 49757691317 (eb7cf3e)). `progression::GATHER_P121A`, per-metal yield and working time, off by default | Note 2 | GATH-001 | live |
| GATH-003 | Audit every gathering resource: node density, capacity, respawn, action time, success, yield, tools, skill, Prospector, modifiers, travel, residents, routes, by danger | A §4 | P1 | Done | gather.rs, world.rs, brain.rs | S63 | Table per resource | Read report | Table per resource: [gathering-audit-gath003-2026-12-16.md](gathering-audit-gath003-2026-12-16.md) (S59 `measure_gathering` + rules checked today) | Prospector 3/4 pieces projected (not wearable) | - | active |
| GATH-004 | Optimized bonuses do not trivialize the investment; tool and skill progression kept | A §4 | P1 | Done | gather.rs, content sets | S67 | Optimized setup stays within ~1.5x ordinary (reviewer, REV-017 list) | `gathering_gear_cannot_trivialize_the_work`; `measure_gathering` | Optimized/ordinary 1.32-1.44x for every ore and coal (gear +15% Prospector 2, the only gathering row; 3-4 pieces unwearable: three armours + ring); tools gate access only; [gathering-gath004-2026-12-16.md](gathering-gath004-2026-12-16.md) | Fishing 1.93x (3 s working), under GATH-006 | GATH-003 | active |
| GATH-005 | Same analysis for herbalism, fishing, other gathering | A §4; P121 §18 | P1 | Done | gather.rs, fishing | S63 | Per-hour figures per profession | Measurement | Herb/essence/kill ore by ring at 700 and 2,600 kills/h (no herb nodes); fishing vs mining by value ([gathering-audit-gath003-2026-12-16.md](gathering-audit-gath003-2026-12-16.md)) | Early fishing worth ~5x early mining by reference value; fish values are GATH-006, Austin | GATH-003 | active |
| GATH-006 | Fishing value 3.75M/h re-evaluated; it is item value, not gold; no immediate nerf | P121 §18; T-1215-1333CT; UD 18 | P1 | Done | fishing | S67 | Re-evaluated with corrected yields | Report | Route-limited T6 1.37M/h (3.75M was continuous); fishing/mining 1.2-1.8x at T0 tools, 0.24-0.8x from T1; no change; [fishing-value-gath006-2026-12-16.md](fishing-value-gath006-2026-12-16.md) | Fish prices stay Austin's (ECON-006) | GATH-005 | active |
| GATH-007 | Fishing gives 1-3 fish and the rod's tier species | CR S47 | P0 | Done | kernel fishing | - | Tests | Tests fishing.rs | S47; fishing-rng-correction.md | - | - | active |
| GATH-008 | Resources stack to 999 | LMEM 2026-12-12 | P1 | Done | item.rs | - | - | - | LMEM; A §4 premise | - | - | active |
| GATH-009 | Kill-dropped Iron Ore must not undercut the mining band (live 208-390 an hour endgame vs iron 425-475) | Austin 2026-12-16 07:04 UTC; REV-004 | P1 | Done | loot in kernel world.rs, `--kill-ore-candidate`, `progression::KILL_ORE_PCT` | S62 | Kill ore well under the band | `kill_ore_candidate_cuts_kill_ore`; `measure_recipes_and_scrap` | Live on the private VPS (--kill-ore-candidate in deploy/server.args; release run 49757691317 (eb7cf3e, REV-007/REV-012)). Candidate: 42-78 an hour endgame, 11-21 fresh (docs/crafting-hours-s62-2026-12-16.md) | - | GATH-002 | live |

Notes:
1. Rough bound only: 15 ore per 3 s action is 18,000 an hour if a vein never ran dry; real
   rates are capped by veins and respawn (600 s). Austin's playtest says ore is far too fast.
   Measurement still needed (GATH-003).
2. Names in the repo: ores Copper, Iron, Silver, Gold, Cobalt, Crimsonite, Riftstone; refined
   metals are **ingots** (Copper ... Crimsonite Ingot, and **Riftsteel** Ingot from Riftstone
   ore; items.json:393-399). A §4-§6 say "bars"; this register treats bars = ingots.

## CRAFT: refining and crafting recipes

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| CRAFT-001 | Refined material recipes: ores, ingots, fuel, secondary materials feed crafting, forging, upgrades and enchanting; no unused resource, no obsolete recipe | A §5; T-1216-0434Z | P1 | Partial | crates/shared/src/workshop.rs, kernel/src/stations.rs | fc88a29 | Every raw has refining demand; every refined has crafting/upgrade demand | Dependency graph export (CRAFT-003) | S59 crafting graph: copper ingots unused, forge upgrade took iron ore only; bar upgrade candidate uses the tier's metal (docs/crafting-graph-2026-12-16.md) | Bench and station recipes open | GATH-001 | active |
| CRAFT-002 | Divine upgrade investment: rarity upgrades consume refined materials in substantial, tier-specific amounts (A §6) | A §6; T-1216-0434Z | P1 | Done | workshop.rs:166-197 | S62 | Common-to-Divine self-farmed time T1-3 2-4 h ... T10 25-50 h; disabled candidate | Kernel measurement of time per path | Live on the private VPS (--upgrade-candidate, --recipe-candidate in deploy/server.args; release run 49757691317 (eb7cf3e, REV-007/REV-012)). S62: forge steps in bars of the tier metal + essence, 60/40 of §6 hours for the at-level payer, min 20 essence a step; T10 Common to Divine 2,027 riftsteel bars + 3,150 essence (docs/crafting-hours-s62-2026-12-16.md) | Endgame payers pay the same in fewer hours | CRAFT-001, GATH-001 | live |
| CRAFT-003 | Audit and export the full crafting dependency graph (ore, ingot, fuel, secondary, processing, smelting, crafting, forging, upgrade, enchanting, stations) | A §5; P121 §34 | P1 | Done | workshop.rs, stations.rs | fc88a29 | Graph file lists every recipe and resource | Read export | docs/crafting-graph-2026-12-16.md; no loop or implementation defect found | - | - | active |
| CRAFT-004 | Specialisation: players can gather, refine or fight and trade materials with each other | A §5 | P1 | Done | Market | S68 | Materials tradable; recipes need them | `crafting_trade.rs every_recipe_input_trades_on_the_market` | Every deployed recipe input (18: herb, iron ore, essence, 7 ores, coal, 7 ingots, Divine Catalyst) is tradeable and in the Market search; recipes need bars + essence since REV-007 ([crafting-craft004-005-2026-12-16.md](crafting-craft004-005-2026-12-16.md)) | - | CRAFT-001 | active |
| CRAFT-005 | More plan-only recipes; measured costs | CR F, #10 | P1 | Done | workshop.rs (plans) | S69 | Several recipes measured | Tests | All 28 blueprints costed under the recipe candidate (S62: 1.3-7.1 h fresh); against their home-dungeon drop 0.6-1.8x (median 1.3x), both 1.4-7 h ([crafting-craft004-005-2026-12-16.md](crafting-craft004-005-2026-12-16.md)) ; REV-019 candidate `--ut-rare` (off): Untiered home rows /25, plan rows /20, a blueprint uses up its plan: drop 36-127 h fresh (median ~73 h), blueprint/drop 1.02-1.67x ([ut-rare-rev019-2026-12-16.md](ut-rare-rev019-2026-12-16.md)) | More plan-only recipes wait on the content freeze; `--ut-rare` waits on the reviewer; 5 pieces outside 40-100 h | CRAFT-001 | active |
| CRAFT-006 | Crafting and processing profitability per recipe | P121 §34 | P3 | Done | tools | S63 | Inputs, outputs, margins per recipe | Report | `econ_loops::measure_recipe_margins`: smelting +20-25%, consumables near break-even, tools -50-95%, bench T3+ and last forge steps far above inputs at guide ([upgrade-paths-upg002-2026-12-16.md](upgrade-paths-upg002-2026-12-16.md)) | Guide multipliers are ECON-006, Austin | CRAFT-003 | active |
| CRAFT-007 | Smelting at the forge (2 ore per ingot, coal for top metals) | LMEM (class-redesign: mining/fishing/ingots); code | P1 | Done | workshop.rs:213-232 | - | OP_SMELT works | tests/workshop.rs | `SMELT_ORE` = 2 | A §6 assumes 3 ore per bar (note 3) | - | active |
| CRAFT-008 | Crafting recipes relative to rarity, tier and difficulty; nothing costs "practically nothing" | Austin 2026-12-16 (T-1216-0603Z) | P1 | Done | progression.rs `bench_cost`, `station_upgrade_cost`, `BLUEPRINT_*_X`; stations.rs | S62 | Bench, station upgrades, blueprints scale with tier in bars of the tier's metal | `recipe_candidate_bench_takes_bars`, `recipe_candidate_station_upgrade_takes_bars`; `measure_recipes_and_scrap` | Live on the private VPS (--recipe-candidate in deploy/server.args; release run 49757691317 (eb7cf3e, REV-007)). S62: bench, station upgrades, blueprints and tools in bars + essence, no raw ore; station tier 2 1,000 essence + 600 iron bars (15.7 h), tier 3 4,000 essence + 1,500 gold bars (37.6 h); screenshots in previews/crafting-costs-s62 (docs/crafting-hours-s62-2026-12-16.md) | Station timers unchanged (2 / 10 min) | CRAFT-001, UPG-001 | live |
| CRAFT-009 | Scrapping gives far less, from the item's actual craft recipe | Austin 2026-12-16 (T-1216-0603Z) | P1 | Done | `World::scrap_recipe`, stations.rs OP_SCRAP, `--scrap-candidate` | 77efed2 | <= ~10% of its own recipe, no profit loop | `scrap_candidate_gives_far_less`, `no_profitable_forge_and_scrap_loop` | Live on the private VPS (--scrap-candidate in deploy/server.args; release run 49757691317 (eb7cf3e, REV-007/REV-012)). 5% (live 15%) of its blueprint or bench recipe plus its forge path | - | UPG-006 | live |

Notes:
1. Grep of workshop.rs: ingots appear in `bench_ingots` (T3+ bench gear) and blueprint forging
   (`ingots: u16`); forge rarity upgrades (`forge_ore`) cost raw ore only. This matches Austin's
   playtest note that the new ores, bars and smelting are not used enough by recipes.
2. Example from the live formula: T10 item Common to Divine = 10 x (1+4+9+16) x 12 = 3,600 ore
   in total, a few hours at most at today's rates (GATH-001). A §6 candidate: 10 / 30 / 120 /
   350 bars per step for a middle tier, plus secondaries.
3. Conflict C8: live smelting ratio is 2 ore per ingot (Austin's first number via the item
   viewer); A §6 says "assuming three ore per refined bar" as illustration. A wins for candidates;
   live stays at 2 until reviewed.

## UPG: equipment rarity upgrading

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| UPG-001 | Hideout upgrades no longer reach Divine too easily | A §6; T-1216-0434Z | P1 | Done | workshop.rs | S62 | See CRAFT-002 targets | Measurement | Live on the private VPS (--upgrade-candidate, --recipe-candidate in deploy/server.args; release run 49757691317 (eb7cf3e, REV-007/REV-012)). See CRAFT-002, CRAFT-008 (S62) | Candidate | CRAFT-002 | live |
| UPG-002 | Evaluate every path: each rarity step, direct rarity, tier, special, set, UT; restrictions and exceptions; total materials and self-farmed time | A §6 | P1 | Done | workshop.rs | S63 | Table per path | Report | Table per path (rarity steps, direct, tier, awakened, reroll, set, UT, station tiers) with hours: [upgrade-paths-upg002-2026-12-16.md](upgrade-paths-upg002-2026-12-16.md) | Tier upgrade does not exist by design | GATH-003 | active |
| UPG-003 | Tier- and item-specific recipes; higher tiers need more valuable refined resources | A §6 | P1 | Open | workshop.rs | - | Recipe per tier band | Review | One formula for all items today | - | CRAFT-001 | active |
| UPG-004 | No upgrade failure gambling; no paid shortcuts; predictable progression | A §6 | P1 | Done | workshop.rs `forge_plan` | - | Upgrade deterministic | Code read | `forge_plan` has no failure roll | Keep in candidates | - | active |
| UPG-005 | Compare combat-acquired vs manufactured equipment; neither invalidates the other | A §6, §7 | P1 | Done | - | S65 | Measured time per route | Report | REV-010 decision (b): `--divine-catalyst`, Legendary to Divine step takes a drop-only Divine Catalyst (10x rarity B Divine chance); crafted 9.5-10x faster than a drop at D1-10 but 152-2,861 h fresh ([divine-catalyst-rev010-2026-12-16.md](divine-catalyst-rev010-2026-12-16.md)); live in release 49767484756 (df28be3) | Catalyst guide 25M provisional (Austin); one catalyst serves any tier | LOOT-006, UPG-002 | live |
| UPG-006 | Prevent profitable loops, multiplication, rarity bypass, arbitrage from defects; rarity effects and enchantment interactions checked | A §6 | P0 | Done | workshop.rs, stations.rs | S63 | Tests for scrap/upgrade/list loops | Tests | `econ_loops.rs`: 0 loops and 0 shop arbitrage under every config with `--recipe-candidate` (the deployed flags among them); rarity bypass and reroll checked; world craft-and-scrap loop only loses ([econ-loops-upg006-2026-12-16.md](econ-loops-upg006-2026-12-16.md)) | Live recipes (all candidates off) keep 132 blueprint-scrap loops and a T1 shop arbitrage, gone with `--recipe-candidate` | - | active |
| UPG-007 | Anvil/forge raises an item's rarity and stats instead of swapping it | LMEM 2026-12-11 | P1 | Done | workshop.rs OP_FORGE | - | - | tests/workshop.rs | Code | Costs revised by CRAFT-002 | - | active |
| UPG-008 | Hideout stations: 3 tiers each, upgrade timers | LMEM 2026-12-11 | P1 | Done | workshop.rs `UPGRADE_SECS` | - | - | Tests | Code | Timers: STAB-010 | - | active |

## ECON: economy design, currency, valuation, accounting and audit

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| ECON-001 | One interconnected resource flow analysis (sources, quantities, refining, crafting, upgrades, consumption, destruction, residents, demand, supply, acquisition time, provisional value) before the valuation registry | A §7 | P1 | Done | docs | S68 | Table per resource and equipment category | Read report | [resource-flow-econ001-2026-12-16.md](resource-flow-econ001-2026-12-16.md): every material, equipment band and gold flow, sources/rates/consumers/sinks/residents/value from the measured S62-S68 reports; four imbalances for ECON-002/006 | Before ECON-006 | LOOT-006, GATH-003, CRAFT-003 | active |
| ECON-002 | Guide prices not assumed valid after rebalancing | A §7 | P1 | Done | shared/src/pricing.rs | S69 | Guides recomputed after A changes | Review | [guides-econ002-2026-12-16.md](guides-econ002-2026-12-16.md): plain gear guides are 3-11x the workbench recipe at material guides from T3 up (one essence price can't match all tiers); rarity guides 1.8-17x the forge route, but the Market lists plain so they only reach insurance; Divine dominated by the 25M catalyst; T9/T10 Divine capped at 2,000M | The anchor (real-money gear ladder vs hour-based materials) and per-item values are ECON-006 (Austin) | ECON-001 | active |
| ECON-003 | Audit calculator includes rarity candidates, resource production and upgrade costs | A §10 | P1 | Done | tools/drop-calc, tools/audit-export | S69 | Calculator shows all three | `build.py --test` | Drop calculator Economy panel: old live against deployed (rarity B for kills and bosses, P121-A kept for reference), ore and bar rates, forge bars + essence + the Divine Catalyst wait by payer ring, Abyss finale; `build.py --test` 9 passed; screenshot previews/econ003/drop-calc-economy.png (project files) | Audit package (tools/audit-export) rebuild is ECON-015/017 | LOOT-004, GATH-002, CRAFT-002 | active |
| ECON-004 | Final dashboard lets gathering speed, refining ratio, upgrade cost, loot and valuation be varied together | A §10; P121 §41 | P3 | Open | tools/audit-export | - | Interactive controls for each | Open dashboard | - | - | ECON-003 | active |
| ECON-005 | Farming profitability targets by activity (OSRS-inspired) | P121 §17 | P3 | Partial | docs/gold-generation-model.md | S69 | Measured vs targets per activity | Report | [profitability-econ005-2026-12-16.md](profitability-econ005-2026-12-16.md): combat in band only at D1-2 (117K), 9-730x over from D4 (gear guide ladder); gathering 0.5-1.2x of §17 | Crafting, per-boss bossing, net-of-costs columns not measured; anchor is ECON-006 (Austin) | LOOT-006 | active |
| ECON-006 | Complete per-item valuation registry (every item and variant; no universal UT price) | P121 §22, §23; D1339 Item valuation | P3 | Open | tools/audit-export | - | Every obtainable item valued with method | Read registry | - | After ECON-001 (A §7) | ECON-001 | active |
| ECON-007 | Rare and megarare classifications with guide and acquisition targets | P121 §24 | P3 | Open | docs | - | Each item classified | Review | - | - | ECON-006 | active |
| ECON-008 | Economic philosophy: long-term player-driven economy; do not copy OSRS numbers | P121 §13; D1339 Economic principles | P3 | Done | docs/economy.md | - | Guiding rule | Review | Constraint | Ongoing | - | active |
| ECON-009 | Currency issuance: gold primary, 1M gold about $1; all values provisional | P121 §15; D1339 Gold; MEM 2026-12-15 | P3 | Done | town::GOLD_SCALE | - | Scale in code | grep | LMEM 2026-12-12 coin item 250 | Values provisional | - | active |
| ECON-010 | Replace renewable gold pouches with dungeon-only coin stacks; keep existing pouches | P121 §16 | P3 | Experimental-off | progression.rs `DUNGEON_COINS`, world.rs `roll_loot` | S69 | Disabled candidate; pouches kept | Test | `--dungeon-coins` (off): no kill pouches; the clearing boss of an ordinary dungeon gives each player a personal §16 coin roll (34,500 expected at D20), no luck, mode currency multiplier, minted into the ledger in the bag; `kernel/tests/dungeon_coins.rs` 3 passed; measured 1.4-5x the stage gold targets from danger 7 with 5 min between clears ([dungeon-coins-econ010-2026-12-16.md](dungeon-coins-econ010-2026-12-16.md)) | Table numbers vs gold targets (Austin, ECON-025); bags not saved across restarts; enemy coin tables not built | - | active |
| ECON-011 | Currency accounting: creation, transfer, removal by wallet type | P121 §36; CR C2, C3 | P3 | Partial | kernel econ.rs, economy.tsv | - | Every listed flow separate | Read TSV columns | Telemetry by mode, admin apart (CR #5), calendar gold (S12), tax burn (S13), admin gold (S11) | Human vs resident vs sequestered split partly (S48) | - | active |
| ECON-012 | Item lifecycle accounting (generated, held, listed, destroyed) | P121 §37 | P3 | Partial | kernel econ | - | All listed counts | Read TSV | Destroyed items in telemetry (S7) | Others | - | active |
| ECON-013 | Configurable economy simulation, population scenarios, short and long term | P121 §38 | P3 | Open | tools | - | Simulation runs scenarios | Run | gold-generation-model.md is a model, not a simulation | - | ECON-001 | active |
| ECON-014 | Administrative economy dashboard (reporting infrastructure) | P121 §39 | P3 | Open | - | - | Reports listed in §39 | Review | - | Conflict C4 | ECON-011 | active |
| ECON-015 | Comprehensive economic audit from latest source | P121 §40 | P3 | Open | tools/audit-export | - | Audit covers §40 list | Read | Package a3bdb64 is the last | Rebuild at 8bf5ec9+ (HP) | ECON-006 | active |
| ECON-016 | Interactive offline economy dashboard | P121 §41 | P3 | Open | tools/audit-export | - | Opens offline | Open file | Calculator exists (drop-calc) | - | ECON-015 | active |
| ECON-017 | Audit package consistent: one commit, no stale data | P121 §42; CR S24 | P3 | Partial | tools/audit-export | - | Package from one commit | build_package.py | S24; 23/23 checks at a3bdb64 | TEST_SERVER still a3bdb64 (HP); UD/PCM stale (C2, C5) | - | active |
| ECON-018 | Research references recorded | P121 §43 | P3 | Open | docs | - | Reference list in audit | Read | - | - | ECON-015 | active |
| ECON-019 | Central economy configuration; every number exposed; Austin tunes prices and drops himself | CR C1, #6; LMEM 2026-12-14 14:28 | P3 | Partial | docs/economy-config.md | - | Every number in data | Read | Foundation (CR #6) | Not all in data | - | active |
| ECON-020 | Reward multipliers per mode and category as data, applied once | CR B, #2 | P3 | Done | kernel | - | Tests | Tests | CR #2 (protocol 95) | Knob pages not seen on screen | - | active |
| ECON-021 | Pricing layers: base, equipment, guide, NPC buy, NPC sell, trade history; price limit | P121 §28; D1339 Pricing; CR S48 | P3 | Done | shared/src/pricing.rs | - | Layers separate | tests/pricing_layers.rs | S48 | `VALUE_CAP` lift open (UD 20) | - | active |
| ECON-022 | Death and mode rulings: Permadeath destroys worn and carried; Softcore keeps 4 worn, loses rest; insurance removed; one economy for both modes | MEM 2026-12-14 16:03 CT; CR A, S7, S8 | P0 | Done | kernel | a8859c3 | Tests | Tests modes.rs, cross_mode.rs | S7, S8, S47 | - | - | active |
| ECON-023 | NPC shop sells T0-T3 only, prices unchanged; shop never buys | MEM 2026-12-14; CR S10; LMEM | P3 | Done | town::SHOP_GEAR_MAX_TIER | - | Test | Test | S10 | - | - | active |
| ECON-024 | Softcore currency multiplier; tax and sink configuration | P121 §45 | P3 | Open | - | - | Configurable, decision pending | Review | - | Austin | Austin | active |
| ECON-025 | Gold issuance by stage; free time-gated gold 46,000/day flat | UD 24 | P3 | Open | - | - | Decision | Review | - | Austin | Austin | active |
| ECON-026 | Admin free shop and god mode only for listed accounts, out of records and statistics | CR C3, O, #7 | P0 | Done | kernel `Character.tester` | - | Tests | Tests | CR #7 | - | - | active |

## RES: resident bot economy (approved correction, P121 §14)

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| RES-001 | Remove residents' starting gold and passive daily gold | P121 §14; D1339 Resident economy | P1 | Done | kernel residents | 59bf346 | No grant in code; test | Test | `RESIDENT_GOLD` = 0, residents' daily loop removed, `grant_daily` and journey gold skip residents; tests/resident_economy.rs, econ_watch.rs asserts resident gold_made = 0 | Existing resident balances kept (no wipe, RES-005) | - | active |
| RES-002 | Residents never buy on the Market, place no buy orders | P121 §14; LMEM 2026-12-12 | P1 | Done | kernel residents | 59bf346 | No purchase path; test | Test | `World::trade` refuses Market buy offers and Shop purchases for residents; tests/resident_economy.rs `residents_never_buy_but_sell` | - | - | active |
| RES-003 | Residents keep selling legitimately obtained items; get gold only from loot and sales; no mission, calendar, membership or pass currency; no replenished budgets; no fake trades | P121 §14 | P1 | Partial | kernel | 59bf346 | Tests per rule | Tests | Sales still work (test); no daily, calendar or journey gold for residents (tests) | Mission, membership and pass paths not separately tested | RES-001 | active |
| RES-004 | Resident balances tracked apart: loot gold, sales gold, previously granted, production, listings, human-to-resident sales, unsold stock; resident gold reported as sequestered | P121 §14, §36 | P1 | Partial | economy-residents.tsv | - | All listed columns | Read TSV | S48 split residents into `economy-residents.tsv` | Origin split missing | - | active |
| RES-005 | No deletion of existing balances without established origin and reviewed migration; no wipe of human balances | P121 §14; A §10 | P0 | Done | - | - | No migration run | git log | No wipe made | Ongoing | - | active |
| RES-006 | Resident listing strategy configurable for higher populations; listing prices for enchanted gear | P121 §14, §45; UD 23 | P3 | Open | - | - | Config | Review | - | Austin | Austin | active |

## MKT: Market

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| MKT-001 | Enchantments removed on listing (normalization kept); rarity normalization unresolved | P121 §27; D1339 Market normalization; UD 22 | P3 | Partial | town::listing | - | Decision on rarity | Review | docs/market-normalization-review.md | Rarity on listings: Austin | Austin | active |
| MKT-002 | No Market buy limits; abuse protection without economic limits | MEM 2026-12-14 16:03 CT; CR S9, S16, S34 | P3 | Done | town::buy_limit | - | Tests | Tests | S34 "no limit for every category" | PCM 8 stale (C5) | - | active |
| MKT-003 | Durable server-side transaction records (id, item, price, qty, time, parties) | P121 §29; CR S14 | P3 | Partial | kernel Exchange::trades, market-trades.tsv | - | Every §29 field | Read TSV | S14 | Fields not checked against §29 list | - | active |
| MKT-004 | 64-bit prices across wire, UI, saves | CR S15 | P3 | Done | protocol 107 | - | - | Tests | S15 | - | - | active |
| MKT-005 | Market statistics: high buy, low sell, last trades, volumes | P121 §30 | P3 | Open | - | - | Stats per item | Review | Hourly prices TSV (S14) | - | MKT-003 | active |
| MKT-006 | 5-minute, hourly, daily aggregates | P121 §31 | P3 | Open | - | - | Aggregates | Review | - | - | MKT-003 | active |
| MKT-007 | High-low spread and flipping reports | P121 §32 | P3 | Open | - | - | Report | Review | - | - | MKT-005 | active |
| MKT-008 | Shock and dip detection | P121 §33 | P3 | Open | - | - | Report | Review | - | - | MKT-006 | active |
| MKT-009 | Read-only public Market API design; activation Austin's | P121 §35, §45 | P3 | Open | - | - | Design doc | Review | - | Activation off | - | active |
| MKT-010 | Global cross-world Market | CR S23, S31; PCM 2 | P3 | Deferred | docs/cross-world-market-requirements.md | - | Design only | Read doc | Implementation not authorized | - | Austin | deferred |
| MKT-011 | Abuse telemetry and thresholds; chargeback policy | CR S48; UD 25 | P3 | Partial | kernel watch | - | Thresholds decided | Tests econ_watch.rs | Telemetry built (S48) | Thresholds provisional | Austin | active |
| MKT-012 | Market tax burned on purse moves | CR S13 | P0 | Done | kernel | - | Test | Test | S13 | - | - | active |

## MON: monetization, membership and battle pass

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| MON-001 | Recurring reward model: free up to 15M, members up to 30M (monthly vs seasonal open) | P121 §19, §45 | P3 | Open | - | - | Configurable model | Review | - | - | ECON-013 | active |
| MON-002 | Seasonal battle pass model: 60-90 days, ~50 levels, premium returns ~75% of price in gold | P121 §20 | P3 | Open | - | - | Model with schedule | Review | - | Price Austin's | - | active |
| MON-003 | Free to play; optional membership; monetization principles | P121 §21; D1339 Monetization | P3 | Partial | docs/monetization-architecture.md | - | Principles documented | Read | S48 doc | Not built | - | active |
| MON-004 | No payments active; no public Steam release | A §10; P121 §45; D1339 Authorization | P0 | Done | - | - | Nothing wired to payments | grep | None present | Until Austin approves | - | active |
| MON-005 | Login calendar 500K/month; battle pass 1M/month (older figures) | LMEM 2026-12-13 04:46 | P3 | Superseded | - | - | - | - | - | See Superseded table (C9) | - | superseded |
| MON-006 | Daily missions, world events, battle pass, login calendar | LMEM 2026-12-12 | P3 | Partial | client missions, kernel | - | All four live | Client | Missions and calendar exist (H) | Pass not built | MON-002 | active |

## BENCH: measurements and benchmarks

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| BENCH-001 | S53 survival rows primary; dodge variant beside; old rows historical with leash defect named | P121 §4; CR S53 | P2 | Done | crates/kernel/tests/class_bench.rs | - | Report layout as stated | Read class-benchmarks.md | S53; benchmark-method-and-encounters.md | - | - | active |
| BENCH-002 | Equipment measured by intended function (S50); support, gathering, economic gear not by DPS only | P121 §11; D1339 §2 | P2 | Open | tests/equipment_measure.rs | - | Each item measured by function | Report | S39 measurements exist; S50 not run (UD "S50 not yet run") | - | - | active |
| BENCH-003 | Multi-seed reruns for one-seed findings | UD 13; P121 §4 | P2 | Open | class_bench.rs | - | Seeds and spread reported | Report | - | - | - | active |
| BENCH-004 | Abyss benchmark with realm-collapse harness; do not change progression for the harness | P121 §12; H S53 "Not done" | P2 | Open | - | - | Each stage measured: requirements, difficulty, time, clear rate, rewards | Report | H line 3910 | - | - | active |
| BENCH-005 | Prospector and Alchemist 3/4-piece bonuses wearable; Alchemist 2-piece effect | UD 6, 7 | P2 | Open | content/items.json | - | Decision and measurement | Review | - | Austin | BENCH-002 | active |
| BENCH-006 | Echo Chamber vs Architect's Seal; Equilibrium cost; six signature numbers; pet starts a Black Rot chain | UD 8-11 | P2 | Open | - | - | Decisions with measurements | Review | S43 measurements | Austin | Austin | active |
| BENCH-007 | Class measurement in the kernel for all 20 classes | CR S32 | P2 | Done | class_bench.rs | - | All classes | Test run | S32 | - | - | active |
| BENCH-008 | Equipment work (chains, five corrections, Echo Chamber, Prospector, Alchemist, Shattered Veil, bugs B1-B3) | CR S35-S37, S39 | P2 | Done | kernel devices::Chain, tests/equipment_*.rs | - | Tests | Tests | `struct Chain` on main (grep) | Numbers provisional | - | active |

## CLASS: classes

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| CLASS-001 | Druid investigated on its own: each Charm and form benchmarked; forms worth leaving ranged safety | P121 §7; UD 13 | P2 | Open | - | - | Per-form report; candidates off | Report | HP: "Not done" | Adjustments Austin's | - | active |
| CLASS-002 | Bard a desirable support, playable solo: personal DPS, group buffs, survival | P121 §8 | P2 | Open | - | - | Report; candidates off | Report | HP: "Not done" | - | - | active |
| CLASS-003 | No generic class-wide stat increases; no automatic nerfs | P121 §7; T-1215-1333CT | P2 | Done | - | - | Constraint | Review | None made | Ongoing | - | active |
| CLASS-004 | Balance each class set alone for endgame; at least three builds per class | LMEM 2026-12-14 11:32 | P2 | Partial | tests/builds.rs | - | Three builds measured per class | Test | builds.rs exists | Not rechecked | - | active |
| CLASS-005 | Similar classes share equipment | LMEM | P2 | Done | content | - | - | - | LMEM rule | - | - | active |
| CLASS-006 | Eight class flags investigated before any nerf | CR S40 | P2 | Done | combat-investigation.md | - | - | Read | S40 | - | - | active |

## DUNG: dungeons and encounters

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| DUNG-001 | Dungeons too small: make them bigger | T-1215-1540CT | P2 | Open | docs/design-live-editor-and-fx.md (`grow`) | - | Larger layouts live | Client run | Design only: editor `grow` op (DES line 32) | Content freeze: through editor or approval | EDIT-001 | active |
| DUNG-002 | Convergence stays hard; Architect not weakened; smarter benchmark controller; d20/18/16 candidate off | P121 §5; UD 14 | P2 | Open | - | - | Candidate off; comparison | Report | S53 measured; route-planning controller "Not done" (H 3910) | Final difficulty Austin's | - | active |
| DUNG-003 | Demon Pit: two disabled configs (~235 nominal DPS and second) | P121 §6; UD 15 | P2 | Open | - | - | Two configs off | Test | HP "Not done" | - | - | active |
| DUNG-004 | Convergence anchors that change the final fight; optional harder variant | CR H, #12 | P2 | Open | - | - | Built and tested | Test | First try withdrawn (CR #12) | - | - | active |
| DUNG-005 | Testers: stagger-window burst, consumables | CR H, #13 | P2 | Open | - | - | - | - | Not implemented | - | - | active |
| DUNG-006 | Phase 8: twelve missing danger levels, region and dungeon together | CR I, #14; T-1214-1624Z | P2 | Done | content | - | All dangers 1-20 have dungeons | Content | MEM: "All dangers 1-20 + all 8 event bosses have dungeons" | Content frozen | - | active |
| DUNG-007 | Older dungeons raised to their standard one by one | CR I, #15 | P2 | Open | - | - | - | - | Not implemented | Content freeze | - | active |
| DUNG-008 | Each event boss its own dungeon; higher dungeons drop from elites at those levels | MEM 2026-12-14; T-1214-1624Z | P2 | Done | content | - | - | Content | MEM | - | - | active |
| DUNG-009 | Several dungeons per danger fine; older dungeons not retired | LMEM 2026-12-14 06:10 | P2 | Done | content | - | - | - | - | - | - | active |
| DUNG-010 | Convergence, slice dungeons and new systems played by a person | CR #23 | P4 | Partial | - | - | Playtest notes | Austin | Austin's playtests T-1215-1527CT, T-1215-1540CT, T-1216-0434Z | Not every system | Austin | active |

## EDIT: administrative dungeon and world editor

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| EDIT-001 | Live admin editor for dungeons and world, saving to production, without code changes | P121 §10; T-1215-1540CT | P2 | Open | docs/design-live-editor-and-fx.md Part A | - | Admin edits live, saves, reverts | Test + client | Design only (HP) | - | EDIT-002 | active |
| EDIT-002 | Step 1: overlay format applied after generation; empty overlay changes nothing; seeded hashes equal | DES A step 1 | P2 | Open | crates/shared | - | Tests | Tests | Not started | - | - | active |
| EDIT-003 | Step 2: offline editor support in `lotl-editor` (open, edit overlay, preview) | DES A step 2 | P2 | Open | lotl-editor | - | Works offline | Run | - | - | EDIT-002 | active |
| EDIT-004 | Step 3: live admin mode (protocol bump, server validation, live apply, save, revert, logged by admin, size limits) | DES A step 3 | P2 | Open | server, protocol | - | Tests | Tests | - | - | EDIT-003 | active |
| EDIT-005 | Dev client live server control (knobs, boosts, edits, tuning.cfg) | LMEM dev-client.md; H 2021 | P2 | Partial | dev client | - | - | - | Built; per-class knobs and follow-bots not done (H 2021) | - | - | active |

## CONTENT: content rules and identity

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| CONTENT-001 | Content freeze; no new equipment or unrelated features | MEM 2026-12-15 01:39 CT; A §10; D1339 §7 | P0 | Done | content | - | No new items since freeze | git log content | Baseline 0dafe93 | Ongoing | - | active |
| CONTENT-002 | Names: Insurance Agent to Fatekeeper; Buda's Blessing; firearm renames | CR S28, S33; MEM | P3 | Done | content/items.json | - | Renamed | grep content | S28, S33 | - | - | active |
| CONTENT-003 | Egg icons from pet art (validator ids 210-214) | CR S29 | P3 | Done | client assets.rs | - | - | - | S29 | - | - | active |
| CONTENT-004 | Minimal UI text; no long descriptions or lore lines | LMEM 2026-12-12 | P2 | Done | client | - | - | Review | Rule | Ongoing | - | active |
| CONTENT-005 | Mastery challenges, survival feats, cosmetics, cosmetic ability effects | CR G, #11 | P3 | Partial | client | - | Cosmetics built | Client | Feats and titles shown | Cosmetics not implemented | - | active |
| CONTENT-006 | Sky Predator art: grouse or imp | MEM 2026-12-14 14:53 CT | P3 | Open | content | - | Austin's answer | - | Asked, no answer | Austin | Austin | active |

## UI: interface

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| UI-001 | Mode indicators on selection, inspection, nameplates, records; records kept apart by mode | CR A4, #4 | P2 | Partial | crates/client/src/record.rs | - | All shown on screen | Client run | Character cards verified; Record window exists (record.rs) | Nameplates unseen; separate records by mode not found (grep) | - | active |
| UI-002 | Never overlapping UI; one window at a time | LMEM 2026-12-13 | P2 | Done | client | - | - | Review | Rule | Not rechecked | - | active |
| UI-003 | Gold shown as short labels (50K/10M) | LMEM 2026-12-13 | P2 | Done | client | - | - | - | - | Not rechecked | - | active |
| UI-004 | Right-click use; drag only after movement | T-1215-1527CT | P0 | Done | ui.rs | 4ab2493 | See BUG-003 | Test | S54 | - | BUG-003 | active |
| UI-005 | Client-wide UI/UX overhaul (Austin 2026-12-16, UI-DIRECTIVE.md): inventory, issue ledger, shared components, every screen rendered | Austin 2026-12-16 06:12 UTC | P1 | Done | docs/ui/, crates/client/src/ui.rs, workshop.rs, front.rs, admin.rs | batches 1-3 (UX-018 Settings in 3) | Ledger rows UX-nnn closed only with render/test evidence; no UI deploy without Austin | Headless renders + `layout_tests` | docs/ui/UI_TEST_MATRIX.md; previews/ui-overhaul/ | REV-020 partials closed in the batch-7 commit (spacing steps, station tokens, focus ring, hover reasons, request card, UX-008; the voice test fix came from 17258e4); awaiting reviewer (docs/ui/UI_CHECKLIST_PASS.md) | - | active |

## DEPLOY: deployment and release

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| DEPLOY-001 | Private VPS deploys after regression; backups and rollback builds kept | D1339 Private deployment; P121 §1; A §10 | P0 | Done | .github release workflow | 8bf5ec9 | Each release has `~/rollback/` and `~/backups/pre-release-*.tgz` | Release run | HP: run 49683913729 | - | - | active |
| DEPLOY-002 | Unapproved balance changes off until reviewed; correctness and visual fixes may go live after regression | A §10; P121 §1 | P0 | Done | server flags | - | Candidates off by default | grep flags | LOOT-010, PET-001 off | Ongoing | - | active |
| DEPLOY-003 | No wipe of player inventories or balances for the new progression | A §10 | P0 | Done | - | - | No migration wipes | Review | None made | Ongoing | - | active |
| DEPLOY-004 | Rollback procedure written and tried | CR O, #22 | P4 | Partial | docs/operations.md | - | Written and tested | Read and drill | Rollback builds kept each release | Procedure not tried as a drill (CR #22) | - | active |
| DEPLOY-005 | Final integration, extended load tests, real-client validation, public release prep (Phase H) | A §9 P4; P121 §44 H | P4 | Open | - | - | Phase H list | Review | - | After P0-P3 | NET-004, NET-007 | active |
| DEPLOY-006 | Integration of branches and regression before each release | CR S44, S52 | P4 | Done | - | 8bf5ec9 | Tests pass | CI | 504 tests (MEM 2026-12-15 19:18 CT) | - | - | active |
| DEPLOY-007 | Client ships as LotL.exe with auto-update from Austin's VPS; Steam later | LMEM | P4 | Done | updates.tegridy.games | - | - | - | LMEM | Steam held (MON-004) | - | active |

## LORE: lore and story

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| LORE-001 | Lore drops, hidden story riffs, easter eggs per dungeon | T-1214-1615Z; MEM | P2 | Partial | docs/lore-and-progression-plan.md | - | Each dungeon has some | Content review | Plan doc | Not checked per dungeon | - | active |
| LORE-002 | Architect "frozen worlds" story; Abyss boss demon with voiced mage intro; Abyss always stays as realm-close finale | MEM 2026-12-14; LMEM 2026-12-14 01:11 | P2 | Partial | content | - | In game | Play | Abyss in game | Voiced intro not checked | - | active |
| LORE-003 | Realm procgen weighted by dimension name | LMEM 2026-12-14 01:11; MEM | P2 | Partial | kernel world gen | - | - | - | Not rechecked | - | - | active |
| LORE-004 | Never mention RotMG in game text (same as PROC-009) | LMEM | P0 | Done | content | - | No mention | grep content | grep of content/ for RotMG: none (2026-12-16) | - | PROC-009 | active |

## REV: reviewer verdicts (REVIEW-CHARTER.md)

Every approval or return by the standing reviewer, so Austin can audit or reverse it. Newest last.

| ID | Date (UTC) | Commit(s) | Rows | Verdict | Reasons | Follow-ups / returned items |
|---|---|---|---|---|---|---|
| REV-001 | 2026-12-16 06:40 | 2e2f47d, cd511cb, 751c2a2 (S58 FX) | FX-001, FX-003, FX-004, FX-005, FX-007 (Done); FX-002, FX-010, FX-012 (Partial) | **Approved with follow-ups** for private release; FX-002 stays **Partial** | Release workflow run 49727156622 on 751c2a2: tests green, rollback/backup steps in the workflow; grenade, decoy, sentry, device ends, step trails, buff starts and status loops use real art from repo/2d-art (preview ability-sprites-2026-12-16.png); telegraph rings kept; no wipe | Returned to "Replace ability shapes with real sprites": (1) 40 PLACEHOLDER stages: send enemy/ally statuses on the wire (PROTOCOL bump) and draw them with art; (2) 90 PROCEDURAL stages (45 impact sparks, 24 cast rings, 15 colour pulse rings, 5 muzzle flashes) are primitive shapes, charter 3.2 forbids them: replace with 2d-art VFX (impacts, cast, muzzle); (3) 4 missing item icons: search 2d-art and zips before asking Austin; (4) FX-006 per-effect check (scale, layer, lifetime, readability) with a screenshot per stage; (5) Sentry is a wooden ballista on the modern Soldier: accepted as interim (no modern turret in any archive), swap when art exists |
| REV-002 | 2026-12-16 07:00 | 77efed2, a3ac923 (S61), fc88a29 (S59 gather), 59bf346 (S60 residents) | LOOT-001, LOOT-004, LOOT-005, GATH-001, GATH-002, PET (Formula D), RES (S60); CRAFT-002, UPG-001, recipe and scrap candidates | **Approved and switched on** for the private server: `--rarity-b`, `--egg-formula-d` with `--egg-incubator-top=Rare --egg-hatch-up=no-divine`, `--gather-candidate` (LotL/deploy/server.args). **Returned**: `--upgrade-candidate`, `--recipe-candidate`, `--scrap-candidate` stay off | Charter 3.4 lines met (docs/economy-s61-2026-12-16.md, reproduced by the reviewer with `measure_rarity_b`): worst D1-10 route (D10 boss, 200 kills/h) Legendary 0.09/h, mean 11 h, median 7.6 h, p90 25 h; Divine mean 145 h; rises with danger; eggs rarer than same-rarity gear; Rare stays 2-23% a piece so ordinary loot stays rewarding; ore inside every GATH-002 band, optimized 1.5x; S60 resident fixes are approved corrections. `econ_progression` 11 passed on a3ac923; live pins unchanged; flags only, no save change, reversible by deleting the line | Returned to "Reconcile progression, loot and crafting economy": the client still shows live costs with the upgrade, recipe and scrap candidates on; wire the client to the server's costs, then resubmit. Note: max-luck build reaches ~0.12 Legendary/h on the worst route (boosts are allowed to shorten waits, charter 3.4). Numbers stay Austin's to tune |
| REV-003 | 2026-12-16 07:05 (withdrawn by REV-004) | 1d9a353, e1f3fd0 | CRAFT-002, UPG-001, CRAFT-001 (recipe candidate), scrap candidate (UPG-006) | **Approved and switched on** in deploy/server.args: `--upgrade-candidate`, `--recipe-candidate`, `--scrap-candidate`. **Release held** until Austin OKs the UI batch now on main (UI-DIRECTIVE: no UI deploy without his OK) | REV-002 return fixed: one shared cost code (`progression::EconConfig`) used by kernel and client; S_WORKSHOP carries the switches in a trailing byte (old messages read as live, protocol 121 kept); reviewer re-ran econ_progression (12 passed incl. client_costs_match_the_world_for_every_switch over all 8 combinations), client workshop_message_carries_the_worlds_costs and shared craft_bits_round_trip_and_live_is_zero. Charter 3.4: Common to Divine 2.5-37.5 h by tier, scrap 5% of the item's own recipe, no profit loop (S59/S61) | Numbers stay Austin's to tune |
| REV-004 | 2026-12-16 07:20 | aa5265e (REV-003) | CRAFT-001, CRAFT-002, UPG-001, UPG-003, scrap candidate | **REV-003 withdrawn**; upgrade, recipe and scrap flags removed from deploy/server.args before any release. **Returned** to "Reconcile progression, loot and crafting economy" | Austin (07:04 UTC): "crafting cost still says iron ore instead of ingots", "upgrading tier should just cost a shit ton of essence", "15 essence is like a couple drops", "should take dedication". Reviewer error: REV-003 checked the bar hours only and not the costs shown in the windows. The recipe candidate still charges raw iron ore (bench 12(t+1)^2 x2, station upgrades x3) and essence at 45 for a tier 3 forge, about 5 minutes of kills (ring 5 drops essence on 11% of kills) | Charter 3.0 and 3.4 tightened (screens checked, ingots not ore, essence a third of the hours, stations T2 >= 10 h and T3 >= 30 h of inputs, kill-dropped ore counted). Resubmit with every cost in ingots and essence, measured in hours of income, and a screenshot of each station window |
| REV-005 | 2026-12-16 07:30 | d438b9f, 5c2bdc4, 4e40fbf (REV-001 follow-ups, protocol 122) | FX-002, FX-006, FX-008, FX-012, FX-014 | **Approved with follow-ups**; not yet released (main also carries UI work that needs Austin's OK) | Reviewer read every sheet in previews/fx-006 (bursts 1-2, marks): matrix 0 PLACEHOLDER, 0 PROCEDURAL; impacts and casts are real element art, status marks drawn on enemies and allies from the protocol 122 snapshot tail (appended bytes, no save change); muzzle flash sheet; Bolt Case icons from the craftpix pack | Before FX-002/FX-006 can be Done: (1) frame-time line with many effects on screen; (2) in-combat 2560x1369 screenshots with enemy bullets: grenade-blast smoke (about 5 tiles wide, long tail), heavens-fury and dark-burst pillars must not hide bullets, so trim size or tail if they do; (3) Weak and Cursed marks are both small purple chest blobs and cannot be told apart, so use distinct art; (4) sentry stays a ballista until Austin adds the plasma turret to 2d-art |
| REV-006 | 2026-12-16 07:35 | 0fc2173, 1f8fe34 | FX-002, FX-006 | **Approved: FX-002 and FX-006 Done**; release held | Reviewer read previews/fx-006/combat-2.png at 2560x1369: four rings of enemy shots stay readable through pillar, nova and grenade bursts (big bursts drawn under bullets, fading; grenade 3.4 tiles, Heaven's Fury 3.2); test big_bursts_leave_bullets_visible fails under 60% bullet pixels visible; fx-storm frame time 12.5-12.9 ms vs 11.3-12.4 ms without; Weak and Cursed now distinct (amber chevrons over head, hex sigil at feet); Invisible at 20% with a dust trail (Austin 07:19 UTC) | Release held: main also carries UI batch 1, which Austin judged not production ready (07:04/07:09 UTC); it ships with the first UI batch that passes charter 3.2b and UI-REVIEW-CHECKLIST.md. Sentry stays a ballista until the plasma turret is in 2d-art |
| REV-007 | 2026-12-16 08:00 | ece2e0d, 85129bc (S62) | CRAFT-001, CRAFT-002, UPG-001, UPG-003, GATH-009, scrap candidate | **Approved and switched on** in deploy/server.args: `--upgrade-candidate`, `--recipe-candidate`, `--scrap-candidate`, `--kill-ore-candidate`. Release waits for a UI batch that passes charter 3.2b | REV-004 points met: no raw ore in any recipe except smelting (tests assert it); essence 40-53% of forge hours and ~80% of bench/station hours for the at-level payer; station T2 15.7 h, T3 37.6 h of inputs plus timers; T1-T3 Common to Divine 3.0-3.9 h, T10 37.5 h (A §6 bands); kill ore cut to 11-78 an hour so mining sets supply; reviewer re-ran econ_progression (13 passed) and read the forge window (previews/crafting-costs-s62/forge-ui2.png: 0/20 essence + 0/6 ingots to raise, 0/1000 essence + 0/600 iron ingots for tier 2) | Endgame payers see a lower essence share (15-23%); accepted because the at-level payer is the target. Numbers remain Austin's to tune. Gold shown as "15000" top left breaks the short-label rule: sent to the UI thread |
| REV-008 | 2026-12-16 08:05 | 6ae61d9 | UPG-006 | **Confirmed Done** for the deployed flag set | Reviewer re-ran econ_loops (4 passed): every design at rarity 0-4 under all eight upgrade/recipe/scrap combinations, scrap vs recipe by input and value, shop-then-scrap, forge caps, a world craft-and-scrap loop; deployed set (server.args) 0 loops, 0 arbitrage; fix: scrap follows the recipe whenever the recipe flag is on | Live without flags keeps 132 blueprint-scrap loops and a T1 shop arbitrage (docs/econ-loops-upg006-2026-12-16.md); moot while server.args carries the candidates, so keep those flags on |
| REV-009 | 2026-12-16 08:15 | 9eec58e, f992296 | LOOT-003 | **Confirmed Done** (investigation) | Report docs/loot-sources-loot003-2026-12-16.md attributes supply by source from a 30-minute resident world (World::loot_log, None in play; loot_sources test passed on the reviewer's run, state hash unchanged): realm elites rolled the boss profile (17% Legendary at any danger) = 66% of live guide value; ordinary kills 240 Legendary/h world-wide; deployed flags 0 Legendary/Divine in 30 world-minutes and guide value 663M to 160M an hour. Verdict both supply and guide price; supply cut at three points, RARITY_PRICE_PCT left to Austin (LOOT-007) | Watch after release: with 0 Legendary world-wide in 30 minutes the Market may have none for long stretches; measure Market supply over the first days live (MKT) before any further cut |
| REV-010 | 2026-12-16 08:30 | e3260ea, be7ec22 | GATH-003, GATH-005, UPG-002, CRAFT-006 (Done, reports); UPG-005 (decision) | **Reports confirmed Done. UPG-005 decided by the reviewer under PROC-015: option (b), as a candidate** | Reports read: herb scarcest past ring 3 (alchemy/cooking only); fishing about 5x early mining by value (GATH-006 stays Austin's); recipe margins and the guide gap on the last forge steps come from guide multipliers (ECON-006, Austin). UPG-005: crafting made a T6 Divine 8 h vs 1,443 h by drop (T10 43 h vs 130 h), so a crafted Divine would be common and drops pointless. Austin's words win where they meet: Divine "a full month never seeing one", "Legendary and Divine equipment should feel valuable" (A §10), drops and crafting must not invalidate each other (A §6-7). The §6 hours stay as the material grind; the Legendary to Divine forge step also needs a drop-only catalyst | Build as candidate `--divine-catalyst` (off until reviewed): one new stackable material item (appended id, art from 2d-art, no new equipment), dropped by kills and bosses at 10x the Divine gear chance of that danger under rarity B (so the crafted route stays several times faster than waiting for a drop), consumed by the L to D step; measure crafted vs dropped Divine hours fresh and endgame by danger, screenshots of the forge step. Reversible by removing the flag |
| REV-011 | 2026-12-16 08:45 | fbfaa65 (UI batch 3: c8c40a3, 4d342f6, 25df3b9) | UI-005, PROC-014; PET (egg sources) | **UI Returned** (release stays held); **economy finding returned** | Reviewer read the batch-3 screenshots: Settings (category rail, aligned rows, switches, Defaults), Esc menu, Rewards hub behind the star, Shop store layout, gold as 15K and buff icons pass. Fails on UI-REVIEW-CHECKLIST: (1) Forge and Workbench: large dead space, the action button floats mid-right away from its requirements, stations do not use the shared footer (UX-012); (2) Battle Pass and Calendar list rewards as text that truncates ("1 esse...") or wraps mid-amount, not icons with counts and hover names; (3) Market shows 24 identical Buy/Sell buttons on empty slots; (4) item names in lower case ("ditch weed", "iron ore") | Economy: the Pets window sells Legendary eggs for 1.5M and Divine eggs for 6M gold, and the premium pass gives a Legendary egg at tier 10 each month; both bypass "Legendary and Divine eggs incredibly rare" and Formula D. Returned to the economy thread as a candidate (no Legendary/Divine eggs for gold; premium tier 10 a Rare egg) |
| REV-012 | 2026-12-16 08:50 | 3ce8a8a (protocol 123) | PET egg sources | **Approved and switched on**: `--egg-guaranteed-top=Rare`. **Decided**: Abyss last boss gets its own finale row as a candidate | Live pass gave 24 Legendary + 12 Divine eggs a year (premium) and 12 Legendary (free); now Rare; Pets window lists only Common-Rare from the caps sent in S_WORKSHOP; egg_sources tests (tiers, gold unchanged, ledger balanced); screenshots previews/eggs-rev011 | Abyss throne room gives 3 pieces on Q_FINAL (~0.69 L and 0.16 D a clear, ~250 L / 58 D a year at a clear a day). Reviewer decision: own finale row (the Abyss stays the best single reward but not a Divine fountain): per clear about 0.10-0.20 Legendary and 0.015-0.03 Divine (a Divine roughly every month or two of daily clears), measured against D20 endgame ordinary per hour using the real clear time; finale should beat ordinary per hour by at most 2x. Candidate flag, off until reviewed |
| REV-013 | 2026-12-16 09:00 | ee49e8d, fdaf7d4 (UI batch 3e) plus batch 3 | UI-005, PROC-014 (UI stays Partial) | **Approved for the private server; release dispatched** (with REV-002/006/007/008/012 work on main) | REV-011 items fixed on screenshots (previews/ui-overhaul-rev011): stations share one size, item block, Requires grid, action and reason in the shared footer, station upgrade in its own view; pass and calendar rewards are icons with amount badges, hover names and word states (Claimed/Claim/Locked, Next); Market empty slots are one "+ New offer" card; item names in title case. With batch 3 (Settings, Esc, Rewards hub, Shop, HUD) the windows players use most now share one design | Not Done: UX-005, UX-010, UX-011, UX-013, UX-014 and login/character screens not yet reviewed; pass reward icons are small for their rows. UI-005/PROC-014 stay Partial |
| REV-014 | 2026-12-16 09:10 | b833809, 64369aa (protocol 124) | UPG-005 | **Approved and switched on**: `--divine-catalyst`; UPG-005 Done | Crafted vs dropped Divine (fresh/endgame): D2 T1 2,861/771 h vs 28,571 h; D10 T6 152/45 h vs 1,443 h; D15 T8 58/22 h vs 433 h; D20 T10 56/34 h vs 130 h; crafting stays the faster route (2-10x) and still weeks to months at D1-10; scrap never returns a catalyst; divine_catalyst tests 4 passed on the reviewer's run; forge screenshot shows 0/242 Essence, 0/331 Cobalt Ingot, 1/1 Divine Catalyst | Follow-up: the catalyst icon reads as a flaming weapon, not a material; swap for a gem/crystal icon from 2d-art (techart). Guide price 25M provisional (Austin tunes) |
| REV-015 | 2026-12-16 09:25 | 40d5b14, 70d3407 (UI batch 4) | UI-005, PROC-014 (still Partial) | **Approved for the private server** with follow-ups | Read previews/ui-overhaul-batch4: login, worlds, characters and create on fixed button sizes with clear primary/secondary; delete confirms; pass icons 32 px; one wrap/clock helper (UX-005); draggable scroll thumb with test (UX-011); spends show "Sending..." and hold a second spend until answered, 3 s timeout note (UX-013); graveyard, insurance, record, dummies, chat, admin rendered (UX-014) | Follow-ups: (1) item tooltips are plain text walls: add the item icon, rarity-coloured name, grouped sections and a comparison with the equipped item; (2) render and fix the unseen screens (death, loading, reconnect, loot panel, trade request card, event banner); (3) characters screen: Play and Delete sit on different baselines, align them and keep Delete apart from Play; (4) a server error reply for refused spends (protocol) so the client can say why |
| REV-016 | 2026-12-16 09:35 | bfb14ba (UI batch 5) | UI-005, PROC-014 | **Approved for the private server** | Tooltips (previews/ui-overhaul-batch5/tip-a): icon cell, rarity-coloured name with "Rare Sword, Tier 2", ruled sections, comparison with the worn item in green/red, empty slots counted; death, reconnect, event banner reworked and rendered via --fixture; characters Delete same height as Play, 48 px apart | Follow-up: server error reply for refused spends (protocol bump, UI and economy threads together) so the client can say why; then a full-client pass of every window against UI-REVIEW-CHECKLIST.md before UI-005 can be Done |
| REV-017 | 2026-12-16 09:50 | 913edaf, 890dcc4, e2eaaa4 | LOOT-022, LOOT-005 (Abyss) | **Approved and switched on**: `--abyss-finale` | Per clear 0.10 Legendary, 0.015 Divine (live 0.69 / 0.16); measured through real collapses (clear median 156-203 s, a collapse about every 50 min at 175 residents): one realm cycle 1.53x L / 1.56x D of D20 endgame ordinary; chasing every collapse 2.1x, accepted because it assumes a player at every collapse in the world; a clear a day gives a Divine about every 67 days; drop calculator has the finale table; abyss_finale tests re-run by the reviewer; catalyst icon now an amber crystal (REV-014 follow-up done) | - |
| REV-018 | 2026-12-16 09:55 | 1ee3a2a, 62ecb0a, df28be3 | GATH-004, GATH-006 (report) | **Confirmed Done** | GATH-004: only the 2-piece Prospector (+15%) is wearable; optimized 1.32-1.44x ordinary, guard test gathering_gear_cannot_trivialize_the_work; GATH-006: T6 fishing about 1.37M/h with walking, 0.24-0.8x mining from T1, fish prices stay Austin's (ECON-006). Release 49757691317 (eb7cf3e) succeeded: server active, rows marked live by the economy thread | Next release (UI batches 4-5, Divine Catalyst, Abyss finale) dispatched |
| REV-019 | 2026-12-16 10:20 | 9001fa9, abce05b | LOOT-011, LOOT-014, CRAFT-004, CRAFT-005 | **`--ut-exclusive` approved and switched on; CRAFT-004 Done; CRAFT-005 target set** | UT exclusive: 95 items of batches A, B, C, E, F roll a blank from the general pool, nothing redistributed (Austin: preserve exclusives); event boss UT 1 in 400 to 1 in 713, Abyss 1 in 1,000 to 1 in 1,782; ut_exclusive tests re-run. CRAFT-004: all 18 recipe inputs listed and searchable on the Market (crafting_trade.rs). CRAFT-005: a named Untiered piece takes only 1.4-7 h by home row or blueprint, against Austin's "ultra rare" | Decision for CRAFT-005 (reviewer, PROC-015): build a candidate where a named Untiered piece takes about 40-100 active hours fresh by its home row, blueprint within 0.5-2x of that, gated by a drop-only input (the Divine Catalyst may be reused) so blueprints cannot be ground from common materials alone. Flaky client test voice_lines_duck_the_music: make it deterministic (QA), never skip it |
| REV-020 | 2026-12-16 10:35 | d099d94, 5b18abe (protocol 125) | UI-005, PROC-014 (stay Partial) | **Approved for the private server; UI-005 not closed** | Refusal reasons on the wire (TradeState reason, kernel test), shown as a toast ("Not sold here", previews/ui-overhaul-batch6); full-client pass docs/ui/UI_CHECKLIST_PASS.md, 35 windows x 13 checks rendered at 1024x768 with fixes (title overlap, mission reward icons, hub accent, banner hidden under hub/Esc, disabled text 3.5:1, pressed states, rebind notes) | UI-005 closes only when the open (~) lines are done, per Austin "we cant make a prototype and call it done": spacing sweep onto named steps, station accents onto tokens, keyboard focus ring, disabled reasons on hover, trade request card buttons on the fixed size, UX-008 class names cut at 1024 |
| REV-021 | 2026-12-16 10:55 | 17258e4, d11971f (protocol 126) | CRAFT-005 | **Approved and switched on**: `--ut-rare`; CRAFT-005 Done | Drop route 36-127 h fresh (median ~73 h, 16 of 21 inside 40-100 h; the five outside are 36-127 h, accepted); blueprint/drop 1.02-1.67x, all inside 0.5-2x; the plan (drop-only, tradeable) is the gate because the catalyst follows danger not the home dungeon (0.2-80x); ut_rare tests re-run; Plans tab screenshot shows the plan first; voice_lines_duck_the_music made deterministic | Note: blueprints learned before the flag now also need their plan in the pack; no item is removed (no wipe). Three dungeons without recorded clear times: measure once real clears exist |
| REV-022 | 2026-12-16 11:00 | 4b1c825, c46659c | ECON-002, ECON-003 | **Confirmed Done** (report and calculator) | ECON-002 report: rarity guides never reach the Market (listings wipe rarity), plain gear guides 3-11x the S62 recipe from T3, rarity guides 1.8-17x the forge route, VALUE_CAP flattens T9/T10 Divine, Untiered flat; no price changed. ECON-003: calculator Economy panel compares old live vs deployed, build.py --test 9 passed | Pricing anchor and per-item values (ECON-006) are Austin's by his own rule ("Austin will tune prices himself"): batched for his return, not asked now (PROC-015) |
| REV-023 | 2026-12-16 11:15 | d80f8c8, 18513b6 (UI batch 7) | UI-005, PROC-014 | **UI-005 and PROC-014 Done** for the current client; any new or changed window must pass UI-REVIEW-CHECKLIST.md before release | REV-020 lines closed on screenshots (previews/ui-overhaul-batch7): named spacing steps in every window builder, station accents as tokens, keyboard focus ring (Tab/Shift+Tab/Enter/Space, only while a window is open and no text field has the keyboard), disabled reasons on hover (why-bank), trade card buttons at ACTION size, class names at 1024 fit (create-1024); checklist sheet docs/ui/UI_CHECKLIST_PASS.md all P except staff-only admin, dummy readout and Settings applying at once, accepted as by design; full cargo test passed | Austin may reopen on review. Nit for the next text pass: class blurbs use "his" (Knight); prefer neutral wording |
| REV-024 | 2026-12-16 11:25 | 0984a04 (S69) | ECON-010 | Accepted as a disabled candidate; stays OFF. Reran dungeon_coins (3 passed). Measured gold/h is 1.4-5x the stage targets from danger 7 up, and gold is the monetized currency, so it is not switched on. Scaling DUNGEON_COINS to the targets waits on ECON-025 (Austin). | Reviewer |
| REV-025 | 2026-12-16 11:25 | 899e13a (S69) | ECON-005 | Report accepted, stays Partial (crafting margin, per-boss and net-of-costs columns owed). No numbers changed. Combat value is in band only at D1-2 and runs 20-730x over §17 from D8 up because of the gear guide ladder; this goes into the ECON-006 pricing batch for Austin with ECON-002. | Reviewer |

## Amendment and P121 section map

Every section of A and of P121 maps to at least one row.

| Section | Rows |
|---|---|
| A §1 Reconciliation | DOC-001, DOC-003, PROC-002 |
| A §2 Loot progression | LOOT-001, LOOT-002, LOOT-003, LOOT-007 |
| A §3 Danger rarity tables | LOOT-004, LOOT-005, LOOT-006 |
| A §4 Gathering | GATH-001 to GATH-005 |
| A §5 Recipes | CRAFT-001, CRAFT-003, CRAFT-004 |
| A §6 Upgrading | CRAFT-002, UPG-001 to UPG-006 |
| A §7 One economy | ECON-001, ECON-002, UPG-005 |
| A §8 Visual effects | FX-001 to FX-007 |
| A §9 Priorities | DOC-002, PROC-007 |
| A §10 Acceptance and deploy | DEPLOY-001 to DEPLOY-003, ECON-003, ECON-004, MON-004, CONTENT-001, PROC-002 |
| P121 §1 | PROC-005, PROC-006, DEPLOY-001 |
| P121 §2 | STAB-002, STAB-003, PERSIST-001 to PERSIST-004, CLIENT-003 to CLIENT-007 |
| P121 §3 | NET-001 to NET-004, STAB-012 |
| P121 §4 | BENCH-001, BENCH-003, PROC-010 |
| P121 §5 / §6 | DUNG-002 / DUNG-003 |
| P121 §7 / §8 | CLASS-001, CLASS-003 / CLASS-002 |
| P121 §9 | FX-008, FX-009 |
| P121 §10 | EDIT-001 to EDIT-004 |
| P121 §11 / §12 | BENCH-002 / BENCH-004 |
| P121 §13 / §14 / §15 / §16 / §17 | ECON-008 / RES-001 to RES-006 / ECON-009 / ECON-010 / ECON-005 |
| P121 §18 | GATH-005, GATH-006 |
| P121 §19 / §20 / §21 | MON-001 / MON-002 / MON-003 |
| P121 §22 / §23 / §24 / §25 / §26 | ECON-006 / ECON-006 / ECON-007 / LOOT-018 / PET-001, PET-002 |
| P121 §27 to §35 | MKT-001, MKT-003, MKT-005 to MKT-009, CRAFT-006, ECON-021 |
| P121 §36 / §37 / §38 / §39 | ECON-011 / ECON-012 / ECON-013 / ECON-014 |
| P121 §40 / §41 / §42 / §43 | ECON-015 / ECON-016 / ECON-017, DOC-006 / ECON-018 |
| P121 §44 | DOC-002 (order replaced by A §9); phases A-H across the tables |
| P121 §45 | Decision rows marked "Austin" in Depends on |
| P121 §46 | PROC-004 |

## Conflicts between sources

| # | Conflict | Sources | Resolution (precedence) |
|---|---|---|---|
| C1 | Boss Divine 0.758% vs 0.735%: "sampling noise" vs "not yet shown" | HP/S45 vs UD 5 | Not a precedence case: evidence missing. BUG-006 stays Partial until an exact test is recorded |
| C2 | UD 29 lists game-thread disk reads as open; S57 moved them off | UD 29 vs PAS part 2 (code) | Code and newer doc win; UD is stale. Refresh UD at next package (ECON-017) |
| C3 | S42 candidate raises Rare-or-better 18-52% and D11-20 gear; A wants Legendary/Divine much rarer in D1-10 | CR S42, UD 1 vs A §2-3 | A wins. S42 candidate stays off and is not adopted as is; new danger table (LOOT-004) is the candidate. See Superseded |
| C4 | "No economy dashboard" vs administrative and offline dashboards | LMEM 2026-12-12 vs P121 §39, §41; A §10 | P121/A win (newer). ECON-014, ECON-016 active |
| C5 | GE-style 4-h buy limits vs no buy limits; PCM 8 says non-equipment limits remain | LMEM 2026-12-11, PCM 8 vs MEM 2026-12-14 ruling, CR S34 | Newer ruling wins; S34 says no limit for every category. PCM 8 stale |
| C6 | No gold from monster kills, ultra-rare gold pouch vs dungeon coin stacks | LMEM 2026-12-12 vs P121 §16 | P121 wins as a disabled candidate; existing pouches kept (ECON-010) |
| C7 | Release rules: release as builds land (12-11, 12-14 04:10) vs HOLD until all done (12-12, MEM 12-14) vs private VPS deploys after regression OK | LMEM, MEM vs D1339, P121 §1, A §10 | Newest: private VPS deploys after regression allowed; public release and Steam held (DEPLOY-001, MON-004) |
| C8 | Smelting 2 ore per ingot vs A's illustrative 3 ore per bar | workshop.rs SMELT_ORE vs A §6 | A governs candidates; live unchanged until review (CRAFT-007) |
| C9 | Calendar 500K/month and pass 1M/month vs 15M/30M recurring budgets and 75% pass return | LMEM 2026-12-13 vs P121 §19-20 | P121 wins (newer); MON-005 superseded |
| C10 | P121 §44 phase order vs A §9 priorities | P121 vs A | A wins (DOC-002) |
| C11 | Register 3 #4 says no Record window; client has record.rs | CR #4 vs code | Code wins; UI-001 Partial for the remaining parts |
| C12 | P121 §18 "do not nerf fishing" vs A §4 "same analysis for fishing" | P121 vs A | Compatible: analyse; change only after review (GATH-006) |
| C13 | Permadeath only at max level vs at any level | LMEM 2026-12-12 vs LMEM 2026-12-13 | Newer wins: any level. See Superseded |

## Superseded

| ID | Was | Now | Source of replacement | Date |
|---|---|---|---|---|
| SUP-001 | Softcore keeps 12 key-bound pack slots, drops 8 in bags | Keeps 4 worn pieces; whole pack destroyed | CR Superseded; MEM 2026-12-14 | 2026-12-14 |
| SUP-002 | Softcore XP 75%, rare loot 50% | 50% / 25%, provisional, as data | CR Superseded | 2026-12-14 |
| SUP-003 | Softcore loot penalty on every non-potion drop | One multiplier per mode and category, applied once | CR Superseded | 2026-12-14 |
| SUP-004 | Mode switch either way once per account | Permadeath to softcore only, at the Fatekeeper, recorded | CR Superseded; S47 | 2026-12-14 |
| SUP-005 | Evaluate before any economic interaction between modes | One economy for both modes | CR Superseded; LMEM 2026-12-14 14:28 | 2026-12-14 |
| SUP-006 | Claude's provisional prices and drops tuned to finish | Austin tunes; everything configurable, nothing finalized automatically | CR Superseded | 2026-12-14 |
| SUP-007 | Separate private deployment apart from test server | Test server serves development and playtests | CR Superseded (Review 3 §14) | 2026-12-14 |
| SUP-008 | Insurance on death | Removed; old cover paid back | MEM 2026-12-14 16:03 CT; CR S8 | 2026-12-14 |
| SUP-009 | Market 8-per-4h and category buy limits | No buy limits; abuse protection only | MEM 2026-12-14; CR S9, S34 | 2026-12-15 |
| SUP-010 | Permadeath 5-minute recoverable bags | Gear destroyed, logged | MEM 2026-12-14; CR S7 | 2026-12-14 |
| SUP-011 | Permadeath only at max level | Permadeath at any level | LMEM 2026-12-13 | 2026-12-13 |
| SUP-012 | "No economy dashboard" | Admin and offline dashboards required | P121 §39, §41; A §10 | 2026-12-15 |
| SUP-013 | Adopt S42 candidate loot as the loot direction (UD 1) | Danger-dependent rarity candidate (A §3), evaluated per active hour | A §2-3 | 2026-12-16 |
| SUP-014 | Phase order A-H (P121 §44) | Priorities 0-4 (A §9) | A §9 | 2026-12-16 |
| SUP-015 | Login calendar 500K/month, pass 1M/month | Recurring 15M free / 30M member; pass returns ~75% | P121 §19-20 | 2026-12-15 |
| SUP-016 | Release each finished batch without waiting / hold everything | Private VPS deploys after regression; public release and Steam held | D1339; P121 §1; A §10 | 2026-12-15 |
| SUP-017 | Old S-number leash-bound survival rows as primary | S53 rows primary, old rows historical | P121 §4 | 2026-12-15 |
| SUP-018 | Wilderness and PvP | Removed for good (maybe a future arena event) | MEM 2026-12-14 | 2026-12-14 |
