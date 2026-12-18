# UI design system

The client is an immediate-mode software renderer (`crates/draw/src/gfx.rs` Canvas, bitmap
fonts). There is no DOM and no retained widget tree: a "component" is a function in
`crates/client/src` that draws and returns what was clicked. Do not add a second widget
framework; extend these.

## Look (Austin's rules, [../vision-and-rules.md](../vision-and-rules.md), memory ui-style)

Modern dark slate, compact, minimal text, no gold rings or glows, no header bars over tabs,
no on-screen control hints (tooltips teach), never overlapping, one window at a time, gold as
short labels. Check at `--size 2560x1369` (canvas 1280x684).

## Tokens (`ui.rs`)

| Token | Value | Use |
|---|---|---|
| `BG` | 0x04080D | screen behind panels |
| `PANEL` / `PANEL_2` | 0x0A121A / 0x101B26 | window fill / hovered or raised fill |
| `LINE` | 0x1C2D3D | borders, dividers |
| `ACCENT` | 0x5FD4FF | focus, selection, primary emphasis |
| `FROST` / `SOFT` / `MUTE` | 0xE8F4FC / 0xB6CAD8 / 0x7F97AA | strong / normal / secondary text |
| `DIM` | 0x617385 | disabled and placeholder text (3.5:1 on the window fill; was 0x3D4E5E at 2:1) |
| `HAZE` | 0x9DFF7A | progress fill |
| `RESIN` | 0xFFE066 | gold amounts |
| `EMBER` | 0xFF5A2A | danger |
| `MET` / `MISSING` | 0x7EE08A / 0xFF6A5A | requirement met / missing (always with a tick or cross) |
| `REWARD` / `PREMIUM` | 0xFFD36A / 0xFFB347 | reward highlights (prestige, pass tiers) / premium pass marks; never a ring round a window |
| `FORGE` `BENCH` `ENCHANT` `ALCHEMY` `PETS` | 0xFF9A3A / 0xD8A060 / 0xB57CFF / 0x6FE0C0 / 0xFF8FC8 | a station's identity: its window's top strip and its minimap mark only (`STATION_ACCENTS` by workshop index) |
| Rarity | `Item::rarity_color()` | rarity only |
| Class | `assets::CLASS_COLOR` | class names and bars |

Frames come from `skin.rs` (nine-slice art in `content/sprites/ui`): `Panel`, `Box`, `Slot`,
`SlotHot`, `SlotLoot`, `Button`, `ButtonHot`, `ButtonOff`, `Bar`.

## Surfaces (UI-007, 2026-12-18)

Depth comes from the frame art, built by `tools/make_ui_skin.py` (nine-slice squares: crisp
dark outline, lit top rows, darker base rows; skin.rs stretches the middle). From back to front:

| Level | Frame | Look | Use |
|---|---|---|---|
| World | (none) | the game | |
| Recessed | `slot`, `slot-hot`, `slot-loot` | darker than the window, shadow under the top edge, faint lip at the bottom | item slots, empty offer wells, text fields, content wells |
| Window | `panel` + `ui::drop_shadow` | raised: lit top edge, darker base, a 4-step shadow down-right | every window (`ui::window`) |
| Control | `button` / `button-hot` | raised, lit top, dark lip; hover lighter with a cool top | buttons, offer cards, chosen tab |
| Main action | `button-primary(-hot)` | the control in the accent's deep tone, bright label | one per window: `ui::button_primary`, `ui::button_why_primary` |
| Off | `button-off` | flat, sunk, no light | disabled controls; unchosen tabs (with `MUTE` text) |
| Overlay | `box` + `ui::drop_shadow` | one step brighter outline than a window | tooltips, prompts |

Rules: a window's main action is the only primary button in it (crafting footer actions,
Place offer, Buy, Collect all, Upgrade bank, Claim, Accept, Play/Enter world); destructive
actions stay ordinary buttons with a confirm step and a red outline when armed. Cards that
open something stand up (control frame); places to put something sink (recessed frame).

## Formal tokens (UI-007)

**Spacing.** Base unit 4 px (canvas pixels; the canvas is drawn at 2x on a 2560-wide screen).
Steps: micro `SP_XS` 4 (icon to its badge, label to its value on one line), element `SP_S` 6 /
`SP_M` 8 (between controls of one group, icon to text), section `SP_L` 24 (between groups),
`SP_XL` 48 (screen-level). Window padding `PAD` 14 (legacy; moves to 16 per window as each is
redone), container padding 10 inside cards and wells, header `TITLE_H` 40, footer row 52 with
its rule. Grid gutters 8 (slots 6-8). Minimum hit target 22 x 22 (close button 24 x 22; list
row buttons `ROW_W/H` 64 x 24; actions `ACTION_W/H` 150 x 28). Optical nudges of 1-2 px are
allowed where a glyph or icon reads off-centre; write why in a comment.

**Type roles.** Three baked fonts (`art.title` display, `art.body`, `art.small`) plus `art.tag`
for names over the world. No bold face exists, so hierarchy comes from size, colour and space,
never size alone.

| Role | Font | Colour | Notes |
|---|---|---|---|
| Screen title | title | ACCENT | front screens only |
| Window title | body | FROST | left, `ui::window` |
| Section heading | small | SOFT, with a `LINE` rule after it | Settings `Lay::section` pattern |
| Item name | body or small | rarity colour | Title Case; clipped with "..." only when the row is full |
| Body / labels | small | SOFT | left-aligned reading text |
| Secondary | small | MUTE | sub lines, counts, notes |
| Disabled / placeholder | small | DIM | always with the reason on hover (`button_why`) |
| Statistics, prices, quantities | small | FROST (prices RESIN) | right-aligned in columns so digits line up |
| Currency | small/body | RESIN + coin icon | short labels (15K) for totals |
| Warning / error | small | MISSING or EMBER | with a word, never colour alone |
| Button | small (body on front screens) | SOFT; FROST on hover and on primary | verbs, Title case first word |
| Tooltip | small | rarity name, SOFT body, `TIP_RULE` sections | |

**Colour roles.** Backgrounds `BG`; window `WINDOW_FILL` 0x1A212A (= panel face); recessed
0x070B0F (slot face); raised control 0x222B35; borders `LINE`, outlines 0x05070A; separators
`LINE` 1 px; text primary `FROST`, secondary `SOFT`, tertiary `MUTE`, disabled `DIM`;
primary action 0x1D4C66 face; destructive `MISSING` outline when armed; positive `MET`/`HAZE`;
negative `MISSING`; warning `EMBER`; currency `RESIN`; rarity `item::RARITY_COLORS` (always
with the rarity word); health 0xC8382E, mana 0x2E6FC8, XP `HAZE`; statuses by their icon art.
Station colours only for a station's minimap mark. No other per-window colours.

Motion: a window's content fades up from the bare window over 160 ms when it opens
(`ui::window_motion` in `ui::window`, drawn by `ui::motion_flush` before tooltips); input is
never held back. Settings > Accessibility > Reduce motion (`reduce_motion`) turns it off.

Helpers: `ui::section_head` (section heading with a rule), `ui::lock_icon` (padlock for a
locked row or cell, reason on hover), `ui::drop_shadow`.

## Spacing and sizes

Spacing scale (use these steps, by name): `SP_XS` 4 / `SP_S` 6 / `SP_M` 8 / `PAD` 14 / `SP_L` 24 / `SP_XL` 48 px. Window padding `PAD` (every window, Bank/Shop/Market included); gaps 4/6/8 px; button heights 22-24 (rows, tabs), 28 (actions), 38-46
(screen-level); requirement rows 18 px; text lines: small 16-17, body 22. Item icons 41 px in
slots. Sidebar `ui::SIDEBAR` 290 px. Minimum supported window 1024x720 (canvas is halved above
2048 px wide).

## Components

| Component | Function | State coverage | Notes |
|---|---|---|---|
| Button | `ui::button`, `ui::button_why` | normal, hover, pressed (darker face, label 1 px down), keyboard focus (2 px accent ring), disabled (`DIM`; `button_why` shows the reason on hover, drawn last by `ui::draw_why`), click sound | label centred |
| Keyboard focus | `ui::focus_begin` (once a frame, main loop) | Tab / Shift+Tab walk enabled buttons and toggles in drawing order; Enter/Space press; Esc or a click drops focus | only while a window is open and no text field or chat has the keyboard |
| Toggle / tab | `ui::toggle` (2026-12-16) | normal, hover, selected (lit + accent foot bar), keyboard focus, disabled | replaces "[Label]" brackets |
| Slider | `ui::slider` | drag, hover | 0-100 |
| Switch | `ui::switch` (Settings) | off, on (knob side + On/Off word), hover | on/off settings |
| Stepper | `ui::stepper` (Settings) | < value > in a fixed `CTRL_W` 200 | choices and steps |
| Key cell / cap | `ui::key_cell`, `ui::key_cap` | normal, hover, waiting (accent bar, "...") / fixed | Controls |
| Settings page | `ui::settings_window`, `Lay` (section, row with hover band + footer hint) | | category rail + aligned rows |
| Text field | `ui::field` | focused caret | |
| Scrolling text | `textbox::draw` (id per area; `textbox::frame` routes the wheel) | wheel, clamp, thumb | use for any text that can outgrow its box |
| Clip to width | `ui::clip_text` | "..." | for one-line names |
| Window frame | `ui::window`, `ui::window_at`, `ui::title_note`, `ui::close_button`, `ui::TITLE_H` | close hover/click | every window: bank, shop, market, gold, workshop, pets, prestige, insurance, trade, report, admin, missions/pass/calendar/record |
| Space prompt | `ui::space_prompt` | hover, click | every station and NPC |
| Requirement grid | `ui::need_grid`, `ui::need_grid_h`, `ui::Need` | met / missing cell edge + tick/cross, count under, name on hover, wraps | the standard way to show what an action needs |
| Footer action | `workshop::footer_action`, `workshop::requires` (to move to `ui` when a second screen uses them) | reason beside a disabled button | "Requires" + grid in the body; the action in the window footer |
| Reward cells | `missions::reward_cells`, `reward_icons` | dim when locked, name on hover, +N | icons with amount badges instead of reward text |
| Fixed sizes | `ui::ACTION_W/H` 150x28, `ui::ROW_W/H` 64x24, `NEED_CELL` 40 | | |
| Trade toast | `trade::Trade::settle` | "Sending..." while a spend waits; the server's refusal reason (`town::refusal_text`, protocol 125) for 3 s | boxed, top centre, over every window |
| Item tooltip | `ui::item_tip`, `ui::draw_tip_at`, `ui::TIP_RULE` | icon cell, rarity name, sub line, ruled sections, worn comparison | one style for every item |
| Requirements inline | `ui::needs_inline` | same, one line, cut with "..." | list rows |
| Disabled reason | `ui::missing_reason` | | "Missing: Iron Ore" / "Missing N requirements" |
| Bar | `skin::Skin::bar` | value, ticks, label | |
| Item tooltip | `ui::item_tip`, `draw_tip_at` | | edge flipping to audit (UX-014) |
| Coin label | `ui::coin_amount`, `item::coin_label`, `item::short_gold` | | |

Planned (Phase 2, UX-005/0006/0011): one window shell (title + close, tabs, bounded scroll
content, footer with one primary action), a ScrollRegion for lists with a draggable thumb,
quantity stepper, confirmation dialog, empty state, shared `wrap`/`clock` helpers.

## Patterns

- An action button says the verb ("Craft", "Raise to Rare", "Upgrade to tier 2"). What it
  needs sits beside or under it in a requirements block, read from the same data the server
  checks: `g.workshop.econ` (the server's active crafting config, sent in S_WORKSHOP) for
  forge, bench, upgrade, blueprint and scrap costs; `lw_shared::workshop` for tools, brews,
  cooks, smelt and enchant; the pack for owned counts. Never invent a cost.
- Destroying something takes two presses (Scrap: "Scrap" then "Confirm scrap").
- Long text gets its own bounded box that scrolls; headers and actions stay put.

## Professional rules adopted (research 2026-12-16, Austin asked for it)

Sources: [7 beginner HUD mistakes, a UI/UX art director](https://medium.com/design-bootcamp/7-obvious-beginner-mistakes-with-your-games-hud-from-a-ui-ux-art-director-d852e255184a),
[Game settings checklist, Game Developer](https://gamedeveloper.com/design/create-better-game-settings-options-handy-checklist-),
[Unity: video game UX/UI basics](https://unity.com/blog/video-game-ui-ux-basics),
[Xbox accessibility guidelines](https://devdocs.xbox.com/gaming/accessibility/xbox-accessibility-guidelines/112), WCAG 2.2.

1. **Grid.** Every position and size is a multiple of 4 px (8 for gaps between groups).
   Window padding 14 is the one legacy exception kept until each window is redone (then 16).
2. **Fixed controls.** Buttons have fixed sizes from one table and never grow with nearby
   text: `ACTION` 150x28 (a window's primary or secondary action), `ROW` 64x24 (an action
   inside a list row), `TAB` (equal widths across the tab bar), close 24x22. Labels are verbs.
3. **One primary action per window**, in the footer, right-aligned; secondary actions to its
   left; destructive actions need confirmation.
4. **Requirements are data, not label text**: a wrapping grid of slot cells (icon, have/need
   under it, tick or cross on the corner, name on hover) in its own region. It wraps to new
   rows, so 6+ entries (UT recipes) never move the buttons.
5. **Two fonts**: title (`art.body`/`art.title`) and body (`art.small`); text over the world
   gets an outline (`c.label`/`c.outlined`).
6. **Colour roles**: one navigation colour (`ACCENT`: selection, focus, tabs), one hot-action
   colour for the primary button, rarity colours only for rarity, `MET`/`MISSING` only for
   requirements, never colour alone.
7. **HUD priority**: rank every HUD element; nothing low-priority in the middle of the play
   area; each screen corner holds one topic (top-left: currency and pass; top-right: system;
   bottom-left: chat; bottom middle at the chat's baseline: buffs and prompts; right: sidebar).
   Prefer icons and meters to text; details on hover.
8. **Settings**: categories in a left rail (General, Interface, Camera, Controls, Sound,
   Accessibility), one control type per kind of value (toggle, choice stepper, slider, key
   bind), labels left and controls right on one aligned column, Reset to defaults per page,
   Back returns one level, changes save as made (current behaviour).
9. **Windows**: title bar (title left, notes right, close), optional tab bar, bounded content
   that scrolls inside itself, footer. One window open at a time (Austin).
10. **Consistency over novelty**: a new screen is assembled from these parts; if a part is
    missing, add it here first.
