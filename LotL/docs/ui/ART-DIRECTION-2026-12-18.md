# UI art direction and full visual audit (Austin, 2026-12-18 21:05 UTC)

Register: UI-007. Owner: UI thread (lotl-ui). Status tracked in UI_HANDOFF.md and UI_BACKLOG.md.
This file records Austin's directive section by section, close to his words. The full text is
in the project thread "Polish client UI from playtest notes".

## Intent

Move from functional UI and defect fixing to professional, commercial-quality game interface
design. The interface is better than it was but still "bland, flat and somewhat prototypical".
**Functional correctness is not visual quality: judge what the player actually sees.**
Improve shared design primitives; do not replace the renderer or add a framework.

## Reference games (study their design decisions; never copy art or exact interfaces)

| Game | Study |
|---|---|
| Diablo IV | equipment presentation, surface depth, typography, item tooltips, restrained decoration |
| Old School RuneScape | Market flow, compact information density, predictable inventory |
| Last Epoch | crafting presentation, upgrade previews, material requirements, equipment comparison |
| Realm of the Mad God (internal reference only, never in player text) | bullet-hell readability, compact HUD, pixel equipment, fast inventory |
| Hades | reward presentation, hierarchy, strong identity, satisfying selection feedback |
| Destiny 2 | spatial balance, consistent components, rarity presentation, polished transitions |

Effort guide: initial audit high; design system high; window fixes medium; interaction and
animation polish medium; independent visual review high; regression fixes medium.

## Sections (Austin's numbering)

1. **Principles**: hierarchy, optical and mathematical alignment, symmetry and intentional
   asymmetry, grid, spatial rhythm, consistent spacing, Gestalt (proximity, similarity,
   continuity, common region), figure-ground, typography, colour, contrast, information
   architecture, progressive disclosure, affordance, low cognitive load, Fitts, Hick,
   accessibility, responsive layout, consistency, motion, feedback, error prevention. Apply to
   the rendered result, not as a checklist.
2. **Identity**: dark, modern, atmospheric; clean and readable; premium not generic; compact
   not cramped; fits the pixel art; subtle depth and texture; restrained decoration; strong
   equipment and rarity presentation; satisfying progression and rewards. Avoid dev-tool or
   ImGui looks, web dashboards, rounded mobile cards, heavy gradients, neon outlines, needless
   borders, heavy transparency, purposeless empty space, oversized controls, mixed icon styles,
   noise, decoration that hurts gameplay readability. Clear hierarchy: background surfaces <
   ordinary info < interactive controls < important info < exceptional rewards.
3. **Design system**: formal tokens for spacing (4 px base unit and multiples, micro, element,
   related, section, container and window padding, icon-to-text, header/footer, gutters,
   minimum hit target), typography roles (window title, section, subheading, item name, body,
   secondary, description, stats, currency, label, tooltip, button, warning, disabled; sizes,
   weights, line heights, contrast; tabular numbers; little uppercase; shared baselines),
   semantic colours (backgrounds, secondary/raised/recessed surfaces, borders, separators,
   text primary/secondary/disabled, primary/secondary/destructive actions, positive/negative,
   warning, currency, rarity (keep current colours, never colour alone), health, mana, XP,
   statuses; no per-window colours), and standard components (buttons, icon buttons, tabs,
   checkboxes, sliders, dropdowns, text/numeric/search inputs, scrollbars, item and equipment
   slots, progress bars, tables, lists, cards, tooltips, context menus, dialogs, confirmations,
   notifications, empty/loading/error/disabled states, window headers and footers).
4. **Composition audit** of every window, panel, HUD element, popup and tooltip: centring
   (horizontal, vertical, optical), baselines, icon alignment, margins and padding, columns and
   rows, equal-width controls, visual weight, grouping, section spacing, header/footer
   proportions, negative space, label/value alignment, icon sizes, border thickness, separators.
   Do not centre everything: reading content left-aligned, numbers aligned for comparison,
   icons/modals/rewards centred where it helps.
5. **Remove prototype looks**: flat boxes with no hierarchy, big boxes with little in them,
   equal weight for everything, oversized windows, empty space, awkward buttons, stray text,
   mixed slot sizes, thick borders, nested outlines, too many separators, generic buttons,
   unbalanced header/footer, unclear selection, weak hover, poor empty states, mixed disabled
   states, abrupt transitions, names cut short despite room. Fix shared components first.
6. **Surface hierarchy**: world, primary windows, secondary panels, recessed inputs, slots,
   interactive cards, hovered, selected, modals, tooltips, by brightness, borders, shadow,
   texture, layering. Cheap to draw; pixel art stays sharp.
7. **Interaction and feel**: hover, pressed, selected, focus, disabled, drag-and-drop with
   valid/invalid targets, pickup, equip, transfers, currency changes, crafting done, forge
   upgrade, hatching, mission complete, level up, reward collection, rare drops, window
   open/close, tab change, errors, confirmations. Suggested timings: feedback 50-100 ms, hover
   80-150 ms, windows 120-220 ms, rewards 200-500 ms. Never delay input; repeats stay fast;
   reduced-motion setting. No manipulative reward patterns.
8. **Equipment and inventory**: inventory, equipment, backpack, bank, loot bags, Market cards,
   comparison tooltips, rarity, enchantments, set bonuses, quantities, restrictions, upgrade
   previews, crafting requirements, selection, drag-and-drop. Sharp icons at one scale with
   padding; rarity consistent everywhere; rare gear special without noisy inventories.
9. **Market**: dedicated audit; it looks administrative. Offer cards, icon placement, names,
   rarity, buy vs sell, price hierarchy, quantity, progress, empty slots, completed offers,
   collect, history, price comparison, search and filters, numeric inputs, confirmations,
   header/footer. Clear: guide price vs completed trades vs active offers vs no history. No
   mechanic or economy changes.
10. **HUD readability**: health/mana, XP, minimap, character info, cooldowns, consumables,
    buffs/debuffs, enemy bars and names, damage numbers, boss health, objectives, events,
    prompts, notifications, chat, party, player names, loot. Nothing competes with projectiles
    or dangerous ground; overlaps resolve predictably; critical info visible at every scale.
11. **Per-window information architecture**: what the player sees first, secondary info,
    likely action, destructive actions, progressive disclosure, redundant or missing info,
    oversize, too many steps. Shared language, task-specific layouts.
12. **Resolutions**: 1280x720, 1366x768, 1600x900, 1920x1080, 2560x1440, 3440x1440,
    3840x2160 and UI scales; no clipping, overlap, unreachable buttons, horizontal scroll,
    off-screen tooltips, empty space, tiny text, distorted art or stretching; right anchoring
    and max widths.
13. **Accessibility**: contrast, readable secondary text, colour-independent rarity and
    status, hit sizes, focus and keyboard, Esc/close, reduced motion, scaling, clear errors,
    protection from accidental destructive actions, no hover-only essentials, no precision
    needed in combat.
14. **Audit method**: inventory of every interface and state; real client screenshots
    (default, empty, populated, hover, selected, disabled, max content, long names, large gold
    and quantities, scrolling, confirm, error, reward, rarities, resolutions) with realistic
    data and deployed flags; review individually and as a collection.
15. **Scoring** 0-5 per interface: composition/alignment, spacing/rhythm, typography,
    hierarchy, colour/contrast, information architecture, component consistency, feedback,
    responsive, accessibility, identity, overall polish. Reasons for low scores; no high score
    for merely working; nothing visually complete with known defects.
16. **Strategy**: systemic problems in shared components first, then the design system, then
    windows. Keep functionality, protocol, persistence, mechanics. No renderer rewrite or new
    framework without separate approval; no novelty redesigns; pixel-art direction unchanged.
17. **Independent visual review** of before/after shots (composition, alignment, hierarchy,
    consistency, readability, states, icon accuracy, resolutions, commercial polish); never
    approve on tests alone; screenshot regression tests where possible.
18. **Performance**: no per-frame allocations, repeated text measuring, texture churn, needless
    layout, unbounded animation, full-screen effects, blocking loads, per-frame network.
19. **Deliverables**: in the existing UI docs: tokens, component standards, type hierarchy,
    spacing scale, colour roles, layout and interaction standards, accessibility, screenshot
    inventory, before/after, per-window scores, systemic defects, fixes, remaining limits. One
    consolidated review package.
20. **Authorization**: autonomous implementation of visual improvements, shared components,
    alignment, spacing, feedback and polish, without approval per padding or font change.
    Escalate significant changes to gameplay interaction, visual identity or architecture.
    Work through the whole inventory. Coordinate with other streams. Use independent review
    and the existing private deployment process (UI releases still need the UI OK).
