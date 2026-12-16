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
| `HAZE` | 0x9DFF7A | progress fill |
| `RESIN` | 0xFFE066 | gold amounts |
| `EMBER` | 0xFF5A2A | danger |
| `MET` / `MISSING` | 0x7EE08A / 0xFF6A5A | requirement met / missing (always with a tick or cross) |
| Rarity | `Item::rarity_color()` | rarity only |
| Class | `assets::CLASS_COLOR` | class names and bars |

Frames come from `skin.rs` (nine-slice art in `content/sprites/ui`): `Panel`, `Box`, `Slot`,
`SlotHot`, `SlotLoot`, `Button`, `ButtonHot`, `ButtonOff`, `Bar`.

## Spacing and sizes

Window padding 14 px; gaps 4/6/8 px; button heights 22-24 (rows, tabs), 28 (actions), 38-46
(screen-level); requirement rows 18 px; text lines: small 16-17, body 22. Item icons 41 px in
slots. Sidebar `ui::SIDEBAR` 290 px. Minimum supported window 1024x720 (canvas is halved above
2048 px wide).

## Components

| Component | Function | State coverage | Notes |
|---|---|---|---|
| Button | `ui::button` | normal, hover, disabled, click sound | label centred |
| Toggle / tab | `ui::toggle` (2026-12-16) | normal, hover, selected (lit + accent foot bar), disabled | replaces "[Label]" brackets |
| Slider | `ui::slider` | drag, hover | 0-100 |
| Text field | `ui::field` | focused caret | |
| Scrolling text | `textbox::draw` (id per area; `textbox::frame` routes the wheel) | wheel, clamp, thumb | use for any text that can outgrow its box |
| Clip to width | `ui::clip_text` | "..." | for one-line names |
| Requirements block | `ui::requirements` + `ui::Need` (2026-12-16) | met / missing, gold short labels, yes/no flags | outside the action button, rows of icon, name, owned/required, tick/cross |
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
