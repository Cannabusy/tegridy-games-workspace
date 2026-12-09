# Gameplay demo (server · game · dev tools · bots)

A clean, from-scratch base for the MMO: an authoritative Rust server, a Rust 3D third-person
game client (Bevy) using the Synty Sidekick characters from Character Lab, a dev tools client
for editing content, and a bot load tester.

## Play it (no typing needed)

0. **The models.** The ready-made Windows package already has them (`assets\synty`).
   Building from source: open **Dev tools.bat**, go to the **Looks** tab and drag your
   Character Lab folder onto the window, then press **Save all**. That copies only what the
   game uses (body parts, outfits, weapons, animations, goblin looks; about 40 MB).
1. Double-click **Start server.bat**. A black window opens and says the port. Leave it open.
2. Double-click **Start game.bat**. Type a username and password and press
   **Create account** (first time) or **Log in**. Tick **Remember me** and next time you only
   press Log in (the game keeps a 30-day login key, never your password).
3. New accounts go to **character creation**: name, male/female, body sliders (shape,
   muscle, weight, slim), skin tone, and head, hair, eyebrows, ears, nose and facial hair.
   One character per account. Clothes and armour are items you wear in game.
4. Start the game twice (or on a second PC, using your PC's address instead of 127.0.0.1)
   to see other players.

The first build of each program takes several minutes; after that they open in seconds.
If a build says Rust is too old, double-click **Update Rust.bat**.

To stop the server, click its window, type `stop` and press Enter. That saves everyone
first. Closing the window with the X does the same (the server gets a few seconds from
Windows to save before it ends), and characters are saved every 30 seconds anyway.
Other things you can type there: `status`, `save`, `backup` (copy the database now) and
`stats on` / `stats off`.

### Controls (third person)

| | |
|---|---|
| Move | WASD (relative to the camera) |
| Sprint | hold Shift (a slow stamina drain: about half a minute from full; when it runs out you jog until it refills to 15) |
| Jump | Space. A real jump: 1.3 m high, so you can get onto crates and ledges up to about that height. Low steps are simply walked up. |
| Dodge roll | Left Alt, in the direction you're moving (backwards if standing). About 6 m; the first half can't be hit. Costs stamina. |
| Aim | crosshair in the middle; the mouse turns the camera. Arrows and spells fly to whatever the crosshair is on, up and down too: onto a ledge, down off one, over low cover. A small red cross means cover is in the way and shows where the shot would stop. |
| Attack | hold left mouse (each weapon has its own speed and stamina cost) |
| Parry | right mouse with a sword, mace, axe or dagger and no shield. Press it just before a hit lands: for 0.4 s a hit from the front is turned aside 4 times in 5 (a shot 1 time in 3) and whoever swung is staggered for 1.4 s. Costs 8 stamina. |
| Block | hold right mouse with a shield. Three quarters of the damage from the front is stopped and paid for in stamina; when the stamina runs out the shield is knocked aside for 1.5 s. You walk slowly while guarding. |
| Quick slots | 1 - 5 |
| Zoom | mouse wheel |
| Menu | Esc: resume, settings (mouse, invert Y, field of view, picture: brightness / colour strength / contrast, shadows, fullscreen, vsync, network stats), log out, exit |

I or Tab = inventory (frees the mouse) · F = pick up loot · Enter = chat · F3 = network stats.
There is no mana: just health (red) and stamina (yellow).

**Testing commands** (type them in the chat): `/give round shield` (any item name, and a
count: `/give medkit 5`), `/items` (lists the names), `/tp 128 170` (go to a spot on the
map), `/where`, `/stuck` (back to the spawn). The dev tools' Server tab turns `/give`,
`/tp` and `/items` off; do that before strangers can log in.

**Relaxed and in combat.** Attacking puts your character in combat for 10 seconds: weapon
up, body facing where you aim, strafing and backpedalling as you move. Sprinting, or 10
seconds without attacking, relaxes it again: arms swing at the sides, the body turns to
face where it runs, and standing still is a plain idle. Turning is eased, never snapped.

**Camera.** It rides on a spring arm behind the right shoulder: walls push it in (it never
looks through them) and it eases back out, it trails slightly on jumps, and the view
widens a touch while sprinting. Backed right into a corner your own character is hidden
so it can't fill the screen.

### Quick slots (hotbar)

Five slots above the bars. Drag any item from the bag onto a slot, then press its number:
a weapon or piece of gear is equipped (swapping what you wore), a consumable is used.
Drag a slot onto another slot to swap them; drag it off the bar or right-click it to clear
it. The slots are saved with your character. New characters start with sword, bow,
staff, medkits and energy drinks on 1 - 5, and a Round Shield in the bag.

### Inventory

- Drag items around the bag. **R** while dragging rotates an item.
- Drop an item on an equipment slot to wear it (two-handed weapons take the shield off).
  Worn clothes and weapons show on your character.
- Drag a worn item into the bag to take it off.
- Drag an item outside the window to drop it on the ground.
- Right-click or double-click: equip / use / take off.

### The test level

Spawn in the middle with training dummies. North: Goblin Scrappers (daggers), with more
to the north-west. East: Goblin Archers. West: Goblin Shamans (magic). South: Goblin
Brutes (mace and shield, slow, heavy hits). North-east, walled arena: the boss, **the
Goblin Warlord** (3 phases). Just south of the spawn is a **jump course**: stairs you
can walk up, brown crates and ledges you have to jump onto, a gap to jump across, and
taller blocks you can't climb. Arrows and spells fly over cover lower than your shoulders,
and from on top of a block you can shoot down at what is below; enemies find their
way round walls instead of pushing against them. Guns are retired until gun models and animations arrive; the starting kit is
a Short Sword, a Hunting Bow and an Ember Staff.

## Dev tools

**Dev tools.bat** opens the editor. The Character Lab is now part of it (the **Looks**
tab), so there is one tool for everything. Tabs:

- **Branding**: game title, subtitle, version label, accent colour, logo image, default
  server address. Renaming the game is just typing here and pressing Save.
- **Player**: health, regen, speed, stamina (max, sprint speed and cost, regen), dodge
  roll, jump, parry (window, cost, chances, how long the attacker is staggered), shield
  (share of damage stopped, stamina per point, how long it is knocked aside), bag size,
  starting items, unarmed attack.
- **Items**: every weapon, armour piece, consumable and material. Weapons pick a style
  (melee / ranged / magic) and get an attack: damage, cooldown, stamina cost, reach and arc for
  melee; projectile speed, range, size, pierce, count, spread and pattern for the rest.
- **NPCs & bosses**: look (a Character Lab preset from `assets/synty/npcs`), size, stats, aggro and leash ranges, loot tables, and **phases**: each phase
  starts at a health %, has its own movement (chase, keep distance, circle, stand) and any
  number of attacks (aimed fans, rings, spirals, melee). That's the boss-fight designer.
- **Looks**: the character editor that used to be the Character Lab, with its live 3D
  view. Dress a character from every pack you imported, change body, skin and species,
  play any animation, hold weapons and shields. On the right, **Game item** ties it to the
  game: pick an item, put its look on the character, change it, press *Give the item this
  look*. In *Enemies & NPCs* mode you save whole characters (they go straight into
  `assets\synty\npcs`) and **Game enemy** picks which enemy uses which. The Items and NPC
  tabs have an **Edit in Looks** button that jumps here with that item or enemy loaded.
  - **The library** is the folder with everything you imported: your Character Lab folder.
    The first time, drag that folder onto the dev tools window (or type its path). It is
    remembered in `devtools-data\library.txt`.
  - **Importing packs**: drag Synty folders or .zip files onto the window, on any tab.
    They are imported into the library and the Looks tab reloads. Animation packs need
    Synty's Base Locomotion pack in the library first (it holds the skeleton they use).
  - The library is big and holds everything; the game only gets what its content uses.
    **Save all** copies exactly that into `assets\synty`, so you never run a copy step.
- **Level**: draw walls, place enemy spawners, set the player spawn. (World generation and
  POI prefabs will use this same editor.)
- **Server**: world name, port, max players, autosave interval, stress-test NPC count,
  database copies (how often, how many kept) and the login limits.

Press **Save all** (it also copies the models the content uses from the library into the
game), then restart the server. The game and the server must use the same
`content` folder: the server refuses a client whose content differs, so nobody plays by
different rules. Item and NPC ids are permanent (saves refer to them): retire an item
instead of deleting it.

## Load testing

With the server running, **Load test 250 bots.bat** connects 250 real protocol clients
spread over the map; **Load test 500 bots crowd.bat** puts 500 in one spot (the worst case).
The bots play like simple players: they walk between the enemy camps (finding their way
round walls), pick the nearest enemy and stick with it, fight at their weapon's range
(a third use the bow, a third the staff), only attack when the target is in reach and in
view, sometimes roll away from a swing, drink a medkit when hurt, run home when low with
none left, and pick up loot.
The server window stays quiet (a short status line every 5 minutes while people are online).
Type `stats on` in it to print timing every 5 seconds:
tick time (budget 33 ms), players, NPCs, and bandwidth per player.

Measured in the cloud (4 shared CPU cores, the bots running on the same machine):
500 bots crowded at the spawn + 1,200 extra NPCs: average tick 11 ms, slowest 1% 18 ms,
17 KB/s per player, no lost snapshots.

## How it works (plain version)

**The server decides everything.** Clients only send what the player is pressing (move
direction, aim, attack button) 30 times a second. The server moves everyone, works out every
hit, and owns every item. A modified client can't give itself items or teleport.

**Why it still feels instant.** Your own client runs the same movement code as the server
and moves you immediately. When the server's answer arrives (one ping later) it checks the
two agree; if not (rare, e.g. a lag spike) it quietly corrects you. Your own attacks also
fire on the click. Everyone else is shown about 0.1 s in the past, smoothly sliding between
real positions the server sent, so they never jitter.

**Hits are real collisions, in 3D.** A projectile leaves from shoulder height (1.5 m) and
flies in a straight line through space, up or down as it was aimed. Every tick it is swept
along its path and stops at the first thing it touches: a wall (walls have heights, so it
clears a crate it passes over), the ground, or a body, which is a cylinder from the feet
to the top of the head (so a shot can pass over someone, or under someone on a ledge).
Melee swings sweep a wedge in front of the attacker during the swing's active frames and
hit each target once.

**Parry and block are decided by the server.** Your client only says "right mouse is
down". The server knows what you hold, opens the parry window or raises the shield, and
when a hit arrives checks the timing, that it came from the front, and rolls the chance.
Your own client shows the guard at once (the same prediction as movement), and the
"Parried" or "Blocked" text comes from the server's verdict.

**Why it scales.** The world is cut into 16 m squares. Each player is only told about the
5x5 squares around them, and only about what changed. Each update is one small packet
(at most 1.1 KB); if more changed than fits, close and new things go first and the rest
catch up next time. Enemies far from every player sleep and cost nothing. Building those
packets is spread across all CPU cores.

**Network.** QUIC over UDP (one port, 7777 by default): updates go as fast "unreliable"
packets (a lost one is simply replaced by the next), while logins, inventory and chat go on
a reliable channel. Everything is encrypted. The first time you connect to a server your
game remembers its certificate (client-data/known_servers.txt) and warns you if it ever
changes.

**Saves.** Accounts and characters live in one file, `server-data/world.db` (SQLite).
Passwords are stored only as Argon2 hashes. Characters save every 30 seconds, on logout and
on shutdown. Saves survive game updates: new fields get defaults, unknown fields are kept,
equipment is stored by slot name, and an item whose definition was removed (or no longer
fits a smaller bag) is parked, not deleted, and comes back when possible. An account can't
be in the world twice, and can't log in again until its last save is confirmed written
(this is what stops item duplication).

## What keeps the server standing

Things that go wrong on a real server, and what happens here when they do:

- **Your game crashes, then you log straight back in.** The server hands your character,
  exactly as it stands, to the new connection and closes the old one. No "already logged
  in" wait, and nothing is reloaded from disk, so nothing can be duplicated or rolled back.
  The same happens if you log in on a second PC.
- **A bug crashes the server's world loop.** The crash is written to the log, everyone
  online is saved as they are and told the server is restarting, and **Start server.bat**
  starts it again after 5 seconds (it gives up after 5 crashes in a row).
- **The disk is full or the database file is locked.** Saves wait in memory and are retried
  every 2 seconds, with a loud line in the log. Players who logged out meanwhile can't log
  back in until their save is really written. If it still can't be written at shutdown the
  saves go to `server-data/unsaved_*.json` and are read back in at the next start.
- **An update breaks something in the saves.** Every server start first makes a copy of
  the database as the last run left it, and another every 6 hours while it runs, in
  `server-data/backups`. The newest 8 are kept, plus the last one of each day for 14 days.
  To go back: stop the server, copy a backup over `server-data/world.db` (delete
  `world.db-wal` and `world.db-shm` if they exist), start it again.
- **Somebody hammers the login.** One internet address gets 20 login attempts a minute;
  5 wrong passwords in a row lock that account name for a minute (longer each time; a
  remembered login still works); only 4 password checks run at once, because each one is
  slow and memory hungry on purpose; and at most 256 connections can be waiting to log in.
- **A client floods or freezes.** More than 120 input packets or 60 messages a second
  closes the connection; chat is 5 messages at once, then one every 2 seconds; a client
  that stops reading is disconnected (and saved) instead of silently missing messages; a
  connection that vanishes without a goodbye never leaves its character standing around.
- **Too many people at once.** When the slowest ticks get close to the 33 ms budget, new
  logins are refused ("busy, try again") so the people already in keep a smooth game.

Everything the server prints also goes, with the time, to a file in `server-data/logs`
(one per start, the newest 20 kept). That file is what to send when reporting a problem.
The limits above are in the dev tools' **Server** tab (`server-data/server.ron`).

## Folders

```
content/        game content (RON text files the dev tools edit)
crates/
  game-shared/  rules both sides use: content format, wire protocol, movement, inventory
  game-server/  the world server
  game-net/     client side of the connection (game + bots)
  game-client/  the game (Bevy)
  game-devtools/ the dev tools (Bevy + egui)
  game-bots/    load tester (bots also make random characters)
  game-assets/  copies the Synty files the content uses from the library into assets/synty
  synty-import/ reads Synty packs (FBX, zips) into the library (the dev tools run it)
  modchar/      Character Lab's model/animation formats
server-data/    created on first run: world.db, server.ron, certificate, logs/, backups/
client-data/    created on first run: settings, remembered servers, remembered login
assets/synty/   Synty models the game uses (not in the source zip: licence)
devtools-data/  created by the dev tools: where your library is
library/        only if you import packs without a Character Lab folder: the new library
```

Shell equivalents: `cargo run --release -p game-server`, `-p game-client`, `-p game-devtools`,
`-p game-bots -- 250 127.0.0.1:7777 0 spread`. Tests: `cargo test --workspace`.
Regenerate the starter content: `cargo run -p game-shared --example make_content -- content`.

## Not done yet (next phases)

- User interface design pass; inventory, equipment and skills (next).
- Lighting, sky and weather (waiting for sky box images).
- Gun models and gun animations (none in the uploaded packs yet).
- Graves on death, PvP zone rules, XP/levels, abilities, trading, bank.
- Live content reload without restarting the server; dev tools talking to a running server.
- World generation with POI prefabs (the Level tab grows into this).
- PostgreSQL instead of SQLite for a hosted server with several worlds (only db.rs changes).
- Server admin tools (kick or ban by name, broadcast a message), a limit on new accounts per
  address, and a real certificate, before the server goes on the open internet.
