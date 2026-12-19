# UI test matrix

## How to check

Start a server (`target/release/server --seats 20`), then
`target/release/lotl --headless --user Uiqa --pass secret1 --size WxH --shot out.png` with the
flags in [../testing-and-tools.md](../testing-and-tools.md). The canvas is the window size up
to 2048 px wide and half of it above (2560x1369 draws 1280x684). UI fixtures (display only): `--fixture-status 1,5,12` draws those statuses as on; `--mouse X,Y`
puts the mouse at canvas pixels (hover states). Unit tests:
`cargo test --release -p lw-client layout_tests`.

## Sizes

| Window | Canvas | Status |
|---|---|---|
| 1024x768 | 1024x768 | minimum checked (new character) |
| 1280x720 | 1280x720 | gallery + stress (PRR-005) |
| 1366x768 | 1366x768 | layout test only |
| 1920x1080 | 1920x1080 | gallery + stress (PRR-005, 2026-12-19) |
| 2560x1369 (Austin) | 1280x684 | baseline for every screen |
| 2560x1080 | 2560x1080 at 1x since UIA-11 (was 1280x540) | HUD, Bank, Pets (PRR-005) |
| 3440x1440 | 1720x720 | gallery + stress (PRR-005) |
| 2560x1440, 3840x2160 | halved | not yet |

The client has no UI scale setting; its only scale step is 2x (canvas halved) when the window is wider than 2048 px and at least 1200 px tall (PRR-005 UIA-11; before, any width over 2048 halved, so 2560x1080 drew a 540-row canvas).
Windowed only on Windows; headless elsewhere. Controllers: not supported by the client.

## States to cover per screen

Empty, one item, full (20-slot pack, 999 stacks), long names, every rarity, large balances
(short labels), exact funds, one short, zero, pending request, server refusal, disconnect.

## Runs

| Date | Commit | What | Result |
|---|---|---|---|
| 2026-12-16 | this batch | `cargo test --release -p lw-client` | 33 passed, 2 ignored (adds `class_screen_fits_every_supported_width`, `requirement_rows`) |
| 2026-12-16 | this batch | Renders: create at 1024x768, 1280x720, 2560x1369 (classes 5, 15); forge, bench, enchant, alchemy, scrap at 2560x1369 | as described in UI_BACKLOG |
| 2026-12-19 | prr-ui | PRR-005 readiness audit: gallery + stress set at 1024x768, 1280x720, 1920x1080, 2560x1369, 3440x1440; 2560x1080 spot set; `cargo test -p lw-client`, `-p lw-shared` | 16 defects, 13 fixed ([readiness-audit-2026-12-19.md](readiness-audit-2026-12-19.md)) |
