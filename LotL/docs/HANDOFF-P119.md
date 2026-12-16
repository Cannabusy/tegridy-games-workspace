# Resume guide: Austin's directives of 2026-12-15 13:39 UTC (after protocol 119)

Written so any Claude session (this project's or Austin's "Land of the Lost" project) can pick
the work up from GitHub alone. Keep this file current; it is the single place that says what
is done, what is on which branch, and what is next.


## Handed over 2026-12-16 05:50 UTC: three finished branches waiting to merge (read first)

Austin moved the amendment A work to his "Land of the Lost" project. Work here stopped. Main is
clean at the live build (8bf5ec9 plus docs). Three branches are finished and pushed, and none is
merged or deployed:

- `p121a/register` (f23e82a): permanent requirements register `docs/requirements-register.md`
  (225 rows: 88 Done, 45 Partial, 86 Open; conflicts and Superseded tables). Docs only.
- `p121a/fx` (cd511cb, S58): grenades, bombs, decoys, summons and wisps drawn as real art over
  their telegraph ring; snare trap no longer a 3.3-tile fence; Druid Wolf and Bear forms get their
  own skins (new skins appended to `skins.json`, no index moved); generated per-ability matrix
  `docs/fx-coverage-matrix.md` (84 PLACEHOLDER and 96 PROCEDURAL stages left; enemy statuses not
  shown is the biggest); test that no ability object is a plain circle. Regression 509/0. Client and
  content only, protocol 121 unchanged. Correctness/visual: may be released privately after merge.
- `p121a/econ` (fc88a29, S59): live measurements and three candidates, all OFF by default
  (`--rarity-candidate`, `--gather-candidate`, `--upgrade-candidate`, test worlds only); flags-off
  behaviour pinned identical to main. Findings: live rarity has no danger term (60/26/10.5/3.43/
  0.07% everywhere); 200M in 5 minutes comes from supply plus the x20/x100 price multipliers; the
  forge takes Common to Divine for 300 x (tier+2) iron ore only; ore runs 5,400-8,400 per hour.
  Docs `docs/economy-progression-2026-12-16.md`, `docs/crafting-graph-2026-12-16.md`; calculator
  has an Economy panel. Regression 515/0. Protocol unchanged. Needs Austin's review before any
  candidate goes live (note: the §3 table gives more Divine than live at D17-20).

Merge order: register, fx, econ (each touches `HANDOFF.md` and `docs/consolidated-requirements.md`
by appending; keep both sides on conflict). Then update the register rows FX-001/002, LOOT-*,
GATH-*, CRAFT-*, UPG-* from "Open (in progress)" with the branches' evidence.

## Start here (2026-12-15 late; read this first)

**Requirements register (2026-12-16): `docs/requirements-register.md`: 225 rows, 86 Open and 45 Partial (counts in its Summary); update it in every commit.**

**Source of truth now: `docs/DIRECTIVE-CONSOLIDATED-P121.md`** (Austin, 2026-12-15 23:42 UTC,
verbatim). It wins over earlier economic proposals; earlier approved requirements that do not
conflict still hold (content freeze, provisional economy values, experimental configs off, no
payment processing, no Steam, private VPS deploys after regression with backups and rollback).
Work its phases A to H in order (§44); report per §46.

**Amendment A (2026-12-16 04:34 UTC, `docs/DIRECTIVE-AMENDMENT-P121-A.md`) wins on conflicts and
replaces the phase order with Priorities 0-4 (its §9).** Austin's playtest on the live build: in
D1-D10 Legendary and Divine drops are far too common (over 200M guide value in about 5 minutes;
D14-D20 feels closer); hideout upgrades reach Divine far too easily; ore is far too fast (target
2-3 h per 999 stack); the new ores, bars and smelting are not used by crafting or upgrade recipes;
the thrown grenade on the ground is still a plain circle (its explosion has art), and other
classes have the same gap. Every table in the amendment is a candidate, not an approved value.
The permanent requirements register `docs/requirements-register.md` (written 2026-12-16, 187 rows; summary at its top) is the checklist every session
keeps current; nothing is marked done without verification evidence.

- **Live on the private VPS:** 8bf5ec9 (Phase A), released 2026-12-16 01:17 UTC, run 49683913729;
  protocol 121. VPS `slow.log` after the release held only the old pre-S49 status+friends
  entries. The audit package and calculator in Austin's files are still from a3bdb64 (same game
  rules); refresh `TEST_SERVER` in `tools/audit-export/build_package.py` to 8bf5ec9 at the next
  package build (not rebuilt now, to save credit, per §1). Every release
  keeps a rollback build (`~/rollback/`) and a save backup (`~/backups/pre-release-*.tgz`).
- **Done before the directive (all live):** S49 server pauses, S51 latency tests, S53 benchmark
  method, S54 playtest bugs (invisible dungeon enemies, Potion of Recall, double-click), S55
  client start (16-19 s to 0.5 s, 7.7 GB to 0.7 GB), S55b loading screen in the launcher's style
  (portal, progress bar; held until the classes and keepers are built, 2.4 s; three builder
  threads) and the Aura of Warding readability fix (its dome was stretched opaque over its
  5-tile reach; now a small see-through dome over the bearer, reach shown by the ground ring;
  any effect stretched over its reach is drawn see-through).

### Directive status, phase by phase (checked against the code on 2026-12-15)

| Phase | Item | Status | Where to start |
|---|---|---|---|
| A | Remaining synchronous persistence (§2) | **Done (S57, on main 8bf5ec9, released 2026-12-16):** `claims.rs` thread does claims, take-overs (flushed before the answer), wants listing, roster reads, restart/update/tuning files; claim pending until confirmed; hand-over in two steps, no wait on the tick. Start-up recovery still runs before the first tick (by design) | docs/phase-a-stability.md part 2; deploy and watch the VPS `data/slow.log` |
| A | World transition responsiveness | Partly: connect and world map off the UI thread, map cached per world (S55); the tick no longer waits on hand-overs or claims (S57); a claim is asked at once on Join. Hand-over still polls: the holder lists requests and the asker asks again every 0.5 s (up to ~0.5 s each side) | `game.rs` 0.5 s block: list wants and re-ask more often, or wake the holder on a new request |
| A | Sprite loading stutters | **Done (S56, on main 8bf5ec9, released 2026-12-16):** 3 background builders, monsters queued from snapshots, built on the spot if needed (never invisible); a dungeon's roster is queued when its portal is within 18 tiles or inside (first frames in Demon Pit: slowest 28-33 ms to 11-12 ms) | docs/phase-a-stability.md part 1 |
| A | Bounded sprite caching | **Done (S56, on main 8bf5ec9, released 2026-12-16):** byte budget `LOTL_SPRITE_MB` (default 1024 MB), last-drawn stamps, `Atlas::trim` between frames on the main thread lets go of monster skins not drawn for 600 frames; classes and the first batch pinned; a skin drawn this frame never let go | `crates/draw/src/atlas.rs`, `crates/draw/tests/sprite_budget.rs` |
| A | Measurements (§2 list) | Startup, login, relog, quit measured (docs/client-smoothness-2026-12-15.md); dungeon first entry and long-session memory measured (docs/phase-a-stability.md); `startup.log` from Austin's Windows client still wanted | headless report lines `dungeon entry:`, `sprites:`; `--relog`, `LOTL_TIMING=1` |
| B | Real effects (§9) | One readability fix; placeholder audit not done | `docs/design-live-editor-and-fx.md` Part B |
| B | Admin dungeon/world editor (§10) | Design only | same doc, Part A |
| C | Equipment (§11), Druid (§7), Bard (§8), Convergence d20/18/16 candidate off by default (§5), Demon Pit two candidates off by default (§6), Abyss (§12) | Not done. Benchmark method per §4 is in place (S53 rows primary, dodge beside, old rows historical) | `crates/kernel/tests/class_bench.rs`, `combat_investigation.rs` `encounters_s53` |
| D | Resident economy corrections (§14) | Not done | S48 split residents into `economy-residents.tsv`; start there |
| E | Coin drops, rewards, membership, pass, overrides, telemetry (§15-21) | Not done; price layers and guide overrides exist (S48, `shared/src/pricing.rs`) | reuse S48 |
| F, G, H | Audit, market analytics, integration | Not done; trade history and abuse telemetry exist (S48) | reuse |

Credit: Austin's usage resets Wednesday Dec 16, 10 PM CT. Work stopped on 2026-12-16 00:40 UTC
to save credit, with `main` clean at the released build. **Start the next session at Phase A,
row 2 (hand-over polling in the `game.rs` 0.5 s block)**, then the small Phase A leftovers in
docs/phase-a-stability.md ("What is left"), then Phase B: the effects placeholder audit
(`docs/design-live-editor-and-fx.md` Part B, and Austin's rule that every effect is chosen or
altered to suit this game), then the editor's layout overlay format (Part A, step 1). After a
release, read the VPS `data/slow.log` through the release run's "Server health" step to confirm
no slow ticks from claims or hand-overs.

## The directives (summary; full text: `docs/directives-2026-12-15-1339.md`)

Two directives, followed together; where they conflict, "Economy Architecture and Private
Deployment Clarification" wins. Austin's clarification: private VPS deploys are authorized after
a successful full regression; public Steam release is not; every price, drop rate, rarity
multiplier, gold rate and monetization value stays provisional; content freeze holds; no new
items or unrelated features. Every proposed balancing change is built OFF by default (a config
or server flag) and its impact reported separately; live changes only for approved corrections.
Austin's reporting rule: message him only with a decision or the final report plus a rebuilt
audit package and drop calculator.

## Baseline

- `main` at **0dafe93** (protocol 119): the integrated, frozen build. Audit package and
  calculator built from it are in Austin's project files (`audit/`, `tools/lotl-drop-calc.html`).
- Baseline branches on the remote: `baseline/pre-balancing-7c72e19`, `baseline/p107-9fbfd3e`, `baseline/p119-0dafe93` (main itself carries only this guide on top of 0dafe93 until S52 merges).

## Streams

| Id | Stream | Branch (remote) | Head | State |
|---|---|---|---|---|
| S45 | Loot: candidate potions on the tier row (event dungeons keep 10.5%), boss Divine audit (sampling noise, no RNG defect), 119 classifications reviewed (`docs/acquisition-review.md`) | `p119/loot2` | fff9967 | done, merged into `p119/integration` |
| S46 | Pets: Formula C by danger, incubator and hatch-up options (all off; flags `--egg-formula-c`, `--egg-incubator-top=`, `--egg-hatch-up=`), Forager measured, egg and pet lifecycle telemetry (live) | `p119/pets2` | e030482 | done, merged into `p119/integration` |
| S47 | Correctness: fishing count 1-3 (live), fish species fix (live, separate commit c60ef39, revertable), server-side mode conversion check at the Fatekeeper plus dated history (save field `modes=`), cross-mode trading tests, seasonal review doc | `p119/correct` | bc9a48d | done, merged into `p119/integration` |
| S48 | Economy: price layers (`shared/src/pricing.rs`), per-item guide overrides (none set), MAX_PRICE lifted to the 64-bit technical limit (PROTOCOL 120), `--guide-unbounded` (off), resident economy split (`economy-residents.tsv`), abuse telemetry (`abuse.tsv`, logging only), reports: market normalization, gold model, monetization | `p119/econ` | 37b6afc | done, merged into `p119/integration` (protocol 120) |
| S49 | Server pauses (Austin's P0, 19:33 UTC): cause found and fixed, friends/whispers/clans disk work moved off the game thread (`docs/server-pause-investigation.md`) | `p119/stability` | 44f1e41 | done, on `main`, live |
| S49b/S53 | Benchmark method (leash bound, engaged time, threat target, Stasis rule, dodge variant; harness only), Convergence trash and Demon Pit by enemy (`docs/benchmark-method-and-encounters.md`); Abyss collapse benchmark not done | `p119/bench` | see HANDOFF.md S53 | done except Abyss, on `main` |
| S50 | Equipment: two-piece Prospector and Alchemist (off by default), resource and consumable measurement apart from DPS, Echo Chamber and Seal across classes, Event Horizon in dense groups, pet-triggered poison chains, Equilibrium | not started | | held back for the live fixes; next after effects |
| S51 | Networking: 30-300 ms with jitter, loss and cuts in `bots` (`--rtt --jitter --loss --drops`), report `docs/network-latency-report.md` | `p119/stability` | cb61ea2 | done, on `main` |
| S52 | Integrate into `main`, full regression, private VPS deploy, rebuild package and calculator | `main` | bc14a3f | done (protocol 121 live, package rebuilt) |
| S54 | Playtest bugs: invisible dungeon enemies, Potion of Recall, double-click drag (`docs/live-bugfixes-2026-12-15.md`) | `p119/livefix` | 4ab2493 | done, on `main`, live |
| S55 | Client smoothness: loading card, background skin builds, async connect and world map, fast quit (`docs/client-smoothness-2026-12-15.md`) | `p119/client` | bc14a3f | done, on `main`, live |

Each stream's own report is its HANDOFF.md section and its register row in
`docs/consolidated-requirements.md` on its branch.

## Integration status (2026-12-15 16:30 UTC)

S45-S48 are merged; `main` is at the integrated build (crates and content as **fdbfb36**,
protocol 120). Full regression at fdbfb36: **488 passed, 0 failed, 51 ignored**.
Conflicts resolved: shared docs kept both sides; `exchange.rs` keeps the S48 saturating totals
and trade history plus the S46 egg fills; `world.rs` keeps `pet_econ` and `watch`; the server
keeps both sets of flags and writes `economy.tsv` (with the S46 egg columns),
`economy-residents.tsv` and `abuse.tsv`.

**Private VPS**: "LotL release" run 49576232081 released fdbfb36 at 16:14 UTC (tests, build,
publish all passed). The publish step first kept the old build under `~/rollback/` and all
saves under `~/backups/pre-release-*.tgz` (docs/operations.md). Before the restart the old
server logged slow ticks of 650-1,090 ms, all in the "status+friends" phase; look at it in S51.

**Package and calculator** rebuilt from `main` (crates and content unchanged from fdbfb36),
validation 23/23, with the regression log and benchmarks (combat CSVs from the integrated
build's earlier run; loot and resident-economy CSVs re-measured on fdbfb36). Copied to
Austin's project files (`audit/LotL_Economy_Audit_Package.zip`, `tools/lotl-drop-calc.html`).
`tools/audit-export/manual/unresolved_decisions.md` lists every open decision (1-19, E1-E6,
L1-L2, P1, C1-C2, T1).

**Directive of 19:33 UTC** (Austin): P0 the pauses and networking, P1 benchmark method,
Convergence, Demon Pit, P2 equipment after the method fix and Abyss if budget allows, then
S52. Change no economy values; fishing's 3.75M an hour is item value, not gold; candidate
loot and Formula C stay off. Save credit: reuse valid results, no package rebuild between
streams. In the next export, clean stale entries (protocol 96, addressed findings, old
deployment notes) from unresolved_decisions.md and the build metadata.

Done on `p119/stability` (pushed): S49 pauses fix (44f1e41), S51 networking (cb61ea2).
Next: benchmark method (S49b), then equipment (S50), then S52 (merge `p119/stability` into
`main`, full regression, release, package with the cleanup above).

## How to resume

1. `git fetch` and read this file on `main`, then each stream branch's last HANDOFF.md section.
2. Integrate in this order (fewest conflicts first): `p119/correct`, `p119/loot2`,
   `p119/pets2`, `p119/econ` into a branch `p119/integration` cut from `main`. Expected
   conflicts: HANDOFF.md, docs/consolidated-requirements.md (keep every S row, ordered S45-S48),
   docs/README.md, docs/roadmap.md, tools/audit-export/manual/FINDINGS.md (two streams each add
   an item 31: renumber the second to 32), tools/audit-export/manual/unresolved_decisions.md,
   crates/server/src/game.rs and main.rs (pets and econ both add economy.tsv columns and flags:
   keep both, pets' egg columns then econ's), crates/kernel/src/econ.rs (small).
   PROTOCOL: econ bumps to 120; keep 120 unless another stream changed wire or save types.
3. After merging: regenerate the source register
   (`LOTL_WRITE_REGISTER=1 cargo test --release -p lw-kernel --test source_register`), then
   `cargo test --release --workspace -j 3` from `LotL/` (the client audio mixer tests are
   timing-flaky under load; rerun them alone if they alone fail).
4. Then S49 and S51 (can run side by side), then S50, then S52.
5. Package: from a clean tree at the final commit,
   `python3 tools/audit-export/build_package.py --tests <full test log> --bench <bench folder>`
   (class benchmarks: `LOTL_BENCH_OUT=<dir> cargo test --release -p lw-kernel --test class_bench -- --ignored --nocapture`;
   encounter benchmarks: `dungeon_runs.rs` `encounter_benchmarks_every_dungeon`, same folder).
6. Private VPS deploy only after the full regression passes: GitHub Actions "LotL release"
   (`docs/operations.md`), keeping rollback builds, save backups and protocol compatibility.

## Open decisions for Austin collected so far (details in each branch's docs)

- S45: Witchmire potions 12% (restored) or 10.5%; which acquisition batches A-G to apply and
  whether to redistribute or keep odds; the fish species bug (also fixed in S47).
- S46: Formula C numbers; danger or tier for dungeons; incubator options; hatch-up under C;
  Forager; duplicate sinks; residents selling eggs.
- S47: fish values now that yields are real (T6 rod about 3.75M value an hour, projected);
  keep or revert the species fix; seasonal option A-G; the other always-zero `below` draws
  (world layout).
- S48: lift `VALUE_CAP`; guide band; listings keep rarity or not; resident listing prices;
  residents buying; gold by stage; level-to-stage mapping; abuse thresholds; chargeback policy.
