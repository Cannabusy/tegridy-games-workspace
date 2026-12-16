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

Counted 2026-12-16 over 187 rows: 74 Done (many are standing rules marked "Done (rule)"), 41 Partial,
68 Open, 3 Experimental-off, 1 Deferred. Open P1 work, in order: FX-001 (ground objects with art),
FX-002 (coverage matrix), LOOT-002/003, GATHER-001/002, CRAFT-001/002, UPGRADE-001/002,
RESIDENT-001..003. Open P0: STAB-003 (hand-over polling), STAB-005/006, STAB-010, PERSIST-008/009,
DOC-001 (line-by-line HANDOFF.md pass). Austin's open calls: Convergence (ENC-002), Demon Pit
(ENC-006), Druid and Bard (CLASS-001/002), survival figures (BENCH-001 follow-up).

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
| PROC-009 | Never mention RotMG in game text | LMEM | P0 | Done | content/*.json | - | No "RotMG" or "Realm of the Mad God" in content | grep content | Not rechecked this pass | Recheck on text changes | - | active |
| PROC-010 | Distinguish modeled results from measured live data; scripted controllers are not human play | P121 §4, §38; UD limits | P0 | Done | docs | - | Reports label measured vs projected | Read reports | equipment-measurements.md keeps them apart (S39) | Ongoing | - | active |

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
| STAB-011 | Aim assist optional, configurable, off by default for mouse and keyboard; accessibility settings stay | CR K, #18 | P0 | Open | crates/client | - | Setting exists, default off | grep client settings | CR #18 "To audit" | Not audited | - | active |
| STAB-012 | Client prediction never authorizes damage, movement exploits, item or currency creation | P121 §3 | P0 | Partial | crates/server | - | Written audit of client-sent inputs shows server authority | Code review | Server-authoritative design (ARCHITECTURE-SPEC) | No written audit of prediction paths | NET-002 | active |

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

## FX: ability visual effects (A §8, P121 §9)

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| FX-001 | Thrown grenade lying on the ground drawn with real art (its explosion already has art); every class with the same gap fixed | A §8; T-1216-0434Z | P1 | Open | crates/client/src/render.rs (`Draw::Device` fallback), assets.rs | - | No physical object drawn as a plain circle where art exists | Headless screenshot per class with the object on the ground | BUG-005: render.rs draws devices without art as a plain marker | Art source: Austin's art repo `Cannabusy/2d-art` first, then repo art, then the ability icon | FX-002 | active |
| FX-002 | Per-ability visual coverage matrix: every class, every ability family, every applicable stage (icon, cast, activation, thrown, projectile, ground object, device, summon, persistent, warning, impact, explosion, status, expiry, destruction) | A §8 | P1 | Open | docs/ability-visual-coverage.md (to write) | - | Every applicable cell inspected and marked art / telegraph / placeholder | Generated from content + headless screenshots | - | - | - | active |
| FX-003 | Physical grenades, mines, drones, turrets, sentries, traps and devices use existing art or the adapted ability icon, never a generic circle | A §8; P121 §9 | P1 | Partial | assets.rs `dv-<device id>` props | 5df1f35 (LMEM) | Every device id has a sprite | Grep device ids against props | 24 devices got PVFX art (asset-archive memory) | Which devices still fall back: not listed | FX-002 | active |
| FX-004 | Circles kept where they are telegraphs (range, blast radius, area, warning); physical object and indicator stay distinct | A §8 | P1 | Done (rule) | render.rs | - | Telegraph rings untouched by FX-001 | Review in FX-002 | - | Ongoing rule | - | active |
| FX-005 | Each visual verified for scale, position, orientation, animation, transparency, lifetime, layering, sync, visibility, performance, readability | A §8 | P1 | Open | - | - | Columns in FX-002 filled | Headless screenshots, frame time | - | - | FX-002 | active |
| FX-006 | Every remaining placeholder recorded explicitly; effects work not called complete until every stage is inspected | A §8 | P1 | Open | docs/ability-visual-coverage.md | - | Placeholder list in the matrix | Review | - | - | FX-002 | active |
| FX-007 | Effects communicate authoritative behaviour; no particle build-up, extra allocations or draw-call blowups | P121 §9 | P1 | Open | client vfx.rs | - | Frame time unchanged with every effect on screen | Headless bench | - | - | FX-002 | active |
| FX-008 | Players 8-direction 64x64; enemies 4 or 8 direction; keep approved substitutions | P121 §9; LMEM character-art | P1 | Done (rule) | - | - | - | - | - | - | - | active |
| FX-009 | No placeholder sprites: use unused art from Austin's archives and repo; no mismatched stand-ins; Herosmith is the visual standard | CR M2, L; LMEM asset-archive | P1 | Partial | docs/asset-mapping.md | - | Missing-art register empty or each gap waits on Austin | Read asset-mapping.md | Grove beasts done | Birds, shots, device pictures, Sheath icon missing | - | active |
| FX-010 | Missing-art register across all 20 classes, directional attacks, enemies, bosses, Druid forms, summons, devices, Sheath, projectiles, statuses, terrain, props, food, portals | CR L, #19 | P1 | Partial | docs/asset-mapping.md | - | Register lists every category | Read | Items only | Other categories missing | - | active |
| FX-011 | Aura of Warding readable; any effect stretched over its reach drawn see-through | T-1215-1737CT | P0 | Done | render.rs | bcabea4 | Small see-through dome | Run client | BUG-004 | - | - | active |
| FX-012 | Every effect chosen or altered to suit this game (Austin's effects rule) | MEM 2026-12-15 17:37 CT; HP | P1 | Open | - | - | Reviewed per row of FX-002 | Review | HP Start here | - | FX-002 | active |

## EDIT: administrative dungeon and world editor (P121 §10)

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| EDIT-001 | Live admin editor: layouts, enemy placement, spawn groups, encounters, bosses, portals, props, collision view, density, difficulty, preview and validation, save/reload, export/import, undo/redo | P121 §10; T-1215-1540CT | P2 | Open | docs/design-live-editor-and-fx.md Part A | - | Each listed operation works on a running test server | Tests + screenshot | Design only | Next step: layout overlay format (Part A step 1) | - | active |
| EDIT-002 | Editor permission-controlled; malformed configs and bad references refused; versioned and recoverable; players can never invoke it | P121 §10 | P2 | Open | - | - | Tests for refusal and rollback | Tests | - | - | EDIT-001 | active |
| EDIT-003 | Dungeons felt too small (playtest) | T-1215-1540CT | P2 | Open | content/dungeons | - | Sizes reviewed with the editor | Review | - | Through the editor, not code | EDIT-001 | active |

## BENCH: benchmark method and encounter measurements

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| BENCH-001 | Corrected S53 survival rows primary, human-like dodge beside them, old rows historical with the leash defect named | P121 §4; UD 12 | P2 | Done | crates/kernel/tests/class_bench.rs | 387c659 | Rows labelled | Read report | docs/benchmark-method-and-encounters.md | - | - | active |
| BENCH-002 | Benchmarks separate engaged/disengaged time, damage dealt/received, healing, mitigation, targeting, ability use, mana, consumables, completion, death attribution, solo and group | P121 §4 | P2 | Partial | class_bench.rs, combat_investigation.rs | 387c659 | Every listed column present | Read CSV headers | S53 engaged-time, threat target, death attribution | Mitigation and consumable columns unconfirmed | - | active |
| BENCH-003 | Multiple seeds and realistic compositions before significant balance recommendations | P121 §4 | P2 | Partial | class_bench.rs | - | Every recommendation backed by more than one seed | Review | Bosses 5 seeds | Class survival one seed (UD limits) | - | active |
| BENCH-004 | Abyss realm-collapse stages measured with a harness, without changing collapse progression | P121 §12; CR S44 | P2 | Open | dungeon_runs.rs | - | Each stage: requirements, difficulty, time, clear rate, rewards | Harness run | - | Stages open only on collapse | - | active |

## ENC: Convergence and Demon Pit

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| ENC-001 | Convergence stays pinnacle; no Architect nerf because the controller struggles; mechanics over numbers | P121 §5; CR H | P2 | Done (rule) | - | - | - | - | - | - | - | active |
| ENC-002 | Off-by-default config: Convergence ordinary enemies at danger 20 / 18 / 16, Architect always 20; same seeds; 1/2/4/8 players; clear rates, death attribution, trash time, boss time, profitability | P121 §5; UD 14 | P2 | Open | content/dungeons, kernel | - | Flag off by default; comparison report | Tests + report | S53 counterfactual danger 13 only | Austin's open call "Convergence" | ENC-003 | experimental |
| ENC-003 | Better benchmark controller: route planning, prioritisation, avoiding needless fights, coordination, threat awareness, abilities, human-like dodge | P121 §5 | P2 | Partial | kernel brain, combat_investigation.rs | 387c659 | Controller features listed exist | Review | Dodge overlay (S53) | Route planning, coordination missing | - | active |
| ENC-004 | Convergence objective with dimensional anchors that change the final fight; harder unstable-anchor variant | CR H, #12 | P2 | Open | - | - | Objective playable | Test + playtest | Four-seal attempt withdrawn | - | - | deferred |
| ENC-005 | Testers learn stagger-window burst and consumables | CR #13 | P2 | Open | brain | - | Controller uses both | Test | - | - | ENC-003 | active |
| ENC-006 | Demon Pit: two off-by-default demon-spawn attack tables (~235 DPS; 350-400 DPS; starting numbers in P121 §6); all 12 spawn and the Demon Lord kept; same-seed comparison | P121 §6; UD 15 | P2 | Open | content/monsters | - | Flags off; report with received damage, death attribution, clear rates, duration | Tests + report | S53: spawn fire the boss's attacks (178 of 212 killing blows) | Austin's open call "Demon Pit" | - | experimental |

## CLASS: Druid, Bard and class rules

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| CLASS-001 | Druid: every Charm and form benchmarked separately on the P121 §7 list; forms keep identities; disabled candidates where justified | P121 §7; UD 13 | P2 | Partial | combat_investigation.rs | - | Per-form table | Report | Wolf/Bear 72 health lost per engaged second | Austin's open call "Druid/Bard" | BENCH-003 | active |
| CLASS-002 | Bard: personal DPS, ally DPS gained, uptime, range, mana, solo and party survival at 2/4/8, each Lute | P121 §8; UD 13 | P2 | Partial | - | - | Per-Lute table | Report | Ballad adds range not damage | Austin's open call "Druid/Bard" | - | active |
| CLASS-003 | No generic class-wide buffs, new forms or new equipment | P121 §1, §7, §8 | P2 | Done (rule) | - | - | - | - | - | - | - | active |
| CLASS-004 | Classes with similar weapon, ability or armour types share equipment families; new families allowed when they change play | VR; LMEM 2026-12-14 | P2 | Done (rule) | - | - | - | - | - | - | - | active |
| CLASS-005 | Three builds per class minimum; each class set balanced on its own for endgame; T7-T10 identities by danger band | LMEM IR2 2026-12-14 | P2 | Partial | class_bench.rs | - | Three viable builds measured per class | Bench | 220 loadouts measured (S32) | Not judged per class | - | active |

## EQUIP: equipment utility measurements (P121 §11, S50)

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| EQUIP-001 | Measure each listed item by its real function (Prospector, Alchemist, Echo Chamber, Equilibrium, Architect's Seal, Event Horizon, Vial, Realitybreaker, The Origin, Mantle, Legionbreaker, others flagged) | P121 §11 | P2 | Partial | equipment_measure.rs, unique_utility.rs | 9b2bd1d, a8f3a72 | Every item has a function-appropriate measure | Report | equipment-measurements.md, unique-utility.md | Legionbreaker; Event Horizon in dense groups and control; Seal across ability types | - | active |
| EQUIP-002 | Prospector and Alchemist two-piece consolidation without new pieces | P121 §11; UD 6-7 | P2 | Experimental-off | bal/equipment | 98f7a7c | Decision recorded | Review | S36 | Decision pending | - | experimental |
| EQUIP-003 | No recursion, duplication, cooldown bypass or reward multiplication from equipment effects | P121 §11 | P2 | Done | equipment_echo.rs, equipment_chains.rs | 98f7a7c | Tests | Tests | S35-S37 | - | - | active |
| EQUIP-004 | Vial of Black Rot bounded spread, incl. pet-triggered kills where appropriate | P121 §11; UD 11 | P2 | Partial | devices::Chain | 98f7a7c | Tests; pet trigger decided | Tests | equipment_chains.rs | Pet trigger: decision pending | - | active |
| EQUIP-005 | Event Horizon wearers take 42-71% more damage in survival runs | CR S43 | P2 | Open | unique_utility.rs (#[ignore] expectation) | a8f3a72 | Explained or fixed | Test | Failing ignored expectation | - | - | active |

## LOOT: loot rarity progression (A §2-§3, P121 §25)

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| LOOT-001 | Legendary and Divine genuinely rare, above all in danger 1-10 (playtest: over 200M guide value in about 5 minutes; 14-20 feels closer) | A §2; T-1216-0434Z | P1 | Open | crates/shared/src/loot.rs | - | Measured Legendary/Divine per active hour in danger 1-10 within the candidate targets | Kernel measurement per hour, live vs candidate | - | - | LOOT-002 | active |
| LOOT-002 | Audit the whole acquisition pipeline (base rates, kill frequency, boss, elite, conditional rarity, independent rolls, class weighting, luck, Fortunate, Fortune, sets, UT, completion rewards, residents, upgrading, guide multipliers) and say whether the excess is supply, valuation or both | A §2 | P1 | Open | docs/loot-progression-audit.md (to write) | - | Report attributes the 200M/5 min to its sources | Exact + measured | - | Not solved by lowering guide prices alone | - | active |
| LOOT-003 | Danger-based ordinary rarity table (A §3 table, conditional on a gear drop) as an off-by-default candidate | A §3 | P1 | Open | loot.rs (`LootConfig`) | - | Flag off; exact tables tested | Tests | - | Austin reviews numbers | LOOT-002 | experimental |
| LOOT-004 | Boss, elite, set and signature UT rarity tables evaluated separately; no universal multiplier that makes low bosses beat high ordinary farming | A §3 | P1 | Open | loot.rs | - | Per-source tables in the candidate | Exact | - | - | LOOT-003 | experimental |
| LOOT-005 | Report per active hour: drops, each rarity, mean/median intervals, percentiles, sellable value, direct gold, profitability; low-level and endgame characters on low danger; both modes; luck builds; live and candidate | A §3; P121 §25 | P1 | Open | kernel tests | - | Table per danger 1-20 | Measurement | - | Reuse S42 harness | LOOT-003 | active |
| LOOT-006 | Ordinary loot stays available for new players; do not cut every reward | A §3 | P1 | Done (rule) | - | - | Common/Uncommon per hour not lower than live in the candidate | Measurement | - | - | - | active |
| LOOT-007 | Earlier candidate (`--loot-candidate`): danger 11-20 gear 11-15%, potions on the tier row | CR S42, S45; UD 1-2 | P1 | Experimental-off | loot::CANDIDATE | fff9967 | Flag off | Tests | loot-candidate-comparison.md | To be reconciled with LOOT-003 (conflict C-3) | - | experimental |
| LOOT-008 | 119 acquisition classifications, batches A-G | CR S45; UD 4 | P3 | Partial | docs/acquisition-review.md | fff9967 | Decision applied | Review | Proposals only | Decision pending | - | active |
| LOOT-009 | Danger 11-20 gear and potion chance stop at ring 10 | CR S18 | P1 | Partial | loot.rs | - | Addressed by the candidate | Exact | Investigated only | Feeds LOOT-003 | - | active |
| LOOT-010 | Per-player damage threshold loot, independent rolls, personal bags; XP killer full, others half | MEM 2026-12-12 | P1 | Done (rule) | kernel | - | - | - | - | - | - | active |

## GATHER: gathering production (A §4, P121 §18)

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| GATHER-001 | Audit every ore and gathering resource: node density, capacity, respawn, action time, success, yield, tools, skill, Prospector, modifiers, travel, residents, routes, danger | A §4 | P1 | Open | crates/kernel/src/gather.rs, crates/shared/src/gather.rs | - | Report per resource | Measurement + exact | - | Playtest: ore far too fast | - | active |
| GATHER-002 | Candidate ore per active hour: Copper 450-500, Iron 425-475, Silver 400-450, Gold 375-425, Cobalt 350-400, Crimsonite 275-350, Riftstone 200-300 (names match `item::METAL_NAMES`); Coal and every new resource included | A §4 | P1 | Open | shared/src/gather.rs | - | Ordinary, advanced and optimized setups measured inside the bands | Kernel measurement | - | Austin reviews numbers | GATHER-001 | experimental |
| GATHER-003 | Optimized bonuses do not trivialize; tool and skill progression kept | A §4 | P1 | Done (rule) | - | - | Optimized stays under ~2x ordinary | Measurement | - | - | GATHER-002 | active |
| GATHER-004 | Same analysis for herbalism, fishing, cooking and other professions; fishing's 3.75M/h is item value, not gold | A §4; P121 §18; UD 18 | P1 | Open | fishing-rng-correction.md | - | Per-profession table | Measurement | - | - | GATHER-001 | active |
| GATHER-005 | Fishing 1-3 fish a third each; rod lands its tier's fish | CR S47; FND 26 | P1 | Done | kernel gather | bf0306b, c60ef39 | Tests | Tests | S47 | Keep or revert species fix: decision pending | - | active |
| GATHER-006 | Resources stack to 999 | MEM 2026-12-12 | P1 | Done (rule) | item.rs | - | - | - | - | - | - | active |

## CRAFT: refining and crafting recipes (A §5, §7; P121 §34)

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| CRAFT-001 | Full crafting dependency graph: raw ore, bars, fuel, secondary materials, processing, smelting, crafting, forging, upgrade, enchanting, stations | A §5; P121 §34 | P1 | Open | crates/shared/src/workshop.rs, kernel/src/stations.rs | - | Generated graph exported | Tool + test | - | - | - | active |
| CRAFT-002 | Unused resources, obsolete recipes, missing dependencies and disproportionate costs identified | A §5; T-1216-0434Z | P1 | Open | workshop.rs | - | Listed in the graph report | Review | Seen 2026-12-16: forge rarity upgrades (`forge_ore`) cost the legacy monster-drop "ore" material, not smelted ingots; ingots used only by the bench from T3 (`bench_ingots`) and tools | - | CRAFT-001 | active |
| CRAFT-003 | Recipe rework candidate: raw resources demanded by refining; bars demanded by crafting and upgrading; no trivial legacy recipe bypasses the new economy | A §5 | P1 | Open | workshop.rs | - | Off-by-default recipe set | Tests | - | Austin reviews numbers | CRAFT-001 | experimental |
| CRAFT-004 | Detect circular recipes, item multiplication, currency generation, invalid references, duplicate outputs, loops, conversion exploits | P121 §34; A §6 | P1 | Open | kernel tests | - | Graph test fails on any of these | Test | - | Scrap (15%) included | CRAFT-001 | active |
| CRAFT-005 | Players can specialize (gather, refine, fight) and trade materials | A §5 | P1 | Done (rule) | - | - | - | - | - | - | - | active |
| CRAFT-006 | One interconnected resource flow analysis per resource and equipment category (sources, quantities, conversions, dependencies, consumption, destruction, residents, demand, supply, time, guide value) before valuations | A §7 | P1 | Open | docs (to write) | - | Table per resource | Report | - | Blocks VALUE-001 | GATHER-001, CRAFT-001, LOOT-002 | active |

## UPGRADE: equipment rarity upgrading (A §6)

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| UPGRADE-001 | Every upgrade path evaluated (C-U, U-R, R-L, L-D, direct, tier, special, set, UT) with total material and self-farmed time | A §6; T-1216-0434Z | P1 | Open | workshop.rs `forge_ore`, `forge_plan` | - | Table per path and tier | Exact + gather rates | Today `forge_ore` = 10 x r^2 x (tier+2) legacy ore per step, forge tier caps rarity | Playtest: Divine too easy | GATHER-001 | active |
| UPGRADE-002 | Candidate bar costs (mid-tier illustration 10/30/120/350 bars at 3 ore a bar) with secondary materials, tier- and item-specific | A §6 | P1 | Open | workshop.rs | - | Off-by-default cost table | Tests | - | Today SMELT_ORE = 2 | UPGRADE-001 | experimental |
| UPGRADE-003 | Common-to-Divine self-farmed targets: T1-T3 2-4 h, T4-T6 4-8 h, T7-T8 8-15 h, T9 15-25 h, T10 25-50 h; eligible UT individually | A §6 | P1 | Open | - | - | Candidate lands inside the bands | Exact from GATHER-002 rates | - | - | UPGRADE-002 | experimental |
| UPGRADE-004 | No failure gambling, no paid shortcut, no artificial waiting as the cost | A §6 | P1 | Done (rule) | - | - | - | - | - | - | - | active |
| UPGRADE-005 | Combat drops vs crafted upgrades: neither invalidates the other; rarity and enchant interactions checked; no profitable loops, multiplication or rarity bypass | A §6 | P1 | Open | - | - | Report + CRAFT-004 test | Test | - | - | CRAFT-004 | active |

## RESIDENT: resident economy corrections (P121 §14, approved)

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| RESIDENT-001 | No starting gold for residents | P121 §14 | P1 | Open | crates/kernel/src/config.rs `RESIDENT_GOLD`, world.rs | - | New residents start with 0 | Test | Code still grants 300K (`RESIDENT_GOLD`) | Approved correction | - | active |
| RESIDENT-002 | No passive daily gold for residents | P121 §14 | P1 | Open | kernel | - | No daily grant | Test | - | Approved | - | active |
| RESIDENT-003 | Residents never buy on the Market or place buy orders | P121 §14; MEM 2026-12-12 | P1 | Open | kernel brain / market | - | No resident buy in any run | Test | UD 23 (whether residents buy) | Approved | - | active |
| RESIDENT-004 | Resident selling kept and configurable | P121 §14 | P1 | Done (rule) | - | - | - | - | - | - | - | active |
| RESIDENT-005 | Resident balances tracked apart: loot, sales, earlier grants, production, listings, human purchases from residents, unsold stock; reported as sequestered | P121 §14, §36 | P1 | Partial | kernel/src/watch.rs, economy-residents.tsv | 37b6afc | Each listed counter exists | Test | S48 split | Split by origin missing | - | active |
| RESIDENT-006 | No mission, calendar, membership or pass currency for residents; no fake trades or history | P121 §14 | P1 | Open | kernel | - | Test | Test | - | - | - | active |
| RESIDENT-007 | Existing balances not deleted without a reviewed migration; no human wipe | P121 §14; A §10 | P1 | Done (rule) | - | - | - | - | - | - | - | active |

## COIN: currency issuance and dungeon coins (P121 §15-16)

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| COIN-001 | 1M gold = about $1 purchase reference; no NPC selling, no alchemy, Shop never buys | P121 §15; MEM | P3 | Done (rule) | town.rs | - | - | - | - | - | - | active |
| COIN-002 | Currency creation tracked apart from transfers | P121 §15, §36 | P3 | Partial | kernel/src/econ.rs | - | Every source and sink a column | Test | gold_made, calendar_gold (S12) | Full source list in P121 §36 | - | active |
| COIN-003 | Renewable gold pouches replaced by dungeon boss coin stacks (P121 §16 table) as a candidate; old pouches keep working | P121 §16 | P3 | Open | - | - | Flag off; exactly-once, atomic, checked 64-bit, reconnect, crash and replay safe | Tests | - | Decision pending | - | experimental |
| COIN-004 | Coin rolls independent of Fortunate, Fortune, Forager; knobs per mode, dungeon, boss, eligibility, distribution, events; softcore 25/50/100% compared | P121 §16 | P3 | Open | - | - | Knobs exist | Tests | - | - | COIN-003 | experimental |
| COIN-005 | Accounts start with 0 gold; gold scarce; no gold from kills; short labels | MEM 2026-12-13 | P3 | Done (rule) | - | - | - | - | - | Coin candidate is the directive's exception | - | active |

## REWARD: profitability, recurring rewards, pass, monetization (P121 §17-21)

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| REWARD-001 | Profitability targets per activity (P121 §17 table) with new gold, item value, rare EV, costs, losses, tax and realized profit kept apart | P121 §17 | P3 | Open | - | - | Table per encounter and profession | Simulation | gold-generation-model.md (partial) | - | LOOT-005, GATHER-001 | active |
| REWARD-002 | Recurring rewards 15M free / 30M member, monthly and seasonal both modeled, neither active | P121 §19 | P3 | Open | - | - | Both models in the simulation | Simulation | - | Decision pending | ECON-004 | experimental |
| REWARD-003 | Membership $5-10 ($7.99 reference), no paid power, no punishing missed days | P121 §19, §21 | P3 | Open | monetization-architecture.md | - | Model | Simulation | Proposal only | - | - | experimental |
| REWARD-004 | 60-90 day pass, about 50 levels, premium returns about 75% as gold ($9.99 / 7.5M), retroactive premium unlock | P121 §20 | P3 | Open | - | - | Model | Simulation | - | - | - | experimental |
| REWARD-005 | No real payments, loot boxes, fake discounts, paid best-in-slot | P121 §21; A §10 | P3 | Done (rule) | - | - | - | - | - | - | - | active |

## VALUE: item valuation (P121 §22-24)

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| VALUE-001 | Complete per-item valuation registry with every P121 §22 field; retired, internal and unobtainable apart | P121 §22 | P3 | Open | tools/audit-export | - | Every item id has a row | Export | item_availability.json (S30) | After CRAFT-006 (A §7) | CRAFT-006 | active |
| VALUE-002 | Acquisition-time distributions (median, p90, p95, p99) from the P121 §23 formula | P121 §23 | P3 | Open | - | - | Per rare item | Exact | - | - | LOOT-005 | active |
| VALUE-003 | Rare and megarare classifications on existing items; no new megarares | P121 §24 | P3 | Open | - | - | Candidates listed | Review | - | - | VALUE-001 | active |
| VALUE-004 | Austin sets final prices and drop rates; all numbers data-driven | SCE; CR C1 | P3 | Done (rule) | economy-config.md | - | - | - | - | - | - | active |
| VALUE-005 | E1 VALUE_CAP, E2 guide band, E3 plain listings, E4 resident listing prices, E5 issuance by stage, E6 abuse thresholds | UD 20-25 | P3 | Partial | pricing.rs, watch.rs | 37b6afc | Decisions applied | Review | Reports written | Decision pending | - | active |

## PET: pets (P121 §26)

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| PET-001 | Formula C, incubator top off, hatch-up options, all off | P121 §26; CR S46; UD 16 | P3 | Experimental-off | kernel pet config flags | e030482 | Flags off | pet_config.rs | S46 | Decision pending | - | experimental |
| PET-002 | Unlimited high-rarity NPC egg supply vs rare pet acquisition | P121 §26 | P3 | Partial | - | - | Recommendation with measurements | Report | pet-economy-investigation.md §11 | - | - | active |
| PET-003 | One home for resident egg counts | UD 17 | P3 | Open | econ.rs, watch.rs | - | One file | Review | - | - | - | active |
| PET-004 | Pets in the Hideout; hi-res pets only | MEM | P3 | Done (rule) | - | - | - | - | - | - | - | active |

## MARKET: Market architecture and analytics (P121 §27-35)

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| MARKET-001 | No economic buy limits, floors, bands or automatic corrections; flipping legitimate | P121 §13, §28; CR S9, S34 | P3 | Done | town::buy_limit | 7254ee3 | Test | economic_integrity | S34 | - | - | active |
| MARKET-002 | Rarity normalization A vs B compared; listing confirmation says what is removed; no silent change | P121 §27; UD 22 | P3 | Partial | market-normalization-review.md | 37b6afc | Decision + confirmation text | Review | Report | Decision pending | - | active |
| MARKET-003 | Separate price layers, per-item guide overrides, checked 64-bit totals | P121 §28 | P3 | Done | shared/src/pricing.rs | 37b6afc | Tests | Tests | S48 | - | - | active |
| MARKET-004 | Durable, idempotent transaction records with every P121 §29 field | P121 §29 | P3 | Partial | market-trades.tsv | - | Every field present; no duplicate on replay | Test | S14 history | Missing fields (offer ids, config version, participant class) unchecked | - | active |
| MARKET-005 | Statistics (bid/ask, VWAP, medians, depth, fill times, volatility, human/resident/admin volume) and 5m/1h/1d aggregates with update markers, off the tick | P121 §30-31 | P3 | Open | - | - | Aggregates written | Test | market-prices.tsv hourly (S14) | - | MARKET-004 | active |
| MARKET-006 | Spread/flip, shock and processing reports; read-only API architecture | P121 §32-35 | P3 | Open | - | - | Reports from records | Review | - | - | MARKET-005 | active |
| MARKET-007 | Global Market across machines | CR S23, S31 | P4 | Open | cross-world-market-requirements.md | - | - | - | Design only | - | - | deferred |
| MARKET-008 | Enchantments wiped on listing so listings stack | MEM 2026-12-11 | P3 | Done (rule) | town::listing | - | - | - | - | - | - | active |

## ECON: telemetry, configuration, simulation, dashboard (P121 §36-39, CR C)

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| ECON-001 | Telemetry by mode; admin shop, god mode and generated items excluded | CR C2-C3, #5, #7 | P3 | Done | econ.rs, economy.tsv | - | Tests | Tests | CR #5, #7 | No dev-client page | - | active |
| ECON-002 | Central configuration and editing for item values, shop prices, Market fees, drop tables, mode multipliers, resource rates, crafting costs, plan rates, currency sources and sinks | CR C1, #6 | P1 | Partial | economy-config.md | - | Every listed number in data | Grep | CR #6 | Still in code: drop odds by ring, UT odds, shop fixed prices, crafting and station costs, gather amounts, fees. The P1 candidates (LOOT, GATHER, UPGRADE) should land as data | - | active |
| ECON-003 | Currency and item lifecycle accounting (P121 §36-37) | P121 §36-37 | P3 | Partial | econ.rs, pet_econ.rs | - | Every listed bucket | Test | - | - | - | active |
| ECON-004 | Configurable simulation, 10 to 10,000 players, 30 days to 10 years | P121 §38 | P3 | Open | - | - | Simulator runs every scenario | Report | - | - | - | active |
| ECON-005 | Admin economy reporting with alerts that never change values | P121 §39 | P3 | Open | - | - | - | - | - | Conflict C-4 | - | active |
| ECON-006 | Measure gold production, sinks, resource production, recipe costs and acquisition times per mode before any value is final | CR C4 | P1 | Open | - | - | - | - | - | Same work as LOOT-005, GATHER-001, UPGRADE-001 | - | active |

## AUDIT: audit package, calculator, dashboard (P121 §40-42, A §10)

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| AUDIT-001 | Calculator covers the revised rarity candidates, resource production and upgrade costs | A §10 | P1 | Open | tools/lotl-drop-calc.html | - | Calculator shows each candidate beside live | Open in browser | Live/candidate loot only (S42) | - | LOOT-003, GATHER-002, UPGRADE-002 | active |
| AUDIT-002 | Interactive dashboard relating gathering speed, refining ratio, upgrade cost, loot acquisition and item value | A §10; P121 §41 | P3 | Open | - | - | Edits recompute the chain; CSV/JSON export with stable ids; never applied live | Open in browser | - | - | AUDIT-001 | active |
| AUDIT-003 | Comprehensive audit (25 items of P121 §40) | P121 §40 | P3 | Open | tools/audit-export | - | Every item present | Review | - | - | - | active |
| AUDIT-004 | Offline dashboard features of P121 §41 | P121 §41 | P3 | Open | - | - | - | - | - | - | AUDIT-002 | active |
| AUDIT-005 | No unsupported confidence on prices | P121 §40 | P3 | Done (rule) | - | - | - | - | - | - | - | active |
| AUDIT-006 | Package, calculator and dashboard from one revision with build metadata; stale findings removed; TEST_SERVER refreshed | P121 §42 | P3 | Partial | tools/audit-export/build_package.py | a3bdb64 | Metadata matches the live build | Build | HP: TEST_SERVER still a3bdb64 | Refresh at next build | - | active |

## MODE: character modes and death (CR A, B)

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| MODE-001 | Softcore death keeps the four worn pieces, level, XP, elixirs, prestige, mastery; the whole pack is destroyed | CR A1, #1; SCE | P0 | Done | kernel modes.rs | - | Tests | Tests | Protocol 95 | Not human played | - | active |
| MODE-002 | Mode indicators at selection, inspection, nameplates, records, leaderboards; separate records by mode | CR A4, #4 | P2 | Partial | client | - | All five places | Screenshot | Character cards seen | Nameplate unseen; Record window and separate records missing | - | active |
| MODE-003 | Reward multipliers per mode and category, applied once, guaranteed rewards never chance | CR B, #2 | P1 | Done | kernel | - | Tests | Tests | CR #2 | Knob pages not seen on screen | - | active |
| MODE-004 | One unified economy across modes (shared bank, Market, trading, crafting) | SCE; CR A5 | P1 | Done (rule) | - | - | - | cross_mode.rs | S47 | - | - | active |

## CONTENT: content, world and progression systems

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| CONTENT-001 | Content freeze: no new items, equipment or unrelated features | P121 §1; A §10 | P0 | Done (rule) | - | - | - | - | - | - | - | active |
| CONTENT-002 | Twelve missing danger levels built | CR #14; S44 | P2 | Partial | content/dungeons | merged at protocol 119 | Each dungeon has its region | dungeon_runs.rs | Built and tested | Regions for 11+ wait | - | active |
| CONTENT-003 | Older dungeons raised to their standard one by one | CR I1, #15 | P2 | Open | - | - | - | - | - | Content freeze | - | deferred |
| CONTENT-004 | Abyss stays; danger 1-20 smooth; nothing retired; 20 dungeons a target not a cap | LMEM 2026-12-14 | P2 | Done (rule) | - | - | - | - | - | - | - | active |
| CONTENT-005 | Unique rewards reviewed against identities; per-mode acquisition time; slower routes; more plan-only recipes | CR E, F, #9, #10 | P2 | Partial | unique-rewards.md | a8f3a72 | - | - | S27, S43 | - | - | active |
| CONTENT-006 | Mastery challenges, survival feats, cosmetics, cosmetic ability effects | CR G, #11 | P2 | Partial | client record.rs | - | - | - | Feats and titles seen | Cosmetics not implemented | - | active |
| CONTENT-007 | Realm procgen up front, waystones, friend teleports, 10 s cooldown | CR M8-M12 | P2 | Partial | kernel world.rs | - | - | - | M9-M11 done | M12 up-front generation stage D | - | active |

## BUG additions from the 2026-12-16 playtest

| ID | Requirement | Source | Priority | Status | Files | Commit | Acceptance criteria | Verification method | Evidence | Limits / remaining | Depends on | State |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| BUG-009 | Legendary and Divine far too common in danger 1-10 | T-1216-0434Z | P1 | Open | - | - | See LOOT-001 | - | - | - | LOOT-001 | active |
| BUG-010 | Hideout upgrades reach Divine far too easily | T-1216-0434Z | P1 | Open | workshop.rs | - | See UPGRADE-001 | - | - | - | UPGRADE-001 | active |
| BUG-011 | Ore far too fast (target 2-3 h per 999 stack) | T-1216-0434Z | P1 | Open | gather.rs | - | See GATHER-002 | - | - | - | GATHER-002 | active |
| BUG-012 | New ores, bars and smelting unused by crafting and upgrade recipes | T-1216-0434Z | P1 | Open | workshop.rs | - | See CRAFT-002 | - | - | - | CRAFT-002 | active |

## Superseded

| ID | Was | Now | Source |
|---|---|---|---|
| SUP-001 | Phase order A-H (P121 §44) | Priorities 0-4 (A §9) | A §9 |
| SUP-002 | Release to live when a batch is done (2026-12-11) | Private VPS deploys after full regression with backups and rollback; public release only on Austin's yes | P121 §1; CR O |
| SUP-003 | Insurance Agent cover | Fatekeeper converts modes only; old cover paid back on load | CR S8 |
| SUP-004 | Permadeath bags anyone can open for 5 minutes | Items destroyed | CR S7 |
| SUP-005 | Renewable ultra-rare Gold Pouch | Dungeon boss coin candidate (COIN-003); old pouches keep working | P121 §16 |
| SUP-006 | 4 h Market buy limits | No economic buy limits | CR S9, S34; P121 §13 |
| SUP-007 | Softcore keeps 12 pack slots; mode switch either way | CR "Superseded" table | SCE |
| SUP-008 | "No economy dashboard" (2026-12-12) | Admin reporting and offline dashboard required | P121 §39, §41; A §10 |

## Conflicts between sources

| ID | Conflict | Applies | Status |
|---|---|---|---|
| C1 | Boss Divine 0.758% vs 0.735%: UD 5 says not shown within sampling error, HP S45 says sampling noise (z 1.67; 96M pieces z 0.67) | S45 evidence is newer and has the test; update UD 5 at the next package | Open (doc fix) |
| C2 | MEM "bots never buy" vs code that may still let residents buy (UD 23) | RESIDENT-003 enforces it as an approved correction | Open until RESIDENT-003 |
| C3 | Earlier `--loot-candidate` raises danger 11-20 gear vs A §3 lowering high rarity at low danger | Both stay off; build A §3 so both can be compared | Open |
| C4 | MEM login calendar 500K/month and pass 1M/month vs P121 §19 15M/30M budgets | P121 budgets are candidates; live amounts stay until Austin reviews | Open, decision pending |
| C5 | HP "hand-over polling, then Phase B effects, then editor" vs A §9 | A order: P0 (hand-over polling, register, integrity) then P1 (visuals, loot, gathering, recipes, upgrades, residents) before the editor (P2) | Resolved by precedence |
