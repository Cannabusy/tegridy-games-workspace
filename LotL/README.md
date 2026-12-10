# Livingworld

A top-down 2D bullet-hell MMO whose worlds are always full: residents (AI characters that
play by the same rules and through the same inputs as people) fill every seat, and one steps
aside whenever a player logs in.

This repository is the engine: an authoritative world server, a native game client, a separate
editor, a load tester, and the deterministic kernel they share. What makes it one game rather
than another (enemies, bosses, shots, how things look, dungeons) is not in the code: it is the
`content/` folder, which the editor writes and the server and client read.

## Run it

Needs Rust 1.84 or newer (https://rustup.rs). Nothing else: no crates are downloaded.

| File | What it does |
|---|---|
| `run.bat` | Builds and starts the server: 1,500 seats, a new realm each start. Leave it open |
| `build.bat` | Builds the client into `dist\`: `LivingWorld.exe` and a copy of `content\` |
| `play.bat` | Builds the client (so it always matches) and opens it |
| `editor.bat` | Builds and opens the editor on `content\`. Needs no server |
| `bots.bat` | Load test: 200 bot players for a minute. `bots.bat --count 1000` for more |
| `package.bat` | Builds the Windows package: `release\LivingWorld\` and `release\LivingWorld-windows.zip` (see below) |

`run.bat --seats 3000 --mature` runs a bigger world. http://localhost:7777 shows the server's
numbers while it runs.

On any system:

```
cargo run --release --bin server -- --seats 1500 --mature
cargo run --release --bin livingworld                      # the client (window: Windows only, for now)
cargo run --release --bin livingworld -- --headless --frames 900 --shot frame.png
cargo run --release --bin bots -- --count 500              # load test with a verdict
cargo run --release --bin livingworld-editor               # the editor (window: Windows only, for now)
cargo test --release                                       # rules, content, protocol, save and decoder tests
cargo run --release --bin worldd -- bench                  # kernel-only tick cost, 300 to 4,800 seats
```

### The Windows package, and Git

The `.exe` files are build output, so Git does not keep them (`.gitignore` leaves out
`target/`, `dist/`, `release/`, every `.exe` and zip, and local saves and settings). Make them
whenever you need them:

- **On Windows:** `package.bat`. It builds the server, the game and the editor and puts them in
  `release\LivingWorld\` with `content\`, `web\` and the launchers `1 Start server.bat`,
  `2 Play.bat` and `3 Editor.bat`, then zips that folder as `release\LivingWorld-windows.zip`
  to send to someone.
- **On Linux:** `./package.sh` makes the same package by cross-compiling (needs, once,
  `rustup target add x86_64-pc-windows-gnu` and `sudo apt-get install gcc-mingw-w64-x86-64 zip`).

The launchers live in `packaging/windows/`; edit them there. `.gitattributes` keeps `.bat`
files in Windows line endings.

## How to play

Pick a name and a class. A name and a class together are one character, saved in
`data/accounts.tsv` every 20 seconds, so one name can play all four.

| Key | Does |
|---|---|
| W A S D | Move (relative to the screen, whichever way the camera is turned) |
| Q / E | Turn the camera. Z sets it straight |
| Mouse | Aim |
| Left button (hold), or T to toggle | Attack |
| Space | Step through the portal you are standing at; anywhere else, the class ability |
| Right button | Class ability (costs MP), always |
| R | Return to the lobby, at once; in the Wilderness, only 10 s after your last fight (a countdown shows) |
| F | Drink a potion |
| Wheel | Zoom |
| F3 | Show or hide the performance panel |
| Esc | The menu: Resume, Settings, Shop (coming soon), Switch character, Log out, Quit |

**The lobby and the realm.** You start in the lobby, the one safe place. Its portal leads to
the realm, which is generated from a new seed every time the server starts: the coastline,
the biomes, the ponds, where every camp, boss lair and standing portal is. The client is sent
the seed, not the map, and generates the same realm with the same code. `run.bat --seed 7`
(any number) brings a particular realm back. Dying, or R, returns you to the lobby.

**The map.** The ground is painted in code (`crates/draw/src/ground.rs`): one seamless noise
texture per kind of ground, and where kinds meet the renderer blends them along a wandering
line. Walls and dungeon floors keep hard edges. Points of interest (ruins made in the
editor's Places tab, kept in `world.json`) are scattered over the realm, each in the danger
rings its prefab allows, and roads run from the landing glade out to every one of them,
branching like a tree. A place can hold monster camps, filled with creatures of the ring it
lands in. The HUD shows the place or ground you stand on and its danger ring, 1 to 5.

**The Wilderness.** Danger rises in five rings out from the middle. Where the fifth ring
starts, a red band of earth crosses the land: the Wilderness Ditch. Past it is the
Wilderness: the deadliest camps and the top dungeons' portals. There is no
player-versus-player combat (it is switched off with `PVP_ENABLED` in
`crates/shared/src/class.rs`; the one-on-one lock and gold drop are still in the code). What
the Wilderness keeps is the teleport rule: after you hit a monster or are hit, R cannot take
you home for 10 seconds. A banner at the top says you are in the Wilderness and counts down
the seconds until you can teleport, with a bar; pressing R too early says how long is left.

**Nothing blocks you in the realm.** Only the sea (the edge of the world) and dungeon walls
stop movement. Prefab ruins that used to have walls stamp them as stone ground, so players,
residents and monsters can no longer get stuck on them. Shallow water still slows you.

**Fighting.** Camps get tougher the further they are from the landing glade. What lives in a
camp depends on the ground: sand, snow and swamp have their own creatures. Some rings on the
ground are a boss's lair: bosses have three phases, each with its own attacks, and their
health bar across the top of the screen marks where the phases change.

**Equipment.** Four worn slots (weapon, ability, armour, ring) and eight pack slots, as in
RotMG. Monsters sometimes drop gear in a bag only you can see; bosses always do. Drag items
between slots, drag one onto the world to drop it, double-click to wear, take or use. Gear
comes in tiers 0 to 6: a weapon tier is +35% damage, an ability tier +20% power, armour and
rings add stats. Each class wears its own weapon, ability item and armour.

**Dungeons.** A dungeon is an instance of its own behind a portal that does not last: it is
not part of the realm, does not show on the realm's map, and nothing in it can be seen or hit
from outside. Each opening generates a new cave from a new seed. An instance holds 50 players;
its portal shows how many are inside and turns the fifty-first away. The way out is the
portal at the entrance, which puts you back where the portal you came through stood (for a
dungeon found in the world, that is its entrance). When an instance closes, anyone still
inside is put back the same way. There are
three ways one appears, set per dungeon in `content/world.json`: some monsters
rarely leave a portal to their dungeon where they die (40 s), the realm's seed places
standing portals that reopen (120 s), and using a key opens one where you stand (60 s). Every
new character starts with one key. Inside are that dungeon's monsters and its boss; it closes
40 s after the boss dies, when it is abandoned, or after 10 minutes.

## Stats and classes

The eight stats and their formulas are the ones Realm of the Mad God uses. They live in one
file, `crates/shared/src/class.rs`, which the server and the client both compile.

| Stat | Effect |
|---|---|
| HP, MP | Maximum health and mana |
| ATT | Weapon damage x (0.5 + ATT / 50). Abilities ignore it |
| DEF | 1 damage off a hit per point, never more than 90% of the hit |
| SPD | 4 + 5.6 x SPD / 75 tiles a second |
| DEX | 1.5 + 6.5 x DEX / 75 attacks a second, times the weapon's rate of fire |
| VIT | 2 + 0.2407 x VIT health a second |
| WIS | 0.5 + 0.12 x WIS mana a second; past 50, abilities gain 1% a point |

| Class | Weapon and its shot | Ability item |
|---|---|---|
| Priest | Wand: one fast long-range bolt | Tome, Mend: heals you and allies nearby |
| Knight | Sword: one heavy short-range slash | Shield, Shield Bash: a cone that stuns |
| Soldier | Rifle: one fast, long, rapid-fire round | Grenade, Frag Grenade: a ring of shards where you aim |
| Archer | Bow: three arrows that pierce | Quiver, Longshot: one heavy piercing arrow |

Every weapon, ability and enemy attack names a shot type from the content pack
(`content/shots.json`): speed, life, size, shape, colour and path. Paths are straight, weaving,
boomerang, speeding up or slowing down, and curving. Enemies and bosses are content too
(`content/enemies.json`): phases by health, each with a way of moving and a list of attacks.
Both are made in the editor.

Stats grow by a seeded roll each level to level 20, so a character's stats are a pure function
of class, seed and level. Levelling is fast: `xp_need` and `xp_per_kill` in
`crates/kernel/src/config.rs` (about 10 easy kills to level 5).

Playable now: Knight, Soldier and Archer. The Soldier took the Wizard's class slot (id 2);
the Priest (id 0) is kept in code but not offered.

**Shooting on the run.** Every playable class has an upper/lower split: when you attack while
moving, the legs keep running on their own clock and the upper body plays the attack on
its own, the way a 3D engine layers an upper-body animation over locomotion. The sheets are
`Legs.png` and `Torso.png` in each class's sprite folder, made by `tools/make_split.py` (from
the Herosmith layer images for the Soldier, from the finished frames for the Knight and
Archer). Moving away from where you aim plays the legs backwards.

**Hitboxes are the body.** A character's position is the middle of its body: the sprite is
drawn around it, not standing on it, so the hit circle (0.6 tiles, the faint ring around you)
covers the body instead of the feet. Monsters are drawn the same way.

**Readability.** Characters, monsters and every projectile have a one-pixel outline (enemy
shots in red). Players are drawn 45% transparent (55% opaque, changeable in Settings), with a
solid outline. Monsters keep apart instead of stacking on one spot. The class numbers, weapons and abilities are this game's own and are
still code (`crates/shared/src/class.rs`). Residents are a seeded mix of all four classes and
use abilities.

## How movement stays in sync

The client sends exactly one numbered input per 30 Hz tick. The server applies each once, in
order, one per tick, and every snapshot says which input it has reached and where that left
you. The client moves you with the same `move_step` function the server runs, and on each
snapshot replays the inputs the server has not reached yet. Same code, same fixed-point math,
same answer: your character is computed, never eased toward a guess. The performance panel
counts every time the two disagree.

Three timelines share a frame: you are drawn in the present; hostile bullets are drawn for the
tick your newest input lands on (a bullet is a pure function of its volley and the tick, so
this is exact); everyone else is drawn about a tenth of a second in the past, between two
positions the server actually sent.

## The content pack

```
content/shots.json     every projectile: speed, life, size, path, shape, colour
content/enemies.json   every enemy and boss: its skin, health, and phases of movement and attacks
content/skins.json     rigs (how a family of sprite sheets is laid out) and skins (layers on a rig)
content/world.json     what lives in each ring of the realm, the lair bosses, the dungeons, and
                       "pois": prefab places, as rows of tile letters (see the Places tab)
content/sprites/       the sheets themselves: chars/<skin>/ for characters, fx/ for projectiles
```

All of the art is made from the purchased packs by `tools/import_art.py`, straight from their
zips (needs Python, Pillow and numpy):

```
python tools/import_art.py --packs "D:/art"     # the folder holding the pack zips
```

Its tables say which pack character becomes which skin and which projectile each shot is;
change one and run it again. (The ground is no longer taken from the tileset.) A shot draws its
picture when it has a `"sprite"` (file, frames, anchor, length in tiles, fps) and its painted
shape otherwise.

Entries name each other by id (`"shot": "bile"`). A pack is checked when it is read: a server
given a pack with a mistake in it says which file and which entry, and does not start. The
server sends a hash of the pack's rules in its welcome, and a client holding different rules
is told so on the login screen instead of being let in to disagree with the server.

A different game on this engine is a different `content/` folder. The pack shipped here holds
the realm's creatures (wolves and hyenas, goblins, orcs, renegades, demons), its four lair
bosses (Old Grizzly, Orc Warlord, Renegade Commander, Demon Lord), and four more (an imp, an
arcane elemental, a bandit shooter and a boss, The Bruiser) that nothing spawns yet: they are
there to open in the editor.

A place's rows use one letter a tile: `.` keep the ground, `#` wall, `=` road, `c` concrete,
`d` dirt, `g` grass, `f` forest, `s` sand, `w` shallow water, `r` stone, `M` a monster camp.

Not content yet, still code: the player classes and their weapons, items, and biomes.
Those are next to move, when gear replaces classes.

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
  in (5 is the Wilderness), how many to place, its size, and its tiles, painted on the stage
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
grid, PNG with alpha, scale 1, as the Knight and Archer are. Clips worth exporting for each
character: idle, walk, jog, jog backward, strafe left and right, one attack per weapon kind, a
cast, a hit, a death.

## Layout

```
crates/shared     rules both sides run, and the content pack's reader and writer
crates/kernel     the deterministic world: rules, market, residents, seats. No sockets, files or clocks
crates/protocol   the wire format and WebSocket framing
crates/server     kernel thread, replication frames, network workers, saved accounts
crates/draw       the window, the software renderer, the sprite atlas: shared by client and editor
crates/client     the game client: netcode, prediction, screens. Nothing else
crates/editor     the editor: inspectors, the arena, the preview. No network code
crates/bots       load test: bot players that are real protocol clients
crates/worldd     kernel benchmarks, soak and determinism checks
content/          the content pack
assets/           baked fonts
tools/            bake_font.py: TrueType to the bitmap font format
docs/ENGINE-RULES.md   the rules that keep it fast, and where each is enforced
```

The client links the shared rules, the protocol and the drawing crate: not the kernel, and
not one line of the editor. The editor links the kernel and the drawing crate: not the
protocol, and not one line of the server.

## What is a stand-in

- **The window and renderer.** Written on the standard library alone (Win32 and GDI declared by
  hand, a software renderer, a PNG decoder, the editor's widgets), because the build machine
  could not download crates. They are one crate, `crates/draw`: an egui or wgpu front end
  replaces that crate, not the game or the editor built on it.
- **Art.** Characters, creatures, bosses and shots come from the purchased packs (see
  "The content pack"). Drawn by code: the ground, item icons, loot bags and portals. Characters are sized by measuring each figure, so packs
  drawn at different scales match (the `tall` column in the script). Shots fly straight.
- **Classes.** The Knight, the Soldier and the Archer can be played (`PLAYABLE` in
  `crates/shared/src/class.rs`); the Priest is set aside, not deleted, so item ids and saves
  keep their meaning. The Soldier uses the Wizard's old slot (id 2): its items are the
  Wizard's old item ids renamed (Staff became Rifle, Spell became Grenade). The wire carries a
  class in two bits, so a fifth class needs a protocol change. Residents and loot follow the
  playable list.
- **Enemy kinds.** A pack holds 32 at most, because an entity record on the wire has five
  bits for the kind. Widening that is a protocol change, and is the next one due.
- **One realm.** The lobby leads to one realm per server. Instances are isolated slots of the
  same simulation (3 for every 64 tiles of the map's height, 24 tiles of rock between any
  two), not separate processes. The count of slots is the count of dungeons open at once.
- **Shops.** The Esc menu's Shop is a placeholder page. Residents still trade among themselves.
- **Accounts.** A name is an account, with no password. Keep the server on a network you trust.
- **Saving.** Visitors are saved to a text file; the realm and residents start fresh each run.
- **Balance.** Class numbers, drop rates and boss patterns are first drafts.

## Saves and updates

`data/accounts.tsv` is one character per line, as tab-separated `key=value` fields. Updates
are meant to leave it intact:

- A field a build does not know is kept and written back, so a save survives being opened by
  an older or newer server.
- A missing field takes its default, so adding a field needs no migration.
- An older format is converted on load, and the original kept beside it as
  `accounts.tsv.vN.bak`. A line that cannot be read is reported and skipped, never guessed at.
- An item is saved as its id. Ids are never renumbered or reused: new items take new ids
  (`crates/shared/src/item.rs`, pinned by test).
