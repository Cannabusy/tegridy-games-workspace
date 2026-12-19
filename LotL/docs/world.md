# The world

Checked against the code on 2026-12-12 (audit at `8fd6b42`, final pass at protocol 39). Map layout and instances are in
[architecture.md](architecture.md#the-map-and-instances).

## Worlds, slots and realms

- A **world** is one server process (e.g. US North East 1 and 2 in `worlds.cfg`). Characters
  are account-wide across worlds, but an account plays on one world at a time.
- **Population caps** (Austin 2026-12-12; players and residents together): a world holds
  **1,000** (`config::WORLD_CAP`), a realm instance **200** (`REALM_CAP`; a full realm's portal
  takes nobody, and teleporting to a friend there says "Their realm is full"), a dungeon **50**
  (`dungeon::PLAYER_CAP`), the Abyss **200** (`dungeon::ABYSS_CAP`, `dungeon::cap`). Pocket Dim
  shows "Pocket Dim N/1000" in the minimap header (`town::POCKET_DIM_CAP`) but never turns
  anyone away (Austin's pick).
- **Residents** (bots): each start picks a count at random between `MIN_SEATS` 150 and
  `MAX_SEATS` 200 (Austin). `--seats N` means N to 200, `--seats N-M` a range (`N-N` fixes it),
  none means 150-200. The server prints the pick ("residents: 173 (of 150-200)").
- **Slots** (`kernel/src/seats.rs`): players get the rest of the 1,000 (`Seats::free` =
  `WORLD_CAP` - residents). The first `free` players take empty places; every player past that
  sends a resident on break (it finishes, walks home and logs out) and gets it back on logout.
- **Realm names** (Austin 2026-12-12): `terrain::REALM_NAMES`, 54 names from Austin's list (no "Nexus": Austin 2026-12-13)
  (Terminus, Null, Avaris, Gehenna, Earth-404 ...), picked by the island's seed; the server never
  gives two realms the same name at once (`unique_name_n`). No lore text in the UI (Austin: keep
  UI text short; the lore list was a reference).
- **Realms** (`terrain::REALMS` 5, Austin): each an island of `sqrt(seats) * 160` tiles (about 1,960
  at 150 bots, 2,262 at 200; `TILES_PER_ROOT_SEAT`, doubled for twenty rings on 2026-12-14),
  own seed. A realm opens (portal in Pocket Dim, labelled "Name 54/200") when every
  open one has `REALM_CAP` (200) characters or residents need it (`RESIDENT_SHARE` 75 per realm, so
  151+ residents bring up the third; players fill the rest, 5 x 200 = 1,000).
  Portals in Pocket Dim: an arc across the north (`realm_portal`); the Wayfinder moved south
  (0, 11) to make room.
  An empty extra realm closes after 120 s. Residents pick the nearest realm with room.
- **Every realm is an instance, new each time it opens** (Austin 2026-12-12): a closed or
  collapsed realm is gone (monsters, portals, loot on the ground), and the next time it opens
  it is a new island from a new seed, with a new name. Realm 0 is rebuilt while its Abyss is
  fought and reopens as a new realm. See architecture.md "The map and instances".

## A realm

- **Twenty danger rings** (`terrain::RINGS`, Austin's Register 3 M3 and M8, stage D2 of
  ARCHITECTURE-SPEC.md 4b, 2026-12-14; ten before), one monster tier each; harder outward, each
  about 43 tiles wide as before. From ring 9 (`OUTER_RING`) out the ground is scorched and
  the Overgrown portals stand. There is **no Wilderness any more** (Austin, 2026-12-14: no PvP,
  ever, outside a possible future arena event): no red ditch, no fight lock on teleports; R home
  and friend teleports work anywhere, with one 10 s cooldown after any teleport.
  Danger 11-20 use `realm.tiers` rows 11-20, `config::DROPS` rows 11-20 (less ore, more
  essence outward) and gear tiers T7-T10 (`gear_tier_for`); monster health and damage keep
  their slope. Lair bosses past ring 10 come from each region's own boss or the last of the
  list. Ore and coal veins: the metal steps up every three rings, coal from ring 9. **Danger edges** (2026-12-13, `terrain::DANGER_EDGES`, `Terrain::danger_edge`):
  the minimap draws a line where rings 3 (green), 5 (yellow), 7 (orange) and 9 (red, the
  ditch) start, and purple at 15 once danger goes past 10 (Austin plans danger up to 20, with
  levels 10-20 dropping T6-T10). Roads are 18% faster (`ROAD_SPEED_PCT` 118) for characters only.
- **Ten regions** (`shared/src/zones.rs`, warped Voronoi cells, each allowed only in spans of
  rings so they get harsher outward; `SPANS`, a region may have several), each with its own
  ground, enemies and lair boss (`content/world.json` `regions`). Danger 11-20 (stage D2) reuse
  them: the Greenreach again at 10-12, the Blightmire 6-13, the Dead City 8-16, Sunscorch Dunes
  12-15, Ruins of Hollowmere 15-17, the Burning Scar 16-20, Frostfang Reach 10-12 and 17-19.
  New regions of their own for 11-20 come with the story plan (lore-and-progression-plan.md):

| Id | Name | Lair boss |
|---|---|---|
| wilds | The Greenreach | Old Grizzly |
| goblin-woods | Gloomroot Forest | King Grubnak |
| orc-badlands | Bloodrock Badlands | Orc Warlord |
| renegade-wastes | Renegade Wastes | Renegade Commander |
| ruined-town | Ruins of Hollowmere | Zombie General |
| cursed-land | The Blightmire | Sir Mordrake |
| hellscape | The Burning Scar | Demon Lord |
| dead-city | The Dead City | Iron Warden |
| dune-sea | Sunscorch Dunes | Tomb King |
| frostlands | Frostfang Reach | Old Tuskfrost |

Lair, region, world event and season bosses and the Abyss elites telegraph their heavy
attacks and opening rings like their dungeon twins (readiness audit GPL-08, 2026-12-19;
`docs/gameplay.md` "Telegraph consistency"; listed in `docs/content-status.md`).

- **Monsters** (89 kinds in `content/enemies.json` incl. 8 world-event bosses, max 250): mostly **roamers** spread over
  their ring, respawning at a random open spot never within 18 tiles of a real player; kind
  picked from the region's list at the ring's tier. ~4,100 monsters at 150 seats
  (`CAMP_AREA` 1200). HP past ring 5 grows 150 a ring. An ordinary enemy gives up its target
  when the target is more than `LEASH` (16 tiles) plus its sight (`aggro`, 9 by default) from
  its home, and walks home; a roamer makes its home where it stands when it gives up
  (`World::step`). Measurements that spawn enemies with `World::spawn_monster` (no camp) keep
  the spawn point as home, so a controller that backs away far enough leaves the fight
  (unique-utility.md finding 10).
- **Points of interest** (14 prefabs in world.json `pois`: gas station, survivor camp, strip
  mall, military outpost, irradiated bunker, wolf den, goblin camp, orc warcamp, renegade
  checkpoint, demon altar, quarantine zone, overrun hospital, renegade fortress, hulk crater),
  connected by roads; `#` in a prefab is a real wall.
- **Ruined towns** (noise-shaped patches with broken streets) in Ruined Town and Dead City;
  lava and spires in the hellscape; scenery props are client-only (`client/src/decor.rs`,
  hashed by tile so everyone sees the same). Density is each theme's `every` in
  `content/sprites/decor/index.json` (one prop per that many open tiles). Thinned 2026-12-17
  (DUNG-013, Austin: less scatter, so fights read): dungeon themes x2, `dungeon-pit` 9 to 22
  (it also dresses the Abyss), realm themes x1.5 (the three already at 30-40 unchanged).
- **Boss lairs = elites**: walled 29x29 arenas (`LAIR_SIDE`), 5-wide doorways, pillars, floor
  matching the region; 2 + ring of them per ring (75 in a full realm). A lair boss fights only
  inside its room and regenerates out of combat. Minimap shows living elites as red skulls.
- **Boss leash** (2026-12-13): a room boss (lair or dungeon hall) only notices players inside
  its room and never walks out of it, but keeps its target until the player is
  `BOSS_LEASH_SLACK` (3 tiles) outside the room, so doorways and wall lines are not "leaving".
  Dungeon boss rooms are `DUNGEON_ROOM_HALF` = `dens::BOSS_HALL_HALF` (16) + half a tile; a
  test checks every dungeon style's hall fits (the stronghold and keep halls reach 16; the room
  was 14, so Warlord Gorrak reset when a player stood by the side posts). A boss with no
  target heals only after `BOSS_CALM_SECS` (8 s). Tests `lair_bosses_wait_in_their_room`,
  `dungeon_bosses_fight_across_their_whole_hall`.

## Realm collapse and the Abyss

- Each realm counts lair bosses killed from ring 2 out. At **90** (`ELITES_TO_CLOSE`) it warns
  quietly (minimap "Collapsing 30 s", voice line; no chat spam) and then pulls **everyone in
  it**, players and residents, into **its Abyss** (`World::close_realm`). Its portal shows
  "collapsed" and takes nobody until the Abyss is over (at most `REALM_SHUT_SECS` 900 s).
  With residents alone a realm lasts about 40-45 minutes.
- **The Abyss** (`shared/src/abyss.rs`, one per realm, pocket slots 0-2): three set-piece
  stages, 56 demons + 4 elites each, sealed boss gates that open when the stage boss dies:
  1. The Abyssal Gate: entrance hall, lava courtyard, **Gatekeeper Vorthak**'s pillared arena.
  2. Halls of Cinder: pillared halls split by a lava river, **Drakhar the Ashen Champion**.
  3. The Hollow Throne: ash cavern, **Malgrath, the Hollow King** (four phases). His death
     rewards everyone in the room (`item::drop_final_boss`) and opens the way out; a new
     realm (new seed, new name) opens in its place `CLEARED_SECS` later.
- Elite counts trigger voice lines at 10/30/60/80; RealmClose, AbyssEntry, AbyssBossKilled.
- Test aid: `LOTL_CLOSE_REALM=N` collapses every open realm N seconds after start.

## Dungeons (`shared/src/dungeon.rs`, `dens.rs`, `content/world.json` `dungeons`)

| Id | Name | Tier | Layout style | Portal | Boss |
|---|---|---|---|---|---|
| wolf-den | Wolf Den | 2 | den | verdant | Old Grizzly |
| goblin-warren | Goblin Warren | 3 | warren | tide | Orc Warlord |
| orc-stronghold | Orc Stronghold | 3 | stronghold (DUNG-007; was fort) | tide | Orc Warlord |
| renegade-keep | Renegade Keep | 4 | bastion (DUNG-007; was keep) | tide | Renegade Commander |
| demon-pit | Demon Pit | 5 | pit | ember | Demon Lord |
| overgrown-crypt | The Overgrown Crypt | 9 | den | overgrown | Sir Mordrake |
| riftbloom-hollow | Riftbloom Hollow | 10 | warren | overgrown | Tomb King |
| primordial-grove | Primordial Grove (danger 11; portal from Frostfang Reach beasts) | 10 | den | verdant | The First Beast (wolf, bear, great bird) |
| crownless-keep | Crownless Keep (danger 13; portal from Grave Knights, Ossuary Brutes and Sir Mordrake) | 10 | keep | arcane | The Fallen King |
| deadmans-crossing | Deadman's Crossing (danger 14; portal from Sand Nomads, Dune Stalkers and the Tomb King) | 10 | keep | ember | Marshal Graves |
| blacksite | Blacksite (danger 15; portal from Renegade Breakers, Renegade Zealots and the Iron Warden) | 10 | fort | rift | Director Zero |
| broken-hour | Broken Hour (danger 16; portal from Ravenous Sprinters, Ward Nurses and General Rotgut) | 10 | keep | arcane | The Timekeeper |
| hollow-prison | Hollow Prison (danger 17; portal from Brimstone Hellbeasts, Infernal Knights and Azgoroth the Demon Lord) | 10 | keep | ember | The Gatekeeper |
| reflection | Reflection (danger 18; portal from Frost Trolls, Frostborn Shamans and Old Tuskfrost) | 10 | keep | tide | The False One |
| uncreation | Uncreation (danger 19; portal from Hellspawn, Cinder Imps and Hellbeasts) | 10 | keep | rift | The Unmaker |
| forgotten-hamlet | Forgotten Hamlet (danger 1; portal from Grey Wolves, Tuskback Boars and Bramble Bears) | 1 | den | overgrown | The Hollow Bailiff |
| witchmire | Witchmire (danger 6; portal from Goblin Hexers, Gloomroot Witchdoctors and Toxic Zombies) | 5 | den | tide | Mother Malice |
| bunker-17 | Bunker 17 (danger 7; portal from Zombie Soldiers, Renegade Soldiers and Bandit Shooters) | 6 | fort | ember | Commander Voss |
| crimson-monastery | Crimson Monastery (danger 8; portal from Renegade Assassins, Renegade Casters and Skeleton Warriors) | 6 | keep | ember | Lord Akatsume |
| abyss-gate / -halls / -throne | Abyss stages | 10 | Abyss | arcane | Vorthak / Drakhar / Malgrath |
| titans-breach | Titan's Breach (danger 8; the Rift Titan's own) | 6 | fort | rift | Korrgath, Titan of the Breach |
| dread-court | The Dread Court (danger 8; the Dread Sovereign's own) | 6 | keep | ember | The Dread Sovereign, Enthroned |
| prime-foundry | The Prime Foundry (danger 8; Golem Prime's own) | 6 | fort | arcane | Golem Prime, Heart of the Forge |
| rimefathers-hall | Rimefather's Hall (danger 9; Rimefather's own, Frostfall) | 7 | cave | tide | Rimefather, King of the Long Winter |
| the-broken-vow | The Broken Vow (danger 9; Vaela the Heartrender's own, Heartsong) | 7 | keep | ember | Vaela, Keeper of the Broken Vow |
| the-everspring | The Everspring (danger 9; the Thornmother's own, Bloomtide) | 7 | den | verdant | The Thornmother, Keeper of the Everspring |
| the-last-noon | The Last Noon (danger 9; Solgarath's own, Sunfire) | 7 | den | ember | Solgarath, the Sun That Would Not Set |
| the-hollow-fields | The Hollow Fields (danger 9; the Hollow Harvester's own, Hollow Moon) | 7 | den | ember | The Hollow Harvester, Lord of the Last Sheaf |

- Each opening carves a fresh layout in a free pocket (16 at once, `MAX_DUNGEONS`; 50 players
  each). Entry: portals dropped by monsters (40 s), keys (60 s), standing sites (120 s).
- **Realm elites** (Register 3 M4, 2026-12-14): a dungeon row may name `realm_elites`
  `{from_ring, per_1000}`: a lair boss in that danger ring or further out may leave a portal
  to it, a roll of its own after the dungeon's own `dropped_by`. Primordial Grove from ring 11
  (6 in 1,000), Dead Observatory from ring 12, Crownless Keep from ring 13, Deadman's Crossing
  from ring 14, Blacksite from ring 15, Broken Hour from ring 16,
  Hollow Prison from ring 17, Reflection from ring 18 and Uncreation from ring 19 (5 in 1,000);
  of the lower ladder, Forgotten Hamlet from ring 1, Witchmire from ring 6, Bunker 17 from ring 7 and Crimson Monastery from ring 8
  (5 in 1,000);
  each its own danger since the world reached 20 (stage D2, 2026-12-14; 9 and 10 before).
- **Event boss dungeons** (Register 3 M5, 2026-12-14, protocol 97): a row with `"event": true`
  belongs to the world event boss it names in `dropped_by`. When that boss falls as the world
  event, its portal opens where it fell for `EVENT_PORTAL_SECS` (120 s; no pocket held back)
  and an `[Event]` news line names the dungeon. Nothing else opens it: no roll on an ordinary
  kill, no key in the shop, no reward key or mission (`DungeonDef::keyed`). Each event boss
  has one. All eight (the three ordinary bosses, Frostfall's Rimefather, Heartsong's Vaela,
  Bloomtide's Thornmother, Sunfire's Solgarath and Hollow Moon's Harvester). Any of them counts toward the tour feat, which does not wait for
  them (its count is the dungeons without `event`).
- **Keys** work in the realm and in Pocket Dim (not the hideout or a dungeon); the portal
  stands where used. Key icons by tier: rusty iron (1-2), silver (3-4), jewelled gold (5+).
- **Way out**: when a dungeon boss dies, a portal opens 3 tiles north of it back to where the
  run began (realm spot, or Pocket Dim if opened there or the realm has collapsed). Instance
  closes `CLEARED_SECS` (40 s) after, or after `LIMIT_SECS` (600 s) empty.
- **Party scaling**: dungeon monsters +70% HP per extra character inside, up to 10.
- **Waystones** (Austin, 2026-12-14; stage D3, protocol 103): glowing crystals on little road
  plazas, placed by the realm's generator from ring 2 out: one in rings 2-4, two in 5-9, three
  in 10-14, four in 15-19 and five in ring 20 on a full-sized realm (53; one every fourth ring
  on a small test realm), at most 64 (`terrain::MAX_WAYSTONES`). Each has a name from
  `terrain::WAYSTONE_NAMES` that no other in its realm shares, and roads join them to the rest.
  Walking within 4 tiles (`WAYSTONE_REACH`) unlocks one for that character in that realm
  (`Character::waystones`, keyed by the island's seed, so a realm that closes and comes back as
  a new island is found afresh; not saved). On the minimap each shows as a tiny crystal, bright
  once reached; hover shows its name and danger, a click on a reached one teleports there (just
  south of the crystal). Every teleport shares the one 10 s cooldown.
- **Overgrown dungeons**: 2 per realm at world creation, in the outer rings (9 and out), portal
  never runs out, a fresh instance reopens behind it. No key or drop leads there. The portal
  shows its stage (overgrown, torn, torn and crackling) by tier and whether someone is inside.
- **Layout overlays** (EDIT-002, 2026-12-16; `shared/src/layout.rs`): a dungeon may have
  `content/layouts/<dungeon-id>.json`, hand edits laid on every opening's generated map in
  order: `tile` (ground kind over a rectangle: a texture swap, or wall/lava to block), `prop`
  (one decor prop by name on a tile, or `"remove": true` to clear a rectangle of scenery;
  `"block": true` makes it solid, EDIT-007: its tile is laid as rock so nothing walks or
  shoots through, and the client draws the ground it stood on under the prop,
  `Pocket::solid`) and `spawn` (move minion home 0-11). Positions count from an anchor of
  the generated map (`corner`, `entrance`, `boss`, `home-N`) so they follow their room when the
  seed changes. Edits stay inside the slot's rock ring. After the edits the map must still
  work (entrance and boss open, boss reachable; homes under rock step aside); a
  seed whose map cannot take the overlay gets the plain generated map: whole or nothing, the
  same on server (`World::open_pocket`) and client (`Game` stepping in), both via
  `Terrain::carve_with`. Overlays are part of the content hash (a pack without any, or with
  only empty ones, hashes as before). Limits: 4,096 edits, 512 placed props. No dungeon ships
  an overlay yet.
- **Room to grow** (DUNG-001, protocol 132, 2026-12-17): a dungeon slot is 64 tiles square
  (`dungeon::POCKET`) and the generator's 40-tile map sits `DEN_AT` (12) in from its corner,
  exactly as before, with rock all round. Painting ground into that rock (the live editor's
  Walls tool, right button, or Ground) makes rooms and corridors beyond the old edge, up to
  the slot's one-tile rock ring. `corner` counts from the generated map's corner, so overlays
  saved before keep their place. The Abyss keeps its size (`ABYSS_W` x `abyss_h`), the
  hideout its room at the slot's corner. The slot pitch grew to 88, and the strip is as many
  columns wide as it takes to keep the same number of slots (`dungeon::slot_plan`: the count
  and the Abyss's rows are still taken on the old 64-tile pitch, 3 columns): 275 at 200 seats,
  5 columns, the map 248 tiles wider (7,288). The count matters: a matured 200-seat world keeps
  263 of its 270 ordinary slots open, each a portal somewhere, on main and on this change
  alike. There is no `grow` op: growing is painting.
- **Gated boss halls** (DUNG-015, protocol 140, 2026-12-18; Austin: the Frozen Hearth sat in
  Rimefather's tiny boss room, boss rooms must be big enough to dodge, and the boss room must be
  walled off until its objectives are done, or the boss attacks before it can be hurt). Every
  style is still drawn in its old 40-tile plan, laid on a 52-tile map by `dens::tf`: the hall
  (plan rows 0-19) scaled up by 4/3 about the centre column, the way in (plan rows 20+) moved
  6 across and 12 down unchanged. Pillars and cover keep their size, so they stand further
  apart. Between them rows `dens::GAP` (26-31) are rock but for one doorway five tiles wide on
  the way through, and `dens::GATE_ROW` (29) across it is the hall's gate (`Pocket::gates[0]`,
  `gate_floor` the ground it opens onto). Smallest hall over 60 seeds (open tiles reachable
  from the boss): cave 673, den 609, warren 558, pit 400, keep/bastion 988, fort 1023,
  stronghold 1015 (the old cave's boss chamber was about 145, the warren hall about 300).
  `BOSS_HALL_HALF` is 23 (`DUNGEON_ROOM_HALF` 23.5 tiles); the Abyss keeps 16.5
  (`config::ABYSS_ROOM_HALF`, `config::room_half`). Convergence uses `keep-classic` (style
  8: the keep with its hall at the old size, moved down to the same gate), because Austin keeps
  its difficulty (DUNG-002): the bigger hall took its brain-controller clears from 3% to 33% of
  36 runs; with the old hall 8%. Rimefather's Hall (the only `cave`
  dungeon) now gets `dens::cave`: three winding chambers and a great frozen chamber with ice
  columns. `World::open_pocket` shuts the gate when the dungeon has an objective
  (`set_hall`), places objectives and minibosses only at homes before the gate
  (`before_gate`), and `halls_step` (every tick, after the device pass) opens it once the
  boss is no longer sealed. Clients hear the shut halls in `S_PORTALS`. Live layouts: the
  gate is in `Base::gates` (never edited); a live layout saved against the old 40-tile maps
  will mostly not fit any more and falls back to the plain map (whole or nothing).
- **Abyss layouts** (EDIT-008, protocol 133, 2026-12-17): the Abyss takes an overlay too,
  under its first stage's dungeon id (`abyss-gate`, The Abyssal Gate), live or in
  content/layouts. Its map is its whole slot (168 x 232 on a full-sized world) and `corner`
  is the slot's corner.
  The two stage gates are never edited (`Base::gates`: whatever is painted or placed on them
  is dropped, so a gate cannot be opened early or walled for good), the way through counts
  them open, and both stage bosses must stay reachable (`Base::must_reach`) as well as the
  throne. `home-N` and `spawn N` reach all of its homes (up to 255). An edit made mid-run
  keeps the gates the stage bosses have opened (`World::relay_layout`; clients reopen them
  from the realm state, `Game::reopen_gates`). The offline lotl-editor tab still lists
  ordinary dungeons only.
- **Realm places** (EDIT-009, protocol 134, 2026-12-17): the prefab places the realm
  generator scatters (gas station, camps, bunkers: `world.json` `pois`) are edited live too.
  An admin standing in one out in a realm presses Admin > Server > Edit layout; the palette
  reads "Place: <name>" and has **Walls** (left wall, right the realm's own ground) and
  **Ground** (left the chosen kind, right the realm's own ground), brush 1/3/5, with Undo, Save,
  Revert. A change is to the place itself, so it lands at once at every copy of it in every
  realm and in every realm made new afterwards (`World::set_place`, `Terrain::relay_place`; a
  cell set to keep gets back the ground that was there before the place went down,
  `Terrain::poi_under`). Edits are `tile <kind|keep> corner x y w h` from the place's corner,
  clipped to it (`layout::edit_place`); a wall over a monster camp is refused and a camp's own
  tile is never repainted. Anyone a new wall covers steps out to the nearest open tile. Save
  writes `<accounts>/places/<id>.json` (`{"id", "rows"}` in the place's legend, backups in
  `places/backup/`), loaded over the pack's at the next start; Revert (arg 1) walks back
  through the saves to the pack's. Players are sent each changed place (`S_PLACE`) on arrival
  and when it changes. To ship one, copy its rows (and `extra` lines) into `world.json`.
  Headless: `--say /admin --admin-do "place;27:0:tile wall corner 1 4 9 1;29:0:"` (with
  `LOTL_LANDING=x,y` on a place).
- **Props and camps in realm places** (EDIT-010, protocol 135, 2026-12-17): the place palette
  also has **Props** (left places the chosen prop, Solid makes it stand like rock; right clears
  placed props and the realm's own scattered scenery off the tile, `bare`) and **Spawn** (click
  a numbered camp, then where it should stand). Lines: `prop <sprite> corner x y [block]`,
  `bare corner x y w h`, `spawn <camp> corner x y`. A solid prop's tile is laid as `WALL` and
  drawn as its ground (`PoiDef::laid`, `Terrain::place_decor`). A camp moved takes its
  monsters' homes along in every open copy and stands there in every new realm; a place never
  gains a camp (`World::set_place` refuses another count). Every place edit passes
  `layout::check_place`: no ground that could be walked to from the place's edge may be shut
  off (nobody walled in, no way through cut, nothing sealed to shoot out of), and every camp
  stays on open ground that can be reached; a wall brush skips a camp's own tile. Saved files
  are checked again against the pack's place at load. Camps also keep `layout::CAMP_GAP` (4)
  tiles apart on either axis (REV-079: no stacked spawns to farm); a pair the pack already
  had closer may stay or move apart, never nearer. Place files and `S_PLACE` carry the
  props and bare areas as `extra` lines after the rows; `world.json` places may have them
  too (`"extra": [...]`), and a pack without them hashes as before.
- **Export, import, revisions** (EDIT-010): `server --layouts-export DIR` writes every live
  dungeon layout and realm place that fits the content pack to `DIR/layouts/` and
  `DIR/places/` (the accounts folder is only read); `server --layouts-import DIR` saves DIR's
  as the live ones, backing up each file it replaces (Revert walks back to it). Both stop
  without listening and print what was skipped and why; a running server reads imports at its
  next start. Two saves in one second keep both revisions (the backup name moves on a
  second).
- **Recovery check** (PC-07, 2026-12-17): `tools/editor-recovery.sh [work dir]` runs a
  throwaway server in its own folder (never a live one) and a headless admin, and checks undo
  (the undone wall is not in the save), save with a backup of the previous save, a `kill -9`
  restart that loads the layout and an imported realm place, a corrupt layout file (skipped
  and named at start, the server runs and keeps the place), Admin > Layout > Revert (arg 1)
  putting the previous save back, and an export/import round trip into an empty folder (files
  byte-identical). With `ROLLBACK_SERVER=<older server> ROLLBACK_CONTENT=<its content>` the
  older build loads the same folder. The realm arrival is pinned (`LANDING`, default the seed-77
  Forgotten Hamlet portal) so every run edits the same dungeon. About 4 minutes; results in
  project files `edit-recovery/`. Server start takes ~40 s before layouts are read: wait for
  "loaded N characters", not only `/status`. In-game Undo is `28:4294967295` (LAYOUT_LAST);
  `28:0` means "undo at tile 0,0".
- **Editing overlays** (EDIT-003, 2026-12-16): `lotl-editor`, Dungeons tab. The stage shows
  the dungeon's map for a preview seed (carved as the server carves it) with its overlay laid
  on: entrance, boss, numbered spawns and the residents' way through marked, edited tiles
  tinted, placed props as purple dots. Tools: Ground (14 kinds, brush 1/3/5), Place prop
  (the style's own decor first), Clear scenery, Move spawn (click a spawn, then its new tile).
  Right button removes the edits covering a tile; Undo / Ctrl+Z takes back the last one.
  Edits count from the nearest room (or the map corner). The top line says whether this
  seed's map takes the overlay, and how many of 64 seeds do (a seed that refuses gets the
  plain map in game). Save / Ctrl+S writes `content/layouts/<id>.json` with the pack; a
  server reads it at start. Headless: `--tab dungeons --select N --click X,Y`.
- **Live editing** (EDIT-004, 2026-12-16, protocol 129): an admin standing in a dungeon
  presses Admin > Server > Edit layout. A palette at the top of the view: **Walls** (left
  builds wall, right knocks a wall down: a built wall's edit is taken out, the dungeon's own
  rock becomes its commonest floor; brush 1/3/5), **Props** (left places the chosen prop,
  right deletes the props on a tile: a placed one's edit is taken out, the dungeon's own
  scenery is cleared), **Ground** (left paints the chosen ground, right puts the generated
  ground back), **Spawn**, plus Undo, Save, Revert and Exit. Props has a **Solid** toggle:
  props placed while it is on block walking and shots (EDIT-007). While it is on the mouse
  buttons edit instead of shooting (Esc leaves). The server's answer (a refusal says why) is
  shown on the palette. Each action is an admin request: the server checks it
  (`World::relay_layout`: an ordinary open instance and `layout::check`: entrance and boss
  open, boss reachable), lays it on that instance at once and sends `S_LAYOUT` to everyone
  inside, so all clients redraw the same map. Anyone standing where a wall goes up steps to
  the nearest open tile, and so does a spawn point (`Overlay::lay`). Repainting the same
  tiles keeps one edit (`Overlay::push`); Undo walks back through the instance's last 200
  changes (server memory). Unsaved edits stay with that opening only. (Austin 2026-12-16
  tested the first version: walls across the generated corridor, on spawn points or under
  anyone standing were refused with the reason only in chat, and the right button could
  not remove the dungeon's own walls. Fixed as above; the generated corridor check is gone,
  monsters and residents path round walls with `nav.rs`.) Save writes `<accounts>/layouts/<id>.json` (beside `users.tsv`, so a release
  never replaces it), first copying the old file to `layouts/backup/<id>.<unix secs>.json`;
  every later opening of that dungeon uses it, before the content pack's. Revert drops
  unsaved edits; Revert (arg 1) puts the previous save back (the replaced one is kept as
  `.replaced.json`), and with no earlier save returns to the shipped layout. Every request is
  in `admin.log`. To ship a live layout with the game, copy the file into
  `content/layouts/` (then it changes the pack hash). Headless:
  `--say /admin --admin-do "dungeon;27:0:tile snow entrance 1 -3 3 3;29:0:"`.
- **Older dungeons raised to the standard** (DUNG-007 part 1, 2026-12-17, protocol 136;
  Austin 14:03 UTC §4). Wolf Den, Goblin Warren, Orc Stronghold, Renegade Keep and Demon
  Pit, each on its own:

  | Dungeon | Cast (minion + minions) | Miniboss (new row, existing rig scaled and tinted) | Objective (2d-art pick) | Feat |
  |---|---|---|---|---|
  | Wolf Den | Ashpelt Wolf, Gloomfang Alpha, Bramble Bear | Gloomfang Packmother (dire wolf x1.35) | 2 Skull Cairns | Packbreaker |
  | Goblin Warren | Goblin Cutthroat, Goblin Pigsticker, Goblin Hexer | Grubhex the Elder (goblin shaman x1.45) | 2 Goblin Stewpots | Warren Raider |
  | Orc Stronghold | Bloodrage Berserker, Ironjaw Orc, Orc Bonecaller | Bloodtusk the Champion (orc brute x1.3) | 2 Warband Totems | Gatecrasher |
  | Renegade Keep | Renegade Trooper, Renegade Hexcaster, Wasteland Gunner | Lieutenant Varro (renegade crusader x1.25) | 3 Arms Racks | Turncoat Hunter |
  | Demon Pit | Hellspawn, Cinder Imp, Brimstone Hellbeast (own rows, 3-bullet fans) | Brimmaw the Pit Warden (hellbeast x1.4) | 3 Hellfire Idols | Pitwalker |

  Each miniboss has two phases (the second calls two of the dungeon's minion and telegraphs
  its big attacks). The old bosses keep their health and damage; their big volleys now show
  a mark first (3 of 7 or 8 attacks each: `warn-burst`, `warn-cone`, `warn-cone-wide`,
  `warn-line`), and each gained one mechanic: Old Grizzlemaw calls two wolves at 60%,
  Warlord Gorrak two Ironjaw Orcs at 55%, Commander Vex two Troopers at 65%, Azgoroth a
  stagger meter (burst him for a 2 s stun). These bosses are also realm lair and region
  bosses, so the lairs get the same marks and mechanics. Two first picks were measured too
  hard and swapped: the Goblin Quillshot and the Renegade Deadeye (its 150-damage Exposed
  shot every 0.8 s, aggro 13) emptied Goblin Warren to 72% and Renegade Keep to 44% clears.
  Layouts: Demon Pit (`pit`, used by no other dungeon) moves its well, ledge, side chamber,
  cracks and arena pools each opening; Orc Stronghold and Renegade Keep have new styles
  (`stronghold`: one of three yards, hall door and pillars placed anew; `bastion`: a
  corridor that jogs, two offices or one long armoury per side, three ways of barricading
  the hall) so `fort` and `keep` stay as they are for the newer dungeons and Convergence.
  Their scenery themes (`dungeon-stronghold`, `dungeon-bastion`) add banners, weapon and
  shield racks, crates and a bench from the training-arena pack to the old themes. Props and
  objectives come from `tools/import_dungeon_props.py --art <2d-art clone>`. The five
  minibosses carry `"boss_loot": false`: they fight as bosses but loot as an ordinary kill,
  so a clear still makes exactly one boss roll (the reviewer's ruling for the economy
  observation period; test `older_dungeon_minibosses_roll_no_boss_loot`). Not done (an
  economy decision for Austin): their own loot tables and forge plans, and a portal source
  for Renegade Keep. A live layout an admin saved for one of the three re-planned dungeons
  may not fit every new map; it is laid whole or not at all, as on den and warren maps.
  **Part 2 (same day).** The Overgrown Crypt gets the Ossuary Warden (bone brute x1.35,
  calls two Grave Knights at 50%) and 3 Mossy Grave Shrines; Riftbloom Hollow the Bloomwarden
  (witch doctor x1.45, calls two Gloomroot Witchdoctors) and 3 Riftblooms. Both minibosses are
  `boss_loot: false`. Sir Mordrake and the Tomb King telegraph 3 attacks and call two of their
  dungeon's knights at 60%. Feats Gravewarden and Bloomcutter. The Abyss stages telegraph 3
  attacks each; Vorthak and Malgrath have stagger meters, Drakhar calls two Infernal Knights at
  65%. A first try gave Malgrath two Abyssal Shades at 50% too: Abyss deaths per run rose from
  about 1.3 to 4.1 (party of 8) and one party of 5 failed, so it became a stagger meter. The
  Abyss keeps its gates instead of objectives, and its first two stages are not clears of their
  own, so they have no feats. Measured (10 worlds, bot parties): Crypt 93% to 95% cleared,
  median 41 to 51 s; Riftbloom 87% to 83%, 41 to 47 s (within the ±12% batch spread);
  Abyss party of 5 10/10 both, median about 210 to 207 s; party of 8 10/10, 159 to 158 s.
  Layouts unchanged (`den`, `warren`, the Abyss's own).
  **Access (Austin 2026-12-17 18:00 §3).** Renegade Keep now opens naturally: the five
  Renegade Wastes kinds leave its portal 15 times in 1000 (as Quarantine Sector's Ruined Town
  kinds do); keys still work. `dungeon_runs::measure_dropped_portals` (ignored), 175 residents,
  one world hour: Renegade Keep 3 portals, Quarantine Sector 2, Goblin Warren 12, Witchmire 4.
  A headless client walked into one.
  **Demon Pit (§6), investigated, not changed.** Failed runs wipe in the first 15-45 s with 6-10
  of 12 enemies left and the boss untouched: the opening fight on the ledge (the miniboss and
  4-6 enemies within 5 s) is what fails, not the boss. Ten-world experiments, cleared rate
  against 55-58% as shipped: miniboss kept out of the boss's sight 55%; more imps in the cast
  58%; no objective 42%; every home moved onto the ledge 18%; a spire in the well blocking
  fire across the lava 57%; Demon Lord sight 12 to 8 tiles 65% (within the ±12% batch spread).
  So it is not placement, the seal or sight lines; what is left is the cast's attack output:
  two of its three kinds fire 5-bullet aimed fans (demon-spawn every 34 ticks, hellbeast every
  39), about 1.5-2x the nominal output of Renegade Keep's and Quarantine Sector's minions at the
  same level, and ranged parties (which kite along the narrow ledge) clear 2-4 in 10. Changing
  those patterns is a damage change, left for Austin. Results: project files dung-007/demon-pit/.
  **Fans narrowed (Austin's card, 2026-12-17 20:56 UTC).** Demon Pit's own minions are new
  rows `demon-pit-hellspawn` and `demon-pit-hellbeast` (same names, skins, health and other
  attacks; the aimed fan is 3 bullets instead of 5); Brimmaw's adds use the Hellspawn row. The
  Abyss stages, the Dread Court and the realms keep `demon-spawn` and `hellbeast` unchanged, and
  so does the realm drop source of the portal. 180 runs each (30 worlds x six parties), before
  and after: cleared 63% to 68%, median clear 82 to 69 s, deaths per run 2.48 to 2.13 (by party
  9/14/22/16/24/29 to 12/19/18/20/23/30 of 30). The gain is about one standard error, so it is
  real only in direction; peers at danger 2-4 clear 93-100%. Results: project files
  dung-007/demon-pit/fans/.
- A new dungeon should get a layout `style` and a `portal` theme (Austin's mapping in
  [vision-and-rules.md](vision-and-rules.md#art-ui-and-sound)).

## Pocket Dim (the hub, `shared/src/town.rs`)

A marble platform at sea (radius 14) in a square of its own, an instance: no realm is seen
from it, however far you zoom the minimap. Reached only by portal or R. Layout (tile
offsets from its middle): realm portals north (one per open realm), **Hideout** entrance west
(-9, 1, Austin's bunker picture), **Market** east (9, 1, keeper picture), **Shop** south-west
(-6, 8), **the Ascendant** south-east (6, 8, seraph knight), **the Wayfinder** north-east
(6, -6, daily missions), **the Fatekeeper** (named the Insurance Agent until 2026-12-15) west of the portal arc (-6, -4, insures
items against the next death, see [gameplay.md](gameplay.md#death)). Space within 2 tiles uses one. The Graveyard is on the character
screen, not in Pocket Dim.
Player trading happens here. No fountain, no stone arches (Austin).

## The hideout

The last pocket slot: a walled room everyone sees as their own (nobody inside is replicated).
Holds the bank chest, the incubator and the four crafting stations
(`workshop::SPOTS`: Forge (12,14) + anvil (15,15), Workbench (11,23), Enchanting Table (27,14),
Alchemy Table (28,30)). R or the way out returns to Pocket Dim.

**Training dummies** (2026-12-13, `lw_shared::dummy`): two mannequins between two archery
targets along the south wall west of the door (`dummy::SPOTS` (10,31) (12,31) (15,31) (17,31)).
They are not monsters: the kernel tests each player's own bullets against the fixed spots
(`World::dummy_struck` in the volley loop; heals pass through), the bullet stops, and with
`/dps` armed the damage goes on that player's meter (`kernel/src/dummies.rs`). Weapon crits
roll as on a monster with 0 Defence; no statuses, procs, life steal, loot, XP, kills or
missions. `/dps` (hideout only) arms it; the clock starts at the first hit and the result
(damage / 5 s) shows over the dummy 5 s later; with no hit in 5 s it shows 0. Leaving the
hideout clears it. Mouse over a dummy: "Type /dps to begin". Sent as `S_DPS`.

## Residents (bots)

Austin's view: residents are the world's **civilization**, playing as players would.

- **Brain** (`kernel/src/brain.rs`): seeded persona, three layers (strategy, tactics at 2 Hz,
  reflexes). They hunt camps in their realm, dodge, use abilities, drink, loot, bank, upgrade
  from realm loot only (`wear_best_from_pack`), visit Pocket Dim for errands (about 20 of 150
  there at a time), raid lairs in **parties** of 5-10 gathered by the director
  (`Director::form_parties`, every 5 s), march through the Abyss, leave dungeons when the boss
  falls. They steer round each other and walls (A* via `nav.rs`), target only what they see.
  Once a wall makes them plan a way round, they keep to the plan until the straight line to
  where they are heading is open (`Brain::routing`); before 2026-12-13 they dropped it as soon
  as the next 4 tiles were clear, which at a lair doorway sent them back in to pace along a
  wall. Test `residents_walk_out_of_lairs_without_pacing`.
- **Market**: they **only sell** (never buy), at guide prices: surplus materials, potions,
  spare loot, keys, pet eggs. See [economy.md](economy.md).
- Daily gold: once per day of uptime. No gold from kills.
- Named from their seed (`social::resident_name`); names show on mouse-over.
- Load test: `bots` crate (separate fake network players), not to be confused with residents.
