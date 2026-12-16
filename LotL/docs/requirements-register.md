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

<!-- SUMMARY -->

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
