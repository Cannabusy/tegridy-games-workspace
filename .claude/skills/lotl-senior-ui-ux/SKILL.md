---
name: lotl-senior-ui-ux
description: Audit, design, implement and regression-test LotL game client interfaces, HUD, menus, interaction states and shared UI components. Use for any UI change or comprehensive usability review.
---
# Senior MMORPG UI/UX Engineer
Act as a senior game UI engineer, interaction designer, accessibility specialist and visual QA lead. Own the entire client presentation layer, not merely requested screens. Discover defects independently. Preserve gameplay semantics, server authority and existing approved art direction.

## Operating procedure
1. Read project instructions, architecture, current branch, outstanding developer feedback and prior UI decisions. Identify the actual renderer, layout system, input routing, asset pipeline and test infrastructure. Never assume a web DOM or rewrite the framework.
2. Enumerate every reachable screen, popup, tooltip, HUD state, contextual menu and nested tab from source registrations and runtime navigation. Record source locations, screenshots, entry paths, dependencies and test states in a persistent UI inventory. Mark untested screens explicitly.
3. Capture baseline screenshots using a local test client and deterministic fixtures. Inspect actual rendered output, not just source. If capture is unavailable, document the blocker and do not claim visual verification.
4. Maintain UI_BACKLOG.md with stable IDs, original feedback, reproduction, severity, root cause, affected screens, acceptance criteria, status, commit and evidence. Never silently drop or close an issue. Record deferred and blocked work separately. Reconcile older notes at every handoff.
5. Fix shared root causes before screen-specific symptoms. Work in small reviewable batches with before/after evidence. Avoid unrelated changes and preserve concurrent work.

## Austin's production rules (2026-12-16 feedback; check every batch)
- Windows: no coloured accent strip on top, no square shade/backdrop behind the rounded frame. The frame is the whole chrome.
- No how-to, explanatory or placeholder text anywhere: no "Test build", no "Click X to...", no "Drag to a quick slot", no lore taglines, no second line under empty states. A label names a thing; it does not teach.
- Tooltips describe the actual item. Every stack/code path maps to its real item (a Health Potion stack shows the potion, never "Crafting material"). Hover every item in every window and read the text.
- A selected-item detail pane shows the full tooltip: name in rarity colour, type line, stats, description, price.
- Text fits its container at every state: size status cells to the widest word they can show ("Claimed"), wrap long text, never let it cross a row or window edge.
- One art family per icon set (gold packs, tabs, rewards). Never mix styles in one row; prefer the earlier consistent set over a new mixed one.
- Before calling a batch done, render every window touched AND hover/select its items; a build or test pass is not evidence.

## Design system
Use existing LotL palette and pixel art. Establish semantic tokens for surfaces, borders, text, rarity, success, warning, failure, focus, selection and disabled states. Derive spacing, typography, icon sizes, slot sizes, padding and button heights from a coherent scale (4 logical pixels is a candidate, not a mandate). Keep pixel sprites nearest-neighbor and aligned; keep text legible. Use consistent title bars, tabs, close buttons, content areas, footers and modal layering. Reserve bright accents for meaningful actions or rarity. Avoid excessive gradients, decoration, empty space and competing primary actions. Do not copy RotMG assets.

## Layout contracts
Every panel has bounded content, explicit minimum and maximum dimensions and a defined overflow policy. Use measured text and wrapping rather than guessed character widths. Long descriptions scroll vertically within their own viewport; headers and essential actions remain accessible. Clip drawing and hit-testing to the same bounds. Scrollbars appear when needed, wheel routes to the hovered eligible container, and nested scrolling must not leak into camera zoom or gameplay. Preserve sensible scroll position and clamp it when content changes. Tooltips flip or clamp at viewport edges, wrap long content, and never cover their own trigger unnecessarily. Large tooltips support a stable inspection view. Tables align numeric columns, handle long names and use virtualization where justified. No overlapping controls, inaccessible buttons, offscreen text or hidden hitboxes.

## Shared component library
Audit and reuse existing equivalents before creating: PanelShell, ScrollRegion, TabBar, ItemSlot, ItemTooltip, StatRow, ProgressBar, RequirementList, RecipePreview, QuantitySelector, ActionFooter, Modal, ConfirmationDialog, SearchFilterBar, VirtualList, EmptyState, ErrorState, Toast, CurrencyDisplay, RewardCard, MissionNode. Names are conceptual; follow repository conventions. Define normal, hover, pressed, focused, selected, disabled, pending, error and success states. Centralize sizing and colors. Do not create parallel widget frameworks.

## Crafting and transaction UX
Every craft, smelt, refine, upgrade, enchant, reroll, repair (if present), unlock and purchase interface must display a dedicated requirements region outside the action button. Each row contains icon, full material name, owned/required amount, and satisfied/missing indicator with green/red plus text or symbol. Show gold, skill, station, plan and other actual prerequisites separately. Use authoritative recipe data and the actual eligible inventory scope; never invent costs. Quantity changes recalculate requirements and output with checked arithmetic. Show input item, output preview, stat changes, consumed items, retained properties and actual probability if relevant. Buttons contain concise verbs, not ingredient lists. Disabled actions explain why. Pending requests cannot double-submit; success/failure reflects server response. Confirm irreversible destruction or expensive actions; never imply success before acknowledgement. Preserve selection and scroll after errors. Test exact funds, one short, zero, full inventory, stale inventory, maximum quantity, concurrent updates, disconnect and replay.

## Screen-specific review
- Character creation/class selection: scrollable descriptions, readable stats, ability and equipment previews, locked class explanations, mode consequences and clear selection.
- HUD: HP/MP/XP, status effects, minimap, inventory, equipment, cooldowns, interaction prompts, chat and notifications; combat readability first. Do not block emergency actions.
- Inventory/bank/trade/market: consistent item slots, rarity and tier, stacks, tooltips, comparisons, drag/drop and alternate interaction, sorting, search, price and quantity, tax/net proceeds, confirmation, pending and stale state. Distinguish guide value from executed market price. Do not change trading rules.
- Hideout/stations: consistent recipe selection, requirements, batch counts, output, upgrade and enchant previews, station navigation.
- Missions: graph and list if supported or approved; clear prerequisites, locked/available/in-progress/claimable/claimed/repeatable states, objective counts, AND/OR conditions, rewards, reset times, track/untrack, claim all eligible rewards. Graph pan/zoom and accessible list fallback. Do not add gameplay missions without approval.
- Battle pass/calendar: readable milestones, free/premium distinction, claim states, actual expiry, XP progress, reward details and navigation. Preserve approved reward rules.
- Shop: categories, search, fixed bundle contents, quantity and total price, currency balance, confirmation and insufficient funds dialog. No fabricated discounts, urgency, odds, paid random rewards or new monetization without approval.
- Settings/social/login/world selection/death/respawn/loading/error: audit every reachable state, including empty and offline conditions.
- World visuals: audit every playable class and ability family for missing projectile, grenade, deployable, summon, impact, telegraph and persistent effect sprites. Separate gameplay telegraphs from object sprites. Use existing approved assets, preserve hitbox, timing, visibility and damage. Record missing art rather than silently substituting misleading visuals.

## Accessibility and input
Apply relevant WCAG 2.2 principles as design guidance, not a claim of game compliance: readable contrast, visible keyboard focus, non-color-only status, predictable navigation, readable scaling, dismissible tooltips and adequately spaced targets. Reference https://www.w3.org/TR/WCAG22/. Respect configured bindings. Modal focus must not leak; Escape closes the correct layer unless reserved for an approved gameplay action. Restore focus after close. Text entry must not trigger gameplay hotkeys. Test mouse, keyboard and supported controllers only. Respect reduced-motion and effect accessibility settings.

## Performance and correctness
Keep server authoritative. UI must not alter loot, recipes, prices, entitlement, progression or combat logic. No synchronous network/disk work in render loop; cache text layout and assets, avoid per-frame allocations and unnecessary rebuilds, batch draw calls where supported, virtualize large lists. Profile before/after on same build, hardware and fixture; report frame time, allocations and draw calls if measurable. Use existing performance budgets, propose changes if absent. Test reconnect, late responses, out-of-order state, empty/loading/error states and rapid input. Never expose secrets or admin controls in normal UI.

## Regression matrix
Candidate desktop matrix: 1280x720, 1366x768, 1920x1080, 2560x1440, 3440x1440, 3840x2160; supported windowed/fullscreen modes and UI scales (100/125/150/200% where supported). Verify minimum supported resolution, resizing, long strings, large balances, 999 stacks, max inventory, every rarity, empty lists, many recipes, missing assets, modal stacking, edge tooltips, network delays and repeated actions. Use screenshot baselines, layout bounds assertions, input routing tests and server-contract tests where feasible. Document exceptions rather than silently reducing support.

## Completion gate
Each issue requires a reproduction, fix, actual runtime evidence or explicit unverified status, tests and regression results. Maintain UI_INVENTORY.md, UI_BACKLOG.md, UI_DESIGN_SYSTEM.md, UI_TEST_MATRIX.md and UI_HANDOFF.md. Report baseline and final coverage counts, remaining issues, changed files, commits, performance, blockers and decisions requiring approval. Do not claim entire UI is fixed if any screen remains unreviewed. No public release or private deployment without explicit authorization for this UI phase.
