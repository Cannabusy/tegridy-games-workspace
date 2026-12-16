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
| Sign in / create account | P | P | P | P | - | P | P | P (REV-020) | - | P | P | P | P | focus shown on fields only (see 4.1) |
| World list | P | P | P | P | P | P | P | P (REV-020) | - | P | P | P | P | |
| Characters | P | P | P | P | P | P (fixed) | P | P (REV-020) | - | P | P | P | P | title switched to body font where it ran under the buttons at 1024 |
| New character | P | P | P | P | P (fixed) | P (fixed) | P | P (REV-020) | ~ | P | P | P | P | mode note on a dark plate; long class names drop to the tag font (two lines for Death Knight) at 1024 (UX-008) |
| Graveyard | P | - | P | - | P | P | P | P (REV-020) | - | P | P | P | P | |
| Reconnect card | P | P | P | P | - | P | P | P (REV-020) | - | P | P | - | P | |
| Esc menu | P | P | P | P | - | P | P | P (REV-020) | - | P | P | - | P | |
| Settings (6 categories) | P | P | P | P | P | P | P | P (REV-020) | P | P (fixed) | P | P | P | key swaps and fixed keys now say so in the hint; not rendered (headless has no key presses) |
| Rewards: Missions | P (fixed) | P | P | P | P | P | P (fixed) | P (REV-020) | P | P | P | P | P | rewards were still text: now icon cells with names on hover; ready edge accent not gold; event banner hides under the hub |
| Rewards: Battle Pass | P | P | P | P | P | P | P | P (REV-020) | P | P | P | P | P | |
| Rewards: Calendar | P | - | P | - | P | P | P | P (REV-020) | P | - | P | P | P | |
| Rewards: Shop (gold packs) | P | P | P | P | - | P | P | P (REV-020) | - | P | P | - | P | test-build note stays until Steam |
| Record (5 tabs) | P | P | P | - | P | P | P | P (REV-020) | P | P | P | P | P | |
| Bank | P | P | P | P | P | P | P | P (REV-020) | P | P (prot. 125) | P | P | P | |
| Market (slots, kind, pick, setup, detail) | P | P | P | P | P | P | P | P (REV-020) | P | P (prot. 125) | P | P | P | |
| Shop | P | P | P | P | P | P | P | P (REV-020) | P | P (prot. 125) | P | P | P | |
| Forge (Weapon, Ability, Armour, Ring) | P | P | P | P | P | P | P | P (REV-020) | P | P | P | P | P | |
| Forge: Scrap / Smelt / Plans | P | P | P | P | P | P | P | P (REV-020) | P | P | P | P | P | scrap confirm needs gear in the pack to render |
| Workbench (gear, tools) | P | P | P | P | P | P | P | P (REV-020) | P | P | P | P | P | |
| Enchanting | P | P | P | P | P | P | P | P (REV-020) | P | P | P | P | P | |
| Alchemy (Brew, Cook) | P | P | P | P | P | P | P | P (REV-020) | P | P | P | P | P | |
| Station upgrade views | P | P | P | P | P | P | P | P (REV-020) | P | P | P | P | P | |
| Pets / incubator | P | P | P | P | P | P | P | P (REV-020) | P | P | P | P | P | |
| Prestige | P | P | P | P | - | P | P | P (REV-020) | - | P | P | - | P | |
| Character mode (Fatekeeper) | P | P | P | P | - | P | P | P (REV-020) | - | P | P | - | P | |
| Player trade + request card | P | P (fixed) | P | P | P | P | P | P (REV-020) | P | P | P | P | P | request card buttons now ACTION size, Decline left, Trade right |
| Bug report | P | P | P | P | - | P | P | P (REV-020) | - | P | P | - | P | |
| Admin panel (7 tabs) | P | ~ | P | ~ | P | P | P | ~ | ~ | P | P | P | P | staff only; many equal-width buttons, no single primary |
| Item tooltips | P | - | P | P | P | P | - | - | - | - | P | P | P | |
| Chat (closed, open, whispers) | P | - | P | - | P | P | P | - | - | P | P | P | P | |
| Loot panel | P | - | P | - | P | P | P | P (REV-020) | P | P | P | P | P | |
| Death screen | P | - | P | P | - | P | P | - | - | - | P | - | P | |
| Event banner | P | - | P | - | - | P | P (fixed) | - | - | - | P | - | P | |
| Refusal / sending toast | P | - | P | - | - | P | P | - | - | P | P | P | P | new (protocol 125) |
| Training dummies / DPS | ~ | - | P | - | - | P | P | - | - | P | P | - | P | DPS readout is world text, not a panel |

## Client-wide checks

| Check | Mark | Evidence / what is left |
|---|---|---|
| 1.1 Spacing scale | P (REV-020) | Named steps in `ui.rs`: `SP_XS` 4, `SP_S` 6, `SP_M` 8, `PAD` 14, `SP_L` 24, `SP_XL` 48. Window margins in every station, missions, prestige, report, insurance, admin, pets and the window/tooltip/prompt builders use them; Bank, Shop and Market moved off their one-off 16 px margin onto `PAD`. Inner cell maths (icon offsets inside a slot) keep local numbers. |
| 1.2 Type scale | P | Four sizes (title 46, body 23, small 18, tag 13), one display and one body face. |
| 1.3 Colour tokens | P (REV-020) | Tokens in `ui.rs` incl. `DIM`; station identity colours are now tokens too (`FORGE`, `BENCH`, `ENCHANT`, `ALCHEMY`, `PETS`, `STATION_ACCENTS`), shared by the window strips and the minimap marks; reward gold `REWARD` and `PREMIUM` replace per-file literals. Colours unchanged. |
| 1.4, 1.5 | P | See the table; one partial left (admin panel, staff only). |
| 3.1 Clear centre | P | Buffs on the chat line (UX-019); prompts above them. |
| 3.2 Only what matters | P | Combat timer only in combat; event banner hides near bosses and now under the hub/menu. |
| 3.3 Graphic over numeric | P | HP/MP bars, pass and mission bars, event health bar; numbers on bars or hover. |
| 3.4 Balanced | P | Vitals grouped in the sidebar; gold and star top-left. |
| 3.5 Readable over the world | P | Prompts, banner, toast and world text boxed or outlined; create-screen note now on a plate. |
| 4.1 Five states | P (REV-020) | Default, hover, pressed, disabled (DIM, 3:1) and keyboard focus on every button and toggle: Tab / Shift+Tab walk the open window's enabled controls, Enter or Space presses, Esc or a click drops focus; a 2 px accent ring marks it. Only while a window is open and no text field has the keyboard, so Tab, Enter and Space keep their game meaning. Disabled buttons now show their reason on hover (`button_why`) as well as beside the footer action. |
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

Closed by REV-020 batch (2026-12-16): spacing steps (1.1), station colours as tokens (1.3),
keyboard focus ring and disabled reasons on hover (4.1), trade request card buttons (1.5),
UX-008 class names at 1024.

Still partial, by design: admin panel (staff only, many equal tools), training dummy readout
(world text), Settings applies at once (5.4). Focus does not reach the Settings rail rows,
switches and sliders (they are not buttons) or the sidebar tabs.
