# LotL review charter

Created 2026-12-16 by the standing reviewer, at Austin's request ("i cant review everything you
should have an agent who can review things for me", 2026-12-16 06:07 UTC). The reviewer checks
finished work from every thread against this charter, sends failures back, approves what passes
and logs every verdict in [requirements-register.md](requirements-register.md) (section REV).
Austin can audit or reverse any verdict there.

Sources, highest first: amendment [P121-A](DIRECTIVE-AMENDMENT-P121-A.md) > [P121](DIRECTIVE-CONSOLIDATED-P121.md)
> [ARCHITECTURE-SPEC.md](ARCHITECTURE-SPEC.md) > older rulings in [vision-and-rules.md](vision-and-rules.md)
and the register. Where this charter turns Austin's words into numbers, the number is the
reviewer's reading and says so; Austin's later word replaces it.

## 1. What a reviewer may decide alone

- **Approve or reject** finished work against the rules below.
- **Switch on a candidate** (server flag) once its measurements meet every target in section 3
  and its regression run is green: add the flag to `LotL/deploy/server.args` (copied to the VPS by
  the release workflow, read by the server at start) and log the measurements in the REV row.
  Turning it off is deleting the line and releasing.
- **Release to the private VPS** (play.tegridy.games) through the `LotL release` workflow with
  `run_tests=true` and `wipe_saves=false`. The workflow keeps the rollback build and the
  pre-release save backup; check both steps succeeded.

**Austin's delegation (2026-12-16 07:20 UTC):** "you have my authority to control and approve/deny
whatever needs to be while im gone. nothing should need my attention." While he is away the reviewer
also gives the UI OK for batches that pass 3.2b and the UI checklist. The items below that remain
are his standing rules (no wipes, payments, real-money prices), not questions. **Public release**
(Austin 07:22 UTC) is the reviewer's call only once every vital checklist, task and roadmap item is
finished (register PROC-016 gate: no P0-P3 row Open or Partial, full regression and load tests green,
real-client check, rollback drill). No large update ships before current plans are done.

## 2. What goes to Austin (only these, batched in one short message)

1. A choice his goals and rulings do not settle (two readings that change the game differently).
2. Anything touching real money: prices of gold, membership, pass, payments (all held).
3. Any save wipe, inventory or balance reset, or destructive migration (forbidden by default).
4. Any public or Steam release (held).
5. A new number he said he would set himself (economy prices, drop rates) when no target exists.

Everything else is decided in the thread with the work, by this charter.

## 3. Rules every piece of work must pass

### 3.0 The bar is a shippable game, not an improvement (Austin, 2026-12-16 07:04 UTC)
"We are making a real game not a demo." A change passes only if Austin could put it in front of
players as finished. "Better than before" or "meets the measured line" is not enough.
- **Look at what the player sees.** For every change that shows anything (costs, windows, effects,
  text), the reviewer opens the headless client screenshot of every affected window at
  `--size 2560x1369` and reads every number and word on it against Austin's words. A table in a
  doc is not a substitute for the screen.
- **Read Austin's words, not only the numbers.** Check each change against the plain meaning of
  what he said ("costs ingots, not ore", "a ton of essence", "takes dedication") as well as the
  pass lines. If the pass line and his words disagree, his words win and the line is fixed.
- **UI must be production quality**: one consistent design across all windows (docs/UI-DIRECTIVE.md),
  no overflow, no placeholder layout. A single window fixed while the rest look different is not a pass.

### 3.1 Process (all work)
- On `main`, pushed directly (no PRs for Claude's work). Builds; `cargo test --release` green
  for the whole workspace, or the release workflow's test step green on the same commit.
- Dated `HANDOFF.md` section, matching `docs/` file and register rows in the same commit.
  Register rows say Done only with evidence (commit + test, measurement doc, or code reference).
- Follows ARCHITECTURE-SPEC: one implementation per shared system, owner respected, ids never
  renumbered, `PROTOCOL` bumped for wire or shared-rule changes, gold and items only via the ledger,
  kernel deterministic, no third-party crates in the game.
- No new equipment or unrelated features slipped in (A §10). No major architecture redesign.
- Player-facing text: minimal, no lore paragraphs, never "RotMG" or other games' names.
- Saves from the live build still load (no wipe). Old data migrated forward, never dropped.

### 3.2 Art and visual effects
- **No placeholder sprites and no primitive shapes** (plain circles, rings, rectangles, colour
  pulses, "procedural sparks") standing in for an object, effect or status. The only allowed
  geometry is a **telegraph**: reach, blast radius, area or warning. Keep those.
- Art comes from the repo or [Cannabusy/2d-art](https://github.com/Cannabusy/2d-art) first, then
  the project zips; only then ask Austin. The ability icon may serve as the physical object.
- Each effect is chosen or altered **for what works in this game**: fitting theme (modern class
  gets modern-looking objects where art exists), readable in a bullet-hell fight, correct scale,
  position, facing, animation, transparency, lifetime, layer, sync, and cheap to draw (A §8).
  Art stretched over a reach is see-through, the ring shows the reach.
- Evidence: the coverage matrix ([fx-coverage-matrix.md](fx-coverage-matrix.md)) regenerated,
  plus a headless screenshot sheet of the new art in `/mnt/project-files/previews/`.
- Effects work is not Done while any applicable stage is PLACEHOLDER or PROCEDURAL.

### 3.2b User interface (Austin, 2026-12-16 07:04 and 07:09 UTC)
"We cant make a prototype and call it done, we are making an mmo that will be played by thousands
of people on release." UI work passes only as a whole-client design system, not one window at a time.
- Buttons in a row or list share one fixed size. They never stretch with the text or the
  requirements beside them.
- Requirement lists scale cleanly to 5-6+ entries (future UT recipes) without changing button or
  window sizes.
- Battle Pass, Login Calendar, Missions and Shop live in one tabbed hub window, opened by a small
  icon button (e.g. a star). The Esc menu does not carry a button for each.
- The Settings window meets a professional standard: categories, consistent controls, alignment.
- Nothing on the HUD blocks play or dodging. Buffs and statuses are icons only, with the name
  (and time left) on hover, sitting no higher than the chat's bottom line (Austin 07:11 UTC).
- The right-side HUD (inventory, gear, etc.) is the quality reference. Every window must reach it.
- Judged line by line against [UI-REVIEW-CHECKLIST.md](UI-REVIEW-CHECKLIST.md) (design system,
  layout, HUD, interaction, accessibility, Settings), built from published game UI practice.
- Evidence: 2560x1369 screenshots of every window a batch touches. Release only with Austin's OK.

### 3.3 Game rules
- **PvP and the Wilderness are removed** for good. Nothing may bring them back (a future arena
  event would be Austin's call).
- **Modes**: one economy for softcore and permadeath (shared bank, Market, trading, crafting,
  items; no mode-bound gear). Softcore death keeps the 4 equipped items, level/XP, stat potions,
  prestige and mastery, and loses **all** unequipped inventory. Permadeath at any level: gear and
  inventory drop to the world, prestige and stat potions lost, memorial is the Graveyard. Death
  never costs gold.
- Gold: scarce, account-wide, shown as short labels (50K/500K/10M). Comes from rare drops, long
  grinds, pass/calendar, trades on the Market. No gold from ordinary kills; residents get no
  starting/daily/journey gold and never buy (P121 §14). No gold in player trades.
- Pocket Dim, realms and dungeons are separate instances. Abyss stays. Danger scales 1-20.
- Stations are used by walking up and pressing Space; only one window open at a time; UI never
  overlaps.

### 3.4 Economy targets (A §2-§6 and Austin 2026-12-16)
Measured per **active hour** in the kernel, live and candidate side by side, for a fresh and an
endgame character. The reviewer assumes **2-3 active hours a day** to turn "days" into hours.

| Area | Target | Reviewer's pass line |
|---|---|---|
| Legendary gear (all sources incl. bosses, danger 1-10) | Days, for some players weeks, without one | Mean <= 0.1 per active hour, median wait >= 6 h, p90 >= 20 h |
| Divine gear (danger 1-10) | Weeks, some players a month without one | Mean <= 1 per 60 active hours, median >= 40 h, p90 >= 90 h |
| Higher danger, boosts | Rates rise with tier/difficulty/drop boost, never flat | Monotonic by danger; no low boss beats high ordinary farming per hour (LOOT-005 b) |
| Legendary/Divine eggs | "Incredibly rare" | At least as rare as the same rarity of gear at that danger |
| Early value per hour | No 200M of guide value in 5 minutes | D1-10 value/h within the progression targets of A §2; supply, not only prices, changed |
| Ordinary ore | 333-500 an active hour, 2-3 h per 999 | Copper 450-500, Iron 425-475, Silver 400-450, Gold 375-425, Cobalt 350-400, Crimsonite 275-350, Riftstone 200-300 (GATH-002); advanced setup inside the band, optimized <= 1.5x |
| Rarity upgrades | Substantial refined bars, scaled by rarity/tier/difficulty | Common to Divine self-farmed: 2-4 h at T1-T3, rising to 25-50 h at T10 |
| Recipes | Every raw has refining demand, every refined has crafting demand | Crafting graph shows no unused resource or obsolete recipe |
| Scrapping | From the item's own recipe, far less | Returns a small share of that recipe (<= ~10%), never a profit loop with upgrade/list |
| Upgrades | Deterministic, no failure gambling, no paid shortcut | `forge_plan` has no roll; no money path |
| Bosses | **LOOT-005 Candidate B approved** (boss rarity by danger) | Applied through the candidate switch with the tables above |

**Materials and dedication (Austin, 2026-12-16 07:04 UTC):**
- Crafting, station upgrades, rarity upgrades and blueprints take **refined materials (ingots/bars)
  and essence, never raw ore**. Raw ore only feeds smelting. A window that still says "Iron Ore"
  on a recipe fails.
- Every cost is measured in **hours of real income of each input** for the player who will pay
  it (fresh and endgame kill rates, gathering rates, and ore/herb/essence that kills drop), not
  only hours of bars. Essence is its own time cost, not a token: at least a third of an upgrade's
  hours must come from essence.
- **Station tier upgrades take dedication**: reviewer's line, tier 2 at least 10 active hours of
  inputs, tier 3 at least 30, on top of the build timer.
- A raw-resource source that undermines a target (for example ore dropped by kills next to the
  mining band) fails the target until it is accounted for.

Pass lines apply to a character without drop boosts; boosts (luck builds, events) may shorten waits in proportion. Candidates stay off until they pass every line above; once they do, the reviewer may switch them
on for the private server and logs it. Austin tunes final prices and drop rates himself; all
economy numbers stay data-driven.

### 3.5 Never without Austin
No wipes, no payments, no Steam or public release, no real-money price change. **No UI change
deployed without Austin's OK** (docs/UI-DIRECTIVE.md, 2026-12-16): before a release, check
`git diff <live commit>..main -- LotL/crates/client` for UI work and hold the release (or ask him)
if any is unapproved.

## 4. How a review runs

1. Read the thread's last result and the commits it names (`git log`, `git show --stat`).
2. Check each rule above that applies; re-run only what the evidence does not already cover
   (reuse a green test run on the same commit; do not repeat full benchmarks).
3. Verdict per register row: **Approved**, **Approved with follow-ups** (named), or **Returned**
   (named failures). Return failures to the thread with `message_thread`, one list.
4. Log a REV row in the register: date, commit, rows covered, verdict, reasons, follow-ups.
5. If approved and releasable (visual/correctness fix, or a candidate that passed section 3.4),
   dispatch the release workflow and log the run id.

The team that uses this charter is listed in [TEAM.md](TEAM.md).
