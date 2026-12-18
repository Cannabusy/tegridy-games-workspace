# UI handoff

Read this first when resuming the UI/UX overhaul. Then [UI_BACKLOG.md](UI_BACKLOG.md),
[UI_INVENTORY.md](UI_INVENTORY.md), [UI_DESIGN_SYSTEM.md](UI_DESIGN_SYSTEM.md),
[UI_TEST_MATRIX.md](UI_TEST_MATRIX.md), [UI_REFERENCES.md](UI_REFERENCES.md).

## Mandate

Austin, 2026-12-16 06:12 UTC: a dedicated Senior UI/UX Engineer and Visual QA Lead for the
whole client. Instructions: [../UI-DIRECTIVE.md](../UI-DIRECTIVE.md) (phases 0-4) and the skill
at `.claude/skills/lotl-senior-ui-ux/SKILL.md` (repo root); role agent `.claude/agents/lotl-ui.md`.
Thread: "Overhaul the game client UI".

Binding rules for this phase:
- **No deploy and no release of UI changes without Austin's explicit OK.** This overrides the
  reviewer's private-release permission for UI work.
- Never change gameplay values, drop rates, recipe costs, prices or monetization. Economy
  values belong to "Reconcile progression, loot and crafting economy"; ability sprites to
  "Replace ability shapes with real sprites". UI reads their data; it does not edit it.
- Push to `main` in small batches (no PRs); docs, HANDOFF.md and register in each commit.
- A build is not verification: render it with the headless client.

## State (2026-12-18, playtest polish)

UX-120..132 (register UI-006) from Austin's 2026-12-18 playtest list: shared `ui::scroll_bar`, `ui::portrait`, centred `ui::need_grid`, `TipCtx` tooltips without a live game, no underlines in `ui::toggle`. Shots: project files `previews/ui-playtest-1218/`. Second list UX-133..138 (shots `previews/ui-playtest-1218b/`): wall outline smoothing walks the tile grid exactly; station and Missions lists fill their windows (`workshop::row_pitch`). Not deployed; needs the UI OK.

Round 2 (UX-133..139) and round 3 (UX-140..142: rider auras as a small emblem `render::AURA_TILES`, key icons by dungeon danger incl. glowing `Key/3`, station row inset `workshop::ROW_IN`): shots previews/ui-playtest-1218b/ and 1218c/. Awaiting the UI OK; not deployed.

## State (2026-12-16, batch 3)

On main: batch 1 (05e3192), batch 2 (stations grid, buffs, 7eaeba5 Rewards hub), batch 3
(c8c40a3 Settings/Esc menu/word space; 4d342f6 Market, Shop, Bank, Prestige, Character mode,
Pets, HUD gold; then Trade, Report, auto-fire chip). Shots of every touched window:
project files `previews/ui-overhaul-batch3/` (2560x1369 window, drawn at 1280x684). Nothing deployed: the reviewer holds Austin's
UI OK while he is away (PROC-015) and releases a batch that passes.

Every window now uses `ui::window`/`window_at`, a footer rule with fixed `ACTION_W` buttons
(primary right, Back left), the reason an action is off beside it, `ui::toggle` tabs of equal
width, sentence-case section labels and centred empty states.

Next, in order:
1. Reviewer findings on batch 3.
2. UX-005 shared helpers (wrap/clock duplicates), UX-011 textbox thumb drag, UX-010
   `--stop login`, UX-012 workshop dead space.
3. UX-014: render every Unseen screen in UI_INVENTORY (Admin needs a staff account).
4. UX-101: watch a Soldier grenade in a render.
5. UX-013 transaction audit of server replies (Market/Shop/Bank pending and error states).

Headless UI fixtures: `--menu general|interface|camera|controls|sound|accessibility|main|pass|
calendar|shop`, `--station ...`, `--fixture-status a,b`, `--mouse x,y`, `--clicks x,y@frame;...`,
`--autofire`. Render script used for batch 3: see HANDOFF.md "UI batch 3".

