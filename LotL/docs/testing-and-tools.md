# Testing and tools

Checked 2026-12-12. Rule from [ENGINE-RULES.md](ENGINE-RULES.md): run `cargo test --release`
before and after every change; run `bots` against a server for anything touching performance.

## Automated tests (~150 `#[test]`s)

**Release gate and nightly full run (BUILD-001, 2026-12-17).** Releases run
`python3 tools/ci_tests.py`: the `ci-test` profile (release optimisation without LTO, 16 codegen
units) and test binaries run four at a time, longest first. It skips the pure measurement benches
(`families`, `builds`, `dungeon_runs`, `equipment_measure`, `combat_investigation`); the
"LotL full tests" workflow runs `--full` every night at 09:15 UTC and on demand, so they still
run. `combat_investigation` is built only with `--features investigation` on lw-kernel. Measured
on 4 cores on 2026-12-17: build 80 s, 76 binaries in 285 s, about 6 minutes in all, against about
24 minutes for `cargo test --release` on the release runner. Locally, `cargo test --release`
still runs everything except `combat_investigation`.

`cd LotL && cargo test --release`. Where they live:

- `crates/kernel/tests/kernel.rs`: the world end to end. Determinism (`same_seed_same_world`),
  seats under churn, **ledger conservation** (`ledger_conserves_value`,
  `hideout_bank_shop_and_exchange`, `hostile_commands_never_crash_or_mint`), combat, statuses,
  no PvP, monsters (spacing, respawn out of sight, pathing, lair bosses), realms opening and
  collapsing, the Abyss, dungeons and keys, residents (portal walking, parties, leaving the
  Abyss, only selling), gold sources, materials, bank, Market, prestige, shared loot/XP, bag
  colours, Overgrown portals.
- `crates/kernel/tests/barter.rs`, `pets.rs`, `workshop.rs`: player trades, pets, stations.
- `crates/kernel/tests/lifecycle.rs` (PRR-003, 2026-12-19): character lifecycles, fast-forwarded:
  every station, portal and chest walkable; eight stand-in players past level 3 in twenty
  minutes; the gatherer-crafter chain under the live switches; death and recovery in both modes;
  ignored `first_pickaxe_from_kill_drops_alone_under_default_rules` repeats finding QA-01.
- Unit tests in `shared` (content round trip, terrain incl. three realms and Abyss and dens,
  items, statuses, shots, pets, workshop, town, pak), `protocol` (every message size and round
  trip), `server` (persist, store handover, users, admin, reports, frames, worlds), `draw`
  (png, paint), `kernel` (exchange, nav), `client` (chat, audio).
- Ignored helpers: `level_pace_report` (resident levels over 40 min, `--ignored --nocapture`),
  `dump_sounds`, `dump_mp3`.
- `crates/kernel/tests/dungeon_runs.rs` `encounter_benchmarks_every_dungeon` (2026-12-15):
  measured clears of every dungeon that opens directly, six standard parties, five seeds each,
  CSVs to `LOTL_BENCH_OUT` (docs/encounter-benchmarks.md):
  `LOTL_BENCH_OUT=/path cargo test --release -p lw-kernel --test dungeon_runs encounter_benchmarks_every_dungeon -- --ignored --nocapture`.
- `crates/kernel/tests/fishing.rs` (S47, 2026-12-15): the fishing roll's distribution (exact
  runs, a pinned seeded sample, fish by rod tier) and, ignored, fish and reference value a
  working and an hour by rod tier with and without Prospector:
  `cargo test --release -p lw-kernel --test fishing -- --ignored --nocapture measure_fishing`
  ([fishing-rng-correction.md](fishing-rng-correction.md)). `cross_mode.rs` and `modes.rs`:
  cross-mode trading and the server's mode-conversion check (fast).
- **Known flaky test**: `client` `audio::mixer::tests::music_fades_in_crossfades_and_falls_silent`
  is timing-sensitive and can fail (rms 0) when the machine is loaded; it passes run alone.
- `crates/kernel/tests/class_bench.rs` (Protocol 107 section 7, 2026-12-15): measured class
  benchmarks with a scripted controller. Two fast tests pin the harness (every playable class
  hurts a dummy and kills a wolf; a measurement repeats exactly). The measurement runs are
  ignored and write CSVs to `LOTL_BENCH_OUT` (default `target/class-bench`): `class_combat`,
  `class_bosses`, `group_scaling`, `dungeon_clears`, `loot_measured_vs_exact`,
  `economy_residents`, each run with
  `cargo test --release -p lw-kernel --test class_bench <name> -- --ignored --nocapture`.
  `LOTL_BENCH_CLASSES=1,12` limits a run to some class ids. Method and results:
  [class-benchmarks.md](class-benchmarks.md).
- `crates/kernel/tests/loot_rng.rs` (S45, 2026-12-15): the boss loot roll emulated and proven
  equal to the kernel, fast fit and independence checks, a scan that no loot path draws a
  shifted `below`, and the ignored audit `loot_rng_audit` (`LOTL_RNG_KILLS` kills per cell,
  writes `loot_rng_audit.csv` to `LOTL_BENCH_OUT`). Results:
  [loot-candidate-comparison.md](loot-candidate-comparison.md) "S45 update".
- `crates/kernel/tests/pet_config.rs` (Register 3 S46, 2026-12-15): the experimental egg
  configurations (`--egg-formula-c`, `--egg-incubator-top`, `--egg-hatch-up`) and the egg and pet
  telemetry. Seven fast tests (the live roll unchanged, Formula C by danger, each option, every
  lifecycle flow on its telemetry row with `World::pet_audit`); ignored measurements
  `egg_tables_exact`, `kill_path_measured`, `hatching_up_measured` and
  `residents_and_players_measured` write CSVs to `LOTL_BENCH_OUT` (default `target/pet-config`).
  Commands and results: [pet-economy-investigation.md](pet-economy-investigation.md) §11.

**Soak (PRR-004, 2026-12-19).** `tools/soak.sh HOURS BOTS OUT [BIN] [PORT]` runs two local worlds
with `deploy/server.args`, residents, bots on a bad network (90 ms, 0.5% loss, 30 drops an hour),
hand-over waves to the second world, a kill -9 crash drill at 33% and a backup-restore drill at
50%, sampling RSS, fds, threads, /status and disk every minute; `tools/soak_report.py OUT` prints
the verdict (RSS slope < 1 MB/h after 25%, tick p99, item scans, panics). The "LotL soak"
workflow runs it on a GitHub runner (up to 5.5 h, Sundays and on demand; aggregates only, never
the VPS).

**Gameplay QA agents (PRR-003, 2026-12-19).** `bots --profile mix|beginner,casual,...` plays
eight player profiles (beginner, casual, experienced, hardcore, gatherer, merchant,
completionist, adversarial) through real client messages, judges each request by the server's
answer and writes `--report PATH` (`PATH.md`, `PATH.json`): requests tried / done / refused with
reasons, deaths by place and enemy, levels per hour, items by tier and rarity, resources,
stations, dungeons, places not reached, and the adversarial checks (exit 1 on a server that
stops answering, gold or items from nowhere, speed beyond walking, or a core path that never
works). Profile bots only connect to 127.x or localhost. `tools/qa-agents.sh OUT [BOTS] [SECONDS]
[PORT] [PROFILE]` starts an isolated server (live switches; `QA_DEFAULT_RULES=1` for the
defaults) on a free port, runs them, then scans items and checks for panics. The kernel half is
`crates/kernel/tests/lifecycle.rs` (reachable stations, bounded progression, the gatherer-crafter
chain, death and recovery, ledger audited every step). Method, profiles and the measured run:
[readiness/qa-agents-2026-12-19.md](readiness/qa-agents-2026-12-19.md).

Performance: `cargo run --release --bin worldd -- bench` (kernel tick cost),
`cargo run --release --bin bots -- --count 500` against a running server (exit 1 on a missed
budget; flags `--count --seconds --hours --host --ramp --threads --visitors --seats --seed --pack`).

## Headless dev client

`lotl-dev --headless --frames 120 --server 127.0.0.1:7777 --user A --pass secret1 --page Enemies
--select 3 --shot out.png [--do knob:xp=300 --do edit:shot.arrow.speed=220 ...]`: signs in (the account
must be in the server's `admins.txt`), sends the `--do` requests once the first state arrives, and
prints what it saw. `lotl-dev --item-viewer out.html` builds the item viewer page and exits.
See [dev-client.md](dev-client.md).

## Headless client

UI gallery: `tools/ui-gallery.sh OUTDIR [WxH]` shoots the standard set of screens and windows (36 shots, about 8 minutes; local server with `deploy/server.args`, account `uiqa`). Use it for UI-007 before/after sets and regression checks. `SERVER=host:port` picks the server, `STRESS=1` adds the readiness stress set and `ONLY=stress` shoots only that (PRR-005): `--fixture gold=N|imax|max` (gold carried and banked), `fullpack`, `fullbank` (420 slots), `offers` (12 Market offers), `longnames` (16-letter names on the HUD, Social lists, character cards and a 48-letter world name), `empty` (no friends, clan, bank or offers). Fixtures are display only and never sent.

The client runs without a window on any OS, plays itself and saves a screenshot. This is how
Claude checks UI and features on Linux. Start a server first (use `--seats 20` for quick shots;
150 can freeze at spawn), then e.g.:

```
lotl --headless --user A --pass secret1 --class 2 --frames 600 --shot out.png --size 2560x1369
```

| Flag | Does |
|---|---|
| `--user`, `--pass` | Account (created if missing) |
| `--class N`, `--world NAME`, `--server host:port` | Character, world, server |
| `--frames N`, `--shot file.png`, `--size WxH`, `--idle` | Run length, screenshot, window size, stand still |
| `--relog` | Once in: switch character, come back in, then quit; each step is timed (`LOTL_TIMING=1` prints, `startup.log` keeps them) |
| `--stop worlds\|characters\|create` | Stop on a front screen |
| `--menu main\|settings\|controls\|shop` | Open the Esc menu page |
| `--tab inventory\|gear\|stats\|social\|clan\|ignored` | Open a side tab |
| `--station gate\|hideout\|shop\|market\|bank\|stalls\|pets\|prestige\|insurance\|forge\|scrap\|bench\|enchant\|alchemy\|dummy` | Walk there and open it (`forge:look`, `shop:look` etc. only walk there; `scrap` opens the forge's Scrap tab, `scrap@K` also picks pack slot K); `market@buy=R` opens the Market's buy screen for the first weapon at rarity R (DR-02: the rarity chips show when the server runs `--market-rarity`); `dummy` types `/dps` and shoots the middle mannequin, `dummy:hover` points the mouse at it |
| `--tip key[,key...]` | Draw the tooltips of those items (`items.json` keys) side by side, as the mouse would show them |
| `--dungeon` | Enter a dungeon (with server `LOTL_KEY`); `--dungeon --fixture portal` stops at the key's portal with its prompt showing |
| `--say "a\|\|b"`, `--chat-open` | Say lines in chat, a second apart; leave the chat line open |
| `--fixture dead,fallen,bag,event,reconnect` | Fakes a death screen, a loot bag underfoot (use `--idle`), the world event banner, or a dropped connection 3 frames before the shot |
| `--fixture scroll`, `scroll+N` | The wheel turns down (40 px a frame) over `--mouse` for the last 40 (N) frames: the bottom of a scrolled window (`--menu controls --mouse 560,300`) |
| `--fixture worlds=N` | The world list holds N worlds (copies of the first; display only, for the list's scroll: `--stop worlds --fixture worlds=20,scroll --mouse 640,300`) |
| `--fixture pass` | Battle Pass with tiers 1-5 claimed on both tracks, tier 6 claimable, premium on (client-side only, for shots) |
| `--tip key@R,...` | Item tooltips; `@R` sets the rarity (0-4) |
| `--trade B`, `--trade-steps "offer:1;wait;accept"`, `--trade-menu B` | Player trade tests |
| `--report "text"`, `--report-send` | Bug report window |
| `--admin-tab players\|bots\|tuning[:page]\|reports\|mutes\|server`, `--admin-do "op:arg:text[:target];..."` | Admin panel (target defaults to the first other player) |
| `--map-zoom`, `--offset-cam`, `--angle`, `--zoom-sweep`, `--busiest` | Camera and perf checks |
| `render.rs` test `turret_looks_draw` | Every Sentry look, eight round an enemy so each faces it from another side; `LOTL_FX_SHOTS=dir` saves turrets.png |
| `--device-shots DIR` | While a device (grenade, trap, turret) is in sight, save every 4th frame as device-NNN.png (at most 60): a thrown object's whole life (BUG-005) |
| `--fx-storm` | Twelve bursts every half second round you (one big one beside you) and a status mark on everyone in sight, drawn only: the effect frame-time line (FX-006) |
| `--keys 2@200;f@300` | Besides tab/space/enter/esc, any letter or digit key: a digit uses or equips that pack slot, `f` acts on the slot under `--mouse` (CD-07 equipped-gear shots) |
| `--frame-shots DIR` | Inside a dungeon, save every 6th frame as frame-NNN.png (at most 80): projectiles such as the Ninja's star (REV-056). The self-playing bot now holds a charged ability about a second and lets go, so it throws |
| `--content DIR` | Content folder |

## Environment variables

| Var | Where | Does |
|---|---|---|
| `LOTL_SERVER` | client build | Server address baked into the client |
| `LOTL_BUILD` | release build | Commit baked into server and client; server accepts only its own build |
| `LOTL_UPDATES`, `LOTL_UPDATE_PUBKEY` | launcher build | Update URL and signing public key |
| `LOTL_LANDING=x,y` | server | Drop players entering the realm at that tile |
| `LOTL_CLOSE_REALM=N` | server | Collapse every open realm N seconds after start |
| `LOTL_KEY=<dungeon id>` | server | Put a key to that dungeon in the pack at login |
| `LOTL_SOUND_WAV=file` | client | Render the mixer's output to a file (no device) |
| `LOTL_SOUND_DUMP=dir` | test | Write placeholder sounds as .wav |
| `LOTL_SOUND_LOG`, `LOTL_MP3_DUMP`, `LOTL_MP3_TRACK` | client/test | Audio debugging |

## Map previews

- `cargo run --release -p lw-draw --example overview -- SEED SIDE out.png`: a realm with regions.
- `cargo run --release -p lw-shared --example abyss_map -- SEED out.ppm`: the Abyss.
- `cargo run --release -p lw-shared --example dens_map -- SEED out.ppm`: every dungeon style.

## Drop rate calculator

`python3 tools/valuation/valuation.py --test` checks the candidate valuation (DR-03), and
`python3 tools/econ-sim/seasonal_dr04.py --test` checks the DR-04 seasonal grid,
`python3 tools/valuation/ut_sources.py --test` and `forge_candidates.py --test` check the CD-02
Untiered source candidates and the CD-03 forge candidates ([continuation-stream-b-2026-12-16.md](continuation-stream-b-2026-12-16.md)).
`python3 tools/valuation/acquisition.py --test` checks the specific-item acquisition times
(DR-08). Its
inputs come from the ignored tests in kernel/tests/valuation.rs, and the audit package builds
it in step 4b. Stream B (SB-01..05): `candidate.py` (the B+C and F1 rules read from progression.rs), `combined.py` (activity mixes, catalysts, supply, group vs solo; uses tools/valuation/measured/dr12_route.csv), each with `--test`; valuation.py and acquisition.py take `--candidate`; kernel/tests/stream_b_candidates.rs tests the three flags. See [tools/valuation/README.md](../tools/valuation/README.md).

`python tools/drop-calc/build.py --test` (or `tools/drop-calc/build.bat`) writes
`tools/drop-calc/drop-calc.html`: the game's loot code and content pack in WebAssembly, one
file that opens from disk. It simulates kills of any enemy or boss by mode, class and loot
boosts and shows what dropped. Rebuild after any content or loot change; `--test` checks it
against a real `World`, kill for kill. Details and limits: [tools/drop-calc/README.md](../tools/drop-calc/README.md).

## Market reports and economy simulation

- `python3 tools/market-report/market_report.py market-stats.tsv [--events market-events.tsv]`
  prints the spread/flipping and shock/dip tables (MKT-007/008); `--test` checks it.
- `python3 tools/econ-sim/econ_sim.py --out report.md [--csv all.csv] [--config c.json]` runs the
  modeled economy simulation (ECON-013); `--test` checks conservation and the scenario logic.
  Results: [economy-simulation-econ013-2026-12-16.md](economy-simulation-econ013-2026-12-16.md).
- `python3 tools/econ-report/econ_report.py --currency currency.tsv [--economy ...] [--hours 24]`
  is the administrative economy report (ECON-014) with alerts; `--test` checks it.
  [README](../tools/econ-report/README.md).

## Offline economy dashboard

`python3 tools/econ-dashboard/build.py [--test]` writes `tools/econ-dashboard/econ-dashboard.html`
from the audit package (ECON-016). `--test` opens it in headless Chromium and checks every tab.
Details: [tools/econ-dashboard/README.md](../tools/econ-dashboard/README.md).

## Economy audit package

`python tools/audit-export/build_package.py` builds `target/audit/LotL_Economy_Audit_Package.zip`:
every item, loot table, dungeon, class, combat formula, price, gold source and sink, event and
store setting exported from the code, with the calculator, icons, source, schemas and a
validation report. `--no-calc` skips the calculator rebuild, `--telemetry FILE` adds real
server figures. Details: `tools/audit-export/README_package.md` and `manual/FINDINGS.md`.

## Art tools

See [client.md](client.md#art-pipeline-tools) for `tools/*.py`. Asset packs are zips in the
project files folder; Austin's own pictures are in `LotL/art-src/`.

## Previews for Austin

Screenshots shown to Austin go in the project files folder (`/mnt/project-files/previews/...`)
and are attached to the reply. Take them at `--size 2560x1369`.

## Combined integration tests

`cargo test --release -p lw-kernel --test integration -- --nocapture` runs the scenes where
several things happen in one tick (boss deaths, drops, bag races, full dungeons, trades on a
slow line, effect stacking, load) and prints the measured tick times. Add a scene there when a
new system can be raced or replayed.

## Persistence and concurrency suite (PERSIST-009)

`tools/persist-suite.sh` runs every persistence scene in one command and exits non-zero if
any part fails: the server's crash, swap, identity, repeated-crash, rollback-guard and store
tests; the kernel's bag, recall, economy, lifecycle, equipment, integration, workshop, pet and
serial tests; then a real-socket run on a fresh temporary data folder. That run is 60 bots
with connection drops for 45 s, then `kill -9`, `--scan-items` (no id twice), a restart on the
same saves, 60 bots back in, and a second scan. `--quick` skips the socket run. The bots share
the machine with the server, so their tick numbers are a smoke check, not a capacity claim.
The release workflow's `run_tests` already runs every test in quick mode's list (`cargo test`),
so quick mode needs no CI job of its own. Run the full suite (with the socket run) before any
release that changes persistence, save fields or the protocol (REV-053).

- Headless `--keys k@f` also holds the key down for frame f (so `space@f` casts the ability).
  `--admin-do "realm;..."` waits until the character has left Pocket Dim and the hideout before
  sending the rest (for example `11:4:` spawns enemy kind 4 beside you).
  `--admin-do "dungeon;..."` waits until the character is inside a dungeon, turns on the live
  layout editor (EDIT-004) and then sends the rest (for example
  `27:0:tile snow entrance 1 -3 3 3;29:0:` paints and saves). Needs `--say /admin` first.
  While the editor is on, the headless character stands still; `--rclicks x,y@f;...` presses
  the right button for one frame and `--clicks-from-edit` counts `--clicks`/`--rclicks`
  frames from when the editor came on (real-mouse editing tests).
- Headless `--shot-on-mark` ends the run 6 frames after a status mark is first drawn on an
  enemy inside the play area, and prints where and which statuses. For example:
  `--class 5 --autofire --keys "space@900;space@920;..." --shot-on-mark`.
- `--shot-on-marks N` waits for an enemy showing at least N statuses at once. `--fixture
  marks+9,16,18` adds those status ids to any enemy that already shows a live mark (drawn only,
  never sent), to check the enemy status icon row with several statuses.
- `--shot-on-mark --fixture nudge` ends the run when two enemy nameplates would overlap and one is moved up.
