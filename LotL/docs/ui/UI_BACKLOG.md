# UI backlog (issue ledger)

Stable ids `UX-nnn` (the register's `UI-nnn` rows are separate), never reused or silently dropped. Status: Open, In progress, Fixed (with
evidence), Unverified (changed, not yet seen in a render), Deferred, Blocked, Decision
(needs Austin), Not mine (tracked here, owned elsewhere). Severity: S1 blocks use, S2 wrong
or unreadable, S3 inconsistent, S4 polish. Screenshots referenced as `previews/ui-overhaul/...`
are in the project files folder.

## Open and in progress

| Id | Sev | Screen | Problem (repro) | Root cause | Acceptance | Status | Commit / evidence |
|---|---|---|---|---|---|---|---|
| UX-001 | S2 | New character | Class description runs into the weapon row and the grid runs off both edges at 1024x768 (`--stop create --class 15 --size 1024x768`) | Description wrapped without a bound at y+58 while rows sat at fixed y+116; card width clamped at 90 px whatever the window | Description in its own 3-line scrolling box; ability text wraps 2 lines then scrolls; grid and panel inside the window from 1024 px up | Fixed | this batch; `class_screen_fits_every_supported_width`; previews/ui-overhaul/create-*.png |
| UX-002 | S2 | Forge, Workbench, Enchanting, Alchemy, station upgrades | Costs packed into button labels ("Craft - 4 Herb, 12 Ore ..."), no owned counts, nothing says what is missing | No requirements component | `ui::Need` + `ui::requirements` (rows: icon, name, owned/required, tick/cross, green/red) and `ui::needs_inline` for list rows; buttons say only the verb; disabled actions name what is missing | In progress: every Hideout station done and rendered (forge raise, enchant, bench craft + pack space, tools, brew, cook with fish/coal, smelt with ore/coal owned, plans, upgrades). Left: Shop/Market buy (UX-013) | this batch; `requirement_rows`; previews/ui-overhaul/station-*.png |
| UX-003 | S3 | Mode choice, admin tabs, station tabs | Selected state shown as "[Label]" brackets or a disabled-looking button with an outline | No selected-state control | `ui::toggle`: lit frame + accent foot bar, readable without colour | Fixed for those three; other tab rows to migrate in UX-006 | this batch |
| UX-004 | S2 | Forge > Scrap | One click destroys the item | No confirm | First press arms ("Confirm scrap", red edge, "Press again to destroy it."), second sends; re-picking disarms | Unverified (armed state not rendered: needs gear in the test pack) | this batch |
| UX-005 | S3 | client-wide | Four `wrap` functions (chat, missions, pets, report), three `inside`, two `clock` | Helpers grown per file | One of each in `ui`/`textbox`; others call it | Open (Phase 2) | |
| UX-006 | S3 | every window | Four window chromes: Esc menu (centred title, no close), trade windows (title left + X), workshop (colour strip, hand-drawn fill), `missions::frame` | No shared window shell | One `PanelShell` (title bar + close, optional tabs, bounded scroll content, footer with one primary action); migrate one complex screen first (Market) | Open (Phase 2) | |
| UX-007 | S3 | Class panel, Stats tab | "reach 4.4tiles": the space after a decimal number is missing in the small font | Font advance for space after '.'/digits (to confirm in `draw/src/gfx.rs` `text`) | Spaces render everywhere | Open | create-15-2560x1369.png |
| UX-008 | S4 | New character at 1024 px | Long class names cut ("Necroma...") on 76 px cards | Card width at minimum | Acceptable at the minimum width; tooltip or smaller font if Austin wants | Open | create-15-1024x768.png |
| UX-009 | S2 | Purchase Gold (Esc > Shop) | "Most popular" and "Best value" badges on packs | Marketing labels with no data behind them | Skill rule: no fabricated urgency or value claims | Fixed: Austin chose "Remove both badges" (2026-12-16 06:37 UTC); `town::GOLD_PACKS` badges emptied, the ribbon code stays for real data later | menu-shop-no-badges.png |
| UX-010 | S4 | tooling | No headless stop on the sign-in screen (station sub-tabs already have `--station smelt|plans|tools|cook`) | Missing flags | `--stop login`, `--station forge:smelt` style sub-tab flags | Open | |
| UX-011 | S3 | every scrolling text box | Text boxes scroll by wheel only; no drag on the bar, no keys | `textbox.rs` scope | Drag the thumb; keep wheel routing | Open (Phase 2 ScrollRegion) | |
| UX-012 | S4 | Workshop windows | Fixed 480x440 with fixed row positions leaves dead space on simple tabs | Absolute layout | Flow layout inside the shell (UX-006) | Open | |
| UX-013 | S2 | Market, Shop, Bank | Not yet audited: buy/sell confirmation, quantity stepper, tax and net proceeds, guide vs executed price, pending state | - | Audit against the skill's transaction rules | Open (Phase 3) | market-slots.png |
| UX-015 | S3 | NPC Shop | Item cards are tiny 30 px icons with a price under them in a mostly empty window; nothing until "Click an item to choose it." | Grid sized for few items, no card component | Shared item card (icon, name, price with coin), detail with quantity stepper and total, per the structural references (UI_REFERENCES.md) | Open (Phase 3) | station-shop.png |
| UX-014 | S3 | Missions, Pass, Calendar, Pets, Prestige, Insurance, Record, Trade, Chat, Admin, Login, Death, Loading | Not yet rendered in this phase | - | Render each, log defects | Open (Phase 3) | see UI_INVENTORY |

## Not mine (tracked here, owned elsewhere)

| Id | What | Owner thread | Status |
|---|---|---|---|
| UX-101 | Grenade and every class ability: thrown objects must be real sprites, telegraphs stay. The FX thread's matrix test already fails on a thrown object drawn as a plain circle; Frag Grenade uses `dv-frag-grenade.png`. Matrix: 88 abilities, 40 PLACEHOLDER, 90 PROCEDURAL stages ([../fx-coverage-matrix.md](../fx-coverage-matrix.md)). UI side: confirm in a live render | Replace ability shapes with real sprites (`lotl-techart`); REV-001 | Verify in render (Phase 1) |
| UX-102 | Enemy statuses (Slowed, Cursed, Weak, Exposed ...) not shown: not on the wire (protocol 121) | Rebuild classes and gear / server | Open there (FX-002) |
| UX-103 | Requirement rows read recipe costs from `lw_shared::workshop` in the client. If a recipe candidate is switched on by a server flag only (deploy/server.args), the client would show the old costs. Recipe candidates were returned in REV-002, so nothing is wrong today; before any recipe candidate goes on, the server must send the active costs (or the flag) to the client | Reconcile progression, loot and crafting economy / server | Done (REV-002 follow-up): the server sends `EconConfig::craft_bits` in `S_WORKSHOP`; the rows read `g.workshop.econ.forge_cost/bench/station/blueprint/scrap_back` |
| GP-1 | Legendary/Divine drops too common in D1-D10 | Reconcile progression, loot and crafting economy | Protected: no UI change to values |
| GP-2 | Early loot valuations over 200M in five minutes | same | Protected |
| GP-3 | Hideout Divine upgrades too easy | same | Protected |
| GP-4 | Ore yield target 999 in at least 2-3 hours | same | Protected |
| GP-5 | New ore/bar/refining not integrated into upgrade/crafting recipes | same | Protected. The requirement rows read `lw_shared::workshop` costs directly, so retuned recipes show automatically |

## Closed

(none yet; a row moves here only with its commit and screenshot)
