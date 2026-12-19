# Client UI readiness audit, 2026-12-19 (PRR-005)

Austin's directive 2026-12-19, section 5 ([../readiness/directive-2026-12-19.md](../readiness/directive-2026-12-19.md)):
audit every interface and interaction; validate resolutions, UI scales, long text, large
currency values, empty states and full inventories; reuse existing assets; no redesign.
Branch `prr-ui` from `main` 195a9a0. Defect ids `UIA-nn`, also in [UI_BACKLOG.md](UI_BACKLOG.md).
Nothing here is deployed: UI changes go live only with the reviewer's or Austin's UI OK.

## How it was checked

- Headless client against a local server (port 7901, `deploy/server.args` flags), the standard
  gallery plus a new stress set: `SERVER=127.0.0.1:7901 STRESS=1 tools/ui-gallery.sh OUT WxH`.
- New display-only fixtures (`--fixture`, never sent): `gold=N|imax|max` (gold carried and
  banked, up to the largest u64 the wire carries), `fullpack`, `fullbank` (all 420 slots, the
  longest-named gear of every rarity), `offers` (12 Market offers, 999,999 counts, i64-scale
  prices), `longnames` (16-letter names on the HUD, Friends, Clan, Ignored and character cards;
  20-letter clan name; 48-letter world name), `empty` (no friends, clan, bank or offers),
  `refuse=N` (server refusal toast N); the existing `bag` fixture now stays under the player.
  Fresh account for "no characters". Trade window with two clients (`--trade`).
- Shots: `/tmp/ui-audit/before/<size>/` (binary at 195a9a0 plus fixtures) and
  `/tmp/ui-audit/after/<size>/` (this branch). Every shot was looked at; small text in crops.

## Matrix

| Size | Canvas | Scale | Before | After |
|---|---|---|---|---|
| 1024x768 | 1024x768 | 1x | gallery + stress | create, stress set |
| 1280x720 | 1280x720 | 1x | gallery + stress | stress set |
| 1920x1080 | 1920x1080 | 1x | gallery + stress | create, stress set |
| 2560x1080 (ultrawide) | 1280x540 before, 2560x1080 after | 2x before, 1x after | HUD, Bank, Social | HUD, Bank, Pets, stress set |
| 2560x1369 (Austin) | 1280x684 | 2x | gallery + stress | gallery + stress + extra states |
| 3440x1440 (ultrawide) | 1720x720 | 2x | gallery + stress | stress set |

UI scales: the client has no UI scale setting. Its only step is the canvas halving on large
windows (2x); 1x and 2x were both covered above. See decision D3.

Screens and states: login, worlds, characters (full, long names, none), new character,
HUD (realm, hideout, Pocket Dim), Inventory (full pack, hover), Gear, Stats, Social
(Friends, Clan, Ignored: long, scrolled, empty), Esc menu, Settings (6 pages), Controls, Sound,
Rewards hub (Missions, Battle Pass, Calendar, Shop), Bank (full 420, empty, refused), Shop
(rich, refused), Market (12 offers, empty, buy setup), Forge (weapon, scrap, smelt, plans),
Workbench (gear, tools), Enchanting, Alchemy (brew, cook), Pets, Prestige, Character mode,
loot panel, item tooltips (longest names, every rarity), chat (long word), trade window,
death, event banner, reconnect, refusal toasts. 47 distinct screens/states.

## Defects

| Id | Sev | Screen, size | What was wrong | Status | Evidence |
|---|---|---|---|---|---|
| UIA-01 | S3 | World list, all | Long world name ran under Players/Ping and out of the row | Fixed aff97b9 | s01-worlds-long |
| UIA-02 | S2 | Character cards, all | 16-letter names pushed "Level - name - mode" into the next card | Fixed aff97b9 | s02-characters-long |
| UIA-03 | S2 | HUD, Shop, hub, Pets, Pass, Market, Bank | Gold past i64::MAX showed "-1"; every price unaffordable | Fixed aff97b9 | s05, s17, s18 |
| UIA-04 | S2 | Every gold label | 999B+ printed "9223372036B" | Fixed aff97b9 (K/M/B/T/Q/Qi, <=6 chars) | s04, s13, s15; `coins_stack_and_label` |
| UIA-05 | S3 | HUD sidebar | Long name ran under "Lv N Class" | Fixed aff97b9 | s07, s08 |
| UIA-06 | S2 | Friends, Clan | "and 42 more", no way to reach them | Fixed aff97b9 (`ui::side_list`) | s08b, s09; `social_lists_scroll_to_every_entry` |
| UIA-07 | S2 | Ignored | List silently stopped after 9 | Fixed aff97b9 | s10 |
| UIA-08 | S3 | Market rarity chips | Pip over the label's first letter | Fixed f81f665 (`ui::toggle_pip`) | s24-market-buy-rich |
| UIA-09 | S2 | Chat, any wrapped text | One long word crossed the view and the sidebar | Fixed f81f665 (`ui::hard_break`) | s26-chat-open; `long_words_break_inside_the_row` |
| UIA-10 | S3 | Coin stacks | "2147M" ran into the next slot (compact sidebar) | Fixed fbc55dd ("2.1B") | 2560x1080/05-hud |
| UIA-11 | S2 | Every window, 2560x1080 | Canvas halved to 540 rows; Bank/Pets/Settings ran off the bottom | Fixed fbc55dd (`canvas_shrink`) | 2560x1080/st-bank; `canvas_is_tall_enough_at_every_size` |
| UIA-12 | S4 | New character, 1x tall | Block hung from the top, half the screen empty | Fixed bbc104a | 1920x1080/04-create |
| UIA-13 | S3 | Tooltips, empty states | Control hints and how-to text (Right-click/Double-click lines, Social and character empty states, Scrap) | Fixed 3ce2582 | 41-loot, s03, s10b-s12, st-scrap |
| UIA-17 | S2 | Friends, Clan, friend on another world | Long world name ran over the friend's name and across the world view | Fixed 275f988 | 1920x1080/s08-social-long, s08c |
| UIA-14 | S4 | Calendar, Battle Pass reward cells | Count labels ("15K", "x2") overhang the 24 px icon cell by a few pixels | Fixed (NPE batch, `missions::badge_at`: inside the border and its outline) | 1280x720/15-calendar; /tmp/npe-shots/uia14-after-calendar-zoom.png; test `reward_badges_stay_inside_their_cell` |
| UIA-15 | S4 | World list | No scroll past about nine worlds (two exist) | Fixed (NPE batch): rows that fit, wheel and `ui::scroll_bar`, chosen world brought into view | /tmp/npe-shots/uia15-worlds-20-top.png, uia15-worlds-20-scrolled.png; test `the_world_list_scrolls_past_what_fits` |
| UIA-16 | S4 | Market offer cards | Counts as long integers ("583331/999999"); fit at 999,999 | Fixed (NPE batch): `trade::count_label` (exact under 10,000, then the shared short labels, "583K/999K"); the offer's detail keeps the exact count with separators | /tmp/npe-shots/uia16-market-offers.png; test `offer_counts_are_short_on_cards` |

Found 17, fixed 17, open 0 (UIA-14..16 fixed in the NPE batch, 2026-12-19).

## Decisions for Austin

- **D1 Remaining on-screen hints.** "Press Enter to chat" in the empty chat line, "Click to
  teleport" on a reached waystone's hover, "Click again to leave/delete" on armed buttons.
  (a) Remove all; the Controls page lists them (rule-pure). (b) Keep only the chat line, shown
  until the player first chats. (c) Keep as now. Recommended: (b) for chat, keep the armed
  labels (they name the state, they do not teach).
- **D2 Gold units past billions.** Now K, M, B, T, Q, Qi (9.22Qi is the largest i64).
  Alternatives: stop at T and show "999T+"; or scientific ("9.2e18"). Only reachable by
  admin grants today.
- **D3 UI scale.** There is no UI scale setting: 1x below 1200 rows or 2048 px wide, else 2x.
  At 1920x1080 and now 2560x1080 the UI is drawn at 1x and looks small with empty sidebar space.
  (a) Keep. (b) Add a UI scale setting with integer steps only (1x/2x; pixel-exact).
  (c) Fractional 1.5x (1920x1080 would draw 1280x720), which blurs pixel art unless the art
  is redrawn. Recommended (b) then a look at 1080p.
- **D4 Character card with long names.** The class is the card's title and the character name
  sits in the small line, clipped ("WW...") when it is long. Alternative: name as the title,
  class in the small line.
- **D5 Coin stack label from a billion.** "2.1B" now (fits every slot). Keep "2147M"
  (the older stack style) only if the compact sidebar is dropped.

## Performance (headless, 2560x1369, canvas 1280x684, 900 frames)

Machine shared with a 24 h soak and two agents (load 6-10 on 4 cores), so differences under
about 5 ms are noise. p50 / p95 / p99 frame ms: realm HUD 9.0 / 19.8 / 27.6; Bank full 420
slots 7.9-8.6 / 21.4-26.8 / 25.7-37.5 against Bank empty 6.8-9.9 / 17.4-24.1 / 20.5-29.2;
Market 12 offers 5.4 / 12.0 / 15.4; Friends 50 long names 7.7 / 21.2 / 30.1; full pack with
tooltip 9.4 / 24.7 / 39.8; Battle Pass 7.6 / 22.9 / 27.5. No UI screen shows a cost above the
world it sits on; nothing to fix. A quiet-machine rerun is the next step if a budget is set.

## Gate

`JOBS=2 nice python3 tools/ci_tests.py` at 8e37ed6: exit 0, 86 test binaries built, all ok.
`cargo test --release -p lw-client` again after 275f988: 61 passed. 444 shots in
`/tmp/ui-audit/` (before 6 sizes x 56, after stress sets at 6 sizes plus re-shots).

## Tests

`coins_stack_and_label` (short_gold, short_gold_u, coin_label limits),
`social_lists_scroll_to_every_entry`, `long_words_break_inside_the_row`,
`canvas_is_tall_enough_at_every_size`.
