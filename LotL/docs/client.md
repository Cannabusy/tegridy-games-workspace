# The client: screens, rendering, art and sound

Checked against the code on 2026-12-12 (audit at `8fd6b42`, final pass at protocol 39). Austin's UI and art rules are in
[vision-and-rules.md](vision-and-rules.md#art-ui-and-sound); read them before UI work.

## Platform

- The window is **Windows only** (Win32 declared by hand, `crates/draw/src/platform/win32.rs`).
  Other systems run the client **headless** only (it plays itself and saves screenshots).
- The renderer is **software** (CPU, `crates/draw/src/gfx.rs`): run-length sprites, shapes,
  bitmap fonts (`assets/font-*.bin`). Pixel art is kept at whole-pixel multiples and scaled
  as drawn, so zoom costs nothing. A GPU renderer would replace `crates/draw` only.
- Content is read through `lw_shared::pak::{read, read_to_string, read_dir, is_file, is_dir}`,
  which use `content.pak` on players' installs and fall back to the `content/` folder. **Use
  these, not `std::fs`, for any new content read.**

## Modules (`crates/client/src`)

| File | What |
|---|---|
| `main.rs` | Main loop, input mapping, aim assist, music scene choice, voice announcer, headless driver |
| `front.rs` | Sign in / create account (a first launch, with no remembered username, opens on Create account: NPE-04; its name hint is `auth::NAME_RULE`, the words of the server's `valid_name`: NPE-05), world list, character select, new character |
| `crash.rs` | Panic hook and start failures into `crash.log` beside the game (64 KB, one `crash.old.log`); `lag.log` kept as `lag.old.log` at start (DIST-02) |
| `space.rs` | Space backdrop of those screens (random nebula, planets, asteroids) |
| `game.rs` | The client's world state, prediction, netcode, `Game::ally` |
| `net.rs` | WebSocket connection on its own thread |
| `render.rs` | Ground under a turning camera, characters, monsters, bullets (sorted by ground position), bubbles, health bars |
| `ui.rs` | Sidebar HUD, tabs, class cards, Esc menu and Settings, drag and drop |
| `skin.rs` | Nine-slice dark-slate frames for panels, slots, buttons, bars |
| `textbox.rs` | Wrapping, scrolling text areas (use for any long window text) |
| (shared UI parts) | `ui::button`, `ui::toggle`, `ui::requirements`/`Need`, `ui::clip_text`: see [ui/UI_DESIGN_SYSTEM.md](ui/UI_DESIGN_SYSTEM.md) before adding a widget |
| `assets.rs` | Skins, shots, item icons (`icon_key`, `fit_icon`) |
| `props.rs` | Loot bags, chests, portals (`GATES`), coin piles, bursts, teleport beam |
| `gates.rs` | Portal opening/closing animations from `S_PORTALS` changes |
| `vfx.rs` | Short effects: teleport beams, sparkles, muzzle flashes, impacts |
| `decor.rs` | Scenery props per region and dungeon style (client-only, hashed by tile) |
| `trade.rs` | Pocket Dim/hideout station windows: bank, Shop, Market, purchase gold |
| `barter.rs` | Player trade window |
| `pets.rs` | Pets, incubator window |
| `workshop.rs` | Hideout crafting stations |
| `prestige.rs` | The Ascendant window |
| `chat.rs` | Chat box |
| `admin.rs`, `report.rs` | Admin panel, bug button |
| `restart.rs` | Top-of-view announcements and the restart countdown; `taken` hides the boss bar and event banner while they stand |
| `cursor.rs` | Game-drawn cursors (White/Gold/Green cross, Blue ring, Red dot, Arrow, system) |
| `audio/` | Mixer, MP3 decoder, synth placeholders, WAV, waveOut output |

## Screens and HUD

- Way in: sign in (Remember me) > world list (population, ping) > characters (8 slots, account
  gold on cards) > new character (4x2 class grid + detail panel). Main menu title has Austin's
  splash portal turning behind it.
  The world list scrolls (wheel or its bar) once more worlds exist than fit (UIA-15, 2026-12-19;
  headless `--stop worlds --fixture worlds=N`).
- **Sidebar** (`ui::SIDEBAR` 290 px, right side): framed minimap (header: place name left,
  "Elites n/90" or collapse countdown right; area name and danger ring over its corner; tiny
  icons with hover names for elites, portals, stations, friends (green figures) and clan
  members (light blue dots); every pixel samples the ground (1 px a tile by default); wheel
  zooms 0.5-4 px a tile; turns with the camera; in a realm, coloured danger edges round the
  rings, wider when zoomed out), HP/MP/XP bars, icon tabs, then the tab's content, then the 3 quick slots.
- **Tabs** (`ui::Tab`): Inventory (20-slot pack), Gear (equipment round a large character),
  Stats (portrait, XP, stat rows with explanations, prestige picks in purple), Social (Friends,
  Clan and Ignored pages). Dragging an item over a tab opens it.
- Loot underfoot opens in a panel beside the sidebar (just "Loot", no control hints).
- **Space prompts** (portals, stations, NPCs) sit at the bottom middle, 10 px from the bottom
  like the chat box (`chat::prompt_at`; beside the open chat when the middle would cover it).
  A dungeon portal's prompt ends with "Danger N" from the row's `danger` (1-20) in the minimap's
  danger colour (`ui::dungeon_prompt`, `ui::danger_col`; NPE-08, 2026-12-19).
  Status chips just above them; hovering one shows its name and one line on what it does
  (`status::ABOUT`, `ui::status_about`; GPL-07). No on-screen control hints anywhere (loot, bank, chat): they
  live in Settings > Controls, a tutorial comes later (Austin, 2026-12-13). That page lists
  every fixed key and mouse action (`ui::FIXED_KEYS`; a test checks it against `Keys::reserved`).
- **Top of the view**: one thing at a time. A server announcement (6 s) beats the restart
  countdown, which beats the boss bar and event banner; with a boss bar up the countdown shows
  6 s, steps aside, and returns for its last 10 s.
  Gold counter top-left (small, no background, "+N" floats up). Bug button top-right.
- **Waystones** (2026-12-14): a glowing crystal in the world (faded until reached, its name over
  it while you stand by it) and a tiny crystal on the minimap (bright once reached). Hover:
  name and "Danger N", then "Click to teleport", "Teleport in N s" or "Not reached yet". A
  click sends `ACT_WAYSTONE`.
- No on-screen ability bar (Austin: it covered loot). Mechanics are taught by tooltips.
- Weapon and ability tooltips (`ui::item_tip_in`) describe the viewer's own class where it can
  use the item (GPL-01: the Skull is the Death Knight's and the Necromancer's, with different
  abilities), otherwise the first class that can.
- **Danger note** (2026-12-13): crossing a danger edge shows a short note ("Danger 5") in the
  edge's colour at y 74 (under any boss bar) for 2.6 s. The **teleport cooldown** ("Teleport
  7 s" and a draining bar, protocol 102, 2026-12-14; was the Wilderness combat timer) is a small
  box in the view's top-right corner, left of the bug button, shown while the 10 s cooldown
  after a teleport runs; it flashes red when R is pressed too early.
- Item slots show `Item::tier_label()` ("T9", "UT"). Every family has its own picture for
  each top tier (Austin's from his review, Claude's picks from his asset archive 2026-12-14,
  `tools/import_tier_icons.py`); a key missing from `sprites/items/index.json` ("Sword/9")
  falls back to the T6 picture tinted per tier (`assets.rs` `HIGH_TINT`).
- **Esc menu** (compact): Resume, Settings, Shop (Purchase Gold), Battle pass, Login calendar,
  Switch character, Log out, Quit game. A Pass button sits under the gold counter.
- **One window at a time** (Austin 2026-12-13, `main.rs`, `last_windows`): station windows
  (bank, Market, Shop...), hideout stations, the Ascendant, missions/pass/calendar, pets, the
  bug report, the admin panel and the Esc menu. Opening one closes the others; an active player
  trade closes them all. Window text stays short; gold in tight spots reads 25K / 10M
  (`item::short_gold`). Market offer cards show counts the same way from 10,000 ("583K/999K", `trade::count_label`;
  UIA-16).
- **Refusal toast** (`trade.rs` `settle`): a box under the top of the view with the server's
  reason (`town::refusal_text`), 3 s. Bank, shop and Market since REV-016; hideout stations,
  the Ascendant and the Wayfinder too since QA-02 (2026-12-19). A few words each ("Station
  busy", "Not enough Iron Ingots"). Headless `--fixture refuse=N` shows code N.
- Character screen has a **Graveyard** button (the account's permadeath memorial).
- **Death screen** (`ui::death_text`, NPE-01 2026-12-19): by the character's mode. Permadeath:
  "FALLEN FOR GOOD" and level 1; Softcore: "YOU FELL", the pack is lost, worn gear and level
  stay. Headless `--fixture fallen` / `--fixture dead` shows each.
- Always check UI at `--size 2560x1369` (Austin's view is 1280x684 at 2x).

## Settings (`settings.cfg` beside the game)

Player opacity (others; default 60%), pet opacity (100%), other players' shot opacity (20%),
zoom (36), camera turn speed (150%), camera Centred / Offset ahead, hit ring (off), health bars
(self + friends), chat bubbles, chat filter, cursor and cursor size (Red dot, 50%), aim assist
(off, STAB-011; files saved before 2026-12-17 load it off), performance panel, interact key (F), quick-slot and pack key bindings, five volumes
(master 100, music 30, effects 30, interface 30, voice 35). Defaults are Austin's own settings
(2026-12-12). `lotl.cfg` keeps the last username and world; `login.dat` the masked login key.

## Rendering rules worth knowing

- Characters, props and stalls sort by where their feet touch the ground; bullets sort in among
  them, so a shot going away passes behind its shooter. Players' shots draw at chest height and
  appear past the weapon tip.
- 1 px outlines baked into every sprite (dark for players, dark red for monsters, bright red
  for enemy shots). Other players fade at the opacity setting, outline included; you, friends
  and clan members stay solid.
- Pets draw behind every character. Bosses drawn ~30% smaller with matching hit radii.
- Combat flashes: muzzle flash for guns, rings for other attacks, impact sparks where a bullet
  stops; only muzzle flashes for other players.

- **Skins are built ahead, not all at start (S55, 2026-12-15).** The window opens first with a
  "Loading..." card; the art loads in about half a second. A thread builds skins at the size
  drawn now: classes and keepers at once, each monster when it first appears in a snapshot
  (`Art::want`). Anything drawn before it is built is built then. `startup.log` beside the game
  times start, sign in, switch character and quit
  ([client-smoothness-2026-12-15.md](client-smoothness-2026-12-15.md)).
- Connecting (sign in, world pick, switch character) and making the world map run on their
  own threads; the screen keeps drawing "Connecting..." / "Entering the world...". The world
  map is kept and copied for the next entry to the same world. Quit closes the connection and
  exits at once.

## Character animation

- Rigs and skins in `content/skins.json`; sheets `content/sprites/chars/<skin>/<Clip>.png` (a row
  per facing, a column per frame). `Atlas::pose` picks the animation.
- Austin's rule: the run must play while shooting; any top half takes its timing from the
  legs. **Current state**: only the Soldier has true layered Legs/Torso halves. Every other
  class plays the plain Run turned to the aim while moving and attacking; the full Attack/Cast
  plays only standing still. `AttackRun.png` files exist but are unused. When Austin's layered
  Herosmith exports arrive, redo every class like the Soldier.
- Feet pinned on Attack/Cast (`tools/pin_feet.py`, not on idles). Herosmith sword clips spin
  the body: Knight/Paladin/Riot attacks keep the first 2 frames of `Sword_Regular_A`.
- **Class stand-ins (2026-12-14)**: the fourteen classes of 2026-12-13 wear Herosmith
  characters ("hero-*" skins, `tools/import_art.py`): Knights, Survivors and the layered Ranger
  pack (stacked into flat sheets by `tools/compose_ranger.py`). Which character each class
  wears, and where every imported file came from: [asset-mapping.md](asset-mapping.md).
  A `trim` entry in `import_art.py` cuts a spinning sword clip to its first frames.
- Herosmith export settings: 128x128 cells, 8 directions, pivot (0.5, 0.75), untrimmed grid,
  Layers on for split classes.

## Art pipeline (`tools/`)

Art comes from purchased packs (zips in the project files folder) and Austin's own pictures
(`art-src/`). Scripts turn them into `content/sprites/`:

| Script | Makes |
|---|---|
| `import_art.py --packs <dir> [--skin X]` | Character and enemy skins + `skins.json` |
| `make_props.py --src <unpacked packs> [--ui-only]` | Item icons sheet, props, UI frames, tracers, grenade icons (rewrites the props index: re-run the importers below after it) |
| `import_bags.py` | Austin's ten loot bags + pouch icon (`art-src/bags/`) |
| `import_portals.py --runes ... --overgrown ...` | Portal strips `pt-*` |
| `import_stations.py` | Hideout stations from `art-src/stations/` |
| `import_dummies.py` | Hideout training dummies ("dm-" props) from `art-src/dummies/` (craftpix training arena pack: mannequin hit sheets, archery targets) |
| `import_keeper.py <png> [hideout]` | Market/Shop keeper pictures, hideout bunker |
| `import_tab_icons.py` | Sidebar tab icons |
| `compose_ranger.py --src <ranger 64px/iso> --out <dir>` | Flat sheets from the layered Herosmith Ranger pack (look + weapon), read by `import_art.py` as "hs_ranger" |
| `make_veins.py` | Ore vein and coal seam world art (`props/veins.png`): `art-src/veins/rock.png` with the ore icon set in it |
| `import_cloak_icons.py` | Cloak T0-T8 + UT icons from `art-src/icons/cloak/` |
| `import_family_icons.py` | Axe, Hammer, Scythe, Shotgun icons and Crossbow T7-UT aliases (`PICKS`, `ALIASES`, sources in `art-src/icons/families/`) |
| `import_food_icons.py` | Real food pictures over the `food/0..5` stand-ins (after `make_food.py`) |
| `import_unique_icons.py` | Own pictures for single Untiered items, keys `def/<items.json key>` (preferred over `<Family>/UT`) |
| `import_vfx.py` | Effect art for shots (`fx/Pv*.png` + the row's `sprite`) and devices (`props/dv-<id>.png`, drawn instead of the marker; `fit` = stretched to its reach) |
| `import_tier_icons.py` | T7-T10/UT icons for the families that had none (`PICKS`, sources in `art-src/icons/tiers/`) |
| `import_pets.py --packs <dir>` | Pet sprites (reads the 73k-file mega pack zip directly) |
| `import_decor.py` | Scenery props per region and dungeon style |
| `import_space.py` | Login backdrop planets and asteroids |
| `make_stations.py`, `make_title_portal.py`, `make_weapon_tints.py`, `make_icon.py` | Voxel anvil/portal, title portal, weapon-tier shot tints, app icon (`lotl.ico`/`.res`) |
| `make_split.py`, `make_runshoot.py`, `pin_feet.py` | Legs/torso split, baked run-attack (unused), feet pinning |
| `bake_font.py` | Fonts to `assets/font-*.bin` |

Still painted in code (no art yet): quiver, bolt case, baton icons; robe armour unused.

## Sound and music (`crates/client/src/audio/`)

- No crates or system codecs: own MP3 decoder (from minimp3), mixer to 16-bit stereo 48 kHz,
  one winmm `waveOut` stream. Never go back to MCI (it played nothing on Austin's PC).
  Headless and non-Windows builds are silent.
- Music, three kinds (`content/music/music.cfg`; Austin's set of 2026-12-18 replaced all older
  tracks): **loop** (Loop1-8: menus, character select, Pocket Dim, hideout, realms; one random
  track that repeats until you change place, a new pick per change, regions of a realm keep it),
  **dungeon** (Dungeon, Dungeon2-5: random track on entering, then the rest of a shuffled
  playlist as each ends, `Track::then`; the Abyss too), **event** (EventBoss/EventBoss2, only
  within 25 tiles of the world event's boss, `audio::BOSS_NEAR`; swapped per season). Elite and
  boss fight music no longer exists. Never the same track twice in a row per place. Equal-power
  crossfades; music dips to 40% under voice lines. A track with a playlist behind it stops at its
  end (`Stream::wraps`) and the mixer starts the next; without one it loops. A test fails if a
  file in `content/music` is not played by `music.cfg`.
- Effects: only **your own** attack and ability sounds, drinks (`potion.wav`, a sip on a quick-slot
  potion or an elixir) and UI clicks. Placeholders are made by
  code (`synth.rs`); `content/sounds/<name>.wav` replaces one. Paladin, Archer and Hunter use the
  Riot Officer's sounds.
- Voice lines (`content/sounds/voice/`): NewAccountIntro (new account, once in Pocket Dim; cut
  if they leave within 17 s), 10/30/60/80 ElitesKilled, RealmClose, AbyssEntry, AbyssBossKilled.
- Debug: `sound.log` beside the exe; `LOTL_SOUND_WAV=file` renders what the mixer would play.


**Build string (DIST-05, 2026-12-19).** The sign-in screen shows `Build <7-char commit>` (release builds, `LOTL_BUILD`) or `dev build` in its bottom-right corner (`front::build_label`), so testers can name their build in bug reports.
