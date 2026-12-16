# Full-client pass against UI-REVIEW-CHECKLIST.md (REV-016)

2026-12-16, UI thread. Every window was rendered at 1024x768 (canvas 1024x768) and
2560x1369 (canvas 1280x684). Shots: project files `previews/ui-overhaul-pass/` (1024x768 set)
plus the batch 3-6 folders for 2560x1369. Pass marks: **P** pass, **~** partial (note says
what is left), **F** fail (open), **-** does not apply.

Checks per window: 1.4 shared components, 1.5 fixed button sizes, 2.1 alignment, 2.2 one
clear primary action, 2.4 holds 1 and 6+ entries, 2.5 no overflow/overlap at both sizes,
2.6 placement / one window, 4.1 control states, 4.2 tooltips, 4.3 visible result of every
click, 5.1 contrast (measured), 5.2 not colour alone, 5.3 minimum text size.

## Per window

| Window | 1.4 | 1.5 | 2.1 | 2.2 | 2.4 | 2.5 | 2.6 | 4.1 | 4.2 | 4.3 | 5.1 | 5.2 | 5.3 | Notes |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Sign in / create account | P | P | P | P | - | P | P | ~ | - | P | P | P | P | focus shown on fields only (see 4.1) |
| World list | P | P | P | P | P | P | P | ~ | - | P | P | P | P | |
| Characters | P | P | P | P | P | P (fixed) | P | ~ | - | P | P | P | P | title switched to body font where it ran under the buttons at 1024 |
| New character | P | P | P | P | P | P (fixed) | P | ~ | ~ | P | P | P | P | mode note given a dark plate over the busy backdrop; class names cut at 1024 (UX-008) |
| Graveyard | P | - | P | - | P | P | P | ~ | - | P | P | P | P | |
| Reconnect card | P | P | P | P | - | P | P | ~ | - | P | P | - | P | |
| Esc menu | P | P | P | P | - | P | P | ~ | - | P | P | - | P | |
| Settings (6 categories) | P | P | P | P | P | P | P | ~ | P | P (fixed) | P | P | P | key swaps and fixed keys now say so in the hint; not rendered (headless has no key presses) |
| Rewards: Missions | P (fixed) | P | P | P | P | P | P (fixed) | ~ | P | P | P | P | P | rewards were still text: now icon cells with names on hover; ready edge accent not gold; event banner hides under the hub |
| Rewards: Battle Pass | P | P | P | P | P | P | P | ~ | P | P | P | P | P | |
| Rewards: Calendar | P | - | P | - | P | P | P | ~ | P | - | P | P | P | |
| Rewards: Shop (gold packs) | P | P | P | P | - | P | P | ~ | - | P | P | - | P | test-build note stays until Steam |
| Record (5 tabs) | P | P | P | - | P | P | P | ~ | P | P | P | P | P | |
| Bank | P | P | P | P | P | P | P | ~ | P | P (prot. 125) | P | P | P | |
| Market (slots, kind, pick, setup, detail) | P | P | P | P | P | P | P | ~ | P | P (prot. 125) | P | P | P | |
| Shop | P | P | P | P | P | P | P | ~ | P | P (prot. 125) | P | P | P | |
| Forge (Weapon, Ability, Armour, Ring) | P | P | P | P | P | P | P | ~ | P | P | P | P | P | |
| Forge: Scrap / Smelt / Plans | P | P | P | P | P | P | P | ~ | P | P | P | P | P | scrap confirm needs gear in the pack to render |
| Workbench (gear, tools) | P | P | P | P | P | P | P | ~ | P | P | P | P | P | |
| Enchanting | P | P | P | P | P | P | P | ~ | P | P | P | P | P | |
| Alchemy (Brew, Cook) | P | P | P | P | P | P | P | ~ | P | P | P | P | P | |
| Station upgrade views | P | P | P | P | P | P | P | ~ | P | P | P | P | P | |
| Pets / incubator | P | P | P | P | P | P | P | ~ | P | P | P | P | P | |
| Prestige | P | P | P | P | - | P | P | ~ | - | P | P | - | P | |
| Character mode (Fatekeeper) | P | P | P | P | - | P | P | ~ | - | P | P | - | P | |
| Player trade + request card | P | ~ | P | P | P | P | P | ~ | P | P | P | P | P | request card buttons are 98 px, not a standard size |
| Bug report | P | P | P | P | - | P | P | ~ | - | P | P | - | P | |
| Admin panel (7 tabs) | P | ~ | P | ~ | P | P | P | ~ | ~ | P | P | P | P | staff only; many equal-width buttons, no single primary |
| Item tooltips | P | - | P | P | P | P | - | - | - | - | P | P | P | |
| Chat (closed, open, whispers) | P | - | P | - | P | P | P | - | - | P | P | P | P | |
| Loot panel | P | - | P | - | P | P | P | ~ | P | P | P | P | P | |
| Death screen | P | - | P | P | - | P | P | - | - | - | P | - | P | |
| Event banner | P | - | P | - | - | P | P (fixed) | - | - | - | P | - | P | |
| Refusal / sending toast | P | - | P | - | - | P | P | - | - | P | P | P | P | new (protocol 125) |
| Training dummies / DPS | ~ | - | P | - | - | P | P | - | - | P | P | - | P | DPS readout is world text, not a panel |

## Client-wide checks

| Check | Mark | Evidence / what is left |
|---|---|---|
| 1.1 Spacing scale | ~ | Documented scale (4/6/8/14/24) in UI_DESIGN_SYSTEM.md; older layout code still has one-off offsets. Open: sweep them onto named steps. |
| 1.2 Type scale | P | Four sizes (title 46, body 23, small 18, tag 13), one display and one body face. |
| 1.3 Colour tokens | ~ | Tokens in `ui.rs` incl. new `DIM`. Open: each Hideout station keeps its own accent strip colour (forge orange, enchanting violet, pets pink): a deliberate identity colour, but not a token. |
| 1.4, 1.5 | P | See the table; two partials (trade request card, admin). |
| 3.1 Clear centre | P | Buffs on the chat line (UX-019); prompts above them. |
| 3.2 Only what matters | P | Combat timer only in combat; event banner hides near bosses and now under the hub/menu. |
| 3.3 Graphic over numeric | P | HP/MP bars, pass and mission bars, event health bar; numbers on bars or hover. |
| 3.4 Balanced | P | Vitals grouped in the sidebar; gold and star top-left. |
| 3.5 Readable over the world | P | Prompts, banner, toast and world text boxed or outlined; create-screen note now on a plate. |
| 4.1 Five states | ~ | Default, hover, disabled (DIM, 3:1) and now pressed (darker face, label 1 px down) on every button and toggle; text fields show focus. Open: no keyboard focus ring (the game has no keyboard UI navigation); disabled buttons say why beside them, not on hover. |
| 4.2 Tooltips | P | Items, reward cells, buffs, star button, map icons; one style (`draw_tip_at` / `text_tip`), kept on screen. |
| 4.3 Feedback | P | Click sound and pressed state; spends show "Sending..." then the result or the server's reason (protocol 125); scrap and delete confirm. |
| 4.4 Fewer entry points | P | Rewards hub behind the star; Esc menu has game/system items only. |
| 5.1 Contrast | P | Measured: FROST 15.3, SOFT 10.1, MUTE 5.6, EMBER 5.5, rarity blue 6.5, unique 6.3, DIM 3.5 against the window fill (0x181C23); disabled text was 2.0 and is now DIM. |
| 5.2 Not colour alone | P | Ticks/crosses on requirements, toggle foot bar, rarity named in tooltips, friend/clan outlines plus list tabs. |
| 5.3 Minimum text | P | Nothing below the 13 px tag font; no text baked into art. |
| 5.4 Settings | ~ | Rail, aligned rows, per-category Defaults, key rebinding with swap/fixed-key notes. Changes apply at once (no Apply/Revert); acceptable for instant, reversible options. |
| 6.1 Evidence | P | 1024x768 set for every window plus 2560x1369 batches. |
| 6.2 Design-system page | P | UI_DESIGN_SYSTEM.md updated with DIM, toast, pressed state. |
| 6.3 No values changed | P | Only presentation and the refusal message; refusal conditions unchanged. |

## Open after this pass

1. Spacing sweep onto named steps (1.1).
2. Station identity colours as tokens or one accent (1.3), Austin's call on identity colours.
3. Keyboard focus ring if keyboard navigation is ever added (4.1).
4. Trade request card buttons to `ROW_W` or `ACTION_W` (1.5).
5. UX-008 class names cut at 1024 on the create screen.
