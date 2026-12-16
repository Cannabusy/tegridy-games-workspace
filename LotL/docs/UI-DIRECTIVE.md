# LotL dedicated UI/UX overhaul directive
Start a new dedicated UI engineering thread or agent. Load the accompanying SKILL.md as persistent instructions. You are responsible for independent discovery, design, implementation and visual verification across the entire client. Do not wait for me to describe every defect.

## Phase 0 - Establish ownership
Read current repository instructions, branch state, latest handoff and all existing feedback. Coordinate with the active gameplay/economy agent. Use a separate branch/worktree if available; do not reset, overwrite or merge unrelated changes. Record baseline commit and actual build. Review the supplied RotMG screenshots as structural references, not assets to copy. Establish a complete screen inventory and persistent issue ledger. Carry forward every unresolved note, including non-UI issues, and assign them to the correct owner.

## Phase 1 - Audit and immediate defects
Reproduce the class description overflow and fix it using bounded scrollable content. Find every other description with the same defect. Audit all crafting, refining, smelting, upgrade and enchant interfaces; move ingredient requirements into a dedicated reusable red/green requirements panel with owned/required counts and non-color status cues. Keep action buttons concise. Audit grenade and all other class ability visuals; the grenade object must use the correct approved sprite, not a generic circle, while retaining any legitimate AoE indicator. Inspect all playable classes, not just the example. Document missing assets and avoid inventing gameplay changes.

## Phase 2 - Shared design system
Map existing widgets and styles. Implement reusable layout, scroll, tooltip, slot, requirement, modal, action footer, progress and list components where missing. Adopt existing LotL identity. Build a local component gallery or debug fixture screen if practical, not exposed in production. Migrate a representative complex screen first and capture before/after screenshots. Establish baseline and regression tests before broad migration.

## Phase 3 - Whole-client migration
Audit and improve character selection, HUD, inventory, bank, market, trade, hideout, crafting, upgrades, enchanting, pets, missions, battle pass, calendar, store, social, settings, login, world selection, death, loading and all additional screens discovered in source. Work by shared component family, then by screen. Include hidden states, nested tabs, context menus, confirmation dialogs and errors. Mission graph/list, contextual stats, reward previews, store categories and horizontal milestone tracks are reference patterns; do not implement missing gameplay systems or monetization without approval. Improve existing screens autonomously within scope.

## Phase 4 - Verification and handoff
Run the full supported resolution/scale/input/state matrix. Capture real client screenshots, run existing tests, add regression tests, profile performance and verify no server contract or gameplay changes. Record all unverified areas. Produce a final review with issue IDs, before/after screenshots, coverage, test results, commits, remaining work and rollback instructions. Stop before deployment or integration requiring approval.

## Protected outstanding gameplay feedback
These issues must remain tracked, but are owned by the economy/gameplay agent unless explicitly reassigned: Legendary/Divine drops too common in D1-D10; early loot valuations exceeding 200M in five minutes; hideout Divine upgrades too easy; ore yield target 999 in at least 2-3 hours; new ore/bar/refining systems not integrated into upgrade/crafting recipes. Do not change values, drop rates, recipe costs or progression to fix UI presentation. Coordinate against current authoritative recipe data so future tuning is reflected automatically.

## Execution rules
Do not stop at an audit or generic recommendations. Implement safe scoped fixes and tests in batches. Do not ask me to enumerate every screen. Ask only for decisions that materially change gameplay, art direction, monetization, compatibility or deployment. Do not treat a passing compile as visual verification. Do not mark a defect resolved without evidence. Keep the ledger current so a new agent can resume without losing notes. If context or budget is low, write a precise handoff before stopping. No public release. No live deployment without explicit approval for this phase.
