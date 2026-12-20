# LotL (Land of the Lost): change log

> **Audit first (Austin, 2026-12-14).** Phase 8 dungeon work is also being done from Austin's
> main Claude chat while the "Rebuild classes and gear" thread is paused. Before touching
> anything when work resumes, read [`docs/main-chat-work-log.md`](docs/main-chat-work-log.md)
> and audit every change it lists (files, content rows, tests, what is unfinished). Keep it and
> this file current with every commit.

**For the current state of the game, read [`docs/README.md`](docs/README.md) first.** That
folder is the maintained reference (architecture, protocol, every system, Austin's rules,
operations, roadmap), audited against the code on 2026-12-12.

This file is the **dated history**: what each round of work changed and why, newest rounds at
the end. Sections 1-10 describe the game as it was on 2026-12-09/10 and are partly superseded
(classes, quick slots, pack size, known issues); later dated sections override earlier ones.
Keep adding a dated section here for each round of work, and update the matching file in
`docs/` in the same commit.

---

## 2026-12-20 (readiness lead): server memory growth fixed (MEM-01/02)

- The 5.5 h GitHub soak failed only on memory (+20 MB/h). Causes: connection send buffers kept the
  ~0.5 MB join burst for life (MEM-01, fe43648) and glibc stopped returning freed blocks after its
  mmap threshold rose (MEM-02, 9c1a55f, `crates/server/src/memory.rs`). With 150 reconnecting bots
  +26.4 -> +0.2 MB/h. Details: docs/readiness/memory-growth-2026-12-20.md. `soak_report.py` also
  prints the slope over the last third (flattening check). New soak dispatched; release still held.

## 2026-12-19 (readiness lead): batch 3 (ops tools, refusal reasons, new player prompts)

- 15 commits merged (report section 4): `server --inspect`, `--item-history`, `--restore-account`
  CLI tools; item events with causes; trades.tsv; timed bans/mutes with reasons (bans.tsv);
  maintenance file; Graveyard off the tick; station/service refusal reasons (new refusal values,
  no bump); portal "Danger N"; "Needs Copper Pickaxe (Workbench)"; UIA-14..16.
- Gate after merge: 759 passed, 0 failed, 66 ignored. Not deployed. Interim readiness assessment
  and the human playtest checklist are in the report (sections 10-11).

## 2026-12-19 (readiness lead): distribution basics (DIST-03/04/05)

- `.cargo/config.toml` links the MSVC C runtime statically (no VCRUNTIME140.dll needed on a clean
  Windows); `rust-toolchain.toml` pins 1.97.0 for the game and launcher; release builds use
  `--locked` and fail if an exe imports VCRUNTIME140.dll; new "LotL windows check" workflow builds
  both exes on Windows without publishing. The sign-in screen shows "Build <commit>" (or "dev
  build") in the bottom-right corner (`front::build_label`, test `the_build_label_is_short`).
  Kept debug symbols (DIST-05 part 2) need a private place to store them: open.

## 2026-12-19 (readiness lead): batch 2 (server wave 2, QA player profiles, UI audit)

- 20 commits merged to main; table in docs/readiness/production-readiness-report.md section 4.
  Server: account lease fences a paused world (SEC-03, takeover now waits 60 s), tick file work
  on disk threads, dormancy lists bounded, catch-up step uses `world::walk`, users.tsv race,
  `deploy/backup.sh` consistent backup with scan (crontab on the next release; the old root
  `/etc/cron.d/lotl-backup` tar stays until someone removes it), save build no longer quadratic.
- QA: `bots --profile` (8 profiles) + `tools/qa-agents.sh` + kernel `lifecycle.rs`; findings
  QA-01..07 in docs/readiness/qa-agents-2026-12-19.md.
- UI: stress fixtures and 14 fixes from a 444-shot audit (docs/ui/readiness-audit-2026-12-19.md).
  UI changes need the UI OK before release (PROC-015).
- Soak: tools/soak.sh, tools/soak_report.py, "LotL soak" workflow.
- Gate after merge: 742 passed, 0 failed, 66 ignored. Not deployed.

## 2026-12-19 (readiness lead): batch 1 of the readiness phase (SEC, OPS, NPE, DIST-02, GPL)

- 26 commits from three role agents, merged to main; full list with tests in
  docs/readiness/production-readiness-report.md section 4. No protocol bump, no number changed.
- Server: starter key/start gold once per account (`kit=1`), import name clash never loses a
  character, panic = crash.log + abort (systemd restarts), connection/sign-in/creation limits,
  admin requests authorised before work, fresh admins.txt names nobody, readable admin.log.
- Client: Softcore death screen, gear-destroyed death texts, first launch on Create account,
  server name rule, Controls page, crash.log, five tooltip fixes (Ballad reads `--inspired-dmg`
  from bit 2 of the second crafting byte).
- Content: telegraphs for split orbs, hard CC and the 16 bosses outside dungeons; delayed
  `scorch-mark` device (row 108). Overgrown Crypt bot clear rate 99% -> 92% (D-PRR-10).
- Gate after merge: 724 passed, 0 failed, 64 ignored. Not deployed (live stays 59817a6); needs
  the reviewer.

## 2026-12-19 (readiness lead): pre-alpha production readiness phase starts (PRR-001..012)

- Austin 18:08 UTC: autonomous production readiness and polish phase (word for word in
  docs/readiness/directive-2026-12-19.md, register PRR rows). Baseline, backlog and decision
  queue: docs/readiness/production-readiness-report.md. Baseline: main 6789171, live 59817a6
  (protocol 146), local `ci_tests.py --full` 702 passed, 0 failed, 107 ignored.
- Three static audits added under docs/readiness/ (server security SEC-01..13, gameplay
  consistency GPL-01..18, new player / ops / distribution NPE, OPS, DIST). The owner admin
  account name is no longer printed in docs/operations.md and docs/social-and-admin.md (the repo
  is public; OPS-01).

## 2026-12-19 (gameplay thread): reward chest clicks and a 420-slot bank (BUG-010, BANK-001, protocol 145)

- Austin 00:33 UTC: clicking an item or Take all in the hideout reward chest did nothing. Root
  cause: server game.rs `act()` took journey ops only up to `OP_PASS_BUY` (6), so MON-007's
  `OP_CHEST_TAKE` (7) was dropped before the kernel. The range now ends at `journey::OP_LAST`.
  Server test `reward_chest_take_goes_through_the_action_path` drives `act()` (one slot, then all).
- Austin 00:34 UTC: max bank size 420 (was 160); existing banks keep their size. `town::VAULT_MAX`
  420 (the last upgrade adds 4), bank slots are u16 in the kernel commands, `S_TRADE` sends bank
  counts as u16, and bank requests carry slot high bytes in `TradeReq.price` (`TradeReq::bank`);
  `town::BANK_FREE` replaces the 255 "first free slot" sentinel. No save change. Server test
  `the_bank_grows_to_420_and_its_high_slots_work`; the abuse tests now try slots past 255.
- Headless checks against a local server: `--station rewards:take` empties the chest into the pack; the bank window reads 6 / 420. Not yet tried by a human.


## 2026-12-19 (economy thread): cheaper tiered Common-to-Rare forge steps (ECON-BASE-18)

- Austin's card 08:41 UTC: "Cut Common to Rare materials only". `--forge-low-steps` (off,
  protocol 146): tiered steps to Uncommon and Rare take `FORGE_LOW_STEP_PCT` of their ingots and
  essence (`EconConfig::forge_amounts`, used by the forge, recipes and scrap); the client learns
  it from bit 1 of the second crafting byte. Uncommon-to-Rare now ~0.9-1.07x what it adds from
  T3 up (was 5-13x).
- Found while checking chains: with the live scrap candidate, scrapping tiered Common-Rare paid
  1-11x the day-zero guide. Under the flag the workbench share of scrap scales the same way; 0
  paying loops with both flags (docs/forge-categories-2026-12-19.md).
- Tests: kernel ut_forge_categories (6, two new), stream_b_candidates; day_zero_chains with both
  flags. LIVE: the reviewer switched on both flags (REV-109/110, build 59817a6, protocol 146,
  verified 09:05 UTC).

## 2026-12-19 (economy thread): Untiered forging by acquisition category (ECON-BASE-17, D-BASE-3)

- Austin answered D-BASE-3 at 00:16 UTC (word for word in docs/forge-categories-2026-12-19.md).
  Built his candidate behind `--ut-forge-categories` (off, needs `--forge-f1`): items.json gives
  all 174 Untiered rows a `"ut_category"` (SB-01), `progression::UT_FORGE_BY_CATEGORY` sets the
  Legendary/Divine catalysts (0/0, 0/1, 0/1, 1/1, 1/3, 3/10) and the tier whose ingots and essence
  every step takes (T5, T8, T9, T10, T10, T10); scrap follows. Protocol 144: `S_WORKSHOP` ends
  with a second crafting byte so the client shows the same costs.
- tools/valuation/forge_ut.py prices every step of every Untiered and tier. Candidate
  Rare-to-Divine premium medians 0.83-1.09 (today up to 87x); Desirable's single catalyst stays
  at 1.76x. Catalyst acquisition (25-65 endgame hours each) does not support a lower guide; 29M
  kept. Tiered forging pays at no step at day-zero prices: three options for Austin, not built.
- Convergence and Hollow Prison measured over 3,000 clears each: long-run 14.5M and 10.0M an
  hour, typical 4.9M and 4.1M, an Untiered piece every 20 h and 10 h.
- day_zero_loot takes `LOTL_ONLY` (dungeon ids) and day_zero_chains takes `LOTL_EXTRA`.
- Tests: kernel ut_forge_categories (4 new), stream_b_candidates, divine_catalyst, item_rows,
  equipment; shared lib; client workshop message. Waiting on the reviewer; nothing switched on.
- REV-108 accepted it as an off candidate. Austin chose "Switch on as built" (card, 2026-12-19
  08:40 UTC); the reviewer adds `--ut-forge-categories` to deploy/server.args for the next private
  release. The tiered-forging option (Common-Rare materials) still waits on him.

## 2026-12-19 (UI thread): rounded window shadows (UX-152)

- Austin saw a square border past Settings' rounded corners: the new drop shadow was drawn as
  square strips. It now follows the rounded frame (`ui::drop_shadow_r`), for every window and
  tooltip. Client only.

## 2026-12-18 (economy thread): release gate fixes for the stat-elixir rows (ECON-BASE-15)

- The 8b67c08 release gate failed 3 tests on the new elixir rows; nothing went live.
  stream_b_candidates `candidate_rows_roll_only_with_the_flag` now counts only the Untiered
  home rows (elixirs roll either way); encounters `slice_dungeons_drop_their_own_tables` accepts
  stat elixirs as a row kind (check kept); `report::check` does not count the boss's stat
  elixirs as "its own loot table" (equipment or plans), so docs/content-status.md is unchanged
  and the Wolf Den is still honestly listed as lacking one. encounters (33) and
  stream_b_candidates (8) pass.

## 2026-12-18 (economy thread): exceptional equipment revalued under 1.2B (ECON-BASE-16)

- Austin 23:29 UTC (word for word in docs/exceptional-valuation-2026-12-18.md): nothing over
  ~1.2B by default; new UT bands. `baseline.py ut_categories` maps his SB-01 Untiered time
  categories onto the bands (Divine), placed by acquisition hours and classes; ladder
  30/38/50/70/100%. `--sb01` (default beside `--sb05`).
- `content/economy/baseline-prices.tsv` regenerated (also the 19 key prices that move with the
  ECON-BASE-15 elixir rows): top 1.1B (Realitybreaker Divine), 0 codes over 1.2B (was 79);
  top plan 62M. Chains: 0 paying loops. Hours: typical unchanged; Convergence mean 137M -> 29M,
  Hollow Prison 125M -> 16M. Package regenerated.
- Open D-BASE-3 (Austin): Untiered Legendary/Divine forging at 3/10 catalysts (29M each) costs
  more than it adds for all but the top items; recommended catalysts by category.

## 2026-12-18 (economy thread): stat elixirs on every dungeon boss (ECON-BASE-15)

- content/world.json: each of 30 dungeons (ordinary and event; not the Abyss) gets two stat
  elixir rows on its boss (stats rotated), 100/120/140/160/180 per 1000 per looter at danger
  1-5/6-9/10-14/15-19/20. Table and hours in docs/economy-baseline-2026-12-18.md section 8.
- Measured with the units harness: low dungeons 0.74-1.09x the realm hour (were 0.59-0.69x).
  Tests: drop-calc exact_match_dungeons (4), loot_sources, retired_never_drop, baseline_prices.
- Stat elixir supply in low dungeons is new (about 0.7 an hour for a looter); per-class caps
  still bound stats.

## 2026-12-18 (economy thread): day-zero prices switched on as the default (ECON-BASE-03)

- Austin approved switching the new prices and fewer drops on, 23:18 UTC ("OK.", reviewer
  thread).
- `pricing::SHIPPED_BASELINE` embeds `content/economy/baseline-prices.tsv`; the table is read
  lazily (`pricing::baseline`), so it is on in every build. The server loads its content
  folder's copy first when present (no flag needed; `--baseline-prices` accepted, no effect)
  and resets saved guides once per table (stamp `data/baseline-prices.applied`; smoke run: 3,107
  codes, stamp written). `initial_guide`: items.json `guide` > table > stock worth.
- Client: item viewer and the Market's nothing-traded-yet price use `pricing::initial_guide`.
- Tests: baseline_prices.rs rewritten for the shipped table; pricing_layers (table is the
  shipped guide) and econ_watch outlier test (price floor 2M so the mule-ring signal still
  fires at the new low T2 guide) updated; pricing::, market_rarity, economic_integrity,
  item_lifecycle, currency_accounting, loot_sources, kernel, econ_progression pass. No
  protocol change. `--fewer-drops` is set in deploy/server.args by the reviewer.

## 2026-12-18 (economy thread): D-BASE-2 answered (low-danger dungeons), discrepancy noted

- Austin 23:16 UTC (word for word in docs/day-zero-economy-directive-2026-12-18.md, register
  ECON-BASE-14): no loot change; low dungeons' value is meant to come from per-boss stat potions,
  better potions at higher danger and the Untiered tables.
- Checked: dungeon hours count stat elixirs at 40K, but no dungeon table has elixir rows; they
  come only from the general kill roll at monster tier 6+ with a random stat. The eight
  dungeons below tier 6 drop none; there is no better-potion tier. Reported to the reviewer;
  per-boss rows would be a content change for Austin. No code change.

## 2026-12-18 (economy thread): D-BASE-1 answered (launch gold)

- Austin 23:15 UTC (word for word in docs/day-zero-economy-directive-2026-12-18.md, register
  ECON-BASE-13): no new early gold source; gold much harder to get than items, mainly from
  higher-danger content, end-game group bosses, harvesting and existing rewards, tuned after
  verification; tiered items cheap until T9-T10/UT/Legendary/Divine. No code change: the
  baseline already has that shape and the faucets stay as they are. D-BASE-2 still open.

## 2026-12-18 (economy thread): REV-103 fix 3, the drop calculator matches the deployed game

- Root cause of the 5/5 `exact_match` failures (REV-102 item 6, also on live builds): since
  UX-139 (family eggs) found and event-boss eggs carry a family in their variant bits
  (`item::egg_item_of`); the calculator still made bare eggs. It now draws the family exactly as
  `World::roll_loot` and `pets_on_kill` do.
- The calculator also lagged the deployed flags: it now mirrors rarity B's boss table, boss
  redistribution, Formula D eggs, kill ore, no kill pouches under dungeon coins and Untiered
  homes, and found eggs thinned under `--fewer-drops`. `Sim::with_args` sets them from the same
  `EconConfig::from_args` the server uses; the page's "As deployed" box (default on) applies
  `deploy/server.args` as built, and a "fewer ordinary drops" box adds the candidate.
- Tests (tools/drop-calc/sim): 12/12 pass, including new `exact_match_realm_deployed` and
  `exact_match_dungeons_deployed` (deployed flags, with and without `--fewer-drops`, kill for
  kill against a real World). Page built and opened headless: runs with and without the box,
  no console errors. The page itself is not committed (build.py).

## 2026-12-18 (economy thread): REV-103 fix 2, the workbench charges what it makes

- Live bug (REV-102): asked for a T9 or T10 ability, the workbench charged the T9/T10 recipe
  and made the T8 ability (abilities stop at T8). `OP_CRAFT` in `kernel/src/stations.rs` now
  charges the tier of the piece it makes (`it.tier.min(b)`); weapons and armour are unchanged.
- Test `bench_charges_the_tier_it_makes` (econ_progression.rs): a max-tier bench asked for a
  T10 ability makes the T8 one and takes exactly the T8 cost; it fails without the fix.
  `day_zero_chains` `bench_overtier` rows now cost T8 and its world cross-check passes.
- No protocol or save change; server-side only.

## 2026-12-18 (economy thread): REV-103 fix 1, weapon variants are not retired

- The eight rifle/pistol designs REV-102 reported as retired drops are weapon variants
  (`item::WEAPON_VARIANTS`, Soldier and Gunslinger wear them, 1 weapon drop in 8 where the tier
  has one). Their drops are correct; no loot change.
- Real defect found: `town::catalogue` (the Market's Buy search) left variants out, so they
  could be offered for sale but never bought. It now lists each variant right after its gun
  (test `the_catalogue_is_all_tradeable_and_the_shop_sells_real_things`). No protocol change:
  the client builds the same list from shared code.
- Baseline: `day_zero_catalogue` writes a `base` column; `baseline.py` prices a variant as its
  standard gun at each rarity. `content/economy/baseline-prices.tsv` regenerated (3,107 codes,
  101 other rows refit by 6% or less); package files in
  decision-package/day-zero-2026-12-18 regenerated; hours, 0 paying loops and the sim unchanged
  within noise.

## 2026-12-18 (economy thread): REV-102 fixes to the day-zero configuration

- Dungeon trash is no longer cut (`FEWER_DROPS_DUNGEON_PCT` all 100); dungeon hours use a
  measured mixed four (dung007_clears.csv + 5 min between runs): D10-20 0.78-1.91x the realm,
  D1-9 mostly 0.6-0.8x (D-BASE-2, a loot decision).
- Realm D7/D9-D12 inflation: eight rifle/pistol designs missing from the catalogue were priced
  at today's guides (corrected by REV-103 fix 1 above: they are weapon variants, not retired).
- Catalogue now also lists tradeable items outside `town::catalogue` (potions, tinctures);
  Potion of Recall 10K; event/Abyss keys priced from the nearest measured dungeon; reserved key
  ids 33-63 keep today's guide. Untiered plain pieces 40-99% of Rare (forge steps are cheap).
- Austin's session aggregates read; mint/burn_restored explained (doc section 1).
- Not done here: client display of the table (plan: table becomes the default at activation),
  bench overcharge fix, drop-calc material-code fix (exact_match fails on main too).

## 2026-12-18 (economy thread): day-zero configuration built for review (ECON-BASE-03..12)

Austin answered the loot-volume card "both" (22:17-22:18 UTC, word for word appended to
docs/day-zero-economy-directive-2026-12-18.md): cut ordinary equipment where needed and price
every item and rarity individually, much cheaper. Built, all OFF (results and numbers:
docs/economy-baseline-2026-12-18.md; register ECON-BASE-01..12):
- `--fewer-drops` (`EconConfig::fewer_drops`, in `FLAGS`): `progression::FEWER_DROPS_OPEN_PCT`
  (60% kept at D1 to 15% from D15) and `FEWER_DROPS_DUNGEON_PCT` (50% from D10) on ordinary
  kills' pieces (`roll_loot`, rarity-table path only) and found eggs (`pets.rs`,
  `pet::EggConfig::kill_egg_thinned`, formula D only); `thin_top` keeps Legendary/Divine per
  kill exactly. Bosses, elites, tables, Abyss stages, finale, rewards untouched. drop-calc
  `Sim::fewer` mirrors it. With keep 100 every roll is bit-identical to today.
- `--baseline-prices` (server flag, forwarded to children, allowed in server.args): loads
  `content/economy/baseline-prices.tsv` (generated by tools/valuation/baseline.py) into
  `pricing::set_baseline_prices`; `initial_guide` reads it first. The first start under a new
  table resets saved guides it prices (`World::reset_guides_to_baseline`, stamp
  `data/baseline-prices.applied`). Shop, insurance, stock worth, listings untouched.
- Tools: kernel tests day_zero_loot.rs (LOTL_EXTRA adds flags; catalogue now writes the Market
  code), day_zero_chains.rs; tools/valuation/baseline.py, chains.py; tools/econ-sim/day_zero_sim.py.
  Package: /mnt/project-files/decision-package/day-zero-2026-12-18/.
- Tests: fewer_drops (3), baseline_prices (1), lw-shared unit (121), lw-server bins (53) pass.
  No protocol bump (server-side rolls and guides only; reviewer to confirm).
- Open: session telemetry (VPS unreachable from runners x3), D-BASE-1 launch gold (free faucets
  pay ~10-20% of guide prices on day 1), 81 registry rows kept at today's guide, bench overcharge
  bug (OP_CRAFT T9/T10 ability request gives T8), dashboard/calculator columns.
- Rollback: drop the two flags from server.args (guides drift back to today's defaults at 1/50 a
  drift; a reset back would need a stamp-less table of today's values).
## 2026-12-18 (gameplay thread): finite gathering nodes (GATH-011, protocol 143)

Austin 21:01 UTC: use the progress bar to show how much a node has before it is depleted; as it
progresses, miners get an ore per successful harvest; walking away freezes the progress, which
persists for whoever returns, so no node is infinite.

- shared `gather.rs`: `capacity` (ORE_YIELD 5-25 / FISH_YIELD 1-3 rolled from `node_hash(realm
  seed, tile)`, times the `--gather-candidate` percent, at least 1), `piece_ticks` (the old whole
  working's time over the average node, at least `PIECE_MIN_SECS`), `View.left/cap`.
  `RESPAWN_SECS` and per-player spent nodes are gone.
- kernel `gather.rs`: `World::nodes_taken` (realm seed, x, y) -> pieces taken, shared by all;
  a working goes piece by piece (mode and Prospector yield rolled per piece, one piece off the
  node each) until the node is empty (`DONE`), the player walks off (`MOVED_AWAY`, node keeps
  what is left), the pack is full or someone else empties it (`SPENT`). Rebuilt realms' entries
  are dropped each minute. `nodes_text` / `restore_nodes` for the save.
- server: `nodes.tsv` in the world's data folder, loaded at start, saved every 20 s when
  `nodes_rev` moved (bounded by the standing realms' nodes).
- client: bar over the node fills as it is mined with "N left"; "Depleted" and faded when empty;
  floats "+1 Copper Ore" per piece. Headless `--station vein` / `vein:walk`.
- Tests updated for the new rules (gathering, fishing, econ_progression's candidate test and
  `route` model, eq_common, equipment_utility speed check). Rendered: headless shots of a vein
  being mined ("22 left") and a depleted vein.
- Supply (measure_gathering, one miner, live candidate): ore an hour unchanged (copper 481/h
  advanced, riftstone 253/h); a realm now holds a bounded amount for its life, about 1,600
  copper, 1,580 iron, 2,180 silver, 2,540 gold, 2,600 cobalt, 1,860 crimsonite, 790 riftstone,
  1,470 coal and 1,600 fish (veins per realm x average capacity). Sent to the economy thread.
- Limits: others see a node emptied by someone else as whole until they press F on it.

## 2026-12-18 (UI thread): UI-007 batch 3 (window fade-in, Reduce motion, rarity word)

- Windows fade in over 160 ms when they open (content only; clicks work at once). New
  Settings > Accessibility > Reduce motion (lotl.cfg `reduce_motion`) turns it off. Forge and
  Enchant card sub line names the rarity again (REV-100). Resolution spot check at 1280x720,
  1920x1080, 3840x2160 (previews/ui-art-direction-3/). Client only.

## 2026-12-18 (UI thread): UI-007 batch 2 (item cards, padlocks, headings, depth)

- Reviewer REV-098 asked for stronger depth at 1x and a Forge well that fits its content.
  Station item panes (Forge, Enchanting, Workbench) now show the item's tooltip lines and the
  job's note in a well sized to them. Padlocks (`ui::lock_icon`) replace repeated "Locked"
  words (Battle Pass) and the bank's text bar. `ui::section_head` for Pets sections; Pets
  wells recessed with a faded-egg empty state. Esc menu Resume is primary. Frame art redone
  for more contrast. Client only.

## 2026-12-18 (freeze thread, round 2): no hitches when things appear (PERF-002)

- Austin 20:56 UTC playtest: spikes when many entities appear (bots arriving, dungeon entry,
  enemy groups), new in the last 2-3 days; a freeze the first time the incubator opens.
- Cause: art not yet built by the side builders was built on the draw thread, in the frame
  (one 408-550 ms frame on dungeon entry; 61-268 ms when 100 bots arrive); drawing also waited
  on a set a builder held. DUNG-007 minibosses and boss adds were missing from rosters built ahead.
- Fix: `Atlas::set_defer` (client on): `frames_drawn` never builds or waits, lists the skin
  (`take_missed`, re-sent to builders in `Art::end_frame`), builds on the spot only after
  `WAIT_FRAMES` (120). `want_dungeon` adds loot-row minibosses and phase adds. `LOTL_DEFER=0` off.
- Incubator: pet art (~20 ms a kind) read on a "pet art" side thread as soon as a pet is known
  (`PetArt::want`, `pets::warm`); idle sheet read once.
- After: 100 bots 33-41 ms worst, 0 over 50; realm with preload off 23-26 ms worst.
  Test `deferred_drawing_asks_instead_of_building`. No protocol, save or server change.
  Details: docs/performance-low-end-2026-12-18.md (PERF-002).

## 2026-12-18 (UI thread): UI-007 art direction, batch 1 (surfaces, primary action, Market cards)

- Austin's art-direction directive (21:05 UTC) is in docs/ui/ART-DIRECTION-2026-12-18.md and
  register UI-007. First systemic finding of the baseline gallery: every surface (window, slot,
  button, tab, tooltip) was the same flat slate, so nothing read as raised, sunk or pressable.
- New frame art from `tools/make_ui_skin.py`: recessed slots, raised windows and buttons,
  flat disabled, a primary button pair. `ui::drop_shadow` under windows and tooltips.
  `ui::button_primary` / `button_why_primary` for each window's main action. Unchosen tabs sit
  flat. Market: empty slots are wells, offers are raised cards with a state stripe.
- `tools/ui-gallery.sh` shoots the standard screen set. No wire, save or gameplay change.

## 2026-12-18 (UI thread, round 3): auras, key icons, station spacing (UX-140..142)

- Austin: a huge circle followed a player bot and hid shots and enemies. Auras riding on a
  player (FOLLOW devices with no body) now draw a 1.6-tile see-through emblem at the feet
  (`render::AURA_TILES`); upright rider art only shrinks; the pulse disc and ring are gone.
  What the aura reaches and does is unchanged (draw only).
- Keys show their dungeon's tier by danger: copper 1-6, silver 7-12, gold 13-16, glowing gold
  17+ (`assets.rs`; new atlas cell `Key/3` built by `tools/make_key_glow.py`). The Abyss,
  overgrown and event dungeons have no keys already (`DungeonDef::keyed`).
- Station row buttons sit 12 px in from the row edge (`workshop::ROW_IN`), every station.
- No wire or save change. Shots: project files previews/ui-playtest-1218c/. Not deployed.

## 2026-12-18 (economy thread): day-zero economy baseline started (ECON-BASE)

Austin 20:56 and 20:58 UTC (word for word in
[docs/day-zero-economy-directive-2026-12-18.md](docs/day-zero-economy-directive-2026-12-18.md)):
his first realm + Abyss run listed 12 ordinary pieces at 129.45M of guide value; rebuild the
whole default economy from day zero. This first commit only adds the telemetry tool:

- `tools/session-report.sh` + `.github/workflows/lotl-session-report.yml` (dispatch with
  `since`/`until`): read-only, aggregates only, follows the staff accounts in admins.txt through
  items.log (gear made in their bags, picked up, listed) and prints economy.tsv by mode per
  10 minutes, currency.tsv mints/burns and staff Market fills as totals. No names, ids or rows
  (public repo). Shares the ops report's concurrency group.

## 2026-12-18 (gameplay thread): hideout reward chest (MON-007, protocol 142)

Austin 14:34 UTC: rewards from the battle pass, missions, the daily calendar and so on should
not be thrown into the pack or bank; gold may still go to the bank, items go to a new reward
chest beside the bank chest (recolour it gold or pick another sprite).

- shared `journey.rs`: `Journey.chest` (24 `ChestSlot { item, count }`), `chest_add`,
  `chest_room`, `chest_compact`, `REWARD_CHEST_SPOT` (23,13) and `REWARD_CHEST_REACH` 0.9 tiles,
  `at_reward_chest`; wire encode/decode append the chest; the save gets a fifth `;` part
  (`item_hex:count` joined by `/`), and saves without it load with an empty chest. `town`:
  `REFUSE_CHEST_FULL` (13).
- kernel `journeys.rs`: `give_reward` puts materials and the item (key for your level resolved
  at claim) into the chest, all or nothing, and pays gold to the bank, experience and points at
  once; it no longer writes the pack or the vault. `chest_take` makes the items when taken out
  (materials via `give_stock` + `ledger.minted`, bank-stackables onto pack stacks, one item a free
  pack slot, eggs counted as `Src::Journey` then). Op `OP_CHEST_TAKE` (7): slot or 255 for all,
  only within reach of the chest; nothing moved with a full pack = `REFUSE_PACK_FULL`. Claims
  that don't fit are refused with `REFUSE_CHEST_FULL` and stay open.
- client `missions.rs`: the chest drawn with the bank chest's art tinted gold, label "Rewards"
  (gold while something waits), Space prompt, a 6x4 window (icons and counts, hover name, click
  to take, Take all, refusal note), Claim buttons greyed with why when the chest is full;
  headless `--station rewards` (opens it) and `rewards:look`.
- Tests: kernel journey `reward_items_wait_in_the_hideout_chest` (gold to bank, nothing to pack or
  bank, stacking, reach, take one / all, full pack, full chest for calendar and pass, ledger and
  pet audits); egg_sources counts eggs waiting in the chest; shared `the_reward_chest_stands_apart`
  and the save round trip with a chest and an old save. Rendered: headless shots of the chest
  beside the bank and of the window with an egg and 30 essence.
- Not done / limits: not yet tried by a human; the take-out click is covered by the kernel test,
  not a rendered click. Rewards already delivered to packs and banks before this stay where they
  are. Residents are unaffected (they claim no journeys).

## 2026-12-18 (freeze thread): smoother on low-end hardware, lighter idle tick (PERF-001)

- Austin 2026-12-18 14:35 UTC: nothing should add client/server lag; smooth on all hardware,
  low-end included. Profiled first; every change keeps output identical (tests below).
- Client (crates/draw/src/gfx.rs): ground pass resolves the four corner textures once per tile
  (`Ground::quad`/`mixed_quad`, no `%` per pixel); wall pass 1 steps in 16.16 fixed point like
  the ground; `floor_i32` replaces libm `floorf`. 1080p on 2 cores p50 22 to 13.4 ms, 1 core
  32.7 to 16.2 ms. Headless prints `frame time:` percentiles (crates/client/src/main.rs).
- Server: `Dormancy::parked` (kernel, read-only); `Tracker::build` skips asleep monsters
  already written off; `lair_alive` worked out only on portals ticks (`frame::portals_due`,
  shared with net.rs). Idle world (1 core): work p50 5.7 to 2.3 ms, frame phase 4.1 to 0.88 ms.
- Tests: `quad_matches_mixed`, `floor_i32_matches_floor` (lw-draw), `partial_frames_send_the_same`
  now compares portals messages too; release gate `tools/ci_tests.py` (see the commit).
- No protocol, save or config change. Left open: 50-60 ms frames on 2 cores when a new monster's
  art is first built; ~1.1 GB client RSS. Details: docs/performance-low-end-2026-12-18.md.

## 2026-12-18 (UI thread, round 2b): family eggs (UX-139)

- Austin: each egg's picture hints at what it hatches (family eggs, his pick). An egg has a
  family: dinosaur, cat, animal, or mystery (any). Pack/bank items keep it in the variant bits
  (`item::egg_item_of`, `item::egg_family`; 0 = mystery, so every older egg is a mystery egg);
  basket and incubator eggs keep it as their picture (`pet::Egg::family`, `pet::EGG_LOOKS`
  rows re-picked per family). `pet::hatch` picks from the egg's family. Monster and dungeon
  drops roll a family (a quarter mystery); Pet Sitter, Market and reward eggs are mystery eggs.
  Selling a family egg on the Market makes it a mystery egg (the Market trades eggs by rarity).
  Eggs already in baskets whose picture is not in the new rows count as mystery eggs.
- No wire change; save format unchanged (eggs keep their code and picture byte).
- Tests: lw-shared 120 pass (new family test); kernel pet suites pass.

## 2026-12-18 (UI thread, round 2): Austin's second playtest notes (UX-133..138, protocol 141)

- Rotation shake (UX-133): the outline smoothing shipped in UX-132 tested only three points down
  each column; short runs through a turned pillar's corners were missed and notches flickered
  every frame. Now an exact tile-grid walk. Pillar shape steady in 0.2 degree steps.
- Eggs keep one picture per rarity in the incubator too (UX-134, draw only); pets in the pets
  grid are still unless hovered or chosen (UX-135).
- Station tabs (Plans, Smelt, Scrap, Tools, Brew, Cook) and Rewards Missions fill their windows
  (UX-136, `workshop::row_pitch`; Plans rows a page follow the room).
- Stats tab showed fixed "Permadeath" text (UX-137). A real conversion was tested end to end
  locally: save `soft=2`, Stats and character select both Softcore.
- Net meter (UX-138): a 2 KB+ lair bitmap went to every client every second; protocol 141
  sends it only when it changes (idle lobby about 4 to 1.2 KB/s); the meter averages 2 s.
- Tests: lw-protocol/lw-draw pass; lw-client 45 pass (the music mixer timing test failed once
  under CPU load from parallel renders, passes alone); lw-server 53 pass.
- Shots: project files `previews/ui-playtest-1218b/`. Not deployed (UI OK needed).

## 2026-12-18 (dungeon thread): bigger boss halls, gated until objectives are done (DUNG-015, protocol 140)

- Austin's 2026-12-18 playtest list, dungeon item only: boss rooms too small to dodge (the
  Frozen Hearth sat inside Rimefather's 13-tile boss room) and the boss could attack before its
  objectives made it damageable. Root cause: Rimefather's Hall used the old cave carver (boss
  chamber radius 6, homes, and so objectives, up against the boss), and every style's hall
  opened straight onto the way in, so a sealed boss fought anyone who walked up.
- Generated maps 52 square (`DEN_SIDE`, `DEN_AT` 6). Each style is drawn in its old plan and
  laid by `dens::tf`: hall scaled 4/3 about its centre (pillars keep size), way in moved down
  unchanged, rock rows 26-31 between them with one 5-wide doorway; row 29 is the hall's gate
  (`Pocket::gates[0]`). New `dens::cave` for Rimefather's Hall. Convergence keeps its old hall
  (`keep-classic`, style 8) because its difficulty stays (DUNG-002): the bigger hall took bot
  clears 3% -> 33%; classic 8%.
- Kernel: `open_pocket` shuts the gate when the dungeon has an objective (`set_hall`), puts
  objectives and minibosses only before it (`before_gate`); `halls_step` opens it once the boss
  is unsealed. Boss room `BOSS_HALL_HALF` 23 (Abyss keeps 16.5 via `room_half`). `S_PORTALS`
  carries the shut halls (byte count + bitmap, before the lairs); the client applies its slot.
- Tests: `dens::every_style_is_sound` rewritten (9 styles x 60 seeds; gate the only way in);
  new `encounters::boss_halls_stay_gated_until_their_objectives_are_set_right` (29 dungeons).
  Re-pinned `LIVE_HASH` and terrain prints (dungeon slots only; realm/Pocket Dim grids print the
  same). Warren and stronghold had homes that could be cut off (now always joined). Bot
  benchmark before/after in the register row (clears up or level everywhere, medians +0-16 s).
  Full workspace on the merge with main (protocol 140, after the Hex/ore/UI batches): 678 passed,
  1 failed (`LIVE_HASH`, retaken for the combined change: 0x2663_6350_c7e6_b81e), 68 ignored;
  econ_progression rerun 13 passed.
- Not done: no gate art (plain rock), not seen in a real client, way in not enlarged
  (DUNG-014), live layouts saved on 40-tile maps will fall back to plain maps. Not released.

## 2026-12-18 (UI thread): playtest UI polish (UI-006, UX-120..132, protocol 139)

- From Austin's 2026-12-18 playtest list, client UI items only: egg icons as in the inventory;
  character select shows a 4-slot gear row with full tooltips (protocol 139 roster gear block);
  previews fitted and centred (`ui::portrait`); square hover fills and blue underlines removed
  (login tabs, side/Social tabs, rarity chips, key binds); client starts maximized unless
  `--size`; the "Entering world" text now sits inside the pressed button; "Item no." gone from
  tooltips; Hideout dummies drawn 25% smaller (hit radius unchanged); shop/bank/menu scrollbars
  draggable (`ui::scroll_bar`); bank withdraw All / X (K/M suffixes); one icon per ring type
  (`tools/import_ring_icons.py`, craftpix jewellery set); station windows: description well
  stretches down, smaller centred requirement grid whose columns fit their counts, footer at the
  bottom.
- Camera rotation jitter (UX-132): wall face texture anchored to the subpixel foot line and wall
  outlines anti-aliased while turned. Reduced, not removed: 1 px edge steps remain. Dungeon A/B
  frame time within noise.
- Tests: lw-protocol/lw-client/lw-draw pass (roster round trip, `x_amounts`); Win32 cfg check.
  Shots at 2560x1369: project files `previews/ui-playtest-1218/`. Not deployed (UI OK needed).

## 2026-12-18 (gameplay thread): Mage Hex, no kill ore, egg take-out, multi-scrap, bag notice (protocol 138)

From Austin's 11:46 UTC playtest list (this thread took only these items; UI and dungeon items
went to other threads).

- **CLASS-008 Mage Hex** (replaces Stasis). `shared/class.rs` `HEX_*`: a Mage's weapon hit adds
  7 Hex to the enemy (max 100), held 4 s then -25/s (`hex_now`, lazy: `Monster::hex`/`hex_at`,
  no per-tick work). `Ability::hex` volleys (flag `V_HEX`, kernel only) detonate: each spark's
  damage x(1 + 3 x Hex/100) (`hex_burst_dmg`); every spark landing in the same tick counts the
  same Hex (`World::hex_spent`); after the tick's bullets `hex_flush` spends it and gives Curse
  4 s at 50+ and Petrified 2 s at 100 (bosses immune to Petrify; Petrify now shares the
  Stasis/Time Lock/Banish resistance window). Standard orb "Detonate"; styles Unravel (Exposed),
  Slow Time (Temporal Slow), Hex Nova (24 sparks). Marks (protocol 138): a monster's mark u32
  carries its Hex in the top byte (`status::mark_with_hex`/`mark_hex`); the client draws a violet
  meter under the enemy, notched at 50 and pulsing at 100 (`render.rs` `hex_meter`). Measured:
  128 / 528 / 944 damage at 0 / 50 / 100 Hex on one level-1 target. First-pass numbers; needs
  play and the class bench. No dedicated burst VFX yet (soul-spark ring).
- **BUG-009 loot bags in Pocket Dim at login**: not a duplication. Own bags left unopened at a
  restart or world change are saved (PERSIST-014) and put at the owner's feet on next login.
  The server now tells the player in chat (`World::bags_returned`).
- **GATH-010 no ore from kills**: `loot::RINGS` ore column 0 (old values in its comment), so
  ordinary kills, boss stacks and the jackpot never give Iron Ore; `--kill-ore-candidate` is
  moot. Residents don't mine, so they stop listing ore (follow-up if bot ore supply is wanted).
- **PET-008**: `PET_TAKE_EGG` (7) takes an egg from the basket to the pack; the Pets window
  picks an egg on click and shows Incubate / Take out.
- **CRAFT-010**: Scrap tab multi-select (click several, Select all/Clear, combined return,
  "Scrap N" with confirm); `ws::OP_SCRAP_MANY` (11) scraps eight pack slots a request.
  **CRAFT-011** recorded as planned: timers for scrap/smelt/craft; enchant stays instant.
- Tests: abilities (2 new), bag_persistence, econ_progression `kills_drop_no_ore` (replaces
  `kill_ore_candidate_cuts_kill_ore`), pets `an_egg_can_be_taken_out_of_the_basket`, workshop
  `the_forge_scraps_several_pieces_at_once`; full suite at commit. Not seen rendered: the new
  Pets egg buttons and multi-scrap (the headless test account had no gear or eggs), the Hex meter.

## 2026-12-17 21:45 UTC (dungeon thread): Austin's dungeon notes recorded; less scenery (DUNG-011..014)

- Austin 21:10 UTC (thread chat), noted for the future: objectives only where they fit (the
  Abyss, danger 6+), clearer, shootable rather than held F (F for gates and bridges)
  (DUNG-011); gates that open boss by boss so the flow is forced and bots stop skipping to the
  end boss, bosses idle until their gate or seal opens (DUNG-012); bigger, maze-like dungeons
  at high danger that push grouping (DUNG-014, extends DUNG-001). All three Deferred.
- Done now (DUNG-013, Partial until he looks): scenery density in
  `content/sprites/decor/index.json`: dungeon themes half as dense, `dungeon-pit` (Demon Pit and
  the Abyss) 9 to 22, realm themes two-thirds (30-40 themes unchanged). Client-only file, not in
  the content hash; no protocol change. lw-client tests 43 pass. Shots: dung-007/scatter/.
- Register recounted (255 rows).

## 2026-12-17 21:30 UTC (dungeon thread): Demon Pit fans narrowed (PC-06, Austin's card)

- Content only, no protocol change. Two enemy rows appended (`demon-pit-hellspawn`,
  `demon-pit-hellbeast`: copies with the aimed fan at 3 bullets, not 5); Demon Pit's
  `minion`/`minions` and Brimmaw's adds point at them. Austin's card named the two enemies, but
  the shared rows are also in the Abyss stages, the Dread Court and realm zones, so the change is
  kept to Demon Pit's copies (finale config stays as reviewed).
- Measured, 180 runs each, same worlds: cleared 63% to 68%, median 82 to 69 s, deaths 2.48 to
  2.13. About one standard error: an improvement in direction, not a fix. Peers 93-100%.
- Tests: encounters 32, econ_progression 13, older_dungeon_loot 6, dungeon_runs 1, lw-shared 119;
  full workspace suite 674 passed, 0 failed, 68 ignored.

## 2026-12-17 20:10 UTC (dungeon thread): editor recovery verified (PC-07), reward batch suite

- **Full workspace suite on 0097eb9** (the PC-02/PC-04 candidate, flag off): 671 passed, 0
  failed, 68 ignored. The one full run for that batch.
- **PC-07 editor part:** new `tools/editor-recovery.sh` (+ fixture `tools/fixtures/gas-station.json`,
  a realm place save from the EDIT-010 work). Isolated server in /tmp, never a live folder.
  17 of 17 checks pass: undo (the undone wall is not saved), save with a backup of the previous
  save, kill -9 then restart loads the layout and an imported realm place, a corrupt layout is
  skipped and named while the server runs and keeps the place, Revert puts the previous save
  back, export/import round-trips byte-identical, and the live build 555329e (built from a
  worktree, its own content) loads the same folder. An earlier run edited Wolf Den (12 of 12
  before the rollback and extra checks were added). Output: project files edit-recovery/.
- Things learned: a server needs ~40 s after `/status` answers before it reads layouts; in-game
  Undo-last is arg `LAYOUT_LAST` (u32::MAX), arg 0 undoes at tile 0,0; Revert from backup is
  arg 1 (arg 0 only drops unsaved edits); the headless autopilot takes any portal underfoot
  before using its key, so the script pins `LOTL_LANDING` (seed 77: the Forgotten Hamlet portal).
- No code, content or protocol change. Register PC-03, PC-06 and PC-07 statuses brought up to
  date (PC-03 and PC-06 were still "Open" after 274c29a).

## 2026-12-17 19:30 UTC (economy): older dungeon rewards and Abyss stage rewards, candidate (PC-02, PC-04)

- **Off by default; nothing is active.** New flag `--older-dungeon-loot`
  (`EconConfig::older_dungeon_loot`, in `FLAGS`; not in deploy/server.args). Protocol 137: seven
  plan items and blueprint rows appended, `older_loot` on dungeons, workshop switch bit 7.
  `LIVE_HASH` passes with no re-pin.
- Content: `"older_loot"` rows on the seven older dungeons' bosses (one forge plan each for a
  piece at home there; Wolf Den also the three Wild Hunt armours), and seven `"candidate": true`
  plan-only blueprints. No new equipment. With the flag off the blueprints do not exist for
  learning, forging, the Plans tab, Market search, scrapping or the source register.
- Abyss: `progression::ABYSS_STAGE_PIECE`: each looter of a stage boss before the throne gets one
  T8 class piece, no Legendary or Divine. `FINALE_*` and the throne's roll are untouched.
- Analysis and CSVs: docs/older-dungeon-rewards-2026-12-17.md, tools/valuation/older_dungeons.py,
  /mnt/project-files/older-dungeon-rewards/. Drop calculator has the switch and an exactness test.
- Also fixed: the drop calculator rolled DUNG-007's loot-neutral minibosses as bosses (its
  exactness test failed on this branch).
- Tests run: older_dungeon_loot 6, abyss_finale 4, econ_progression 13, workshop 14,
  stream_b_candidates 8, source_register 5, the content-report test, drop-calc 10,
  older_dungeons.py --test. The full workspace suite was not run here.
- For Austin (through the lead): the five open questions in section 9 of the doc.


## 2026-12-17 18:10 UTC (reviewer): Austin's continuation decisions saved

- Austin's 18:00 UTC "Private Beta Continuation Decisions" saved word for word in
  docs/continuation-decisions-2026-12-17.md, register rows PC-01..10. He lifted the release
  freeze at 17:57 UTC; ff36fe9 (DUNG-007 part 2, REV-083, and the BUILD-001 test gate) is
  releasing. Owners: dungeon thread PC-02..04, PC-06, editor part of PC-07; class thread PC-05
  and Druid balance; reviewer the rest and the independent review of the reward tables.


## 2026-12-17 17:00 UTC (reviewer): BUILD-001 faster release builds

- Austin asked why a small UI fix took over an hour to release and wants quicker builds. Of a
  ~33 min release, `cargo test --release` took ~24 min (run 50084904719): ~10 min building 87
  test binaries with thin LTO and one codegen unit, then ~13 min running them one after another.
- `tools/ci_tests.py` (new): builds test binaries with the new `ci-test` profile (Cargo.toml:
  release opt-level, no LTO, 16 codegen units), runs them 4 at a time longest first, then the doc
  tests. Measurement benches (families, builds, dungeon_runs, equipment_measure,
  combat_investigation) run only with `--full`. Local: 6 min, all passed.
- `combat_investigation.rs` builds only with `lw-kernel` feature `investigation` (doc commands
  updated).
- lotl-release.yml: the test step runs the script; the Windows job no longer waits for linux (the
  update key is read from LotL/deploy/update-signing.pub, publish still checks it on the VPS).
- New `.github/workflows/lotl-full-tests.yml`: every test and bench nightly 09:15 UTC and on
  demand; deploys nothing.
- Not measured on a release runner yet: the release freeze (Austin 16:24 UTC) means the next
  release shows the real saving.

## 2026-12-17 15:10 UTC (freeze thread, lotl-server): PB-01 / STAB-015 tick diagnostics, freeze findings

- The "0.6-1 s freezes with 11-14 players" were the 2026-12-15 STAB-001 lines again (fixed by
  44f1e41); nothing slow was logged after any start line since. Their player count was
  `accounts.len()` (characters the world holds), not people online: slow lines now print
  `visitors_online`.
- New `crates/server/src/tickstats.rs` (STAB-015): whole-tick and gap histograms, p50/p95/p99/
  p99.9/max, counts at 50/100/250/500 ms; nine phases (input, sim, brains, frame, status,
  social, save, logs, handover; the old "status+friends" and "save" are split); commands per
  tick by kind with their time (`edit` = live layout/place editor). Served on `/status` as
  `ticks` (since start) and `ticks5m`; one line per 5 min in `data/tickstats.log` (1 MB, 2 old)
  with machine CPU busy/iowait/steal, process CPU, PSI, game-thread involuntary context
  switches, memory, load. Aggregates only.
- slow.log threshold 50 ms work / 100 ms gap (was 100/250); the line ends with "did: ..." (what
  the tick handled). tools/ops-report.sh: header and 50/100 ms counts, tickstats.log printed with
  its header and tabs kept.
- Measured (docs/server-pause-investigation.md 2026-12-17): two worlds on 2 CPUs, 14+4 clients
  at 70 ms, 15 min: work p99 13-14 ms, p99.9 19-20, 0 ticks over 100 ms; after warm-up 0 over 50.
  Editing 7-10 ms worst (`layouts::tests::editing_cost_on_a_full_world`, ignored), a 60-login
  burst no tick over 50 ms, 0.5% packet loss = up to 0.54 s felt with the server at p99 14.5 ms.
  No code-path stall reproduced; the only stalls were machine-wide (two processes slow in the
  same second). An empty world's tick is 4-4.6 ms on the VPS since DUNG-001 (frame walks ~90-100k
  monsters); not a freeze, noted.
- Tests: lw-server 53 passed, 2 ignored, after merging main (+3 tickstats tests). Server-only, no protocol or save
  change. Rollback: revert the commit; tickstats.log is left behind harmlessly.
- Open: PB-01/STAB-015 stays Partial until the build runs live with human players and the ops
  report shows tickstats lines.

## 2026-12-17 14:20 UTC (reviewer): PB directive saved, ops report, heads_up no longer fails a release

- Austin's private beta directive is saved word for word in docs/private-beta-directive-2026-12-17.md, with register rows PB-01..08. ED-05 is marked Done (REV-071).
- PB-02 safe log retrieval: tools/ops-report.sh runs read-only on the VPS and prints aggregates only. .github/workflows/lotl-ops-report.yml runs it every 6 h or on dispatch (input hours). The repo is public: no artifacts and no raw rows. It reads tickstats.log when the freeze thread adds it.
- heads_up in run 50059092736 failed because its runner had no SSH to the VPS (DEPLOY-008: 7 timeouts, game port and web also unreachable from that runner), while publish's runner got through. heads_up now warns, records announced=no and exits 0. publish waits for it (it finishes well before the builds) and the release summary says whether the heads-up was sent, so a red run means the build or the deploy failed.

## 1. What this is

A top-down 2D pixel-art online action RPG: a bullet-hell shooter in the spirit of Realm of the
Mad God, with an Old School RuneScape feel (tight content, a real economy, a dangerous
Wilderness at the edge of the map). Players fight monsters in a big generated realm, level up,
find gear, run dungeons, and trade.

It is written entirely in **Rust**, with **no downloaded libraries at all** (the original build
machine could not download crates), so the window, the renderer, the PNG decoder and the
network code are all hand-written in this repository.

It is a real client/server game:

- The **server** owns the world. It runs the rules 30 times a second ("ticks") and tells each
  player what they can see. Players cannot cheat by editing their client, because the client
  only sends *intentions* (I'm pressing W, I'm aiming here, I'm clicking) and the server
  decides what happens.
- The **client** is the game window. It draws the world, sends inputs, and *predicts* your own
  movement with the exact same code the server runs, so your character never lags.
- The **editor** is a separate program for making content (enemies, projectiles, sprites,
  prefab places). It has no network code; it just edits files in `content/`.
- **Residents** are AI players that live in the world and fill empty seats, so the world
  always feels full. A resident steps aside when a real player logs in.

## 2. How to run it

### The quick way (Windows, no Rust needed)

Unzip `LotL-windows.zip`, then:

1. `1 Start server.bat` (leave it open)
2. `2 Play.bat`
3. `3 Editor.bat` to edit content (restart the server afterwards)

### From source (any computer with Rust)

Install Rust from https://rustup.rs (1.84 or newer). In the source folder:

| On Windows | What it does |
|---|---|
| `run.bat` | Builds and starts the server (1,050 seats, a new realm each start) |
| `play.bat` | Builds the client into `dist\` and opens it |
| `editor.bat` | Builds and opens the editor |
| `bots.bat` | Load test: 200 bot players for a minute, then PASS/FAIL |

On any system:

```
cargo run --release --bin server -- --seats 1050 --mature   # server; http://localhost:7777/status
cargo run --release --bin lotl                       # client (window on Windows only)
cargo run --release --bin lotl-editor                # editor (window on Windows only)
cargo test --release                                        # all tests
cargo run --release --bin bots -- --count 300 --seconds 40  # load test against a running server
```

Plain `cargo run` (no `--release`) is optimised too (`[profile.dev] opt-level = 2`), because
unoptimised the server ran about 5x slower and refused logins as "too busy". Freezes leave a
trail: the server prints any tick over 100 ms (or starting 250 ms late) with its phases, also
to `data/slow.log`; the client writes frames over 250 ms and server silences over 500 ms to
`lag.log` beside the game. "N ms of work" big means our code; "since the last tick began" big
with little work means the machine paused the process (another program, antivirus, or a click
in the console window, which Windows freezes until a key is pressed).

The client also runs **headless** (no window, it plays itself and saves a screenshot), which
is how it is tested on Linux:

```
lotl --headless --frames 1300 --shot out.png --class 2 --name Tester 127.0.0.1:7777
lotl --headless --idle --frames 120 --shot menu.png --menu settings 127.0.0.1:7777
```

`--class`: 1 Knight, 2 Soldier, 3 Archer. `--menu main|settings|shop` opens the Esc menu.

### Building the Windows package (the .exe files are not in Git)

The `.exe` files and `LotL-windows.zip` are build output and are left out of Git by
`.gitignore` (along with `target/`, `dist/`, `release/`, `data/` saves and `settings.cfg`).
Rebuild them on demand:

| Where | Command | Makes |
|---|---|---|
| Windows | `package.bat` | `release\LotL\` and `release\LotL-windows.zip` |
| Linux | `./package.sh` | the same, cross-compiled |

The package holds `server.exe`, `LotL.exe`, `LotL-editor.exe`, `content\`,
`web\`, `worlds.cfg` and the launchers `1 Start server.bat`, `2 Play.bat`, `3 Editor.bat`
(kept in `packaging/windows/`). `package.sh` needs, once:

```
rustup target add x86_64-pc-windows-gnu
sudo apt-get install gcc-mingw-w64-x86-64 zip
```

Tip for cloud/Claude sessions: build with `CARGO_TARGET_DIR` outside the shared project folder
(that mount cannot run programs).

## 3. Controls

| Key | Does |
|---|---|
| W A S D | Move (relative to the screen) |
| Mouse | Aim |
| Left click (hold), or T to toggle | Attack |
| Right click, or Space | Class ability (Space steps through a portal when you stand at one) |
| R | Teleport to Pocket Dim (in the Wilderness: only 10 s after your last fight) |
| F / V / G / B | Drink from quick slot 1-4, whatever it holds (or click the slot); rebindable in Esc > Settings > Controls |
| 1-9, 0, -, = | Use pack slot 1-12, RotMG-style: equip gear that fits, drink a consumable, open a key's dungeon; rebindable |
| Q / E, Z | Turn the camera, straighten it |
| Wheel | Zoom |
| F3 | Performance panel |
| Esc | Menu: Resume, Settings, Shop, Switch character, Log out, Quit |

## 4. How the code is organised

```
Cargo.toml            the workspace: nine crates (a crate is a Rust library or program)
crates/shared         rules both server and client run: classes and stats, items, shots,
                      terrain generation, the content pack reader/writer
crates/kernel         THE GAME RULES: the deterministic world simulation (world.rs), AI
                      residents (brain.rs), market, seats. No network, no files, no clock
crates/protocol       the exact bytes sent over the network, and WebSocket framing
crates/server         runs the kernel on a thread, sends each player what they can see
                      (frame.rs), network workers (net.rs), saving characters (persist.rs)
crates/draw           window (Win32), software renderer (gfx.rs), sprite atlas (atlas.rs),
                      painted shapes and projectile sprites (paint.rs), ground (ground.rs)
crates/client         the game: login screen and HUD and Esc menu (ui.rs), drawing the world
                      (render.rs), network state and prediction (game.rs), main loop (main.rs)
crates/editor         the content editor, with a live test arena
crates/bots           load tester: fake players that speak the real protocol
crates/worldd         benchmarks and determinism checks for the kernel
content/              THE GAME'S CONTENT, as JSON + PNG (see section 6)
packaging/windows/    the launchers package.bat / package.sh copy into the Windows zip
tools/import_art.py   turns the purchased art pack zips into content/sprites + skins.json
tools/make_split.py   makes the upper/lower body sheets for shooting on the run
tools/bake_font.py    turned fonts into assets/font-*.bin
docs/ENGINE-RULES.md  performance rules and budgets: read before touching kernel/protocol/server
web/index.html        a page the server serves at http://localhost:7777
```

### The most important files

| File | What's in it |
|---|---|
| `crates/shared/src/class.rs` | The classes (Knight, Soldier, Archer, Priest), their stats, weapons, abilities; `PLAYABLE`; `PVP_ENABLED`; hit radius; teleport timer seconds |
| `crates/kernel/src/config.rs` | Balance numbers: XP curve, monster HP/damage, drops, respawns, `TELEPORT_CALM`, `MON_SPACING` |
| `crates/kernel/src/world.rs` | The tick: movement, firing, monster AI, bullets hitting things, death, loot, dungeons, commands |
| `crates/kernel/src/brain.rs` | How residents (AI players) decide what to do |
| `crates/shared/src/terrain.rs` | Realm generation (rings, biomes, roads, prefab places, dungeon caves), `blocked`, `move_step` |
| `crates/shared/src/item.rs` | Items: an item is one byte, ids never change |
| `crates/client/src/render.rs` | Draws ground, characters (with outlines, transparency, body-centred), bullets |
| `crates/draw/src/atlas.rs` | Picks which animation a body shows (`pose`), draws the legs/torso split (`draw_pose`) |
| `crates/client/src/front.rs` | The way in: sign in / create account, world list, character select, new character |
| `crates/client/src/ui.rs` | Class cards (new character), sidebar HUD, Wilderness banner, Esc menu, Settings |
| `crates/protocol/src/auth.rs` | SHA-256/PBKDF2, login key, login/play/delete messages, the roster (world list + characters) |
| `crates/server/src/users.rs` | Accounts (`users.tsv`) and the sign-in thread |
| `crates/server/src/worlds.rs` | `worlds.cfg`: the world list, and starting the other local worlds |
| `crates/server/src/frame.rs` | What each player is sent each snapshot |

## 5. The systems, in plain words

**Ticks.** The world updates 30 times a second. Everything (movement, shots, AI) happens in
whole ticks, with whole-number maths only, so the server and every client compute exactly the
same result. That is what makes prediction exact.

**Prediction.** Your client moves you instantly with the same `move_step` function the server
uses, numbers every input, and when the server's answer arrives it replays whatever the server
has not seen yet. Other players are drawn a tenth of a second in the past, smoothly between
two known positions.

**Bullets are maths, not objects.** A volley (one trigger pull) is sent once; each bullet's
position at any moment is a formula of its start, angle and age. Clients draw thousands of
bullets without the server sending any of them again.

**Interest management.** The map is cut into 8x8-tile cells; a player is only sent the cells
around them. That is how one server holds 1,500 players.

**Content is data.** Enemies, shots, sprites and dungeons live in `content/`. The server
checks the whole pack at start and refuses a broken one, naming the file and entry. The
server sends a hash of the rules; a client with different rules is told it is out of date.

**The realm.** Generated from a seed each server start: an island, a landing glade in the
middle, five danger rings outward (camps get harder), biomes from noise, roads to prefab
points of interest, boss lairs. The fifth ring starts at the red Wilderness Ditch.

**Accounts.** Sign in with a username and password, pick a world, then pick or make a
character. Accounts live in `data/users.tsv` (salted PBKDF2-HMAC-SHA256, 12,000 rounds; the
password never leaves the client, only a SHA-256 "login key" of it). Five wrong passwords lock a
name for a minute. Accounts and characters are shared by every world on the machine (8
character slots per account). Characters have no names of their own: a new one takes the
account's username, so an account has at most one character of each class. Deleting a character writes its last state to `data/deleted.tsv` first.

**Sign-in screen.** "Remember me" keeps the account's login key (not the password) in
`login.dat` beside the game, masked; a wrong-password answer deletes it. There is no server
field: the address is built in at compile time from `LOTL_SERVER` (default 127.0.0.1:7777; set
it before `build.bat`/`package.bat`). `--server host:port` still overrides it for development.
The screens' backdrop is `space.rs`: a random nebula (blue or red) with drifting planets and
asteroids from `content/sprites/space/` (`tools/import_space.py`).

**Worlds.** `worlds.cfg` lists the worlds (region | name | address | seats | note). The server you
start (run.bat) is World 1 and starts every other local world in the list as a child process
(`--child`), each saving to `data/<world-slug>/`. The client asks each world's `/status` for its
player count (players and residents, out of 450) and ping. Worlds are named for their region
(US North East 1, US North East 2); the list has no headings or descriptions.

**Saving.** Characters are saved every 20 seconds (and at once when one is made or deleted) to
the shared store, `data/characters/<account>.tsv`, one line each, as named `key=value` fields,
so adding features never breaks old saves (`server/src/persist.rs`). Each account's file starts
with `#holder<TAB><world-slug>`: the world that has its characters in play now, the only one
that writes it (`server/src/store.rs`). Another world shows the roster from the file; when the
player picks a character there it asks the holder (`data/characters/wants/<account>`), which,
once none of them is online, saves them with the new holder and empties them out of its own
world (`World::evict`: gold, items, bank, Market offers, pets, stations and prestige all leave
through the ledger, and the new world mints them back as it restores). The hand-over takes
under a second; if the characters are still playing on the other world the player is told to log
out there first (`ACC_ELSEWHERE`). A holder that is not running (stale presence file) is taken
over; a holder no longer in `worlds.cfg` is taken over by World 1 at start. The old per-world
`accounts.tsv` files were moved into the store once (`store::migrate`, marker
`data/characters/MIGRATED`; the same character on two worlds was merged into the stronger one,
the other's gold, bank and items added to it and its full line kept in `deleted.tsv`). A save
from before accounts belongs to the account named like the character.

**Economy.** Every coin and item is created ("minted") and destroyed ("burned") through a
ledger, and a test checks nothing appears from nowhere (anti-dupe). Residents trade on an
order-book market.

**Dungeons.** Instances: separate pockets of the map, opened by portals that monsters drop,
standing portals, or keys. 50 players per instance.

## 6. Content and art

```
content/shots.json    projectiles: speed, life, size, shape, colour, path, optional sprite strip
content/enemies.json  enemies and bosses: skin, health, phases with movement and attacks
content/skins.json    rigs (sheet layouts: cell size, feet anchor, facings, clips, roles) and
                      skins (layers of sheet folders on a rig)
content/world.json    what lives in each ring, lair bosses, dungeons, prefab places ("pois")
content/sprites/      chars/<skin>/<Clip>.png (a row per facing, a column per frame), fx/*.png
```

Art comes from purchased packs (SmallScaleInt character/enemy/orc/demon/animal packs, the
projectile packs, and Herosmith exports for the classes). Rebuild everything with:

```
python tools/import_art.py --packs "D:/art"                    # folder with the pack zips
python tools/import_art.py --packs "D:/art" --skin class-soldier  # one skin only, keep the rest
```

The Knight and Archer come from `2classes.zip` (Herosmith exports, Archer files named
"Yeoman"). The Soldier comes from the Herosmith **Layers** export folder
`sprite-viewer/assets/Soldier` (read straight from the folder; the script accepts folders
as well as zips). Herosmith export settings: 128x128 cells, 8 directions, pivot (0.5, 0.75),
untrimmed grid; for the run-and-gun split turn **Layers** on.

### Shooting while running (the upper/lower split)

Like a 3D engine layering an upper-body animation over the legs: when you attack while moving,
the client draws two sheets, each on its own clock:

- `Legs.png`: the run cycle from the waist down. Plays at the run's speed; backwards if you
  move away from where you aim.
- `Torso.png`: the attack from the waist up, arms and weapon included. Plays the attack.
- `torso_bob` in the rig (skins.json): for every facing and legs frame, how far to move the
  torso so it rides the hips as they bounce.

`tools/make_split.py` makes them:

```
python tools/make_split.py --skin class-knight          # from the finished frames
python tools/make_split.py --skin class-archer
python tools/make_split.py --skin class-soldier --layers <path>/sprite-viewer/assets/Soldier \
    --prefix Soldier_Isometric_ --run-src Rifle_Run_Loop --attack-src Rifle_Shoot
```

- **Soldier (layers):** exact. The legs are the Shadow/Legs/Feet layers plus clothing below the
  trousers' top; the torso is everything else from the shoot clip; halves line up on the shirt
  hem (the same method as the sprite-viewer's `split.rs`).
- **Every other class, now (2026-12-10, late): no split.** Austin dropped the baked halves
  until layered Herosmith exports arrive: attacking or casting on the move plays the plain Run
  turned to the aim (backwards when moving away), with the muzzle flash and tip shots; the full
  Attack/Cast only plays standing still. `Atlas::pose` ignores looping `attack_run` clips (the
  AttackRun.png files are left in place, unused). When the layered exports come, redo every
  class with Legs/Torso like the Soldier.
- *Previously:* **a baked run-and-attack clip (2026-12-10, round 3).** Two sheets on two
  clocks lined up by a bob table drifted apart on flat art, so `tools/make_runshoot.py --all`
  bakes `AttackRun.png` instead: for each run frame, the run's legs (below the belt, minus bare
  skin and thin weapon bits) with an attack frame's upper body placed so its belt sits exactly on
  that run frame's belt (x: median of the legs' top 5 rows, above where the thighs part, so a
  leg reaching back cannot drag the top; y: the run's head bob). Loose leg bits under a quarter
  of the biggest piece are dropped. The attack's frames are spread over the run cycle. It is the rig's looping
  `attack_run` clip, with the run's frames and speed; `Atlas::pose` plays it on the run's clock
  (backwards when moving away from the aim), so the legs never stop and the top cannot drift.
  The belt is measured from the head on the standing Idle frame (52% of its height), since a
  runner's lean changes the figure's height. Re-run it after re-importing a class or changing
  its Run/Attack. Austin asked for this over a whole-body attack (which hid the run).
  The halves are joined at the hips (median of the pixels just under the belt) and the head
  height; a kicked-back thigh above the belt grows up from the legs so nothing floats. Limits of
  flat art: shield classes (Paladin, Knight) can show the run's shield beside the attack's in
  some frames. A Herosmith **Layers** export of each class is the way to exact halves.
- **Attack and Cast feet are pinned to the Idle's** (`pin_feet.py --clip Attack --to Idle`):
  the Knight's attack stood 13 px off its idle, so attacking from a stand jumped sideways.
- **F interacts** with the item under the mouse (rebindable, Settings > Controls): out of or
  into the bank, or what a double-click does (`ui::quick_move`). Health moved from F to C.
  The dragged item is drawn last (`ui::draw_drag`), over every window; the bank's scroll bar
  only scrolls for a press that starts on it.
- **Feet pinned:** `tools/pin_feet.py` shifts each Idle/Attack/Cast frame sideways so the feet
  stay put (the packs' idles sway the feet a pixel or two, the sword swings lunge 10-20 px).
  Re-run it after `import_art.py`, per skin and clip: `python tools/pin_feet.py --skin NAME --clip Idle|Attack|Cast`.
- **Knight, Paladin and Riot Officer attacks** are cut to the first 2 frames of the pack's
  `Sword_Regular_A` (ready, strike): from the third frame on the whole body spins round
  (every Herosmith sword clip does: Regular_A/B, Heavy_A, Dash). Crop `Attack.png` to two
  columns and set its `frames` to 2 after re-importing. Paladin and Riot use `Idle_Loop` (the
  pack's `Sword_Idle` shuffles the feet and sways) and `Sword_Block` as their cast.
- **Shot art facing:** a shot sprite's `"faces"` (degrees, clockwise from right) says which
  way its picture points; SwordAoE (-105) and ClawArc (-140) are sweeps drawn opening upward.

Any rig with both `legs` and `torso` roles gets the split automatically (see `Atlas::pose`).

## 7. What changed in this round (2026-12-09)

1. **Soldier class** (class id 2, replacing the disabled Wizard's slot): Rifle (fast,
   long-range single rounds, `rifle-round` shot), Frag Grenade ability (a ring of 14 shards
   where you aim, `frag-shard`), wears Leather. Playable: Knight, Soldier, Archer.
2. **Shooting while running** for all three classes (section 6).
3. **Hitboxes are the body, not the feet.** A character's position is now the middle of its
   body: sprites are drawn hanging around it (`Atlas::body_mid`), and the hit circle grew from
   0.4 to 0.6 tiles (`CHAR_HIT_X10` in class.rs). A faint ring shows yours (toggle in Settings).
   Monsters are drawn the same way, so their existing hit sizes now sit on their bodies.
4. **Much faster levelling:** XP needed per level is a quarter of before (10 x level²) and XP per
   kill is almost 4x (30 x tier²). About 10 easy kills to level 5; a test character reached
   level 4 in under a minute. Tune `xp_need` / `xp_per_kill` in config.rs.
5. **No PvP.** `PVP_ENABLED = false` in class.rs: shots pass through players everywhere. The
   1v1 lock and PvP gold drop code is still there behind the switch.
6. **Teleport rule kept, cut to 10 s, with a countdown.** In the Wilderness, R does nothing until
   10 s after your last hit given or taken. The server sends the seconds left (top 4 bits of the
   snapshot's self flags); the banner counts down with a bar, the bottom-left hint shows it, and
   pressing R early says how long is left.
7. **No blocking geometry in the realm** (superseded 2026-12-10: realm walls block again, and
   monsters path around them). Prefab walls were stamped as stone ground. Shallow water still slows. Monsters now slide
   along walls with the same `move_step` as players instead of freezing.
8. **Outlines** (1 px) on every character, monster and projectile: dark for players and their
   shots, dark red for monsters, bright red for enemy shots. Built into the sprites once
   (`Sprite::outlined`), so it costs nothing per frame.
9. **Monsters don't stack.** Each monster is pushed out of neighbours closer than 0.9 tiles
   (`World::spread`, `MON_SPACING`). Uses the existing spatial grid; the 300-bot load test
   still runs at 2.5 ms per tick (budget 8 ms).
10. **Other players are 45% transparent** (drawn at 55% opacity, outline solid). You are always
    drawn solid. Friends and clan members will be too once the social system exists: hook
    `Game::ally` in client/src/game.rs. Changeable in Settings ("Other players opacity").
11. **Esc menu:** Resume, Settings (player opacity, zoom, camera turn speed, hit circle,
    performance panel; saved to `settings.cfg`), Shop (placeholder page), Switch character
    (back to the class screen), Log out (back to login, name forgotten), Quit game.
12. Protocol version 4 -> 5 (old clients are refused with a clear message).

Tests: all pass (`cargo test --release`), including new ones for "no PvP but teleport blocked
for 10 s" and "monsters don't stack".

### 2026-12-10: bots and world size

- Default seats (resident bots) cut 30%: 1,500 -> 1,050 in the launchers, server default 300 -> 210.
- Bigger realm: side = sqrt(seats) x 34 tiles (was 24), `TILES_PER_ROOT_SEAT` in config.rs.
  Monster camps scale with the land (`CAMP_AREA`, one per 832 square tiles), so monsters are
  as dense as before and players spread out more. 1,050 seats: 1,088 tiles across, ~1,420 camps.
- Residents walk to the lobby portal and step through it instead of teleporting from where they
  stand, and idle in town for at most ~10 s after errands (was up to 42 s).
- Resident steering (`Brain::steer`): keep `PERSONAL_SPACE` (1 tile) from other characters,
  look a tile ahead and turn toward open ground at walls, and take a 1-2 s detour when walking
  gets them nowhere (corners). Uses a new all-characters grid (`World::crowd_grid`) through
  `Senses::chars_near`. Residents only; real players are never pushed (prediction stays exact).

### 2026-12-10: combat, items and weapon modifiers

- **Items carry modifiers** (`crates/shared/src/item.rs`), modelled on Realm of the Mad God's
  rarity/enchantment update. A slot holds a `Gear` (u32): the old one-byte base id in the low
  byte (never renumbered), then rarity (Common/Uncommon/Rare/Legendary = 0-3 enchant slots)
  and up to three enchantments (kind + grade I-IV). 23 enchantments: Sharp (damage), Swift
  (fire rate), Farshot (range), Keen (crits), Vampiric (life steal), Siphoning (mana per hit),
  Concussive (stun), Executioner's, Slayer's (bosses), stat ones (ATT/DEX/WIS/DEF/HP/MP/SPD/VIT),
  ability ones (Potent, Thrifty, Hasted), and uniques on Legendaries only (Twin: +1 projectile,
  Piercing, Undying: a second wind). Max grade rises with tier. Rolled on drop; bosses roll
  better. Old saves' plain bytes load as Common items.
- **The Smith** is retired (2026-12-11): the forge and enchanting table are hideout stations
  now (see "Hideout crafting stations" below). Residents' material upgrade keeps mods too.
- **Firing comes from `item::fire_spec`** (shots, spread, rate, range, pierce) and ability
  cost/cooldown from `item::ability_cost`, used by both server and client prediction. Range
  stretches a volley's life (`shot::stretched_life`), sent in volley flag bits 3-5.
  Other players' weapon volleys are still drawn from class defaults (cosmetic only).
- **Pack is 12 slots** (AT_PACK 4..16). **Potion quick slots** (RotMG-style): AT_QUICK 24
  health (`inv[POTION]`, still the market good) and 25 mana (`Character::mana_pots`). Potions
  drop as items in loot bags; double-click or drag onto a quick slot stacks them (max 6 from
  loot); drag one out to get an item back. F / V or clicking a slot drinks; the player glows
  and sparkles. Mana potions restore 50% (`POTION_MANA_PCT`).
- **Hit circle 0.6 -> 0.4 tiles** (`CHAR_HIT_X10`), and sprites are centred on it at every
  facing by their mass (`Atlas::body_offset`, `Sprite::mass_x`), not their anchor.
- Melee: sword slash lives 12 ticks (was 10): +20% reach.
- Protocol 6 -> 7: S_INV carries u32 gear and both potion counts (`INV_HEAD`), `IN_MANA`,
  `ACT_FORGE`, bags are 36 bytes. Saves add `mana=` and 12-slot `pack=`.

### 2026-12-10: world generation, spawning and monster AI

- **Ten danger rings** (`terrain::RINGS`), one monster tier each (`MAX_TIER` = 10). The Wilderness
  Ditch now sits at ring 9 (`WILD_RING`). `world.json` needs exactly ten `tiers`. Tiers 6-10 are new:
  Shambler / Dead Cop, Dead Trooper / Toxic Walker, Renegade Breaker / Assassin, Abomination /
  Renegade Crusader, Hulk / Renegade Sniper; new lair bosses The Zombie General and The Iron Warden.
  Art: Herosmith zombies from the art thread (shambler, officer, hazmat, butcher, hulk) plus
  `2D HD Zombie pack 1` (Dead Trooper, Zombie General) and `2D HD Enemy pack 1` (renegades, Iron Warden).
  Monster stats past tier 5 grow linearly (config.rs `monster_hp` etc.); `tier_level` opens tiers 6-10
  at levels 18-20.
- **No more circular camps.** Most monsters are *roamers* (`camp == ROAMER`): each ring holds a number
  proportional to its land (`ROAMERS_PER_MTILE`), scattered over the whole ring. A dead roamer comes back
  at a random open spot of its ring (`find_spot` in world.rs), never within `SPAWN_HIDE` (18 tiles) of a
  real player (residents don't count), and picks its kind from the ground there. Idle roamers stroll.
  POI and lair monsters keep their spot but also wait until nobody is in sight to respawn. `World.camps`
  remain only as hunting points for residents; clients no longer draw camp rings.
- **Raised walls in the open world.** `#` in prefabs is a real wall now (blocks walking, sight and
  bullets) and is drawn raised. Generation adds walled **boss lair arenas** (`Terrain.lairs`, 15x15,
  2-4 doorways, pillars), short **ruins** scattered over the land (never touching another wall, so they
  can't trap anyone), and nine new POI prefabs matched to the enemies (`"enemies"` list per POI).
- **Pathfinding** (`kernel/src/nav.rs`): monsters walk straight when the line is open, otherwise A* in
  a 56-tile window and head for the furthest point of the path in a straight line. Re-planned every
  `PATH_EVERY` ticks, at most `PATHS_PER_TICK` searches a tick. Monsters only aggro on players they can
  see (no wall between) and don't fire through walls (bosses' patterns still play).
- **Boss rooms**: a boss guarding a lair or a dungeon boss chamber only targets players inside the room
  (`terrain::in_room`, `LAIR_HALF`), never leaves it, and being shot from outside doesn't pull it.
  Out of combat it regenerates, so plinking from the door doesn't work.
- **Residents path round walls too** (`Brain::steer`): when the way ahead is walled, they follow
  the same A* (`Scratch::nav`, shared, `PATHS_PER_TICK` a tick) toward a point 20 tiles along where
  they want to go. Monsters re-plan at once when they reach a waypoint or a step gets them nowhere
  (`Monster::stuck`). Residents' hunting points are on open ground, never in lairs. Test:
  `nobody_stays_jammed_in_arena_corners`.
- **Minimap turns with the camera**, with an N marker on its rim; boss lairs show as red dots.
- Protocol 8: the welcome's camp tier byte is 1-10, `LAIR_MARK` (255) for a lair.

### 2026-12-10: bigger realm, themed regions and ruined towns

- **About 2.3x the land**: `TILES_PER_ROOT_SEAT` 34 -> 52 (1050 seats: a 1664-tile island). Hunting
  points (`CAMP_AREA` 2000) stay as before; roamers grow with the land.
- **Regions** (`shared/src/zones.rs`): the island is split into themed pockets (warped Voronoi cells
  of `ZONE_CELL` tiles). Each theme has a span of danger rings it can appear in, so they get harsher
  outward: The Wilds (middle), Goblin Woods, Orc Badlands, Renegade Wastes, Ruined Town, Cursed Land,
  Hellscape, Dead City. Each has its own ground (`zones::ground`; new tiles ASH, LAVA (blocks like
  a wall), CURSED, RUBBLE in terrain.rs and ground.rs), and `Terrain.zones` holds the region per tile.
- **Who lives where**: `world.json` `"regions"` lists each theme's enemies and lair boss. Roamers,
  respawns, POI guards and lair bosses pick from the region's list at their tier (`Content::kind_in`),
  falling back to the ring's `tiers` list (The Wilds has no list, so it uses the ring tiers).
- **Ruined towns**: Ruined Town and Dead City get a street grid (ROAD) and blocks of broken houses
  (WALL outlines with a door and fallen gaps, RUBBLE/CONCRETE floors), built by `zones::build`.
  Hellscape gets lone wall spires and lava pools.
- **Scenery props** (client only, no collision): `tools/import_decor.py` cuts the Undead and Cursed Land
  tilesets (uploads, zips in project files) into `content/sprites/decor/` with an `index.json` saying
  which props each theme scatters and how often. `client/src/decor.rs` places them by hash of the tile,
  so everyone sees the same ones. The minimap shows the region name.
- **Performance at 1000+**: the spatial grids now hash cells into a table sized by the number of
  entities (`kernel/src/grid.rs`); the old grid cleared and summed every cell of the map each tick,
  which on the bigger map cost more than the monsters. Monsters with no target and nobody within
  `WARM_REACH` chunks (32+ tiles) skip their turn except strolling and healing. Stress test (1500
  seats, 1050 bot clients + 450 residents, ~14,300 monsters, one 4-core box running both): tick
  mean 5.1 ms, p99 7.9 ms of 33 ms, world step 1.8 ms (was 2.2 ms on the small map, 4.6 ms on the big
  one before the grid fix).
- Testing aid: `LOTL_LANDING=x,y server ...` drops everyone who enters the realm at that tile;
  `cargo run --release -p lw-draw --example overview -- SEED SIDE out.png` prints a spot per region.
  Run the server with `--child` for load tests so it doesn't also start the other worlds.
- Protocol 13: terrain generation changed (regions, new tiles), so old clients would draw a different map.

### 2026-12-10: biome enemies, lore names and the Abyssal Throne

- **Two more regions** (`zones.rs`, now 10): Sunscorch Dunes (desert: hyenas, lions, crocodiles,
  dust raiders; boss Kharza the Sun Tyrant) and Frostfang Reach (snow: bears, frost hounds, the
  frostbitten dead, frost trolls; boss Old Tuskfrost). Every region now has its own list and lair
  boss in `world.json` `regions`, and the old ones gained members (goblin archers, hexers and
  hobgoblins with dire wolves in Gloomroot Forest, orc shamans, brutes and war rhinos in the
  badlands, grave knights in the Blightmire, infernal knights in the Burning Scar, ...). Region
  names on the minimap are lore names (`zones::THEME_NAMES`).
- **30 new enemies (60 of 64)**: enemy kind is 6 bits on the wire now (`monster_bits`; facing
  went to 3 bits, which is all 8-way rigs use). 22 new rigs from the Herosmith orcs/goblins,
  knights, zombies and survivors packs and the animals mega pack (`tools/import_art.py`, the
  `CHARS +=` block). Bosses reuse rigs as tinted, scaled skins (`mordrake`, `kharza`, `vorthak`,
  `drakhar`, `malgrath`, `abyssal-knight` in skins.json). No skeleton or troll art was in the
  packs: the Frost Troll is a tinted orc brute.
- **Every enemy has a lore name** (ids unchanged): Ashpelt Wolf, Goblin Cutthroat, Warlord Gorrak,
  Azgoroth the Demon Lord, General Rotgut, ...
- **The realm closes**: each lair boss killed in the realm is an elite (`World::elite_slain`);
  at `ELITES_TO_CLOSE` (8) the world is warned in chat, and `CLOSE_WARNING_SECS` (30) later every
  player in the realm (not the lobby, not in a dungeon) is pulled into the **Abyssal Throne**,
  fifty to an instance (`World::close_realm`). Players can't enter the realm until it is over
  (`REALM_SHUT_SECS` at most); residents still can. News goes out as chat lines with no name
  (`World::news`, drained by the server; the client shows them as system lines).
- **The Abyssal Throne** is three legendary dungeon stages chained by `"next"` in world.json
  (`DungeonDef::legendary`, `next`, and `minions` for a mix of kinds): The Abyssal Gate (boss
  Vorthak, Keeper of the Gate), Halls of Cinder (Drakhar the Ashen Champion), The Hollow Throne
  (Malgrath, the Hollow King: four phases). A stage boss's death opens a portal where it fell to
  the next stage for `CLEARED_SECS`; leaving (or the instance closing) goes to the lobby. Malgrath
  drops `item::drop_final_boss` loot for **everyone** in the room, not only the killer. No key,
  site or drop leads to these dungeons. Legendary portals are sent to every client wherever it
  is, so clients can carve the map they are dragged into.
- Testing aids: `LOTL_CLOSE_REALM=N server ...` closes the realm N seconds after start;
  `World::strike` hurts a monster as a player would (tests). Test: `the_realm_closes_into_the_abyss`.
- Protocol 14.
- **Skeletons, a real troll and the tribes** (from Austin's `Spritesheets.zip`, the undead pack,
  and `Spritesheets 2.zip`, the tribes pack; the "... 2.zip" Herosmith and Fantasy Dungeon
  uploads are byte-identical copies of the earlier ones): Sunscorch Dunes gets Sunbleached
  Skeletons, Bone Archers, Sand Nomads and Dune Stalkers, with Ankhareth the Tomb King (the death
  lord, sand-tinted) as its boss; Frostfang Reach gets the Frost Troll (now the ogre, ice-tinted),
  Rimebound Reavers (ice skeletons) and the Frostborn barbarians, huntresses, berserkers and
  shamans; the Blightmire gets necromancers, bone sorcerers, Ossuary Brutes and Dread Knights;
  Gloomroot Forest a witchdoctor, the badlands the Bloodrock Golem, the Abyss Abyssal Shades.
  77 enemy kinds. Kharza the Sun Tyrant is no longer a region boss (kept in the pack).
- Protocol 16: enemy kind is 7 bits (128 kinds). The stunned flag moved into the facing bits
  (`monster_bits`): a stunned monster is sent without its target.

### 2026-12-10: pets, eggs and the incubator

- **Eggs** drop from kills (0.7% at danger 1 up to 1.9% at danger 5, 25% from bosses; better
  rarities deeper in) or are bought from the **Pet Sitter** in your **hideout** (east of the square, `pet::SITTER_SPOT`):
  Common 150, Uncommon 450, Rare 1,200, Epic 3,000, Legendary 7,500 gold. Up to 6 eggs.
- **Incubator** beside her: one egg at a time, hatches in `HATCH_SECS` = 60 s (testing value,
  `shared/src/pet.rs`), keeps counting while you are away, and the time left is saved.
- **Pets** (up to 30, and 30 eggs): 58 species, each tied to a rarity: 6 cats (Pet Cats Pack, side-on), 14
  dinosaurs (2D Dinosaurs Pack 1) and 30 animals from the 2D Animals mega Pack (both eight
  facings, `Look::Beast`, `pet::BEASTS`), and 7 bunnies plus an otter (side-on, `Look::Side`,
  `pet::SIDES`). The mega pack's chicken (8 px) and the free dog pack (one idle row) were
  left out as too small or too bare. Drawn size grows only a little with the animal
  (`drawn_tiles` in client/src/pets.rs: about 0.8 tiles for a dog, 1.3 for an elephant). The old 8 px birds are retired (Austin: too low-res):
  their ids stay in `SPECIES` as `Look::Retired`, never hatch, and a saved one loads as a live
  species of the same rarity (`pet::live`). A hatch is the egg's rarity, 1 in 12 one better. Rarities are
  Common, Uncommon, Rare, Legendary, Divine (as items), giving 1/2/2/3/3 random abilities
  (the 2nd opens at Uncommon, the 3rd at Legendary), each with a 0-100% quality roll: Mend
  (heal), Focus (mana), Pounce (close attack), Barrage (mid: three shots), Volley (far),
  Static (zaps all around, 1 in 4 stuns), Rising Fury (charges while you stand still, blasts
  when you move), Guard (less damage taken), Insight (XP), Forager (more eggs). Fortune
  (gold) is retired since kills give no gold: a saved Fortune loads as Static.
- **Eggs are loot**: a player's egg drops in the loot bag as an item (`item::egg_item(rarity)`,
  TOKEN kind 2+rarity, icon from pets/eggs.png); double-clicking it in the pack puts it in the
  egg basket (max 6) for the incubator. Residents' eggs still go straight to their basket (they
  sell them at the Market by `town::egg_code`). Double-click now uses any token (pouch, bank
  expansion, egg).
- Pets are the **account's**, like gold: `World::move_pets` (called from `move_purse` when a
  character joins) moves eggs, incubator and pets to whichever character plays. Death does
  not touch them. Strength = base x quality x rarity x level.
- **Pet Sitter** (walk up to her or the incubator and press **Space** or click the prompt; no
  global hotkey, the window closes when you walk away): buy eggs, incubate, Level up (to 10, gold), Reroll
  all abilities (gold), Release. Follow me / Send home is in the same window. Gold spent there is burned (a sink).
- How it works: rules and encodings in `shared/src/pet.rs`; the kernel side in
  `kernel/src/pets.rs` (a child module of `world.rs`: `World::pets` holds each character's
  `Book`; hooks are one line each in `step`, `hurt_monster`, `hurt_character_by` and `apply`).
  A pet has no body on the server: its attacks are volleys from its owner flagged `V_PET`, so
  hits, kills and loot are the owner's. The client draws a follower easing after each owner
  (`client/src/pets.rs`), plus the Pet Sitter (the `renegade-caster` skin for now) and the
  incubator. Wire: `S_PETBOOK` (your book, on change), `S_PETS` (pets near you, once a second),
  `ACT_PET`, `VF_PET`. Saved as one `pets=` field on the character line, read through
  `persist::take_field`, so `persist::Saved` has no column for it.
- Drawing: pets are drawn before every character (a character always stands in front of
  pets), at the Settings "Pets opacity" (default 40%, 0 hides). Settings also has "Other
  players' shots" (default 60%, 0 hides): `Vol::other` marks other players' and their pets'
  volleys; enemy shots and your own stay solid.
- Art: `python tools/import_pets.py --packs <folder with the pack zips and the dinosaur .rar>`
  rebuilds `content/sprites/pets/` (the mega pack is read from its zip, which has 73k files;
  dinosaurs and mega-pack animals: every other frame, 8 a row, rows E SE S SW W NW
  N NE; read lazily by the client). Headless check: `--station pets`. Tests: `kernel/tests/pets.rs` and `shared/src/pet.rs`.

### 2026-12-10: safezone, hideout, bank, gold, shop and Market

- **Gold** is the one currency (coins), and it is the **account's**, not a character's. Players
  get gold only from the Market (other players), and later from real-money purchases and
  battle pass rewards. Monsters, pets and PvP kills pay **no gold to anyone** (residents
  included, round 6). The other gold sources: **25 gold a day** for logging in
  (`config::DAILY_GOLD`, `World::grant_daily`; the server pays each account once per UTC day per
  world on join, recorded in `data/<world>/daily.tsv`; residents get it once per day of
  uptime), and the **Gold Pouch** (`item::GOLD_POUCH`, id 209, slot `TOKEN` kind 1): any kill
  drops one 1 in `GOLD_POUCH_ODDS` (500,000), double-click mints 1-100 gold into the bank. Each
  account gets the 300 starting gold once (`World::forfeit_start_gold` on later characters).
  The counter is top-left of the view (small, no background); coins coming in float up as "+N".
- **Buying gold**: Esc > Shop (or "Buy gold" in the Shop stall) opens Purchase Gold, six
  packages from $5 to $100 (`town::GOLD_PACKS`). No payment backend yet: Buy sends
  `TR_BUY_GOLD` and the kernel's `Command::BuyGold` simply mints the gold into the bank,
  anywhere. Replace that with a real purchase check before any public test.
- **One purse per account** (characters, and so the purse, move to the world being played): when a character
  joins, the server moves its offline siblings' gold, bank chests and Market offers to it
  (`World::move_purse`, `Exchange::hand_over`, `server/src/game.rs` `join`). Nothing is minted,
  and saves did not change: the character that played last holds the purse. Deleting a
  character hands its purse to another of the account's characters. The character list shows
  the account's gold on every card.
- **Safezone**: the lobby is bigger (radius 14, `LOBBY_RADIUS`/`LOBBY_AT` in terrain.rs) with
  a sea moat so no coast can ever touch it, a garden ring, a fountain, and stations laid out in
  `shared/src/town.rs`: realm portal north, **Hideout** portal west, **Market** stall east,
  **Shop** stall south-west (stalls have no keeper), the smith's anvil north-west, and a free pad south-east (`town::PET_SITTER`; the Pet Sitter itself is in the Hideout).
  Stand at a station and press Space. Names over stations are small white text with a black
  outline (`Art::tag`). The Market and Shop are keepers drawn by `trade::stall`.
- **Hideout**: the last dungeon pocket is never a dungeon; it is a walled room every player has
  to themselves (`terrain.hideout_slot()`): the server sends nobody inside it to anybody
  (`frame.rs`), so one room serves everyone. One **bank chest** at the top of the room
  (`town::CHESTS`): the bank starts at 8 slots (`World::vaults[ch]`, a Vec whose length is
  its size; full `Gear` values so enchantments survive) and grows 8 at a time up to 160, for
  500 gold (burned, `Command::VaultUpgrade`) or by using a **Bank Expansion** token
  (`item::BANK_EXPANSION`, id 206, slot `TOKEN`), which only bosses of tier 9+ drop, one kill
  in a million. The bank window is a scrolling 8-wide grid with a locked row at the end;
  items move by dragging between it and the sidebar inventory (`ui::Hud::drop_zone` /
  `Act::ToBank`, `Trade::pack_hover`), or within it (`VaultSwap`). Materials stack in the bank
  as in the pack: F or a drop with no slot fills existing stacks first, a stack dropped on one of
  the same joins it as far as there is room (`Command::Vault { into_bank }`, `TR_VAULT` qty 1 =
  into the bank). Toolbar: search box (takes the keyboard like chat, `Trade::keys`), category
  filters All/Gear/Keys/Materials/Other (client-side view of matching slots) and Sort
  (`Command::VaultSort`, `item::bank_order`: merged material stacks, then gear by slot, kind,
  best tier first). Double-click takes one
  out. A `Vault` slot or pack of 255 means "the first free one". Old saves with 48 slots keep
  48. R or the way out takes you back to the lobby.
- **Shop** (Pocket Dim stall only; walking away closes it; Esc > Shop is only Purchase Gold):
  Austin (2026-12-11) wants every item in it. `town::shop_catalogue` = health/mana potions,
  tinctures, every weapon/ability/armour/ring of every tier for every class (plain; a "My
  class / All classes" toggle), every non-legendary dungeon key, and the Bank Expansion (not
  the Gold Pouch, eggs or materials). `town::shop_cost`: gear and rings 2x their plain worth,
  keys 1.5x, potions 25, tinctures 120, bank expansion 750. Always above the Market default.
  `Command::ShopBuy { code, qty }` (`TR_SHOP_BUY` with `code`, protocol 35); consumables by
  up to 100 (quick slots, then pack). Never buys anything back.
- **Consumables stack in the bank** up to 99 a slot (`item::bank_stack`, `stack_id_into`; the
  count is the same top byte as materials). Out of the bank a consumable stack comes apart:
  quick slots first (`quick_give`), then one per free pack slot; the rest stays banked.
- **Market** (`kernel/src/exchange.rs`), after OSRS's Grand Exchange: 12 offer slots (Austin 2026-12-11; no board in the window), buy/sell
  offers matched best price first, oldest first, always at the price of the offer that was
  there first; your own offers match each other too; escrow taken on placing; offers keep
  trading while you are offline; takings and change wait in the slot until you Collect; Abort
  hands back the rest. Sellers pay 2% tax per item, rounded down (under 50 gold pays none,
  capped at 5M), and it is burned: the gold sink. herbs/ore/essence/health potions are
  stackables (`town::STACKABLE`). The board ("Recent sales") lists only what has sold, with
  guide price, last sale price and volume.
- **Market rework (2026-12-11, Austin, protocol 33)**: gear is listed **plain**: rarity and
  enchantments are wiped when listed (`town::plain`, `item::plain_gear` keeps only the base id
  and weapon variant), so one listing per item; selling takes the clicked item first, then
  the plainest. **Guide price** per thing (`Exchange::guides`, `World::guide`): seeded at its
  default worth on first offer, each trade pulls it 1/10 toward the price (max 5%), and every
  5 minutes (`GUIDE_DRIFT_EVERY`) `Exchange::drift` moves it up to 2% toward the side with
  more waiting (demand vs stock) and 1/50 back toward the default, clamped to 1/4..4x. Price
  buttons -5% / Guide / +5% use it; residents ask around it. **Buy limits** per character per
  thing per 4 hours (`town::buy_limit`: gear 8, keys 25, eggs 10, materials 2,000...; counted
  on placing, aborts give back the unbought part; `Exchange::bought`). **Paused offers**:
  visitors offline 3 days (`OFFERS_PAUSE_AFTER`, `World::away_since`) have offers skipped by
  matching until they log in (`Exchange::set_paused`, re-matches on return). **Sell by
  clicking** a pack item while the Market is open (`ui::Act::Sell`, `Trade::sell_from_pack`).
  Saved across restarts: guide prices in `data/<world>/guides.tsv` (`World::guides_text`),
  and per character a `market=` field (`World::market_field`: unix time they went offline;
  buy-limit counts with their window start in unix seconds), so time away and limit windows
  keep counting while the server is down.
- **Residents on the Market** (Austin's rule): residents are the world's civilization and
  bring goods to market; players buy and sell there. Residents never buy ANYTHING (2026-12-12:
  the kernel refuses a resident's buy offer; `enter_trade` only sells surplus materials and
  potions, `trade_goods` loot and eggs, all at the guide price). Residents never buy gear: they wear the
  best of their realm loot (`World::wear_best_from_pack`) and keep realm drops they can't use
  in their pack (dungeon drops are left alone). Each town visit (`Command::CancelOrders`
  -> `World::settle_offers`) stops and collects their offers, then `Brain::enter_trade`
  places new ones: herbs/ore/essence/potions both ways (`Command::Place` now goes to the
  Market; the old resident-only `market.rs` book is unused), and `Brain::trade_goods` sells
  pack loot, keys, tokens and pet eggs at what each last sold for, else `town::default_price`.
  Residents find pet eggs now, to sell. Potion bids stay under the shop's price.
- **Default prices** (`town::default_price`): stackables `STACK_PRICES` (herb 5, ore 10,
  essence 50, potion 20), weapons by tier `WEAPON_PRICES` (40 to 15,000; abilities and armour
  4/5 of that), rings `RING_PRICES`, times `RARITY_PRICE_PCT`, x2 for a unique; keys by dungeon (`town::key_price`: 100 x tier^2, x1.5 when monsters
  never drop that dungeon's portal; `town::price_in`), pouch 60, bank token 50,000, eggs 4/5 of the Pet Sitter's price. Shop prices stay above these; shop keys ask
  1.5x the key's worth (`town::shop_price`): Wolf Den 400 worth / 600 shop, Goblin Warren 900,
  Orc Stronghold 1350, Renegade Keep 2400 / 3600, Demon Pit 2500.
- **Key icons by difficulty**: `Key/0` rusty iron (dungeon tier 1-2), `Key/1` silver (3-4),
  `Key/2` jewelled gold (5+), from Austin's Icons pack (icon17-19); `pouch` is the gold loot bag
  at 2x (`tools/make_props.py`, client `assets::icon_key`).
- **Pet eggs on the Market**: code `town::egg_code(rarity)` (`STACKABLE | 16 + rarity`);
  selling takes eggs of that rarity from the basket, collecting puts them back (up to
  `MAX_EGGS`), with a fresh look. Market "Eggs" tab.
- The server samples the board's revision once a second (`Tracker::board_seen`), so resident
  trading doesn't resend S_TRADE every tick.
- Wire: `C_TRADE` (16 bytes, `protocol/src/trade.rs`) for every bank/shop/market request
  (op 3, selling to the shop, is retired); `S_TRADE` (bank, chests, offers, a quote and the
  board) sent only in a safe place and only when it changes. Saves gain `vault=` and
  `offers=` fields.
- Tests: `hideout_bank_shop_and_exchange` (kernel, with the gold audit on every step: shop,
  chests, trades, buying your own listing, moving a purse), exchange unit tests,
  `the_hideout_is_private_and_trade_state_stays_in_town` (server). Headless:
  `lotl --headless --station shop|market|bank|stalls ...` walks there and opens it
  (`stalls` just stands back to look).

### 2026-12-10: art, effects, interface and five new classes

- **Item icons** are pixel art: `content/sprites/items/icons.png` + `index.json`, built by
  `tools/make_props.py --src <unpacked packs>` from the Swordtember sword sheets, the Staffs,
  Bow & Crossbow, Shield & Amulet, Icons, All Potions and Coins packs. The client looks an item
  up by `assets::icon_key` ("Sword/3", "Riot Shield/0", "Ring/2", "potion-hp") and falls back
  to the old painted icon when a key has no art (rifles, grenades, armour, quivers, revolvers,
  batons: no art yet). Spare art sits in the sheet for later: "sword-extra/N", "staff-extra/N",
  "bow-extra/N", "crossbow/N", "amulet/N", "coin", "scroll", "gem".
- **Props** (`content/sprites/props`, drawn by `client/src/props.rs`, all made by the script):
  loot bags (now Austin's ten bags, see "Shared loot and XP" below; `render::bag_kind`
  picks one from the best tier and rarity inside), a chest (closed/open), coin piles, a stone
  portal ring with an animated vortex tinted per portal, a warp beam and potion sparkles.
  Pixel art is kept at whole-pixel multiples and resized as drawn, so zoom costs nothing.
- **Effects** (`client/src/vfx.rs`): a beam lifts away and comes down whenever anyone teleports
  (portal, recall, respawn: detected client-side as a jump of 3+ tiles); sparkles when a potion
  is drunk. Anything can push a `Vfx`.
- **Interface skin** (`content/sprites/ui`, `client/src/skin.rs`): nine-slice bronze-trimmed
  panels, boxes, slots (plain/hot/loot), buttons (plain/hot/off) and bars (lit top, ticks).
  Use `skin::panel`, `skin::boxed`, `skin::slot`, `skin::get().bar(...)`.
- **Bosses** drawn ~30% smaller (skin `scale` in skins.json) with hit radii to match.
- **Projectile art** for the rifle, grenade and the new classes' shots.
- **Herosmith skins** imported (`tools/import_art.py`, packs `hs_knights`, `hs_survivors`,
  `hs_zombies`): five class skins and ten zombies (zombie-shambler, -nurse, -officer, -jogger,
  -hazmat, -bloater, -clown, -butcher, -brute, -hulk) for enemies.
- **Eight playable classes.** Slot 0 (the unplayable Priest) is now the **Paladin** (holy blade
  that throws light, Mend heals all nearby, plate). New: **Gunslinger** (4: two revolver rounds a
  pull, Fan the Hammer), **Death Knight** (5: greatsword cleave that passes through, Soul Reap
  ring that heals), **Hunter** (6, was Arbalest: heavy piercing bolts, Bolt Storm), **Riot Officer** (7:
  baton, stunning Shield Charge, highest HP/DEF). Their weapons and abilities are item ids
  142-205 (16 per class). The wire carries 3 class bits (others' aim is now 64ths of a turn).
  The new-character screen is a 4x2 portrait grid with a detail panel.

### 2026-12-10: playtest follow-up (art and interface)

- **Paladin skin** is the Herosmith *sun-knight*: the old *paladin* art holds its tower shield
  sideways in several directions (it is drawn that way in the pack). Re-run `import_art.py
  --only chars --skin class-paladin` then `pin_feet.py --skin class-paladin` after any change.
- **Gun and armour icons** from the second uploads (Deymoons Pixel Guns, Rezok magazines,
  CyberSausage 20set chest armour; unpack them into the same `--src` folder as the first ones):
  "Rifle/0..6", "Revolver/0..6" (pistols at 2x), "Speedloader/0..6", "Robe/0..6", "Plate/0..6",
  "Leather/0..6". Icon cells are now 44 px so a rifle fits at 1x; 32 px icons sit centred.
  Gun art gets its darks lifted and a dark outline (`pop` in the script) to read on slots.
  Still painted: Grenade, Quiver, Bolt Case and Baton.
- **World names** (portals, stations, monsters, Hideout, anvil, Pet Sitter) use `Art::tag`:
  `assets/font-tag.bin` (DejaVu Sans Bold 10, hard pixels, `bake_font.py --mono`) in white with
  a 1 px black outline (`Canvas::outlined`). Floating damage numbers keep the body font.
- **Market and Shop keepers**: see the UI overhaul notes (the stalls are retired).
- **Cursors** (`client/src/cursor.rs`, art `content/sprites/ui/cursors.png` + `cursors.json`):
  White cross (default), Gold cross, Green cross, Blue ring, Red dot, Arrow, or the system's.
  Picked in Settings, saved as `cursor=` in settings.cfg. The game draws it last each frame and
  hides the Windows cursor over the window (WM_SETCURSOR) while it does.
- **Attack effects** (`vfx.rs` kinds Impact, Muzzle, Cast; drawn by `render::combat_flash` over
  the bullets): a muzzle flash for guns (shots whose id ends in "-round"), a ring for other
  attacks (other players: muzzle flashes only, no impacts), and a flash with a glint, a ring and falling spark streaks wherever a bullet stops
  (enemy bullets only when they strike near you). Every bullet but slashes and blobs gets a
  soft glow and a short fading trail. Headless `--busiest` now also counts these flashes.
- **Shots from the weapon's tip** (2026-12-10, Austin): bullets are sorted in among the
  characters by where they are on the ground (`Draw::Bullet` in `render::world`), so a shot
  going away from the camera passes behind its shooter. Players' shots draw at chest height
  (`CHEST`, 0.32 tiles above the body's middle) and only show once outside an ellipse round the
  shooter (past the tip by half a tracer; further down the screen, so a shot at the camera does
  not cross the legs). Muzzle flashes sit at the tip (`render::muzzle`) and are sorted too.
  Visual only: the server's bullet paths and hits are unchanged.

### 2026-12-10: loot tables and enemy attack audit

- **Loot table** (`item::drop_for`, `gear_tier_for`, `GEAR_DROP_PCT`, `POTION_DROP_PCT`):
  gear tier climbs over the ten rings (T0 rings 1-2, T1 3, T2 4-5, T3 6, T4 7-8, T5 9, T6 10),
  with 25% one lower and 10% one higher. Gear drops 5% of kills in ring 1 rising to 11% in
  ring 10; potions 6-9%; dungeons x1.5. Bosses: one piece always, a second 50%, a potion,
  and +1 tier with better rarity. 40% of gear is for the killer's class. Slots: weapon 35,
  armour 30, ability 20, ring 15. Nobody gets gold from monsters.
- **Attack audit** (`content/enemies.json`, script logic in the commit message): every
  aimed fan either is narrow enough to step out of (under 2.2 tiles wide at 4 tiles) or
  leaves 1.1-tile gaps between bullets at 4 tiles; rings are capped so gaps stay 1.1 tiles;
  bullets per second capped at 8 per ordinary enemy and 40 per boss phase. Hit radii cut:
  great-orb 0.5, spore-cloud 0.55, boulder and claw 0.45.

### 2026-12-10: loot themes, lore item names, final-boss table

- **Loot themes** (`item::LOOT_THEMES`, `LOOT_BIAS`, `loot_theme_for`; `MonsterDef::loot`):
  each enemy has one, from an optional `"loot"` in enemies.json or guessed from words in its
  id (wolf/hyena/grizzly/troll... see the table). any, beast (armour and rings, Archer and
  Hunter), greenskin (blades and plate, Knight/Death Knight/Paladin), renegade (guns, Soldier/
  Gunslinger/Riot Officer), undead (Death Knight/Paladin/Riot Officer/Soldier), demon (relics
  and rings, Death Knight/Paladin), arcane (rings and abilities). The killer's class still gets
  40%; of the rest, two in three go to the theme's classes. New enemies need no field if their
  id says what they are ("skeleton-...", "troll-...", "hyena-...").
- **Names** (`WEAPON_NAMES`, `ABILITY_NAMES`, `ARMOR_NAMES`, by family and tier): real
  historical names where they exist (Gladius, Longsword, Brown Bess-era muskets to assault
  rifles, Brigandine, Milanese Plate, Mills Bomb, Kapala...), lore names only where history
  has none (the eighth tier, unused for now). Rings Bronze/Silver/Gold/Signet; Healing and
  Mana Draughts. Names only: icons go by `kind_name` and tier, saves by id.
- **Final boss** (`item::drop_final_boss(for_class, r) -> [Gear; 3]`): for the realm-close
  dungeon's last boss. All top tier: one for the killer's class (Rare or better, Legendary
  half the time), one for any class (Uncommon+), one more for the killer's class (Uncommon+).
- **Equipment families** (`item::WEAPON_FAMILY`, `ABILITY_FAMILY`, `ARMOR_FAMILY`,
  `Item::wearers`): as in RotMG, item kinds are families and classes pick one per slot.
  Plate is shared by Paladin, Knight, Death Knight and Riot Officer; leather by Soldier,
  Archer, Gunslinger and Hunter. Weapons and abilities are one family per class for now.
  A new class shares gear by pointing at an existing family (no new ids); `fits`, drops and
  the tooltip ("For: ..." / "Also worn by: ...") follow automatically.
- **Four quick slots** (`QUICK_SLOTS = 4`, protocol 17): F health, V mana, G Tincture of
  Fury (+25% damage for 8 s), B Tincture of Warding (-30% damage taken for 8 s); RotMG's
  tinctures/effusions. Ids `FURY_TINCTURE`/`WARD_TINCTURE` (207, 208, potion kinds 2-3),
  `item::quick_item(q)`; kernel `Character::tinctures` and `buff` (ticks left),
  `Command::UseTincture`, inputs `IN_FURY`/`IN_WARD`; saved as `tinct=`. S_INV carries four
  counts and the seconds each tincture has left (`INV_HEAD` 75); the client pulses a ring in
  the tincture's colour while it lasts. Loot: 1 in 20 potion drops is Fury, 1 in 20 Warding
  from ring 4 (`potion_drop`). Residents ignore tinctures for now.

### 2026-12-10: merged inventory, cleaner view

- **Side panel:** three tabs now (Inventory, Stats, Social). Inventory shows the four worn
  slots on top, the pack under a hairline, then loot underfoot, all centred. The weapon and
  ability numbers moved to the bottom of Stats. Quick slots are drawn for
  `item::QUICK_SLOTS` (centred, keys F V G B); raise that and `Game::quick` to add slots.
- **R:** the bottom-left lobby hint is gone. The Wilderness banner says "R - Teleport to
  Safety" (with seconds while in combat), and all keys are listed under Esc > Settings >
  Controls (headless `--menu controls`).

### 2026-12-10: friends, whispers, chat bubbles, portals, small tabs

- **Friends** (Social tab; `server/src/social.rs`, protocol 15): add with the Add button (it
  opens the chat line with `/add `) or by typing `/add name` / `/del name`. Each friend shows
  Here, the world they are on, or Offline. Click a friend to whisper; right-click for
  Message, Teleport to (same world: `/tp name`), Hop to (other world: signs in there,
  enters as a character of the same class or the highest level one, then `/tp`s to the
  friend) and Remove. Teleport (`Command::TeleportTo`, checks in `World::teleport_check`):
  friends only, to someone out in an open realm, not from inside a dungeon nor mid-fight in
  the Wilderness, once every 10 s (server-side cooldown).
- **Whispers:** `/w name text` (also `/msg`, `/t`), pink in the chat box. Worlds on one
  machine share the accounts folder (where `users.tsv` is) and use files there:
  `friends/<account>.txt`, `presence/<world>.tsv` (who is on, rewritten every 3 s) and
  `mail/<world>/*.msg` (cross-world whispers, read twice a second). Worlds on other machines
  can't see each other's players.
- **Wire:** `S_CHAT` = kind (world / whisper from / whisper to / notice), class, speaker id,
  name, text. `S_FRIENDS` = the list, sent when it changes. Lines meant for one player sit in
  the same `ChatLog` with a recipient; a connection gets only its own (and none from before
  it joined). The world's news uses kind notice.
- **Chat bubbles:** what a player says floats over them for 6 s, small and see-through
  (`render::bubbles`). Settings `chat_bubbles=` turns them off.
- **Portals:** Austin's sheets (`Portals/*_Portal_Sprite_Sheet.png` under make_props'
  `--src`): green for the realm gate and the way out of a dungeon, purple for the hideout, a
  white copy tinted per dungeon (`props::Portal`). Only the idle row is used; rows 2 and 3
  (opening, closing) are unused so far. Headless `--station gate` looks at the realm gate.
- **Tabs:** 38 x 32 buttons with 26 px icons drawn at 1x (backpack, the armour pack's iron
  helm, bars, two people); the open tab's name sits beside them.
- Right-click over the side panel no longer fires the ability. Headless `--say "a||b"` sends
  several lines a second apart.

### 2026-12-10: side-panel tabs, chat, spell effects

- **Side panel tabs** (`ui::Tab`, icons `content/sprites/ui/tabs.png` from make_props):
  Inventory (pack + loot underfoot), Equipment (worn slots, what they are, weapon summary),
  Stats (each stat explained, gear bonus in brackets), Social (friends/clans placeholder and
  who has been talking). Minimap, name, bars, ability and potion slots stay on every tab.
  Stepping onto loot opens Inventory; dragging an item over a tab opens it (OSRS-style).
- **Chat** (`client/src/chat.rs`, `protocol/src/chat.rs`, protocol 12): Enter opens a line,
  Enter sends, Esc cancels; while typing, keys go only to chat. `C_CHAT` text is cleaned and
  rate-limited (one line per 0.8 s) in the network worker, named by the game thread, and kept
  in `Shared::chat` (last 64 lines, numbered); each connection is sent lines it hasn't had,
  joiners get the last 8. World-wide for now (no local/party/whisper channels yet). The box
  fades old lines, the wheel over it scrolls. Profanity filter: client-side (`chat::mask`),
  toggle in Settings (`chat_filter=`, on by default).
- **Spell bursts** (`props::BURSTS`, from the Pixel Holy Effects and Dark Spells packs):
  holy nova + heal on any Mend (heal volley), holy shield on Shield Bash / Shield Charge
  (shot `shield-wave`), dark burst on Soul Reap (`spell-spark`), smite where a holy bolt
  lands, a pillar of light (Heavens Fury) when you level up. Enemy frost shards, bile, sand
  spit and wisps use the new Fires pack balls (`fx/IceBall`, `PoisonBall`, `FireBall2`,
  `ShadowBall`).

### 2026-12-10: the Abyss as one long dungeon, the realm collapsing, Pocket Dim

- **The lobby is now called Pocket Dim** in everything a player sees (UI, tile names). The code
  still says "lobby"/"town" (`in_lobby`, `town.rs`).
- **The Abyss is one great pocket**, slot `terrain::ABYSS` (0), across the first rows of the
  dungeon strip (`Terrain::abyss_rows`: a fifth of the rows, up to five; about 168 x 296 tiles on
  a full world). Ordinary dungeons use the slots after it; the hideout is still the last.
  `Terrain::carve_abyss` digs rows of chambers that snake back and forth from the entrance hall at
  the bottom to the throne room at the top, joined by corridors seven wide, in three stages (the
  legendary chain Gate, Halls of Cinder, Hollow Throne). `Pocket` gained `size`, `stages` (minion
  ranges into `homes`; the Abyss's stage bosses stand at `homes[end]`) and `path` (the way
  through; `Pocket::onward` says where to walk next). `Instance` gained `count` (monsters in it).
  The Abyss holds 60 minions a stage plus the two stage bosses and Malgrath on the throne. Stage
  bosses close nothing; Malgrath's death rewards every player inside and the realm reopens
  `CLEARED_SECS` later. The Abyss lasts `REALM_SHUT_SECS` at most.
- **Everyone is dragged in**: `close_realm` moves every online character in the realm, players
  and residents alike, into the one Abyss, spread over the entrance hall. Residents in any
  dungeon fight what is within 9 tiles and otherwise follow `Pocket::onward` (brain.rs), so the
  realm's population marches through it like players would.
- **The portal closes**: from the moment the realm starts collapsing until it reopens,
  EnterRealm from Pocket Dim takes nobody, residents included (`Senses::realm_open`; residents
  wait about Pocket Dim). The client draws no realm portal then, only "Realm of X - collapsed".
- **No chat spam**: `World::news` is gone. The realm's state goes out after the portals in the
  once-a-second S_PORTALS message (`World::realm_status`, `REALM_BYTES`: elites slain, elites
  needed, seconds to collapse, shut). The minimap corner shows "Elites 3/8", "Collapsing 12 s" or
  "Realm collapsed" (not shown in dungeons); in the Abyss the place name follows your stage.
- **Worlds per server**: `worlds.cfg` lists the realm worlds the server runs (World 1 and World 2
  now); add or remove lines to keep 1 to 3. Pocket Dim, the hideout and dungeons are inside each
  world and don't count.
- Props no longer draw over a character standing in front of them: everything that stands sorts
  by where its feet touch the ground (render.rs).
- Tests: `the_realm_closes_into_the_abyss` (kernel), `the_abyss_is_one_long_dungeon` (terrain).
  Protocol 18.

### 2026-12-10: 150 per world, elites in every ring, bots respect walls

- **A world holds at most 150 characters**, players and residents together
  (`config::MAX_SEATS`; the server clamps `--seats` and worlds.cfg to it). World 1 has 150
  seats, World 2 100. The realm is sized for that: `TILES_PER_ROOT_SEAT` 80 (150 seats: a
  960-tile island).
- **More to fight**: `CAMP_AREA` 2000 -> 1200 (about 4,100 monsters at 150 seats), and boss
  lairs (elites) in every ring: 2 + ring of them on a full-sized realm (3 in ring 1, 12 in
  ring 10; 75 in all). Small test realms keep a few.
- **Residents only target what they can see**: `Terrain::line_open` from them to the monster,
  in the realm and in dungeons, and they drop a target that goes behind a wall.

### 2026-12-10: three realms per world, 200 slots, a longer realm, the Abyss as boss arenas

- **Slots**: a world runs `--seats` residents (150 max, `config::MAX_SEATS`) and has
  `FREE_SLOTS` (300) more for players, 450 in all (three full realms). The first 300 players join without touching
  the residents; every player beyond that takes a resident's place, and gets it back on logout
  (`seats.rs`).
- **Up to three realms** (`terrain::REALMS`): three islands with their own seeds
  (`realm_seed`, realm 0 keeps the world seed), side by side (`realm_origin`, `REALM_GAP` 64
  ocean between). Pocket Dim sits off realm 0 and shows one portal per open realm
  (`realm_portal(k)`), labelled "Name 54/150". A realm opens when every earlier open one has
  `REALM_CAP` (150) characters in it, or when the residents need it (`RESIDENT_SHARE`, 75 per
  realm, so 150 residents keep two realms up, each half bots); an empty extra realm closes after `REALM_IDLE_SECS` (120).
  Residents pick the nearest realm with room (`World::realm_for_resident`) and only hunt camps
  in the realm they are in. Camps, lairs, dungeon sites and roamers are per realm.
- **A realm lasts much longer**: it collapses after `ELITES_TO_CLOSE` (20) lair bosses from
  ring `ELITE_RING` (2) outward, counted per realm. With residents alone that took about 45 to
  60 minutes in the probe.
- **Fewer bots per enemy**: the island stays 960 tiles per realm, but bots spread across up to
  realms (75 residents at most in each), and roamers come in larger packs out in the harder rings.
- **The Abyss** (`shared/src/abyss.rs`, one per realm: pocket slots 0..REALMS) is three set-piece
  stages instead of one snake tunnel: (1) an entrance hall, a lava-cracked courtyard and
  Vorthak's round pillared arena; (2) two pillared halls split by a lava river with three
  bridges, then Drakhar's square arena; (3) an ash cavern with spires and fissures and
  Malgrath's throne room. Each stage has 56 demons and 4 elites (world.json dungeon `elites`:
  Cinder Matriarch, Ur'Khal the Pit Fiend, Brimstone Colossus, Herald of the Void, all new in
  enemies.json/skins.json). The arenas are sealed by gate walls (`Pocket::gates`) that open
  when the stage boss dies (`Terrain::set_gate`; the gate bits go to clients in the realm
  state, `REALM_STATE` 6 bytes per realm). See the layout with
  `cargo run --release -p lw-shared --example abyss_map -- SEED out.ppm`.
- **Towns** no longer stamp a regular street grid over the outer rings: they come in
  noise-shaped patches with warped, broken streets (zones.rs).
- Pocket bosses' rooms are `DUNGEON_ROOM_HALF` (14 tiles); realm lairs keep `LAIR_HALF`.
- Tests: `a_full_realm_opens_the_next`, `the_realm_closes_into_the_abyss` (kernel),
  `three_realms_side_by_side`, `the_abyss_is_one_long_dungeon` (terrain),
  `realm_state_matches_the_wire` (server). Protocol 19. `LOTL_CLOSE_REALM=N` collapses every
  open realm.

### 2026-12-10: residents raid lairs in parties, stop idling in Pocket Dim, softer outer rings

- **Parties**: every 5 seconds the director (`Director::form_parties`) looks at each living
  lair boss and gathers residents hunting within `PARTY_REACH` (48 tiles), level within 3 of
  the ring, into a party of `PARTY_MIN` (5) to `PARTY_MAX` (10). The party gathers outside the
  lair room, goes in together once 5 are there (or someone is already fighting inside), and
  breaks up when the boss dies, after `PARTY_WAIT_SECS` (150), or when members head home
  (`Brain::raid`). Alone, residents leave lair monsters be (`MonsterView::lair`) and don't pick
  boss camps as hunting grounds.
- **No more crowds in Pocket Dim**: residents turned back at once when they carried ore saved
  for their next upgrade (errands were due on the whole load). Errands now count only what was
  gathered since stepping through the portal (`Brain::left_with`). About 20 of 150 residents
  are in Pocket Dim at a time now (banking, trading), not 80.
- **Realm collapse**: with parties killing bosses, `ELITES_TO_CLOSE` is 90 (ring 2 out), about
  40 to 45 minutes with residents alone.
- **Monster health** past ring 5 grows by 150 a ring, not 300 (ring 7: 1,350 not 1,650; ring
  10: 1,800 not 2,550), and their Defence by 1 a ring, not 2.
- Test: `residents_hunt_and_raid_lairs_in_parties`.

### 2026-12-10: roads are faster

- Players and residents move 18% faster on ROAD tiles (was 1.5x; Austin found it too fast, protocol 27) (realm roads and town streets):
  `terrain::walk_step` (`ROAD_SPEED_PCT` 118), used by the kernel, the server and the client's
  prediction. Monsters still use `move_step` and don't speed up. Protocol 24.
- Parties: a resident that logs off or outwaits `PARTY_WAIT_SECS` leaves its party at the next
  gathering pass, and dead members still count, so a party never grows past 10.
- Test: `roads_are_faster_for_characters` (terrain).

### 2026-12-11: bigger boss lairs, themed dungeons

- **Lairs** (the realm's elites) are 29 tiles across, not 15 (`terrain::LAIR_SIDE`), so there
  is room to dodge before the boss gives up on you. Doorways are 5 wide; eight pillars stand
  round an open middle; the floor follows the region (ash with fire pits in a hellscape, snow in
  the frostlands, sand in the dunes, concrete in ruined towns, stone elsewhere), and the realm's
  scenery grows inside. The first ring is narrow beside the glade, so it can hold just one.
- **Dungeons are laid out for their enemies** (`shared/src/dens.rs`, world.json dungeon
  `style`): `den` (Wolf Den: rough cave chambers and a great den with boulders, bones and skull
  piles everywhere), `warren` (Goblin Warren: a burrow maze with loops and dead ends, a low hall
  held up by earth pillars), `fort` (Orc Stronghold: gate yard, palisaded courtyard with barracks
  huts, a pillared warlord's hall), `keep` (Renegade Keep: concrete corridor, offices with crates,
  barricaded command hall), `pit` (Demon Pit: an ash ledge round a lava well, fire cracks, an
  arena with burning pools). Each has its scenery (`decor/index.json` themes `dungeon-<style>`;
  tools/import_decor.py makes them); the Abyss uses the pit's. A dungeon with no style keeps the
  old cave. `Terrain::carve_styled` is what the server and client carve with;
  `Pocket::style` says which. See them all: `cargo run --release -p lw-shared --example dens_map
  -- SEED out.ppm`.
- Testing aids: `LOTL_KEY=<dungeon id>` on the server swaps a key to that dungeon into the
  pack at login (then `lotl --headless --dungeon`); `LOTL_LANDING` now only moves players, so
  residents don't die in a far lair and crowd Pocket Dim during a test.
- Tests: `every_style_is_sound` (dens), `styled_dungeons_walk_through_and_lairs_fit`
  (terrain). Protocol 25.

### UI overhaul (2026-12-11, protocol 32)
- Pack is 20 slots (5 rows): `item::PACK_SLOTS` 20, `AT_BAG` 24, `AT_QUICK` 32; S_INV carries
  pack[20]. Old saves load (missing slots empty). Pack keys 13-20 start unbound.
- Sidebar (`ui::SIDEBAR` 290): framed minimap (no footer or coordinates, Austin) with a header: place
  name left, realm elites "Elites n/90" (or collapse countdown) right; area name and danger
  ring over the map's bottom-left corner. HP/MP/XP bars, full-width icon tabs (no header strips), 56 px slots.
  Item icons are cropped to their art and scaled to 44 px (`assets::fit_icon`, `ICON_FIT`).
  Minimap: tiny pixel icons (`ui::mini_icon`: elite skulls, dungeon portals, the realm gate,
  Pocket Dim's stations) with a name tooltip on hover. Settings > Camera: Centred or Offset
  ahead (you stand 22% of the screen low; `Settings::offset_cam`, headless `--offset-cam`).
  Quick slots: 3 (`item::QUICK_SLOTS`, Austin; keys C V G), a small tab-sized row at the
  bottom of the sidebar; a 4th slot in an old save is dropped. Loot underfoot opens in a
  panel beside the sidebar; status chips sit at the bottom middle of the view.
  Minimap zoom: the wheel over it (`Hud::map_zoom`, 0.5-4 px a tile; headless `--map-zoom`).
  The Gear tab's character is drawn larger (`Atlas::draw_sized`).
  Stats tab: the character portrait, XP bar, stat rows with gems (hover explains).
- Frames: modern dark slate, no gold (Austin): `tools/make_props.py --ui-only`.
- Pocket Dim (redone after Austin's review): isometric voxel stations from
  `tools/make_stations.py`: the anvil alone (`props.anvil`), and the realm portal kept as
  the upright oval with a turning spiral (`portal-green`). No stalls and no fountain: the
  Market and Shop are Austin's stall-and-keeper pictures (`keeper-market`/`keeper-shop`
  props, imported by `tools/import_keeper.py`; `trade::KEEPERS` skins only if they are
  missing), 3.3 tiles tall, no $ over the Shop. The hideout entrance is Austin's bunker
  picture (`hideout-bunker`, `import_keeper.py <png> hideout`, `props.hideout`, "Hideout" tag
  over it; the old `cave-hideout` portal is the fallback). The Ascendant is the
  Herosmith seraph knight (`seraph-knight` skin, `prestige::SKIN`), no glow under him.
  Headless `--station hideout` looks at the entrance. The hideout entrance, Market and Shop
  are sorted with the characters (`Draw::Lobby`, `trade::lobby_places`), so someone behind a
  stall is drawn behind it. Minimap skulls show only living elites (`World::lair_alive`, a bit
  per camp after the realm state in `S_PORTALS`). Potions are fitted to 30 px (`POTION_FIT`),
  all four flasks from the same sheet art. The title portal is one picture turned every
  frame (`Canvas::blit_turned`).
- Bank and gear (2026-12-12, Austin): `TR_VAULT_WEAR` / `Command::VaultWear` swaps a bank slot
  with a worn slot (drag bank gear onto the Gear tab, or worn gear onto the bank). Dragging
  shows a see-through slot-sized square (`ui::drag_ghost`), green rim over a slot that takes
  the item, red over one that does not; carrying from the bank opens tabs under the mouse.
  Settings > Cursor size (50-250%, `cursor_size` in settings.cfg). Esc menu pages are compact:
  small font rows of 30 px, 28 px buttons, body-font headings.
- 2026-12-12 (Austin): Settings > Health bars (`render::BARS_*`, default yours and friends';
  enemies always). Other players' opacity fades their outline too. Materials and consumables
  stack to 999 (`item::STACK_MAX`; the size now sits at bit 40, `STACK_SHIFT`; bit 56 sizes from
  old saves still read). Bank has no gold line; crafting stations no material/gold line. Gear
  tab bonuses wrap. Stats tab shows prestige picks in purple beside the stat name. Austin disliked the stone-arch gates.
- Gear tab (`Tab::Gear`): equipment round the character; the Inventory tab is the pack only.
  Right-click any slot does what a double-click does (equip, swap, take off, take loot);
  item tooltips end with the right-click hint.
  Tab icons: Austin's pictures, cut by `tools/import_tab_icons.py` into 28 px cells (ui/tabs.png).
- Long text in windows: `textbox::draw` wraps lines into a box, scrolls with the wheel and
  shows a bar when they overflow (workshop item enchantments); short notes wrap with
  `workshop::hint`. Use these for any new window text rather than one-line `c.text`.
- Item icons: `ICON_FIT` 41 px in slots; windows scale them to their boxes (`trade::fit_k`);
  named icons (coin, potions) are unscaled (`Art::named_icon`). Bank slots show tier and
  rarity pips like the inventory.
- Main menu title: Austin's splash portal turning behind it (`tools/make_title_portal.py`
  -> `sprites/ui/title-portal.png`, `Art::title_portal`).
- Chat: closed it is only a "Press Enter to chat (N new)" box; Enter shows the lines.
- Names: the server sends S_NAMES (entity id to name; residents named from their seed,
  `social::resident_name`); the mouse over a character shows its name. `Game::ally` is real:
  friends draw solid with a green outline (`Look::glow`, also the red debuff pulse).
- Ignore list: `/ignore`, `/unignore`, the friends menu and the Social tab. Server keeps
  `ignore/<account>.txt`, drops whispers (also cross-world mail); the client hides world chat.
- The Pet Sitter is retired; the incubator alone (`pet::at_pets`).

### 2026-12-11: a way out where the boss falls; keys in Pocket Dim

- When a dungeon's boss dies (the Abyss's final boss included), a "Way out" portal opens three
  tiles north of where it fell, lasting until the instance closes. It leads back where the run
  began: the spot in the realm, or Pocket Dim for a dungeon opened there, or for the Abyss, or
  when the realm it was opened in has collapsed meanwhile (`World::apply`, EnterRealm). The
  entrance still works as before.
- Residents leave a dungeon once its boss is down (`Senses::way_out`), heading home to their
  errands, instead of standing about until it closes.
- Keys can be used in Pocket Dim (not the hideout, not inside a dungeon), to farm the keys you
  own; its portal stands where you used it, and Space there takes it rather than the realm portal.
- Tests: `keys_work_in_pocket_dim_and_the_way_out_leads_home`,
  `residents_leave_the_abyss_when_its_boss_falls`; `the_realm_closes_into_the_abyss` checks the
  throne's way out. Protocol 30.

## 8. Known issues and limits

- The Windows .exe files were cross-compiled on Linux and checked to need only standard Windows
  DLLs, but were not run on a Windows PC before shipping. Headless runs on Linux work.
- Only the Soldier shoots on the run with separate legs; other classes show the run while moving (see section 6).
- A character's class is 3 bits on the wire: eight class slots, all used. A ninth class needs a
  protocol change (see `char_bits` in protocol/src/lib.rs).
- Grenades, quivers, bolt cases and batons still use painted icons (no art in the packs yet).
- Enemy kinds are 5 bits on the wire: 32 per content pack at most (30 used as of 2026-12-10).
- No TLS: the login key crosses the network in the clear, and anyone who reads it can sign in to
  that account (not learn the password). Keep the server on a trusted network until there is TLS.
- The realm and residents are new every server start; only player characters are saved.
- The window is Windows-only (other systems: headless only). The renderer is software (CPU).
- Old saves of a Wizard character load as a Soldier (same slot, items renamed Staff -> Rifle).

## 9. Ideas for next steps

1. Play-test the new feel: Soldier balance (`class.rs`), XP pace (`config.rs`), monster spacing.
2. Re-export the other classes from Herosmith with Layers on for Soldier-style shooting on the run.
3. Icon art for grenades, quivers, bolt cases and batons (`tools/make_props.py` ICONS
   "Grenade/0..6", "Quiver/0..6", "Bolt Case/0..6", "Baton/0..6").
4. Accounts are done (2026-12-10). Next: TLS, a password change, buying more character slots.
5. Shop: decide the currency (gold, or a premium one) and what it sells (the planned tradeable
   skins), then fill the Shop page (`ui::menu`, `Page::Shop`).
6. Draw prefab places as raised isometric blocks again, purely visual (they no longer block).
7. Make the modern post-apocalyptic theme real: more Herosmith classes in the Soldier's style,
   enemies to match.
8. A GPU renderer (replace `crates/draw` only) when the art needs effects.

## 10. Rules worth knowing before changing things

- Read `docs/ENGINE-RULES.md`. The kernel must stay deterministic: integers only, no random
  number generator except the seeded `roll`/`mix`, no hash maps with random order, no clocks.
- Don't renumber items (`item.rs`): saves store item ids.
- Anything both server and client compute lives in `crates/shared`, so they can never disagree.
- After changing anything that affects rules or the wire, bump `PROTOCOL` in protocol/src/lib.rs.
- `cargo test --release` before and after; `bots` against a running server for performance.

### 2026-12-10: Divine items, enchantment categories, status effects (protocol 21)

- **Gear is u64** (protocol 20): bank slots, Market codes and trade messages too. The low
  32 bits keep the old layout (old saves and offers read unchanged; bit 31 stays the Market's
  `STACKABLE`); bit 32 is rarity's third bit, 33-44 the high kind bits, 45-51 enchantment 4.
- **Rarity** Common/Uncommon/Rare/Legendary/Divine = 0-4 enchantment slots. Divine rolls
  2% of normal drops that reach Legendary (6% bosses; final boss 25%/10%). A Divine weapon's
  fourth slot is its family's **awakened** signature (`AWAKENED_BASE + family`, a
  `Composite` of effects: Dawnbreak, Oathbound, Full Auto, Hail of Arrows, Dead Eye, Soul
  Harvest, Skewer, Crowd Control); the Smith's reroll keeps it.
- **Enchantments** (`item::ENCHANTS`, 72 kinds; never renumber) have a `Cat`: Single (flat
  stat), Pair (two stats, or a tradeoff), Weapon (damage or rate), Unique and Awakened (purple,
  one per item), Other. At most one of each but Other (`allowed`). New kinds: Dual, Tradeoff,
  Relative (% of gear's stat), Convert (part of one gear stat into another), StatMod (Attuned:
  abilities see more WIS), RegenHp/RegenMp, Xp, Loot, Inflict (on-hit status), OnAbility
  (status on cast), Composite (uniques Juggernaut, Glass Cannon, Bloodpact, Overcharged).
  `Mods::effects()` spreads composites; `Character::worn_sum` sums any effect over worn gear;
  Relative/Convert apply in `recompute`.
- **Status effects** (`shared/src/status.rs`, 20, RotMG-like): Armored, Berserk, Damaging,
  Energized, Healing, Speedy, Inspired, Invincible; Armor Broken, Bleeding, Cursed, Dazed,
  Exposed, Quiet, Sick, Silenced, Slowed, Stunned, Weak, Paralyzed. Characters and monsters
  carry `status: Statuses` (ticks left); the rules (`damage_taken`, `move_speed`, `fire`,
  `attack`, `far`, `can_fire`, `can_cast`) are shared so the client predicts with them from
  `SelfState::status` (snapshot head 48 bytes). Bosses are immune to stun, paralyze, slow and
  daze. Sources: class abilities (`Ability::on_self/on_allies/on_hit`), enemy attacks
  (`"inflict": "slowed", "inflict_secs": 2` in enemies.json; 35 enemies have one), weapon
  procs, tinctures (Fury = Damaging, Warding = Armored), and 2 s Invincible after any teleport
  (a jump from `last_pos`). HUD: a chip per status top left; red blink under 20% HP.
- Stats already follow RotMG's formulas (ATT 0.5 + ATT/50, DEF with a 10% floor, SPD, DEX,
  VIT, WIS); StatMod is WIS past 50 at 1% a point, raised by Attuned. No summons exist yet,
  so Summon Power waits for a summoner class.

### Free quick slots and key bindings (protocol 23)

- **Quick slots take any consumable** (Austin, 2026-12-10): `Character::quick: [(kind, count); 4]`,
  each stack up to `QUICK_MAX` (6), any kind in any slot. Drag a consumable onto a slot (empty
  or same kind); quick-to-quick drag merges or swaps; dragging out takes one as an item. A
  player starts with 5 health in slot 1 and 5 mana in slot 2.
- Health potions stay a ledgered good: for players `inv[POTION]` always equals the health
  potions across the quick slots (`quick_give`/`quick_take` keep it in step; callers mint or
  burn). Shop, brewing and Market deliveries fill quick slots first, then pack items
  (`potion_room`/`give_potions`); a potion item in the pack is not ledgered. Residents keep
  drinking from `inv[POTION]` and `mana_pots`; `Character::tinctures` is gone.
- `Command::UseQuick(q)` drinks what slot q holds; the IN_POTION/IN_MANA/IN_FURY/IN_WARD bits
  now mean quick slots 1-4. UsePotion/UseMana/UseTincture still drink by kind.
- `UseItem` on a pack slot: a consumable is drunk, gear that fits is equipped (the worn piece
  goes to that pack slot), keys and tokens as before.
- S_INV sends each quick slot as (kind u8, count u8) (same size). Saves: `quick=k:n,...`; older
  saves (`mana=`, `tinct=`, health in `mats`) are folded into slots in kind order
  (`Saved::quick_slots`), anything past four stacks of six is dropped.
- Client: `ui::Keys` (quick + 16 pack keys, Windows virtual-key codes) in `Settings`, saved as
  `quick_keys=`/`pack_keys=` in settings.cfg. Controls page: click a key, press the new one (a key
  bound elsewhere swaps over; movement/camera/Space/Esc/Enter/F3/R/T are reserved), Defaults
  button. Pack slots show their key in the corner.

### Materials are loot-bag items (protocol 23)

- Austin (2026-12-10): every drop lands in the loot bag. A player's herbs, ore and essence now
  drop as items (`item::MATERIAL`, ids `MATERIAL_ITEM` 215-217) into the bag where the monster
  fell, one stack per material per bag (`World::drop_material`). Residents still count theirs.
- Materials stack in the pack, up to `STACK_MAX` (99) a slot: the stack size is the top byte of
  the `Gear` (`STACK_SHIFT` 56; `item::material`, `stack_count`, `with_stack`, `stack_into`,
  `stack_out`, `stack_total`, `stack_room`). Dragging a stack onto the same material merges.
- For players `inv[HERB/ORE/ESSENCE]` always equals the pack stacks: `World::sync_stock` runs
  after every command and mints or burns the difference (pickup, dropping on the ground, the
  bank). Brewing, the Smith, Market sells, collects and refunds use `Character::take_stock`,
  `give_stock`, `stock_room`. Death halves them from the stacks. Old saves' counts become
  stacks in free pack slots on restore.
- Client: count in the slot's corner, painted herb and ore icons (essence uses "gem"), material
  stacks offered at the Market as the stackable good. Double-clicking a bag stack puts it on a
  pack stack with room first.


### Hard crowd control is rare and short (2026-12-10)

- Austin: Paralyzed came too often and lasted too long. Stunned, Paralyzed, Silenced and Dazed
  (`status::HARD`) from an enemy hit on a player now last at most 1 s (`HARD_MAX_X10`) and
  cannot land again for 10 s after (`HARD_GUARD_X10`, `Character::guard`), via
  `status::give_player`. Other effects refresh as before.
- enemies.json: no ordinary monster paralyzes or stuns any more (the Dune Stalker slows,
  the Iron Warden lost its first-phase stun). Only bosses' last phases do, 0.8 s: Iron Warden
  and Gatekeeper Vorthak stun, Drakhar (its slow great orbs) and Malgrath paralyze.

### Sound and music (2026-12-10)

- `crates/client/src/audio/`: `mod.rs` (API, `music.cfg`, the music `Director`), `mixer.rs`
  (music decks and effect voices mixed to 16-bit stereo at 48 kHz), `mp3.rs` + `mp3_tables.rs`
  (an MP3 decoder ported from minimp3, public domain; matches ffmpeg at ~122 dB SNR on all four
  tracks), `synth.rs` (placeholder effects made by code), `wav.rs` (.wav reader), `win32.rs`
  (one winmm `waveOut` stream, ~53 ms ahead). No crates and no system codecs. Headless runs and
  non-Windows builds are silent. `RUSTFLAGS="--cfg lw_wincheck" cargo check -p lw-client`
  type-checks `win32.rs` on Linux.
- First version played music through Windows MCI; on Austin's PC no music played, so MCI was
  dropped for the decoder above (2026-12-10).
- Music: `content/music/music.cfg` maps places to tracks (menu, lobby, hideout,
  `realm.<region>`, `dungeon.<id>`, `boss.<monster>`, `dungeon.<id>.boss`, `boss`; each falls back
  to a broader one; several tracks per place take turns). `main.rs::music_scene` decides the
  place each frame: a boss within 16 tiles (`audio::BOSS_NEAR`) starts fight music, which stays
  6 s after it is gone (`BOSS_LINGER`). Crossfades are equal-power: 1.2 s into a fight, 3.5 s
  out, 2.5 s otherwise. A faded-out track pauses and resumes where it was (4 kept). Files are
  read on a helper thread the first time. Austin's tracks: Lobby1 (menus, Pocket Dim,
  hideout), Loop1 (realm and dungeons), BossFight2 (superseded, see below).
- Effects: only the local player's own attack (`audio::attack(shot id, family shot id)`) and
  ability (`audio::cast`) in `Game::tick`, and button clicks (`ui::button`). Never other
  players, residents or monsters (Austin). Named by shot id; `content/sounds/<name>.wav`
  replaces a placeholder (`content/sounds/README.txt`). Austin: Paladin, Archer and Hunter
  use the Riot Officer's sounds (baton swing, forced by class in `Game::tick`; Shield Charge thump for Longshot and Bolt
  Storm); the Paladin's Mend is a soft low swell. Voice lines: `audio::voice(name)` plays
  `content/sounds/voice/<name>.wav` on the Voice channel (none yet).
- Volumes: Esc > Settings > Sound, five sliders (master, music, effects, interface, voice),
  saved in settings.cfg as `volume_*`. Defaults 100/70/30/30/80 (sliders are squared; Austin found 80/35 a bit loud); settings saved before `volume_set=3` get the new defaults. The first defaults (70/50) made music about -45 dB, which is why Austin heard none.
- Troubleshooting: `sound.log` beside the exe (rewritten each start) logs the device, every
  music change and a level line every 20 s; the F3 panel shows a live sound line.
  `LOTL_SOUND_WAV=file` runs the mixer with no device (any OS, headless too) and writes what it
  would have played, which is how the quiet-music bug was found.
- Preview the placeholders: `LOTL_SOUND_DUMP=dir cargo test --release -p lw-client dump_sounds
  -- --ignored` writes each as a .wav.

- 2026-12-12, Austin's full set (`music-voicelines.zip`) replaced every track: Lobby1-2 (menus,
  Pocket Dim, hideout), Loop1-2 (realm, dungeons), Elites1-2 (a boss-flagged monster within 16
  tiles out in a realm: lair and region bosses, `Scene::Elite`), Boss1-3 (any boss in a
  dungeon, the Abyss's included). A place with several tracks picks one at random, never the
  one it played last (`Director::last`). mp3 files carry album art in ID3; the decoder skips it.
- Voice lines in `content/sounds/voice/` (wav or mp3, decoded once at start), played by
  `main.rs::Announcer`: NewAccountIntro (a session that created the account, `Front::new_account`,
  once its character is in Pocket Dim; `audio::stop_voice` cuts it if they leave Pocket Dim in
  the first 17 s), 10ElitesKilled / 30Elites / 60ElitesKilled / 80ElitesKilled (your realm's
  elites-slain count reaching that, while you are in it), RealmClose (your realm starts
  collapsing), AbyssEntry (into an Abyss pocket), AbyssBossKilled (the abyss-throne boss dies,
  from `Game::slain`). Music dips to 40% while a voice line plays.

### Weapon projectile looks (`weapon_fx`, 2026-12-10)

- Austin: every weapon should be able to have its own projectile FX (by gun, tier and
  enchantment), RotMG-style, so reskinned drops are possible. world.json `weapon_fx` is an
  ordered list of rules `{ "weapon": "<family>", "tiers": [lo, hi]?, "enchant": "<name>"?,
  "shot": "<shot id>" }`; the first match wins (`Content::weapon_shot`, used by the kernel's
  fire and the client's prediction). A rule's shot must fly exactly like its family's own
  (speed, life_ticks, radius, path, pierce; `Content::link` refuses otherwise), so looks never
  change balance and the wire is unchanged.
- Shipped looks: rifles brass (T0-1) / plain tracer / green tracer (T4-5) / .50 (T6), pistols
  lead ball (T0-1) / plain / magnum (T5-6), bows ember arrows (T5-6); Crippling, Hexing and
  Rending guns fire frost, hex and rend rounds; awakened Full Auto, Dead Eye, Hail of Arrows
  and Skewer have their own. Tracer art: `make_tracer` in tools/make_props.py (fx/*Round.png).
- Other players' shots still draw their family's default (the client does not know what
  they wield); sending the look needs a byte in the entity record.
- Gun names now match their icons: rifles Martini-Henry, Winchester 1873, AK-47, IMI Galil,
  M4A1 Carbine, FN F2000, Barrett M82; pistols (family renamed from Revolver) Flintlock, S&W
  Model 3, Mauser C96, Luger P08, Colt M1911, .357 Magnum, Desert Eagle.
- Reskinned drops (`item::WEAPON_VARIANTS`, Gear bits 52-55 = `Mods.variant`): another gun
  of the same family and tier with its own name, icon (`Rifle/v1`..) and look (rule field
  `"variant": "<name>"`, listed first in weapon_fx). Same stats. One weapon drop in
  `VARIANT_ODDS` (8) is a variant where its tier has one; rerolls keep it, the Smith's upgrade
  makes the gun standard. Rifles: Karabiner 98k (T1), FAMAS (T3), SCAR-L (T4), HK417 (T5),
  AWP (T6); pistols: Flare Gun (T0), AP-9 (T4), Desert Eagle Mark XIX (T6). Never reorder a
  family's entries (saves store the index). Icons come from Austin's Gun pack 3/4,
  6PixelGuns and PixelGuns2 via `"fit"` in make_props ICONS.
- Grenades: Grenade/3-6 icons from free-guns-pixel-art; the Frag Grenade (and enemy bombs
  that throw `frag-shard`) plays `props::GRENADE_BLAST` where it lands (client game.rs),
  cut from the vfxsmith grenade sheet (MIT, frames 49-118).

### Hunter and shared greatswords (2026-12-10)

- Austin renamed the Arbalest class to Hunter (`class::HUNTER`; `ARBALEST` stays as an alias).
  Internal art ids (`class-arbalest` skin and folder) are unchanged.
- Paladins and Death Knights share greatswords (`WEAPON_FAMILY[0] = 5`). The Blade family no
  longer drops; `item::item` loads a saved blade (ids 1-7) as the greatsword of its tier.

### 2026-12-11: LotL.exe, the app icon, and the test server

- **Renamed:** the client binary is `lotl` (`cargo run --release --bin lotl`, headless `lotl --headless ...`)
  and ships as `LotL.exe`; the editor is `lotl-editor` / `LotL-editor.exe`. Packages are `release\LotL\` and
  `LotL-windows.zip`. The window is titled "Land of the Lost". The last username/world now save to
  `lotl.cfg` (an old `livingworld.cfg` is still read once).
- **Icon:** Austin's emblem is `assets/icon/lotl.png`. `python tools/make_icon.py` turns it into
  `lotl.ico` and `lotl.res`; `crates/winres.rs` (the build script of the client and the editor) links the
  `.res` into the Windows exe (MSVC: as is; MinGW: through `windres`, warns if missing). The window loads
  the same resource (id 1) for its title bar and taskbar icon.
- **Test server:** Hostinger VPS in Boston. `LotL/deploy/setup-vps.sh` sets it up once (user `lotl`,
  `/home/lotl/live`, systemd `lotl`, nginx for update files, firewall, backups).
  `.github/workflows/lotl-release.yml` (Run workflow) tests, builds and deploys the server.
  Cloud sessions cannot SSH out, so the VPS is only changed through that workflow or by Austin.
- **Launcher** (`LotL/launcher/`, its own cargo workspace; the only part of LotL that uses crates):
  `app` is `LotL Launcher.exe` (egui + Austin's dank-ui splash, pinned by git rev), `manifest` the
  signed manifest format, `tool` the `lotl-release` tool. The launcher installs the game to
  `%LOCALAPPDATA%\LotL\game`, checks `https://updates.tegridy.games/test/manifest.json` (ed25519 signed;
  the key lives only on the VPS in `/home/lotl/.lotl-signing.key`), replaces itself first if a newer
  launcher is listed, downloads only files whose SHA-256 differs (`files/<sha256>`), removes files the
  previous release installed but this one doesn't (never the player's `lotl.cfg`, `login.dat`,
  `settings.cfg`), then starts `LotL.exe`. `--check` updates without a window (used to test it on
  Linux), `--steam` skips updates, `--dir`/`--url` override. New testers download
  `https://updates.tegridy.games/LotL-Launcher.exe`. The release workflow builds and publishes all of it.
- **content.pak** (`lw_shared::pak`): players' installs hold `LotL.exe` + `content.pak` (the content
  folder in one file, names and data scrambled, an index with each file's SHA-256) instead of loose
  PNGs. The client mounts it at start when there is no `content` folder beside the exe; every content
  read in the client, draw and `Content::load` goes through `lw_shared::pak::{read, read_to_string,
  read_dir, is_file, is_dir}`, which fall back to plain files, so the source tree, editor and server
  are unchanged. Use those functions, not `std::fs`, for new content reads. The launcher downloads
  changed files one by one (8 at a time) and rebuilds the pack locally; it reuses an old pack's or old
  loose files' entries. `lotl-release pack --dir content --out content.pak` makes one by hand.

### Dodging, weapon looks for every family, party-scaled dungeons (2026-12-11)

- Hit circle 0.4 -> 0.34 tiles (`class::CHAR_HIT_X100`, Austin: 3-4 px smaller to dodge).
- Every weapon family now has tier looks: swords, batons, greatswords, crossbows and bows
  get recoloured, slightly longer copies of their own shot at T2-3, T4-5 and T6
  (tools/make_weapon_tints.py, fx/<Shot><Palette>.png). A family can be shared (Paladin and
  Death Knight greatswords): `Content::weapon_shot` only takes rules whose shot flies like the
  class's own (`flies_like`), and `link` accepts a rule that fits any wielder.
- Dungeon monsters and bosses scale with characters inside (players and residents):
  +`PARTY_HP_PCT` (70%) per character past the first, up to `PARTY_HP_MAX` (10), checked
  every second; they keep their share of health when the party changes (`Monster::hp_pct`,
  `world::party_hp_pct`). The open realm is unchanged.
- Cheat checks (cheap, no measurable tick cost: 150-bot load test p99 5.0 ms vs 5.3 ms before).
  The server already decides everything from intents (movement, fire rate, damage, drops,
  trades, items), so the checks close the few gaps left: a per-player time `credit` in
  `server::game::Pilot` lets lag catch-up steps happen only when real time owes them, so a
  client sending inputs faster than 30/s walks at most 1% (`CLOCK_SLACK`) faster; Shop gold
  packs (no payment backend yet) are granted only on a server started with `--free-gold`
  (run.bat and "1 Start server.bat" pass it; the live VPS does not). Kernel test
  `hostile_commands_never_crash_or_mint` fires 60k garbage commands and checks no panic and the
  gold/goods ledger.


### Admin panel and bug reports (2026-12-11, protocol 26)

- **Admin panel:** type `/admin` in chat. Only accounts listed in `admins.txt` (beside
  `users.tsv`; written with `cannabis` the first time a server starts without one) get
  `S_ADMIN`; anyone else gets the usual unknown-command notice. Every `C_ADMIN` request is
  checked against that list on the kernel thread (`game.rs` `Cmd::Admin`, `admin_request`);
  a non-admin's requests are dropped silently. Actions: go to, bring, heal, kick, ban (online
  player or any account by name), unban, gold to a player's bank (ledgered, max 1M a time),
  give an item (any non-stack item by base id, first free pack slot), spawn an enemy beside you
  (not in safe places), announce to the world. Window: `client/src/admin.rs`; wire:
  `protocol/src/admin.rs`; lists: `server/src/admin.rs`.
- **Bans:** `bans.txt` beside `users.tsv`; the sign-in thread refuses them with `ACC_BANNED`.
- **Bug reports:** the small bug button at the top right of the view (`client/src/report.rs`)
  sends up to 200 bytes plus fps / frame ms / KB/s. The server adds time, world, account,
  class, level and where. Limits: 1 a minute per connection (network worker), 1 per 2 minutes
  and 10 a day per account, 60 an hour per world (`server/src/reports.rs`). Each report is a
  line in `data/reports.log`; admin actions go to `data/admin.log`. A log rotates at 512 KB
  into `<name>.old.log`, so each takes at most two files (about 1 MB). The newest 30 reports
  show in the panel's Reports tab. No screenshots (bandwidth and disk).
- Headless test flags: `--report "text"` (opens the window filled), `--report-send`,
  `--admin-tab players|reports|server`, `--admin-do "op:arg:text;..."` (sends raw requests at
  the first other player once the panel arrives; also how to check a non-admin is refused).

### 2026-12-11: character prestige (the Ascendant)

- **The Ascendant** stands on the south-east pad of Pocket Dim (`town::PRESTIGE`, the old free
  pad). Walk up and press Space (`client/src/prestige.rs`; skin `class-wizard` in a ring of
  golden light). At `MAX_LEVEL` a character picks one stat and goes back to level 1 with no XP,
  keeping its gear; the stat goes up for good: +1, or +5 for Health and Magic
  (`class::PRESTIGE_GAIN`). At most `PRESTIGE_MAX` = 20 picks. Per character only.
- Kernel: `Character::prestige` (picks per stat, added in `recompute`), `Command::Prestige`
  (checks the pad, level, limit), `World::restore_prestige` (caps a save at 20).
  `World::permadeath_at(pos)` is where a permadeath area gets named: a death there wipes the
  picks. **No area is permadeath yet**, so it returns false.
- Wire: `ACT_PRESTIGE` (6, `a` = stat). The picks ride at the end of `S_INV` after the bags
  (8 bytes; the client reads none from an older server), so no protocol bump. Saved as the
  `prestige=` field (only when non-zero). Stats tab shows `Prestige N/20` beside the level.
- Headless: `lotl --headless --station prestige ...` walks to her and opens the window.
  Test: `prestige_resets_the_level_and_keeps_the_stat` (kernel).

### Piercing enemy shots, slower levels, class balance, aim assist (2026-12-11)

- Every enemy bullet pierces characters (Austin: groups must not body-block boss fire). Each
  bullet hurts each character once: `Volley::bullet_key` and `Character::pierced_by` (the
  last `PIERCE_MEMORY` keys). The client lets hostile bullets fly on after hitting you.
- `xp_need` is 30 x level squared (was 10). `level_pace_report` (kernel tests, ignored; run
  with `--ignored --nocapture`) prints resident levels over 40 minutes: fastest reach 20 in
  about 22 min, p90 in about 33.
- Class balance pass (class.rs): Death Knight cleave 30-44 -> 22-32 (it was about twice
  anyone's damage), Paladin bolt 20-30 -> 26-38, Soldier rifle 12-18 -> 14-20, light
  classes gain more DEF, Gunslinger more HP, Riot Officer less DEF/HP growth.
- Aim assist (Settings > Controls, on by default, `aim_assist` in settings.cfg): the aim
  snaps to the enemy nearest the cursor within 3 tiles (`main.rs::aim_assist`).
- Grenade icons for every tier: T0-2 painted in make_props (`make_grenade`), T3-6 from
  free-guns-pixel-art (T3 a darker copy).

### Restart warning banner (2026-12-11)
- A file `restart` beside `users.tsv` (on the VPS `~/live/data/restart`) holding a Unix time makes every world count down to it: `S_RESTART` (0x32, `lw_protocol::restart`, no protocol bump; old clients ignore it) is sent every 5 s with the seconds left, 0 means called off. Each world saves everyone 3 s before the time (no progress lost on a planned restart).
- Client: `client/src/restart.rs` slides a slim banner down from the top of the game view with the countdown. Any lost connection now goes back to the login screen (not character select); after a warning it says the server was updated and to reopen the launcher.
- The release workflow writes the file (input `warn_secs`, default 60), waits it out, then removes it and restarts.
- Heads-up (Austin): the release's first job writes `~/live/data/update-soon` (a Unix time) as the build starts; every world says in chat that an update is coming in about 10 minutes (`restart::SOON_TEXT`, again every 3 min until the countdown). The restart removes it; a failed or cancelled release removes it (`call_off` job). Files over an hour old are ignored. To warn by hand on the VPS: `echo $(( $(date +%s) + 120 )) > /home/lotl/live/data/restart` (delete the file to call it off).

### Gathering (2026-12-13)

Ore veins and fishing spots in the realms, pickaxes and rods, smelting at the forge, tools and
ingot recipes at the workbench. All of it is in docs/gameplay.md, "Gathering"; code in
`shared/src/gather.rs`, `kernel/src/gather.rs`, `client/src/gather.rs`, `kernel/src/stations.rs`.

### Hideout crafting stations (2026-12-11, protocol 34)

- Austin's art replaces the hand-made anvil: four stations in every hideout, three tiers each,
  from his sheets in `art-src/stations/` (sliced by `python3 tools/import_stations.py` into
  `content/sprites/props/stations/`, index entries `st-*`, drawn at `props::STATION_PX` art
  pixels a tile). The lobby anvil (`town::ANVIL`, `props/anvil.png`, `client/src/anvil.rs`)
  is gone, and so is the Smith's tier-up for gold (`Command::Forge`).
- Rules in `shared/src/workshop.rs`, authority in `kernel/src/stations.rs` (`World::workshops`,
  `Command::Workshop { op, a, b }`, wire `ACT_WORKSHOP + op`, `S_WORKSHOP` sent on change via
  `petframe.rs`). Spots (`workshop::SPOTS`, tiles from the hideout pocket): Forge (12,14) with
  its anvil (15,15), Workbench (11,23), Enchanting Table (27,14), Alchemy Table (28,30).
  Walk up and press Space (`client/src/workshop.rs`). Minimap icons in the hideout.
- **Forge** (forge or anvil): raises a worn item's rarity one step and keeps the item (same
  tier): a new enchantment in the new slot (a weapon made Divine gets its awakened signature)
  and one existing enchantment grows a grade (`item::forge_rarity`). Ore only:
  `forge_ore` = 10 x rarity^2 x (item tier + 2). Forge tier caps rarity: Rare, Legendary, Divine.
- **Enchanting Table**: rerolls a worn item's enchantments (same rarity) for gold
  (`item::forge_cost(tier, true)`) or essence (12 x (tier+1) x (rarity+1)). Table tier biases
  grades (`item::reroll_luck`: lesser of two rolls, one roll, greater of two).
- **Workbench**: plain Common gear for your class (weapon, ability, armour) up to tier 2/4/6 by
  bench tier, for herb/ore/essence (`bench_cost`). The hammer-and-saw and dust layers play over
  the bench and the made item appears behind the dust (frame 13) and stays 4 s.
- **Alchemy Table**: Healing and Mana Draughts at tier 1, Tincture of Fury at 2, Warding at 3,
  1 or 5 at a time, from herbs (+ essence). Tiers 2-3 light up (idle on) when you are near.
- **Upgrades**: materials only (`upgrade_cost`), one station at a time, `UPGRADE_SECS` 120 s to
  tier 2 and 600 s to tier 3 (testing values, like the incubator's), counting while offline;
  the station plays its working animation and can't be used meanwhile. Saved as a
  `workshop=` field; account-wide like pets (`World::move_workshop` on purse moves).
- Working animations are client-side for `JOB_SECS` (3 s) after a job. Headless:
  `--station forge|bench|enchant|alchemy` opens the window; `forge:look` etc. only walks there.
- Tests: `kernel/tests/workshop.rs`, `shared/src/workshop.rs`; the hostile-commands fuzz
  covers `Command::Workshop`.

### 2026-12-11: themed portals, Overgrown dungeons past the ditch, a new teleport beam

- **Portal art** from Austin's two packs (Mira Forge's Free Pixel Portals & Runes v1.1 and
  ThePixelGame's Overgrown Portal Evolution), sliced by `python3 tools/import_portals.py
  --runes <Free_Pixel_Portals_and_Runes> --overgrown <Overgrown folder>` into
  `content/sprites/props/portals/` (index entries `pt-*`; run it again after `make_props.py`,
  which rewrites the index). Each portal has open (once), idle (loop) and close (once) strips
  sharing one anchor; `props::GATES` lists them with their height in tiles and ground glow.
- Who gets which: the realm gate is the **Starlit rift**, every way out of a dungeon the
  **Solar rift**. Dungeons pick theirs by world.json dungeon `"portal"` (`dungeon::PORTAL_THEMES`;
  missing means by tier, `portal_for_tier`): Wolf Den **verdant** (low, beasts); Goblin Warren,
  Orc Stronghold, Renegade Keep **tide** (mid); Demon Pit **ember** (demons, high); the Abyss
  stages **arcane** (highest; nothing shows it yet, since the Abyss has no entrance portal).
  The hideout keeps its cave; Austin's older portal sheets remain as fallbacks.
- **Opening and closing** (`client/src/gates.rs`, client-only): each S_PORTALS is compared with
  the last. A portal that appears with close to a full life left (dropped, keyed, standing,
  cleared) plays its opening; one that vanishes having run down plays its closing where it
  stood (`Gates::closing`). A realm gate plays its opening when the realm comes up and its
  closing when it collapses, then fades to the grey still (`portal_closed`). Coming into or
  going out of sight plays nothing.
- **Overgrown dungeons** (`"portal": "overgrown"`, `DungeonDef::overgrown`): The Overgrown
  Crypt (tier 9: Dread Knights, necromancers, bone sorcerers, Ossuary Brutes, Grave Knights;
  boss Sir Mordrake) and Riftbloom Hollow (tier 10: witchdoctors, Bloodrock Golems, Dread
  Knights, Abyssal Shades, Frostborn Shamans; boss the Tomb King). At world creation the seed
  places `OVERGROWN_PER_REALM` (2) sites in each realm, past the Wilderness Ditch in the ring of
  their tier, with 3 clear tiles round them (`Site::fixed`). Their portal never runs out
  (`expires` u32::MAX); when its instance closes (boss down + `CLEARED_SECS`, or `LIMIT_SECS`
  empty) a fresh one opens behind the same portal in the same second. An occupied Overgrown
  instance whose boss lives doesn't time out on its players. No key or drop leads there (the
  shop leaves their keys out; a key to one does nothing). The server prints where they stand.
- Overgrown look: the Crypt stands overgrown, Riftbloom torn (`overgrown_stage`); with anyone
  inside, each shows one stage further gone (torn, then torn and crackling). The "Destroyed"
  strip is its closing. Their label shows players, no countdown; the Space prompt shows the tier.
- **Teleport beam**: the pack's Tide teleport flash (ring, beam, sparks) replaces the old warp
  strip for warping out and in, with a white flash (`Props::warp`, `pt-teleport`).
- Test: `overgrown_portals_stand_past_the_ditch_for_good`. Protocol unchanged (content hash
  changes, so clients update).
- Austin's review: every portal and rift drawn at half the size (`props::GATES` heights, their
  glow and motes, the teleport beam 2.6 tiles), and a portal opening by a wall stands at the
  nearest clear spot within two tiles instead (`World::portal_spot`: no wall or water in the
  tiles round it; dropped, keyed, standing and boss way-out portals).

### Shared loot and XP, Austin's ten loot bags (2026-12-12)

- **Damage record**: `World::dealt` (monster index -> who hurt it, how much it really lost),
  filled in `hurt_monster`, dropped on death, on healing back to full, and when a dungeon
  pocket is woken again. Pets' hits count for their owner.
- **Loot**: when an enemy dies, the killer and everyone within `SHARE_RANGE` (16 tiles) who
  dealt at least `LOOT_SHARE_PCT` (5%) of its health each roll the whole table themselves
  (`World::roll_loot`, `KillLoot`): materials, gear for *their* class, potions, the Gold Pouch,
  the Bank Expansion, into their own bag. More damage past the line changes nothing. The
  killer's roll uses the old seeds; a helper's is salted with its id. Residents share too. The
  Abyss's last boss still rewards the room via `legendary_stage_cleared` (helpers skip the
  killer's table there).
- **XP** (`World::give_xp`): killer 100%, everyone else who hurt it (within 16 tiles) or
  stands within `XP_NEAR_RANGE` (12 tiles) `XP_SHARE_PCT` (50%), each with their own Xp
  enchantments. `level_pace_report`: residents now reach 20 in ~20 min at best (was ~30),
  median 17 at 30 min; raise `xp_need` if that is too fast.
- **Bag colours** (`item::bag_color`, shared by server and client; `BAG_NAMES` order is the
  prop sheet's): brown (materials, draughts, T0-T1), pink (tinctures, T2, T0 rings), purple
  (T3, T1 rings, Uncommon), egg basket (pet eggs), cyan (T4, T2 rings, Rare), blue (T5, T3
  rings), gold (keys), orange (T6), red (Legendary), white (Divine, Gold Pouch, Bank
  Expansion). Highest wins. Orange, red and white last `BAG_TTL_LONG` (2 min), the rest 1 min;
  moving items in or out no longer resets the timer (fresh loot added to a bag tops it up).
- **Art**: `art-src/bags/` (Austin's paintings, scaled to 256) -> `tools/import_bags.py` ->
  `props/bags.png` (10 frames of 32 px, drawn 1.05 tiles) and the "pouch" icon cell. Run it
  after `make_props.py`.


### Player-to-player trading in Pocket Dim (2026-12-12, protocol 36)

RuneScape-style trades between players, only in Pocket Dim (not hideouts, not residents).
- **Asking:** right-click a player in the world (a menu lists "Trade <name>" for everyone under
  the mouse) or right-click a name in the open chat. The other player gets a purple chat line
  and a small card over the chat box ("X wants to trade", Trade / Decline, 30 s). Answering
  (the card, a click on the purple line, or asking back) opens the trade if the two stand within
  3 tiles; otherwise they are told to walk up. Asks can be made from about a screen away (16 tiles).
- **The window** (`client/src/barter.rs`): your offer and theirs, 12 slots each, items only.
  Gold is not traded (Austin: it is not an item; if gold ever becomes a stackable coin item it
  trades like any item). Click pack items in the sidebar to put them on (they dim
  there), click them in the window (or again in the pack) to take them back.
- **Safety:** any change to either offer clears both accepts. An item taken back or swapped pulses red in both windows for the rest of the trade. Accept is greyed for 1.5 s
  after the other side's offer changes, and an accept names the offer revision it saw (the
  server ignores a stale one). Both must accept; then everything changes hands at once, or not at
  all (no pack room un-accepts with a note).
- **Ends** when either walks more than 3 tiles away, leaves Pocket Dim, logs out, dies, or
  declines (Esc, x or Decline). A line in chat and a short note say how it ended.
- **Code:** rules in `kernel/src/barter.rs` (`Command::Barter*`, `World::barters`, checked once a
  tick in `barter_step`; nothing minted or burned, tests in `kernel/tests/barter.rs`). Wire:
  `TR_P_ASK..TR_P_CANCEL` on `C_TRADE`, state in `S_BARTER` (`BarterState`), the ask line is chat
  `KIND_TRADE`. Server notices in `server/src/game.rs` (ignored players' asks are not shown).
- **Headless test:** `lotl --headless --user A ... --trade B --trade-steps "offer:1;wait;accept"`
  walks to B and runs the steps; `--trade-menu B` right-clicks B for a screenshot.

### 2026-12-12: max-level permadeath, Graveyard and elixirs

- Dying at `MAX_LEVEL`, anywhere, is for good (`World::permadeath`, `fall_for_good`): worn,
  pack and quick-slot items drop in `PUBLIC` bags anyone can open (5 min), prestige and
  elixirs are wiped, the character restarts at level 1 with starter gear in its slot. Server
  writes the fallen to `<accounts dir>/graveyard/<account>.tsv` (`graveyard.rs`); the roster
  carries them and the character screen has a Graveyard button. Details: docs/gameplay.md
  "Death". Test: `elixirs_and_max_level_permadeath`.
- Elixirs (ids 232-239, slot `item::ELIXIR`): +1 a stat for good (+5 HP/MP), capped per class
  (`class::ELIXIR_CAP`), saved as `elixirs=`, sent after prestige on `S_INV`. Drops from tier 6+.

### 2026-12-12: Pocket Dim and every realm are instances of their own

- **Pocket Dim moved** off realm 0's corner into the middle of the fourth square of the map
  (`terrain::lobby_origin`), and every place is now drawn as its own instance
  (`terrain::Space`, `Terrain::space_at`, `bounds(space)`, `seen(x, y, space)`): from Pocket Dim
  no realm shows, even on the minimap zoomed all the way out (Austin saw realm 0's coast).
- **Realms are made new each time they open**: an extra realm that closes after standing empty,
  or any realm that collapses into its Abyss, is gone (`World::retire_realm`: monsters asleep,
  portals and ground loot removed, ways back sent to Pocket Dim). The next island is built from
  a new seed (`realm_seed_n`) on a side thread on the server (`regen_async`, ~0.2 s), installed
  by `take_island` (~13 ms in one tick), and woken when the realm opens (`wake_realm`). Realms
  that are not up have no live monsters and no standing dungeon portals (`Site::realm`).
- Camps and monsters of each realm live in a fixed `RealmBlock` with spare room, so pocket
  monster ranges never move. Protocol 37: realm seeds in the welcome, `S_REALMS` on rebuilds;
  the client builds the island on a thread too.
- Tests: `realms_are_instances_made_new_each_time_they_open` (kernel),
  `a_realm_is_rebuilt_from_a_new_seed` (terrain), and the Pocket Dim checks in
  `a_seed_is_a_world_and_different_seeds_differ`.

### Clans, staff mute and minimap ally icons (2026-12-12, protocol 38)

Austin: clans only (no parties), mute is a staff-only punishment (players have ignore), friends
green and clan light blue on a sharper minimap. Full reference in `docs/social-and-admin.md`.
- **Clans** (`server/src/clans.rs`): `/clan create|invite|join|decline|leave|kick|promote|demote|leader|disband`,
  `/c text` for clan chat (also across worlds via `clanmail/`). Files `clans/<slug>.tsv` beside
  `users.tsv`. Ranks Member/Officer/Leader, 50 members. `S_CLAN` (`ClanView`) to each member on
  change. `/tp` works for clan members too.
- **Client**: Social tab has Friends / Clan / Ignored pages; clan members draw solid with a light
  blue outline (`Game::clanmate`, `render::CLAN_GLOW`); clan chat lines light blue.
- **Mute**: `AD_MUTE` (minutes, 0 = until lifted) / `AD_UNMUTE`; `mutes.tsv` beside `users.tsv`;
  blocks world chat, whispers, clan chat. Admin panel: buttons on a player, new Mutes tab.
- **Minimap**: every pixel samples the ground (was 2x2 blocks); friends = green figure, clan =
  light blue dot, named on hover.
- **Headless**: `--tab clan|ignored`, `--admin-tab mutes`, `--admin-do "12:60:"` mutes the first
  other player for an hour.

### 2026-12-12: daily missions, world events, battle pass and login calendar (protocol 39)

- The Wayfinder in Pocket Dim (`town::WAYFINDER`): three random daily missions (kill X of Y,
  slay elites, bring materials or a piece of gear, clear a dungeon N times), a swap a day, a
  bonus for all three. World events every 45 minutes (10 after a start) with a boss in the
  busiest realm; holiday seasons bring their own boss and better loot. Monthly battle pass
  (30 tiers, free + premium for 1,000 gold until Steam) and a 28-day login calendar that
  replaces the plain daily gold. Rules and rewards: `shared/src/journey.rs`; authority:
  `kernel/src/journeys.rs`; client: `client/src/missions.rs`; save field `journey=`; wire
  `S_JOURNEY` / `ACT_JOURNEY`. Eight event bosses added to `enemies.json`. Details:
  docs/gameplay.md "Missions, events, battle pass". Tests: `kernel/tests/journey.rs`,
  `journey::tests`, the hostile-commands fuzz covers `Command::Journey`.
### 2026-12-12: gold is coins, every price redone, death costs no gold (protocol 39)

- Gold is an item: `item::COINS` (id 250, slot `COIN`), one stack up to 2,147,483,647, amount
  in the bits above the base id. Carried as pack stacks; the bank holds one coin stack of its
  own (`Character::bank`, a slot above the bank grid that takes no room). `Character::gold`
  is gone. Spending (`Character::pay`) takes the bank first, then the pack. The HUD shows
  `purse()` short and coloured (OSRS: yellow, white K, green M); the snapshot's gold is a u64
  (low half at byte 23, high half at the end of the head, `SNAP_HEAD` 52).
- Bank: drag coins in; take out with 1K/10K/100K/1M/All, drag or double-click (`TR_COINS`).
  Coins can't go into a bag; stacks merge; received trade coins merge. `move_purse` banks the
  siblings' carried coins too. Ledger audit counts coins in bags; an expiring bag burns them
  (a permadeath drops carried coins).
- Death: no 15% carried-gold loss, no repair fee (`DEATH_GOLD_PCT`, `repair_fee` removed).
- Prices: 1M gold is about $1 (packs $5 = 5M ... $100 = 130M). New item worth tables in
  `town` (see docs/economy.md); gifts and sinks x`town::GOLD_SCALE` (1,000): daily 25K, start
  300K, pouch 1K-100K, bank slots 500K, pets, enchanting. Old saves (no `econ=2`) are scaled by
  1,000 on load, carried gold banked (`persist::migrate_economy`).
- Art: Austin's coin pictures in `art-src/coins`, put in the item sheet by
  `tools/make_props.py --coins-only` (`coin`, `coins/1..4`, picked by `item::coin_look`).
- Tests: `coins_bank_purse_and_deaths` (kernel), `coins_stack_and_label` (shared), save
  migration in `persist`.
- Journeys (missions, calendar, pass) pay gold x`GOLD_SCALE` too (mission 15K, bonus 30K,
  login 25K); the premium pass costs 10M (about $10), paid with `Character::pay`.
- Splitting (protocol 40): right-click a carried coin stack for a menu: split off half / 1K /
  10K / 100K / 1M / 10M into a free slot (`ACT_SPLIT`, `SPLIT_AMOUNTS`), or offer it whole on
  an open trade.

### 2026-12-12: population caps and 150-200 bots

- Austin's caps (players and residents together): world 1,000 (`config::WORLD_CAP`), realm
  instance 200 (`REALM_CAP`; a full realm takes nobody, teleport-to-friend refuses), dungeon 50,
  Abyss 200 (`dungeon::ABYSS_CAP`, `dungeon::cap(def)`), Pocket Dim shows "N/1000" in the minimap
  header (`town::POCKET_DIM_CAP`) and is never enforced (Austin's pick on the decision card).
- Residents: random 150-200 each start (`MIN_SEATS`/`MAX_SEATS`, seeded from the world seed).
  `--seats N` = N..200, `--seats N-M` a range; worlds.cfg seats take the same ("150-200").
  Players get `Seats::free` = 1,000 - residents.
- Load (this container, bots and server sharing CPU): 200 residents + 600 network bots, tick
  mean 5.1 ms, p99 7.8 ms of the 33 ms budget, ~17 KB/s per player, 2.9 MB/s out in all.
- Test: `a_full_realm_opens_the_next` pins the caps; `seat_ranges` (server).

### 2026-12-12: five realms per world and Austin's realm names

- `terrain::REALMS` 5 (Austin: 5 x 200 = the world's 1,000). Squares three across
  (`SQUARE_COLUMNS`): realms 0, 1, 3 on top; 2, Pocket Dim, 4 below. Islands built on threads.
  Map side ~3,700 tiles at 200 seats (wire limit 4,096, pinned by test). Pocket Dim portals in an
  arc across the north; Wayfinder moved to (0, 11). Lair placement tries 400 spots (was 96) so
  narrow inner rings always get their lairs.
- Realm names: `terrain::REALM_NAMES` (55 names from Austin's list), by seed, never two alike at
  once (`unique_name_n` in world.rs). No lore text in the UI (Austin). Protocol 41.
- Load at a full 1,000 (200 residents + 800 network bots, all on this one container): tick mean
  6.9 ms, p99 10 ms of 33 ms; 7 MB/s out (~56 Mbit/s); 35k monsters across 5 realms (only open
  realms' are live).

### 2026-12-12: the dev client (`lotl-dev`) and live tuning (protocol 42)

Austin asked whether the dev client still exists (the editor did, offline only; moderation was the
in-game `/admin` panel) and asked for a clean, compact one with real-time control of most of the
game. Full description: [docs/dev-client.md](docs/dev-client.md).

- `crates/shared/src/tune.rs`: 44 knobs in 6 tabs (World, Combat, Loot, Economy, Realms,
  Dungeons) + per-class damage / fire rate / ability, and 4 timed boosts. Wire and file formats,
  defaults that change nothing.
- `crates/shared/src/live.rs`: projectile and enemy edits as `key = value` lines on top of the
  pack (`Live::apply`), with field lists the dev client draws editors from.
- Kernel: `World::tune` read where each rule is (XP, enemy health/damage/speed/sight/respawn,
  roamers, player respawn, weapon/ability/heal damage, fire rate, move speed, mana/cooldown, every
  drop rate, bag life, loot/XP sharing, daily/start gold, Market tax/limits/drift, realm collapse,
  caps and timers, dungeon caps/health/damage/timers). The once-a-second health pass now covers
  all monsters. `Exchange::new` (tax 2%), `World::set_tune`, `dungeon_cap`, `buy_window`,
  `dev_open_realm` / `dev_close_realm` / `dev_collapse`.
- Protocol 42: `C_DEV`/`S_DEV`/`S_LIVE` (`protocol/src/dev.rs`); `auth::DEV_BUILD` logins skip the
  build check and can only send `C_DEV`.
- Server: `dev.rs` `LiveStore` (`tuning.cfg` beside `users.tsv`, shared by the machine's worlds,
  re-read on change, boosts ended by the clock and announced), `game.rs` `dev_request` (reuses
  `admin_request` for moderation) and `dev_state`; frames carry `S_LIVE` by revision.
- Client: applies `S_LIVE` (predicts with the tuned speed, fire rate, mana and cooldown; shows the
  tuned tax and buy window; rebuilds shot pictures when projectiles change).
- `crates/dev` + `dev.bat`: the dev client. Pages: Overview, the six knob tabs, Boosts,
  Projectiles (with a live preview), Enemies (attack pattern preview, spawn), Players.
- Kit (`editor/src/kit.rs`): `number_at` (table cells), `secret` (password), `label` width.
- Tested on a local server: knobs, boosts, edits, realm open, spawn all applied and logged; a
  headless client at Move speed 150% had 0 prediction corrections. Tests: `tune`, `live`,
  `protocol dev`, `server dev`. Whole suite green (the audio ducking test is timing-sensitive and
  failed once while a server was running on the same machine; it passes alone).

### 2026-12-13: balance caps and ability styles (protocol 43)

Austin: a Paladin with only an enchanted ring and sword outhealed the Abyss's last boss
standing still. He asked for caps on enchantments and healing (checked against how the
reference game balances classes), still leaving room for rare high rolls, and for alternative
abilities per class, swapped mid-fight with the number keys.

What made the outheal: Mend healed `40 + 3 x WIS` times Wisdom-past-50 times +20% a tier every
1.5 s (about 1,000 a cast with Attuned), mana came back from Siphoning on every hit, and life
steal, Regenerating and Bloodpact stacked across sword and ring with no limit.

- **Healing cap** (`class::HEAL_CAP_PCT`, `Character::soak`, `heal_left`): everything that
  heals over time (Vitality and enchantment regeneration, the Healing status, life steal,
  ability heals received, pet Mend) draws on a budget of a share of max health a second
  (Paladin 8%, Death Knight 7%, Knight/Riot 6%, the rest 5%; refilled five times a second, holds
  one second). Past it healing counts for a quarter (`OVERHEAL_PCT`). Potions, Second Wind and
  town do not count. Dev knob `heal_cap` (Combat tab, 100%).
- **Enchantment caps** (`item::effect_cap`, `item::capped`, `class::soft_cap`): each effect is
  summed over the worn items, then soft-capped: full up to the cap, half past it, never more
  than half again. Life steal 6, mana leech 3, HP regen 6, MP regen 4, damage 40, fire rate 30,
  crit 25, potency 35, thrift/haste 30, Attuned 15, Relative/Convert 30 per stat, procs 15, and
  more. `Character::worn_sum` applies them; `fire_spec` and `ability_cost` too.
- **Gear caps per class** (`class::GEAR_CAP`): what worn gear adds to each stat (bases and
  enchantments) is soft-capped per class, like the reference game's per-class maximums: room in
  a class's strengths, little in its weaknesses (Paladin VIT 15, Knight VIT 25...).
- **Ability heal formula**: `(heal + WIS) x Wisdom-past-50 x (100 + 15 x tier)%`; Mend's
  cooldown 1.5 s -> 2 s. A T5 Mend at 75 WIS heals about 270.
- **Ability styles** (`class::ABILITY_STYLES`, `STYLE_NAMES`, `item::worn_ability`): every class's
  ability item comes in three more styles besides the standard one, stored in the item's
  `variant` bits (so the Market and bank keep them; the forge keeps them). Named "<item> of
  <style>". Half of ability drops are styled. One for each way to play: Paladin Valor
  (allies Berserk), Swiftness (allies Speedy), Warding (allies Armored + small heal); Knight
  Bulwark, Rally, Sunder; Soldier Flashbang, Smoke, Incendiary; Archer Volley, Haste, Snare;
  Gunslinger Execution, Quickdraw, Ricochet; Death Knight Dread, Blood Rite, Grasp; Hunter Siege
  Bolt, Barbs, Pinning; Riot Officer Taser, Hold the Line, Tear Gas.
- **Swapping**: no new UI. The pack keys (1-0, -, =) already equip what is in that slot, so a
  player keeps two or three ability items in the first pack slots and presses its number. The
  cooldown is the character's, so a swap never resets it. Kernel, client prediction, bots and the
  tooltip read the worn style.
- Tests: `crates/kernel/tests/balance.rs` (the stacked Paladin now heals ~68/s on 602 max HP with
  a 48/s cap, gear caps, swapping and cooldown, every style named and dropping, soft caps).
- All numbers are Claude's first pass, open to Austin's tuning (the `heal_cap` knob covers the
  biggest one live).
### Event boss UI, bank coins, account buy limits, forge Scrap, no "Nexus" (2026-12-13, protocol 44)

Austin's list of 2026-12-13 (bullets 1-5; enchant caps and alternate abilities are another job).

- **Event boss banner** (`client/src/missions.rs` `banner`): just `Name   69%   17:39` in the
  season colour; shown only to players in the boss's own realm (not in Pocket Dim, dungeons or
  other realms) and hidden once the boss is in sight (`event_boss_seen`). The boss health bar
  (`client/src/ui.rs`, `Game::boss_bar`) prefers the event boss over other bosses in sight and
  adds the time left before "Phase N of M". With another boss's bar up, the banner moves below
  it (y 70), so they never overlap (the screenshot had both at the top).
- **Event notice** (`kernel/src/journeys.rs` `start_event`): "Frostfall event: Rimefather, the
  Frost Tyrant has appeared in Earth-0!" by realm name, instead of "Realm 1".
- **Minimap**: the event boss is a blue skull (`EVENT_SKULL` 0x3FA9FF), tooltip "Event boss".
- **Bank coin icon** (`client/src/trade.rs` `code_icon`, `code_name`): a stack of 8.4M+ coins
  reaches bit 31 of the code, which is `town::STACKABLE`, so the bank drew a big stack as the
  green flask. Coins are checked first now and get the pile icon by stack size.
- **Buy limits per account** (`kernel/src/exchange.rs` `move_limits`, called from
  `World::move_purse`): the counts travel with the purse to whichever character plays, adding
  up, with the later window. Before, a new character got fresh room. Test
  `buy_limits_follow_the_account_purse`.
- **Forge Scrap** (`shared/src/workshop.rs` `OP_SCRAP`, `SCRAP_PCT` 15, `scrap_yield`;
  `kernel/src/stations.rs`; client forge window's fifth tab "Scrap"): pick gear in the pack,
  get 15% of its making cost back (workbench cost of its tier plus the forge ore its rarity took,
  rounded, at least 1 ore), only if it all fits. Materials minted through the ledger. Test
  `the_forge_scraps_pack_gear_for_a_share_of_its_making`. Headless: `--station scrap`.
- **Realm names**: "Nexus" removed (54 names). Shared list, so protocol 44 (merged after the balance-caps round, which took 43).
- Checked on a local server at `--size 2560x1369`: banner in the event's realm, blue skull on the
  minimap, the Scrap tab, the bank coin pile. `cargo test --release` green (the audio ducking test
  failed once while the server was starting and passes alone).

### No starting gold, one window at a time, shorter pass/missions text (2026-12-13, protocol 44)

Austin, same day: accounts start with 0 gold (gold from luck or the grind), no UI over UI.

- **Starting gold 0** for players: `config::START_GOLD` 0 and the `start_gold` knob's default 0.
  Residents keep their own 300K (`config::RESIDENT_GOLD`, in `add_character` and
  `grant_maturity`) so the market simulation and gold sinks still work. Tests that leaned on
  the old purse now give gold through the ledger. The login calendar's daily gold is unchanged.
- **Event banner** is hidden while any boss bar is up (not moved below it).
- **One window at a time** (`client/src/main.rs`, `last_windows`): each frame the open windows
  are compared with the last frame's; the newly opened one stays and the others close. A player
  trade under way closes every other window. Checked: bank opened with the pass already open
  leaves only the bank.
- **Pass / calendar / missions text**: `item::short_gold` (950, 16K, 2.5K, 10M) for rewards and
  the premium price; calendar header "1 / 28 taken"; pass header "Ends in N days" only;
  rewards say "25% XP" and "100 pts" so mission reward lines no longer clip. Screenshots at
  2560x1369 checked for overlaps. Test `gold_reads_short`.

### Monthly gold caps, short gold labels, pets scroll, Stats tab (2026-12-13, protocol 44)

- **Login calendar 500K a month** (`journey::LOGIN_GOLD` 15K a day, +30K day 14, +50K day 28;
  days past 28 pay points only, `kernel/src/journeys.rs`). **Battle pass 1M a month**: free
  gold tiers `25K + tier*1K` and 80K at 30 (400K), premium `30K + tier*1K`, 90K at 20 and 150K at
  30 (600K). Constants `CALENDAR_GOLD_MONTH`, `PASS_GOLD_MONTH`; test `monthly_gold_is_capped`.
- **Short gold labels everywhere**: `item::short_gold` now keeps three significant digits
  (1.25M, 418M, 1.2B) and `trade::gold_text` uses it, so the Market, Shop, bank upgrade and
  floating gold all read short. Pets window gold, Level up, Reroll and egg prices; enchant
  reroll fee; Gold Pouch text. Exact: coin tooltip, bank total, the Market's typed fields.
- **Pets window**: the chosen pet's abilities are a `textbox` (wheel, bar) above the buttons.
  The empty-book text is one short line.
- **Stats tab**: prestige picks show "+3" in purple (no "prestige"); the character is centred
  and scaled to fill its square (`Sprite::bounds`, `Atlas::bounds`, then `draw_sized`).
- **Pass window** 476 px tall so calendar cells (88 px) fit three reward lines.

### Tiers T7-T10 and Untiered, minimap danger edges, permadeath at any level, small combat timer (2026-12-13, protocol 45)

Austin: six tiers was too few; go to T10 plus Untiered (UT) for the rarest, strangest,
overpowered pieces (event bosses, later the highest-level dungeons). Minimap borders per
difficulty; permadeath at any level; the teleport timer small and out of the way. He will send
icons and names next and refine every item.

- **Ids without spending ids** (`shared/src/item.rs`): `Gear` bits 56-63 are the **tier byte**
  (`EXT_AT`, kept in `Mods::ext`). On a family's T6 id it adds tiers (1-4 = T7-T10; rings: the
  Signet id, 1-2 = Platinum/Mythril T4-T5). On a family's eighth id (free until now) it names
  an Untiered item (`UT_ITEMS`, 17 placeholder names; `ut`, `ut_def`, `ut_for`). `item()` goes
  through `gear_item`, which rejects a tier byte anywhere else. `weapon/ability/armor/ring(..,
  tier)` build the right value; `with_base` and `plain_gear` carry the tier byte, so the forge,
  enchanting table, Market listings and scrap keep T9 a T9. `all_gear()` lists every piece
  (Market catalogue, Shop, admin give). Old saves have a 0 byte and read unchanged.
- **Caps**: weapons/armour `MAX_TIER` 10, abilities `ABILITY_MAX_TIER` 8, rings `RING_MAX_TIER`
  5, UT counts as `UT_TIER` 11. Names arrays grew to 11 (abilities 9); ring words +Platinum,
  Mythril; ring HP/MP 240/320 at T4/T5. `Item::tier_label`, `Item::untiered`.
- **Drops**: rings 1-10 unchanged (`gear_tier_for`, `WILD_TOP_TIER` 6); `drop_for` caps ordinary
  monsters at T6 and bosses at T8 up to danger 10; danger 11-20 maps to T6-T10 for later.
  Abilities/rings by `ability_tier_for`/`ring_tier_for`. Abyss last boss `FINAL_TIER` 8.
  `drop_untiered`: event bosses 1/400 per looter (holiday 1/200), Abyss last boss 1/1000 per
  rewarded player (`kernel/src/world.rs` `roll_loot`, `legendary_stage_cleared`). Bags:
  T6-T8 orange, T9-T10 red, UT white.
- **Prices** (`shared/src/town.rs`): `WEAPON_PRICES` to T10 + UT (8M, 18M, 40M, 90M, 250M),
  rings 5M/15M; every price capped at `MAX_PRICE`. The Shop sells T0-T10, never UT. Workbench
  still tops out at T6 (`bench_cap` uses `WILD_TOP_TIER`).
- **Admin give** (`client/src/admin.rs` `givable`, `server/src/game.rs` `AD_ITEM`): arg is
  id | tier byte << 8, so T7-T10 and UT can be given for testing; names show "(T9)"/"(UT)".
- **Icons** (`client/src/assets.rs`): keys "Sword/9", "Sword/UT"; until real art, `read_icons`
  makes them from the T6 (Signet) picture tinted per tier (`HIGH_TINT`, `tint_rgba`). Slots show
  "T9"/"UT".
- **Permadeath at any level** (`World::permadeath`: no level check). Client sets
  `fell_for_good` on every death; Stats tab always shows "Permadeath"; Graveyard text no longer
  says "at the highest level".
- **Danger edges** (`terrain::DANGER_EDGES`, `danger_band`, `Terrain::danger_edge`): minimap
  lines at rings 3/5/7/9 green/yellow/orange/red, purple at 15 (for later); width grows when
  zoomed out. Crossing into another band shows a 2.6 s note at y 74 (under boss bars).
- **Combat timer**: the big WILDERNESS banner is gone; a small "Combat  N s" box with a bar in
  the view's top-right corner, only in the Wilderness while teleport is blocked, red for a
  moment when R is pressed early.
- **Found on the way**: `World::hurt_monster` multiplied damage by crit/slayer percent in i32,
  so a 100M admin strike wrapped negative once a resident carried better gear; now i64,
  capped. That was why `residents_leave_the_abyss_when_its_boss_falls` failed after the loot change.
- Tests: `item::tests::high_tiers_and_untiered` (new), loot/final-boss/id tests updated, kernel
  permadeath tests now kill a level 3 character, pet guard test uses a 60-damage shot (200
  killed the level 1 test character for good). `cargo test --release` green.
- Checked on a local server: T7/T9/T10/UT items given by admin show tinted icons and tier tags;
  minimap shows the coloured edges at danger 7; a level 1 death reads FALLEN FOR GOOD and drops
  everything. Screenshots: project files `previews/tiers/`.

### Boss leash and residents pacing in lairs (2026-12-13, no protocol change)

Austin: Warlord Gorrak went back to the middle and healed when he walked to the edges of the
hall using the posts as cover, without leaving; and bots sometimes walked back and forth in a
short line inside a boss area for ~10 s before going on.

- **Boss rooms**: the stronghold (`dens::fort`) and keep halls reach 16 tiles either side of
  the boss, but `DUNGEON_ROOM_HALF` was 14 (+1 slack), so a player by the side posts was
  "outside" and the boss dropped them, walked home and healed 10%/s. Now
  `DUNGEON_ROOM_HALF` = `dens::BOSS_HALL_HALF` (16) + half a tile, and `every_style_is_sound`
  flood-fills each style's hall and fails if any of it is outside that. Dens, warrens and pits
  already fit; lairs (29x29, centred) fit.
- **Leash slack**: a room boss keeps its target until the player is `BOSS_LEASH_SLACK` (3 tiles)
  outside the room (was 1), so doorways and wall lines don't count as leaving. It still only
  notices players inside the room and never walks out of it.
- **Calm before healing**: `Monster::calm` counts ticks without a target; a boss heals only after
  `BOSS_CALM_SECS` (8 s). Ordinary monsters heal as before.
- **Residents pacing** (`Brain::steer`, new `routing` flag): a resident planned a way round a
  wall when the next 4 tiles were blocked, and dropped the plan as soon as they were open. At a
  lair doorway the floor ahead (back inside the lair) was open, so it walked back in until it hit
  the far wall, re-planned to the door, and repeated. Now the plan holds until the straight line
  to its 20-tile goal is open (or no way is found); out of search budget it keeps the old
  waypoint for a few ticks. Test `residents_walk_out_of_lairs_without_pacing` drops ~250
  residents across lairs on two seeds; all must leave within 16 s (9 never did before).
- Tests: `lair_bosses_wait_in_their_room` (doorway keeps the fight, no instant heal),
  `dungeon_bosses_fight_across_their_whole_hall`. `cargo test --release` green. Kernel only:
  clients don't run monster or resident AI, so no protocol bump. Not released (hold).


### Daily missions 500K a month (2026-12-13, protocol 44)

Austin: missions pay 500K a month. `journey::MISSION_GOLD` 4K, `BONUS` gold 4K: 16K a day, 496K
in a 31-day month (`MISSIONS_GOLD_MONTH`, checked in `monthly_gold_is_capped`).

### Scrap fixed live, loot bag times, gear caps shown (2026-12-13, protocol 44)

- **Forge Scrap did nothing live**: `server/src/game.rs` only passed `ACT_WORKSHOP + 1..=OP_BREW`
  to the world, so `OP_SCRAP` (6) was dropped. It now passes up to `workshop::OP_LAST` (keep that
  the highest op when adding one).
- **Loot bags**: brown 2 min (`BAG_TTL`, knob `bag_secs` default 120), every other colour 5 min
  (`BAG_TTL_LONG`, `item::bag_lasts_long` = not brown). Public (permadeath) bags stay 5 min.
- **+8 Speed ring audit**: stat rings add their full bonus and speed feeds movement on server
  and client (new test `a_speed_ring_makes_a_maxed_character_faster`, every class and every stat
  ring: +8 SPD is about 9% faster). What can hide it is the class gear cap (`GEAR_CAP`, past it
  half, up to 1.5x, then nothing). The Stats tab showed the raw gear sum; it now shows the bonus
  after the cap, in gold with a tooltip when the cap holds some back.

### Boss material drops (2026-12-13, kernel only, no protocol change)

Austin: until realms have ore veins and a pickaxe to mine them, bosses should drop more
materials the higher their tier, with rare big stacks (his example: 1 in 20 for 50 ore).
- `config::boss_materials(tier, event, final_boss, roll)`: on top of the ordinary per-kill roll,
  every boss leaves about `DROPS pct x (tier + 2) / 15` of each material (50-150%), and from
  `JACKPOT_TIER` 3 out, one roll in `JACKPOT_ODDS` 20 adds `10 + 4 x tier` of one material
  (ore weighted double; essence half size since it is worth ~6x ore). Event bosses hit it 1 in
  10, the Abyss's last boss 1 in 5 with double size. Each looter rolls their own, the `mats`
  knob/boost scale it. Numbers are Claude's picks, open to Austin's tuning.
- `World::drop_material` takes a count: tops up stacks in the owner's bag, then new stacks of up
  to 999. Residents get theirs straight into stock (ledger minted). The Abyss throne room reward
  (`legendary_stage_cleared`) now gives every rewarded player their own share too.
- Tests: `tests/boss_materials.rs` (scaling, ~1/20 jackpot at ring 10, 50+ ore, event/final
  odds, real boss kills fill the bag). Roadmap: ore veins + pickaxe + mining animation added.
- Known: `a_speed_ring_makes_a_maxed_character_faster` (from the Scrap/bag commit) fails on main
  for class 0 stat 3 (gear cap), before and after this change.


### Gear adds in full; class base stats capped instead (2026-12-13, protocol 44)

Austin: the cap he meant was on the classes' own base stats, not gear ("that's how special
gear builds are made"). `class::GEAR_CAP` and the gear soft cap in `Character::recompute` are
gone; `class::base_cap` (base + 19 x the average level gain) clamps `stats_at`, so every class
tops out at an average level-20 roll. Prestige and elixirs add on top. The Stats tab shows the
raw gear bonus again. Enchant effect caps and the healing-per-second cap are unchanged. Test
`gear_adds_in_full_and_class_stats_are_capped`. (The release of 6df64c8 failed on the speed
ring test because the gear cap cut DEF for a Paladin; with no gear cap it passes.)

### Loot boost and the Insurance Agent (2026-12-13, protocol 46)

Austin: a loot drop rate enchantment capped at 10% per item and a 15% potion lasting 30
minutes; an Insurance Agent in Pocket Dim near the portals who insures selected items for 15%
of their stock value, so they are left out of the death bags and returned at respawn.
- **Fortunate** (enchant 54): grades 3/5/8/10 (`item::LOOT_ENCHANT_MAX`), rolls on every slot
  now (was rings only, up to 12); the summed cap is 40 so four pieces add in full.
- **Elixir of Fortune**: item 240 (`FORTUNE_ELIXIR`, the free id after the stat elixirs), slot
  `ELIXIR` kind 8 (`FORTUNE_KIND`; every `kind % STAT_COUNT` user checks for it). Double-click:
  `Character::luck` = 30 min of ticks, counting down while online; `luck=` save field (secs).
  `Character::loot_pct` = 100 + Fortunate + 15 while luck lasts, applied to ordinary gear and
  potion chances and the boss's second piece. Bosses: 1 in 25 per looter in the potion's place
  (event bosses 1 in 4). Price 150K. Icon: 9th cell of `elixirs.png` (`tools/make_elixirs.py`,
  emerald with a gold star). HUD: "Fortune Nm" chip in the status row.
- **Insurance**: `town::INSURANCE` (-6, -4) pad + NPC (`client/src/insurance.rs`, iron-warden
  skin); `Command::Insure { at }` (`ACT_INSURE` 8) pays `town::insurance_cost` (15% of
  `price_in`, burned); `World::insured` per character, matched by value, pruned of items no
  longer held (`prune_insured`; forging/re-enchanting voids cover since the item is worth more).
  `fall_for_good` keeps covered items (worn back on, pack into the pack), uses the cover up,
  `Fallen::kept` feeds the chat note. One death per cover is Claude's pick. Not coins,
  materials or consumables. `insured=` save field. `S_INV` tail: luck secs u16, insured count +
  gear. Headless `--station insurance` (picks everything) / `insurance:look`.
- Tests: `insurance_keeps_items_through_one_death`, `fortune_elixir_and_loot_enchant` (kernel).
  Full suite passed (one earlier run had the audio mixer's ducking test fail once; it passed on
  the re-run, unrelated).

### New music set, dungeon/elite music rules, potion sip (2026-12-13)

Austin sent a fully new set (music.zip): MainMenuLoop, Lobby1-2, Loop1-3, Elites1-2, Boss1-6,
EventBoss/EventBoss2 (old files were identical, all kept; none dropped). `music.cfg`: menu =
MainMenuLoop, realm = Loop1-3, elite = Elites1-2, new `event` place = EventBoss1-2, boss =
Boss1-6, no `dungeon` line (dungeons fall back to `boss`).
- Dungeons: `music_scene` returns `Scene::Dungeon` for the whole visit (Scene::Boss is gone), so
  one boss track plays from entrance to exit instead of switching at each stage boss.
- Realm elites: elite music also starts within `audio::ELITE_MARGIN` (6) tiles outside a live
  lair's walls (camps with `LAIR_MARK` + `lair_alive`), besides the old 16-tile boss radius;
  6 s linger unchanged. The world event's boss plays `event` music (`Scene::Event`).
- `content/sounds/potion.wav` (Austin's, peak about -13 dBFS, softer than attacks) plays via
  `audio::sip()` when a quick-slot drink is confirmed, the elixir count goes up, or the Elixir of Fortune's
  time jumps up.
- Tests: shipped cfg names real files and plays every shipped track; dungeons get Boss tracks;
  new tracks decode (checked in full once, 4 s in the test); potion sound loads and is soft.


### Chat, prompts and announcements cleanup (2026-12-13, protocol 47)

Austin: chat and the Space prompts were too far up from the bottom; the loot popup and the
"drag or double-click" prompt repeated controls that belong in Settings > Controls; the
"update in about 10 minutes" chat notice repeated 3-6 times; announcements and the countdown
overlapped the boss bar.
- `chat.rs`: box `MARGIN` (10 px) from the left and bottom; no hint text in the typing line.
  `chat::prompt_at` places every Space prompt (portal, stations, NPCs, pets, workshop) at the
  bottom middle with the same gap, beside the open chat if the middle would cover it, above it
  if there is no room. Status chips sit just above the prompts.
- Removed: loot panel's "drag or double-click", the "Loot: drag it to your pack" prompt, the
  bank's "Drag items between..." line. Controls page lists drag, double-click, right-click and
  `/c`.
- `chat::KIND_ANNOUNCE` (protocol 47): the update heads-up ("Server restart in 10 min",
  `restart::SOON_TEXT`) is sent once when `update-soon` appears, and admin Announce uses it
  too. The client shows it across the top for 6 s (`restart.rs`), never in chat; the server
  does not replay old ones to joiners (`net.rs`). `SOON_REPEAT_SECS` is gone.
- Countdown banner is one line ("Server restart in 0:42"). `restart::taken` hides the boss bar
  and the event banner while an announcement or the countdown is down; with a boss bar up the
  countdown shows 6 s, slides away, and comes back for the last 10 s.
- Headless: `--station shop:look` (also market/bank/gate) walks up without opening, to see the
  prompt. Tests: `restart::tests` (announcement once, countdown steps aside for a boss).

### Training dummies and /dps in the hideout (2026-12-13, protocol 48)

Austin: training dummies and targets from his craftpix training arena pack in the hideout; on
mouse-over "Type /dps to begin"; `/dps` shows the DPS above the dummy after 5 s of attacks (or
5 s with none), to compare kits across weapons and classes.

- `crates/shared/src/dummy.rs`: spots (south-west row, two mannequins between two targets),
  radius, 5 s window, `Meter` (wire form of `S_DPS` 0x25), `per_second`.
- `crates/kernel/src/dummies.rs`: per-character meter (`World::dps`), `dps_start` (hideout
  only), `dummy_struck`/`hurt_dummy` called from the volley loop when a player's bullet misses
  every monster (bullet stops; heals pass), `dps_step` each tick (finish at 5 s from the first
  hit; give up at 0 after 5 s armed with no hits; clear on leaving the hideout). Weapon crits
  roll; no defence, statuses, procs, life steal, loot, XP, kills or missions.
- Chat `/dps` (`protocol::chat::Command::Dps`) handled in `server/src/game.rs`; meter sent per
  visitor on change through `petframe.rs` / `net.rs` (`dps_rev`).
- Client `crates/client/src/dummies.rs`: draws the dummies (mannequins rock with the hit row
  that matches the shot's direction, targets shiver), stops your own bullets on them, hover
  hint, one short line over the last-hit dummy: "Ready", "3.4 s", then "83 DPS" in gold.
  Headless `--station dummy` / `dummy:hover` for screenshots.
- Art: `tools/import_dummies.py` from `art-src/dummies/` into `content/sprites/props/dummies/`
  ("dm-" index entries, 12 art pixels a tile).
- Tests: kernel `world::dummies::tests` (hideout only, window maths, give-up, a real shot
  fills the meter), shared `dummy::tests`, client `dummies::tests`.

### Admin panel tools (2026-12-13, protocol 49)

Austin: rename the selected account, give admin, summon the player bots to the dungeon or realm
the admin is in to fill it, and the dev client's standard settings in the in-game panel.
- Players tab: Make/Remove admin (`admins.txt`; `NameList` now writes each file's own heading,
  the admins file used to be rewritten under the bans heading) and Rename (all classes of the
  character on the account; clans, friends and ignore lists follow; saved at once).
- Bots tab: `+5 +10 +25 Fill`, Send home, count/cap of where you stand; dungeon portal beside you.
  Kernel: `Harness::fill_place`, `summon_residents`, `send_residents_home`, `Brain::summoned`,
  `Brain::send_home`; test `summoned_residents_fill_a_place_up_to_its_cap`.
- Tuning tab: knob pages and boosts via the dev client's own server path (`dev_request`).
- Panel places name realms by their names (Oblivion, Entropy...) instead of "Realm N".
- Not done: bots that follow an admin around (summon only), per-class knobs in the panel.
- Checked headless at `--size 2560x1369` (players, bots in a realm 76 -> 126/200, tuning pages,
  boosts). Rename and admin grant checked against the save file and `admins.txt`.

### 2026-12-13: master audit, phase 1 first slice (protocol 52)

Austin asked for everything audited against his reference pack, in phases, with questions for
him: the audit is a Claude Doc (link in docs/roadmap.md "In progress"). First code from it:
status ids 21-25 in `shared/src/status.rs` (Stasis, Invulnerable, Petrified, Unstable,
Darkness), `status::aim` (Unstable), `status::frozen` / `untouchable`, half Vitality healing
for 7 s after a hit, `Monster::stasis_free`, `ShotDef::armor_pierce` and `passes_cover`
(content flags + dev client fields), `render::darkness` on the client, the Mage's Banish gives
Stasis. Tests: `kernel/tests/status.rs`. Details in docs/gameplay.md "Status effects".

### 2026-12-13: Austin's directive; crowd control and immunities (still protocol 52)

Austin's full directive is `docs/directive-2026-12-13.md` (read it first; nine phases in
docs/roadmap.md). From its question 2 and 9: `status::RULES` (per-effect cap and resistance
window on players), `status::LOCKS` (no chaining of different locks), `"immune"` lists per
enemy and per phase (`MonsterDef::immune`, `Phase::immune`, `immune_to`), knobs `combat_regen`
and `combat_secs` (two new knob indices before the per-class ones). Tests in
`shared/src/status.rs` and `kernel/tests/status.rs`.

### 2026-12-14: art from Austin's asset archive (no protocol change)

Austin consolidated his art into archives in the project files (not in git); rules and the
full original -> production mapping are in `docs/asset-mapping.md`.
- The fourteen classes of 2026-12-13 now wear Herosmith characters instead of enemy skins:
  skins `hero-<class>` (`content::CLASS_SKINS`), built by `tools/import_art.py` from the Knights
  and Survivors zips and the layered Ranger pack (`tools/compose_ranger.py` stacks look +
  weapon layers into flat sheets and crops 224 -> 128 px cells, 192 for the spear). New clip
  tables `HS_KNIFE`, `HS_THROW`, `HS_BARE`; `trim` cuts a spinning sword attack to 2 frames.
- Ore veins and coal seams draw as a boulder with their ore in it (`props/veins.png` from
  `tools/make_veins.py`, `Props::veins`, `client/src/gather.rs` `draw`); fishing spots keep
  their icon.
- Cloak T0-T8 + UT icons (`tools/import_cloak_icons.py`, order is Claude's proposal).
- Open for Austin: T7-T10/UT icons still tinted for several families, no Sheath art.
- Checked headless: character screen (all twenty), Necromancer and Knight in a realm, veins at
  `--size 2560x1369`.

### 2026-12-14: top-tier icons from the asset archive (no protocol change)

Austin chose "Claude proposes, you swap later" for the tiers that still showed tinted T6 art.
`tools/import_tier_icons.py` puts 40 pictures in the item atlas: Sword, Blade, Greatsword, Bow
T7-T10 + UT, Katana T10 + UT, Pistol and Rifle T8-T10 + UT, Relic, Speedloader, Grenade T7, T8,
UT, Robe UT. Sources copied to `art-src/icons/tiers/`; full mapping in docs/asset-mapping.md.

### 2026-12-14: authoritative architecture spec

Austin asked for one spec all threads follow. `docs/ARCHITECTURE-SPEC.md`: owners and sources
of truth per shared system, append-only registries (protocol, item/class/status ids, knobs,
save fields, icon keys), the item identity model (definition vs instance vs wire form; decided,
built at the start of phase 6), the consolidated review checklist and a decision log. Linked
from `CLAUDE.md` and `docs/README.md`. No code changed.

### 2026-12-14: missing-asset manifest for the equipment overhaul (docs only)

`docs/asset-mapping.md` "Missing-asset manifest": what the archive has for Axe, Hammer, Scythe,
Shotgun, Crossbow and the new ability kinds, checked by eye on contact sheets. Nothing imported;
each family is imported when its ids are claimed. Decision-log row added to ARCHITECTURE-SPEC.md.

### 2026-12-14: item viewer moved into the dev client (no protocol change)

Austin wants one app for dev testing and item design, and chose to commit the item viewer
(it was a local-only tool). lotl-dev has an Items page and an "Item viewer" button on its
sign-in screen (works without a server): it runs `lotl --item-catalogue`, builds
`item-review.html` beside lotl-dev from `crates/dev/viewer/` (the page, Claude's staged
proposals, egg templates) and opens it in the browser. All viewer features kept; review work
stays in browser storage across rebuilds. `dev.bat` now builds `lotl` too. Headless:
`lotl-dev --item-viewer out.html`. Details in docs/dev-client.md.
- Fix: the client's lazily painted icon table was 256 long while item ids go to 0x7FF since
  the 11-bit ids, so drawing a painted icon for an id over 255 crashed (the catalogue dump hit
  it); it is now `item::MAX_ID + 1` long.
- Checked: viewer page in Chromium (513 items and 58 pets with icons, staged changes, eggs, no
  console errors), dev client sign-in and Items page headless, `cargo test -p lw-dev`.
- Review (ARCHITECTURE-SPEC section 6), after merging main c80f5d6: no new item table, ids,
  protocol or save change; `cargo build --release` no warnings; `cargo test --release
  --no-fail-fast` whole workspace, 17 test binaries all ok, 0 failed; dev client signed in to a
  local server (headless client joined it first); `lotl-dev --item-viewer` wrote 571 items.

### 2026-12-14: phase 1, third slice (protocol 53)

- `shot::Path`: `Accel` gains `delay` and `cap_x10`, `Curve` gains `delay` and `stop`, new
  `Loop` and `Orbit`. Content keys in gameplay.md "Combat"; editor and dev client fields
  (`path_c`). Test `delayed_capped_turning_looping_and_orbiting_paths`.
- Fast bullets: the volley step checks the whole step against walls past 0.75 tile a tick.
- `status::damage_taken` now calls `class::after_defense` (one floor rule), and the test
  `the_damage_pipeline_matches_its_written_order` checks every combination.
- Status ids 26-29 Confused (`status::steer`, server and client prediction), Blind, Drunk,
  Hallucinating; `Settings::reduce_fx` ("Reduce screen effects"), `render::REDUCE_FX`.
- Known limits: Drunk sways the picture only, so the cursor's aim is up to 6 degrees off what is
  drawn while it lasts; the client still tests its own drawn bullets against walls by point.
  Homing, beams, Hexed and the temporal effects are not built (see roadmap).

### 2026-12-14: item identity, first step: definition ids (no protocol change)

- `shared/src/item.rs` "Item definitions": `DefId` (u32, 20 bits used), `def_id`, `def_gear`,
  `def_key`, `all_defs` (466 designs). Layout and rules: ARCHITECTURE-SPEC.md section 3.3.
  No id, save or packet changed.
- Fixed on the way: `other_items()` listed each early stackable (potions, materials,
  tinctures) once per id page, eight times in all, because their low byte is their whole id.
  The admin "give an item" list and the catalogue no longer repeat them.
- `lotl --item-catalogue` rows carry `def` and `key`.
- Test recorded: `every_item_design_has_one_number_and_one_text_id` (466 designs, each one
  number and one text id, plain copy leads back, rolls/style/stack size leave it unchanged).
- Next for identity (phase 6 start): definitions as content, versions, instance ids, ledger.

### 2026-12-14: phase 2, devices (protocol 54)

- New shared primitive: `shared/src/device.rs` (definition and parts), `kernel/src/devices.rs`
  (the only code that runs them), rows in `content/world.json` `devices` (read and written
  by `content.rs`; a row keeps its text in `DeviceDef.src` so tools save it unchanged).
- Hooks in `kernel/src/world.rs`: `devices_step` after the monster grid; `lure` in the monster
  step (decoys); `devices_struck` in the hostile bullet step; `Ability.device` in the cast
  (deferred through `World.deploys`); devices are in `state_hash`.
- Wire: entity ids `0x7C00`+ (`DEVICE_BASE`), `device_bits`, `VF_DEVICE`. Server
  `frame.rs` tracks device slots like monsters. Client keeps them in `Game.devices` (not in
  `ents`, so nothing that lists players or monsters sees them) and draws `Draw::Device`.
- No class uses a device yet (phase 3). Rows and numbers are placeholders.
- Not saved: devices are gone after a restart, like bullets.
- Known limits: decoys only divert enemies that already fight someone; bosses ignore them. A
  device's own bullets are not predicted by the owner's client (drawn from the event).
- Tests: `cargo test -p lw-kernel --test devices` (6), results in gameplay.md "Devices".

### 2026-12-14: phase 2, forms and temporal effects (protocol 55)

- `status::Mask` is u64 everywhere (shared, kernel, monster `immune`, wire: snapshot head
  57 bytes). `COUNT` 34: Time Locked, Temporal Slow, Banished, Hexed (rules in `RULES`,
  `LOCKS`, `HARD`; `frozen`, `untouchable`, `move_speed`, `fire`, `can_fire`, `can_cast`).
- Monsters: `inflict_monster` shares `stasis_free` between Stasis, Time Locked and Banished;
  Banished drops the target and friendly bullets skip it; Temporal Slow skips the engaged
  step every other tick.
- Forms: `shared/src/form.rs`, world.json `forms` (four rows), `Content::form` / `form_id` /
  `hex_form`; `Character.form`, `form_until`, `form_hexed`; applied in the character step
  (speed, fire period, weapon shot, damage, cast gate), `hurt_character_by` (Defence) and the
  hostile-bullet inflict (immunity). `Ability.form` hook; `World::transform` and
  `afflict_character` for tests and tools. `SelfState.form` for the owner's prediction.
- Client: `Game::form()`, speed and fire period through `lw_shared::form`, no predicted
  volley while a form has its own weapon (drawn from the server's event), own skin override.
- Known limits: other players do not see someone else's form look (needs art and a wire
  field; their bullets are right). No class or enemy uses forms or the new effects yet.
- Tests: `cargo test -p lw-kernel --test forms` (3), results in gameplay.md.

### 2026-12-14: phase 2, chain attacks and hold-and-release (protocol 56)

- Chain: `ShotDef.chain` (jumps, range in tenths, percent kept), read and written by
  `content.rs`; `Volley.chain` + `V_CHAIN` (then `pierced` lists what the chain struck);
  `World::chain_on` spawns each jump as a real one-bullet volley from the edge of the struck
  monster, so collision, loot credit and drawing are the ordinary ones. Friendly shots only:
  an enemy's shot does not chain between players yet.
- Hold and release: `Ability.charge`, `class::charge_step` (shared), `Character.held`,
  client `Game.held` and the ring in `render.rs` `Draw::Me`.
- Tests: `kernel/tests/chain.rs`, `class::tests::a_held_ability_casts_on_release_with_power_by_time`.
- Phase 2 still open: stateful bullets (homing, beams), secondary attacks, encounter
  projectile budgets, dev-client pages for devices and forms.

### 2026-12-14: phase 2, beams and homing (protocol 57)

- Beam: `shot::Path::Beam { length_x100, every }` (content `beam`, live fields path_a/b,
  editor panel). Kernel: beams skip the bullet step; `World::beam_end` clips at walls,
  `beam_strike` hits up to 24 targets per beam per beat through the ordinary damage code.
  Client: `render::bullet` draws the line, `Game` never stops a beam on a monster.
  Limits: fixed once fired (does not sweep with the aim); not in the bots' bullet view, so
  residents do not dodge beams; the drawing has not been looked at in a running game yet.
- Homing: device motion `seek` (`DeviceDef.seek`, `Device.heading`), row `seeker`.
- Phase 2 is functionally complete for players. Left for phase 4: devices and forms owned by
  enemies, encounter projectile budgets. Left for tools: dev-client pages for devices/forms.

### 2026-12-14: phase 3, first pass: class abilities on the primitives (protocol 58)

- `class.rs`: `Ability.on_hold`, `cleanse`, `leech`; twelve abilities rewritten (table in
  gameplay.md). `shot.rs`: `PLAYER_SHOTS` 17, `CHAIN_BOLT`; `content/shots.json` `chain-bolt`.
- `status.rs`: Poisoned (34), `MONSTER_DOT`. Kernel: `Monster.dot/dot_by/leeched`,
  `World.dot_from` (set before `inflict_monster`, consumed by it), `monsters_dot` once a
  tick before the monster step, `leech_heal`, `Volley.leech`, heals carry `cleanse`, a
  device placed by an ability with a blink is left where the caster stood.
- Behaviour worth knowing: a burst opened on top of an enemy puts every shard into that
  enemy (old behaviour, now also true of the thrown grenade: 722 at point blank in the test).
  Drain counts an enemy once per cast (`Monster.leeched` holds the volley's key).
- The client predicts nothing for device-only abilities (grenade, wisp): they appear with
  the next snapshot.
- Tests: `cargo test -p lw-kernel --test abilities` (9).

### 2026-12-14: phase 3, second pass: ability styles on the primitives (protocol 59)

- `DeviceDef.leaves` (world.json `leaves`): when a device goes off it places other devices
  (a row above its own, so rows cannot loop), thrown out from where it was. `World::deploy_from`.
- A pulse now first beats the tick after the device is placed (it used to wait one period),
  so an aura works at once.
- New rows: `bomblet`, `cluster-bomb`, `fire-bomb`, `swarmling`, `guardian`, `leech-wisp`,
  `valor-aura`, `warding-aura`. Turret damage 25% to 60%.
- `class::ABILITY_STYLES`: Soldier (Cluster Bomb, Sentry, Incendiary), Archer (Seeker, Snare
  trap), Paladin (Valor and Warding as auras that follow), Mage (Stillness = Time Locked,
  Slow Time = Temporal Slow), Summoner (Swarm, Guardian, Hunger as minions). Style names
  changed: Soldier "Clusters"/"the Sentry", Archer "Seeking", Mage "Slowing".
- Tests: `kernel/tests/abilities.rs` (four new, numbers in gameplay.md). 
- Known limits: small pulses are eaten by Defence at low level (scorch is left at 300% for
  that reason); the client shows these devices as plain coloured markers until art lands;
  mark-and-return, absorb shields, channels and secondary attacks are not built.
- All numbers are placeholders for Austin.

### 2026-12-14: phase 4, first slice: enemy and boss toolkit (protocol 60)

- `monster.rs`: `Phase.guard_x10`, `shield: Option<Shield>`, `adds: Option<Adds>`,
  `hazard: Option<Hazard>`; `MonsterDef.enrage`, `budget`, `peak_bullets`; `Move::Flee/Charge/Blink`;
  `Aim::Fixed/Random` (`Aim::index/angle/of` replace the two-arm matches in tools).
- `world.rs`: `Monster.fight/staged/shield/shield_until/master`, `Monster::state`; phase
  openings queued in `World.calls`/`hazards` and done after the monster pass
  (`encounter_openings`); `World.warded` (adds alive last tick); shield soak and stagger in
  `hurt_monster`; `rushing()`.
- `devices.rs`: `Device.foe`, `World::place_hazard`, `hazard_pulse`; `device_target(foe, ..)`
  picks players for a hazard. Friendly-only: taunts, being struck by enemy bullets.
- Wire: `monster_bits(.., state)`, `EntityRec::state()`, `MS_*`. Client draws a ring.
- Content: world.json rows `fire-pool`, `void-mine`, `sentinel-eye`, `mending-shrine`.
  No enemy row uses the toolkit yet (phase 5 does).
- Found while here, not changed: `below(r >> 16, n)` (roamers' stroll distance in `world.rs`)
  always gives about 0, because `below` reads the top 32 bits.
- Tests: `kernel/tests/encounters.rs` (5); numbers in gameplay.md.

### 2026-12-14: phase 5, first dungeon: Quarantine Sector (protocol 61)

- Content only: `enemies.json` rows `infected-survivor`, `infected-runner`,
  `bloated-infected`, `infected-soldier`, `the-carrier`, `patient-zero` (appended: kinds
  89-94); `world.json` dungeon `quarantine-sector` (appended: dungeon 10, so its key is a
  new item and no old key changes) and device `infection-pool`.
- Code: `open_instance` places an ordinary dungeon's `elites` as minibosses; new monster
  fields reset on opening and respawn.
- Tests: `quarantine_sector_opens_with_its_cast`, `patient_zero_plays_its_three_phases`.
- Never insert a dungeon or an enemy in the middle of its list: keys and saves hold indices.
- Limits: 128 enemy kinds on the wire (95 used), `MAX_DUNGEONS` 16 (11 used).

### 2026-12-14: phase 5: Dead Observatory, Convergence, dungeon danger (protocol 62)

- `DungeonDef.danger` (world.json `danger`, 1-20, default the tier), `Monster.danger`
  (set in `open_instance`, copied to adds): `monster_hp/dmg/def` go by it. `tier` unchanged.
- Content appended: enemy kinds 95-108 (seven per dungeon, incl. `shield-anchor`,
  `dimensional-anchor`), dungeons 11 and 12, shot `star-orbit`, device `rift-tear`.
- Patient Zero rewritten to the outline in content-design-2026-12-14.md ("encounter
  laboratory"): read those three outlines before touching the slice bosses.
- Tests: `kernel/tests/encounters.rs` `run_boss` scripts any shipped boss to the end and
  reports stages, adds, hazards, bullets; use it for every new boss.
- `content::tests::removing_keeps_every_reference_true` removes `arcane-elemental`: no
  dungeon may list that enemy in `dropped_by`.

### 2026-12-14: dungeon objectives (protocol 63)

- `DeviceDef.objective` (secs), `DungeonDef.objective: Option<(device, count)>`,
  `gather::OBJECTIVE` node kind. `World::place_objective`, `objective_near`, `World.sealed`
  (filled in `devices_step`, read at the top of the monster pass). Placed in `open_instance`.
- Player: `Command::Gather` by an objective (`kernel/src/gather.rs`). Residents: presence
  within `RESIDENT_REACH` (8 tiles), counted in the device's `fire_cd`.
- Client: `gather::objective_near/objective_progress`, tag and bar in `Draw::Device`; F now
  also sends `ACT_GATHER` inside dungeons when an objective is in reach.

### 2026-12-14: phase 6, first step: the item registry as content

- `shared/src/itemdef.rs`: `ItemDef`, `Registry` (`generated`, `parse`, `merged`, `write`,
  `check_against_code`), `use_names`/`renamed`. `content/items.json` (466 rows) is the pack's
  fifth file (`content::ITEMS_FILE`, `Files.items`, `Content.items`); a pack without it gets
  the code's registry.
- `Item::name()` asks the registry first (`name_from`); `Item::code_name()` is the old body
  and what `def_key` is built from, so a rename never changes a text id.
- `lotl --item-registry content` after adding or removing any item in `item.rs`.
- No protocol bump: nothing on the wire or in a rule changed.

### 2026-12-14: phase 6, weapon families (protocol 64)

- Sixteen weapon families: Axe, Hammer, Scythe, Shotgun are new (ids 0x1A0-0x1BF, shots
  `axe-cleave`, `hammer-smash`, `scythe-sweep`, `shotgun-pellet`), the Crossbow drops again,
  Blade and Baton stay retired. An old Blade reads as the Sword of its tier (was Greatsword).
- A class wields its own family plus one or two more (`item::WEAPON_ALSO`, Austin's approved
  table). `item::wields` decides who may hold what; `class::wielded` decides how it fires:
  the class's pattern for its own family, `class::FAMILY_WEAPONS` for another. Volleys of
  another family are events; the wielder's client matches the echo like a cast.
- Alternatives drop from T2, one weapon drop in three (`ALSO_FROM_TIER`, `ALSO_ODDS`). The
  Smith's upgrade keeps the family in hand (not covered by a test).
- `lotl --item-registry` now runs before the pack is loaded (a pack behind the game is
  refused, so it could not bring its own file up to date). `content/items.json`: 522 rows.
- **Bug fixed**: a weapon with several shots and no spread went out as a ring, so staffs
  fired one bolt to each side. Weapons no longer ring (`world.rs` fire, client `game.rs`).
  Found by the new measurement test; it was live on the test server since the staff classes
  were added.
- Tests: `kernel/tests/equipment.rs` (6); the table of measured damage is in gameplay.md
  "Items". Not seen in a running game: the new shots' looks (they reuse existing sprites),
  new families' icons (none yet: the art thread imports them).
- Open: bench recipes and bot starts for the alternatives, untiered items for the new
  families, real names (placeholders), the swing animation of other players who fire an
  alternative family, Paladin starting with a Sword (Austin said "may"; still Greatsword).

### 2026-12-14: icons for the new weapon families (no protocol change)

`tools/import_family_icons.py`: Axe, Hammer, Scythe T0-T10 + UT, Shotgun T0-T8 (no art for
T9-UT yet: tinted fallback), Crossbow T7-UT as aliases of the old spare crossbow pictures.
`scythe-sweep` in content/shots.json gets `fx/MeleeAoe.png`. Mapping in docs/asset-mapping.md.
Whole workspace `cargo test --release --no-fail-fast`: all passed.

### 2026-12-14: phase 6, sets and untiered sidegrades (protocol 65)

- `shared/src/set.rs`: `SetDef`, `Threshold`, `Proc`, `bonus`/`bonus_in`, `of`, `install`
  (the loaded pack's sets are a process-wide list, like the registry's names, because
  `Character::recompute` has no pack in reach). `world.json` `sets`: 20 rows; 18 `set-*`
  device rows. `content.rs` `read_set` checks pieces against items.json, thresholds in
  order, devices by name, and that no two sets share a piece.
- Kernel: `Character.set_dmg`, `set_count`; procs in the ability block and in
  `hurt_monster`'s death branch; `World.by_device` keeps device kills from firing procs.
- Items: 80 set pieces appended to `UT_ITEMS` (115 rows), `UT_RING_ID` 0x1C0 /
  `UT_RING_KIND` / `UT_RING_BONUS`, `UT_POWER` and `Item::power()`; `untiered()` now covers
  rings. Renamed to make room for Austin's names: Sword T7 Oathkeeper is Vowkeeper, Helm T5
  Warlord's Helm is Chieftain's Helm, the old untiered sword Kingsbane is Crownbreaker, Axe
  T10 is Sundering Edge (rows edited in items.json: numbers kept). 602 designs.
- A full set's proc on chain bolts and form attacks: those volleys carry the device flag,
  so their kills fire no kill proc. Only the Black Plague uses a kill proc today.
- Client: a set piece's tooltip line. Not seen in a running game.

### 2026-12-14: phase 7, first step: resources on the Market (protocol 66)

- `town::tradeable` lets `RESOURCE` items through; `town::plain` strips a resource's stack
  count; `Command::Offer`/`Collect` take from and give to the pack's stacks
  (`item::id_total`, `id_out`, `id_room`, `stack_id_into`); client `held_of` counts stacks.
  Tested inside `hideout_bank_shop_and_exchange` (list 70, over-listing refused, buy 50,
  abort, collect). Bots do not list resources. Not seen in the client's Market window.

### 2026-12-14: phase 7: the account's permanent record

- `shared/src/legacy.rs` (`Legacy`: `found`, `slew`, `cleared`, `merge`, `save`, `load`,
  `mastery_rank`); `World.legacies`, `legacy`, `legacy_mut`, `restore_legacy`,
  `move_legacy` (from `move_purse`); hooks in `drop_item` (gear for a player), the death
  branch of `hurt_monster` (bosses, for sharers), `legacy_clear` beside `journey_clear`.
  Server: `legacy_field` / `restore_saved` (`legacy=` in the character line; older servers
  keep unknown fields as they are).
- No wire message and no client window yet; mastery ranks give nothing.

### 2026-12-14: phase 7: cooking (protocol 67)

- `workshop::Brew` gains `fish` and `fine`; `BREWS` rows 4-7 cook the four consumables from
  fish (`fish_held`, `fish_out`); `stations.rs` `OP_BREW` checks and takes them. Client: the
  alchemy window has Brew and Cook tabs (eight rows in one list ran into the upgrade line:
  seen in a headless screenshot and fixed). The Brew tab was seen in a screenshot; the Cook
  tab was not (headless cannot click it). No new food items: cooking makes the existing
  consumables, so fish have a use without new ids.

### 2026-12-14: phase 7: the Record window (protocol 68)

- Wire: `S_LEGACY` 0x27 (`Legacy::encode/decode`), asked for with `ACT_RECORD` 10. The
  server writes a record out only for 8 ticks after an asking (`World::ask_legacy`,
  `legacy_asked`; `petframe.rs` `legacies`; `net.rs` `legacy_rev` = the number of the asking),
  so a big collection is not encoded every tick. The client asks on opening and every 4 s.
- Client: `crates/client/src/record.rs`, opened from the Esc menu ("Record"), part of
  `missions::Windows` so only one window is open at a time. Tabs: Collection (found gear
  designs with counts, 84 a page, name of the hovered one at the foot), Bosses (bosses slain,
  dungeons cleared), Mastery (rank and progress per playable class).
- Headless: `--station record`, `record:bosses`, `record:mastery`; add `+demo` for a filled
  record drawn by the client alone (`record::demo`). All three tabs were seen in
  screenshots with the demo; the plain one showed the server's answer for a new account
  (0 found). Nobody has earned a real record in a running game and looked at it.
- Mastery still gives nothing: ranks are shown only.

### 2026-12-14: phase 6: shared rings and shared sets (protocol 69)

- `item.rs`: `UT_ITEMS` 171 rows (20 shared rings, 36 shared-set armours appended),
  `UT_RING_ID_2` 0x1C1 + `UT_RINGS_PER_ID` (a tier byte holds 32 untiered items; rings past
  twenty are the second id), `Item::ut_n`, `UT_RING_BONUS` 40 rows, `ut_for` lists the
  shared rings for every class. `all_gear` lists the second id's rings with the first.
- `world.json` `sets`: 12 rows appended (32). A shared set = a ring + one armour per kind;
  complete at two pieces. `set::of` now reports the last threshold as the set's size.
- `content/items.json` regenerated: 658 designs (56 added, none renumbered).
- Test: `equipment.rs` `shared_rings_and_sets_fit_every_class`. Nothing played; no icons
  of their own; the rings' named mechanics are not built (stats only).

### 2026-12-14: Austin's integration review; item effects (protocol 70)

- **Read `docs/integration-review-2026-12-14.md` first.** Austin's review of phases 6-7:
  what must be finished and validated before phase 8, and the status ladder every audit
  entry must use (configured is not tested, tested is not played).
- Item effects: `set.rs` `FX_NAMES`/`fx_of`, `Threshold::fx`, `Bonus::fx`, `Bonus::procs`
  (a Vec with the worn piece each belongs to), `ON_HIT`; sets of one piece are allowed and
  may share their piece with a real set (`content.rs`); `Character::set_fx`,
  `set_effect`, `set_count: [u8; 3]`; `worn_sum` and the on-hit sums in `hurt_monster`
  include set effects; mana refund where an ability is paid for; hit procs in
  `hurt_character_by`. `devices.rs`: a device stays while any worn item is its `gear`.
- Content: device `ring-slipstream`, twelve `effect-*` rows.
- Tests: `equipment.rs` `every_proc_fires_on_its_trigger_and_not_before` (33 procs),
  `ring_effects_do_what_they_say`.
- The Last Breath test line overstates: the heal seen includes the hp the test loop did
  not reset; the assertion is only "more than 20% came back in one tick".

### 2026-12-14: real food (protocol 71)

- Austin corrected cooking: food is its own consumable category, not a second way to make
  potions. `item.rs`: slot `FOOD`, `FOODS`, `food()`, `RES_FOOD` (food ids follow the fish
  inside the resource id range, so every stack, bank, trade and Market path already
  handles them; `item()` reports slot `FOOD`). `workshop.rs`: `BREWS` back to four,
  `Cook`/`COOKS`, `OP_COOK`. `stations.rs` cooks; `world.rs` `Character::food`,
  `food_ticks`, `eat`, `restore_food`, flat stats in `recompute`, `UseItem` eats one of a
  stack. Server: `food=` save field, three bytes at the end of the inventory message.
  Client: Cook tab (six rows in the room of four brews; seen in a screenshot, nothing
  overlaps), a chip with the bonus and minutes (not seen: headless cannot eat).
- `itemdef::SLOT_IDS` was out of step with the slot numbers (token read "material",
  resource read "tool"); the table is right now, but rows already in `items.json` keep the
  slot text they were written with (14 old rows say the wrong slot; harmless, only text).
- Icons: `tools/make_food.py` stand-ins, keys `food/0`..`food/5`.

### 2026-12-14: real food icons (no protocol change)

`tools/import_food_icons.py` replaces the six `food/*` stand-in cells with cooked fish and dish
pictures from the archive (fishing pack 912940, food pack 272220); keys unchanged. Mapping in
docs/asset-mapping.md "Food icons".

### 2026-12-14: enemy-kind and dungeon limits widened (protocol 72)

- Austin's integration review, item 1. Entity records are 9 bytes: the ninth (`EntityRec::ext`)
  is a monster's kind, so `MAX_ENEMIES` is 250 (was 128, seven bits). `monster_bits` no longer
  takes the kind; its bits 5-11 are free (meant for telegraph state). Server `frame.rs` carries
  the kind in bits 48-55 of the packed row. Client `Ent.ext`, `Ent::kind()`.
- `MAX_DUNGEONS` 64 (was 16). Key ids 121-136 stay with dungeons 0-15 for ever (`KEY_FIRST`);
  dungeons 16-63 get `KEY2_BASE` 0x240-0x26F. Ids 137-139 stay free. Registry: 48 key rows
  added (712 designs).
- Cost: one more byte per entity record in every snapshot.
- Devices still have 7 kind bits in their record (128 device rows).
- Tests: `item::tests::dungeon_keys_keep_their_ids_past_sixteen`, protocol entity tests with
  kind 249. Not done: no pack with more than 128 enemies has been loaded and drawn.

### 2026-12-14: telegraphs (protocol 73)

- Integration review item 2. `shared/device.rs`: `DeviceDef.mark` (`Mark{shape,len_x10,width}`,
  `MARK_RING/CONE/LINE`), `DeviceDef.delay`. `shared/monster.rs`: `Attack.warn` (device + 1).
  `kernel/world.rs`: `winds` (monster, phase, attack, aim, tick), `attack_base`, the monster
  pass lays the mark a mark's life ahead and fires at the kept aim; `monster_attack(.., locked)`.
  `kernel/devices.rs`: `place_mark`, `armed` and the pulse clock respect `delay`.
- Wire: `server/frame.rs` sends a device's heading in the ninth byte and a mark's fill as its
  hp31. Client: `render.rs` `mark`, `gfx.rs` `Canvas::sector` and `Canvas::band`.
- Content: four `warn-*` rows appended to devices; 16 attacks on the six slice bosses carry
  `warn`; three pools wait 30 ticks.
- Docs: gameplay.md "Telegraphs". Open: sound cue, bots do not dodge marks, other bosses.

### 2026-12-14: dungeon loot tables (protocol 74)

- Integration review item 3. `shared/dungeon.rs` `Loot{from, def, per_1000}`,
  `DungeonDef.loot`; read in `Content::parse` after the item registry (keys from items.json),
  written back by the pack writer. `kernel/world.rs`: `KillLoot.kind`, the table is rolled in
  `roll_loot` after everything else and joins the same bag.
- Content: tables on quarantine-sector, dead-observatory, convergence (gameplay.md "Dungeon
  loot tables"). Missing designed items are listed there.

### 2026-12-14: real-damage dungeon runs (protocol 75)

- Integration review item 4. `kernel/tests/dungeon_runs.rs` `run(dungeon, classes, level, gear,
  limit, drop_out)`: a `Harness` of residents, placed at the pocket's entrance and `summoned`.
  "Cleared" means the boss died by a blow (`hp <= 0`), not that the instance closed empty.
- Findings and the table: gameplay.md "Real-damage runs". The slice dungeons fail this measure.
- `config::monster_dmg` slope past danger 10 halved. `Senses::objective` + `brain.rs`: residents
  go to a sealed boss's controls.
- Next: tune Quarantine Sector, Dead Observatory, Convergence against this test (enemy rows'
  hp/damage, minion counts, objective seconds), keeping the older dungeons as the yardstick.

### 2026-12-14: what the real-damage runs found (protocol 76)

- BUG fixed in `world.rs` (kill handling): `def.boss` alone no longer clears a dungeon; the
  monster must be the instance's last (`inst.first + inst.count - 1`) or the Abyss's final boss.
  Before, a miniboss kill opened the exit, counted the clear (journey, legacy) and closed the
  instance after `CLEARED_SECS`.
- `MonsterView.untouchable`; `brain.rs` dungeon targeting prefers what can be hurt (range 11).
- Content tuning: Quarantine Sector rows, Convergence style keep, Architect aggro 11,
  Architect's Hand stream. Table and reasons: gameplay.md "Real-damage runs".
- `RUN_TRACE=<dungeon id prefix>` and `RUN_STATS=1` print a timeline and the party's numbers
  from `dungeon_runs.rs`.

### 2026-12-14: support earns loot (protocol 77)

- Integration review item 5. `Character.support/support_at`, `World::support`, `World::helped`
  (boss, character), `heals` tuples carry the caster. Points and the line in `config.rs`
  (`SUPPORT_*`). Looters = damage dealers + supporters (kill handling in `world.rs`).
- Not saved: support points are a 20 s thing; `helped` lives until the boss dies or its
  pocket reopens.

### 2026-12-14: mastery rewards (protocol 78)

- Integration review item 6. `legacy::MASTERY_REWARDS`, `mastery_bonus`, `mastery_reward_text`;
  `Character.mastery`; `World::sync_mastery`; `recompute` adds the bonus. Record window writes
  the next rank's reward between the class name and the rank (checked at 1280x720).
- Not saved on the character: the rank is derived from the saved record (`legacy=`).

### 2026-12-14: blueprints and production counts (protocol 79)

- Integration review item 7. `workshop::Blueprint` rows from `world.json` `blueprints`
  (`Content.blueprints`), `OP_BLUEPRINT` in `kernel/src/stations.rs`, client `plans_job`
  (Forge "Plans" tab, four to a page; asks for the record through `Shop.want_record`).
- `Legacy.made` (+ `made_n`): counted at craft, tool, smelt, brew, cook and blueprint; on the
  wire after mastery, in the save as a fifth part; Record window tab "Made" (`--station record:made+demo`).
- Trap found: a visitor's herbs and essence are pack stacks, so `burn_materials` must run
  before any pack copy is written back. Cooking had that bug (herbs and essence came back).
- Headless: `--station plans` opens the tab.

### 2026-12-14: item statistics in items.json (protocol 80)

- Integration review item 8, first part. `ItemDef.stats` / `ItemDef.power`, written by
  `lotl --item-registry content` (all 712 rows rewritten once, nothing changed in play).
  `Item::bonus` and `Item::power` read the row through `itemdef::stats_of`; `code_stats` and
  `code_power` are the defaults for new rows only. `Item::design()` gives a copy's DefId.
- The override table is process-wide and set by the last `Content::parse` (like names). Tests
  that load an edited pack go in their own file (`kernel/tests/item_rows.rs`).
- Fixed: the item catalogue computed Untiered weapon damage from tier 11 instead of its power.
- Tooltips "Damage +N%" follow `power`.
- Compatibility audit (same day, no protocol change): `persist.rs` test
  `every_design_survives_a_save_the_bank_the_forge_and_the_market`. It found the retired
  families' 24 pieces without registry rows: `item::retired_defs`, rows written `retired`.
  `Registry::generated()` now includes them, so filter `!retired` where only live designs are meant.

### 2026-12-14: item instance ids (no protocol change)

- `kernel/src/copies.rs` (module `world::copies`; the name `instances` was taken by the
  realm instances). `World.inst`, `Bag.tags`, `settle_instances` at the end of `step`,
  `restore_instances`, `instances_of`, `check_instances`, `holds_instance`, `instance_at`.
- Ids follow items by comparing slots tick to tick, so item code is untouched. Keep moves
  inside one tick. Spec section 3.3 has the rules.
- Server: `ids=` / `vids=` save fields (`ids_field`, read last in `restore_saved`),
  `persist::appender` and `items.log` in the world's data folder, serials started from the
  clock and `cfg.here`.
- Local test servers: capture the pid in the same subshell that starts the server; a stale
  pid file left one running on 7777 once.

### 2026-12-14: Untiered redesign (protocol 81)

- Integration review item 9, most of it. `itemdef::PatternRow` / `Pattern` /
  `use_patterns` / `pattern_of`; `item::FireSpec` gained `shot` and `dmg_pct`;
  `item::fires_as_event`, `item::weapon_reach` (bots and the client's reach text use it).
  Reach cannot be shortened by `range_pct` (the wire's reach steps only stretch): use a shot
  row with a shorter life.
- `set::FX_COUNT` 13: `FX_RESIST` (`Character::resisted`, both enemy-shot inflict sites),
  `FX_SUMMON` (in `deploy_from`, devices that follow or fire), `FX_EQUAL` (end of
  `recompute`). `set::fx_text`, `Threshold::lines`, `effect_lines`, `set_lines` feed the
  tooltip (`ui::item_tip`).
- Content: 9 `ut-*` shots appended, 10 `pattern`s, 24 `effect-*` set rows (68 sets).
  Multi-shot volleys: several shots of one volley can hit one target when the fan is tight;
  the measured table is single-target.

### 2026-12-14: enchantment triggers and swap checks (protocol 82)

- `Effect::OnKill(status)`, `WhenHit(status)`, `KillHeal`; `ENCHANTS` is 85 long. Kinds
  72-79 are blank on purpose: `AWAKENED_BASE` (64) + family reaches them for families 8-15,
  and a Divine staff already holds kind 72. New enchantments go after 84.
- Hooks: `hurt_character_by` (hit that hurt, `Character.when_hit_at` rest) and the kill
  handler beside `pets_on_kill`.
- `swapping_equipment_resets_nothing_in_the_players_favour` in `equipment.rs` is the swap
  rule test (register item 12); it found nothing to fix.
- `dungeon_runs.rs` `run_in(.., sets: true)` dresses every bot in its class set; Convergence
  aggro ranges lowered (enemies.json). Table in gameplay.md "Real-damage runs".

### 2026-12-14: shields, channels, mark-and-return, secondary attacks (protocol 83)

- `class::Ability` gained `ward`, `channel`, `recall`; `class::channel_step` and `cast_wait`
  are shared by the server and the client's cooldown prediction; `RECALL_REACH` 14 tiles.
- `Character.ward`, `key_was`, `channeling`, `mark`; `status::WARDED` (35, `COUNT` 36). The
  shield is taken off in `hurt_character_by` before health; `World.heals` carries the
  shield's time as its eighth field.
- `set::ON_ATTACK` (3): `Character.set_attack` (kept by `recompute`) and `set_count[3]`;
  three `effect-*` rows and three `secondary-*` devices in world.json (71 sets, 53 devices).
- Fix: an ability's own step sets `last_pos`, so it no longer earns the two seconds of
  Invincible meant for portals.
- Tests: four in `kernel/tests/abilities.rs` and `equipment.rs`
  (`secondary_attacks_fire_on_the_volley_they_name`).
- `kernel/tests/builds.rs` (`three_builds_per_class_measured`) prints the table that is in
  gameplay.md "Three builds per class, measured": run it with `--nocapture` and paste the
  rows again after any change to weapons, abilities, sets or armour.

### 2026-12-14: stagger meter, destructible hazards, enemy forms (protocol 84)

- `monster::Stagger` (`MonsterDef.stagger`, enemies.json `stagger`), filled in
  `hurt_monster`; `Monster.stagger`, `stagger_from`, `stagger_rest`; `Monster::state` says
  staggered for it too.
- `devices::hazards_struck` + `World.foe_targets`: players' bullets hit an enemy's device
  that has `hp`.
- `Phase.becomes` (enemies.json phase key): `Monster.forms`, `first_kind`, `unform()`;
  the change happens at the phase's opening and the new row's phases run from the next
  tick; undone on a rested fight, a respawn, a reopened pocket, or a cold monster.
- The real-damage table in gameplay.md was run again (Quarantine 4 of 6, Observatory 6 of 6).
- Convergence pass 3: attack damage of rift-guardian, convergent-entity, world-fragment,
  architects-hand and the-arbiter times 0.8 (enemies.json); bots clear it for the first time
  (mixed eight). `dungeon_runs.rs` asserts one clear.

### 2026-12-14: integration review 2 recorded

- Austin's second review is in `docs/integration-review-2-2026-12-14.md`; its work list is
  `docs/roadmap.md` "Register 2". Protocol 84 (059d474) was released to the test server
  on his card (run 49275184988).

### 2026-12-14: weapon families measured on six situations (protocol 85)

- `kernel/tests/families.rs` prints the table in gameplay.md "Weapon families where they
  differ"; `builds.rs` table pasted again. Run both with `--nocapture` after weapon changes.
- `class::FAMILY_WEAPONS` Hammer (58, 80), Scythe (38, 56); shots.json `hammer-smash`
  pierces; world.json form `bear` damage 60; a form's own attack multiplies by the worn
  weapon's shot count (`world.rs`, fire path).

### 2026-12-14: Untiered power budgets and whole-power builds (protocol 86)

- `tools/ut_budgets.py` writes `power` / `stats` of every Untiered row from the danger of
  its source (table in gameplay.md "Untiered power budgets"). Run it again after changing
  the table; `item::UT_POWER` is only the default for a row without `power`.
- `kernel/tests/builds.rs` rewritten: arena at the realm centre, targets that cannot die,
  four builds per class, columns for bullets stood and six targets, a whole-power index.
- world.json: Hollow Coven, Black Plague, Timekeeper thresholds gained health; Black
  Division's proc 60%.
- One flaky test seen once in a full run and green three times alone:
  `audio::mixer::tests::music_fades_in_crossfades_and_falls_silent`.

### 2026-12-14: tiers 7-10 drop by danger (protocol 87)

- `item::gear_tier_for` bands 11-13/14-16/17-19/20; `drop_for` boss roll past danger 10;
  `KillLoot.danger` (the monster's danger, or its tier) is what gear drops go by.

### 2026-12-14: review 2 item 5: residents read the ground
- `Senses::hazards_near` / `wounded_near`, `HazardView::depth`, `brain::danger` and `best_move` take hazards;
  breakable hazards shot first; long weapons kept at length; healers heal and go to others; shields under fire.
- Convergence enemies back at designed damage (e5931f9's x0.8 undone). Bot runs: Quarantine 6/6,
  Observatory 6/6, Convergence 1/6 (mixed eight). `dungeon_runs.rs` asserts Quarantine >= 5.
- No protocol change (server-side behaviour and enemy numbers only).

### 2026-12-14: review 2 item 7: item integrity (protocol 88)
- `copies.rs`: `What::Quarantined/Released` replace `Duplicate`; `Instances.suspect` and `.quarantine`;
  `restore_quarantine` (always call before `restore_instances`), `release_quarantined`, `discard_quarantined`.
- `store.rs`: `commit` (journalled batch), `recover`, `instance_ids`, `duplicate_ids`; the saver sends
  what changed as one batch. `main.rs --scan-items`. `game.rs`: recover + scan at start, `quar=` field,
  admin ops 22-24; client admin panel buttons on the Give row.
- Austin's order (12:04 UTC): integrity and scalable content ids before mass content.

### 2026-12-14: review 2 item 4: scalable content ids (protocol 89)
- Enemy, device and shot kinds are `u16` in shared, kernel, server, client, editor and dev. Wire: enemy 15
  bits (`monster_bits` takes the kind; `EntityRec::kind()`), device 9 bits (`device_bits`), shot 10 bits
  (`VolleyMsg`); record sizes unchanged. `content::MAX_ENEMIES` 32,000, `MAX_SHOTS` 1,024, `MAX_DEVICE_KINDS` 511.
- Client `Ent::kind()` (enemy) and `Ent::device_kind()`; never read `ext` or the bits by hand.
- `Mission.target`, `EventView.boss`, `Legacy.bosses/dungeons` keys, `Blueprint.boss` are u16.
- Dungeons stay u8 / 64 (keys); the way to widen is in ARCHITECTURE-SPEC "Content ids".
- When writing `x as u8` for an enemy, shot or device number: don't. It compiles and truncates.


## 2026-12-14: stack counts, skilling audit, six unique rewards (protocol 90)

- Austin mined three veins and saw one ore: the kernel was right, the client only drew stack
  counts on `MATERIAL`. `client/src/ui.rs`, `barter.rs` now draw them for `RESOURCE` and `FOOD`
  too; shift-click from a bag stacks resources and food; Market header, bank and coin tooltip
  use short gold labels. New test `gathering.rs::every_node_kind_adds_up_over_several_nodes`.
- Register 2 item 6: Vial of Black Rot, Event Horizon, Realitybreaker, The Origin, Mantle of
  Creation, Architect's Seal exist (appended to `UT_ITEMS`; the Seal is shared ring 41, so
  `UT_RING_BONUS` has 41 rows). Slots, classes, numbers are Claude's provisional picks; table
  in gameplay.md "Dungeon loot tables". `tools/ut_budgets.py` has `ITEM_DANGER` for single
  pieces with a known dungeon. Pinned counts: 742 designs, 76 sets, 21 shared rings.

### 2026-12-14: own icons for the six unique rewards (art thread)
- New icon key scheme `def/<items.json key>` for an Untiered item's own picture. Client
  `assets.rs` `Art::def_icon_key(g)` (Untiered only, key present in the atlas) is tried before
  `icon_key()`; the item catalogue uses it too. No protocol change.
- `tools/import_unique_icons.py` appends six cells (Vial of Black Rot, Event Horizon,
  Realitybreaker, The Origin, Mantle of Creation, Architect's Seal); sources in
  `art-src/icons/unique/`, table in asset-mapping.md. To give another Untiered item its own
  picture, add a PICKS row with its items.json key and re-run.


## 2026-12-14: forge plans (protocol 91)

- Blueprints as drops, tradeable, and rare recipes: `item::PLAN` slot, one id per blueprint
  row from `0x280` (`item::PLANS` = number of rows; bump it and run `lotl --item-registry
  content` when a blueprint row is appended; never insert a row). `Command::UseItem` on a plan
  learns it (`Legacy::learn`, `Legacy.plans`). `Blueprint::plan_only()` = `kills: 0`.
  Names come from `workshop::use_plan_names`, set in `Content::parse`. 750 designs.

## 2026-12-14: feats and titles (protocol 92)

- `shared/src/feat.rs`, `world.json` "feats" (append-only, at most 250): challenges and
  achievements derived from `Legacy`, titles worn via `ACT_RECORD` a=1 (`World::wear_title`),
  `S_TITLES` broadcast next to `S_NAMES`, Record window Feats tab (`--station record:feats+demo`).
  Adding a dungeon: raise the count of feat "every-dungeon".

## 2026-12-14: content report (phase 8 tooling)

- `shared/src/report.rs`, `server --content-report`, docs/content-status.md (generated; a test
  in encounters.rs compares). Dungeon row `status` = ladder id, set by hand with evidence.
  After any content change: `server --content-report --content content > docs/content-status.md`.

## 2026-12-14: admin free shop and god mode (protocol 93)

- `/admin` Items tab (client `admin.rs` `shop_list`, built from `item::all_defs()`, nothing to
  maintain), `AD_GIVE` -> `World::admin_give`; `AD_GOD` -> `Character.god` (Invincible every
  tick, full health and mana; save field `god=1`). docs/dev-client.md.

### 2026-12-14: real effects for shots and devices (art thread)
- Austin: swap placeholder projectile sprites and effects for real VFX from his packs.
  `tools/import_vfx.py` (PVFX Foundry, CC0) gives 13 shots a picture (10 had none; axe-cleave,
  scythe-sweep, ut-void-bolt had borrowed ones) and 24 devices effect art.
- Client: `props.rs` `Props::devices` reads every `dv-<device id>` entry; `render.rs` draws it
  for a device with no skin instead of the bead marker, stretched to its pulse/trigger/body
  reach when `fit`. Devices without an entry still draw the marker. No protocol change.
- New device or shot rows: add a pick to `DEVICES`/`SHOTS` in the tool and re-run it.


## 2026-12-14: Potion of Recall and softcore (protocol 94)

- Austin 13:37 UTC. `item::RECALL` (id 0x230), `World::place_tag/mark_recall/can_recall`,
  `Character.recall_to/recall_tag` (save `recall=`). Softcore: `Character.soft` (save
  `soft=1`), `PLAY_NEW_SOFT`, `World::fall_soft`, `config::SOFT_XP_PCT/SOFT_LOOT_PCT`,
  `item::KEYED_PACK_SLOTS` 12, `World::switch_mode` + `Legacy.mode_swapped`, `ACT_MODE`,
  client create screen buttons and the Insurance window's mode row. gameplay.md
  "Permadeath or softcore", "Potion of Recall". 751 designs.

## 2026-12-14: combined integration tests (register 2, item 13)

- New `crates/kernel/tests/integration.rs`: eight scenes where several things happen at once
  (see docs/roadmap.md register 2 item 13 for the list). Every scene ends with `World::audit`
  and `World::check_instances`.
- `World::hurt_monster` now ignores a monster that is already dead. Bullets, beams, devices
  and bleeding already skipped the dead; the tools' `strike` did not, and a second strike paid
  loot and the boss record again.
- Measured on the build machine: 200 residents use about 0.12 ms of a 33 ms tick; 50 players
  and 20 bosses firing in one room about 0.06 ms with up to 429 bullets in the air.
- Not covered: real sockets with delay or loss. No protocol change (94).

## 2026-12-14: softcore by Austin's directive, mode multipliers, one requirements document (protocol 95)

- Austin's Integration Review 3 and his Revised Softcore, Permadeath and Economy Directive are
  saved word for word (docs/integration-review-3-2026-12-14.md,
  docs/softcore-economy-directive-2026-12-14.md) and merged in
  **docs/consolidated-requirements.md**: requirements in force, superseded decisions, and
  Register 3 (23 items), the open-work list from here on.
- `World::fall_soft` destroys the whole pack, its coins and the quick slots (insured items
  aside); nothing is dropped. `World::switch_mode` converts permadeath to softcore only and
  marks `Character.converted` (`soft=2`). `Legacy.mode_swapped` is still read and written but
  no longer decides anything.
- 28 reward knobs (`tune::MODE_BASE`, `Tune::mode_pct`, `world::loot_category`); the old
  `config::SOFT_XP_PCT` / `SOFT_LOOT_PCT` are gone. `give_reward` takes the category.
- Mode on character cards, nameplates (`S_TITLES` four-byte entries) and the Insurance window.
- `kernel/tests/integration.rs` has twelve scenes now (four on death). Found and closed: a
  hit on a dead character was another death; a strike on a dead monster paid again.
- One economy: nothing in the code separates the modes at the bank, Market or trade, and a
  test trades across them. Do not add such a limit.

## 2026-12-14: economy telemetry and item values as content (protocol 96)

- `kernel/src/econ.rs`: counters by character mode (`World.econ`), fed at the command loop
  (gold made and removed, Market volume, crafting use are read off the ledger before and
  after each command), at deaths, drops, kills, level-ups, clears and gathering. The server
  writes `economy.tsv` every ten minutes. `Character.tester` (god mode, admin shop) keeps a
  character out of it and off the account record.
- `items.json` rows may set `"value"`; `town::default_price` reads it first, `code_price` is
  the old table. Test alone in `kernel/tests/item_values.rs` (the table is process-wide).
- `Instance.opened`, `Exchange.traded` added for the counters.
- docs/economy-config.md: where each economic number lives, and what is still code.

## 2026-12-14: Primordial Grove, the first phase 8 dungeon (from Austin's main chat; still protocol 96)

Full list in `docs/main-chat-work-log.md` section 1; audit it before building on it.
- Primordial Grove (danger 11): four enemy kinds, The Ancient Stag, The First Beast as wolf,
  bear and great bird (the first shipped enemy forms), Brambles hazard, three Elder Roots to
  restore, its own loot table, forge plan 9 (Heart of the Wild), feats Wildborn and Beastbane.
- A boss that changes form is credited as its first row (`world.rs`, server-only, no bump).
- `remove_enemy` follows `becomes`.
- Real-damage runs: cleared by 5 of 6 parties. Region outside the dungeon not built (no danger 11
  ring yet); portal drops in Frostfang Reach.

## 2026-12-14: lore and progression plan for danger 11-20 (docs only, from Austin's main chat)

`docs/lore-and-progression-plan.md`: the story thread (the Architect's collection of broken
worlds), recurring hidden touches (fragments, rare wanderers, paired boss drops, feat titles),
and per-level enemies, skins, biomes and story beats for danger 11-20. A proposal for Austin;
no UI text. Logged in `docs/main-chat-work-log.md` section 2.

## 2026-12-14: drop rate calculator (tools only, no protocol change)

- Austin asked for a local tool to check drop rates without grinding. `tools/drop-calc/`:
  `build.py` compiles the game's own loot code and the content pack to WebAssembly
  (`sim/`, its own Cargo workspace) and writes `drop-calc.html` (not committed; one file,
  opens from disk). Pick an enemy or boss, permadeath or softcore, class, Fortunate per
  piece, Elixir of Fortune, server loot boost, pet Forager, kills; the grid shows each item's
  count, 1 in N, first kill, rarity spread, bag colour and the 200K-kill long run. Pin a run
  to compare, download CSV, try knob changes.
- `World::roll_loot` is private, so `sim/src/lib.rs` `Sim::one_kill` mirrors its steps. Test
  `matches_the_real_world` kills the same monsters in a real `World` and compares rates
  (4,000 realm kills, 1,500 lucky boss kills: gear, potions, eggs, mean tier, Common share all
  agree). **Change `one_kill` with `roll_loot`** and run `python tools/drop-calc/build.py --test`.
- Seen with it: dungeon-table rows (`dungeon::Loot`) drop through `item::def_gear`, so those
  unique and set pieces always arrive Common with no enchantments.
- No game code changed. Docs: tools/drop-calc/README.md, main-chat-work-log.md section 3,
  testing-and-tools.md, gameplay.md "Loot and XP", ARCHITECTURE-SPEC decision log, roadmap.md.

## 2026-12-14: Crownless Keep (danger 13) and Austin's new directions (main chat; still protocol 96)

- Crownless Keep: seven enemy rows, Grave Mist and Royal Banner devices, loot table with the
  first paired drop, forge plan 10 (Kingsbane), feats Kingmaker and Regicide. 6 of 6 bot parties
  clear it. `item::PLANS` 10. Details: `docs/main-chat-work-log.md` section 4.
- Austin's 16:24 UTC directions (no release until finished, no placeholder art, world regions to
  danger 20, elites dropping high-tier portals, one dungeon per event boss, story basis) are
  Register 3 M1-M6 and log section 5.

---

## 2026-12-14 (main chat): Grove beasts drawn from the pet animal sheets

Austin asked for no stand-in sprites (Register 3 M2). The Primordial Grove's stag, primal bear,
thornbeast and wild guardian now use the animal and dinosaur sheets pets already ship, through
new rigs made by `tools/beast_skins.py`; the First Beast's wolf form is a larger, darker Dire
Wolf. New test `crates/draw/tests/enemy_art.rs` checks that every enemy skin draws. Birds,
shot and device pictures are still missing: see `docs/asset-mapping.md` and section 6 of
`docs/main-chat-work-log.md`. No protocol bump (content and a test only).

---

## 2026-12-14 (main chat): open world to danger 20 parked on a branch

The map's size is capped by the wire (1/16-tile u16 positions, whole map under 4,096 tiles),
so twenty rings fit only at half today's width. The work is on branch
`lotl/world-20-rings-wip`, not main, until Austin picks: rings half as wide, or positions
sent per realm square so islands can grow. See section 7 of `docs/main-chat-work-log.md`.
No code change on main.

---

## 2026-12-14 (main chat): realm elites drop higher dungeons' portals

Register 3 M4. Dungeon rows may name `realm_elites` `{from_ring, per_1000}`: a lair boss that
far out may leave a portal to it. Grove from ring 9, Observatory and Keep from ring 10. Test
`realm_elites_far_out_leave_portals_to_higher_dungeons`. Details: section 8 of
`docs/main-chat-work-log.md`. No protocol bump (server-side).

---

## 2026-12-14 (main chat): world event bosses' own dungeons, first four (protocol 97)

Register 3 M5. Dungeon rows with `"event": true` open only where their event boss falls as
the world event (120 s portal, news line); no key, shop, reward key or mission leads there
(`DungeonDef::keyed`). Built: Titan's Breach, The Dread Court, The Prime Foundry (danger 8),
Rimefather's Hall (danger 9). Forge plan ids now skip page-0-only low bytes (rows 12+).
Device pictures for six older objectives and hazards. Details: section 9 of
`docs/main-chat-work-log.md`. **Protocol 97.** Next: the other four holiday bosses'
dungeons; then the instance architecture Austin asked for (each realm, Pocket Dim and dungeon
its own instance and coordinates, worlds to danger 20).

## Instances for every realm, Pocket Dim and dungeon: design (2026-12-14, main chat, docs only)

Austin asked (17:29 UTC) for true instance separation instead of one flat map per world,
built to scale to 20,000+ players, realms procedurally generated and harder outward from the
entrance to danger 20, and lore names that weight a realm's biomes, modifiers and seed. The
design is ARCHITECTURE-SPEC.md section 4b, built in stages A-G on `main` (A: instance records,
server only; B: viewer-relative positions; C: separate terrains and `S_ENTER`; D: chunked
realms with 20 rings, folding in `lotl/world-20-rings-wip`; E: `realm_names`; F: parallel
stepping; G: gateway and instance hosts, later). Register 3 M7 and M8; M3 updated;
architecture.md notes the change; main-chat-work-log.md section 10. No code or protocol
change in this commit.

## Stage B of the instance plan: positions read nearest the viewer (2026-12-14, main chat, protocol 98)

First code stage of ARCHITECTURE-SPEC.md 4b (Register 3 M7). Snapshot entity records and
volley origins keep their 1/16-tile u16 positions, but the u16 now wraps every 4,096 tiles
(`protocol::wire16`, used by `frame.rs` `wire`), and receivers read each as the value nearest
their own exact position from the snapshot head (`protocol::near16`: the client's
`Game::anchor`, the headless bots). Inside 4,096 tiles the bytes are exactly what they were;
past it, what is in view still reads right, so this part of the wire no longer limits map or
realm size. Ground bags (`S_INV`) and portals (`S_PORTALS`) still carry absolute u16 tiles
(the map stays under 4,096 tiles until stage C or D). The design section now describes the
wrap instead of per-viewer offsets: records are still built once per tick and copied to every
viewer. Protocol 98 (protocol.md); architecture.md updated.

Tests: full suite, 0 failed; new `positions_wrap_and_read_back_nearest_the_viewer`
(protocol). Headless check: 20 bots on a local server, all in, 15 snapshots a second each,
11 records a snapshot, none dropped. Its tick p99 check read 8.8-8.9 ms against the 8 ms
budget on this 4-core cloud machine; the protocol 97 server measured 9.3 ms there with nobody
playing, so that is the machine, not this change (the change only drops a clamp). Bots of
protocol 98 are refused by a protocol 97 server, as they should be.

## Austin's waystone, generation and scale directions; stage C1, each place keeps its own tiles (2026-12-14, main chat, no protocol change)

Austin (18:07 UTC): waystones and friends as minimap icons (hover for name and danger, click
to teleport), a 10 second cooldown after any teleport, realms generated whole by the server
before anyone enters (no on-demand generation), 2,000 players per machine as two worlds,
scale by machines, load test the limit later. ARCHITECTURE-SPEC.md 4b.7, 4b.8 and the stage
table now say so (stages T and L added; the first draft's on-demand chunks dropped);
Register 3 M9-M13; main-chat-work-log.md section 12.

Stage C1 (main-chat-work-log.md section 13): `terrain::Grid`; every realm, Pocket Dim's
platform and each dungeon slot keeps its own tiles and the map-sized array is gone. Every tile
reads as before (prints of two whole maps taken from the old array match), so no protocol
bump. Tests: 331 passed, 0 failed (new
`each_place_keeps_its_own_tiles_and_reads_as_the_one_map_did`). Headless check: 20 bots on a
local server, all in, tick p99 6.3 ms of 8, snapshot gap p99 70 ms.

## Stage T: friends on the minimap, click to teleport, 10 s cooldown; Austin on waystones (2026-12-14, main chat, protocol 99)

Austin (18:15 UTC): a waystone works only once the character has reached it, kept per realm
and wiped when the realm closes (ARCHITECTURE-SPEC.md 4b.8, register M9; built at stage D).

Stage T (main-chat-work-log.md section 14): new `S_MATES` (0x29) lists each player's friends and
clan members out in the same realm, anywhere in it, once a second when it changes, with the
seconds left on the teleport cooldown. The minimap shows them, hover says who and whether you
can teleport, a click sends `/tp name`. The 10 s cooldown now rounds up (it let a teleport
through with under a second left). Changed: `protocol/src/chat.rs`, `protocol/src/lib.rs`
(PROTOCOL 99), `server/src/game.rs` (`mate_lists`, `mates_out`, `tp_wait`, `mates_tests`),
`server/src/social.rs`, `server/src/clans.rs`, `client/src/game.rs`, `client/src/ui.rs`; docs
protocol.md (99), social-and-admin.md, ARCHITECTURE-SPEC.md (4b.8, stage T, decision log), consolidated-requirements.md
(M9-M11). 333 tests pass.

## Stage D1: monster ids per place, bag and portal positions u32 (2026-12-14, main chat, protocol 100)

main-chat-work-log.md section 15. A monster's entity id is now numbered within its realm
(`World::monster_tag`), the rest past the largest realm block, so the world may hold more than
32,768 monsters (it already held 35,203 at 200 seats, and ids wrapped). Loot bag and portal
positions are u32 1/16 tile. Changed: `kernel/src/world.rs` (`MonsterTags`), `server/src/frame.rs`,
`protocol/src/lib.rs` (PROTOCOL 100, `wire32`, `BAG_BYTES`, `PORTAL_BYTES`), `client/src/game.rs`,
`kernel/tests/kernel.rs` (new test); docs protocol.md (100), ARCHITECTURE-SPEC.md (stage D1).
334 tests pass.

## Stage D2: twenty danger rings, realms twice as wide (2026-12-14, main chat, protocol 101)

main-chat-work-log.md section 16. `terrain::RINGS` 20, `TILES_PER_ROOT_SEAT` 160 (rings keep
their width), the 20-ring branch folded in (tiers, drops, lairs, veins), regions and points of
interest spread over 11-20, realm-elite portals from each dungeon's danger. Snapshot frame cell
index sparse and sleeping monster slots skipped: 10.5 ms a tick at 200 seats (7.1 before; 13.3
without the cuts). Shots `thorn` and `feather` have pictures. Changed: `shared/src/terrain.rs`,
`shared/src/zones.rs`, `shared/src/gather.rs`, `shared/src/dungeon.rs` (comment),
`kernel/src/config.rs`, `kernel/src/world.rs`, `server/src/frame.rs`, `client/src/ui.rs`,
`protocol/src/lib.rs` (PROTOCOL 101), `content/world.json`, `content/shots.json`,
`content/sprites/fx/PvThornShotFlight.png`, `PvWindBlade.png`, `art-src/vfx/pvfx` (two
effects), `tools/import_vfx.py`; tests in `kernel/tests` (abilities, devices, forms, kernel,
dungeon_runs) and `shared/src/terrain.rs`; docs world.md, protocol.md (101),
ARCHITECTURE-SPEC.md (stage D2), consolidated-requirements.md (M3, M4, M8), asset-mapping.md,
content-status.md.

## Austin's 2d-art repository catalogued (2026-12-14, main chat)

main-chat-work-log.md section 17. New `docs/art-catalogue-2d-art.md` (linked from README.md and
asset-mapping.md): every pack in `Cannabusy/2d-art`, used or not, unused art per unbuilt
danger 11-20 dungeon, and what is missing (bird of prey, drone). No art imported in this step.

## No Wilderness, one teleport cooldown; small pixel art (2026-12-14, main chat, protocol 102)

main-chat-work-log.md section 18. Austin removed PvP for good, so the Wilderness Ditch and the
fight lock on teleports are gone: R home and friend or clan teleports share one 10 s cooldown
kept in the kernel (`Character::tp_ready`, `TELEPORT_COOLDOWN_SECS`), shown top-right as
"Teleport N s". `WILD_RING` is now `OUTER_RING` (scorched ground, Overgrown portals). Wire 102:
`SELF_COMBAT` removed, `SELF_TP_SHIFT` carries the cooldown. Art from Austin's uploads via the
new `tools/import_small.py`: Sky Predator is a black grouse in flight; Snare Trap, Turret, Mine
and Seeker devices have pictures. The First Beast's bird form stays the winged imp (his lore).

## Waystones (2026-12-14, main chat, stage D3, protocol 103)

main-chat-work-log.md section 19. Each realm's generator places named waystones on road
plazas from ring 2 out (53 on a full realm). Walking within 4 tiles unlocks one for that
character in that realm (keyed by the island's seed, so gone when the realm closes); a click
on its minimap crystal teleports there with the shared 10 s cooldown (`ACT_WAYSTONE`,
`Command::Waystone`). `S_MATES` carries the reached bits. In the world: a glowing crystal (PVFX
`ambient/crystal-glow`). Terrain prints re-recorded.

## The Broken Vow: Vaela the Heartrender's own dungeon (2026-12-14, main chat, protocol 104)

main-chat-work-log.md section 20. Fifth world event boss dungeon (Register 3 M5): danger 9,
opens only where Vaela falls in Heartsong. Six new enemies on unused 2d-art demons (Caddric,
the Oathsworn as miniboss; Vaela, Keeper of the Broken Vow as boss), objective Vow Candles,
Untiered loot with paired rings, blueprint and Forge Plan 15 (Oathkeeper; `item::PLANS` 15),
two feats. Left: the Thornmother, Solgarath, the Hollow Harvester.

## Economy, loot and monetization audit package (2026-12-14, main chat)

main-chat-work-log.md section 21. Tooling only: no game code, content, balance, price or drop
rate changed, nothing deployed. New `tools/audit-export/` builds
`LotL_Economy_Audit_Package.zip` for an outside reviewer: `exporter/` (own workspace, links
`lw-shared`, `lw-kernel`, `lw-protocol`) dumps items, variants, loot rules, dungeons, classes,
combat formulas, crafting, prices, tuning knobs and the battle pass straight from the code;
`manual/` holds researched gold sources and sinks, market, death rules, events, missions,
store and infrastructure, each with code references, plus `FINDINGS.md`; `build_package.py`
joins them with the calculator, icons, source and a validation report. The drop calculator
now covers dangers 1 to 20, realm elites, seeds, exact per-kill chances, batch export and JSON,
and its tests compare against a real `World` kill for kill. Run from `LotL/`:
`python tools/audit-export/build_package.py` (output in `target/audit`).
Changed: `tools/drop-calc/sim/src/lib.rs`, `tools/drop-calc/template.html`,
`tools/drop-calc/README.md`, new `tools/audit-export/`; docs testing-and-tools.md, roadmap.md,
main-chat-work-log.md. No release.

## The Everspring: the Thornmother's own dungeon (2026-12-14, main chat, protocol 105)

main-chat-work-log.md section 22. Sixth world event boss dungeon (Register 3 M5): danger 9,
opens only where the Thornmother falls in Bloomtide. Six new enemies on Austin's 4-facing
Plant1 and Golem2 art (Bramblewarden miniboss; The Thornmother, Keeper of the Everspring
boss), Unwilting Bloom objective, Pollen Haze hazard, the Wild Hunt set and Heart of the Elder
Oak as loot, blueprint and Forge Plan 16 (`item::PLANS` 16), two feats. Left: Solgarath, the
Hollow Harvester.

## The Last Noon: Solgarath's own dungeon (2026-12-14, main chat, protocol 106)

main-chat-work-log.md section 23. Seventh world event boss dungeon (Register 3 M5): danger 9,
opens only where Solgarath falls in Sunfire. Six new enemies on the dinosaur pet sheets (Ashjaw,
the Noon Tyrant miniboss; Solgarath, the Sun That Would Not Set boss), Stilled Sundial
objective, falling-sky Untiered loot, blueprint and Forge Plan 17 (`item::PLANS` 17), two
feats. The Hollow Harvester's dungeon is left, at Austin's P3 (after the stability pass).

## Icons for the items the economy audit found without one (2026-12-14, main chat)

main-chat-work-log.md section 24. Austin's P2: 54 new atlas pictures from existing art
(`tools/import_derived_icons.py`): the 40 Untiered rings (`def/` keys, from his 2d-art
rpg arsenal rings) plus `Ring/11`, Sheath/0-8 and Sheath/UT (Katana pictures in a scabbard),
Empty Sheath, Shotgun/9 and /10 (recolours). The 5 pet eggs were a false positive (client
draws them from pets/eggs.png). Atlas and docs only; no code or protocol change.

## Stability pass, part 1: P0 integrity fixes (2026-12-14, main chat)

Register 3 S1-S6 (consolidated-requirements.md). Each was reproduced by a failing test first.
- **Softcore death and a crash.** `fall_soft` sets `World::save_soon`; the server saves at once
  (it already did for a permadeath). Before, a crash within 20 s brought the destroyed pack back.
- **Market offers on restore.** `World::restore_trade` no longer drops an offer whose slot is
  taken or out of range (it takes a free slot) or whose thing can no longer be listed (it comes
  back closed, `Exchange::restore_closed`, its holdings waiting to be collected); with no free
  slot it is paid out (`pay_out_offer`). `offer_parse` reads an offer past today's price or
  quantity limit back closed instead of as nothing.
- **Hand-over duplication.** `game.rs::handover` (was `release`) sends the leaving account's
  file through the saver with the newest state of every other account held, one journaled batch,
  after any save already queued, and waits for it (`store::SaveJob` with an ack). Before, the
  leaving file was written alone: gold or items just traded were on disk in both files.
- **Take-over after a crash.** `Store::take_over_read` finishes the dead world's journal before
  an account is taken over (also for orphans at start).
- **Durable writes.** `store::write_whole` flushes the file before the rename and the folder after.
- **Barter.** `barter_finish` checks every offered slot still holds what was offered; if not, the
  item comes off and both accept again. Before, a swap in the same tick as the last accept handed
  over the substitute.
Changed: `kernel/src/world.rs`, `kernel/src/exchange.rs`, `kernel/src/barter.rs`,
`server/src/game.rs`, `server/src/store.rs`; new `kernel/tests/economic_integrity.rs`; docs
consolidated-requirements.md (S1-S6), FINDINGS.md. No protocol change. No release.

## Stability pass, part 2: Austin's rulings (2026-12-14, main chat)

Register 3 S7-S10. Each has a test in `kernel/tests/economic_integrity.rs` that failed before.
- **Permadeath** (`World::fall_for_good`): worn, carried and quick-slot items and carried coins
  are destroyed in the step of the death; no public bags, no five-minute recovery. Coins count
  as `gold_burned` and econ `gold_removed`, items as `lost_to_death`. Bank, pets, stations and
  account progress stay. `PUBLIC_BAG_TTL` remains for other public bags.
- **Insurance removed**: `Command::Insure` does nothing (`ACT_INSURE` still parses, so no protocol
  bump). Saved cover from an older build is paid back into the bank at its old price on load
  (`restore_insurance`, `World::insurance_refunded`, minted in the ledger). `fall_soft` no longer
  keeps any pack item. The client's agent window now only converts Permadeath to Softcore.
- **Market**: no buy limit on weapons, abilities, armour and rings (`town::buy_limit`). Other
  limits (keys, eggs, materials) are unchanged. Abuse guards come with the P1 work.
- **Shop**: tiered gear T0-T3 only (`town::SHOP_GEAR_MAX_TIER`); prices unchanged.
- Changed test: `swapping_or_dropping_gear_at_the_moment_of_death_saves_and_copies_nothing`
  now expects the permadeath items destroyed, not bagged.
- Docs: gameplay.md (permadeath, insurance, mode table), economy.md (shop, buy limits),
  vision-and-rules.md, consolidated-requirements.md, FINDINGS 7 and 8.

## Stability pass, part 3: P1 telemetry, Market history, 64-bit prices (2026-12-14, main chat)

Register 3 S11-S16; tests in `kernel/tests/economic_integrity.rs` and `server/src/market_log.rs`.
- **Admin grants** (finding 3): `World::admin_gold` banks, mints in the ledger, marks the receiver a
  tester and adds to `Econ::admin_gold`; `admin_give` and `AD_ITEM` add to `Econ::admin_items`.
  economy.tsv gets an `admin` line after the two mode lines.
- **Calendar gold** (finding 1): `login_day` counts what it paid in `gold_made` and the new
  `calendar_gold` column (economy.tsv has 18 columns now; the new one is last).
- **Tax on a purse move** (finding 4): `move_purse` burns the tax of offers that trade on the way.
- **Market history** (finding 10): `Exchange::trades` (stamped by `Exchange::clock`, set each
  step; capped at `TRADES_KEPT`). The server writes `market-trades.tsv` every second and
  `market-prices.tsv` every hour (`server/src/market_log.rs`).
- **64-bit prices** (protocol 107): `TradeReq.price`, `OfferRec.price`, quote bid/ask/last/guide
  are u64; C_TRADE is 24 bytes. Client price fields are u64. `MAX_PRICE` (2B) unchanged.
  `QuoteRec.limit` is `NO_LIMIT` for equipment; the client says "No buy limit on equipment".
- **Abuse protection**: verified, not changed: offers into a used slot and malformed offers take
  nothing (`duplicated_and_malformed_market_requests_take_nothing`); the per-tick input cap and
  the 300 a second flood disconnect stay. No economic limit added.
- Docs: economy-config.md (telemetry, Market history), protocol.md 107, register, FINDINGS 1, 3, 4, 10.

## Stability pass, part 4: P2 investigation and text fixes (2026-12-14, main chat)

Register 3 S17-S20. Report: [docs/stability-pass-p2-investigation.md](docs/stability-pass-p2-investigation.md).
- **Tooltips**: `Item::describe` kept no tier byte, so 39 Untiered rings and armours showed the
  stats of the first item sharing their id (Architect's Seal read "+180 HP +8 DEF"; it is HP 120,
  ATT 7). Fixed; test `every_untiered_tooltip_shows_its_own_stats`. Kill procs that need a status
  now say "Every kill of a Cursed enemy" (`set.rs`, test). Device `set-hex-circle` renamed
  "Hex Circle" (it shared "Binding Circle" with a ring). gameplay.md numbers corrected.
- **`key_for`** now only picks dungeons a key opens (finding 14; test).
- **Not changed (Austin's decision)**: gear and potion chance flat past ring 10; dungeon table
  drops plain Common; Untiered items in the generic pool and 15 effect rings counted twice; six
  unique rewards differ from their approved identities; "Budas Blessing" name vs docs.


## Stability pass, part 5: asset-path abuse and stress tests (2026-12-14, main chat)

Register 3 S21-S22. Report: [docs/stability-pass-load-report.md](docs/stability-pass-load-report.md).
- `kernel/tests/asset_paths.rs`: random commands on every gold and item path with disconnects,
  deaths and purse moves; books and copies checked after every step. Passes; no code changed.
- `kernel/tests/stress.rs`: `extremes_hold` (largest balances, every offer slot at the top price
  and quantity, save and reload compared) passes; `load_report` (ignored) times one world.
- Measured: 500 players average 19 ms a step, 1,000 average 53 ms against the 33 ms budget, so
  the 1,000-a-world target in ARCHITECTURE-SPEC 4b needs its speed work first.

## Stability pass, part 6: cross-world Market requirements, package tooling (2026-12-14, main chat)

Register 3 S23-S24.
- [docs/cross-world-market-requirements.md](docs/cross-world-market-requirements.md): what one
  Market shared by all worlds must guarantee (exactly-once fills, real escrow, durability before
  acknowledgement, deterministic worlds, migration, tests). Design only; two questions for Austin.
- `tools/audit-export`: manual files updated for Austin's rulings (death rules, insurance
  removed, no equipment buy limit, telemetry, history, 64-bit prices, load numbers); new package
  files: item_utility_benchmarks.csv, named_item_acquisition_paths.csv, integrity_test_results.md
  (`--tests FILE`), stability-pass reports, proposed_changes_and_migrations.md,
  balancing_audit_data_needs.md. Equipment shows no buy limit; insurance fields dropped.

## Protocol 107: 1,000 players a world (2026-12-15, main chat)

Austin's "Protocol 107 Stability Review and Next Development Authorization", priority 1.
Register 3 S25. Report: [docs/performance-1000-report.md](docs/performance-1000-report.md).
- Profiled first (`kernel/src/prof.rs`, feature `profile`, off in normal builds;
  `stress.rs::profile_phases`): monsters, the monster grid and the poison scan walked all
  539,033 monsters every step although most stood idle with nobody near.
- **Sleeping monsters** (`kernel/src/dormancy.rs`): a settled monster in a chunk with no
  character near is skipped by the monster loop, sits in a fixed grid layer and is skipped by the
  poison scan; it wakes when anything could matter, and its idle stroll is replayed exactly.
  `dormancy_changes_nothing` (and `_at_scale`, ignored) compare whole worlds with and without it.
- **Frames** (`server/src/frame.rs`): records are written only where a player can see, and a
  sleeping monster's record is reused; `partial_frames_send_the_same` compares every byte sent.
- **Load tool** (`crates/bots`): fighters, delvers and traders; measures the directive's
  budgets (`TICK_MEAN_MS` 20, `TICK_P95_MS` 25, `TICK_P99_MS` 30), snapshot gaps, CPU, memory,
  bandwidth, and why any login was turned away.
- Measured networked, 100 to 1,000 players, and a 60-minute run at 1,000: within budget
  (numbers in the report). ENGINE-RULES' tick budget row, ARCHITECTURE-SPEC 4b.5 and the
  roadmap are updated; the stability-pass load report is marked superseded.

## Protocol 107: loot configuration and the six unique rewards (2026-12-15, main chat)

Austin's "Protocol 107 Stability Review", sections 2-3. Register 3 S26-S27.
- **Loot** ([docs/loot-config.md](docs/loot-config.md)): `shared/src/loot.rs` holds one explicit
  table for danger rings 1-20 (`RINGS`), named quality profiles, enchantment eligibility
  (`Enchants`), how an item comes out (`Finish`: plain, rolled, fixed), pool types and pool rolls.
  The kernel's `roll_loot` reads `loot::ring(tier)` instead of clamping to ring 10. Dungeon rows
  in `world.json` may give `loot_finish`; pools (`loot_pools`, `pool_rolls`) are supported, none
  defined. `item::ut_for` lists each Untiered item once (15 effect rings were in twice). A world
  run on two seeds gives the same state hash before and after; drop-calc matches kill for kill.
- **Uniques** ([docs/unique-rewards.md](docs/unique-rewards.md), `kernel/tests/uniques.rs`):
  procs gained an internal cooldown per piece (`cooldown_ticks`), limited contagion (`spreads`,
  device generations, `kill_gen`), placement at the end of a shot's reach (`at_reach`) and a
  mana-spent trigger (`ON_MANA`); pulse devices can pull, add a second status and spare bosses.
  Six new devices (`ut-black-rot`, `ut-singularity`, `ut-dimensional-fracture`,
  `ut-temporal-anomaly`, `ut-creation-pulse`, `ut-architect-echo`) and the effect rows that use
  them. Device kills never fire kill procs, except a contagion's own limited spread. Tooltips come
  from the same rows (`set::effect_lines`). Numbers are provisional.
- The correction register for the other items (Prospector, Alchemist, Nullguard, Ring of the
  Hunt, Echo Chamber, Riftwalker, Ring of Equilibrium, Black Sun) is in unique-rewards.md; nothing
  in it was changed.

## Protocol 107: names, egg icons, package corrections, global Market design (2026-12-15, main chat)

Austin's "Protocol 107 Stability Review and Next Development Authorization", sections 4-6.
Register 3 S28-S31.
- **Fatekeeper**: the Insurance Agent's name in the client (`insurance.rs` `NAME`, its prompt)
  and in comments and docs. History docs keep the old name. **Buda's Blessing**: the item name
  (`item.rs`, `items.json`) and its effect row; its key `skull-budas-blessing` is unchanged
  (`item::KEPT_KEY_NAMES`: `def_key` derives keys from names, so a renamed item keeps its old
  key name there; the save audit test in `server/src/persist.rs` pins it).
- **Firearm names**: [docs/firearm-names-register.md](docs/firearm-names-register.md), a
  proposal for Austin (Longshot and Hand Cannon are his); nothing renamed.
- **Egg icons**: not missing. `client/src/assets.rs` `egg_icon` draws each egg from
  `sprites/pets/eggs.png` (its rarity's first design, `pet::EGG_LOOKS`). `build_package.py` now
  exports that art for ids 210-214, writes `icons/icon_sources.json` (atlas / pet art / painted)
  and its check counts only items with no art at all.
- **Package corrections** (`tools/audit-export`): telemetry text no longer calls the admin and
  calendar gold bugs open; residents' daily gold has its purpose written down
  (`gold_sources.json`, `economy-config.md`, `gameplay.md`); the exporter called
  `pass_reward`/`calendar_reward` from 0, so every battle pass tier and calendar day in the
  package showed the one before it (fixed); boss forms (`becomes`) and called-in adds count as
  placed, leaving The Mangler and Kharza as the only unplaced enemies; new
  `item_availability.json` and `ignored_tests.md`.
- **Global Market**: [docs/cross-world-market-requirements.md](docs/cross-world-market-requirements.md)
  expanded into the full design (Austin: one Market for every machine, fail closed). Not built.
- **Found, for Austin**: the Market still has buy limits on non-equipment things (eggs, stacks,
  tokens; `town::buy_limit`). Not changed.


## Protocol 107: class and economy measurement (2026-12-15)

Austin's Protocol 107 directive, section 7 "Measurement". Register S32. **No kernel or shared
code changed**: everything is in a new test file, run through the public `World` and `Harness`
API, with a training-dummy row added only to the test's own in-memory copy of the content pack.
- **`crates/kernel/tests/class_bench.rs`**: a fixed scripted controller (documented in the file
  and in [docs/class-benchmarks.md](docs/class-benchmarks.md)) plays all 20 classes through 220
  loadouts (early T2 / mid T5 / end T10 gear, min / mid / max builds, plus each class's set and
  untiered kits at end gear). Measured: sustained and burst DPS, weapon-only DPS, five-target
  DPS, mana per 1,000 damage, crowd control and debuffs on the target, healing and buffs on an
  ally, movement and dash distance, survival against a pack, kill times at dangers 1/5/10/15/20,
  seven bosses alone (5 seeds), group scaling 1/3/5, nine dungeons played by the resident brain
  (parties of four, 3 worlds), loot measured against the exact chances at rings 1/10/20
  (900,000 kills), and a residents-only economy hour (ledger per hour, 2 seeds). Every row says
  `measured (kernel simulation, ...)` with its controller and seed. Two fast tests run by
  default; the six measurement runs are `#[ignore]` with their commands on them. CSVs go to
  `LOTL_BENCH_OUT` (default `target/class-bench`) and are not committed.
- **`build_package.py --bench DIR`** copies the CSVs, notes and the page into the audit package
  as `class_benchmarks/` and drops the "combat is formula-based" gap when they are there.
- **Results** (first run, in docs/class-benchmarks.md): T10 mid-build DPS on one dummy runs from
  790 (Bard) to 4,830 (Wizard). The Architect was never beaten (0 of 200 solo attempts, 0 of 15
  in parties of 1-5, 0 of 60 Convergence runs). The Last Astronomer alone: 11 classes never
  clear it; three players always do. Druid is the weakest against bosses alone; Bard and Druid
  parties clear none of the four end dungeons.
  Loot matches the exact chances (largest |z| 2.14 of 72). Residents mint no gold in an hour and
  burn 5.75 million (weapon-upgrade fees).
- **Found, for Austin** (not changed: measurement only): the Staff family's untiered weapon
  (Staff of the Shattered Veil) does no damage to a lone target at 2.5 tiles while standing
  still, its wave bolts passing around it; the Mage's Banish is never cast in dummy runs
  (Stasis shuts the target away).

## Protocol 107: combat investigation (2026-12-15)

Austin's Protocol 107 completion review, section 10: investigate The Architect, Convergence
and the eight class benchmark flags before any nerf. Register S40. **Measurement only: no
gameplay number, item, enemy or kernel behaviour changed.** Full write-up:
[docs/combat-investigation.md](docs/combat-investigation.md).
- **`crates/kernel/tests/combat_investigation.rs`** (new): hit attribution (each hit on a
  character matched to the enemy attack and boss phase, damage after Defence, bullet age,
  killing blows), a dodging scripted controller (`skilled`, at 0 / 200 / 266 / 333 ms
  reaction, with lapses), endgame builds, a dodge overlay on the resident brain, and twelve
  `#[ignore]` measurement runs. Two fast tests run by default. CSVs go to `LOTL_INV_OUT`
  (default `target/combat-investigation`), not committed.
- **The Architect**:
  - The benchmark's 0 of 200 is its controller, which never dodges. Dodging controllers
    clear it alone 86 (333 ms, 20% lapses), 94 (266 ms), 95 and 99 of 100, in about two
    minutes. Kept as the pinnacle, nothing proposed for the fight itself.
  - Druid melee forms (0 of 5 at any human reaction) and the Death Knight's 2.7-tile reach
    are the class-side failures.
  - Four-player parties in Convergence's hall can stall at 81%: the guarded anchors are
    placed without a reach or sight check (`World::encounter_openings`). Suspected, not
    confirmed by hand.
- **Convergence**:
  - The resident brain's parties clear 0 of 60, against 133 of 180 for the other three T10
    dungeons with the same layout. Half the deaths are before the boss hall: danger 20 trash.
  - A skilled party through the whole dungeon was not measured.
- **Flags**:
  - Real: Druid (melee forms; Hawk Form clears 23 of 24 end dungeons, Wolf and Bear 0),
    Bard (Ballad adds no party damage; War Song adds about one damage dealer), Summoner
    (79-92% of wisps destroyed; 6-11 of 24 end dungeons against 24 for Sorcerer and
    Necromancer).
  - Real but overstated: Wizard. 300 s sustained 2,921, against Assassin 2,645 and
    Necromancer 2,603; the 4,830 figure is a full mana bar in 30 s.
  - Artifact: Assassin (clears every end boss when dodging).
  - Mage untiered zero: the Staff of the Shattered Veil (out of scope) plus Banish never cast.
- **Bugs found, not fixed** (proposals in the doc):
  - (B1) Piercing bullets remember only two monsters each (`world.rs` `Volley::pierced`), so
    three or more overlapping enemies are hit every tick. Three stacked dummies take seven
    times one dummy's damage, which inflates the Ninja and Samurai area figures.
  - (B2) Riftreaver's pattern sets one shot for every wielder (`item::fire_spec`,
    `items.json` greatsword-riftreaver), so the Death Knight's three-blade cleave keeps one
    blade: 34% of Endbringer.
  - (B3, suspected) guarded adds placed out of reach.

## Protocol 107 completion review §11: pet economy investigation (2026-12-15)

Austin's "Protocol 107 Completion Review and Balancing Authorization", section 11. Register S41.
**Investigation only: no gameplay number or behaviour changed**, no kernel, shared or client
code touched, no protocol bump. Branch `inv/pets`, cut from main 9fbfd3e.
- **Finding**: one number, the monster's `tier`, decides both the egg chance
  (`pet::egg_chance`: 40 + 30 x tier per 10,000; bosses 2,500) and the rarity
  (`pet::found_rarity`: `0-999 + 60 x tier (+300 boss)` against thresholds made for tiers 1-10).
  At tier 19 the lowest roll is 1,140, past the Divine threshold of 1,100, so every egg from
  rings 19-20 is Divine; for bosses from tier 14. Divine is already half of all eggs at tier 10.
  Dungeons roll by tier (danger 11-20 dungeons are tier 10), so this is the open realm.
- **`crates/kernel/tests/pet_economy.rs`** (new): the exact per-tier tables from the game's own
  functions (all 1,000 roll values), progression costs, reroll odds, and three alternative
  formulas as **test-side models only** (A: quality ladder, frequency unchanged; B: five bands,
  flatter frequency; C: weighted tilt with Divine never zero, frequency stops at 10), each with
  a reference roll checked against its tables. Five fast tests; two `#[ignore]` measurement runs
  (`egg_drops_measured`: 940,000 real kills through `World::strike`, all within |z| 1.62 of
  exact; `residents_kills_and_eggs`: 100 residents for an hour on two seeds, 611-624 kills per
  resident-hour at rings 1-11, 848 eggs an hour of which 115 Divine, matching the exact
  expectation). CSVs to `target/pet-economy`, not committed.
- **Also found, not changed**: the incubator sells Divine eggs for 6M, a ceiling on their
  worth; duplicates can only be hatched (a free reroll) or sold; pets cannot be traded, fused
  or fed and release refunds nothing; Forager multiplies the egg chance up to 3.39; eggs and
  pets are not in the ledger or `economy.tsv`; residents only sell eggs.
- **Docs**: new [docs/pet-economy-investigation.md](docs/pet-economy-investigation.md)
  (findings, exact and measured tables, projections labelled, the alternatives' full tables
  in basis points, eight decisions for the balancing audit, what could not be measured);
  gameplay.md's stale egg chance corrected; economy-config.md, README.md, roadmap.md and the
  S41 row in consolidated-requirements.md.

## Protocol 107 completion review: firearm names and Market limits (2026-12-15, main chat)

Austin's "Protocol 107 Completion Review and Balancing Authorization" §8-9 and his "Firearm
Naming and Equipment Identity Decisions" (2026-12-15).
- **S33 firearm names.** 21 guns carry original names (docs/firearm-names-register.md), with
  Austin's four adjustments (Infantry Rifle, Hand Cannon Mk II, Martini-Henry kept, Magnum
  Revolver). Changed: `items.json` `name`, the Rifle and Pistol rows of the tier name table and
  `WEAPON_VARIANTS` in item.rs, the weapon variants in world.json (matched by name), five shot
  names in shots.json. Unchanged: ids, keys (each renamed item has a `KEPT_KEY_NAMES` entry, so
  `def_key` still gives the old key), art, stats, shots, saves. No wire change.
- **S34 Market purchase limits.** `town::buy_limit` returns no limit for everything; the offer
  path skips the "Buy limits" knob for a no-limit, the client says "No buy limit.". The window
  machinery stays unused. Rate limits, escrow, checked arithmetic and atomic matching are as
  before; no price ceiling. Docs: economy.md, gameplay.md, cross-world-market-requirements.md;
  audit package market_config.json.
- Tests: `persist` (old keys found), `economic_integrity` (no category limit remains).

## Protocol 107 equipment work: Shattered Veil and bugs B1-B3 (2026-12-15)

Austin's approved equipment changes, part 1. Register S37. Branch `bal/equipment`.
- **B1 piercing re-hits, fixed.** `world.rs`: each `Monster` keeps `struck_by`, the keys of
  the last 8 piercing player bullets that struck it (`config::MON_PIERCE_MEMORY`);
  `Volley::bullet_key` now mixes in the shot id. A piercing bullet skips a monster that holds
  its key, so it strikes each monster once however many overlap. The `b < 3` limit is gone:
  every bullet of a piercing volley pierces. `Volley::pierced` is used by chaining shots only.
- **B2 Riftreaver shot count, fixed.** `item::fire_spec`: a pattern that lowers the shot count
  scales its damage by the wielder's shots over `max(pattern shots, item::fewest_shots)`, the
  fewest shots of any playable class that can wear the item. Riftreaver: 330% for three-blade
  wielders, 110% for the Paladin (unchanged). Paradox and every other pattern unchanged.
- **B3 guarded adds out of reach, refuted** by a test (12 Architect seeds, all 48 anchors shot
  from open floor). `encounter_openings` unchanged.
- **Shattered Veil.** `shot::Path::Wave` has `stagger` (`stagger_deg` in shots.json, editor
  field): each bullet of a volley starts that much later in its weave, its swing growing in
  over the first quarter period so it still leaves the muzzle (stagger 0 flies as before).
  `ut-veil-wave`: `stagger_deg` 120, radius 0.22 to 0.5. Item stats unchanged.
- **Tests**: new `crates/kernel/tests/equipment_fixes.rs` (6) and `tests/eq_common/mod.rs`
  (shared arena helpers copied from `class_bench.rs`).
- **Protocol**: `shot_pos` and `fire_spec` are shared rules the client predicts with, so this
  needs a PROTOCOL bump when merged. Not bumped here (another branch owns protocol numbers).
- **Docs**: combat-investigation.md (status under B1-B3), gameplay.md, class-benchmarks.md,
  FINDINGS.md #25, roadmap.md, S37 row.

## Protocol 107 equipment work: item corrections, Echo Chamber, Prospector, Alchemist, poison chains (2026-12-15)

Austin's approved equipment changes, part 2. Registers S35 and S36. Branch `bal/equipment`.
Every number provisional (Austin benchmarks them). Base stats of every piece unchanged; each
replaced bonus removed, not stacked. Item ids, prices, drop rates untouched; no new items.
- **`shared/src/set.rs`**: `ON_MOVE` ("move"; `ON_COUNT` 6). Seven new effects (`FX_COUNT`
  20): `elite_damage_pct`, `cursed_damage_pct` (`TARGET_DAMAGE_MAX` 50, `set::is_elite`),
  `gather_yield_pct`, `gather_speed_pct`, `potion_power_pct`, `buff_duration_pct`,
  `potion_save_pct` (`UTILITY_MAX` 100, `POTION_SAVE_MAX` 50). `Proc` gains `echo_ticks`,
  `chain_targets`, `chain_total`, `chain_keep_pct` (read and checked in `content.rs`);
  tooltips for each; `secs_text` writes "167 ms" under a second. `fx_text` for Equilibrium
  now says what it does.
- **`kernel/src/world.rs`**: elite and Cursed bonuses in `hurt_monster` (weapon hits);
  Equilibrium a capped conversion in `recompute`; the movement trigger in the cast path; the
  attack echo (`Character::echo_count`, `World::echoes`, `fire_echoes`); potion power,
  `Character::lasting` (tinctures, food; `restore_food` clamps to the worn duration) and
  `Character::keeps_potion` (`config::P_POTION`) in both potion paths; the kill-proc rule
  for contagion now goes through chains; `inflict_monster` marks a chain's poison
  (`Monster::chain`) and keeps the mark under other poison. `deploys` carries a chain id.
- **`kernel/src/devices.rs`**: `Chain`, `CHAIN_IDLE` (30 s), `chain_admit`, `chain_start`,
  `chains_step`; `Device::chain`, `Device::infected`; `kill_gen` removed (unused now).
- **`kernel/src/gather.rs`**: yield multiplied with the mode multiplier in one unbiased roll
  (the old roll is kept exactly when no yield is worn); speed with the tick fraction rolled.
- **`content/world.json`** rows: nullguard, prospector, alchemist (2 pieces), effect-riftwalker,
  effect-ring-of-the-hunt, effect-black-sun, effect-ring-of-equilibrium (25),
  effect-echo-chamber, the-black-plague (4 pieces), effect-widow-s-tear, effect-vial-of-black-rot.
- **Could not be done as approved**: the Prospector's and Alchemist's 3- and 4-piece bonuses.
  A shared set is one armour and one ring, so only 2 pieces can be worn; the mechanisms are
  built and tested on test sets, the shipped rows have the 2-piece bonus only. For Austin.
- **Found, not changed**: fishing always gives 1 fish (`gather::roll` reads zero bits;
  FINDINGS 26). Every dungeon-listed elite is also a boss today, so Ring of the Hunt strikes
  the same enemies as before; what changed is that it is its own effect.
- **Tests updated for replaced behaviour** (`equipment.rs`): the Black Plague test now expects
  the chain's next generation (was: no second pool); the shared-set test accepts utility
  effects; the proc test counts 6 rings (Echo Chamber and Black Sun left it) and handles
  movement procs; the Ring of the Hunt check reads its own effect; Equilibrium expects the
  conversion; the swap test's Echo Chamber part counts weapon attacks;
  `secondary_attacks_fire_on_the_volley_they_name` skips the echo. `uniques.rs`: the Vial's
  tooltip names its limits. **New**: `equipment_rings.rs` (5), `equipment_echo.rs` (5),
  `equipment_utility.rs` (5), `equipment_chains.rs` (6).
- **Protocol**: no wire field changed, but shared rules (set rows, effects, tooltips) changed:
  needs a PROTOCOL bump when merged. Not bumped here.
- **Docs**: gameplay.md ("Approved equipment changes"), unique-rewards.md (register done),
  FINDINGS.md 22 and 26, roadmap.md, S35 and S36 rows.

## Protocol 107 equipment work: measurements (2026-12-15)

Register S39. Branch `bal/equipment`. Measurements of the approved changes (S35, S36), every
number for provisional parameters.
- **`kernel/tests/equipment_measure.rs`**: five `#[ignore]` runs (`measure_echo_chamber`,
  `measure_rings`, `measure_prospector`, `measure_alchemist`, `measure_poison_chains`), all
  with `cargo test --release -p lw-kernel --test equipment_measure -- --ignored --nocapture
  --test-threads 1` (about 3 minutes, identical output every run). An effect is measured
  against the same character with a pack whose row lacks it (`set::install` under a lock);
  "today" for the poison items is the pack with the S35 limits taken out. Helpers moved into
  `tests/eq_common` (class benchmark arena and dummy, `dummy_dps_with`, chain fields,
  gathering), shared with the fast tests.
- **[docs/equipment-measurements.md](docs/equipment-measurements.md)**: the tables, measured
  and projected kept apart. Headlines: Echo Chamber's echo +13.4%; Echo Chamber +26.1% and
  Architect's Seal +13.0% over a T5 ring on ability builds; Hunt +8.7%; Black Sun +11.0% on a
  Cursed target; Equilibrium a damage loss for 13 classes; Prospector 2 pieces +15%; Alchemist 2
  pieces no measurable farming change; 4-piece Alchemist projected at about 21,500 gold an hour
  at T10; chains at 64 consistently; the Vial much smaller in dense fields.
- **Fixed, found by the measurements** (`kernel/src/world.rs`, `kernel/src/devices.rs`):
  `Volley::bullet_key` now counts whether a volley is a device's, so an Echo Chamber echo that
  leaves in the tick of a new attack does not share its key and cancel a piercing attack (the
  Samurai's echo was worth +1.2%, now +14.1%); `chain_admit` keeps poisoned, uncounted, an enemy
  the chain holds at the device's own generation (before, its poison lapsed while it stood in
  the pool). Tests: `equipment_echo.rs` `an_echo_in_the_tick_of_an_attack_does_not_cancel_it`,
  `equipment_chains.rs` `a_pool_keeps_its_own_infected_poisoned`; both fail without the fix.
- **For Austin**: the Vial of Black Rot under the shared 4-a-death limit (its `chain_targets`
  is the number to benchmark); Echo Chamber's lead over Architect's Seal; the 4-piece
  Alchemist's value if it ever becomes wearable. Nothing rebalanced here.
- **Protocol**: the bullet key is kernel-only (not on the wire); the S35/S36 note stands (a
  PROTOCOL bump at merge for the shared rule changes). Not bumped here.
- **Docs**: gameplay.md, unique-rewards.md, roadmap.md, S39 row.

## Protocol 107 completion review §2-5: loot architecture and the candidate configuration (2026-12-15)

Austin's "Protocol 107 Completion Review and Balancing Authorization", sections 2-4, with the
lead's reading. Registers **S38** (architecture, quality profiles, acquisition classes, the six
uniques out of the general pool) and **S42** (candidate configuration and comparison). Branch
`bal/loot`, cut from 064a911.
- **Live loot is unchanged except one thing**: the six signature uniques (Vial of Black Rot,
  Event Horizon, Realitybreaker, The Origin, Mantle of Creation, Architect's Seal) left the
  general Untiered pool (`item::drop_untiered`); their boss rows (and Event Horizon's plan) stay.
  Old against new for every item in [docs/loot-config.md](docs/loot-config.md) §6: together they
  were 3.84% of general-pool drops (Architect's Seal 1.95%, 1 in 20,467 world event boss kills);
  the other 168 rise by x1.019-1.077; class pools shrink by 0-4. `loot::tests::live_is_todays_loot`,
  the drop calculator's kill-for-kill tests and residents worlds (same state hashes) show
  nothing else moved. Chances are now basis points; `below(r,10000) < 10c` is bit-identical to
  the old `below(r,1000) < c`.
- **Architecture** (`crates/shared/src/loot.rs`): `LootConfig` (gear and potion basis points per
  ring, `chances_by` and `gear_tier_by` = tier or danger, gear finish for realm, dungeon and boss
  kills, table row profiles by what the item is, per-item exceptions); `LootRule` on a dungeon
  (world.json keys `chances_by`, `gear_tier_by`, `gear_finish`,
  `loot_finish`) and per boss (`boss_loot`); a row's own `quality`/`enchants`. Every field is
  optional, defaults reproduce today, and an unset field is not written, so world.json from the
  dungeon branch loads unchanged and the content hash does not move. `World.loot` selects the
  configuration (default LIVE).
- **Acquisition classes** (`crates/shared/src/acquisition.rs`): the nine classes as data,
  assigned (the six uniques: boss-exclusive) or inferred from sources. Generated register
  (`crates/kernel/src/sources.rs`, `tests/source_register.rs` keeps it current):
  [docs/untiered-source-register.md](docs/untiered-source-register.md), 177 items, 168
  general, 6 boss-exclusive, 3 legacy (retired families), no duplicates (S26 holds), 75 flagged
  with a proposed class (61 boss-exclusive, 14 dungeon): proposals only, nothing moved.
- **Candidate** (`loot::CANDIDATE`): danger 11-20 gear 1100-1500 bp, potions 600; dungeon rows
  by encounter danger; dungeon monsters on the boss profile; table rows by profile (tiered:
  boss, Untiered: Untiered, set: `Q_SET` provisional, signature uniques fixed Rare without
  unique enchantments, megarare and seasonal plain). Named Untiered, set, elixir, egg and
  blueprint chances not raised. Server flag `--loot-candidate`, off by default; **not a tune
  knob, so no PROTOCOL bump** (knobs go on the wire). Drop calculator: Live / Candidate /
  Side by side, kill-for-kill tests for both.
- **Comparison** ([docs/loot-candidate-comparison.md](docs/loot-candidate-comparison.md)):
  `class_bench.rs` `loot_live_vs_candidate` (`#[ignore]`, about 3 minutes on two cores),
  40.4 million kills, common random numbers, exact beside measured, projections labelled; fast
  test `candidate_changes_only_what_it_says`. Realm danger 20: 110 to 150 tiered per 1,000
  kills (exact); Convergence run +14% tiered, event dungeons +8%, Rare-or-better +18-52%.
  Found: the candidate lowers the potion chance in the danger 9 event dungeons (10.5% to 9%);
  boss pieces measure Divine 0.758% against 0.735% exact in both configurations (today's game,
  not explained). `LOTL_BENCH_THREADS` caps the bench's threads.
- **Audit package**: untiered_source_register.csv/.json/.md, loot_live_vs_candidate_exact.json,
  loot_candidate_comparison.md, `configurations` in loot_tables.json and loot_config.json,
  each dungeon's rules and per-config rewards, the six uniques' before/after; two new checks.
- **Docs**: loot-config.md §1-9, class-benchmarks.md, drop-calc README, data dictionary,
  package README, docs/README.md, roadmap.md, the S38 and S42 rows.
- **Not decided here** (for Austin): whether to adopt the candidate; the 75 proposed classes;
  `Q_SET`'s numbers; the signature uniques' finish; the potion side effect above.
- **Tests**: `cargo test --release --workspace -j 2 --no-fail-fast`: 396 passed, 0 failed, 29
  ignored (long reports); `python tools/drop-calc/build.py --test`: 7 passed (both
  configurations, kill for kill). Audit package validation 22/22 once committed.

## The Hollow Fields: the Hollow Harvester's own dungeon (2026-12-15, main chat, protocol 108, branch `dungeons/resume`)

main-chat-work-log.md section 25. Eighth and last world event boss dungeon (Register 3 M5, now
done): danger 9, opens only where the Hollow Harvester falls in Hollow Moon. Six new enemies,
five on Austin's unused Herosmith zombies and knights (Thresh, the Last Reeve miniboss; the
Hollow Harvester, Lord of the Last Sheaf boss), Harvest Lantern objective, grave-mist hazard,
the Hollow Coven set and the Soulstone as loot, blueprint and Forge Plan 18 (`item::PLANS` 18),
two feats. On the `dungeons/resume` branch (Austin's Protocol 107 directive, priority 5), not
main. Protocol 108 here: if main moves past 107 first, renumber on merge.

## Deadman's Crossing (danger 14) (2026-12-15, main chat, protocol 109, branch `dungeons/resume`)

main-chat-work-log.md section 26. Austin's danger 14 dungeon: Marshal Graves's repeating
frontier gunfight, source of the Sheriff's Last Lawman set. Six new enemies on six unused
Herosmith skins (The Hangman miniboss, Marshal Graves boss), a new `ricochet-round` shot,
Noon Bell objective and Dust Devil hazard, loot rows only, blueprint and Forge Plan 19
(`item::PLANS` 19), two feats, Wayfarer at 16 dungeons. Cleared by 6 of 6 test parties. On the
`dungeons/resume` branch, not main. Protocol 109 here: renumber on merge if main moves first.

## Blacksite (danger 15) (2026-12-15, main chat, protocol 110, branch `dungeons/resume`)

main-chat-work-log.md section 27. Austin's danger 15 dungeon: Director Zero's weaponized
incursion, source of the Soldier's Black Division set. Six new enemies on six unused skins
(Project Cerberus miniboss, Director Zero boss, an Assault Drone from the electric drone art), a
new `railgun` shot, Override Terminal objective and Artillery Mark hazard, loot rows only (The
Last Barricade left out: it is retired), blueprint and Forge Plan 20 (`item::PLANS` 20), two
feats, Wayfarer at 17 dungeons. `tools/import_small.py` now replaces its skin rows in place.
Cleared by 5 of 6 test parties. On the `dungeons/resume` branch, not main. Protocol 110 here:
renumber on merge if main moves first.

## Broken Hour (danger 16) (2026-12-15, main chat, protocol 111, branch `dungeons/resume`)

main-chat-work-log.md section 28. Austin's danger 16 dungeon: the Timekeeper's fractured time,
source of the Mage's Timekeeper set. Six new enemies on six unused skins (three Herosmith
knights; Golem3, Beholder1 and Beholder3 from his small packs), new `hour-hand` (returning) and
`second-surge` (accelerating) shots, Hour Seal objective and Stilled Moment hazard, loot rows
only (Yesterday and Tomorrow now also drop here besides Rimefather's Hall), blueprint and Forge
Plan 21 (`item::PLANS` 21), two feats, Wayfarer at 18 dungeons. Cleared by 5 of 6 test
parties. On the `dungeons/resume` branch, not main. Protocol 111 here: renumber on merge.

## Hollow Prison (danger 17) (2026-12-15, main chat, protocol 112, branch `dungeons/resume`)

main-chat-work-log.md section 29. Austin's danger 17 dungeon: the Gatekeeper's containment of
impossible things, source of the Summoner's Otherworldly Pact set. Six new enemies on six
unused Demons skins (The Jailer miniboss, The Gatekeeper boss), Prison Seal objective and
Binding Sigil hazard, guardians and a barrier phase, loot rows only, blueprint and Forge Plan 22
(`item::PLANS` 22), two feats, Wayfarer at 19 dungeons. Cleared by 6 of 6 test parties. On the
`dungeons/resume` branch, not main. Protocol 112 here: renumber on merge.

## Reflection (danger 18) (2026-12-15, main chat, protocol 113, branch `dungeons/resume`)

main-chat-work-log.md section 30. Austin's danger 18 dungeon: the False One's imperfect copies,
source of the Rogue's Unseen set. Six new enemies on six unused skins in glassy tints
(`import_art.py` rows now take `tint`), a returning `mirror-shard` shot, True Mirror objective
and Glass Storm hazard, decoy and mirrored-ring phases, loot rows only, blueprint and Forge
Plan 23 (`item::PLANS` 23), two feats, Wayfarer at 20 dungeons. Cleared by 5 of 6 test parties
after one minion damage pass. On the `dungeons/resume` branch, not main. Protocol 113 here:
renumber on merge.

## Dungeon branch item source list (2026-12-15, main chat, branch `dungeons/resume`)

Austin's Protocol 107 completion directive, section 12, asks the dungeon branch to register every
new item's acquisition source for the section 4 register (owned by the audit thread).
`docs/dungeon-branch-item-sources.md` lists every loot row the six branch dungeons add, the six
new forge plan defs (659-664), and every other drop or forge source for the same item, with a
proposed class. No signature unique appears in any branch loot row. Branch claims for merge:
item defs 659-664, `item::PLANS` 18-23, protocol 108-113 (renumber on merge).

## Uncreation (danger 19) (2026-12-15, main chat, protocol 114, branch `dungeons/resume`)

main-chat-work-log.md section 31. Austin's danger 19 dungeon: the Unmaker erasing a world.
Six new enemies on six unused Demons skins in violet tints, a curving `unmaking` shot, Reality
Anchor objective, and a lasting Unmade Ground hazard that shrinks the arena as the fight goes
on; loot rows only, blueprint and Forge Plan 24 (`item::PLANS` 24), two feats, Wayfarer at 21
dungeons. Cleared by 5 of 6 test parties after one minion damage pass. With it the danger 14-19
dungeons of the 2026-12-15 directive are built. Branch claims for merge: item defs 659-665,
`item::PLANS` 18-24, protocol 108-114 (renumber on merge).

## Forgotten Hamlet (danger 1) (2026-12-15, main chat, protocol 115, branch `dungeons/resume`)

main-chat-work-log.md section 32. The first of the four missing lower danger levels (1, 6, 7, 8)
the coordinator relayed a go for: the Hollow Bailiff's abandoned settlement, the starter dungeon.
Six enemies on unused 2D Fantasy Dungeon and HD Enemy art (all 23 lower-dungeon skins imported in
this commit), aimed fans and rings, two Cold Hearths to relight, the Bailiff's Writs of Seizure
(slowing pools); no stagger meter and no shield-break punish window at danger 1. Loot rows only
(The Last Ballad at 2 in 1,000 each beside Crownless Keep's 3; Broken Compass and Wanderer's Shroud,
in no dungeon before), blueprint and Forge Plan 25 (`item::PLANS` 25), two feats, Wayfarer 22.
6 of 6 test parties clear at level 3 in tier 1 gear. Branch claims for merge: item defs 659-666,
`item::PLANS` 18-25, protocol 108-115 (renumber on merge).

## Witchmire (danger 6) (2026-12-15, main chat, protocol 116, branch `dungeons/resume`)

main-chat-work-log.md section 33. Mother Malice's coven wetland: decoys (three shades of Malice
that wear her skin and fall in a few hits), Cursed from hex bolts and hex circles, and a
telegraphed orb that Hexes (turns the target into a creature for 1.5 s). Six enemies on 2D Zombie
pack 2 swamp bodies and Fantasy Dungeon Enemy 2, a weaving `bog-hex` shot, three Hag's Totems.
Loot rows only (The Hollow Coven at 4 in 1,000 beside the Hollow Fields' 5; The Liar's Facet and
The Living Tome, in no dungeon before), blueprint and Forge Plan 26, two feats, Wayfarer 23. 5 of
6 test parties clear at level 13 in tier 5 gear. Branch claims: item defs 659-667, `item::PLANS`
18-26, protocol 108-116.

## Bunker 17 (danger 7) (2026-12-15, main chat, protocol 117, branch `dungeons/resume`)

main-chat-work-log.md section 34. Commander Voss's military installation: crossfire (rotating
four-way rifle lanes, two turning against each other), grenades (lobbed rocks and Grenade pools
that land on the target after a fuse and Daze), reinforcements (Riflemen, then Heavy Infantry).
Six enemies on 2D Zombie pack 2 soldiers and the mine drone, a slower `bunker-round` for enemies,
three Signal Relays. Loot rows only (The Black Division at 4 in 1,000 beside Blacksite's 6;
Command Insignia from Captain Mercer at 6; Legionbreaker of The Iron Legion, in no dungeon
before), blueprint and
Forge Plan 27, two feats, Wayfarer 24. Branch claims: item defs 659-668, `item::PLANS` 18-27,
protocol 108-117.

## Crimson Monastery (danger 8) (2026-12-15, main chat, protocol 118, branch `dungeons/resume`)

main-chat-work-log.md section 35. Lord Akatsume's endless disciple war: dashes (charging
disciples and boss), delayed slashes (a new `crimson-cut` that hangs in the air, then whips
forward, most of them telegraphed), Exposed (cuts, cleaves and Crimson Petals pools). Six enemies
on CharacterPack2 heroes lifted with a layer gain, three Incense Altars. Loot rows only (The
Silent Moon and The Exiled Shogun, in no dungeon before), blueprint and Forge Plan 28, two feats,
Wayfarer 25. With it every danger level 1-20 has a dungeon on the branch. Branch claims: item
defs 659-669, `item::PLANS` 18-28, protocol 108-118 (renumber on merge).

## Dungeon roadmap complete; art gap logged (2026-12-15, main chat, branch `dungeons/resume`)

Every danger level 1-20 has a dungeon on the branch (tierless dungeons read their tier as
danger). Branch claims for the merge: item defs 659-669, `item::PLANS` 18-28, protocol 108-118;
the balancing branch (`balancing/p107-review`) merges this branch first. Art gap to revisit: no
spider art exists, so the Rot Spider (Witchmire) stays Swamp 09 on its crawl clips; Austin
(2026-12-15) probably has none either. Not merged; no release.

## Protocol 107 completion review §5: the six signature uniques measured (2026-12-15)

Register S43. Branch `bal/uniques` (from b6abc24). Austin's section 5: keep the restored
identities and provisional numbers of Vial of Black Rot, Event Horizon, Realitybreaker, The
Origin, Mantle of Creation and Architect's Seal, and measure them. Nothing rebalanced; no
gameplay number, item, enemy or kernel behaviour changed.
- **`kernel/tests/unique_utility.rs`**: 12 fast interaction tests (cooldowns through swaps, no
  recursion, kills and devices credited once with two wearers, attack procs counting attacks
  not Echo Chamber's echoes, four uniques on one Mage, the Vial's chains beside Black Plague
  pieces and a second wearer, no weapon enchantments on devices, pets, group effects, a
  charged Star Throw answering the Seal) and `#[ignore]` measurements (`measure_damage`,
  `measure_vial_fields`, `measure_pull`, `measure_group`, `measure_survival`,
  `measure_horizon_survival`, `measure_bosses`, `probe`), run commands in its header. Every
  unique against the T10 item, itself with the effect off, every other fitting Untiered item
  and the sets, same character, seed and dummies.
- **[docs/unique-utility.md](docs/unique-utility.md)**: findings, tables, proposals for the
  audit, measured and projected kept apart. Headlines: the Vial clears a dense field 70%
  faster than T10 (3.5 times its effect off); Event Horizon's pull clears a loose field 40%
  faster, but its Singularity adds 0-1% on one target (it opens at the full 9.3-tile reach);
  Realitybreaker +17.5% one target and +22-29% to an ally; The Origin +12.6% (mostly
  Exposed); Mantle of Creation 9-11% of an ally's health a minute without a healer, 0 beside
  one (heal cap); Architect's Seal +5.2% from its Echo, 12% behind Echo Chamber.
- **Open lead, not fixed**: Event Horizon wearers take 42-71% more damage in the class
  benchmark's survival runs, only with pull and Slowed together; cause not found. Kept as
  `expect_event_horizon_not_to_raise_damage_taken` (`#[ignore]`, fails today).
- **Doc mismatches** (behaviour as the rows say): the Seal's Echo is 12 sparks each at 40% of
  one cast shot, not "the cast's burst again"; the budget lines in unique-rewards.md are far
  from the measured values. A pet's kill starts a Black Rot chain (pets are the owner's blows):
  a design question.
- **Harness note**: the class benchmark's dummy (2,250 health at danger 13) dies to big bursts
  and fires kill effects; these measurements use one with a thousand times the health.
  `class_bench.rs` and `equipment_measure.rs` still use the old one.
- **For Austin**: the Event Horizon lead; where its Singularity opens and its limit of 2; the
  Vial's dense-field speed (`chain_targets`); Mantle's mana per Pulse and the heal cap; the
  Seal's power against Echo Chamber.
- **Protocol**: not bumped (tests and docs only).
- **Docs**: unique-utility.md (new), unique-rewards.md, README.md, roadmap.md, S43 row.

## Event Horizon survival lead explained: the harness's leash, not the staff (2026-12-15)

Branch `bal/eh-lead` (from a8f3a72). The open lead of S43 (docs/unique-utility.md section
4.2): a staff wearer took 42-71% more damage with Event Horizon's effect on in the class
benchmark's survival runs, only with the Singularity's pull and Slowed together. **Cause:** the
survival harness, not the kernel. The pack is spawned with no camp, so it keeps its spawn point
as home; the scripted controller backs away without limit and drifts about 25 tiles, which is
the leash (`config::LEASH` 16 + sight 9, `World::step`). There the pack gives up the chase and
walks home, so with the effect off it fights only 36% of the run (0.62 volleys a second). The
Singularity (opening at the 9.3-tile reach, past the 6 tiles the controller keeps) pulls
strays farther out while Slowed halves their walk back; the controller ends up 19 tiles from
its start instead of 25, the pack stays inside its leash, fights 59% of the run and fires 1.33
volleys a second. Health lost per volley is the same or lower. With the pack held in the fight
(its home moved with it), Event Horizon lowers damage taken: Wizard 23.1 against 26.1 (-11.5%),
Mage -15.9%, Priest -16.5%. Classification: intended behaviour seen through a harness artefact;
**no gameplay code, number, item or content changed**.
- **`kernel/tests/unique_utility.rs`**: `survival` now wraps `survival_run` (same numbers;
  `measure_horizon_survival` reproduces 17.1 / 10.0 exactly), which also reports how much of the
  run the pack is engaged, the character's drift from its start and the pack's volleys, and with
  `held` moves each enemy's home with it. `measure_horizon_survival` prints both harnesses. New
  fast test `event_horizon_lowers_damage_taken_in_a_held_fight` (Wizard, 4 seeds, about 3 s)
  pins the explanation. `expect_event_horizon_not_to_raise_damage_taken` stays `#[ignore]`, its
  comment now saying it measures the leash.
- **Harness flaw for everyone quoting survival**: every survival figure built on this harness
  (`measure_survival`, `class_bench.rs` `survival`, class-benchmarks.md survival rows) is shaped
  by the leash (the pack fights about a third of the run; a Wizard with the T10 kit held in the
  fight loses 30.1 health a second, not 9.9). `class_bench.rs` is unchanged; noted in
  class-benchmarks.md "Limits".
- **Docs**: unique-utility.md (findings 2 and 10, section 2, section 4.2 rewritten with both
  tables, proposal 1, section 7), class-benchmarks.md (Limits), world.md (the ordinary leash),
  roadmap.md, README.md.
- **Protocol**: not bumped (tests and docs only).

## Protocol 107 completion: integration, regression, audit package and content freeze (2026-12-15)

Austin's directive of 2026-12-15 07:39 UTC: finish the main corrections, integrate both
branches, run the full regression, regenerate the package and calculator from one integrated
commit with no stale branch data, then freeze new content for the consolidated audit.

- **Integrated `main`**: the main corrections (S33 firearm names, S34 no Market category
  limits, S35-S39 equipment, S38/S42 loot configuration and candidate, S40 combat
  investigation, S41 pet economy, S43 the six uniques) merged with `dungeons/resume` at
  601299b (danger 1-20 dungeons, the Hollow Fields, Forge Plans 18-28); protocol 119; the
  Untiered source register regenerated (119 proposed classes, was 75).
- **Re-measured on the integrated commit**: `class_bench.rs` (all seven measurements), the six
  uniques (`unique_utility.rs`), the Event Horizon lead (a harness leash, not the staff; section
  above), and a new measurement of every dungeon's clears
  (`dungeon_runs.rs` `encounter_benchmarks_every_dungeon`, docs/encounter-benchmarks.md: 30 of
  33; Convergence 1 of 30, Demon Pit 50%, the rest 67-100%).
- **Docs**: docs/README.md now says what is current and lists the historical records;
  performance-1000-report.md carries Austin's section 1 acceptance (24 h soak deferred, future
  test scope); unique-rewards.md describes the Architect's Echo as built; loot-config.md and
  the register counts updated; dungeon-branch-item-sources.md marked historical;
  testing-and-tools.md lists the encounter benchmark and the known flaky audio test.
- **Audit package** (`tools/audit-export`): adds `reports/` (the completion review reports, as
  written at the commit) and `unresolved_decisions.md`; FINDINGS 23 and 24 updated, 27-30 added;
  stale "missing" entries replaced (networked load is measured; the Hollow Fields exist); a
  validation check that the encounter benchmarks cover every directly opened dungeon;
  balancing_audit_data_needs.md and infrastructure.json brought up to date.
- **Content freeze** from this commit (roadmap.md "In progress"): no new items, enemies,
  dungeons, sets or mechanics until the consolidated audit; no final prices, drop rates or
  monetization; no public deploy.
- **Protocol**: not bumped by this round (docs, tests and tools).

## S47: remaining correctness issues (2026-12-15)

Austin's directives of 2026-12-15, section 5 and "Economic principles". Live behaviour changes
are the approved corrections only (fishing rolls, mode-conversion location check).

- **Fishing count** (FINDINGS 26, approved): `gather::roll` (shared) read a fishing spot's
  count with `below(r >> 40, 3)`; `below` reads bits 32-63, all zero after the shift, so every
  working gave 1 fish. Now `between(FISH_YIELD, r << 32)`: bits 0-31, which no other roll of a
  working reads. 1, 2, 3 a third each (exact runs and a pinned seeded sample in
  `crates/kernel/tests/fishing.rs`). Measured: fish a working 1.00 to 2.00 at every rod tier,
  Prospector 2 pieces 1.14 to 2.29 (+14.6%, the same share, twice the fish); ore unchanged
  (14.98 a working). No gold is minted by fishing (the Shop and residents never buy), so gold
  made is unchanged; fish supply doubles. docs/fishing-rng-correction.md, gameplay.md
  (Gathering, Prospector), FINDINGS 26.
- **Protocol**: not bumped for this (server-side roll; the client never rolls gathering).
- **Fish draws** (same defect, same function, fixed in its own commit so it can be reverted
  alone): the fish was `below(r >> 8, n).min(below(r >> 24, n))`, mostly zero bits where `below`
  reads, so every catch was a Perch whatever the rod. Now both draws come from the halves of
  `mix(r ^ FISH_SALT)`; a rod of tier t lands the first t + 2 fish, fish k `(2(n-k)-1)/n^2` of
  the time (tested per tier; the count is independent of the fish). Reference value a working:
  T0 100 to 240, T3 100 to 649, T6 100 to 2,953 (exact; measured 243 / 631 / 3,121); still no
  gold minted. Fish prices (`town::resource_price`) are Austin's decision.
- **Other `below(x >> N, ..)` calls** (reported, not changed: the same mechanism but not
  fishing and not economic; world generation and movement belong to their owner). No other
  call shifts by 32 or more. With `FX_SHIFT` 12 each of these always or nearly always gives 0:
  `kernel/src/world.rs` 1603 (`below(r >> 16, band)`: standing dungeon sites sit exactly at
  their band's inner edge, no spread), 2472 (`below(r >> 20, 24576)`: a new character's spawn
  angle is 4,096-4,119 of 65,536, so spawns fall on one line, not over the southern two thirds
  of the lobby; the distance roll beside it is fine), 2484 (realm landing: always 3 tiles from
  the glade's centre), 3093 and 3310 and `kernel/src/dormancy.rs` 213 (a roamer's stroll:
  always exactly 2 tiles), 5133 (the Abyss entrance spread: always 2 tiles). Fixing them moves
  spawns, sites and monsters (determinism pins may change); listed for the integrator.
- **Mode conversion, server-authoritative** (FINDINGS 9, approved): `World::switch_mode`
  (moved to `kernel/src/modes.rs`) now returns `Result<ModeChange, ModeRefusal>` and holds the
  request to the client's own rule, standing by the Fatekeeper in Pocket Dim within
  `STATION_REACH` (`World::at_fatekeeper`); before, anywhere in Pocket Dim or the hideout
  passed. Refusals (not at the Fatekeeper, already Softcore, dead, not a player) change nothing
  and reach the player as a chat notice (server `Cmd::Action` for `ACT_MODE`). Each conversion
  is pushed to `World::mode_history` (UTC day from `World::today`, tick, from, to, place, tile
  x/y), saved as `modes=` (`modes::save_history`/`load_history`; a damaged entry is skipped),
  written to `data/admin.log` as a `mode` line, and asks for a save at once. Old saves load with
  no history (`soft=2` still marks a converted one). Tests: `kernel/tests/modes.rs` (three),
  server `a_conversion_history_is_saved_and_old_saves_load_without_one`; `workshop.rs` and
  `integration.rs` now convert at the Fatekeeper. **Protocol not bumped**: no wire field
  changed (the refusal is an ordinary notice; the save field is additive and an older server
  keeps it as an unknown field). Docs: gameplay.md "Conversion", social-and-admin.md,
  architecture.md "Saving", FINDINGS 9.
- **Cross-mode trading** (directives: intentional, FINDINGS 11 updated to say so): tests only,
  `crates/kernel/tests/cross_mode.rs` (six): the Market both ways (resting price, change back,
  tax burned and equal for either seller), a partly filled bid aborted (escrow back to the
  coin), a direct trade of gear and a coin stack, an account's bank, vault and Market offers
  moving between its Permadeath and Softcore characters and back (an offer filled on the way),
  the Shop's price and burn for both modes, and the same sale leaving the same books in either
  mode. Each checks the ledger audit, the order books and that every item exists once. No code
  changed. economy.md "Both modes, one economy".
- **Seasonal availability** (review only): docs/seasonal-availability-review.md. Exact days a
  year (ordinary rotation 238, Frostfall 28, Heartsong 15, Bloomtide 32, Sunfire 30, Hollow
  Moon 22), event upper bounds (22-32 a day), every event dungeon's rewards and other sources,
  holiday-only loot bonuses and feats, and options A-G that keep every reward. FINDINGS 13
  annotated.
- **Register**: S47 row in consolidated-requirements.md; README pointers for the two new docs.
## Protocol 119 loot directive: candidate potions, boss Divine, acquisition review (2026-12-15, S45)

Austin's directive of 2026-12-15 13:39 UTC, §1 Loot and §7. Branch `p119/loot2`. **Live loot is
unchanged** (every live figure of the re-measured comparison is identical to S44's).

- **Candidate potions** (experimental, off by default): `LootConfig::potions_by` and a
  `potions_by` rule field on dungeons and bosses (`loot.rs`, `content.rs`); `KillRules` carries
  `potion_ring` and `LootConfig::kill_bp` gives (gear, potion) for a kill (`world.rs` `roll_loot`,
  the drop calculator, the audit exporter and `class_bench` use it). Live sets none, so the
  potion row is the gear row as before. The candidate sets `tier`: the five danger 9 event
  dungeons keep 10.5% (old candidate 9%) and Witchmire 12% (old candidate 10.5%); every
  dungeon's candidate potion chance now equals live; gear chances as S42. Measured: the six
  dungeons' candidate potions equal live kill for kill; nothing else moved
  (docs/loot-candidate-comparison.md "S45 update").
- **Boss Divine discrepancy**: noise. All 58 boss cells give 0.7447% against 0.7350% (z 1.67);
  S42's 0.758% was the first 36 cells and its "4.7 sigma" pooled replayed rolls.
  `kernel/tests/loot_rng.rs`: the boss roll emulated and proven equal to the kernel, 96 million
  pieces audited in two streams (0.7358% and 0.7340%, z 0.67 and -0.84), 28 independence and
  fit checks all pass, and a scan that no loot path uses a shifted `below`. Run:
  `LOTL_BENCH_THREADS=1 LOTL_RNG_KILLS=1000000 LOTL_BENCH_OUT=<dir> cargo test --release -j 1 -p
  lw-kernel --test loot_rng loot_rng_audit -- --ignored --nocapture` (about 2 minutes).
- **Acquisition review**: docs/acquisition-review.md, generated by `sources::review_markdown`
  (`source_register` tests keep it current and check every flagged item is reviewed once). The
  119 items in seven batches: A class sets from one dungeon (36), B shared sets from one dungeon
  (12), C sets from several dungeons (24), D partly sourced sets (18, keep general), E boss
  rewards with a boss-taught recipe (7), F single-dungeon uniques (16), G rings outside sets
  (6, keep general). Each batch's exact share of general-pool drops and the alternative with no
  redistribution (the pool drops less often instead). Nothing applied.
- **Found, not changed**: FINDINGS 31 (fishing always lands the first fish, `gather.rs:138`;
  placement draws that are always 0 in `world.rs` and `dormancy.rs`).
- **Measurements**: `/home/claude/bench-p119/loot` (`loot_live_vs_candidate*.csv`, 581 s on 1
  thread; `loot_rng_audit.csv`; `audit-exact/`, the exporter's exact tables).
  `/home/claude/bench-int` untouched.
- **For Austin**: Witchmire's restore (or a per-dungeon `potions_by: danger` to keep only event
  dungeons held); which review batches to apply and whether with redistribution; the fish fix.
- **Docs**: loot-config.md (§3, §6 S45 update, §7, §8, §9), loot-candidate-comparison.md (S45
  update; the potion side effect and the open Divine check marked superseded),
  acquisition-review.md (new), README.md, roadmap.md, consolidated-requirements.md (S45),
  FINDINGS.md 31, testing-and-tools.md.
- **Protocol**: not bumped. `potions_by` is optional, unset in the pack, and not written back
  when unset, so world.json, its content hash and the wire are unchanged.
## Pets second pass: egg configurations and egg telemetry (2026-12-15, Register 3 S46)

Austin's directive of 2026-12-15 13:39 UTC, §3 Pets (branch `p119/pets2`). Nothing in play
changes except the telemetry; every option is off by default and measured on its own.

- **Live (approved telemetry)**: `crates/kernel/src/pet_econ.rs`. `PetEcon` counts every egg
  and pet flow by row (permadeath, softcore, resident, tester, admin): eggs made by source
  (kill, boss, loot, journey, incubator with gold, admin), a resident's full basket, Market
  listings, sales and buys with gold (from `Exchange::egg_fills`, so fills outside commands
  count), barter, hatches and hatch-ups, pets released, rerolled and levelled with gold, egg
  items lost to death or destroyed with bags, restored and evicted eggs and pets.
  `Ledger::eggs` (minted and burned by rarity) and `World::pet_audit` (stock = minted - burned;
  not part of `World::audit`). `economy.tsv` gets 31 columns appended after econ.rs's own and
  `resident` and `tester` lines (column order: docs/economy-config.md "Egg and pet columns").
  `econ.rs` itself is not edited. Counters are not saved: old saves load, no protocol bump.
- **Experimental (off)**: `pet::EggConfig` on `World::egg_cfg`; server flags
  `--egg-formula-c` (Formula C by encounter danger `Monster::danger.max(tier)`, bosses +4),
  `--egg-incubator-top=<rarity>` (Pet Sitter stops above it) and
  `--egg-hatch-up=live|no-divine|off`; passed on to child worlds. Separate from
  `--loot-candidate`, which by its own contract changes no egg chance.
- **Measured** (`crates/kernel/tests/pet_config.rs`, 7 fast tests, 4 ignored measurements):
  exact danger 1-20 tables live vs C; 3.68M real kills in two seed sets matching them; Forager
  max x3.39; hatching up 33-56% of Divine pets under C (about 0-3% live); incubator evaluated
  (Divine ceiling 6M; sink projected); residents and stand-in players apart (100 residents an
  hour: Divine eggs live 106-121, C 0-2). Duplicate sinks documented only. Results:
  docs/pet-economy-investigation.md §11; outputs /home/claude/bench-p119/pets (not committed).
- **Docs**: pet-economy-investigation.md (§11 added; finding 10, §8, §9-10 superseded lines
  marked), economy.md, economy-config.md, testing-and-tools.md, README.md, roadmap.md, the S46
  register row; tools/audit-export (telemetry text, data needs, decision 16).
- **Merge notes**: `server/src/game.rs` (economy.tsv header and lines, AD_ITEM) and
  `server/src/main.rs` (flags) may meet the abuse-telemetry and loot branches; `world.rs`
  hooks are one-line calls. `build_package.py --no-calc` needs an existing (gitignored)
  `tools/drop-calc/drop-calc.html`.
## Economy Architecture directive: pricing layers, price limit, telemetry, reports (S48, 2026-12-15)

Austin's Economy Architecture and Private Deployment Clarification directive (economy parts)
and section 6 of the first directive. Branch `p119/econ`, protocol 120. Live behaviour changes
only where the directive approved it; everything else is a report or an OFF candidate.

- **Pricing layers** (`shared/src/pricing.rs`, new): base value, equipment value (rarity,
  unique enchantments), the Market's initial guide, NPC purchase price (the Shop's), NPC sell
  value (none: the Shop never buys), trade history (`Exchange::history`, `TradeStats`) and
  acquisition and utility inputs (`valuation_inputs`); `World::valuation(code)`. With no
  overrides every layer equals the old price (unit tests in pricing.rs, test
  `pricing_layers.rs`).
- **Guide overrides**: optional `"guide"` on an `items.json` row (1..`MAX_PRICE`), the Market's
  initial guide only; none set. `"value"` is now validated 0..`VALUE_CAP`.
- **No guide clamp on player prices** existed (kernel, server, client, barter); now tested
  (`economic_integrity.rs` `guide_prices_never_limit_player_prices`).
- **Price limit** (live): `town::MAX_PRICE` 2,000,000,000 -> `i64::MAX / MAX_QTY`
  (922,337,203,685,477), the old value being a leftover of the 32-bit wire. Offer totals use
  `checked_mul`; tax, trade totals and held gold saturate; drift's demand term is i128. The old
  2B stays as `town::VALUE_CAP` on default worths (Shop, insurance, reference price) because
  lifting that changes prices. Coin stacks stay at `COIN_MAX` (technical). Rollback to 119:
  offers above 2B load as closed and are refunded (persist `offer_parse`).
- **Guide band**: 1/4..4x stays live; `--guide-unbounded` (server flag, off) removes it
  (`Exchange::guide_unbounded`; unit test: after 200 trades at 50,000 on a 1,000 default the
  live guide holds at 4,000, the unbounded one passes 10,000).
- **Residents' economy apart** (live, logging only): `econ_of` now gives residents their own
  bucket (`World::watch.residents`, `kernel/src/watch.rs`); their kill loot, which bypassed the
  drop path, is counted. `economy-residents.tsv` every 10 minutes. No player figure changes.
- **Abuse telemetry** (live, logging only): `watch.rs`, 9 signals (gold_rate, kill_rate,
  long_session, received, one_sided_barter, new_transfer, price_outlier, payment,
  payment_velocity), provisional thresholds in `watch::THRESHOLDS`, `abuse.tsv` written each
  second. Nothing is blocked. Format in economy-config.md. Kept out of `econ.rs` except the
  three-line `econ_of` change (the pet telemetry work edits econ.rs in parallel).
- **Reports**: docs/market-normalization-review.md (plain listings, a `town::listing`
  proposal; nothing changed; residents list enchanted gear at a rarity-inflated guide),
  docs/gold-generation-model.md (faucets exact: 46,000 a day free, flat by stage; Gold Pouch
  about 40-82 gold an hour measured; loot reference worth kept apart as market-income
  potential; residents' economy; resident purchase budgets evaluated, not built),
  docs/monetization-architecture.md (entitlements proposal; nothing built, no prices).
  Measurement outputs: `/home/claude/bench-p119/econ` (machine-local).
- **Tests**: new `pricing_layers.rs`, `econ_watch.rs` (5), `gold_generation.rs` (one fast,
  one `#[ignore]` measurement), two in `economic_integrity.rs`, one in `exchange.rs`, three in
  `pricing.rs`. `stress.rs` `extremes_hold` buys at `MAX_PRICE` with a quantity every account
  can escrow in all twelve slots (`MAX_PRICE` x `MAX_QTY` is now the whole 64-bit range).
- **Docs**: economy.md, economy-config.md, protocol.md (120), README.md, roadmap.md,
  consolidated-requirements.md (S48), ARCHITECTURE-SPEC.md decision log; audit export: manual
  market_config, store_config, gold_sources, unresolved_decisions (E1-E6), data_dictionary,
  build_package.py copies the three reports, exporter writes `value_cap_default_worths`.
- **Protocol**: 120 (`MAX_PRICE` is shared and checked on the wire's offer path; items.json
  gains a field).

## Benchmark method, Convergence and Demon Pit (S53, 2026-12-15)

Austin's directive 2026-12-15 19:33 UTC §2. Branch `p119/bench` (from `p119/stability`).
**Test code and docs only; live game behaviour unchanged** (no content, kernel, price, drop or
item change; candidate loot and Formula C untouched).

- **Harness** (`kernel/tests/class_bench.rs`): `Method` (Old / Bound / Rules / Dodge),
  `survival_s53`, `kills_s53`, ignored test `class_survival_kills_s53`, fast test
  `s53_survival_stays_in_the_leash`. `Policy` gained `bound` and `rules` (both off in the old
  constants, so every earlier measurement is unchanged; the old survival rows rerun identically,
  220/220). Leash bound 15 tiles from the start; engaged-time rows; threat target; Stasis/Banish
  never on the enemy being killed; human-like dodge variant.
- **Shared dodge**: `kernel/tests/bench_dodge/mod.rs`, moved unchanged from
  `combat_investigation.rs` (which now uses it).
- **Encounters** (`combat_investigation.rs` `encounters_s53`): six standard parties, encounter
  benchmark seeds, brain / human-like / perfect dodge / lower-danger counterfactual; hits
  attributed by enemy. Brain rows repeat the encounter benchmark exactly.
- **Findings**: the old survival ranking was mostly the leash (engaged 72% to 93%; survived
  120 s 115 to 63 of 220); dodging cuts damage per engaged second 15% on average; Druid and Bard
  stay weakest when held in the fight. Convergence: perfect dodge 19/30, danger-13
  counterfactual 18/30, human-like overlay 2/30, trash and Arbiter ~75% of killing blows.
  Demon Pit: demon-spawn fires the Demon Lord's own attacks (7.9 bullets/s, 756 dmg/s on the
  row), 178 of 212 killing blows; perfect dodge 29/30, danger 4 28/30.
- **Outputs**: `/home/claude/bench-s53/` (machine-local; fdbfb36 folder plus S53 files).
- **Not done**: Abyss stages benchmark (needs a realm-collapse harness); a route-planning
  human-like controller for Convergence.
- **Docs**: new benchmark-method-and-encounters.md; class-benchmarks.md (S53 section, old leash
  text marked superseded), combat-investigation.md, README.md, roadmap.md,
  consolidated-requirements.md (S53), HANDOFF-P119.md.

## Live bug fixes from Austin's playtest (S54, 2026-12-15)

Branch `p119/livefix` (from main d2eb167, protocol 120). Details, causes and tests:
[`docs/live-bugfixes-2026-12-15.md`](docs/live-bugfixes-2026-12-15.md).

- **Enemies invisible in dungeons** (server, `frame.rs`): snapshot rows were filed in the
  interest cell of the 16-bit wrapped wire position; dungeons (and the east of realms 3 and 4)
  lie past tile 4,096 on a 150-200 seat world, so their rows went to a cell 4,096 tiles away
  and were never sent. `pack` now keeps the high position bits off the wire. Test
  `frame::tests::enemies_in_a_dungeon_are_sent`. No wire change; the deaths were real.
  Server only: commit 7b6f5c1 alone deploys at protocol 120.
- **Potion of Recall** (client `ui.rs` `quick_move`, kernel `move_quick`/`UseQuick`, shared
  `item.rs`): a double-click or right-click on it (and on food and forge plans) sent nothing;
  quick slots took only potions. It is now quick-slot kind 4 (`item::RECALL_KIND`,
  `quick_kind_of`, `QUICK_KINDS`), used from a quick slot exactly as from the pack
  (`World::recall_potion`; only in Pocket Dim, as designed). Bank and Market unchanged. Tests
  `a_potion_of_recall_sits_in_a_quick_slot` (kernel) and
  `ui::tests::a_potion_of_recall_is_used_and_slotted_like_a_consumable` (client).
- **Double-click vs drag** (client `ui.rs`): a press lifted the item at once. `ui::Grab` lifts it
  only after a 5-pixel move or a 0.25 s hold; a second press within 0.35 s uses/equips.
  Right-click unchanged. Test `ui::tests::a_double_click_uses_and_only_a_move_or_a_hold_drags`.
- **PROTOCOL 121** (the quick-slot kind byte carries a new value; shared item rules changed):
  players need the new client for fixes 2 and 3.
- **Docs**: live-bugfixes-2026-12-15.md (new), protocol.md (121), architecture.md (map past
  4,096 tiles), gameplay.md (recall, drag), roadmap.md, consolidated-requirements.md (S54).
- **Regression**: 495 passed, 0 failed, 54 ignored (workspace, release).

## Client smoothness: start, sign in, switch character, quit (S55, 2026-12-15)

Branch `p119/client` (from main 4ab2493, protocol 121, unchanged). Austin: 10-25 s before the
window opens, no loading screen, lag on log in/out and quit, chunkier than before. The client
had never been measured. Method, numbers and causes:
[`docs/client-smoothness-2026-12-15.md`](docs/client-smoothness-2026-12-15.md).

- **Measuring** (client `boot.rs`, new): each step marked from process start, written to
  `startup.log` beside the game, printed with `LOTL_TIMING=1`. Headless `--relog` switches
  character, comes back in and quits, timing each; the headless summary adds the slowest
  in-world frame.
- **Start** (client `assets.rs`, draw `atlas.rs`, `main.rs`): `Art::rescale` built every skin
  at every size before the window opened (`Atlas::warm`, from `f22b704`): 16.4-19 s and 7.7 GB.
  The window now opens first with a "Loading..." card (0.02 s), the menu draws at 0.47 s, and a
  thread builds skins ahead at the size drawn now (`Atlas::build_skin`, `Art::want`): classes
  and keepers first, monsters as they appear in snapshots. 0.6-0.75 GB in play; slowest frame
  in 40 s of realm play 18-33 ms. `Atlas::rescale` takes `&self` (atomic tile size) so the atlas
  is shared (`Arc<Atlas>`); `Atlas::warm` stays for the editor and tests.
- **Sign in / switch character** (client `front.rs`, `game.rs`): `net::connect` (DNS, TCP,
  WebSocket handshake) ran on the screen's thread, and so did `Game::new` (the whole world map,
  1.8-2.9 s). Both now run on their own threads (`Front::connecting`, `Front::building`; the link
  waits with the game so no message is lost). The map as made is kept (`world_map`) and copied
  on the next entry to the same world: switch character 0.1-0.2 s. `Terrain` derives `Clone`.
- **Quit** (`main.rs`): drops the session (socket closed, server saves as on any log out), writes
  `startup.log` and exits without freeing every sprite: 0.03 s.
- **Not changed**: server account claim/hand-over flush to disk on the tick thread (fine locally,
  worth checking in the VPS `slow.log`); built monster skins are kept for the session (no
  eviction); first entry still waits about 1-2 s for the world map (behind a drawn screen).
- **Docs**: client-smoothness-2026-12-15.md (new), client.md, testing-and-tools.md (`--relog`),
  roadmap.md, consolidated-requirements.md (S55).
- **Protocol**: unchanged (121). Players need the new client for the fixes; the server is
  untouched.
- **Regression**: 495 passed, 0 failed, 54 ignored (workspace, release).

## 2026-12-15 (evening): S55b game loading screen

- Austin wanted a real loading screen like the launcher's splash. The window opens at once,
  then a loading screen (turning portal, game name, progress bar) stays up until the classes
  and town keepers are built; three builder threads instead of one. Menu with everything ready
  at 2.4 s here (was 0.5 s with skins still building, 16-19 s before S55).
- Code: `crates/client/src/front.rs` (`loading_screen`, `first_card`), `assets.rs`
  (`loading`, builder threads), `main.rs` (loading loop). Docs: client-smoothness-2026-12-15.md.
- Protocol unchanged (121); client only.

## 2026-12-16: S56 bounded monster sprite cache and dungeon preloading (Phase A, part 1)

- Directive P121 §2: built monster sprites were kept for the whole session (S55 left this for
  later). The atlas now counts the bytes it holds against a budget (`LOTL_SPRITE_MB`, default
  1024 MB) and, between frames, lets go of the monster skins drawn longest ago (none drawn or
  built in the last 600 frames, never the classes or the pinned first batch of classes and town
  keepers). A skin let go is asked for again and built on the side builders, or on the spot if
  drawn first: never invisible. Drawing holds an `Arc` of the sprites it draws, so a cell let go
  never pulls sprites from under a draw.
- A dungeon's roster (minion, minions, elites, boss) is queued for the builders when its portal
  is within 18 tiles or once inside (`LOTL_PRELOAD=0` turns it off to measure). First 120 frames
  inside Demon Pit here: slowest 28-33 ms without, 11-12 ms with. Long headless session: 619 MB
  of sprites without a budget, 503 MB with `LOTL_SPRITE_MB=400`.
- Code: `crates/draw/src/atlas.rs` (`trim`, `pin`, `held`, `next_frame`, cells are
  `Mutex<Option<Option<Frames>>>`), `crates/client/src/assets.rs` (`end_frame`,
  `want_dungeon`, first batch pinned), `game.rs` (`dungeons_near`), `main.rs` (headless report
  lines `dungeon entry:` and `sprites:`). Tests: `crates/draw/tests/sprite_budget.rs`.
- Docs: docs/phase-a-stability.md, consolidated-requirements.md (S56), HANDOFF-P119.md start
  table, roadmap.md. Protocol unchanged (121); client only. Not deployed.

## 2026-12-16: S57 account claims and hand-overs off the tick thread (Phase A, part 2)

- Directive P121 §2: no blocking disk work on the simulation thread during play, ownership
  kept atomic. New `crates/server/src/claims.rs`, a claims thread in the `SideDisk` pattern:
  account claims and take-overs (flushed before the answer), hand-over requests (`wants`, with
  whether this world holds each), roster reads, and the restart, update and tuning files. A
  claim is pending until the thread answers; the player waits in `waiting` meanwhile while
  everyone else plays; one claim per account in flight.
- Hand-over in two steps (`game.rs` `handover_start`/`Transit`/`handover_undo`): the batch goes
  to the saver and the characters leave the world at once; each tick polls the answer; refused
  by the disk, they come back as they left; no answer, it keeps waiting (never two copies). The
  old 30 s wait on the tick thread is gone.
- `Store::claim_new` writes the header under `<account>.claim-<world>`, flushes it and
  hard-links it into place: two worlds claiming at once cannot both win, and no world ever sees
  an empty file (which read as held by nobody and could be taken over: a race the new test
  found in the old code).
- Tests: `claims::tests` (concurrent logins, reconnect during a pending claim, take-over,
  stuck disk), `game::handover_tests` (interrupted hand-over, hand-over cut short, trade sides).
  Checked live with two local worlds: claim, then three hand-overs back and forth.
- Docs: docs/phase-a-stability.md part 2, server-pause-investigation.md, consolidated-
  requirements.md (S57), HANDOFF-P119.md start table, roadmap.md. Protocol unchanged (121):
  no wire or save format change (the `.claim-<world>` file is transient). Server only. Not
  deployed.

## 2026-12-16: S58 ability physical objects (amendment P121-A section 8)

Austin's playtest: a thrown grenade lying on the ground was a plain circle though its explosion
had art; other classes had the same gap. Branch `p121a/fx`, client and content only, protocol
121 unchanged (no wire or save type touched). Not deployed.

- Physical objects now have their own art, upright, about 0.45-1.6 tiles, drawn on top of the
  ground ring (`tools/import_vfx.py` `OBJECTS`, written as `content/sprites/props/dv-<id>.png`):
  Frag Grenade (the Grenade item icon, olive pineapple), Cluster Bomb and its bomblets (the
  round bomb icon), Fire Bomb (the fire grenade icon), Mirror Step's decoy (the Witch's own
  idle sheet, pale blue and see-through), Summoner swarmlings and leech wisps (the ghost wisp
  effect, violet and crimson), the Guardian (a golem sheet turned ally blue, see-through so it
  never reads as an enemy golem), the Watcher's sentinel eyes (a beholder sheet, gilded).
- A thrown thing tumbles while it flies (four quarter turns) and lies still once down. The
  grenade's warning stays geometric: once down, a ring at its burst's reach (from the burst
  shot's range) fills as the fuse burns, under the grenade.
- Devices that were plain beads now have effect art (set and unique bursts, secondaries).
  Snare trap drawn 0.3 tiles tall (it drew a 3.3-tile fence).
- `render.rs` `device_art` draws any device's art; summoned things with a body are drawn whole.
- Tests (`render::device_art_tests`): every device but a telegraph (`mark`) has a skin or art;
  thrown objects 0.35-1.0 tiles and upright art at most 2.4 x 2.6 tiles; a drawing of every
  device (`LOTL_DEVICE_SHOTS=dir` saves the sheets as PNGs for looking at).
- Coverage matrix: `docs/fx-coverage-matrix.md`, generated from code and content by
  `crates/client/src/fx_matrix.rs` (`LOTL_FX_MATRIX=<path> cargo test --release -p lw-client
  fx_matrix`): every class, base ability and three styles, each applicable stage with its asset,
  PLACEHOLDER or PROCEDURAL. Test `no_physical_object_is_a_circle` fails if a thrown, summoned or
  deployed object an ability makes falls back to the plain bead. Remaining placeholders are listed
  at its top (most common: nothing drawn on cast for self-buffs and forms, enemy statuses not
  shown on the enemy, devices vanishing with no expiry effect, Druid forms with no form skin,
  Bolt Case with no item icon).

### S58 part 3 (2026-12-16, Austin: "we have sprites for all of these ability spawns")

Merged to main with parts 1 and 2. Client and content only, protocol 121 unchanged.

- Decoy (Mirror Step) is now a small Hideout training dummy (mannequin 1, 0.95 tiles), as Austin
  asked. Sentry turret is the mounted ballista turret from SmallScaleInt's 2D Fantasy Dungeon
  pack (`Animations/Traps/Turret1`, eight facings; source frames in `art-src/small/turret/`); it
  turns to the nearest enemy in its reach (client-side pick: `Prop::facings`,
  `Prop::facing_frame`, `render.rs` Device arm). The old rusty pipe gun is no longer used
  (`import_small.py` no longer writes `dv-turret`). Searched every zip and upload for a modern
  sentry/gun turret: none exists; this is the only turret sprite in Austin's packs.
- New PVFX (CC0) effects, `tools/import_vfx.py` `BURST_FX`, `STATUS_FX`, `GONE`
  (`--only effects`): a device going plays its index "gone" burst (`VfxKind::Gone`, puff for
  summons/decoy/trap, wreck for turret/drones, dispel for auras; bombs keep their explosion);
  steps (Witch blink, Samurai dash) show start/end bursts for you and for other players, and a
  step of your own no longer counts as a portal (no warp beam, entities and shots kept:
  `game::step_reach`, `step_fx`); Speedy, Invisible, Damaging, Berserk taking hold on you and a
  form change each play a burst; stunned enemies show the stun-stars art; you show haste at your
  feet while Speedy, a shield bubble while Warded, a shimmer while Invisible.
- Druid forms: Wolf and Bear keep the tinted `form-wolf` and `form-bear` skins from the entry
  above; Hawk now wears `sky-predator` (the black grouse; its flight cycle plays as every role,
  as it does for the Grove's Sky Predator), better than the Druid unchanged. Only you see your form: other players' forms are not on the wire.
- Matrix now: 40 PLACEHOLDER (was 86). Left: enemy statuses other than Stunned, and other
  players' statuses (protocol 121 does not send them; needs a protocol change), and 4 abilities
  with no item icon (Bolt Case and others: waiting on Austin's art).
- Tests: `cargo test --release --workspace`; `device_art_tests`, `fx_matrix` (regenerated).

### S58 review round 1 (2026-12-16, REV-001 items 1-4), **protocol 122**

- Matrix: 0 PLACEHOLDER, 0 PROCEDURAL (was 40 and 90). Regenerate with
  `LOTL_FX_MATRIX=<abs path> cargo test --release -p lw-client fx_matrix`.
- Impacts and casts: `fxpick.rs` reads a volley's element from its colour (bullet, physical, or
  fire/ice/water/nature/lightning/holy/arcane/shadow) and plays PVFX `fx-hit-*` / `fx-cast-*`
  bursts (`props::FX_HIT_0`, `FX_CAST_0`); guns play `fx-muzzle` (16 facings). The spark and
  cast-ring primitives are gone (`VfxKind::Impact`/`Cast` removed).
- Your own Damaging/Berserk/Healing/Armored show PVFX loops (`sf-power`, `sf-berserk`,
  `sf-regen`, `sf-armor`) in place of colour rings.
- Protocol 122: `S_SNAP` ends with status marks (`lw_protocol::write_mark/read_marks`,
  `lw_shared::status::SHOWN` bits; server `frame.rs` builds them for players and awake monsters,
  within 2 cells, not yourself, cap 120). Client `Game::marks`; `Props::marks` draws one status
  at a time (a second each) at the entity's feet, PVFX loops `props::MARK_FX` (`sf-slowed`,
  `sf-cursed`, `sf-weak`, `sf-exposed`, `sf-broken`, `sf-bleeding`, `sf-paralyzed`,
  `sf-poisoned`, `sf-stasis`, `sf-tslow`, `sf-locked`, `sf-inspired`, plus the self loops).
  Appended bytes only: no save change, no wipe.
- Item icons: Bolt Case 0-6 from the craftpix arrow-and-bolt pack (`import_family_icons.py`).
- FX-006: `render.rs` `fx_sheet_draws` (LOTL_FX_SHOTS=dir) draws every burst, self loop and mark
  on the training dummy at its game anchor and layer, five moments each; sheets in project files
  `previews/fx-006/`. Fixed from it: trailing blank frames dropped in `import_vfx.py` (loops
  blinked off), marks moved from mid-body to the feet, and the old Holy Nova / Dark Burst /
  Heaven's Fury sheets (flat pale blobs) replaced by PVFX `holy/holy-nova`,
  `shadow/shadow-burst`, `holy/divine-beam` (same keys; re-running `make_props.py` undoes it, so
  run `import_vfx.py --only effects` after it). Not done: a frame-time line.
- Round 2 (REV-005, same day):
  - Big bursts (2.5 tiles or more: novas, pillars, the grenade's smoke; `props::big_burst`)
    are drawn under the bullets and characters (`render::world`, before the depth-sorted list)
    and thin out over the second half of their life. Grenade blast 4.2 to 3.4 tiles, Heaven's
    Fury 4.0 to 3.2. Test `big_bursts_leave_bullets_visible`: a 2560 x 1369 scene with four
    rings of enemy shots through all seven big bursts. The share of bullet pixels under a burst
    that still show is at least 64% at every moment (it was 57% before the change). The scene
    images are in project files `previews/fx-006/combat-*.png`.
  - Cursed is now a hex sigil under the feet (shadow/hex-sigil). Weak is amber chevrons over the
    head (ui/debuff-arrow, `import_vfx.py` TINT; `MARK_FX` gained a lift column).
  - Frame-time line: run `lotl --headless --fx-storm` (bursts and marks drawn only, nothing
    sent) against a local server, in a dungeon, 1300 frames. With the storm a frame took
    12.5 to 12.9 ms; without it, 11.3 to 12.4 ms. The headless canvas for `--size 2560x1369` is
    1280 x 684. No frame went over 50 ms beyond one load hitch in each mode.
  - Austin (07:19 UTC): Invisible on you no longer shows the cloak shimmer. You are drawn at 20%,
    and while you move you leave `fx-dust` (smoke/dust-puff) behind you every 5 ticks
    (`game.rs`). `sf-cloak` is no longer drawn.
- Status icons for the HUD buff row (UI thread's request): `content/sprites/ui/status.png`,
  32 x 32 cells, cell N = status id N (`lw_shared::status::IDS` order), `status.json` lists the
  ids; built by `tools/import_status_icons.py` from PVFX frames. Wiring into `ui.rs` is the UI
  thread's (UX-104).
- Coordinator note: the art audit of Austin's local folder found a sci-fi plasma cannon turret
  (craftpix space-trap pack) and modern drones; once they land in 2d-art, consider swapping the
  ballista Sentry (`import_vfx.py` OBJECTS).

## 2026-12-16: FX-014 unused-art picks (Austin: "pick something that hasn't been used yet")

- The Rot Spider is now the Rot Crawler. It uses 2D Zombie pack 2's Decay 03 zombie on its
  crawl clips. The id stays `rot-spider`, so saves and boss adds are unchanged.
- Untiered icons: all 127 Untiered items that showed their family's UT picture now have
  their own. They come from unused craftpix icons in 2d-art, via the new
  `tools/import_ut_icons.py`. The picks are in `art-src/icons/ut/picked.json`; Austin
  swaps any he dislikes in the item viewer.
  - Each pick is checked against every cell already in the atlas, so nothing repeats.
  - Guns fall back to the free-guns pack.
- The forge plan and the Potion of Recall are now craftpix pack icons instead of code
  drawings. Run `import_ut_icons.py` after `make_plan.py`.
- Two orphan atlas cells (648, 680) remain from a re-pick. They are harmless.
- Sheath: still no sheath art anywhere. The Untiered Sheath item got a curved blade, and
  the tier icons stay as katanas in scabbards.
- Megarares: none exist yet (content freeze), so they need no art.
- Evidence: `previews/fx-006/fx014-new-item-icons.png` and `fx014-rot-crawler.png`.
- Austin, 17:24 UTC: the picks must be the right kind of item, not just unused. The armour
  was redone:
  - Robe, Leather and Plate now use only chest pieces of the right kind: the cuirass pack's
    long robes, leather cuirasses and plate cuirasses, plus plate from armor pack 6, the
    rpg-armor pack and knight-armor.
  - Robes and leathers past the unused stock are hue-turned recolours (Austin allows them),
    written `<file>@hue<deg>` in `picked.json`.
  - Quivers are real quivers from the Mystic RPG icon pack (store licence).
  - Helms are real helms, and a helmet that had been taken as a skull was swapped.
- REV-051 swaps (`--repick`, cells reused): Badge of the Marshal and Hand of Fate now use
  rounds from the free-guns pack, because the pirate shot piles read as gold coins. Wand of
  the Last Word is now a twisted wand; the old one read as a bow
  (`previews/fx-006/fx014-rev051-swaps.png`).

## 2026-12-16: FX-010/014 pass (after REV-041)

- FX-010: I looked at all 64 effects in the renderer's sheet (`render.rs` test, with
  `LOTL_FX_SHOTS`, writes `fx.png`).
  - Fixed: `fx-hit-holy` and `fx-hit-arcane` began after their strongest frames, so each
    showed one faint flash. They now start at 0.06 and are 1.1 tiles.
  - Fixed (REV-042): `sf-bleeding` was a few drops at the feet. It is now
    `status/bleeding-pulse`, built by `tools/compose_bleeding.py` from PVFX drips plus an
    `impacts/blood-splat` spurt at the chest every 0.8 s
    (`previews/fx-006/fx010-bleeding-before-after.png`).
  - Before/after: `previews/fx-006/fx010-before-after.png`.
  - Every other effect reads clearly and has its own look.
- FX-014: no licensed art exists in 2d-art or the project archives for what is left:
  - a spider, for the Rot Spider;
  - a scroll or potion to replace the plan and recall icons. The only candidate is a 16 px
    fire potion with no licence.
  Megarare art, class sprites and the Sheath still wait on Austin. The Druid's wolf and bear
  forms were mislabelled as stand-ins: they are real animal-pack art (gold-tinted). The
  register now says so.

## 2026-12-16: Sentry turrets from Austin's AI sheet; FX-009 review fixes (REV-038)

- Austin's sheet of 36 AI turrets (8 views each) is in `art-src/turrets/austin-ai-turrets.png`.
  `tools/slice_turrets.py` cuts it up. The sheet's N/NE/... labels do not match the views,
  so PICKS maps views to facings by eye, mirroring where needed.
- Austin: keep the ballista, and don't let the Sentry have only one look. It now gets a turret
  per Grenade:
  - T0-T2: ballista
  - Mills and Pineapple: MG
  - Frag: autocannon
  - Thermite: flame
  - Rift Charge: laser
  - Plasma Charge: plasma
  - UT Singularity: beam
  - UT Project Overkill: missile
- How it works: new device rows `turret-*` with `look_of: "turret"` and `look_items`
  (`DeviceDef::look`). `Content::link` refuses a look that differs from its device in
  anything but id, name and colour. `Content::device_look` picks the look, and the kernel
  applies it in `deploy_from` for a player's device only.
- The rows are appended at the end of `devices`, so no index moves. This changes the content
  hash only: no wire change, no PROTOCOL bump.
- Tests: kernel `the_grenade_held_picks_the_sentrys_turret_look_and_nothing_else`, shared
  `a_device_look_must_match_its_device`, client `turret_looks_draw`.
- Evidence: `previews/fx-006/sentry-turrets-in-game.png` (renderer, each look facing an
  enemy from 8 sides) and `sentry-turrets-by-grenade.png`. The 29 spare turrets are listed
  in missing-art-register.md.
- REV-038 FX-009 fixes:
  - Final Verse, Dead Star and Covenant are now 1.9-2.2 tiles long and brighter
    (`previews/fx-006/fx009-specks-fixed.png`).
  - The "30th" unique, Baton Order's End, is a retired family. No class wields it, and
    `weapon_fx` rejects a family no class uses, so it cannot be fired and needs no look.

## 2026-12-16: Tech art stream (Austin's directive §11: BUG-005, FX-008/009/010/013/014)

- BUG-005: the grenade already used its sprite for its whole life since S58 part 1. Proof from
  the real game: `lotl --headless --dungeon --device-shots DIR` (new flag, testing-and-tools.md)
  as the Soldier. The frames show it in flight, lying on its fuse ring, then the blast. Audit:
  every device has art (test) and every shot in `shots.json` has a sprite.
- FX-008: the gun rounds and frag shard were drawn in code (`make_props.py make_tracer`
  etc.). They are now PVFX `scifi/bullet-tracer`, tinted per weapon, 1.4x the old drawn length
  (`import_vfx.py --only rounds`, ROUNDS). The warp beam and heal sparkle are PVFX
  (`teleport-beam`, `holy-heal`, whitened, since the client tints them). `make_props.py` no
  longer writes any of these. Note: `make_props.py` rewrites `props/index.json` whole, so run
  `import_vfx.py --only effects` after it.
- FX-009: 29 of the 30 untiered weapons have a look of their own; the Baton one is retired.
  Seven `ut-*` pattern shots were restyled. 22 got a copy of their family's shot: same flight
  and stats (`Content::link` enforces `flies_like`), new sprite and colour. They are picked by
  a new `weapon_fx` field, `"item": "<items.json key>"` (`WeaponFx::item`,
  `Content::weapon_shot`, written back by `to_files`, checked in `link`). New shots are
  appended to `shots.json`, so no index moves. Gun copies end in `-round` so `fxpick` still
  treats them as bullets. Tool: `import_vfx.py --only uniques` (UNIQUES). Swings keep only
  their strong frames.
- Evidence (project files `previews/fx-006/`):
  - `fx008-009-shots-in-game.png`: all rounds and unique shots in flight, drawn by the
    renderer. New test `render.rs shot_sheet_draws`; set `LOTL_FX_SHOTS` to save it.
  - `fx008-rounds-before-after.png`, `fx009-uniques.png`, `fx014-before-after.png`.
  - `bug005-grenade-lifecycle-headless.png`.
- FX-010/FX-014: the wooden chest from 2D Fantasy Dungeon and the pack grenade for the
  cluster bomb were tried and rejected: isometric and harder to read than the current art.
- FX-013: new `docs/missing-art-register.md` lists every art kind with real, stand-in, code or
  missing, and its evidence.
- Content hash changes (new shots, rules). There is no PROTOCOL bump: the change is cosmetic,
  and client and server ship together.

## 2026-12-16: Requirements register (amendment A §1)

- New `docs/requirements-register.md`: the permanent traceability register Austin asked for in
  `docs/DIRECTIVE-AMENDMENT-P121-A.md` §1. 225 rows in areas DOC, PROC, STAB, PERSIST, CLIENT, BUG,
  NET, FX, LOOT, PET, GATH, CRAFT, UPG, ECON, RES, MKT, MON, BENCH, CLASS, DUNG, EDIT, CONTENT,
  UI, DEPLOY, LORE, each with source, priority (A §9 P0-P4), status, files, commit, acceptance,
  verification, evidence, limits, dependencies and state; a map of every A and P121 section to
  rows; 13 recorded conflicts with precedence; 18 superseded rulings.
- Counts: Done 88, Partial 45, Open 86, Experimental-off 3, Deferred 2, Superseded 1.
- Findings while checking code by grep: aim assist defaults to on (`ui.rs` Settings), against
  Register 3 K (STAB-011); forge rarity upgrades cost raw ore only, not ingots (CRAFT-001/002);
  residents still get daily gold (RES-001); gold pouches still drop (ECON-010);
  `unresolved_decisions.md` item 29 and `proposed_changes_and_migrations.md` item 8 are stale.
- Docs only; no code or content changed. FX and economy work on `p121a/fx` and `p121a/econ`
  is recorded as Open (in progress) until merged with evidence.
- Every session: update the register in the same commit as the work; nothing Done without evidence.
- Druid forms: Wolf and Bear now wear a form skin (they drew the Druid unchanged). New skins
  appended to `content/skins.json` (no index renumbered): `form-wolf` (the grey wolf sheet tinted
  tawny gold) and `form-bear` (the brown bear sheet, near black, lifted to a warm brown), so a
  Druid in form reads as an animal yet not as the realm's grey wolves or black bears, and stands
  out on grass (a green tint was tried and vanished into it). Presentation only: the kernel never
  reads a form's skin. Hawk has no fitting bird sheet yet (`sky-predator` lacks its Flight clip)
  and stays a PLACEHOLDER.
## 2026-12-16: S59 loot, gathering and upgrade measurements and candidates (off)

- Amendment P121-A §2-7, §10 (Austin's playtest: Legendary and Divine far too common at
  danger 1-10, forge reaches Divine too easily, ore far too fast, bars unused by recipes).
  New `crates/shared/src/progression.rs`: `EconConfig` (all off, `LIVE`), the §3 rarity table
  (`RARITY_P121A`), the gathering scale and the bar upgrade recipe. Server flags
  `--rarity-candidate`, `--gather-candidate`, `--upgrade-candidate` (passed to child worlds);
  `World::econ_cfg`. Every candidate number is a candidate, not approved.
- Kernel: `item::drop_for_ppm` (rarity from an absolute row, everything else drawn as
  `drop_for_q` from the same roll), `world.rs` `roll_loot` (ordinary profile only),
  `gather.rs` (yield percent), `stations.rs` `OP_FORGE` (bars and essence).
- Tests `crates/kernel/tests/econ_progression.rs`: with every switch off the world hash and a
  fold of every live loot, gathering and forge roll equal main 6a56d85 (pinned there, checked
  there again); the switches on do what they say. `#[ignore]` measurements print the tables.
- Findings, part 1: live ordinary rarity is 60 / 26 / 10.5 / 3.43 / 0.07% at every danger
  (no danger term); danger 10 at 2,600 kills/h is 10 Legendary an hour and 1.93B guide value
  an hour (160M per five minutes; 248M with the max loot build). Supply and the x20 / x100
  rarity price multipliers both cause it. The §3 table cuts danger 10 Legendary 7x but guide
  value only 45%, and raises danger 17-20 Divine 4.5x. Bosses (flat 11.5% / 0.735%) evaluated,
  proposal only.
- Part 3, gathering: live 4,000-13,000 ore an active hour per metal (999 in 5-15 minutes),
  travel-bound (hundreds of veins per metal, a 600 s per-player respawn never binds; 3 s
  working; 5-25 ore; no skill; tool tier only gates). Candidate `--gather-candidate`: working
  20-36 s by metal (`GATHER_SECS_P121A`) and 16-21% yield (`GATHER_P121A`): the advanced miner
  (Prospector 2) measures inside every §4 band, 999 in 2.1-3.9 h. Fishing unchanged.
- Part 4, upgrades: new docs/crafting-graph-2026-12-16.md (every producer and recipe; copper
  ingots unused, cobalt and silver barely; the forge's rarity upgrade obsolete: iron ore only).
  Live Common to Divine is 300 x (tier + 2) iron ore, 5-32 minutes of mining, guide x100.
  Candidate `--upgrade-candidate`: bars of the tier's metal (copper T0-T2 ... riftsteel T9+)
  plus essence, shape 10/30/120/350, sized to §6 (T1-T3 2.5-3.5 h ... T10 37.5 h); scrapping
  returns 15% of those bars under it. No loop (`no_profitable_forge_and_scrap_loop`); no
  implementation defect found in forge, scrap, smelt, bench or blueprint.
- Part 5: resource flow table (live against candidate times) in the economy doc; the drop
  calculator (`tools/drop-calc`) gains an S59 rarity box (mirrored in `one_kill`, checked kill
  for kill against `World` with the candidate on in `exact_match_realm`) and an Economy panel
  (rarity per hour and waits by danger, guide value, ore rates and hours to 999, ore a bar,
  upgrade bars and hours, Legendary/Divine price multipliers, all editable); `--test` passes.
  Built copy for Austin: project files `tools/lotl-drop-calc.html`.
- Docs: docs/economy-progression-2026-12-16.md, docs/crafting-graph-2026-12-16.md,
  tools/drop-calc/README.md, consolidated-requirements.md (S59), roadmap.md. Protocol
  unchanged (121): no wire or save type changed (with `--upgrade-candidate` on, the client
  still shows the live forge cost). Not deployed; every flag off. Protocol unchanged (121). Not deployed.

## 2026-12-16: S60 econ merged to main; resident gold corrections (P121 §14)

- `p121a/econ` (S59, fc88a29) merged into main: loot, gathering and upgrade measurements and
  the three candidate switches (`--rarity-candidate`, `--gather-candidate`,
  `--upgrade-candidate`), all off. See the S59 section above.
- Approved resident corrections (directive P121 §14): `config::RESIDENT_GOLD` = 0; the
  residents' once-a-day gold loop is gone and `World::grant_daily` returns early for
  residents; journey rewards give residents no gold; `World::trade` refuses Market buy offers
  and Shop purchases from residents (they still sell). Existing balances are not touched (no
  wipe). Tests: `crates/kernel/tests/resident_economy.rs` (4), `econ_watch.rs` (resident
  gold_made 0), `kernel.rs` ledger and daily-gold tests adjusted (a Visitor now claims the daily).
- `econ_progression.rs` `LIVE_HASH` re-pinned for this deliberate change only: the merged main
  without it still gives the S59 pin 0x3f25_2798_7b8d_ebae (checked).
- A parallel attempt (loot/ore/forge candidates under other flags, boss-by-danger table) is
  parked on branch `claude/project-thread-atv8b3` (bd2549e), not merged. Its one finding S59
  lacks: bosses are the main D1-10 Legendary source (Wolf Den Knight ~45 Legendary/h live);
  recorded in register LOOT-005.
- Register rows LOOT-001/002/004/005/006, GATH-001/002, CRAFT-001/002/003, UPG-001,
  RES-001/002/003 updated. Not deployed; protocol 121 unchanged.

---

## 2026-12-16: standing reviewer, review charter and dev team (REV-001)

Austin asked for an agent that reviews work for him and for a role-tuned dev team.

- `docs/REVIEW-CHARTER.md`: the rules finished work must pass (process, no placeholder or
  primitive art except telegraphs, no PvP/Wilderness, softcore/permadeath, economy targets with
  the reviewer's pass lines per active hour, LOOT-005 B approved), what the reviewer may do alone
  (approve, switch on passing candidates, private VPS release with tests on and no wipe) and the
  short list that still goes to Austin (unsettled forks, real money, wipes, public/Steam).
- `docs/TEAM.md` and `.claude/agents/lotl-*.md`: lead, reviewer, economy, gameplay, server,
  client, techart, QA, release. One lead drives; roles are called as needed.
- Register: PROC-011, PROC-012 and a new REV section. REV-001 reviewed the S58 ability sprites:
  approved for private release (run 49727156622), FX-002 kept Partial and returned with five
  follow-ups (status sync over the wire, 90 procedural shapes, 4 icons, per-effect checks,
  interim ballista sentry).
- Next for the reviewer: the economy candidates from "Reconcile progression, loot and crafting
  economy" once that thread pushes (rarity b, Formula D eggs, recipe and scrap candidates).

## 2026-12-16: S61 Austin's economy answer as candidates (rarity B, rare eggs, recipes, scrap; all off)

- Austin's words (LOOT-005 answer) and every number: [docs/economy-s61-2026-12-16.md](docs/economy-s61-2026-12-16.md).
- New server flags, each off by default and forwarded to child worlds: `--rarity-b`
  (`progression::RARITY_B` ordinary, `RARITY_B_BOSS` = ordinary row `B_BOSS_LEAD` 4 dangers up;
  a dungeon/boss rule with its own profile keeps it), `--egg-formula-d` (`pet::D_QUALITY`, also
  used for event-boss eggs), `--recipe-candidate` (`progression::bench_cost`,
  `station_upgrade_cost`, `BLUEPRINT_INGOTS_X`/`ESSENCE_X`), `--scrap-candidate`
  (`World::scrap_recipe`, `SCRAP_PCT_CANDIDATE` 5). `EconConfig::B_ALL` = all economy candidates.
- Tests in `econ_progression.rs` (S61 section) plus `progression.rs` and `pet.rs` unit tests; the
  live pins are unchanged. Measurements: `measure_rarity_b`, `measure_recipes_and_scrap` (ignored).
- Client cost display: done after REV-002 (see the next section). Guide prices still open.

## 2026-12-16: REV-002, economy candidates switched on for the private server

- Reviewer checked S61 (77efed2) and the S59 gather candidate against REVIEW-CHARTER §3.4 and
  reproduced the rarity B measurements. Approved and switched on: `--rarity-b`,
  `--egg-formula-d` (with `--egg-incubator-top=Rare --egg-hatch-up=no-divine`),
  `--gather-candidate`. Returned: upgrade, recipe and scrap candidates stay off until the client
  shows the server's costs.
- New `deploy/server.args` (versioned list of live candidate switches), read by the server at
  start (`args_file_flags` in `crates/server/src/main.rs`, test `only_candidate_flags_are_taken`),
  copied by the release workflow and kept in each rollback point. See docs/operations.md.

## 2026-12-16: standing release approval for the reviewer (PROC-013)

Austin chose "Release now, and future ones too": the reviewer may release reviewer-approved builds
to the private VPS without asking (tests on, no wipe). REV-002 released by run 49736316012 (0a60184).

## 2026-12-16: UI/UX overhaul batch 1 (Austin's UI directive, phase 0 and first phase 1 fixes)

- New role and docs: skill `.claude/skills/lotl-senior-ui-ux/SKILL.md` and
  [`docs/UI-DIRECTIVE.md`](docs/UI-DIRECTIVE.md) saved verbatim from Austin's pack; agent
  `.claude/agents/lotl-ui.md`; TEAM.md row; register UI-005. Ledger and docs in
  [`docs/ui/`](docs/ui/UI_HANDOFF.md) (inventory, backlog `UX-nnn`, design system, test
  matrix, references). **No UI deploy without Austin's OK** (overrides the reviewer for UI).
- UX-001: the new-character class panel. The description is a 3-line scrolling box
  (`textbox::draw`), the ability text wraps to two lines then scrolls, and `ui::class_layout`
  shrinks panel then cards so the grid fits from 1024 px (it ran off both edges and the text
  ran into the weapon row at 1024x768). Headless `--stop create --class N` now shows that class.
- UX-002: shared requirements component `ui::Need`, `ui::requirements`, `ui::needs_inline`,
  `ui::missing_reason`, `ui::need_mark` (green tick / red cross, owned/required, short gold).
  Hideout stations migrated: forge raise, enchant reroll (gold and Essence each beside its
  button), workbench craft (+ pack space), tools, brews, blueprint rows, station upgrades.
  Buttons now say only the verb. Costs still come from `lw_shared::workshop`; nothing changed
  there. Workshop window 398 -> 440 px tall. Cook and Smelt rows still to do.
- UX-003: `ui::toggle` (selected state as lit frame + accent bar) for the Permadeath/Softcore
  choice, admin tabs and station tabs, replacing "[Label]" brackets.
- UX-004: Forge > Scrap asks for a second press ("Confirm scrap") before destroying an item.
- Tests: `cargo test --release -p lw-client` 33 passed (new `layout_tests`:
  `class_screen_fits_every_supported_width`, `requirement_rows`). Renders in
  `/mnt/project-files/previews/ui-overhaul/`. No protocol, save or gameplay change; not deployed.

## 2026-12-16: REV-002 follow-up, the client shows the world's crafting costs

- `progression::EconConfig` now holds every crafting cost the server charges in one place:
  `forge_cost`, `bench`, `station`, `blueprint`, `recipe_of`, `scrap_back`. The kernel
  (`stations.rs`) and the client (`client/src/workshop.rs`, forge, bench, station upgrades,
  blueprints, scrap preview) both call them, so they cannot drift.
- The server appends one byte to `S_WORKSHOP` after the stations: `EconConfig::craft_bits`
  (bit 0 `--upgrade-candidate`, bit 1 `--recipe-candidate`, bit 2 `--scrap-candidate`). The
  client reads it with `from_craft_bits`; a message without it reads as live, and older clients
  stop reading before it, so protocol 121 is unchanged.
- Tests: `econ_progression.rs` `client_costs_match_the_world_for_every_switch` (all 8
  combinations: what the world burns or gives equals what the client shows), client
  `workshop_message_carries_the_worlds_costs`, shared `craft_bits_round_trip_and_live_is_zero`.
- Flags stay the reviewer's to switch (`deploy/server.args`); none changed here.
## 2026-12-16: UX-009, Purchase Gold badges removed (Austin's choice)

Austin picked "Remove both badges" on the card: `town::GOLD_PACKS` "Most popular" and "Best
value" are now empty, so no pack carries a claim with no data behind it. Small change in a file
the economy owns (`shared/src/town.rs`, badge text only; amounts and prices untouched). Rendered
(`--menu shop`). lw-shared tests 99 passed. Not deployed.

## 2026-12-16: UX-002, Cook and Smelt rows use the requirements component

Alchemy Cook rows list fish and coal (counted like `Cook::held`) then herbs and essence, each
owned/required with tick or cross; Forge Smelt rows show ore (and coal) owned per ingot; long
ingot names clipped so they no longer run into the note. Rendered `--station smelt|plans|tools|cook`.
No recipe values touched. Not deployed.

## 2026-12-16: team hierarchy and model allocation

Austin's allocation and hierarchy are now in `docs/TEAM.md` and each `.claude/agents/lotl-*.md`
frontmatter (`model`, `effort`): coordinator Opus 5.5 high; reviewer (independent and
architecture review, security/transaction audits) and economy Fable high; server Opus 5.5 high;
gameplay, client, UI, tech art, QA, release Opus 5.5 medium; new `lotl-docs` (docs and routine
asset integration) Sonnet medium. Two or three implementation threads at a time.

## 2026-12-16: REV-003, crafting cost candidates switched on (release held for UI OK)

Reviewer approved the client cost fix (1d9a353) and added `--upgrade-candidate`,
`--recipe-candidate`, `--scrap-candidate` to `deploy/server.args`. Not released yet: main also
carries UI batch 1, which needs Austin's OK before any deploy (docs/UI-DIRECTIVE.md).

## 2026-12-16: REV-004, crafting candidates withdrawn; charter tightened

Austin found the stations still charge iron ore and token essence. REV-003 is withdrawn (flags out
of deploy/server.args; never released). Charter 3.0 (shippable bar, check the rendered screens and
Austin's words) and 3.4 (ingots not ore, essence a third of the hours, station tiers 10 h / 30 h of
inputs, kill-dropped ore counted) added. Release 49736316012 (0a60184, REV-002) succeeded.

## 2026-12-16: REV-005, ability effects follow-ups reviewed

Approved with follow-ups (frame-time line, in-combat readability of grenade smoke and pillars,
distinct Weak/Cursed marks). Not released: main carries UI work awaiting Austin's OK.

## 2026-12-16: charter 3.2b, UI to MMO release quality (PROC-014)

Austin's UI direction (fixed button sizes, scalable requirement lists, one hub window for
pass/calendar/missions/shop behind an icon button, professional Settings, every window up to the
right-side HUD) is now charter 3.2b and register PROC-014; passed to the UI thread.

## 2026-12-16: UI review checklist

`docs/UI-REVIEW-CHECKLIST.md`: the reviewer's pass/fail list for UI batches (spacing and type
scales, colour tokens, shared components, fixed button sizes, scalable lists, clear HUD centre,
five control states, tooltips, contrast 4.5:1, not colour alone, professional Settings), with
sources. Linked from charter 3.2b.
## 2026-12-16: UI batch 2, one window frame and fixed-size actions (Austin 07:04-07:11 UTC)

- `ui::window` (shadow, panel frame, 2 px accent strip, title left, divider, drawn close cross),
  `ui::window_at`, `ui::title_note`, `ui::space_prompt`, `ui::TITLE_H`. Moved onto it: bank,
  shop, market, purchase gold, all Hideout stations, pets, prestige, insurance, player trade,
  bug report, admin, missions/pass/calendar/record. Every Space prompt uses `ui::space_prompt`.
- Requirements now a wrapping grid of slot cells (`ui::need_grid`): icon, edge and corner
  tick/cross, owned/required under it, name on hover; 6+ entries add rows, never move buttons.
  Buttons have fixed sizes (`ui::ACTION_W/H` 150x28, `ROW_W/H` 64x24). The station window is
  560 wide; its footer (the station upgrade) grows with the upgrade's requirement rows.
  `ui::requirements` (row list) removed in favour of the grid.
- Design rules from published game UI practice added to docs/ui/UI_DESIGN_SYSTEM.md.
- lw-client tests 34 passed. Not deployed.

## 2026-12-16: REV-006, ability effects done

FX-002 and FX-006 approved as Done (0fc2173). Release held until the UI batch on main passes
charter 3.2b, since Austin judged UI batch 1 not production ready.
## 2026-12-16: UX-019, buffs as icons on the chat's bottom line

Status effects, food and the Elixir of Fortune show as 28 px icon cells at the bottom middle,
level with the chat box's bottom, with the name and detail (helpful/harmful, minutes left) on
hover; Space prompts in the middle move up above the row (`chat::set_buff_row`). Statuses
have no icon art yet (UX-104, asked of the sprite thread): colour + two letters meanwhile.
Headless UI fixtures: `--fixture-status a,b,c` (display only, `Game::fixture_status`, never
sent) and `--mouse X,Y`. Not deployed.

## 2026-12-16: UX-017 Rewards hub and star button; status icons in the buff row

- One "Rewards" window (`missions::Windows`, `hub`/`tab`) with tabs Missions, Battle Pass,
  Calendar, Shop, opened by a 24 px star button under the gold counter (`missions::star_button`,
  dot when a pass reward waits, "Rewards" on hover). Space at the Wayfinder opens it on
  Missions; Claim/Turn in/Swap stay enabled only at the Wayfinder (the server's rule) with a
  one-line note elsewhere. The Shop tab draws the gold packs (`trade::gold_panel`) in the hub;
  `Window::Gold`/`open_gold` removed. Esc menu: Resume, Settings, Record, Switch character,
  Log out, Quit. Headless `--menu pass|calendar|shop` open the matching tab.
- Buff row uses the sprite thread's status icons (`Art::status_icons`, `sprites/ui/status.png`).
- Not deployed.

## 2026-12-16: UX-018 Settings redesign; Esc menu window; word space

- Settings is one window (680x470, `ui::settings_window`): a category rail (General,
  Interface, Camera, Controls, Sound, Accessibility; `ui::CATS`, open one in `SET_CAT`), rows
  with labels in one column and controls in one fixed 200 px column, section headers, a hover
  band with a one-line hint in the footer, Defaults (this category only) under the rail and
  Back on the right. Controls: `switch` (pill + On/Off word), `stepper` (< value >), `slider`,
  `key_cell` (rebind), `key_cap` (fixed key). The old Sound and Controls pages are the Sound
  and Controls categories; every setting keeps its old range, step and save field.
  Headless `--menu general|interface|camera|controls|sound|accessibility`.
- Esc menu uses `ui::window` with the leaving actions (Switch character, Log out, Quit) set
  apart by a rule. The dead "Coming soon" cosmetics page is gone (`Page::Shop` opens the hub).
- UX-007: fonts of text size get one more pixel of word space (`draw::gfx::Font::new`), so
  "36 tiles" no longer reads "36tiles".
- Not deployed.

## 2026-12-16: S62 crafting in bars and essence (REV-004 return; candidates, off)

- Austin 07:04 UTC: "crafting cost still says iron ore instead of ingots ... upgrading tier should
  just cost a shit ton of essence". All in `progression.rs`: `UPGRADE_TOTAL_BARS`/`_ESSENCE`
  (60/40 of §6 hours for the at-level payer, `PAYER_RING`), `ESSENCE_MIN` 20, `BENCH_PCT` 15,
  `STATION_ESSENCE` [1,000, 4,000] + `STATION_BARS` [600 iron, 1,500 gold], `blueprint_cost`,
  `tool_cost`; `EconConfig::tool` added (kernel and client). New `--kill-ore-candidate`
  (`KILL_ORE_PCT` 20) in `world.rs` `roll_loot`.
- Headless `--station scrap@K` picks pack slot K on the Scrap tab (for screenshots).
- Doc, tables, screenshots: [docs/crafting-hours-s62-2026-12-16.md](docs/crafting-hours-s62-2026-12-16.md).

## 2026-12-16: REV-007, crafting in ingots and essence switched on

S62 approved; `--upgrade-candidate --recipe-candidate --scrap-candidate --kill-ore-candidate`
added to deploy/server.args. Ships with the next release, which waits for a passing UI batch.

## 2026-12-16: S63 UPG-006, no crafting loops under the deployed flags

`crates/kernel/tests/econ_loops.rs` checks scrap against the recipe for every design and rarity
under all eight crafting-flag combinations, shop-then-scrap arbitrage, rarity bypass and reroll
limits, plus a craft-and-scrap loop through the world. Fix: `--recipe-candidate` now also makes
scrap follow the recipe (`EconConfig::scrap_back`); the deployed flags (scrap on) are unchanged.
The live findings are listed in [docs/econ-loops-upg006-2026-12-16.md](docs/econ-loops-upg006-2026-12-16.md).
## 2026-12-16: UI batch 3b, Market, Shop, Bank, Prestige, Character mode, Pets; HUD gold

- Market (`trade::exchange`): gold as a title note; offer cards with a dashed empty cell and
  fixed `ROW_W` Buy/Sell; filled cards show state word, icon cell, clipped name, price,
  progress and a Collect dot. Every page has the same footer (rule, `ACTION_W` buttons):
  Collect all, Back, Place offer (with the reason it is off beside it: not enough gold, set a
  quantity/price, enchantments wiped), Collect / Abort offer. Pick has equal-width `toggle`
  tabs and an empty state; Setup and Detail use label/value columns.
- NPC Shop (UX-015) is a store: equal tabs, a 6x3 card grid (icon, price foot, red when
  unaffordable), "All classes" toggle on gear tabs, an item pane on the right (big icon,
  name, kind, price, Buy and Buy 10 as `ACTION_W` buttons, "Not enough gold").
- Bank: equal-width tabs, `ROW_W` Sort, fixed take-out chips, footer "Upgrade bank" button
  with the reason when it is off (was a full-width stretched button).
- Prestige and Character mode: shorter text, fixed `ACTION_W` footer buttons.
- Pets: sentence-case section labels, centred empty state, window sized to its content.
- HUD gold counter is a short label (15K), per Austin's 2026-12-13 rule. Coin stacks in slots
  keep Austin's OSRS stack rule (`item::coin_label`, tested).
- Headless `--clicks x,y@frame;...` clicks canvas points on given frames (UI fixtures).
- Not deployed.


## 2026-12-16: S63 LOOT-003, loot by source

`World::loot_log` (Option, None in play; `LOOT_SRC_*` in world.rs) records every kill's loot
by source for measurement; `kernel/tests/loot_sources.rs` proves it changes nothing and its
ignored test prints a world's loot by source, live and deployed. Finding: realm elites (lair
bosses on the boss profile) were two-thirds of live guide value. Report:
[docs/loot-sources-loot003-2026-12-16.md](docs/loot-sources-loot003-2026-12-16.md).

## 2026-12-16: S63 GATH-003/005, UPG-002/005, CRAFT-006 reports

Gathering audit per resource with herb, essence and kill ore by ring
([docs/gathering-audit-gath003-2026-12-16.md](docs/gathering-audit-gath003-2026-12-16.md)).
Upgrade paths, drops against crafting and recipe margins
([docs/upgrade-paths-upg002-2026-12-16.md](docs/upgrade-paths-upg002-2026-12-16.md)); the
printing tests are the ignored ones in `kernel/tests/econ_loops.rs`. Open for the reviewer:
crafting is the main route to Legendary/Divine (UPG-005).
## 2026-12-16: UI batch 3c, Trade, Report, auto-fire chip

- Player trade window: the status line sits under the offers (was a hint drawn over your
  empty slots); Decline and Accept are `ACTION_W` footer buttons, Accept (primary) right.
  The request card's buttons are one size. "Trade with the other player cancelled" reads
  right when the name is unknown.
- Bug report: `window_at`, footer with the character count and an `ACTION_W` Send.
- HUD: "T  auto-attack on" (a key hint, which Austin rules out) is now an "Auto-fire" status
  chip with the key on hover. Headless `--autofire` starts with it on.
- Not deployed.
- Rewards hub: `--menu shop` opens the Shop tab again (the menu no longer closes the page
  before main.rs turns it into the hub). Calendar cells show two reward lines at most and the
  whole reward on hover; battle pass rewards cut short show whole on hover.

## 2026-12-16: S64 REV-011, no guaranteed Legendary/Divine eggs (candidate, off)

`--egg-guaranteed-top=<rarity>` (`EggConfig::guaranteed_top`, `journey::cap_egg`) caps battle
pass and calendar eggs; protocol 123 appends `EggConfig::client_byte` to `S_WORKSHOP` so the Pets
window lists only the eggs the Pet Sitter sells and the pass shows the capped egg. Tests
`kernel/tests/egg_sources.rs`. Source list (Abyss last boss still guaranteed):
[docs/egg-sources-rev011-2026-12-16.md](docs/egg-sources-rev011-2026-12-16.md).
## 2026-12-16: UI batch 3e, reviewer REV-011 fixes

- Hideout stations (`workshop::window`): one window size (TITLE_H + 330 + footer). Item tabs
  are one block: item, framed enchantment well ("No enchantments yet" when empty), then
  "Requires" and the grid across the width, a one-line note; the action is in the shared
  footer (`footer_action`: reason on the left, fixed `ACTION_W` button right). Enchanting
  shows two pay groups and two footer buttons; Scrap's button is in the footer. The station's
  own upgrade moved off the footer into an "Upgrade" toggle in the title bar
  (`upgrade_view`: Tier N > Tier N+1, Unlocks, Time, Requires, footer "Upgrade to tier N",
  or progress while upgrading). `action_block` removed.
- Battle Pass and Calendar: rewards are icon cells with amount badges and the name on hover
  (`missions::reward_cells`, `reward_icons`). Pass rows have three states with a word each:
  Claimed (tick), Claim (gold edge, button), Locked / Premium (faded icons).
- Market: an empty slot is one "+ New offer" card; a Buy or Sell choice follows
  (`Mode::Kind`); Back from the item list returns to it.
- Item names in title case in rewards and missions (`journey::describe`, `mission_text`).
- Not deployed.

## 2026-12-16: REV-013, UI batch 3 approved; private release

UI batch 3/3e approved for the private server under Austin's delegation (PROC-015); release
dispatched with the approved economy (server.args) and effects work. UI-005 stays Partial.

## 2026-12-16: UI batch 4a, front screens (REV-013)

- Login, world list, character select, new character: sentence-case labels (Username,
  Password, World/Players/Ping), shorter notes, one top-bar button size (`front::NAV_W/H`
  150x34), one primary size (`CTA_W/H` 260x46) with secondary actions (Refresh, Delete) at
  NAV size beside it. Delete confirms on a second click with "Click again to delete" under it.
  The bottom "New character" button is gone (the "+ New character" card does it). New
  character: Permadeath/Softcore and its one-line note sit above "Create and play".
- Battle Pass rewards are 32 px icons, rows 36 px, eight tiers a page.
- Text fonts' word space is at least 5/18 of the line height ("4.4 tiles").
- Not deployed.

## 2026-12-16: S69 MKT-007/008, spread, flipping and shock reports

`tools/market-report/market_report.py` (standard library only) reads market-stats.tsv and
market-events.tsv and prints a spread and flipping table (realistic quantity, capped by depth
and 25% of hourly volume) and a shocks and dips table (own-volatility z, persistent or
temporary, world starts in the last day). Informational. `--test` passes.

## 2026-12-16: S69 MKT-005/006, Market statistics by 5-minute, hourly and daily window

Server-side logs only (no player-facing view): `market_log::Stats` aggregates every completed
trade per thing into 5m/1h/1d windows and writes `market-stats.tsv` (VWAP, median, low/high,
volatility, last buy- and sell-initiated, human/resident/admin units, fill time, then bid, ask,
spread and depth from the book, and a thin/none data mark); `market-events.tsv` gets a start line
(build, protocol, economy flags). `Exchange::depth`, `listed_codes`. Test
`stats_windows_aggregate_trades_and_mark_thin_data`.

## 2026-12-16: S69 MKT-003, Market trade records carry the P121 §29 fields

`exchange::Trade` gains id (run serial), both offers' slots, placing ticks (`Offer::placed`, not
saved: -1 after a restore), completion flags and the taker side. `market-trades.tsv` appends
trade_id, def, net_to_seller, buy/sell order, placed and completed seconds, taker,
buyer/seller kind, world, build, econ (`market_log::LogCtx`); an older-header file is moved aside.
Tests: exchange `trades_carry_their_orders`, market_log line test.

## 2026-12-16: S69 ECON-012, item lifecycle columns in economy.tsv

Six columns appended after `calendar_gold` (`econ::COLUMNS` 24): held_carried, held_bank,
held_escrow (`World::gear_where`), consumed (pack items used up by `UseItem`; eggs not), destroyed
(worn gear in unopened bags that expire or are pushed out, `bag_gear_destroyed`), normalized (gear
listed with rarity or enchantments wiped). The server moves an `economy.tsv` with an older header
aside to `economy.tsv.<unix time>`. Tests `kernel/tests/item_lifecycle.rs`. Logging only.

## 2026-12-16: S69 ECON-005, value per active hour by activity (report)

[docs/profitability-econ005-2026-12-16.md](docs/profitability-econ005-2026-12-16.md), from the new
ignored `econ_progression.rs` `measure_combat_value_per_hour`. Against P121 §17: ordinary combat
is in band only at danger 1-2 (117K/h) and 9-730x over from danger 4 (the plain gear guide
ladder); gathering 0.5-1.2x. Crafting, bossing and net costs still open (Partial).

## 2026-12-16: S69 ECON-010, dungeon clear coin stacks (candidate `--dungeon-coins`, off)

P121 §16 as a disabled candidate: no Gold Pouches from kills; the boss that clears an ordinary
dungeon gives each player a personal coin roll (`progression::DUNGEON_COINS`, 5%/500-5K at D1 to
15%/40K-420K at D20; no luck; mode currency multiplier), minted into the ledger as it lands in the
bag. Owned pouches still open. Tests `kernel/tests/dungeon_coins.rs`. Measured 1.4-5x the stage
gold targets from danger 7 even with 5 min between clears, so it stays off. Doc:
[docs/dungeon-coins-econ010-2026-12-16.md](docs/dungeon-coins-econ010-2026-12-16.md).

## 2026-12-16: S69 ECON-003, drop calculator shows what is deployed

Economy panel now compares old live against deployed: rarity B for kills and bosses (sim
`economy_json` dangers carry `b`/`b_boss`; P121-A kept in brackets), gathering and bars labelled
deployed, and the upgrade table adds essence, the Divine Catalyst wait at the tier's payer ring and
inputs at guide prices (`catalyst_x`, `catalyst_price`, `essence_price`, tier `ring`/`catalysts`).
`build.py --test` 9 passed. ECON-003 Done.

## 2026-12-16: S69 ECON-002, guide prices against acquisition times (report)

[docs/guides-econ002-2026-12-16.md](docs/guides-econ002-2026-12-16.md), from the new ignored
`econ_progression.rs` `measure_guides_against_acquisition`. Plain gear guides are 3-11x the
workbench recipe at material guides from T3 up, and one essence price can't match every tier.
Rarity guides are 1.8-17x the forge route, but the Market lists plain, so they reach only
insurance. Divine cost is mostly the 25M catalyst. No price changed; the anchor is ECON-006.
Register: ECON-002 Done, CRAFT-005 Done (REV-021), summary recounted.

## 2026-12-16: S69 CRAFT-005, Untiered pieces made rare (candidate `--ut-rare`, off; protocol 126)

REV-019: Untiered home rows roll 25x less often, their plan rows 20x, and a blueprint uses up its
plan (the drop-only input; the Divine Catalyst was tried first and gave 0.2-80x, so it stays on the
Divine step only). Drop route 36-127 h fresh (median ~73 h), blueprint/drop 1.02-1.67x. Forge Plans
tab lists the plan first. Tests `kernel/tests/ut_rare.rs`; drop calculator switch. Register:
UPG-005 and LOOT-022 live (release 49767484756, df28be3). Client test
`voice_lines_duck_the_music_and_can_be_cut_off` made deterministic (track read up front, compared
against a twin mixer without the voice). Doc: [docs/ut-rare-rev019-2026-12-16.md](docs/ut-rare-rev019-2026-12-16.md).

## 2026-12-16: S68 ECON-001, one resource flow

[docs/resource-flow-econ001-2026-12-16.md](docs/resource-flow-econ001-2026-12-16.md): every
material, equipment band and gold flow under the deployed flags, from the measured reports; four
imbalances handed to ECON-002/006 (Untiered too common, herb scarce, guides predate rarity B).

## 2026-12-16: S68 CRAFT-004/005, recipe inputs on the Market; blueprints against drops

All 18 deployed recipe inputs trade on the Market (`kernel/tests/crafting_trade.rs`): CRAFT-004
Done. Blueprints vs their home-dungeon drop: 0.6-1.8x, both 1.4-7 h; Untiered home rows give a
piece in hours (raised with the reviewer). More plan-only recipes wait on the content freeze.
Doc: [docs/crafting-craft004-005-2026-12-16.md](docs/crafting-craft004-005-2026-12-16.md).

## 2026-12-16: S68 LOOT-011/014, Untiered exclusives off the general pool (candidate `--ut-exclusive`, off)

The acquisition review's batches A+B+C+E+F (95 items with their own rows or recipes,
`sources::exclusive_candidates`) roll a blank when the general Untiered pool picks them
(`World::general_untiered`, all three pool paths); nothing is redistributed. Event boss Untiered
1 in 400 -> 1 in 713, Abyss 1 in 1,000 -> 1 in 1,782. Tests `kernel/tests/ut_exclusive.rs`; drop
calculator switch. Doc: [docs/ut-exclusive-loot011-2026-12-16.md](docs/ut-exclusive-loot011-2026-12-16.md).

## 2026-12-16: register, candidates live since release 49757691317

Rows whose flags are in deploy/server.args and went out in release runs 49736316012 (REV-002) and
49757691317 (eb7cf3e, REV-007/012) are now Done/live: LOOT-001/004/005/021, PET-002/006/007,
GATH-001/002/009, CRAFT-002/008/009, UPG-001. UPG-005 (--divine-catalyst) and LOOT-022
(--abyss-finale) are switched on and go out with the next release. Summary recounted (239 rows).

## 2026-12-16: S67 GATH-006, fishing value re-evaluated

Realistic T6 fishing is ~1.37M reference value an hour (route-limited; the 3.75M was continuous),
1.2-1.8x mining only with T0 tools and 0.24-0.8x from T1. No change.
Doc: [docs/fishing-value-gath006-2026-12-16.md](docs/fishing-value-gath006-2026-12-16.md).

## 2026-12-16: S67 GATH-004, optimized gathering within 1.5x

Reachable optimized mining is 1.32-1.44x ordinary (gear: Prospector 2, +15%, the only gathering
row; its 3-4 piece bonus can never be worn). `econ_progression::MINERS` optimized now uses what
can be worn; guard test `gathering.rs gathering_gear_cannot_trivialize_the_work`. Fishing 1.93x goes
to GATH-006. Doc: [docs/gathering-gath004-2026-12-16.md](docs/gathering-gath004-2026-12-16.md).

## 2026-12-16: S66 REV-012, the Abyss finale row (candidate `--abyss-finale`, off)

The Abyss's last boss draws each player's three pieces from `progression::FINALE_OWN` /
`FINALE_OTHER` (0.10 Legendary, 0.015 Divine a clear after REV-017; live chained `Q_FINAL_*` 0.69 / 0.16) through
`item::drop_final_boss_with`, on both throne paths. Tests and measurements in
`kernel/tests/abyss_finale.rs` (real collapse and clear: 203 s for five, 156 s for eight; a realm
collapses about every 50 min with 175 residents). Drop calculator: finale switch and an Economy
panel table. Also: the Divine Catalyst icon is now an amber crystal (Icon27, REV-014 follow-up).
Doc: [docs/abyss-finale-rev012-2026-12-16.md](docs/abyss-finale-rev012-2026-12-16.md).

## 2026-12-16: S65 REV-010, the Divine Catalyst (candidate `--divine-catalyst`, off)

New resource `item::RES_CATALYST` (kind 28, id 0x21D, items.json `resource-divine-catalyst`,
icon `res/28` by `tools/import_catalyst_icon.py`); drops at `progression::CATALYST_X` (10) times
rarity B's Divine chance (`catalyst_chance`, `World::roll_loot`); the forge's Divine step takes
one (`EconConfig::forge_catalysts`); craft byte bit 3 tells the client (protocol 124). Tests
`kernel/tests/divine_catalyst.rs`; measurement and screenshot:
[docs/divine-catalyst-rev010-2026-12-16.md](docs/divine-catalyst-rev010-2026-12-16.md).
## 2026-12-16: UI batch 4b (REV-013: UX-005, UX-011, UX-013, UX-014)

- UX-005: one `ui::wrap` and one `ui::clock` ("m:ss" / "h:mm:ss"); the copies in report,
  missions, pets and workshop are gone (admin imports `ui::wrap`).
- UX-011: text boxes take a drag on the scroll bar (`textbox::DRAG`; a press on the bar strip
  starts it and is not passed on as a click). Test `dragging_the_bar_scrolls`.
- UX-013: Market/Shop/Bank spends (shop buy, offer, abort, collect, coins out, bank upgrade)
  are pending until the trade state, gold or pack changes: "Sending..." shows, a second spend
  is held until the first is answered (no double buy on a double click), and no answer in
  `trade::PENDING_SECS` (3 s) says "That did not go through". The protocol has no error reply,
  so the client cannot say why; disabled actions already say why before sending.
- UX-014: rendered login, graveyard, insurance, record, dummies, open chat, item tooltips and
  the admin panel. Graveyard is a `ui::window` (X/Esc, no footer Close, no subtitle). Record
  uses the accent frame, equal `ui::toggle` tabs, empty states and fixed `ROW_W/H` page and
  Wear buttons. Admin gold buttons read +1K/+10K/+100K. Admin shots need a staff account in
  `data/admins.txt` and `--say /admin --admin-tab T`.
- No gameplay, price or drop values changed. Not deployed.

## 2026-12-16: UI batch 5 (REV-015)

- Item tooltips (UX-021): an icon cell, the name in its rarity colour, "Rare Sword, Tier 2"
  under it, then sections split by thin rules (attack, stats/set/effect, enchantments with
  empty slots counted, classes, price, then a comparison with what is worn in that slot:
  damage/power % and stat differences, green better and red worse; "Nothing worn there").
  `ui::Tip` has `icon` and `sub`; a line equal to `ui::TIP_RULE` draws a rule.
- Characters/worlds (UX-022): Delete and Refresh are as tall as Play, in the same font,
  48 px (`front::SIDE_GAP`) away from it.
- Death screen: two short lines. Reconnect card: `ui::window` with a fixed Cancel. World
  event banner: a plate with the boss name, time left and a health bar in the season colour.
- Headless `--fixture dead|fallen|bag|event|reconnect` and `--tip key@rarity` for shots.
- Refused-spend reasons need a server error reply (protocol bump); not done, owned with the
  economy thread if wanted. No gameplay, price or drop values changed. Not deployed.

## 2026-12-16: refusal reasons for bank, shop and Market (protocol 125, REV-016)

- Every early return in `World::trade` now records why (`World::trade_refused[i]` = (reason,
  count); `town::REFUSE_*`, words in `town::refusal_text`). Residents are not recorded. No rule,
  cost or value changed: the same conditions refuse as before.
- `TradeState` ends with `refused: (u8, u8)` (PROTOCOL 125); the server folds the count into the
  trade state's revision so each refusal is sent. Collect-all now sends only slots with offers
  (none: one "Nothing to collect").
- Client: a changed count shows the reason in a toast over every window ("Not enough gold",
  "Your pack is full", "Not sold here", ...); "Sending..." shows there while a spend waits; no
  answer in 3 s says "No answer from the server. Try again."
- Disabled and placeholder text use the new `ui::DIM` (0x617385, at least 3:1 on every panel).
- Headless `--send-trade op:a:b:code:qty:price;...` sends raw trade requests near the end of a
  run (refusal shots). Kernel test `hideout_bank_shop_and_exchange` checks the reasons.
- Economy thread confirmed no clash. Not deployed.

## 2026-12-16: release 49767484756 (df28be3) live

UI batches 4-5, Divine Catalyst and Abyss finale flags live on the private server (publish job
success, server active). `--ut-exclusive` (REV-019) rides the next release.
## 2026-12-16: full-client checklist pass (REV-016)

- Every window checked against docs/UI-REVIEW-CHECKLIST.md, one line per window and check:
  [docs/ui/UI_CHECKLIST_PASS.md](docs/ui/UI_CHECKLIST_PASS.md). Shots at 1024x768 in project
  files previews/ui-overhaul-pass/.
- Fixed during the pass: front-screen title falls back to the body font where it would run under
  the top-bar buttons (1024 wide); create-screen mode note on a dark plate; Missions rewards are
  icon cells (gold edge for ready rows now accent); the Rewards hub frame uses the accent; the
  event banner hides while the hub or the Esc menu is open; buttons and toggles have a pressed
  state; Controls says when a rebind swapped two keys or hit a fixed key.
- Open (listed in the pass): spacing sweep, station identity colours, keyboard focus ring, trade
  request card button size, UX-008.

## 2026-12-16: last checklist partials closed (REV-020 batch)

- Keyboard focus: `ui::focus_begin` (called once a frame in main.rs) lets Tab / Shift+Tab walk
  the open window's enabled buttons and toggles; Enter or Space presses, Esc or a click drops
  it; a 2 px accent ring marks it. Off unless a window is open and no text field, chat, bug
  report or admin field has the keyboard, so Tab/Enter/Space keep their game meaning.
  Headless: `--keys tab@f;shift+tab@f;space@f;enter@f;esc@f`.
- Disabled reasons on hover: `ui::button_why(.., why: Option<&str>)` (None = enabled), drawn
  last by `ui::draw_why`. Used in every station footer, bank, shop, Market, missions, pass,
  pets, prestige, trade, report.
- Tokens: station accents (`ui::FORGE/BENCH/ENCHANT/ALCHEMY/PETS`, `STATION_ACCENTS`),
  `REWARD`, `PREMIUM`; spacing steps `SP_XS/SP_S/SP_M/PAD/SP_L/SP_XL`. Bank, Shop and Market
  moved from a 16 px margin to `PAD` (14) like every other window. Colours unchanged.
- Trade request card: Decline / Trade at `ACTION_W x ACTION_H`. Create screen: long class names
  shrink to the tag font or two lines at 1024 (UX-008 fixed).
- Client test `voice_lines_duck_the_music_and_can_be_cut_off`: main already had the
  economy thread's deterministic version (17258e4, two mixers with the track preloaded); the
  merge kept that one.
- REV-023 approved batch 7; UI-005 and PROC-014 Done for the current client. Follow-up nit fixed:
  class blurbs (shared/src/class.rs) use neutral wording instead of his/her.

## 2026-12-16: S69 PERSIST-013 / REV-028, every server log capped and rotated

- `persist::rotating(path, header, max, keep)` replaces `persist::appender` (removed). Before a
  write would pass `max`, `name` -> `name.1` -> `name.2`, oldest deleted; each fresh file gets
  the header; a file whose first line is not the build's header is rotated at start (this
  replaces the old move-aside to `<name>.<unix time>` for economy.tsv and market-trades.tsv).
- Caps (world data folder): market-stats 32 MB, market-trades 16 MB, market-prices 8 MB,
  items.log 8 MB, economy 4 MB, abuse 4 MB, economy-residents 2 MB (all keep 2), market-events
  1 MB and slow.log 1 MB (keep 1). Table in docs/operations.md "Log files"; at most ~227 MB per
  world. slow.log now goes through the same writer (still 500 lines a run).
- Test: server persist `capped_logs_rotate_and_keep_their_header`. Register PERSIST-013 Done.

## 2026-12-16: S69 MKT-009 Market API design, ECON-013 economy simulation

- docs/market-api-mkt009-2026-12-16.md: read-only public Market API design (P121 §35). Not built,
  nothing exposed. Snapshots are JSON written off the game loop behind a future `--market-api`
  flag (off) and served by nginx. Activation is Austin's (§45).
- tools/econ-sim/econ_sim.py (stdlib): weekly cohort model for ECON-013 (P121 §38); `--test`
  passes. Results are in docs/economy-simulation-econ013-2026-12-16.md, with full tables in
  docs/economy-simulation-econ013-report.md. Everything is MODELED. Readings of the §19 budget,
  compared with live gold:
  - Monthly issues about 7x live gold.
  - Seasonal issues about 3x live gold.
  - About 80% of issued gold ends dormant or with residents.
- Register: MKT-009 and ECON-013 are Done.

## 2026-12-16: S69 ECON-018 research references

- docs/research-references-econ018-2026-12-16.md lists the 13 P121 §43 references. Each is mapped
  to the LotL method and file that uses it, and the alchemy report is recorded as not adopted.
  The pages were not re-fetched (the session network allows package and GitHub hosts only).
- tools/audit-export/build_package.py now copies the S69 economy docs into `reports/`:
  ECON-002/005/010/013/018 and MKT-009.
- docs/market-api-mkt009: the `mapping` endpoint no longer mentions buy limits (there are none,
  P121 §13).
- Register: ECON-018 is Done.

## 2026-12-16: S69 ECON-016 offline economy dashboard (ECON-004 partial)

- tools/econ-dashboard/build.py + template.html write `econ-dashboard.html`, one ~1 MB offline
  file built from the audit package (items.json, loot_tables, crafting, resources, icons). It
  also reads `progression::DUNGEON_COINS` and `pricing::GOLD_TARGETS` from source, and
  econ_sim.DEFAULTS.
- Tabs: items and prices (editable proposed guides kept in localStorage), farming, gathering,
  recipes, dungeon coins, the simulator (a JS port of econ_sim.run, checked against it at one
  year), and export (CSV/JSON with def_id + key, marked live or proposed).
- `--test` runs the page in headless Chromium. build_package.py builds the dashboard into the
  package. Screenshots: project files previews/econ016/.
- Finding visible in the Recipes tab: the item rows for Ditch Weed, Iron Ore and Essence have a
  guide of 800 each. That makes Iron bars (490) and every brew lose money at guide. The bank's
  `STACK_PRICES` are 169/196/420. This is the known docs-vs-code difference in the audit, and the
  prices are Austin's (ECON-006).
- Register: ECON-016 is Done and ECON-004 is Partial (upgrade costs and loot are still only in
  drop-calc).

## 2026-12-16: S69 ECON-011 currency accounting, RES-004 resident balances by origin

- kernel econ.rs adds `FLOWS` (13 mints, 13 burns), `Econ.flow`, and `World::mint_gold` /
  `burn_gold`. Every old `ledger.gold_minted +=` / `gold_burned +=` site now names its flow.
  The exceptions are the restore delta (written to both fields because of a borrow) and
  `admin_gold`.
  - Reward gold takes its flow from `World.reward_flow`, which the calendar, missions and pass
    claim set before calling `give_reward`.
  - Tests that add gold to the ledger by hand must also add it to a flow (asset_paths.rs adds
    `F_ADMIN`).
- `World::currency_line` and server `currency.tsv` (4 MB, keep 2) record the flows plus the
  holdings: human carried, bank, escrow and active (online within 7 days), resident, tester, on
  the ground, supply, and unreconciled.
- `Market::escrow_gold_of(who)` is new.
- watch.rs `ResidentMarket` gains listed_units, sold_human_units, sold_human_gold, loot_gold and
  granted_gold. RESIDENT_COLUMNS is now 32. The header changed, so the rotating log rotates the
  old file at start.
- Tests:
  - New kernel/tests/currency_accounting.rs (2 tests).
  - asset_paths.rs checks after every step that the flows sum to the ledger.
- Register: ECON-011 and RES-004 are Done. Docs: economy-config.md "Currency accounting" and the
  resident columns; operations.md log table.

## 2026-12-16: S69 ECON-015 economic audit rebuilt at the current commit

- build_package.py changes:
  - TEST_SERVER is now df28be3 (protocol 124, run 49767484756, the last successful release;
    later runs failed on SSH, DEPLOY-008).
  - build_info.json `candidates` lists the approved flags (deploy/server.args on main and on the
    test server) and the experimental ones (EconConfig::FLAGS not switched on).
  - The package now includes deployed_server_args.txt, the crafting-graph and upgrade-path
    reports, and `economic_audit_index.md`, which maps the 25 P121 §40 parts to files with their
    status.
- Built with `--tests` from a fresh full regression (574 passed, 0 failed, 73 ignored).
  Validation passes 21/21. The zip is in project files audit/LotL_Economy_Audit_Package-0c114af.zip.
- Register:
  - ECON-015 is Partial. §40 parts 5 (guide prices) and 24 (recommended configuration) wait on
    Austin.
  - ECON-017 evidence updated.

## 2026-12-16: S69 ECON-014 administrative economy report (offline)

- tools/econ-report/econ_report.py is stdlib only and reuses market_report. It reads
  currency.tsv, economy.tsv, economy-residents.tsv, abuse.tsv and market-stats.tsv (rotated
  files too) and covers every P121 §39 measure, with configurable alerts that only print. There
  is no in-game window (REV-033). The logs' counters restart with the server; `grown()` adds up
  the increase within each run.
- kernel econ.rs: `HOLDINGS` grows from 11 to 22 columns, adding the wealth distribution
  (`wealth_stats`: count, p25-p99, max, top 1% and 10% shares, Gini in per-mille) and
  `rare_held`. currency.tsv's header changed, so the old file is rotated at start.
- Tests: `currency_accounting::wealth_distribution_columns`, and the ignored `sample_logs` that
  writes sample logs; `econ_report.py --test`.
- Register: ECON-014 is Done.


## 2026-12-16: S70 DR-01, hatching up off verified, every egg source audited

- Austin's decision 1 (docs/decision-response-2026-12-16.md): egg rarity decides pet rarity.
  The switch `--egg-hatch-up=off` already existed. The new kernel/tests/egg_hatch_off.rs (4 tests)
  checks it under the deployed egg configuration:
  - every egg rarity through the incubator gives a pet of exactly that rarity, with no hatch-up
    counted;
  - a bought Rare egg hatches Rare;
  - pets that hatched up before the switch keep species, rarity, level and abilities, and save
    the same.
- The ignored `per_pet_acquisition` prints species pools and the wait for one specific pet.
- docs/egg-sources-dr01-2026-12-16.md lists every egg and pet route, the five species pools
  (Divine-only: Dire Wolf, White Tiger, Mammoth, Elephant, T-Rex, Armored T-Rex, Armored
  Triceratops, Sphynx Cat) and specific-pet mean/median/p90/p99.
- Not activated: the reviewer swaps `--egg-hatch-up=no-divine` for `off` in deploy/server.args.

## 2026-12-16: S70 DR-03, candidate valuation of every item

- Austin's decision 3: tools/valuation/valuation.py writes a candidate value and one of his
  appraisal bands for each of the 741 items and each rarity a piece can have. That is 2,835 rows.
  A value is the cheapest route to the item, in hours times an hour value at the danger played:
  - drop at the best danger;
  - forge (bench plus upgrade steps plus catalysts);
  - gathering;
  - for Untiered items, home dungeon clears or the event pool.
- Inputs come from kernel/tests/valuation.rs, two ignored tests:
  - `design_shares` gives each item's share of drops by danger (`LOTL_SHARE_N` sets draws);
  - `craft_hours` gives bench and step hours by tier.
- The audit package builds it (build_package step 4b). The dashboard Items tab has new Candidate
  and Band columns.
- Nothing live changes. Findings are in docs/valuation-dr03-2026-12-16.md:
  - D2: material rows 215-217 are priced 800 per unit instead of the stack price;
  - 184 rows are above the Mythical band;
  - 49 Untiered items come only from the event pool;
  - Divine T0-T5 is catalyst-bound.
- The D2 code fix and the uncapped-guide flag ship in the protocol 127 batch, together with
  Market rarity.

## 2026-12-16: gallery defects fixed (Austin's decision response §11, DR-11)

- Workbench > Tools: the "press F by a vein" footer hint is gone (Austin: no on-screen control
  hints); the tool's tooltip still says it.
- Reward icon cells (missions, pass, calendar) fit the picture itself, not the 41 px icon box,
  so the thin Tincture of Warding bottle no longer shrinks to a sliver.
- Battle Pass "< Tiers" / "Tiers >" are `ACTION_W x ACTION_H`.
- Characters screen: Play/Delete sit `SP_L` under the card grid; cards give up height (234 to
  at least 200) on short windows instead of running into them.
- Gold-pack cards show coin-stack pictures that grow with the pack (`item::coins` looks).
- Ground textures (draw/src/ground.rs): slab joints (marble, concrete, floor, rubble) and wall
  mortar are 3 texels wide. At the farthest zoom a pixel spans about 2.3 texels, so 1-texel
  joints were hit on some rows only and showed as stray dark lines (Pocket Dim floor).
- Headless `--fixture needsN` pads every station requirement list to N entries (display only)
  to check wrapping: 6, 10 and 14 stay inside the window at 1024x768 and 2560x1369.

## 2026-12-16: S70 DR-02, coordinated Market rarity migration plan

- docs/market-normalization-review.md §4 is the one migration plan Austin asked for (15:09 UTC).
  It covers:
  - existing listings: never converted or destroyed;
  - server authority: the listing code comes from the escrowed piece;
  - unconditional rarity readers from 127 on;
  - rollback: flag off first, and a binary rollback to 126 refused once rarity offers exist;
  - tests, client confirmation, and one protocol 127 release (with the D2 fix and the
    uncapped-guide flag, both off or with live guides kept).
- No code yet. It waits for stream A to agree, because stream A has priority on persistence and
  protocol.

## 2026-12-16: S70 DR-08, specific-item acquisition times across all sources

- tools/valuation/acquisition.py, run in audit package step 4b and with a `--test`, writes
  `dr08_specific_item_acquisition.csv`. Each row is one design, rarity and profile (fresh D8,
  intermediate D14, endgame D20): 8,118 rows (7,776 after leaving out retired designs, see the DR-02 section) of mean, median, p90 and p99.
- Sources combined: realm kills, dungeon bosses, event bosses and the Abyss add up as drops; the
  forge (bench, steps, catalyst wait) competes with them.
- Also written: `dr08_untiered_pool_candidates.csv`, the 49 pieces only the event pool gives,
  under a smaller pool, a rotation of 10, and the chance multiplier for a 1,000 h median.
- Findings, in docs/acquisition-dr08-2026-12-16.md:
  - the forge makes a specific tiered Legendary 1-12 h and a Divine 7-37 h at endgame
    (median), the same mechanism as UPG-005;
  - the pool-only Untiered pieces have a median of 86K h, and no pool change alone brings them
    into the thousands;
  - Riftbolt Case, Order's End and The Last Barricade come only from holiday events.
- Analysis only.

## 2026-12-16: S70 DR-02, Market rarity behind `--market-rarity` (protocol 127)

- This is Austin's decision 2 as agreed with stream A (docs/market-normalization-review.md §4,
  "Built"). PROTOCOL is now 127.
- Shared code: `town::listing` and `listing_rarity`, `EconConfig::market_rarity`
  (`--market-rarity`, in FLAGS, craft byte bit 5). In the kernel, `World::market_key` keys the
  Offer handler and quotes.
- These paths use `listing` unconditionally: `Exchange::restore`, `pay_out_offer`,
  `restore_guides`, and collect (which pays the offer's code).
- With the flag on, a sale takes only pieces of the asked listing code, so a forged rarity is
  refused.
- Residents list by rarity only under the flag.
- Server: the market-trades and market-stats rows end in a `rarity` column (the header change
  rotates the old files). tools/market-report labels books "Item (Rare)". econ-report has a note.
- Client, only under the flag:
  - rarity groups in the sell list;
  - five rarity chips on the buy screen;
  - names show the book's rarity;
  - a second-click confirmation, "Enchantments will be removed. Rarity is kept.";
  - headless `--station market@buy=R` opens the buy screen.
- D2: `code_price` prices MATERIAL rows as one unit of their stack (169/196/420, was 800).
  `--uncapped-values` (off) lifts `VALUE_CAP` from default worths through the process-wide
  `town::value_cap()`.
- Tests: kernel/tests/market_rarity.rs (8), kernel/tests/value_cap.rs (1), server
  `a_rare_offer_survives_a_restart_and_a_handover_there_and_back`, the persist audit (rarity
  codes), market_log column checks.
- Stream A owns `server --rollback-check`, and D4 (loot-bag saves) rides the same release.
- Nothing is activated: switching on either flag needs Austin.
- Also in this commit, after REV-037's question: the retired families' designs (Order's End,
  Riftbolt Case, The Last Barricade and the rest) cannot come from any pool, dungeon row or
  blueprint. The new kernel/tests/retired_never_drop.rs checks this. DR-08 finding 3 was a
  misreading and is corrected in its doc. The valuation tool keeps those designs at their
  reference price ("retired"), and the acquisition tool leaves them out.
## 2026-12-16: Stream A batch 1 (D4 loot-bag persistence, STAB-010 timers, PERSIST-008 crash test, STAB-005 recall tests)

Austin's decision response (docs/decision-response-2026-12-16.md, DR-05 and DR-10). No wire
change and no protocol bump. One additive save field (`bags=`) and two optional companion fields
(`wsdone=`, `hatchdone=`). Nothing is switched on: dungeon coins stay off.

- **D4 loot bags are saved with their owner.** kernel `bag_store.rs`. A character's own bags go
  in its save line (`bags=secs:item/id,...;...`) in the same timed snapshot as its pack. The
  snapshot is one tick for every account and goes through the store journal, so after a crash
  each item is either in the bag or in the pack, never both or neither.
  - The world is carved again on every start, so a restored bag waits (`Bag::waiting`, never
    expires) until its owner is next online. It is then put down at their feet with the time it
    had left, and at least 60 s (`RESTORED_MIN_SECS`).
  - Coins in a restored bag are minted through the ledger as a restored purse's are
    (`mint_restored`). Gear keeps its instance ids. An id already in play, or one the disk holds
    twice, goes to the owner's quarantine, as `restore_instances` does.
  - A hand-over (`World::evict`) takes the owner's bags out of the old world (`take_bags`;
    coins burn as `burn_restored`). The save carries them to the new world. Before this a bag
    left behind could be picked up again if the account came back.
  - The offline duplicate scan (`Store::instance_ids`) now reads ids in saved bags too.
  - Permadeath `PUBLIC` bags are not saved. They belong to no account, and Austin's 2026-12-14
    ruling means a permadeath no longer leaves any.
  - **Bug fixed:** `retire_realm` dropped the bags in a closing realm without burning their
    coins or counting their gear as destroyed, so the ledger audit came up short. It now does
    exactly what bag expiry does.
- **STAB-010 timers run on wall-clock time.** Station upgrades and the incubator still keep
  `secs_left` in their own fields, which older builds read. Next to them the save now writes
  `wsdone=`/`hatchdone=<unix completion>/<secs_left>`. On load, `secs_now` gives the wall-clock
  remainder, clamped to `[0, secs_left]`: time while the server is down or the account is
  moving between worlds now counts, and setting the clock back gives no extra time. A
  completion whose paired seconds don't match the timer's own field is ignored (a stale copy an
  older build carried through untouched). Timers in the kernel are still ticks (determinism).
- **PERSIST-008 crash at any tick.** server `a_crash_at_any_tick_restores_a_whole_economy` runs
  two accounts through a Market sell, buy, fill, collect (and a doubled collect), list, cancel,
  a direct trade, a bank deposit, a loot pickup, a station upgrade and a softcore death. After
  every tick it restores that tick's snapshot into a fresh world and checks:
  - the restored money supply equals the live one;
  - the gear count equals the live one, with no id twice and nothing quarantined;
  - the ledger audit passes.
  Graveyard and whisper mail hold no items (memorial lines and text only), so there is nothing
  in them to scan.
- **STAB-005 recall rules.** kernel `tests/recall_rules.rs` covers four cases. A recall into a
  full dungeon or a full realm is refused until there is room. A recall into a closed instance,
  or into a new instance in the same pocket, is refused. A potion used inside an instance does
  nothing. Every refused try leaves position, pack and mark unchanged, so retrying costs nothing.
- Tests: kernel `bag_persistence` (9), `recall_rules` (4); server
  `unopened_loot_bags_survive_a_restart_and_a_failed_handover`,
  `timers_count_wall_clock_time_while_the_server_is_down`,
  `a_crash_at_any_tick_restores_a_whole_economy`. The full workspace passed with the D4 change
  (585 passed, 0 failed, 74 ignored) before the timer and crash tests were added. Those were run
  on their own (server handover_tests 7/7, recall_rules 4/4).
- Rollback: an older build keeps `bags=`, `wsdone=` and `hatchdone=` as unknown fields and
  writes them back unchanged. It doesn't restore the bags, which is exactly the old behaviour.
  Going forward again restores those bags once, with any id clash quarantined. The paired
  seconds stop a stale completion time from being used.

## 2026-12-16: Stream A batch 2 (rollback guard, STAB-012 audit, STAB-006)

- **DR-02 rollback guard.** `server --rollback-check` reads every account file and lists each
  saved Market offer whose code is not `town::plain(code)`. A protocol-126-or-older build would
  misread such an offer as Common. Exit 1 if there are any. It runs before anything listens (so
  does `--scan-items` now), so it is safe beside the live server. docs/operations.md and the
  release workflow's rollback note say to run it before swapping in a rollback copy. Test:
  `rarity_keyed_offers_block_a_binary_rollback`.
- **STAB-012 written audit**:
  [docs/server-authority-audit-stab012.md](docs/server-authority-audit-stab012.md). Every
  client message was traced to its server check, and no client-authority gap was found. Its
  finding 2 is fixed: a permadeath's Graveyard line is now written on the side-disk thread
  (`sidedisk::Job::Bury`), not in the tick.
- **STAB-006**: the crash test now also stops the server in the tick of a softcore death and
  checks what loads: the lost pack stays lost and the worn gear stays.
- Register: STAB-006 and STAB-012 are Done; PERSIST-009 evidence updated.

## 2026-12-16: Stream A batch 3 (STAB-003 hand-over latency)

- Hand-overs between running worlds no longer wait on half-second polls. The holder lists
  `characters/wants` and the asker asks again every tick (`claims::HANDOVER_EVERY` = 1)
  instead of twice a second. All of it is still on the claims thread, with one listing and one
  claim per account in flight, so the tick never waits.
- `Store::want` no longer rewrites and flushes a request that already names this world, so
  asking every tick costs a small read, not a flush.
- Measured by `a_handover_between_running_worlds_takes_a_few_ticks` at 30 Hz: the request is
  seen at tick 3 and the account arrives at tick 5, about 166 ms, in 5 of 5 rounds. Before,
  each side could wait up to 15 ticks.
- Real-socket check (PERSIST-009), with this build on one 4-core container:
  - Ran the server plus 60 bot clients for 45 s with `--drops 120`. 79 connections were cut and
    78 came back (p50 2.09 s). Tick p99 was 1.50 ms and nobody was dropped.
  - Killed the server with `kill -9`, then ran `--scan-items`: 191 ids, none claimed twice. 35
    of 62 accounts had saved loot bags.
  - Restarted the server: 60 bots got back in, 0 refused.
- CLIENT-007 is still blocked: it needs a Windows launch and its startup.log, which the cloud
  container cannot produce.
- PERSIST-008: the crash-at-any-tick test now also covers a station upgrade paid with
  materials, a login-calendar reward and a mode conversion at the Fatekeeper. Each tick's
  snapshot restores to the live money supply and gear count.

## 2026-12-16: Stream A batch 4 (after REV-039)

- **STAB-005 (Done)**: two new tests in `crates/kernel/tests/recall_rules.rs`.
  - `a_cleared_dungeon_can_be_recalled_into_but_pays_nothing_twice` clears a Wolf Den, goes home
    and recalls back while it is still open. The boss stays dead, further killing blows add no
    loot bag and no second clear on the record, coming back does not extend `close_at`, the
    10 s teleport wait still applies, and once it closes (instances are tended once a second)
    the way back is refused and the potion kept.
  - `leaving_and_recalling_back_does_not_reset_or_skip_an_objective` (Quarantine Sector): the
    objective controls still stand after the round trip and the sealed boss takes no killing
    blow.
  - No code change was needed: the rules already held.
- **PERSIST-009**: the crash-at-any-tick test now swaps equipment (picked-up weapon on, the
  same swap twice in one tick, back off, traded armour on) and restores the snapshot after
  each tick. The suite is still not one file, and the real-socket run is still manual.
- **CLIENT-007**: new workflow `.github/workflows/lotl-windows-timing.yml` (dispatch only; no
  VPS, no secrets, publishes nothing). On a GitHub Windows runner it builds the server and
  client at the commit, starts a local 20-resident world, and runs the headless client four
  times: first launch with relog, second launch with relog, first dungeon entry and a long
  session. Each run's startup.log, wall time and peak working set go to the run summary and
  artifact. A runner is a reference, not a player's PC, so the row stays Partial.
- Register: STAB-005 Done; P1 and All summary rows recounted (they had drifted by other
  threads' rows).
- REV-040 approved the DR-11 batch. Follow-ups: gathering-spot and objective labels no longer say
  "[F]" (no key hints); the six gold packs each have their own picture from the game's art
  (pouch, coin pile, open chest, big pile, two prop stack piles); `ui::window` lays an opaque
  `WINDOW_FILL` base under the panel art, so world name tags no longer ghost through windows.

## 2026-12-16: S70 DR-04, seasonal reward model variants (modeled)

- tools/econ-sim/seasonal_dr04.py (`--test`) runs econ-sim over 60, 75 and 90-day seasons:
  - 15M free / 30M member, inclusive;
  - a pass returning 75% of its price in gold;
  - no, low and high purchased gold;
  - completion, retention and adoption variants;
  - 1,000 players, from 90 days to 3 years.
- Output: 540 rows. docs/seasonal-dr04-2026-12-16.md has the tables.
- Findings:
  - the season tracks are 96-100% of new gold without heavy buying;
  - about 14% of total supply circulates after a year, with the rest held by players who left
    and by residents;
  - completion is the biggest lever;
  - 60 days issues 25% more a year than 75.
- Modeled candidate only.

## 2026-12-16: S70 DR-09, progression-path check

- docs/progression-dr09-2026-12-16.md answers Austin's question about the package's 53 h / 213 h
  station figures:
  - the four stations share no purchase, so nothing is counted twice;
  - the Iron Ore that kills drop while farming essence (`--kill-ore-candidate`) covers 1,641 of
    the 2,400 Iron bars, so the totals are 206 h fresh and 80 h endgame (the package said 213 h
    and 87 h);
  - 81% of the hours are essence at rings 5 and 10, which overlaps ordinary play;
  - buying everything costs 5.77M a station, 23.1M for all four, at live guides (33.7M at DR-03
    candidate values). That is 1.3-2.6 seasons of track gold.
- No change is proposed. A calculation from the code's constants; no code changed.

## 2026-12-16: DR-02 Market rarity, client screens (stream C)

- crates/client/src/trade.rs, all behind the world's `market_rarity` flag (off on deploy):
  - offer cards name the rarity and rim the picture in its colour; offer detail has a Rarity row;
  - pick screen rarity chips (buy: which book; sell: All or one rarity);
  - offer screen rarity chips (sell: rarities held only) and a five-row table of guide, last
    sale, cheapest sell, best buy and traded per rarity, from quotes asked one at a time
    (`Trade::sweep_quotes`/`ask_quotes`); the Market window is 32 px taller with the flag on;
  - the second-click warning became a dialog (`confirm_wipe`): count of enchanted pieces held,
    "Listing removes them for good", "Rarity is kept", Cancel / List anyway; Esc cancels.
- Buy limit shows "none" near `NO_LIMIT` (the server's `buy_room` subtracts from it; reported).
- No protocol change. A trade-history list needs a server message: not built.
- Verified on a local server with `--market-rarity` added for the run only (deploy/server.args
  unchanged): list, abort, collect, buy, collect, rarity books valued apart. Flag off renders
  as before. Shots: project files previews/dr02/. lw-client tests 40 passed.

## 2026-12-16: CD-02 sized from DR-12's measured clear rates; boss-loot recommendation

`ut_sources.py` now sizes each home row from the dungeon's measured clear rate (DR-12 after the
piercing fix, mixed eight) and reports a mixed four beside it. docs/continuation-stream-b
"Update 20:00 UTC" gives the combined recommendation for the boss-gear gap: (b+c), supply-neutral.
Nothing live changes.

## 2026-12-16: Stream B, continuation directive CD-02 to CD-05 (candidates; telemetry ships)

See docs/continuation-stream-b-2026-12-16.md.
- CD-02: `tools/valuation/ut_sources.py`, home dungeon rows for the 49 event-pool-only
  Untiered pieces by Austin's categories. Candidate table only; no world.json change.
- CD-03: `tools/valuation/forge_candidates.py` separates why the forge beats drops and simulates
  three targeted step candidates. F1 is recommended (catalysts on the Legendary and Divine steps,
  chance x3).
- CD-04: `valuation.py` and `acquisition.py` take `--ut-sources`; the audit package's step 4b
  values the registry with the CD-02 rows and writes the acquisition times with them under
  `cd02/`. The dashboard labels per-unit prices "each".
- CD-05 (code): `econ::Counts` gains `coin_rolls`, `coin_stacks`, `coin_gold` and
  `coin_expected`. They are appended to `economy.tsv`, whose header change rotates the old file
  aside. econ-report has a new "Dungeon coin stacks" table. dungeon_coins.rs now checks one roll
  a clear and that the counters match the bags. Log file only: no wire or save change.

## 2026-12-16: Dungeon coins use Table B (DR-05, Austin approved 17:01 UTC)

`progression::DUNGEON_COINS` now holds Table B (2-3% a clear, jackpot stacks); §16's table is
gone. `--dungeon-coins` is unchanged and still off by default; the reviewer switches it on in
the bundled release once protocol 127 verifies. No protocol or save change. Tests:
dungeon_coins (3 passed; `the_table_is_the_directives` now pins Table B) and bag_persistence (9
passed). Gold/h table in docs/dungeon-coins-econ010-2026-12-16.md.

## 2026-12-16: S70 REV-046 follow-ups in protocol 127: no self-trades, buy-limit underflow

- `Exchange::fill` skips resting offers of the same owner, so nobody moves a guide by trading
  with themselves. The owner is `Exchange::owner`: each character is its own owner, and
  `link_owner` joins two characters when `World::move_purse` moves an account's purse between
  them. Characters of one account count as one owner.
- The old exchange unit test that allowed buying your own listing is now
  `own_offers_never_match_and_saves_read_back`.
- `Exchange::buy_room` keeps "no limit" as u32::MAX after a buy. It read u32::MAX minus what was
  bought (4294967293 in the quote). `count_bought` saturates.
- Test: market_rarity.rs `no_self_trades_and_no_limit_stays_no_limit`.
## 2026-12-16: Stream A batch 5 (Austin's 15:52 UTC milestone list)

- **PERSIST-009, equipment swaps** (`game::interruption_tests`, new): with a full 20-piece pack,
  swaps are sent together with a Market listing of the same slot (both orders), a trade offer,
  a bank deposit, a wear-from-bank sent twice, a pickup onto a full pack, a disconnect, and a
  softcore death, each in one tick. After every tick, the save text restores into a fresh world
  with the same gold and the same gear id by id, a balanced ledger and nothing quarantined.
- **Repeated crashes during recovery**: seven restarts in a row from a mid-transaction state,
  at 0 to 31 ticks after loading, then a collect and pickup and four more restarts with the
  client asking again. Everything is paid once, and gold and every gear id are unchanged.
  Commands are never saved, so there is nothing to replay.
- **PERSIST-008, ids**:
  - The owner now sees their ids. `S_INV` ends with the 24 worn and pack ids, and `S_TRADE`
    ends with the bank ids. The tooltip shows a dim "Item no. XXX-XXXX-XXXX" line; the worn
    tooltip was seen rendered.
  - One piece keeps its id through pack, worn, bank, trade, a loot bag, a restart and a
    hand-over (`a_piece_keeps_its_instance_id_through_every_storage_and_trade_path`).
  - Two bugs found and fixed:
    - Taking the last piece out of a bag dropped the bag and its tag, so the piece was minted
      anew. Fixed with `World::empty_bag_gone` and `Instances::loose`.
    - Serials past 4,095 in a second carried into the world-number bits, and a fast restart
      could mint serials again. Fixed: the count rolls into the next second, and
      `Instances::past_saved` skips this world's serials found in the saves, both at start
      (from the duplicate scan, one read) and on each load.
- **STAB-006**: new test for a permadeath in the tick the server stops.
- **Market rarity rollback guard**: `--rollback-check` now also reads unfinished save batches
  (`characters/journal/*.batch`) and guide prices kept for rarity codes (`data/guides.tsv`,
  per world). The release workflow gained a `build_ref` input. A rollback is now that
  workflow run at the older commit; it rebuilds both the client and server, and its new
  "Market rollback guard" step runs the check on the VPS before anything changes whenever the
  older build lacks `town::listing`. See docs/operations.md.
- **Protocol 127 bundle** (the lead's ask; stream B agreed on the source):
  - New `S_MARKET_HISTORY` (0x2A) carries a player's last 20 fills, each with code (with
    rarity under the flag), qty, price, side and unix time.
  - It is sent after each fill and on `ACT_MARKET_HISTORY` (13). It is held in a bounded
    in-memory buffer (`Exchange::recent`/`record_fill`) that moves with the purse; nothing
    reads the market-trades log in the tick.
  - The client stores it in `Game::market_history`. Stream C builds the view and sends
    ACT 13 when the Market opens.
  - PROTOCOL stays 127 (stream B bumped it).
- **CLIENT-007**: `lotl-windows-timing.yml` ran green (run 49838265824). Its artifact and step
  summary are blob links this container cannot fetch, so the workflow now also posts the
  numbers as annotations. Austin sends his own startup.log.
- UX-102 (enemy statuses on the wire) needs no 127 change: protocol 122's snapshot status
  marks already carry them (FX-002, S58). The UI backlog row is stale.

## 2026-12-16: DR-02 Market history view (stream C)

- trade.rs: a History button in the Market slots footer and a `Mode::History` table showing the
  last 20 fills (when, bought or sold, item, rarity, qty, each, total), newest first, from
  `Game::market_history`. `Trade::want_history` makes main send `ACT_MARKET_HISTORY` when the
  Market opens or History is clicked. All of it only with the `market_rarity` flag on.
- Verified on a local server with `--market-rarity` added for the run only: a real fill showed
  up and was still there after logging back in; an account with no trades shows the empty state.
- UX-102 is now partly fixed: statuses are on the wire and drawn. A shot of a mark on a live
  enemy is still needed (see UI_BACKLOG).

## 2026-12-16: CLIENT-007 deferred

- On 17:06 UTC Austin said startup has been smooth since the fixes. Loading screen and main
  menu work goes in the later UI polish pass, together with his and testers' notes. The
  register row is now Deferred.
- The Windows runner numbers (run 49848785710, af45792) are in the row: menu at 3.7-5.2 s,
  log in to the world in 2.7-2.9 s, switching character in 0.23 s, peak memory 1.09 GB.

## 2026-12-16: PERSIST-009 suite, stream A closed

- New `tools/persist-suite.sh` runs the whole persistence and concurrency suite in one
  command (docs/testing-and-tools.md). It covers the server and kernel scenes, then a
  real-socket run: drops, `kill -9`, an id scan, a restart and a second scan. First run passed:
  - tick p99 7.00 ms, then 3.75 ms after the restart;
  - 0 dropped and 0 refused;
  - 0 ids claimed twice in either scan.
- Register: PERSIST-009 Done, PERSIST-014 Done (live with protocol 127), DR-10 Done.
  CLIENT-007 is Deferred to the UI polish pass.

## 2026-12-16: CD-07 Untiered icons corrected, ability sprites checked in play

Austin's Post-Protocol 127 §7 rejected the UT icon set ("distinctness alone is insufficient").
- Every one of the 174 Untiered icons was checked against family, type and slot. 55 were
  re-chosen in `tools/import_ut_icons.py`: all Leather (tunics/jerkins only), all Plate (metal
  breastplates; the beige RPG armour pack is recoloured steel), a Robe that had legs, 7 Rings
  that were amulets/pendants, 2 Rifles that were pistols, the Liar's Facet prism, Vial of Black
  Rot, Sacred Flame (read as a club), Ancient Root (read as a lightning bolt).
- Sheath: no scabbard exists in any pack, so `tools/make_sheath_icons.py` sheathes pack katanas
  (blade recoloured as lacquer, gold collar/band/chape). The Sheath stand-in is gone.
- Checked in the game at 2560x1369 (headless, admin give): all 174 in the pack
  (`previews/cd-07/ut-icons-in-inventory.png`) and full UT sets equipped on Soldier, Knight,
  Ninja, Necromancer (`ut-icons-equipped.png`). Headless `--keys` now takes letters and digits.
- Ability sprites in a real dungeon run (goblin-warren): Soldier grenade in flight, on its
  fuse ring and bursting, Summoner wisps, Witch decoy and smoke, Archer arrows
  (`grenade-in-dungeon.png`, `wisps-in-dungeon.png`, `decoy-in-dungeon.png`). The Sentry
  looks were checked earlier (turret_looks_draw).
- No protocol, save or economy change.

## 2026-12-16 18:40 UTC: Austin's continuation directive saved (reviewer)
Austin's post-protocol 127 continuation directive is saved word for word in
docs/continuation-directive-2026-12-16.md, and register rows CD-01 to CD-08 track it with their
owners. Nothing activated. Live: 5d91bc5 (Market rarity and Table B coins on).
## 2026-12-16: Austin's continuation §7 UI checks (stream C, CD-07)

- The F-key hint removal (eb51fdf) and the gold-pack art (8841e27) are both in the verified
  release 5d91bc5.
- Faint text behind the forge footer: none on the Weapon, Scrap, Smelt or Plans tabs at
  2560x1369. The opaque `WINDOW_FILL` base (REV-040) fixed it.
- UX-102, statuses on a live enemy: still unverified. Headless aids were added for it
  (`--keys` holds the key down, `--admin-do "realm;..."`), but no run caught a marked enemy,
  because each realm is new. It needs a real play session (see UI_BACKLOG).

## 2026-12-16: UX-102 verified on a live enemy (stream C)

- Headless `--shot-on-mark` (main.rs, with `render::ENEMY_MARK_DRAWN`/`ENEMY_MARK_AT`) ends the
  run once an enemy's status mark is drawn in the play area and logs it. A Death Knight casting
  Soul Reap in the realm under the deployed flags caught "Cursed" on an Ashpelt Wolf (shots in
  project files previews/s7/ux102-*). UX-102 is closed.
- REV-056 follow-up: 8 more icons re-chosen (Command Insignia, Ring of Faith, Last Breath are
  now plain finger rings; Falling Star is the pack's throwing star in gold (`TINT` recolours in
  import_ut_icons.py); Shepherd's Bell a flanged mace; Ancient Root a wooden branch wand; Wild
  Hunt Plate a steel breastplate; Disc of Ra a full-size sun shield). Ninja star in flight
  captured with the new `--frame-shots DIR`; sheet `previews/cd-07/rev056-fixes.png`.

## 2026-12-16: enemy status icons (REV-055, stream C)

- render.rs `status_row`: up to three 14 px status icons (buff icon art, red edge for harmful
  ones, then "+N") beside an enemy's health bar, or over its head when no bar shows. The feet
  sigil stays. Headless aids: `--shot-on-marks N`, `--fixture marks+S,S`; the shot is now taken
  on the next frame after the mark. Live shots are in project files previews/s7/ux102-icons-*.

## 2026-12-16: close enemies' nameplates no longer stack (REV-059, stream C)

- render.rs `plate_y`: an enemy name that would cover one already placed this frame moves up
  a line (at most four). Test close_nameplates_do_not_stack. Headless `--fixture nudge` with
  `--shot-on-mark` ends the run when that happens. Live shot: project files
  previews/s7/rev059-nameplates*.png (Bramble Bear over Ashpelt Wolf).

## 2026-12-16: DR-12 gameplay batch (CD-06, "Balance classes and endgame dungeons")

What changed and why (requirement IDs in brackets; reports in docs/):

- **Bug fix, live once released [STAB-013]**: a piercing bullet struck a big enemy again and
  again when many piercing bullets were inside it (each enemy remembered only the last 8
  bullets). Now it remembers the last 24 piercing volleys and which bullets of each struck
  (`Monster::struck`/`strike`, `Volley::volley_key`, `MON_PIERCE_MEMORY` 24). Bard + Archer
  under War Song had dealt 2.5x their real damage to a boss-sized body; four-Archer end dungeons
  17/24 become 10/24. Guard: equipment_fixes.rs `a_party_of_piercing_bows_strikes_a_big_enemy_once_a_bullet`.
- **Druid [CLASS-001]**: every Charm measured live and against a candidate. Live melee forms
  have a 1.6-tile claw (a third of any melee weapon) and lose to the wand; Hawk is best at
  everything. Candidate `druid_forms_c` (dev client Combat tab, **0 = off**): 1 = `wolf-c`,
  `bear-c` (3.3-tile `form-claw`, Wolf the top single-target form, Bear the tank), 2 = also
  `hawk-c` (Hawk 80% to 60%). docs/class-druid-bard-dr12-2026-12-16.md.
- **Bard [CLASS-002]**: Ballad adds 0 party damage at every size; War Song is the support style;
  own damage 784 vs Archer 1,379. Candidate `inspired_dmg` (**0 = off**; proposal 20): Inspired
  also adds that percent to weapon damage (Bard included).
- **Danger 10-20 dungeons [LOOT-013, DUNG-002]**: all 12 measured (four and eight, three
  controllers). Rewards climb with danger, but a dungeon boss pays about a tenth of open-world
  farming at the same danger per hour: options a-c for the economy thread and Austin, nothing
  changed. Convergence still 0/6 for a four without perfect dodging.
  docs/dungeon-progression-dr12-2026-12-16.md.
- **Three builds per class [CLASS-004]**: measured for all 20 classes; flags (Druid, Bard, Mage,
  Samurai and Soldier third builds, dominated set builds) in docs/class-builds-dr12-2026-12-16.md.
- Harness: combat_investigation.rs `dr12_druid`, `dr12_bard`, `dr12_song_pairs`,
  `dr12_buff_worth`, `dr12_dungeons`, `dr12_builds`; `Kit::tune` carries knobs into a world;
  `brain_run_kits` runs a mixed resident party. CSVs in project files `dr12/`.

Protocol 128: the tuning table grows by two knobs (`tune::DRUID_FORMS_C` 75,
`tune::INSPIRED_DMG` 76; class knobs move up by two on the wire), new shot `form-claw` and form
rows `wolf-c`, `bear-c`, `hawk-c` appended (no ids moved). No save format change. Both knobs
default to 0, so a world nobody tunes plays as before except for the pierce fix.

Not done: Convergence route-planning controller (DUNG-002); editor overlay step 1 (EDIT-002,
spans shared + client + server, better as its own batch); Bear form close-range control (needs
a form on-hit status rule); a designed third build per class. Rollback: revert the commit; the
knobs are 0 by default and tuning.cfg ignores unknown keys.

## 2026-12-16: Convergence route-planning controller (DUNG-002, CD-06)

- **What**: a party controller in `crates/kernel/tests/combat_investigation.rs` (`Route`,
  `enc_run_ctl(.., route: true)`, tests `dr12_route` and `dr12_route_probe`) that plays a dungeon
  as an organised group: regroup and heal, pick a lone near enemy, walk to it round walls
  (whole-dungeon distance field), pull from range, fall back along the cleared path, focus the
  weakest engaged enemy, set sealed-boss controls right, fight the boss and its guarded adds.
  `skilled` became `skilled_focus` (focus target + routing round walls); with no focus it is
  unchanged (fast tests pass).
- **Result**: Convergence 26-28 of 30 (brain 2/30); the three other end dungeons 27/27/30
  (brain 26/30/26). Convergence trash is not too hard for an organised party; no trash
  candidate needed; nothing in the game changed. Report: docs/dungeon-progression-dr12-2026-12-16.md §1b.
- **Open**: final Convergence difficulty is Austin's; no human playtest. Test code only: no
  protocol, save or config change.

## 2026-12-16: Live dungeon editor step 1, layout overlays (EDIT-002, "Build the live world and dungeon editor")

What changed and why: Austin's continuation directive §6 asks to continue the approved live
world/dungeon editor work. The approved plan (docs/design-live-editor-and-fx.md Part A) builds
it in three steps; this batch is step 1 only (EDIT-002), the narrowest reading of the row.

- **`crates/shared/src/layout.rs` (new)**: the overlay format and its one implementation.
  `content/layouts/<dungeon-id>.json` holds edits laid in order on every opening's generated
  map: `tile` (ground kind over a rectangle; 14 allowed kinds, wall and lava block), `prop`
  (one decor prop by name, or `"remove": true` over a rectangle; looks only), `spawn` (move
  minion home 0-11). Positions count from `corner`, `entrance`, `boss` or `home-N` of the
  generated map, so edits follow their room across seeds. Rectangles are clipped inside the
  slot's rock ring. `Overlay::apply` then checks the map still works (entrance, boss, homes
  open; boss reachable; `Pocket::path` clear) and otherwise refuses the whole overlay for that
  seed. Limits 4,096 edits, 512 props. `grow` is refused with a message (needs a larger
  instance slot: DUNG-001 stays open).
- **`Terrain::carve_with`** (terrain.rs): carve as before, then lay the overlay; on refusal the
  plain map stays. `Terrain::layout_base` gives a slot's map in local tiles (for the editor
  steps). `Pocket` gains `props` and `bare` (scenery only).
- **Content** (content.rs): `Files.layouts`, `Content.layouts`, `Content::layout(kind)`;
  `load` reads `layouts/*.json` (folder or content.pak), `save` writes them, `link` refuses an
  overlay for a missing dungeon, under the wrong file name, twice, or for an Abyss stage. The
  hash folds in non-empty overlays only, so the shipped pack (none) hashes exactly as before.
  The client already refuses a server with another content hash (`S_WELCOME`), so no protocol
  bump: no wire or save change.
- **Callers (rule 2, small changes in systems owned by Rebuild classes and gear)**:
  `World::open_pocket` and the client's carve on stepping in call `carve_with` with
  `content.layout(kind)`; the client's `Decor::at` draws placed props and skips scattered
  scenery on bare rectangles. kernel re-exports `layout`.

Tests: `layout::tests` (4: empty overlay changes nothing, anchors and round trip, broken maps
refused, bad files refused), `terrain::tests::layout_overlays_apply_whole_or_not_at_all`
(every style x 8 seeds: none/empty identical to generated, a walled entrance refused with the
plain map kept, a dressing overlay applied, nothing outside the slot touched, still walkable),
`content::tests::layout_overlays_read_write_and_hash` (old hash unchanged, save/load, refusals),
kernel `tests/layout_overlay.rs` (an instance opens with its overlay; monsters at moved homes;
an empty overlay opens the identical instance and hash). Full `cargo test --release`: see the
register row for the run. Persistence suite not run: no save or protocol change.

Not done (next steps, already in the register): EDIT-003 offline editing in `lotl-editor`,
EDIT-004 live admin mode (protocol bump, validation, save/revert, audit log). Note for
EDIT-004: the release workflow `rsync --delete`s `content/`, so live-saved layouts must be
exported to the repo before the next release. No dungeon ships an overlay. Rollback: revert
the commit (no data written anywhere).

## 2026-12-16: candidate Bear close-range control (CLASS-001, CD-06)

- A form row may now carry `"inflict"` (status + seconds), applied by the form's own attack
  like an ability's on-hit (`FormDef::inflict`, `read_form`, weapon volley in `world.rs`).
  Only `bear-c` uses it: Daze 1 s. Live forms unchanged; `bear-c` only applies with
  `druid_forms_c` (default 0). No protocol change (content row only; ships with protocol 128).
- Test `forms.rs` `the_candidate_bears_claws_daze_and_the_live_bears_do_not`; measurement
  `dr12_bear_daze` (route controller): mixed party with a Bear takes 9% less damage, deaths
  0.28 to 0.07 a run; four Bears no gain. docs/class-druid-bard-dr12-2026-12-16.md §2.

## 2026-12-16: Live dungeon editor step 2, editing overlays in lotl-editor (EDIT-003)

Reviewer approved step 1 (REV-062) and asked to continue. This batch is step 2 of
docs/design-live-editor-and-fx.md Part A: offline editing, no network code.

- **Editor, new Dungeons tab** (`crates/editor/src/layouts.rs`; `panels.rs` tab 5 `DUNGEONS`,
  `Edit::lt` tools, `dungeon_layout` inspector, `undo_layout`; `main.rs` stage + Ctrl+Z). The
  stage carves the selected dungeon for a preview seed in a small world's instance slot, the
  same `carve_styled` the server uses, lays its overlay with `Overlay::lay` and shows
  `layout::check`'s verdict plus how many of 64 seeds take it. Tools: Ground (brush 1/3/5),
  Place prop (the style's decor first), Clear scenery, Move spawn; right button removes the
  edits covering a tile; edits count from the nearest room or the corner. Save writes
  `content/layouts/<id>.json`. The Abyss stages are listed but greyed (no overlay yet).
- **Shared** (`layout.rs`): `Overlay::lay` (unchecked, for the editor; `apply` = lay + check,
  unchanged behaviour), `Anchor::resolve`/`nearest`, `Edit::at`/`footprint`, one
  implementation for the editor now and the live mode later. Test
  `edits_count_from_the_nearest_room_and_cover_their_tiles`.
- **Content::save**: an empty overlay is written only to empty a file already there (the
  editor never leaves stray empty files).

Verification: headless editor screenshots (map, accepted wall, refused entrance wall, a lava
overlay that only 33 of 64 seeds take), Save wrote the file; a server started on that pack
(hash changed) and the real headless client entered Wolf Den with `--dungeon` and drew the
rubble, concrete and bone props at the entrance. Images and the test overlay: project files
`edit-003/`. Full suite: see the register row. No protocol, save or wire change (persist
suite not needed). No overlay is shipped in `content/`.

Not done: EDIT-004 live admin mode (protocol bump, server validation, live apply, save with
backup, revert, audit log, export to the repo because the release rsync replaces
`content/`). Editor limits: props drawn as markers (sprites in game), no drag-rectangle tool.

## 2026-12-16: Live dungeon editor step 3, live admin mode (EDIT-004, protocol 129)

Reviewer approved step 2 (REV-064). This batch is step 3 of
docs/design-live-editor-and-fx.md Part A: admins edit the dungeon they stand in, live.

- **Protocol 129** (`protocol/src/lib.rs`, `admin.rs`): `S_LAYOUT` 0x2B (slot, seed, dungeon
  id, edit lines in the `Edit::to_line` form); admin ops `AD_LAYOUT_EDIT` 27, `AD_LAYOUT_UNDO`
  28 (last, or the edits on tile `x | y << 8`), `AD_LAYOUT_SAVE` 29, `AD_LAYOUT_REVERT` 30
  (0 drop unsaved, 1 previous save). No save change.
- **Kernel** (`world.rs`): `layouts` (saved live layouts), `slot_layout`/`slot_layout_ver`
  per instance; `open_pocket` lays a saved live layout before the pack's; `relay_layout`
  relays an open ordinary instance whole or not at all (`Terrain::relay` + `layout::check`,
  refused if a living character or monster would stand on a blocked tile), moves the
  minions' homes and bumps the version.
- **Server** (`server/src/layouts.rs`, `game.rs`): the store at `<accounts>/layouts/`
  (outside `content/`, so the release's `rsync --delete` never touches it), saves copied to
  `backup/<id>.<unix secs>.json` first, revert walks back through them. Requests come through
  the existing `C_ADMIN` path: `admins.txt` check, the existing admin.log line per request
  with the server's note. Layout ops answer with a chat note only (no panel rebuild per
  painted tile). Twice a second each player in an instance with a live layout gets
  `S_LAYOUT` once per change.
- **Client**: `layout_edit.rs` (palette: Ground with brush 1/3/5, Prop, Clear, Spawn, Undo,
  Save, Revert, Exit; brush outline and numbered spawns on the map; left paints instead of
  shooting, right removes, Esc leaves). Started from Admin > Server > Edit layout. `S_LAYOUT`
  re-carves the instance at once; entry carving prefers the live layout. Helpers
  `View::world`, `Decor::style_names`, `Game::carved`. Headless `--admin-do "dungeon;..."`.

Verification: kernel `tests/layout_overlay.rs` new
`a_live_layout_relays_an_open_instance_or_changes_nothing` (refused with someone standing
there, refused when broken, applied with the minion moved, relaid empty = generated map, a
saved live layout used at the next opening); server `layouts::tests` (save backups, revert).
Real server + clients on a scratch accounts folder: an admin painted concrete at a dungeon
entrance (accepted), a wall on the entrance (refused: "the entrance is blocked"), saved; the
server restarted and loaded the live layouts; a second, non-admin account entering Wolf Den
drew the saved patch; the admin reverted (no earlier save: shipped map), painted snow, cleared
and undid, saved; admin.log has every request. Screenshots and the log: project files
`edit-004/`. tools/persist-suite.sh PASSED; full `cargo test --release --no-fail-fast` 636 passed, 0 failed, 86 ignored.

Still open (EDIT-001 stays Partial): realm/world editing, `grow` (DUNG-001, needs bigger
instance slots), blocking props, Abyss layouts, a drag-rectangle tool. Live layouts are not
part of the content hash; to ship one in the game, copy `<accounts>/layouts/<id>.json` into
`content/layouts/`. A player entering an edited instance may see the plain map for up to
half a second before `S_LAYOUT` arrives. Rollback: revert the commit; a saved live layout
file is simply ignored by an older server.

## 2026-12-16: Austin's window polish feedback (stream C, UX-105)
- Windows (`ui::window`) draw only the rounded frame: the coloured top strip and the square shade
  behind it are gone.
- Tooltips: a Health Potion stack (`town::stackable(3)`) now shows the potion's own tooltip, not
  "Crafting material". `item::describe` lost how-to wording ("Drag to a quick slot", etc.). The
  "Base price" line is gone from tooltips.
- Shop detail pane shows the selected item's full tooltip (stats, description, price) wrapped
  above the buttons. The item count, footer note and "Not enough gold" line are gone.
- Battle Pass: the status cell is sized to the widest word ("Claimed"), so it stays in its row.
  New shot aid `--fixture pass`.
- Gold packs use one coin-stack icon family; "Test build" line removed.
- Stray explanatory text removed in Market, Pets, Barter, Bench, Report, Settings, Login, Missions,
  minimap and clan hints.
- Lessons in `.claude/skills/lotl-senior-ui-ux/SKILL.md` ("Austin's production rules") and
  `.claude/agents/lotl-ui.md`. Shots: project files previews/ui-austin-1222/.
- No prices, drops, recipes or monetization changed.
- REV-066 follow-ups: `item::describe` leaves out a zero tier bonus (no "Damage +0%" on T0/T1
  gear) and the tooltip no longer repeats the tier; the Battle Pass tab uses the star button's
  orange dot instead of "!"; the Rewards hub's Shop balance has the coin icon (`trade::coin`).
- REV-067: the loot panel (beside the sidebar) hides while any centred window is open
  (`SideState::window_open`, set from main's `window_open`), so it never draws under a window.
  Close the window to take loot; it reappears at once.

## 2026-12-16: Live dungeon editor fixes after Austin's test (EDIT-006)

Austin tested EDIT-004 on the test server: two walls went down, then nothing; he could not
delete walls or change the layout. Causes found (reproduced with a kernel probe over every
open tile of three dungeons and on a real server): walls across the generator's corridor
(`Base::path`, about 1 tile in 10, far more with a 3x3 brush), on a spawn point, or under
anyone standing (wolves crowd the admin) were refused, and the reason only went to chat;
the right button only removed the admin's own edits, never the dungeon's own walls; Undo
removed the last list entry. Changes:

- `layout::check` no longer requires the old corridor clear (nothing in the game walks it:
  monsters and residents use `nav.rs`; only the headless autopilot follows it). Entrance and
  boss open and the boss reachable are still required.
- `Overlay::lay`: a home under a wall steps to the nearest open tile (`nearest_open`).
- `World::relay_layout`: characters and monsters a new wall covers step out to the nearest
  open tile instead of refusing.
- `Overlay::push`: an edit drops earlier edits it wholly covers from the same anchor
  (seed-safe), so dragging over the same tiles keeps one edit.
- Server: Undo is a real history (last 200 layouts per open instance, in memory);
  `AD_LAYOUT_UNDO` tile removal takes `LAYOUT_GROUND`/`LAYOUT_PROPS` filters; every note
  starts with "Layout".
- Client palette: Walls / Props / Ground / Spawn, left adds and right deletes (a built wall's
  edit goes, the dungeon's own rock becomes its commonest floor; a placed prop's edit goes,
  the dungeon's own scenery is cleared), drag works for both buttons, the server's answer
  is shown on the palette. Headless `--rclicks`, `--clicks-from-edit`.

Verification: shared `homes_step_aside_and_repainting_keeps_one_edit`, kernel
`a_live_layout_relays_an_open_instance_or_changes_nothing` (now: the character steps out);
real server, admin clicking with the mouse: 6 walls built in a row, 2 taken out with the
right button, 2 of the dungeon's own rock tiles knocked down, a prop placed and deleted,
Save (6 edits); a new opening showed them all; a wall on the entrance refused with the
reason on the palette. Images and log: project files `edit-004/fix-*`. tools/persist-suite.sh
PASSED (second run; the first had 4 bot logins refused as server busy under machine load);
full suite 637 passed, 0 failed, 86 ignored. Protocol stays 129 (the undo filter bits are new arg values of an
admin op that only this build's clients send).

## 2026-12-16: Stream B decisions built and validated together (SB-01..06, protocol 130)

Austin's 22:19 UTC Stream B decisions ([docs/stream-b-decisions-2026-12-16.md](docs/stream-b-decisions-2026-12-16.md)).
Everything is behind flags that are **off**; results for the reviewer and Austin in
[docs/stream-b-combined-2026-12-16.md](docs/stream-b-combined-2026-12-16.md).

- `EconConfig` gains `ut_homes` (`--ut-homes`), `boss_redistribution` (`--boss-redistribution`)
  and `forge_f1` (`--forge-f1`, needs `--divine-catalyst`; craft bit 64, so the client's forge
  shows 1 / 3 catalysts). `progression::BC_BOSS_PCT`/`BC_OPEN_PCT`/`redistributed` (B+C, sized
  to 1.25x for an organised four counting trash loot), `CATALYST_PPM` (the catalyst's own table,
  today equal to rarity B's Divine columns), `CATALYST_X_F1` = 3, `catalysts_for_f1`.
- `World::roll_loot`: B+C applies to ordinary dungeon bosses (not event bosses, not legendary
  dungeons) and open-world ordinary kills from danger 10; table rows roll `homes_per_1000` under
  `--ut-homes`. Dungeon `loot` rows may carry `homes_per_1000` (content.rs parses and exports it;
  `per_1000` 0 is allowed with it). content/world.json: every Untiered row has it, 49 new rows
  (per_1000 0) for the pieces only the event pool gave, written by `ut_sources.py --write-content`.
- Telemetry: `Counts::coin_by_danger`, `Econ::coin_danger_lines`, server writes
  `coins-by-danger.tsv` every 10 minutes (rotated, 4 MB x 2).
- Tools: `tools/valuation/candidate.py`, `combined.py` (new), `ut_sources.py` (all 174 pieces,
  complete sets, blueprints), `valuation.py`/`acquisition.py --candidate` (and Untiered
  Legendary/Divine via the forge; valuation adjusted for liquidity, substitutes, purchasing
  power), dashboard shows the candidate's hours, audit package step 4b runs them;
  `tools/valuation/measured/dr12_route.csv` (DR-12 route runs, from the balance thread).
- The content report (`report.rs`) and the Untiered source register (`sources.rs`) count only
  rows that roll today (`per_1000` > 0), so the candidate rows don't change them.
- Tests: kernel/tests/stream_b_candidates.rs (7), dungeon_coins.rs (by-danger counters), tool
  self-tests. Full `cargo test --release --workspace --no-fail-fast`: 638 passed; the 5 that
  failed (content report, source register docs, ut_exclusive: all from the candidate rows) were
  fixed as above and re-run green.

Decisions for Austin (D1-D4 in the doc): Untiered forge removes Legendary/Divine scarcity;
solo/open world at D10+ keeps 48%; intermediate catalysts (132 h farmed, ~17 h bought); tier gap
under F1. Rollback: revert the commit; with the flags off nothing changes in play.

## 2026-12-17: P0 close-out, aim assist default, register reconciliation (ED-06 priorities 1, 2, 7, 8)

Austin 2026-12-17 08:43 UTC (ED-06). Thread "Finish P0 work and aim assist default".

- **STAB-011 Done.** `Settings::default().aim_assist` is now `false` (crates/client/src/ui.rs).
  Old `settings.cfg` files always wrote the previous default, so their `aim_assist` line is only
  honoured when the file also has `aim_set=1` (written by every save from now on); old files load
  off once. Still toggled in Settings > General; Defaults resets it to off. Test
  `ui::tests::aim_assist_is_off_by_default_and_a_choice_is_kept`; headless shot with an old file
  in project files `previews/stab-011/`. Limit: a player who had deliberately turned it on must
  turn it on again. No protocol change, client only.
- **BUG-006 Done.** `loot_rng` rerun at e60d811 (protocol 130), `--include-ignored`, 4 passed:
  boss Divine 0.7357% / 0.7354% against 0.7350% (z 0.35 / 0.22); conflict C1 and UD 5 closed.
- **Register reconciled** against REV-001..068 and the release runs: DR-11, CD-01 and CD-07 Done
  (all their parts carry REV approvals); STAB-013 marked live; summary recounted (P0: 67 Done,
  DOC-001 Partial, CLIENT-007 Deferred); header records the **live build 8fccfc9** (run
  49960907514, dispatched 02:37 UTC by the reviewer on Austin's 02:31 UTC card OK (REV-069 correction); it includes the UX-105 UI batch REV-067 had held).
- **Human testing prep:** [docs/human-playtest-readiness.md](docs/human-playtest-readiness.md):
  build and flags under test, what testers exercise per row, what to collect, gaps (no SSH-free
  log pull; do not upload logs as Actions artifacts since the repo is public; rollback drill
  DEPLOY-004 still untried).
- Tests: lw-client 43 passed; `music_fades_in_crossfades_and_falls_silent` failed once while the
  RNG audit loaded the machine and passed alone (timing-sensitive, unrelated).
- Not released: STAB-011 waits for the reviewer and the next private release.

## 2026-12-17: `--bear-daze` switch (CLASS-001)

- **`--bear-daze`** (server.args path, `EconConfig::bear_daze`, in `EconConfig::FLAGS`; off):
  a Druid's Bear Form takes the new `bear-daze` form row (live Bear plus `"inflict"` Daze 1 s)
  instead of `bear`. The Wolf/Bear/Hawk rework (`druid_forms_c`) stays separate and off. Bosses
  never Dazed (`BOSS_IMMUNE`). Test `forms.rs` `bear_daze_switch_dazes_ordinary_enemies_and_never_a_boss`.
  The reviewer switches it on in the private release (Austin 2026-12-17 approved for testing
  after review). Content row appended; no protocol change; the client needs no flag (the row
  draws as the live Bear).

## 2026-12-17: Austin's D1-D4 in the Stream B candidates (ED-01..05, protocol 131)

Austin's answers ([docs/economy-decisions-2026-12-17.md](docs/economy-decisions-2026-12-17.md)).
Flags still off; results in the last section of
[docs/stream-b-combined-2026-12-16.md](docs/stream-b-combined-2026-12-16.md).

- `progression::F1_CATALYSTS` (catalysts by item tier under `--forge-f1`: T0-T7 1/2, T8 1/3,
  T9-T10 2/4, Untiered 3/10), `catalysts_for_f1(tier, to)`; `F1_CATALYST_DANGER_PCT` and
  `EconConfig::catalyst_x_at` (x2 at danger 10-15 under F1; `World::roll_loot` uses it);
  `BC_OPEN_PCT` 65, `BC_BOSS_PCT` resized for 1.25x.
- Tools: candidate.py reads the new tables; acquisition/valuation use catalysts by tier;
  combined.py adds four population mixes (`sb04_supply.csv`) and the Untiered-by-category
  forge check (`sb03_ut_forge_by_category.csv`).
- Tests: stream_b_candidates.rs `f1_takes_catalysts_by_tier`,
  `f1_doubles_the_catalyst_at_danger_10_to_15_only` (8 tests). Full `cargo test --release
  --workspace --no-fail-fast`: 645 passed, 0 failed, 86 ignored.

## 2026-12-17: "Live" slow ticks were old (STAB-001 follow-up)

The reviewer flagged 651-1,087 ms status+friends ticks printed by release run 50019712987
(live ba074d2). They are the four S49 lines from 2026-12-15 (same ticks 1,016,820 and 311,580,
no `(of which friends N)` field that every build since 44f1e41 writes): `slow.log` survives
releases. No new stall. Change: the server writes `started build <commit> at unix <t>` to
slow.log on start and prefixes every slow line with `unix <t>` (crates/server/src/game.rs);
operations.md and server-pause-investigation.md updated. lw-server tests 47 passed; checked a
local start writes the line in every world's slow.log. No protocol change.
## 2026-12-17: Dungeons get room to grow, solid props (DUNG-001, EDIT-007, protocol 132)

Austin's 08:43 UTC priority 3: continue the live editor roadmap (dungeon expansion, blocking
props, Abyss editing, realm editing). This batch is the first two; Abyss and realm editing
follow as their own batches.

- **Room to grow** (`shared/src/dungeon.rs`): a dungeon slot is `POCKET` 64 tiles square
  (was 40). The generator still carves its 40-tile map (`DEN_SIDE`), now `DEN_AT` 12 in from the
  slot corner with rock all round, so every generated dungeon is byte for byte what it was, just
  moved. The live editor grows a dungeon by painting ground into that rock (Walls tool right
  button, or Ground). `Anchor::Corner` counts from the generated map's corner, so every overlay
  saved before (Austin's live ones in `<accounts>/layouts/`) keeps its place. The hideout keeps
  its room at the slot corner; the Abyss keeps its size (`ABYSS_W`, `abyss_h`).
- **Slot count kept** (`dungeon::slot_plan`): first build lost a third of the slots (pitch 88
  on 3 columns: 185 instead of 275 at 200 seats) and small worlds' Abyss rows changed. That is a
  gameplay change: every open slot is a dungeon portal in the world, and a matured 200-seat world
  keeps 263 of 270 open after 10 minutes (measured on main and here). The count and the Abyss
  rows are now still taken on the old 3 x 64 pitch; the strip gets as many 88-tile columns as
  hold them (5 at 150-200 seats; the map is 248 tiles wider, 7,288 at 200 seats; rock between
  slots is not stored). `Terrain::columns` replaces the `COLUMNS` constant in slot lookup.
- **Solid props** (EDIT-007): `Edit::Prop { block }` (JSON `"block": true`, line form
  `prop <sprite> <from> x y block`). `Overlay::lay` lays a solid prop's tile as `WALL` (so
  movement, monster paths and shots stop there) and records the ground in `Laid::solid` /
  `Pocket::solid`; the client draws that ground under the prop. Props tool has a **Solid**
  toggle. Removing the prop opens the tile again.
- Protocol 132 (map geometry and the overlay line form). No save change (no positions are
  saved; `persist::Saved` has none).

Two deterministic pins moved and were re-pinned with evidence, not to hide a change:
`econ_progression::LIVE_HASH` (it hashes absolute positions; the same run hashed without
positions, every character's level, XP, HP, bank, inventory and gear plus monster HP/respawn and
instances, is 0x237442e86b975278 on main 8fccfc9 and here) and the terrain prints
`each_place_keeps_its_own_tiles...`. `dungeon_runs` (Witchmire solo knight) failed with the
first geometry and passes with the slot count kept.

Tests: shared `dungeon_slots_keep_their_generated_maps_in_the_middle`,
`slot_count_and_abyss_rows_are_what_they_were_before_slots_grew`, `blocking_props_stand_like_rock`;
kernel `a_live_layout_grows_into_the_rock_and_solid_props_block`.

Verification: full `cargo test --release --workspace` 648 passed, 0 failed, 86 ignored; again
after merging main c5a08aa (protocol 131 economy batch): 651 passed, 0 failed, 86 ignored.
Real server (accounts copied from yesterday's EDIT-006 run, so Wolf Den's saved 6-edit layout
from protocol 130 was on disk): an admin inside Wolf Den dug a T-shaped room into the rock west
of the old 40-tile edge, joined it to the den, placed a solid and a plain prop by the entrance,
and saved (11 edits, admin.log); a second account opening a new Wolf Den drew the saved walls
in their old place by the entrance, the props, and the new room on the minimap. Images and log:
project files `edit-007/`. tools/persist-suite.sh PASSED on the second run (the first had 4 bot
logins refused "busy (server load)", as on EDIT-006's first run; all budgets passed both times).
Rollback: revert the commit; saved live layouts from either protocol load in both (corner
anchors count from the generated map). Next: Abyss editing, then realm editing (EDIT-001).

## 2026-12-17: Abyss editing (EDIT-008, protocol 133)

Third item of Austin's 08:43 UTC priority 3. The live editor now works inside a running Abyss,
the same tools as a dungeon (Walls, Props with Solid, Ground, Spawn, Undo, Save, Revert).

- `layout::Base` carries its size (`w`, `h`), where `corner` stands (`origin`: `DEN_AT` for a
  dungeon, the slot corner for the Abyss), the Abyss's `gates` and `must_reach` (its stage
  bosses' homes). `Base::den` builds a dungeon's. `nearest_open` takes the map size.
- `Overlay::lay` puts gate tiles back as generated and drops props on them, so a gate can't be
  opened early or walled for good; `check` counts gates open for the way through and needs both
  stage bosses reachable as well as the throne. Edit offsets and sizes reach 255 tiles (`SPAN`),
  `home-N`/`spawn N` any home up to 255 (the Abyss has ~170).
- `Terrain::layout_base` serves the Abyss (gates as generated); `install_laid` any slot size;
  `carve_with`, `relay`, `generated_base` take the Abyss (not the hideout).
- `World::relay_layout` accepts the Abyss (overlay id = its first stage, `abyss-gate`) and
  reopens the gates its stage bosses opened (`gates_open`); people step out using the map as it
  stands. Server: the Abyss refusal is gone. Client: `Game::reopen_gates` after laying an Abyss
  layout (from the realm state), editor bounds from the base.
- Protocol 133 (old clients would not lay an Abyss layout). No save change.

Tests: shared `the_abyss_takes_a_layout_but_keeps_its_gates_and_stage_bosses`; kernel
`the_abyss_takes_a_live_layout_and_keeps_its_open_gates` (real collapse; edit lands; opened gate
stays open, shut gate shut; home 40 moved; the next realm's Abyss laid with the saved layout).
Real server (`LOTL_CLOSE_REALM=100`, admin in the realm when it collapsed): lava strip, a solid
prop and spawn 30 moved inside the Abyss, saved as `abyss-gate.json` (project files `edit-008/`).
Limits: the offline lotl-editor tab lists ordinary dungeons only; one layout serves every
realm's Abyss.
Verification: full workspace suite 653 tests, all passed after two line-format tests were moved
to the new limits (`edits_survive_their_one_line_form`, `bad_files_are_refused` had "spawn 12"
and "home-99" as refusals; the limit is now 255 on purpose; re-ran lw-shared: 115 passed).
tools/persist-suite.sh PASSED on the second run. Its first run refused 4 bot logins "busy
(server load)" for the third time running, so it was checked: 5 interleaved runs of the suite's
60-bot load against main c5a08aa (before protocol 132) and this build. c5a08aa refused 4 in 3 of
5 runs too; tick mean c5a08aa 3.3/5.5/6.5/7.6/7.5 ms, this build 7.0/2.8/7.3/5.0/4.0 ms. The
login load guard (`LOGIN_LOAD_PCT`) trips on this container's load, not on the bigger map.

## 2026-12-17: Realm editing (EDIT-009, protocol 134)

Fourth and last item of Austin's 08:43 UTC priority 3. Realm editing is done per realm place
(the prefabs the generator scatters: gas station, camps, bunkers), as the design doc planned
("per dungeon id (and per realm prefab)"): a realm itself is new on every opening, so a place is
what an edit can stick to.

- Shared: `Terrain::poi_under` keeps the ground under each copy before the place went down
  (`Island::under`, from `place_pois`); `site_of_tile`; `relay_place(def, &PoiDef)` lays a
  place again at every copy in every realm (keep cells get their old ground back) and returns
  the changed tiles. `POI_LEGEND` gains `o p n a l x u` so every palette ground can be written
  in a place's rows (the offline editor's Places brush list grows with it).
  `layout::edit_place` takes `tile <kind|keep> corner x y w h` only, clipped to the place; a
  wall over a camp is refused and a camp's tile is never repainted (rows mark camps, so their
  ground would not survive the file). `place_json`/`read_place` are the file form.
- Kernel: `World::places` (from `content.pois`) builds every island; `set_place` (same id and
  size) relays it, moves anyone or any monster (and its home) off newly shut tiles to the
  nearest open tile in the same realm, bumps `places_ver`. `take_island` relays places after
  installing an island built on the side, in case one changed meanwhile.
- Server: out in a realm the admin layout ops act on the place the admin stands in
  (`place_request`): edit, undo (last), save to `<accounts>/places/<id>.json` with backups,
  revert (0: the save; 1: the save before, then the pack's). `load_places` at start (wrong id
  or size skipped and printed). `S_PLACE` (0x2C) sends every place changed this run to each
  player on arrival and when `places_ver` moves.
- Client: `Game::places` (islands built from them, relaid after an island arrives),
  `place_here`; the editor's place palette (Walls and Ground, brush 1/3/5, Props/Spawn greyed);
  the admin panel's button now works in places and in the Abyss. **EDIT-008 fix**: batch 2 left
  the button greyed out in the Abyss (its check still refused legendary dungeons; my Abyss shot
  used the headless `dungeon;` path, which skips the button). Headless `--admin-do "place;..."`.
- Server `Store::load` no longer skipped a saved Abyss layout at start (it still refused
  legendary dungeons); test added.

Tests: shared `an_edited_place_is_laid_again_at_every_copy`,
`place_edits_paint_inside_the_place_and_keep_camps_open`; kernel
`a_realm_place_changes_at_every_copy_and_in_new_realms`; server
`realm_places_edit_undo_save_load_and_revert` and the Abyss load in
`saves_back_up_and_revert_walks_back`. Real server (seed 77, 20 seats, `LOTL_LANDING` on a
gas station): the admin walled a row and painted lava, saved; restart printed `live realm
places: 1 (gas-station)`; an unsaved wall row reached the admin's screen live; a second
non-admin account drew all of it (project files `edit-009/`).
Limits: walls and ground only (no props or spawns in places); a place keeps its size and camps;
realm terrain outside places (biomes, roads, rivers) is not editable. To ship a live place,
copy its rows into `world.json`. No save change.


## 2026-12-17: Login burst refused as "busy" (STAB-014)

Reviewer report: persist-suite's first real-socket run often refused exactly 4 of 60 bots with
REFUSED_BUSY. Cause: the login gate read the p99 of whole ticks over the last 10 s, but joins
are handled in the tick's input phase, so a burst of logins made its own 110-160 ms ticks and
closed the gate on the rest of the burst (early in a run the window is short, so one such tick
is the p99). Real players reconnecting together after a release could be turned away the same
way. Fix (crates/server/src/game.rs `login_load_pct`): the gate reads the p99 of sim + brains +
frame only; status `loadPct` unchanged. Reproduced 4 refused in 2 of 3 runs before, 0 in 5 of 5
after; persist-suite PASSED; lw-server 49 passed incl. `login_gate`. No protocol change.

## 2026-12-17: 60 endgame builds measured (CLASS-004, CD-06)

- `combat_investigation.rs`: `designed_third` / `designed_kit` (a role per class from its own
  families, styles and shared sets; no new items), `enc_run_full(.., kits)` plays whole kits,
  tests `dr12_builds_route` (60 builds: dummies, bosses alone, four end dungeons incl.
  Convergence with the route controller, as four and with Knight/Priest/Archer; 590 s) and
  `dr12_build_mobility`. Test code and docs only.
- Result: docs/class-builds-dr12-2026-12-16.md, 2026-12-17 section. 54/60 clear 16-20/20 as
  four; all 60 clear 17+/20 in a mixed party. Weak: Druid Wolf builds (candidate off), Bard own
  damage (candidate off), Archer trapper. Next: per-build group-utility measure.

## 2026-12-17: second pass on endgame builds and group value (CLASS-004, REV-076)

- `combat_investigation.rs`: `extra_builds` (13 kits), tests `dr12_builds_more` and
  `dr12_group_utility` (each build added to Knight/Priest/Archer vs the three alone; mates'
  damage taken a minute via new `EncRun.member_taken`). Test code and docs only, no release.
- Result: docs/class-builds-dr12-2026-12-16.md "second pass". Third distinct builds: Rogue
  sprinter, Witch flyer, Knight rallier + warden, Druid serpent poisoner + bear guard (live Daze),
  Bard war drummer, Archer seeker (solo) with trapper kept for groups. Best protectors: Paladin
  aura bearer -39%, Wizard set -32%. CSVs in /mnt/project-files/dr12/.
- Open: Druid Wolf builds wait on druid_forms_c after human Bear Daze feedback; Bard
  inspired_dmg off (Austin).
- REV-077 follow-up: `dr12_group_spread`, plus diagnostics in EncRun (`first3_by_enemy`,
  `member_aggro`, `engaged_ticks`, `ticks`). A 20-run group gap is noise, often ±25 points. Only
  the Paladin aura bearer's -23% holds over 80 runs. The Sorcerer and Soldier rises sit in The
  Last Astronomer fight, not in aggro. Next: trace that fight.
- REV-078 follow-up: the Astronomer spikes were a test-bot stall, not a dungeon defect (trace
  `dr12_astronomer_trace`). The bots stayed in the door while the guarded Shield Anchors stood
  behind the wall. The route controller now walks to harmless adds it cannot shoot (`harmless`,
  `in_line`). Dead Observatory is 20/20 for all; the other dungeons are unchanged. Group value,
  builds_route and builds_more were re-measured (tables stand, CSVs refreshed). No game change.

## 2026-12-17: Props, solid props and camps in realm places; export/import (EDIT-010, protocol 135)

Austin's 14:03 UTC directive §3 ("extend realm place editing to support props, solid props and
spawn editing", with checks and undo/backups/export/import).

- Shared: `PoiDef` gains `props` (`PlaceProp`, solid or not) and `bare` areas; `PoiDef::laid`
  (rock under a solid prop, else its ground) is what the generator and `relay_place` stamp;
  `extra_lines`/`read_extra` are the file and wire form (`world.json` places may carry
  `"extra"`; a pack without hashes as before). `Terrain::place_decor` lists what places add
  to the drawing. `layout::edit_place` gains `prop`, `bare` and `spawn` (moves a camp; dirt
  under it, as `M` reads); a wall brush skips camp tiles. `layout::check_place`: nothing
  open that could be walked to from the place's edge may be shut off, every camp stays on
  reachable open ground, the camp count never changes. Every shipped place passes.
- Kernel: `set_place` refuses another camp count and moves a moved camp's `Camp::pos` and
  its monsters' homes in every open copy; `realm_stock` builds camps from `World::places`.
- Server: saved places are checked against the pack's at load; `backup_path` keeps two saves
  in one second as two revisions; `layouts::export`/`import` behind `server
  --layouts-export DIR` / `--layouts-import DIR` (offline, like `--scan-items`).
- Client: place palette has Props (+Solid; right clears props and the realm's scattered
  scenery off the tile) and Spawn (numbered camps); `Game::place_decor` feeds `Decor::at`
  and the solid-ground patch, which for a realm grid is cached until the grid or the solid
  list changes (`REALM_PATCHED`), not copied every frame.

Tests: shared `place_props_spawns_and_nothing_sealed`; kernel
`realm_place_props_and_camps_change_live`; server `revisions_export_and_import`. Moved to
the new rules (not to hide failures): `place_edits_paint_inside_the_place_and_keep_camps_open`
and `a_realm_place_changes_at_every_copy_and_in_new_realms` expected a wall over a camp to be
refused (now the brush skips the camp's tile and walling a camp in is refused), and
`realm_places_edit_undo_save_load_and_revert` used a prop line as its refusal example.
Real server (seed 77, gas station): solid rock, a tree, a bare strip and camp 0 moved, saved;
a wall that would shut off part of the station refused with "that would shut off ground at
2,7 from the way in"; a second account drew it; restart loaded it; export then import into
an empty accounts folder gave an identical file (project files `edit-010/`).
Limits: camps move but are never added or removed; the check is per place (its edge is the
way in); imports take effect at the next start. Noticed: an admin standing still in the
editor out in a realm can be killed by monsters (headless run did); a human admin moves.



## 2026-12-17: Older dungeons raised to the standard, part 1 (DUNG-007, PB-04, protocol 136)

Austin 14:03 UTC §4: review older dungeons one by one; layout variety, rooms, traversal, enemy
placement, readability, boss arenas, presentation; keep danger progression and completion
times; no automatic HP or damage increases; Convergence unchanged. Part 1 is the five low
older dungeons: Wolf Den (2), Goblin Warren (3), Orc Stronghold (3), Renegade Keep (4), Demon
Pit (5). Table and reasons in world.md "Older dungeons raised to the standard".

- **Content.** Each got two more existing enemy kinds (`minions`), one new miniboss row
  (`elites`; existing rigs scaled and tinted in skins.json, no new art: Gloomfang Packmother,
  Grubhex the Elder, Bloodtusk the Champion, Lieutenant Varro, Brimmaw the Pit Warden; two
  phases, the second calls two of the dungeon's minion and marks its big attacks), an
  objective (new device rows `skull-cairn`, `goblin-stewpot`, `warband-totem`, `arms-rack`,
  `hellfire-idol`, appended) and a 25-clear feat with a title (appended). Enemy, skin, device
  and feat rows are only appended.
- **Old bosses** (also realm lair and region bosses): health and damage unchanged. 3 of 7-8
  attacks per boss now show a mark first (the existing `warn-*` devices); one mechanic each:
  Grizzlemaw calls 2 Ashpelt Wolves at 60%, Gorrak 2 Ironjaw Orcs at 55%, Vex 2 Troopers at
  65%, Azgoroth a stagger meter (12% in 4 s stuns him 2 s, then 12 s rest).
- **Layouts** (`shared/src/dens.rs`): `pit` varies each opening (well place, ledge width, side
  chamber, cracks, arena pools; only Demon Pit uses it, the Abyss uses PIT only for its
  scenery index). New styles `stronghold` (three yard plans, door and pillars move) and
  `bastion` (corridor jog, offices or long armoury per side, three hall barricade plans) for
  Orc Stronghold and Renegade Keep, so `fort` and `keep` (newer dungeons, Convergence) are
  byte for byte unchanged. `every_style_is_sound` (40 seeds) and the terrain walk-through
  tests cover the new styles. PROTOCOL 136 (client and server carve the same maps).
- **Art** (`tools/import_dungeon_props.py --art <2d-art clone>`): 5 objective pictures and 11
  scenery props from 2d-art packs (craftpix swamp objects, cave objects, training arena);
  themes `dungeon-stronghold` and `dungeon-bastion` = the old theme plus banners, racks,
  crates, bench. asset-mapping.md lists the sources.
- **Measured** (`dungeon_runs.rs encounter_benchmarks_every_dungeon`, brain controller, 6
  parties x 10 worlds, new `LOTL_ENC_ONLY` filter; before = 69a2b3e content): clear rate /
  median seconds / deaths per run.

  | Dungeon | Before | After |
  |---|---|---|
  | Wolf Den | 93% / 34.5 / 0.20 | 100% / 36.0 / 0.22 |
  | Goblin Warren | 93% / 49.0 / 1.08 | 95% / 52.0 / 0.78 |
  | Orc Stronghold | 98% / 38.0 / 0.32 | 93% / 45.5 / 0.53 |
  | Renegade Keep | 93% / 58.0 / 0.45 | 97% / 74.0 / 0.23 |
  | Demon Pit | 47% / 67.0 / 3.10 | 58% / 82.0 / 2.57 |

  First cast picks Goblin Quillshot and Renegade Deadeye were swapped after measuring 72% and
  44% (Keep wipes before the boss with 5-9 enemies left). Demon Pit was already harder than
  its peers before (Witchmire, danger 6, 78%) and stays so: telegraphs and the stagger window
  made it easier, not harder; its trash is DUNG-003's subject. Runs:
  /mnt/project-files/dung-007/runs/. Real server + client shots of all five
  (/mnt/project-files/dung-007/*.png): minibosses with their bars, labelled objectives, the
  telegraph cone, the new scenery, and the pit/stronghold/bastion maps for several seeds.
- **Tests changed, with reasons:** encounters.rs `the_content_report_is_current...` used Wolf
  Den as its example of an old dungeon lacking everything; it now asserts what Wolf Den has
  (3 kinds, 1 miniboss, 3 telegraphs) and still lacks (own loot table, forge plan), and uses
  the Abyssal Gate as the not-yet-raised example. docs/content-status.md regenerated.
- **REV-079 follow-up (EDIT-010):** `layout::check_place` refuses moving a realm-place camp to
  within `CAMP_GAP` (4) tiles of another camp (a pack's own closer pair may stay or move apart).
  Test in `place_props_spawns_and_nothing_sealed`.
- **Not done, needs Austin (economy observation period):** these dungeons' own loot tables and
  forge plans, and a portal source for Renegade Keep (key only today). The new minibosses
  are loot-neutral (follow-up below).
- **Known limits:** brain-controller times are faster than human play; no human run. A live
  admin layout saved for Orc Stronghold, Renegade Keep or Demon Pit may not fit every new map
  (laid whole or not at all). One headless run on Renegade Keep stood still at the entrance
  (the client autopilot); a second seed walked and fought normally, and the kernel tests walk
  every new map.
- **Next (part 2):** Overgrown Crypt, Riftbloom Hollow, the Abyss stages.
## 2026-12-17 16:10 UTC (tooltip thread, lotl-ui): UX-024 tooltips wrap at a fixed width

- Austin: the item hover tooltip ran across the whole screen on long text (Final Infection's
  Black Plague 4-piece line). Root cause: every hover box sized itself to its longest line.
- `ui::TIP_TEXT_W` (320 canvas px) and `ui::tip_rows` wrap every tooltip line; a short leading
  label ("4: ") gets a hanging indent. `ui::lines_tip` is the one multi-line hover box (wraps,
  clamps to the window on both axes); `text_tip`, disabled-button reasons, requirement cells,
  the HUD tab/hint tip, buff chips and the Market/Bank `tooltip` all go through it.
  `draw_tip_at` (item cards, also stations, Shop, Market, Bank, loot, map tips) wraps its body
  and never starts off the left edge.
- `shared::set::set_lines` joins a threshold's effects with ". " instead of ", " (it read
  "+5% weapon damage, Every kill..."). Text only; no protocol change.
- Tests: `layout_tests::tooltip_rows_wrap_and_keep_every_word`; lw-client and lw-shared suites
  pass. Shots in project files previews/ui-tooltip-wrap/ at 2560x1369, 1920x1080, 1366x768,
  1024x768 (item cards at both screen sides, Shop hover, pack hover by the sidebar, buff chip).
- Not deployed: UI changes wait for Austin's OK (sent to the reviewer thread).



### Follow-up: DUNG-007 minibosses are loot-neutral (reviewer ruling, 2026-12-17)

The reviewer ruled that the five new minibosses must not add a boss gear roll during the
economy observation period. A new optional enemy key `"boss_loot": false` (`MonsterDef::boss_loot`,
true for every other boss row) makes a boss row roll an ordinary kill's rewards: gear,
materials, eggs (`pets_on_kill`), elixirs and pools all go by `KillLoot.boss`, which now
reads `boss_loot`. Fighting as a boss (immunities, calm, leash, mastery record, the bar) is
unchanged. Only the five DUNG-007 rows set it. Test `encounters::older_dungeon_minibosses_roll_no_boss_loot`
pins that only those five opt out, and that killing every enemy of each of the five dungeons
gives exactly one boss roll (the boss) and only ordinary-kill loot from the miniboss. With the
key removed from one row the test fails. Experience is unchanged: the miniboss's `reward` 520-600%
still gives more XP than the minion it replaced (progression, not loot). Same protocol (136 is
not live yet); the content hash covers the rows.

## 2026-12-17: Older dungeons, part 2 (DUNG-007, PB-04; content only, protocol unchanged)

Overgrown Crypt (danger 9) and Riftbloom Hollow (10) get a loot-neutral miniboss (`ossuary-warden`,
`the-bloomwarden`, appended rows and skins), 3 objective devices each (`grave-shrine`,
`rift-bloom`, appended; art via tools/import_dungeon_props.py, asset-mapping.md) and a 25-clear
feat (Gravewarden, Bloomcutter). Sir Mordrake and the Tomb King telegraph 3 attacks and call two
knights at 60%. Abyss: Vorthak (stagger, 3 marks), Drakhar (2 Infernal Knights at 65%, 3 marks),
Malgrath (stagger, 3 marks). No HP or damage raised; Convergence untouched.
- Measured, 10 worlds, bot parties (/mnt/project-files/dung-007/runs/part2-before, part2-after):
  Crypt 93% to 95%, median 41 to 51 s; Riftbloom 87% to 83%, 41 to 47 s; Abyss (abyss_finale
  measure_abyss_clear) party 5 10/10 both, median ~210 to ~207 s, deaths 2.3 to 1.9; party 8
  10/10 both, ~159 to ~158 s, deaths 1.3 to 1.4. A first Malgrath with Abyssal Shade adds was
  too much (deaths 4.1, one fail) and was swapped for a stagger meter.
- Tests: `older_dungeon_minibosses_roll_no_boss_loot` now covers seven minibosses and seven
  dungeons; `the_content_report_is_current...` asserts what the Abyss stages still lack (objective
  by design, loot, plan, and a feat for the two stages that are not clears) and checks "not
  raised = lacks a telegraph" on a copy of the den with its marks removed (no shipped dungeon
  lacks one any more).
- Not done: own loot tables and forge plans (Austin); objectives in the Abyss (its gates do that
  job; a cast-index objective in a chained instance was not attempted); no human run; no new
  layouts for den/warren (shared with newer dungeons).
- Test helpers changed (reason: the static Overgrown dungeons now hold objective devices from
  the world's start, so "every live device" counts include them): abilities.rs `devices()` and
  equipment.rs `secondary_attacks...` count the character's own devices; devices.rs mine and
  grenade checks accept a freed slot reused by another owner; kernel.rs
  `overgrown_portals_stand...` breaks the Crypt's shrines before striking its boss. Full suite
  once for the batch: 662 passed, 4 failed (these), then the four binaries rerun: all pass.
- Not seen on screen: a headless client could not be sent into an Overgrown dungeon (no key
  route); the device art uses the same `dv-<device>` path seen working in part 1.

## 2026-12-17 18:00 directive §5 (CLASS-004): solo progression and own contribution
- `dr12_individual` (needs `--features investigation`): 73 builds solo through D6-D20 and own
  share of group damage dealt/taken (`EncRun.member_dealt`). See class-builds doc, last section.
  Open: Druid Wolf (druid_forms_c, waits on Bear Daze feedback), Bard own damage (inspired_dmg,
  Austin), solo Convergence > four of one build (party HP scaling) to look at.

## 2026-12-17 18:12 decisions: Bard Inspired switch, Druid candidates, group support (PC-11, PC-12)
- New server.args switches, all off by default: `--inspired-dmg` (Inspired weapons +20%,
  `progression::INSPIRED_DMG_PCT`), `--druid-wolf-c` and `--druid-bear-c` (existing `-c` form
  rows, one form each). They are in `EconConfig::FLAGS` (now 20) and forwarded to child worlds.
  No protocol or save change. Tests: forms.rs `druid_wolf_and_bear_switches_pick_only_their_own_rows`,
  progression `class_candidate_flags_parse_and_are_forwarded`.
- New measurements (all `--features investigation`): `dr12_bard_inspired`, `dr12_druid_diag`,
  `dr12_group_support`, `dr12_party_size`; results in the class-builds doc, last section.
- Open: reviewer to switch on `--inspired-dmg` (and decide the Ballad text). Wolf candidate is
  recommended; the Bear candidate's damage is an identity call. Look at melee-group spacing
  (four Rogues fall off with party size).
## 2026-12-17: Renegade Keep portal source, Part 2 seen in a client, Demon Pit findings (DUNG-007)

Austin 18:00 UTC "Private Beta Continuation Decisions" §3/§6 (this thread also owns §2, §4, §7).
- §3 Renegade Keep: `dropped_by` the five Renegade Wastes kinds at 15/1000 (Quarantine Sector's
  rule); keys kept. New ignored `dungeon_runs::measure_dropped_portals`: 175 residents, 1 world
  hour, Renegade Keep 3 portals, Quarantine Sector 2. content-status regenerated (Renegade Keep
  lacks only its loot table and forge plan now).
- §6 Part 2 objectives seen on a real server and client: project files dung-007/overgrown-crypt.png
  (Mossy Grave Shrines, Ossuary Warden) and riftbloom-hollow.png (Riftblooms, Bloomwarden's
  cone). Getting a headless client into an Overgrown dungeon: LOTL_LANDING on its site works
  for the Crypt (sites print at server start); for Riftbloom the shot used a local build with
  the Overgrown key refusal removed (not committed).
- §6 Demon Pit: investigated, no change; findings and the six experiments in world.md.

- Vanish follow-up (reviewer, 19:05 UTC): the route controller holds its fight through invisibility. New
  server switch `--regen-after-hurt` (off; `progression::REGEN_AFTER_HURT_SECS` 8, new
  `Monster::hurt_at`; FLAGS now 21): ordinary monsters heal only 8 s after last hurt. Test
  forms.rs `regen_after_hurt_waits_before_an_ordinary_monster_heals`; measured in `dr12_vanish`.
  No protocol or save change (Monster is not saved). It needs a register id from the reviewer.

### Music rework (2026-12-19, Austin's music.zip)
- Replaced every track: Loop1-8, Dungeon/Dungeon2-5, EventBoss/EventBoss2 (Boss*, Elites*, Lobby*,
  MainMenuLoop removed). Rules: loop music for menus/Pocket Dim/hideout/realms (repeats one random
  track), dungeon music a random shuffled playlist for the whole visit, event music only within 25
  tiles of the world event's boss. Elite/boss fight music and `Scene::Elite` are gone.
  Code: `audio/mod.rs` Director/Scene/Track.then, `mixer.rs` Deck playlist advance, `mp3.rs`
  `Stream::wraps`, `main.rs::music_scene`. Tests: lw-client 45 pass; playlist advance/loop checked
  with a throwaway 1 s mp3 pair (not committed). Not played on a real Windows build by me.
