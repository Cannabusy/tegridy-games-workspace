# UI review checklist (reviewer's pass/fail list)

Written 2026-12-16 at Austin's request ("use the internet to figure out how competent ui designers
create the ui they create all the rules they follow... i want this to be an incredibly sleek
modern project"). It distils published practice (sources at the end) into checks the reviewer runs
on every UI batch, on screenshots at `--size 2560x1369` (game drawn at 1280x684, 2x). Charter
3.2b says what Austin wants; this list says how it is judged. The UI thread's design system
(`docs/ui/`) must define the tokens named here. A batch fails on any unchecked line in a window it
touches.

## 1. One design system, no one-offs
- [ ] **Spacing scale**: every gap, padding and margin comes from one fixed scale (for example
      2/4/8/12/16/24/32 px at 1x; neighbouring steps at least ~25% apart). No ad-hoc pixel values.
- [ ] **Type scale**: a few hand-picked sizes (title, heading, body, caption), at most two weights
      and at most two fonts (one display, one body). No other sizes anywhere.
- [ ] **Colour tokens**: 8-10 slate greys (no pure black), one primary, one "hot action" accent,
      and semantic colours (danger, success, warning, rarity colours). Rough split 60% neutral, 30%
      primary, 10% accent. No colour picked by hand in a window.
- [ ] **Components, not copies**: buttons, tabs, list rows, requirement rows, tooltips, scrollbars,
      toggles, sliders, dropdowns, close buttons, window frames are shared components. The same thing
      looks and behaves the same in every window.
- [ ] **Button sizes**: one height per button size class, fixed widths in a row or list (or
      equal widths in a group). Text and requirements never stretch a button.

## 2. Layout
- [ ] **Grid and alignment**: content sits on the window's grid; columns align; text aligns by
      baseline; labels and values line up in columns.
- [ ] **Hierarchy**: the most important thing in each window is obvious at a glance, made by
      weight and colour before size. One primary action per window, visually distinct from
      secondary and destructive actions.
- [ ] **Grouping**: related items grouped by proximity; space separates groups rather than extra
      boxes and borders.
- [ ] **Scales with content**: lists (requirements, rewards, items) handle 1 entry and 6+ entries
      without resizing buttons or the window: wrap into an icon grid or scroll.
- [ ] **No overflow, no overlap**: no text or icon crosses its box, window or another window at
      1024x768 through 2560x1369. Long text wraps, then scrolls.
- [ ] **One window at a time**; windows open centred or in a fixed home spot, never over the HUD's
      vital readouts.

## 3. HUD in a bullet-hell fight
- [ ] **Clear centre**: nothing persistent sits where the player dodges. Buffs/statuses are icons
      at or below the chat's bottom line, name and time left on hover (Austin 07:11 UTC).
- [ ] **Only what matters now**: widgets that are not needed in the moment are hidden or opt-in
      (combat timer only in combat, banners hidden during boss fights).
- [ ] **Graphic over numeric** where it reads faster (meters, cooldown sweeps, pips), with exact
      numbers on hover.
- [ ] **Balanced**: vital readouts grouped (HP/MP together), left and right sides balanced.
- [ ] **Readable over the world**: any text or icon over gameplay has a dark backing or outline;
      checked over the brightest and busiest backgrounds the game has.

## 4. Interaction
- [ ] **Five states** for every interactive control: default, hover, pressed, focused, disabled.
      Hover changes brightness slightly without moving layout; disabled is dimmed (about 40-50%
      opacity) and says why on hover.
- [ ] **Tooltips** on every icon-only control and item; same style and delay everywhere; never cut
      off by the screen edge.
- [ ] **Feedback**: every click does something visible (pressed state, sound, result); costly or
      destructive actions confirm (scrap, sell, prestige).
- [ ] **Fewer entry points**: related screens share one window with tabs (pass, calendar, missions,
      shop in one hub behind a small icon button). The Esc menu holds only game/system items.

## 5. Accessibility and legibility
- [ ] **Contrast**: body text at least 4.5:1 against its background (large text and inactive text
      3:1), measured against the lowest-contrast part of what is behind it.
- [ ] **Not colour alone**: rarity, requirement met/missing, friend/enemy also carry an icon,
      shape or label (tick/cross, border style).
- [ ] **Minimum text size**: nothing smaller than the caption size of the type scale at Austin's
      window; no text baked into images.
- [ ] **Settings** (professional standard): categories in a left rail or tabs (Graphics, Audio,
      Controls, Interface, Accessibility, Gameplay); every row label left, control right, aligned;
      consistent sliders/toggles/dropdowns; defaults and reset per category; changes apply with a
      clear Apply/Revert where needed; key rebinding with conflict warnings.

## 6. Evidence the reviewer needs
- [ ] Screenshots at 2560x1369 (and 1024x768 for fit) of every touched window, in its normal,
      empty, full and hover states.
- [ ] A design-system page in `docs/ui/` listing the tokens and components, with any window not
      yet migrated listed as open.
- [ ] No gameplay value changed by UI work (prices, recipes, drops).

## Sources
- [Xbox Accessibility Guideline 102: Contrast](https://learn.microsoft.com/en-us/gaming/accessibility/xbox-accessibility-guidelines/102)
- [7 obvious beginner mistakes with your game's HUD (UI/UX art director)](https://medium.com/design-bootcamp/7-obvious-beginner-mistakes-with-your-games-hud-from-a-ui-ux-art-director-d852e255184a)
- [Refactoring UI notes (spacing/type scales, hierarchy, states)](https://rjseymour66.github.io/webdev/refactoring-ui/)
- [Unity: video game UI/UX basics](https://unity.com/blog/video-game-ui-ux-basics)
- [Unity editor design system UX checklist](https://unityeditordesignsystem.unity.com/foundations/ux-checklist)
- [Game Developer: game UI design](https://gamedeveloper.com/design/game-ui-design)
