# UI inventory

Every reachable screen, window, tab, popup and HUD state of the client, with its source, how
to reach it headless, and whether it has been looked at in a real render. Owner: the UI/UX
thread ("Overhaul the game client UI", role `lotl-ui`). Started 2026-12-16 at `main` 2aca1b8.

Render status: **Seen** = captured with the headless client at 2560x1369 (canvas 1280x684)
in this phase; **Fixed** = changed and re-captured; **Unseen** = not rendered yet in this
phase (no claim about it). Headless flags are in [../testing-and-tools.md](../testing-and-tools.md).

## Way in (front.rs, space.rs)

| Screen | Source | Headless | Status | Notes |
|---|---|---|---|---|
| Sign in / create account | `front.rs` `Screen::Login`, `ui::field` | `--stop login` | Seen (batch 4) | login.png |
| World list | `front.rs` `Screen::Worlds` | `--stop worlds` | Seen | |
| Characters (8 slots) | `front.rs` `Screen::Characters` | `--stop characters` | Seen | |
| New character: class grid + detail | `front.rs` `create_screen`, `ui::class_cards`, `ui::class_layout` | `--stop create --class N` | Fixed | UX-001; mode toggle UX-003 |
| Graveyard | `front.rs` | `--stop graveyard` | Fixed (batch 4): `ui::window`, no footer Close | graveyard.png |
| Reconnect / errors / notices | `front.rs` `message` | (network fault) | Unseen | |

## HUD (ui.rs `hud`, render.rs, restart.rs, chat.rs)

| Element | Source | Headless | Status |
|---|---|---|---|
| Sidebar: minimap, HP/MP/XP, tab icons, quick slots | `ui::hud` | any in-world shot | Seen |
| Inventory tab (20-slot pack) | `ui::Tab::Inventory` | default | Seen |
| Gear tab | `ui::Tab::Gear` | `--tab gear` | Seen |
| Stats tab | `ui::Tab::Stats` | `--tab stats` | Seen |
| Social tab: Friends / Clan / Ignored | `ui::Tab::Social` | `--tab social|clan|ignored` | Seen (Friends) |
| Loot panel beside the sidebar | `ui::hud` | loot underfoot | Unseen |
| Item tooltips | `ui::item_tip`, `draw_tip_at` | `--tip key,...` | Seen (batch 4) |
| Drag ghost | `ui::draw_drag` | (mouse) | Unseen |
| Gold counter, Pass button, bug button | `ui::hud`, `missions::pass_button`, `report.rs` | any | Seen |
| Space prompts, status chips | `chat::prompt_at`, station `prompt` fns | `--station X:look` | Seen (hideout) |
| Chat box, open line, whispers | `chat.rs` | `--say`, `--chat-open` | Seen (batch 4) |
| Announcements, restart countdown, boss bar, event banner | `restart.rs`, `missions::banner` | admin / events | Unseen |
| Teleport cooldown box, danger note | `ui::hud` | realm play | Unseen |
| Waystone hover | `ui::hud` | realm | Unseen |
| Death / respawn | `ui::death_text`, `game.rs` | `--fixture fallen` (Permadeath), `--fixture dead` (Softcore) | Seen 2026-12-19 (NPE-01) |
| Loading / joining | `main.rs`, `boot.rs` | startup | Unseen |

## Esc menu (ui.rs `menu`, `Page`)

| Page | Headless | Status |
|---|---|---|
| Main | `--menu main` | Seen |
| Settings | `--menu settings` | Seen |
| Controls | `--menu controls` (`--fixture scroll --mouse 560,300` for the end) | Seen 2026-12-19 (NPE-07: mouse actions and /dps added) |
| Sound | (click) | Unseen |
| Shop (Purchase Gold) | `--menu shop` | Seen (UX-009) |
| Pass / Calendar / Record (open windows) | (click) | Unseen |

## Station windows

| Window | Source | Headless | Status |
|---|---|---|---|
| Bank | `trade.rs` `Window::Bank` | `--station bank` | Seen |
| Shop (NPC) | `trade.rs` `Window::Shop` | `--station shop` | Seen |
| Market: slots / pick / setup / detail | `trade.rs` `Window::Exchange`, `Mode` | `--station market` | Seen (Slots only) |
| Purchase gold | `trade.rs` `Window::Gold` | `--menu shop` | Seen |
| Player stalls | `trade.rs` | `--station stalls` | Seen |
| Player trade window, request card | `barter.rs` | `--trade B` | Unseen |
| Forge: Weapon/Ability/Armour/Ring | `workshop.rs` `gear_job` | `--station forge` | Fixed (UX-002) |
| Forge: Scrap | `workshop.rs` `scrap_job` | `--station scrap` | Fixed (UX-004); confirm state unseen (needs gear in pack) |
| Forge: Smelt | `workshop.rs` `smelt_job` | `--station smelt` | Fixed |
| Forge: Plans | `workshop.rs` `plans_job` | `--station plans` | Fixed (locked rows seen) |
| Workbench: gear, Tools | `workshop.rs` `bench_job`, `tools_job` | `--station bench` | Fixed (gear, `--station tools`) |
| Enchanting table | `workshop.rs` `gear_job` | `--station enchant` | Fixed (common-item state only) |
| Alchemy: Brew / Cook | `workshop.rs` `brew_job` | `--station alchemy` | Fixed (Brew, `--station cook`) |
| Station upgrade footer | `workshop.rs` `window` | any station | Fixed |
| Pets / incubator | `pets.rs` `window` | `--station pets` | Seen |
| Ascendant (prestige) | `prestige.rs` | `--station prestige` | Seen |
| Insurance agent | `insurance.rs` | `--station insurance` | Seen (batch 4) |
| Wayfinder missions | `missions.rs` `Windows` | (walk + Space) | Unseen |
| Battle pass, login calendar | `missions.rs` | (Pass button) | Unseen |
| Event banner | `missions::banner` | events | Unseen |
| Record window | `record.rs` | `--station record[:tab][+demo]` | Fixed (batch 4): accent frame, equal toggles, empty states, fixed page buttons |
| Training dummies / DPS meter | `dummies.rs` | `--station dummy` | Seen (batch 4) |
| Gathering progress | `gather.rs` | (vein + F) | Unseen |

## Staff and tools (not shown to players)

| Window | Source | Headless | Status |
|---|---|---|---|
| Admin panel: Players/Items/Bots/Tuning/Reports/Mutes/Server | `admin.rs` | `--say /admin --admin-tab T` (staff account in data/admins.txt) | Seen (batch 4): gold buttons now +1K/+10K/+100K |
| Bug report | `report.rs` | `--report` | Unseen |
| lotl-dev pages | `crates/dev` | `lotl-dev --headless --page` | Out of scope (dev tool) |

## Coverage

Baseline 2026-12-16: about 60 screens/states listed, 19 rendered, 6 changed and re-rendered.

PRR-005 readiness audit 2026-12-19: 47 screens/states rendered at up to six sizes with stress
fixtures (largest gold, full pack and 420-slot bank, longest names, empty states, refusals,
reconnect, trade window). See [readiness-audit-2026-12-19.md](readiness-audit-2026-12-19.md).
Still unrendered: Admin with a staff account, Record pages, Graveyard with entries,
layout editor, Waystone hover, boss bar and restart countdown.
