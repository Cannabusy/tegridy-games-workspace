# LotL - Land of the Lost

A top-down 2D bullet-hell MMO whose worlds are always full: residents (AI characters that
play by the same rules and through the same inputs as people) fill every seat, and one steps
aside whenever a player logs in.

This repository is the engine: an authoritative world server, a native game client, a separate
editor, a load tester, and the deterministic kernel they share. What makes it one game rather
than another (enemies, bosses, shots, how things look, dungeons) is not in the code: it is the
`content/` folder, which the editor writes and the server and client read.

## Run it

Needs Rust 1.84 or newer (https://rustup.rs). Nothing else: the game downloads no crates
(the launcher in `launcher/` is the one part that does).

| File | What it does |
|---|---|
| `run.bat` | Builds and starts the server (World 1, 150 residents, free gold packs for testing) and the other worlds in `worlds.cfg`. Leave it open |
| `build.bat` | Builds the client into `dist\`: `LotL.exe` and a copy of `content\` |
| `play.bat` | Builds the client (so it always matches) and opens it |
| `editor.bat` | Builds and opens the editor on `content\`. Needs no server |
| `dev.bat` | Builds and opens the dev client: sign in as an admin and change a running world live (docs/dev-client.md) |
| `bots.bat` | Load test: 200 bot players for a minute. `bots.bat --count 1000` for more |
| `package.bat` | Builds the Windows package: `release\LotL\` and `release\LotL-windows.zip` (see below) |

http://localhost:7777/status shows the server's numbers while it runs.

On any system:

```
cargo run --release --bin server -- --seats 150 --mature --free-gold
cargo run --release --bin lotl                             # the client (window: Windows only)
cargo run --release --bin lotl -- --headless --user A --pass secret1 --frames 900 --shot frame.png
cargo run --release --bin bots -- --count 500              # load test with a verdict
cargo run --release --bin lotl-editor                      # the editor (window: Windows only)
cargo test --release                                       # rules, content, protocol, save and decoder tests
cargo run --release --bin worldd -- bench                  # kernel-only tick cost
```

Players get the game through the **LotL Launcher**, which installs and updates it from the
test server; releases go out with the GitHub Actions workflow "LotL release". See
[docs/operations.md](docs/operations.md).

### The Windows package, and Git

The `.exe` files are build output, so Git does not keep them (`.gitignore` leaves out
`target/`, `dist/`, `release/`, every `.exe` and zip, and local saves and settings). Make them
whenever you need them:

- **On Windows:** `package.bat`. It builds the server, the game and the editor and puts them in
  `release\LotL\` with `content\`, `web\`, `worlds.cfg` and the launchers `1 Start server.bat`,
  `2 Play.bat` and `3 Editor.bat`, then zips that folder as `release\LotL-windows.zip`.
- **On Linux:** `./package.sh` makes the same package by cross-compiling (needs, once,
  `rustup target add x86_64-pc-windows-gnu` and `sudo apt-get install gcc-mingw-w64-x86-64 zip`).

The launchers live in `packaging/windows/`; edit them there. `.gitattributes` keeps `.bat`
files in Windows line endings.

## The game

Sign in, pick a world and one of eight classes (Paladin, Knight, Soldier, Archer, Gunslinger,
Death Knight, Hunter, Riot Officer). You arrive in **Pocket Dim**, the safe hub with the
Market, the Shop, the Ascendant and the way to your private **hideout** (bank, pets, crafting
stations). Its portals lead to generated **realms** of ten danger rings and ten regions, full
of monsters, boss lairs and dungeon portals; kill 90 elites and the realm collapses into the
Abyss. Residents (AI characters) live in every world as players do.

The full, current description of every system is in **[docs/](docs/README.md)**: start there.
Controls are in [docs/gameplay.md](docs/gameplay.md#controls-defaults).

### Stats

The eight stats and their formulas follow RotMG's (internal reference only). They live in
`crates/shared/src/class.rs`, which the server and the client both compile.

| Stat | Effect |
|---|---|
| HP, MP | Maximum health and mana |
| ATT | Weapon damage x (0.5 + ATT / 50). Abilities ignore it |
| DEF | 1 damage off a hit per point, never more than 90% of the hit |
| SPD | 4 + 5.6 x SPD / 75 tiles a second |
| DEX | 1.5 + 6.5 x DEX / 75 attacks a second, times the weapon's rate of fire |
| VIT | 2 + 0.2407 x VIT health a second |
| WIS | 0.5 + 0.12 x WIS mana a second; past 50, abilities gain 1% a point |

## How movement stays in sync

The client sends exactly one numbered input per 30 Hz tick. The server applies each once, in
order, one per tick, and every snapshot says which input it has reached and where that left
you. The client moves you with the same `terrain::walk_step` function the server runs, and on each
snapshot replays the inputs the server has not reached yet. Same code, same fixed-point math,
same answer: your character is computed, never eased toward a guess. The performance panel
counts every time the two disagree.

Three timelines share a frame: you are drawn in the present; hostile bullets are drawn for the
tick your newest input lands on (a bullet is a pure function of its volley and the tick, so
this is exact); everyone else is drawn about a tenth of a second in the past, between two
positions the server actually sent.

## The content pack

```
content/shots.json     every projectile: speed, life, size, path, shape, colour, optional sprite
content/enemies.json   every enemy and boss (89): skin, health, loot theme, phases of movement and attacks
content/skins.json     rigs (how a family of sprite sheets is laid out) and skins (layers on a rig)
content/world.json     the ten ring tiers, the regions (enemies + lair boss), the dungeons (tier,
                       style, portal theme, boss), weapon looks (weapon_fx), and "pois": prefab places
content/sprites/       chars/, fx/, items/, props/, pets/, decor/, ui/, space/
content/music/         Austin's tracks and music.cfg (which track plays where)
content/sounds/        sound effects and voice lines
```

The art is made from the purchased packs and Austin's own pictures by the scripts in `tools/`
(see [docs/client.md](docs/client.md#art-pipeline-tools)); `tools/import_art.py --packs DIR`
builds the character and enemy skins straight from the pack zips (needs Python, Pillow, numpy).

Entries name each other by id (`"shot": "bile"`). A pack is checked when it is read: a server
given a pack with a mistake in it says which file and which entry, and does not start. The
server sends a hash of the pack's rules in its welcome, and a client holding different rules
is told so on the login screen instead of being let in to disagree with the server.

A place's rows use one letter a tile: `.` keep the ground, `#` wall, `=` road, `c` concrete,
`d` dirt, `g` grass, `f` forest, `s` sand, `w` shallow water, `r` stone, `M` a monster camp.

Still code, not content: the classes, items and their names, enchantments, regions' ground.

## The editor

`editor.bat`. A separate program: it has no network code, cannot reach a running server, and
neither the server nor the client has anything that listens for one. What it makes reaches a
game only as files a server reads when it starts. There is no developer mode to find in the
client, because none of this is in it.

- **Enemies.** Name, skin, health, hit size, how far it notices you; then phases (each starts
  below a share of health and has its own movement) and each phase's attacks: which shot, how
  many, how spread, how often, with what delay, aimed at the target or spinning.
- **Shots.** Speed, life, size, shape, colour, piercing, and the path: straight, wave,
  boomerang, speeding up or slowing, curving.
- **Skins.** Layers on a rig, bottom first, each a folder of sheets with a tint: a body, legs,
  a shirt, hair, a weapon. Grey art takes its colour from the tint. A skin can also swap which
  clip plays for a role (a shambler walks where a runner runs).
- **Rigs.** Cell size, where the feet are, how many facings and which way they run, how many
  of its pixels make a tile, its clips, and which clip plays for each role (idle, run, attack,
  die and so on). "Read the folder" makes a clip for every sheet in a folder and guesses the roles.
- **Places.** Points of interest for the realm generator: name, the danger rings it may stand
  in (the scorched outer rings start at ring 9), how many to place, its size, and its tiles, painted on the stage
  with the game's own ground (left button paints with the brush, right button clears back to
  whatever ground it lands on). Paint monster camps with the "Monster camp" brush.

The Enemies and Shots tabs have **the arena** beside them: a private world on the real
simulation kernel, in the editor's own process. You fight in it (WASD, mouse, Space), spawn the
selected enemy (right button, or "Fight it"), pause, step one tick at a time, run at a quarter
to four times speed, force a boss into any phase, show hit sizes, and choose whether you can
die. Edits take effect on the next tick. It shows how often you were hit and for how much.

The Skins and Rigs tabs have **the preview**: the skin, large, playing the chosen clip and
turning to face the mouse; every facing in a row beneath; a cross where its feet are and a box
one tile across. The wheel zooms. A sheet that is the wrong size for its rig is named in red.

A pack that is not valid (a phase out of order, an id used twice) cannot be saved, and while
it is not valid the arena keeps running the last version that was. Ctrl+S saves. Then restart
`run.bat` and run `play.bat`: both read the folder as it is now.

### Bringing art in

1. Put a folder of sheets under `content/sprites/`. Each sheet is one clip: a row for each
   facing, a column for each frame, every cell the same size.
2. In the editor press "Reload art". On the Rigs tab make a rig (or copy one), set the cell
   size and facings, open Clips and "Read the folder".
3. On the Skins tab make a skin on that rig and add the folder as a layer. Set the feet and
   the size by eye against the cross and the tile box.
4. Give the skin to an enemy on the Enemies tab.

**The packs.** `tools/import_art.py` does all of this for the SmallScaleInt packs (character,
enemy, orc and goblin, demon and animal packs, and the projectile packs) and the isometric
tileset: add a line to its `CHARS` table for another creature and run it.

**One skin at a time.** `python tools/import_art.py --packs D:/art --skin class-soldier`
rebuilds only that skin and keeps the rest of `skins.json`. Then run `tools/make_split.py`
for it (see its header) to remake its legs/torso split.

**HeroSmith.** Export 128 x 128 cells, 8 directions, pivot (0.5, 0.75), uniform untrimmed
grid, PNG with alpha, scale 1. Turn Layers on so the class can shoot on the run with separate legs and torso (see `docs/client.md`). Clips worth exporting for each
character: idle, walk, jog, jog backward, strafe left and right, one attack per weapon kind, a
cast, a hit, a death.

## Layout

```
crates/shared     rules both sides run, and the content pack's reader and writer
crates/kernel     the deterministic world: rules, Market, trades, pets, stations, residents, seats
crates/protocol   the wire format and WebSocket framing
crates/server     kernel thread, replication frames, network workers, saves, accounts, social, admin
crates/draw       the window, the software renderer, the sprite atlas: shared by client and editor
crates/client     the game client: netcode, prediction, screens, audio
crates/editor     the editor: inspectors, the arena, the preview. No network code
crates/bots       load test: bot players that are real protocol clients
crates/worldd     kernel benchmarks, soak and determinism checks
launcher/         LotL Launcher, the signed update manifest and the lotl-release tool (own workspace)
content/          the content pack
art-src/          Austin's own source pictures (stations, bags, ...)
assets/           baked fonts, the app icon
tools/            Python scripts that turn art packs into content/sprites
deploy/           setup-vps.sh: one-time setup of the test server
packaging/        the Windows package's launchers
docs/             the full documentation: start at docs/README.md
HANDOFF.md        the dated change log of every round of work
```

The client links the shared rules, the protocol and the drawing crate: not the kernel, and
not one line of the editor. The editor links the kernel and the drawing crate: not the
protocol, and not one line of the server.

## Saves and updates

Accounts are in `data/users.tsv`; each account's characters are one file,
`data/characters/<account>.tsv`, one character per line as tab-separated `key=value` fields,
shared by every world on the machine. Updates are meant to leave saves intact:

- A field a build does not know is kept and written back, so a save survives being opened by
  an older or newer server.
- A missing field takes its default, so adding a field needs no migration.
- An older format is converted on load, and the original kept beside it. A line that cannot
  be read is reported and skipped, never guessed at.
- An item is saved as its id. Ids are never renumbered or reused: new items take new ids
  (`crates/shared/src/item.rs`, pinned by test).

More in [docs/architecture.md](docs/architecture.md#saving).
