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

## State (2026-12-16, batch 1)

Baseline `main` 2aca1b8. Done: Phase 0 docs; UX-001 (class panel), UX-002 mostly (shared
requirements component on the Hideout stations), UX-003 (toggle), UX-004 (scrap confirm).

Next, in order:
1. UX-002 remainder: Cook and Smelt rows, then Shop/Market buy.
2. UX-006 window shell + UX-011 scroll region; migrate the Market first (before/after shots).
3. UX-005 shared helpers.
4. UX-014: render every Unseen screen in the inventory and log defects.
5. UX-101: watch a Soldier throw a grenade in a render and confirm the sprite (FX thread owns art).

UX-009 settled: Austin removed the Purchase Gold badges (06:37 UTC).
