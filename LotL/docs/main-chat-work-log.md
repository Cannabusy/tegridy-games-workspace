# Work done from Austin's main chat (outside the "Land of the Lost" project)

Austin, 2026-12-14 15:51 UTC: phase 8 dungeon work continues from his main Claude chat while
the "Land of the Lost" project's "Rebuild classes and gear" thread waits for its usage limit
(it resumes Wed 2026-12-16, 10 PM Central). His instruction: **when work resumes there, audit
everything listed here before touching anything**, and keep every change clearly logged and in
step with the master project. Each entry: what changed, where, how it was tested, what is left.
Newest at the end. The matching dated sections are in `HANDOFF.md`.

## 1. Primordial Grove (phase 8, danger 11), 2026-12-14

Picks up the step the main thread had reached ("Dungeon Primordial Grove (danger 11)"),
following `docs/content-design-2026-12-14.md` (Primordial Grove entry).

**Content (append-only rows, nothing renumbered):**
- `content/enemies.json` rows 109-116: Dire Wolf, Thornbeast, Wild Guardian, Sky Predator,
  The Ancient Stag (miniboss), The First Beast in three forms (`the-first-beast` wolf,
  `the-first-beast-bear` below 70%, `the-first-beast-avian` below 40%), the first shipped use
  of enemy forms (`becomes`). Stand-in skins: dire-wolf, beast-boar, golem, imp, war-rhino,
  beast-brown-bear.
- `content/shots.json`: `thorn`, `feather` (shapes, no picture yet).
- `content/world.json`: devices `bramble-thicket` (Brambles: hurts and slows, can be broken)
  and `elder-root` (the objective: three to restore before the boss can be hurt); dungeon
  `primordial-grove` (tier 10, danger 11, den style, verdant portal, status
  `automated-tests-passed`), its loot table (7 rows), blueprint row 9 (Heart of the Wild) and
  its forge plan, feats `grove-25` (title Wildborn) and `first-beast-50` (title Beastbane);
  `every-dungeon` raised to 14.
- `content/items.json`: registry row for `plan-forge-plan-9` (`lotl --item-registry content`).
- Portal source: Frostfang Reach's Rimeclaw Bear, Frostbite Hound and Old Tuskfrost drop it
  (10 in 1,000).

**Code (server-only, no protocol bump; still protocol 96):**
- `crates/kernel/src/world.rs` (monster death in `hurt_monster`): an enemy that changed form is
  credited as the row it began the fight as (`first_kind`), so loot tables, kill counts,
  blueprints, missions and feats name The First Beast whatever form it dies in.
- `crates/shared/src/content.rs` `remove_enemy`: refuses to remove an enemy another one
  becomes, and shifts `becomes` references when rows move (the editor would otherwise break
  the pack).
- `crates/shared/src/item.rs`: `PLANS` 8 -> 9.

**Tests:** `cargo test --release --no-fail-fast`: 324 passed, 0 failed. New or extended:
`encounters.rs` `the_primordial_grove_bosses_play_their_phases_and_forms`,
`a_boss_that_changed_form_leaves_its_own_rows` (fails without the credit change),
Grove added to `the_slice_dungeons_open_with_their_casts` and
`slice_dungeons_drop_their_own_tables`; `dungeon_runs.rs` real-damage runs (level 20, tier 10):
cleared by 5 of 6 parties (the knight + paladin pair lost); `content.rs`
`removing_keeps_every_reference_true` covers forms. `docs/content-status.md` regenerated:
14 dungeons, 3 meet the phase 8 standard. `cargo build --release` adds no warnings (the three
left were there before). A local server loaded the pack (117 enemies, 89 shots, 14 dungeons)
and a headless client joined and played 300 frames.

**Not done (left for the main thread or Austin):**
- The region outside the dungeon (terrain, populations, rare enemy): the open world has danger
  rings 1-10 only, so a danger 11 region needs the "danger past 10" world work the main thread
  owns. The dungeon is reached by portal from Frostfang Reach for now.
- Art: thorn and feather shot pictures, bramble and elder-root device pictures, real skins for
  the five new enemies and the bear and bird forms (all stand-ins). Listed in
  `docs/asset-mapping.md`.
- Pre-existing gap seen, not changed: `remove_enemy` does not shift dungeon loot `from`,
  blueprint `boss` or journey `boss` references either (editor only; the shipped pack is fine).
- Numbers (health, damage, odds, forge costs) are Claude's provisional picks for Austin's tuning.
- Not released: Austin decides when.

## 2. Lore and progression plan for danger 11-20, 2026-12-14

Austin (16:15 UTC) asked for specific enemies, sprites and biomes per level from the art we
have, some lore dungeons with lore-tied drops, and hidden story touches. Written as
`docs/lore-and-progression-plan.md` (a proposal; docs only, no code or content changed).
Linked from docs/README.md and Register 3 item 14. Order of work from here: 13 Crownless Keep,
14 Deadman's Crossing, 15 Blacksite, 16 Broken Hour, 17 Hollow Prison, 18 Reflection,
19 Uncreation, then fragments and rare wanderers, then danger 1, 6, 7, 8.

## 3. Drop rate calculator, 2026-12-14

Austin asked for a local tool to check loot without grinding. `tools/drop-calc/` (tools only,
no game code or content changed): `python tools/drop-calc/build.py --test` compiles the
game's loot code and content pack to WebAssembly and writes `tools/drop-calc/drop-calc.html`
(not committed). `sim/src/lib.rs` `Sim::one_kill` mirrors `World::roll_loot`; its test
`matches_the_real_world` compares it with kills in a real `World`. **To audit:** after any
change to `roll_loot`, update `one_kill` and rerun `build.py --test`; after each new dungeon,
rerun `build.py` so the page lists it. Limits: tools/drop-calc/README.md.

## 4. Crownless Keep (phase 8, danger 13), 2026-12-14

**Content (append-only):** enemies rows 117-123: Fallen Knight (black-knight), Royal Archer
(shade-archer), Grave Mage (skeleton-mage), Executioner (skeleton-berserker), Spectral Soldier
(grave-knight; the King's army), The Usurper (dread-knight, miniboss), The Fallen King
(death-lord: spectral army guards him at 75%, drains behind a healing shield at 45%, army rises
again at 20%). Devices `grave-mist` (curses) and `royal-banner` (objective, three to raise).
Dungeon `crownless-keep` (tier 10, danger 13, keep style, arcane portal; portal drops from
Grave Knight, Ossuary Brute, Sir Mordrake at 10 in 1,000), loot table of 9 rows (the Fallen
King set pieces and The Last Ballad set; the Usurper keeps the King's Crownless Signet while
the King drops the Usurper's Plate: the first paired drop of the lore plan), blueprint 10
(Kingsbane) and its plan, feats `keep-25` (Kingmaker) and `fallen-king-50` (Regicide);
`every-dungeon` 15. `item::PLANS` 10. No code change beyond that constant; no protocol bump.

**Tests:** 325 passed, 0 failed. New `the_crownless_keep_bosses_play_their_phases`; Keep added
to the cast, loot-table and real-damage tests: cleared by 6 of 6 parties.

**Not done:** region outside (see section 5, M3); stand-in skins (section 5, M2).

## 5. Austin's directions, 2026-12-14 16:24 UTC

Austin, word for word: "yep, i even added voicelines for the abyss boss (the demon causing the
dimensional incursions) thats the entire basis a mage whos voice you hear as an intro tells you
the short story quickly describing the goals of the game and why and that they will be safe in
her pocket dimension anytime they need to regain their strength to continue the good fight in
less words lol. the more i go down the rabbit hole the more i like the story and concept of the
game in its entirety. we should worry about finishing everything we can before pushing to live
server. we dont need to use placeholder sprites there are literal thousands of each kinda sprite
we need look into the assets that are uploaded to the directory or check github there are
literal shit tons just use what isnt being used, and you should expand world region to 20 like
ive mentioned previously in other threads. if each worlds realm has its own instance it can
realistically be as big as we want it to be maybe even practically infinite but we only want it
to go to level 20. and yeah that lore does sound cool i like it lets keep going. and no seasonal
world event bosses should only spawn a dungeon specific to their season/enemy type in other words
his own dungeon for each event boss we make. A lot of the higher tier dungeons in higher
difficulty could also optionally drop from elites in those difficulty levels. still waiting on
that calculator to test through all current enemy drop rates"

Recorded as Register 3 items M1-M6 in consolidated-requirements.md. Release of Primordial Grove
is held (M1).

## 6. Grove beasts on real art (M2), 2026-12-14

**Changed:** `content/skins.json` gains four rigs and five skins: `grove-ancient-stag`
(pet sheet `beast-stag`, 1.25x), `grove-first-beast-bear` (`beast-grizzly`),
`grove-thornbeast` (`dino-stegosaurus`), `grove-wild-guardian` (`beast-mammoth`), and
`grove-first-beast-wolf` (the Dire Wolf art, 1.45x, darker). `content/enemies.json`: the
`skin` field of thornbeast, wild-guardian, the-ancient-stag, the-first-beast and
the-first-beast-bear now names them (rows edited in place; no id, row or order change).
New `tools/beast_skins.py` (adds the pet-sheet rigs; skips ids already there) and test
`crates/draw/tests/enemy_art.rs` (every enemy skin draws; it fails if a folder or file
name is wrong). Server-only content plus a test: no protocol bump.

**Checked:** 326 tests pass; a headless client against a local server warms every skin with
no sheet problems; a side-by-side picture at game scale checked size and foot placement
against the Dire Wolf and War Rhino.

**Still missing (Austin's art):** a bird of prey for Sky Predator and the First Beast's bird
form (still `imp`); pictures for shots `thorn`, `feather` and devices `bramble-thicket`,
`elder-root`, `grave-mist`, `royal-banner`. The repo and Austin's other GitHub repositories
have none; the asset archives in his "Land of the Lost" project are too large to open from
here. The Keep's undead knight and skeleton skins are real art that fits, so they stay.

## 7. Open world to danger 20 (M3): parked on a branch, 2026-12-14

**Found:** every realm, Pocket Dim and the dungeon strip sit in one map, and positions travel
as 1/16 tile in a u16, so the whole map must stay under 4,096 tiles across
(`a_full_realm_opens_the_next`). At 200 seats today's 1,120-tile island makes it 3,682; the
most an island can be is about 1,250. Twenty rings therefore fit only at about half the
width of today's ten, and the levelling rings 1-10 would get about a quarter of today's land.

**Done, on branch `lotl/world-20-rings-wip` (db7c4db), not on main:** `terrain::RINGS` 20,
island at the wire's limit (`TILES_PER_ROOT_SEAT` 89), `config::DROPS` to 20, realm tiers
11-20 in world.json, lairs per ring halved and placed before prefabs, metals three rings
each, coal from ring 9, and test fixes. Still failing there: the 200-resident load test
sees fewer fights (142 bullets, wants 200) and the Quarantine Sector real-damage run.

**Waiting on Austin:** whether to (a) take that version, rings half as wide, or (b) first
change how positions are sent (each realm's positions relative to its own square) so islands
can grow to hold twenty full-width rings. (b) is a protocol change in the frame and client
code that the "Rebuild classes and gear" thread owns; audit together.

## 8. Realm elites drop higher dungeons' portals (M4), 2026-12-14

**Changed:** dungeon rows may name `realm_elites` `{from_ring, per_1000}`
(`DungeonDef::realm_elites`, read and written in `content.rs`, counted as a way in by
`report.rs`). In `world.rs` a lair boss out in the realm (the same test as `elite_slain`) in
that ring or further out rolls for the portal, after the dungeon's own `dropped_by` roll, and
the portal opens where it fell (`DROPPED_SECS`, like any dropped portal; tuned by the PORTALS
knob). world.json: Primordial Grove from ring 9 at 6 in 1,000; Dead Observatory and Crownless
Keep from ring 10 at 5 in 1,000. When the world reaches danger 20 (M3), set each from the
ring of its own danger instead.

**Tests:** new `realm_elites_far_out_leave_portals_to_higher_dungeons` (encounters.rs): an
elite inside the ring opens nothing, one from it out opens the Grove. 327 passed, 0 failed.
Server-side rule and content only: no protocol bump.

## 9. World event bosses' own dungeons, first four (M5), 2026-12-14 (protocol 97)

**Rule:** dungeon rows may carry `"event": true` (`DungeonDef::event`). In `event_slain`
(journeys.rs) the event boss's own dungeon (the event row whose `dropped_by` names it) opens
where it fell for `dungeon::EVENT_PORTAL_SECS` (120 s, no pocket held back) and a news line
names it. The ordinary drop loop in `world.rs` skips event rows, so killing the same enemy
outside an event opens nothing. `DungeonDef::keyed()` (not legendary, Overgrown or event) now
decides shop keys (`town.rs`), the reward key and missions (`journeys.rs`). `report.rs` counts
an event boss as a way in.

**Forge plan id fix (shared):** plan ids were `0x280 + row`, but low bytes 140-141 (and the
other page-0-only stackables) cannot be used on any page, so rows 12 and 13 would have read as
potions. `item::plan_id`/`plan_row` skip those bytes; rows 0-11 keep their ids (test in
workshop.rs). With the shop catalogue change this is protocol 97.

**Content (append-only):** enemies rows 124-134: Gharak the Riftborn, Korrgath, The Herald of
Ash, The Dread Sovereign Enthroned, Foundry Sentinel, Spark Wisp, The Overseer, Golem Prime
Heart of the Forge, Snowpelt Tiger, Hoarfang, Rimefather King of the Long Winter (all real art,
see asset-mapping.md). Devices `breach-anchor`, `sovereign-seal`, `forge-core`,
`frozen-hearth` (objectives) and `black-ice` (hazard). Dungeons `titans-breach`, `dread-court`,
`prime-foundry` (tier 6, danger 8) and `rimefathers-hall` (tier 7, danger 9), each with a
miniboss, a four-phase boss (adds, shield, hazard, enrage, stagger), an objective, a loot
table of existing Untiered pieces (paired drops: Hoarfang gives Yesterday, Rimefather
Tomorrow), blueprints 11-14 with plans, and two feats each (titles Titanbreaker, Giantsbane,
Unbowed, Dreadbane, Forgebreaker, Scrapper, Winterborn, Thawbringer). `item::PLANS` 14. The
tour feat stays at 15: it counts dungeons without `event`. Device pictures for these and for
the older `elder-root`, `bramble-thicket`, `royal-banner`, `grave-mist`,
`observatory-instrument`, `containment-control` (M2). Lore in lore-and-progression-plan.md.

**Tests:** 329 passed, 0 failed. New `every_event_boss_opens_its_own_dungeon` (journey.rs),
`the_event_dungeon_bosses_play_their_phases` (encounters.rs); the Frostfall event test now
checks Rimefather's Hall opens; the four added to the cast, loot-table and real-damage tests.
Real-damage runs (level 15 gear 7, the Hall level 16): Breach 5 of 6 parties, Court 6, Foundry
6, Hall 3 (the knight + paladin pair and the party of eight ran out the 600 s clock with
people alive: **to audit**, likely the harness in the cave layout). At level 14 gear 6 most
parties died, so these are for parties a little past the event boss's ring. Numbers are
Claude's provisional picks for Austin's tuning. Drop calculator rebuilt.
Rimefather's shield was eased (8 hits, heals 10%) after the first runs showed it healing back
above its phase faster than steady damage broke it.

## 10. Instances and a world to danger 20: the design (M7, M8), 2026-12-14 (docs only)

Austin's answer to the map question of section 7 (17:29 UTC, word for word):

> ive described many times to that chat to try to make it use different instances for things
> and it doesnt listen, if you can do that safely yeah, we alway want to improve
> architecturally to handle scaling at great heights if we were to miraculously hit 20000+
> players in a huge growth spurt after release we have to be able to manage that feat you
> know? since we are fully building the entire game engine and backend with rust we have
> slight advantages over those who use unity/unreal engine/godot for their games. think of how
> large the runescape map is. we want every realm to be fully procedurally generated
> increasing difficulty outwards from the entrance (i had also thought of picking really good
> lore friendly/similar names for the realms and the names could influence the weight for
> specific biomes/realm modifiers/procedural generation seed influence) if we are continuing
> to dive into the lore of the game and bosses its a good plan in my opinion but i dont think i
> ever managed to get that workspace to even document this idea. so worlds (servers are
> worlds) ended up as a flat pancake with every instance packed on it which wasnt my intention
> i wanted to absolutely improve network performance and reliable client connection and play
> without any problems as efficiently and cleanly as possible. is that a better answer to your
> question?

What this commit does: writes the design as ARCHITECTURE-SPEC.md section 4b (instance model,
lifecycle, viewer-relative positions on the wire, `S_ENTER`, per-instance sparse interest
grids, transfers, threads then processes, chunk-generated realms with danger rising outward
to 20, name-weighted realms, stages A-G, saves). Register 3 gets M7 and M8; M3 now points at
stage D. architecture.md "The map and instances" carries a note that it is changing. No code,
no protocol change.

Notes for the audit:
- The name idea was recorded once, in one line of the directive addendum (2026-12-14,
  "procedural settings weighted based on dimension name"), and in the decision log; 4b.8 is
  its first design.
- Numbers in 4b (ring width about 110 tiles, realm about 4,500 tiles across, hideout and
  dungeon idle times) are first picks for Austin to tune.
- Next: stage A (server only), then B. The event boss dungeons for Vaela, the Thornmother,
  Solgarath and the Hollow Harvester (M5) and phase 8 dungeons 14-19 are still open.

## 11. Instance plan stage B: positions read nearest the viewer (M7), 2026-12-14 (protocol 98)

Files: `protocol/src/lib.rs` (`wire16`, `near16`, PROTOCOL 98, test
`positions_wrap_and_read_back_nearest_the_viewer`), `server/src/frame.rs` (`wire` wraps
instead of clamping), `client/src/game.rs` (`anchor` from the snapshot head; entity records and
volleys read with `near16`), `bots/src/main.rs` (same). Docs: protocol.md row 98,
ARCHITECTURE-SPEC.md 4b.4 and the stage table, architecture.md "The map and instances",
Register 3 M7. To audit: ground bags and portals still absolute (by design until stage C/D).

## 12. Austin on waystones, generation and scale (M9-M13), 2026-12-14 (docs)

Austin, 18:07 UTC (word for word):

> instead just have waystones across the minimap you can see via tiny icon like other stuff,
> and allow hover to show the name difficulty and click to teleport with 10s teleport delay
> also allow same option for friend icons on map. and the server should fully generate the
> world so that every tile is pre-existent when a fast moving group of players runs across
> multiple tiles quickly we shouldnt get requests to generate from client if it already exists
> its even less on the client/server in real-time too. if we keep vps capped at 2000 per
> machine (2 worlds per server/vps) we could scale like this, and test limits to see how much
> 1 vps can handle. wont really know what exactly we can handle until we finish all
> mechanics/network stuff etc.

Austin, 18:07 UTC, a moment later (word for word):

> no click to teleport if the user has teleported it starts the 10s timer before they can
> teleport again.. its to keep people from spam teleporting around

So the 10 seconds is a cooldown after any teleport, not a delay before one. ARCHITECTURE-SPEC.md
4b.7 (2,000 per machine, two worlds, load test stage L) and 4b.8 (realms generated whole
before anyone enters; waystones and friend icons on the minimap, hover and click, 10 s
cooldown; stage T) and the stage table are updated; Register 3 M9-M13. Open for Austin:
whether a waystone a character has never reached can be used.

## 13. Instance plan stage C1: each place keeps its own tiles (M7), 2026-12-14 (no protocol change)

`terrain::Grid`: every realm's island, Pocket Dim's platform and each dungeon slot is now its
own grid; the single map-sized array (`Terrain::tiles`) is gone, and nothing is stored for the
sea between the squares or the rock between the slots. `Terrain::tile` finds the grid by
arithmetic on the layout (`grid_index`), `set_tile` writes, `grid_for(space)` gives the
renderer a place's grid. Changed: `shared/src/terrain.rs` (install moves the island's tiles in
instead of copying; carving, gates, Pocket Dim and the hideout write their own grid),
`draw/src/gfx.rs` (`Ground::origin`), `client/src/render.rs`, `editor/src/places.rs`,
`draw/examples/overview.rs`, `kernel/src/nav.rs` and `kernel/tests/kernel.rs` (tests write
through `set_tile`). New test `each_place_keeps_its_own_tiles_and_reads_as_the_one_map_did`:
prints of every tile of two whole maps (with dungeons of every style carved and an Abyss gate
opened) taken from the old array before the change match after it, and less than half the old
array's size is stored. Same tiles on both sides, so no protocol bump. To audit: speed of
`Terrain::tile` (a few more branches than one array index).

## 14. Stage T: friends on the minimap, click to teleport, 10 s cooldown (M10, M11), and Austin on waystones, 2026-12-14 (protocol 99)

Austin's answer on waystones (18:15 UTC), word for word: "yeah we can save progress on
waystones per realm an wipe progress on realm close". Recorded in ARCHITECTURE-SPEC.md 4b.8
and the register (M9); built at stage D.

Stage T. Server (`server/src/game.rs`): `mate_lists` works out, for every player out in a
realm, the friends (their own list) and clan members out in the same realm, anywhere in it;
`mates_out` sends each player `S_MATES` once a second when it changed, with the seconds left
on their teleport cooldown (`tp_wait`, now rounded up: under a second left used to count as
none, so the cooldown was really about 9 s). `TP_COOLDOWN` (10 s) is documented as the one
cooldown after any map teleport. `social.rs` `friends_lower`, `clans.rs` `clan_of` (so pairs
are compared without scanning every clan). Protocol (`protocol/src/chat.rs`): `S_MATES` 0x29,
`Mate`, `mate_tile`/`near_tile` (whole tiles wrapping every 65,536, so a realm of any size
works). Client: `Game::mates`, `Game::tp_ready_at`; the minimap (`ui.rs` hud) draws friends
and clan members in view as before plus those the server lists out of view; hovering one says
who, then "Click to teleport" or "Teleport in N s"; a click sends `/tp name`, which the server
checks as before (`teleport_check`). Not offered in Pocket Dim, dungeons or the hideout, where
the minimap shows that place. Tests: `mates_tests` (2) and the `S_MATES` round trip in
`names_and_ignores_round_trip`; full suite 333 passed, 0 failed. Bots (20): all in, snapshot
gap p99 70 ms; tick p99 8.5 ms against the check's 8 ms, the same as this machine gives with
nobody playing (8.3 ms just before), so it is the machine. To audit: the cost of
`mate_lists` at a full realm (pairs of players in one realm, once a second).

## 15. Instance plan stage D1: monster ids per place, bag and portal positions without a size limit (M7), 2026-12-14 (protocol 100)

Why first: the world already holds 35,203 monsters at 200 seats (five realm blocks of about
6,600 slots each, plus 2,298 in dungeon pockets), and a monster went on the wire as
`MONSTER_BIT | index`, 15 bits, so indexes past 32,767 wrapped onto others (harmless only
because those were in other places). Realms twice as wide (stage D2) need about four times
the monsters, so ids had to stop being global first.

Kernel (`world.rs`): `World::monster_tag`/`monster_tags` (`MonsterTags`): a realm's monster is
numbered within its realm's block (blocks are fixed at world creation, so the number is stable
while the realm lives and nobody ever sees two realms at once: they are 64 tiles apart and a
viewer's area is 24 tiles); every other monster (dungeon pockets, event bosses, adds) is
numbered past the largest block, the same for everyone. `monster_tags_fit` says whether a world
fits. Server `frame.rs` uses it. Protocol: `wire32`; loot bags (`S_INV`) and portals
(`S_PORTALS`) carry u32 positions (they could be anywhere on the map and were read as absolute
u16, which would break past 4,096 tiles); `BAG_BYTES` 72, `PORTAL_BYTES` 16. Client reads them
with `u32_at`. New test `monster_tags_are_unique_where_anyone_can_see_them`. Full suite 334
passed, 0 failed. Bots (20, against 200 seats): all in, snapshot gap p99 70 ms, tick p99 9.0 ms
(this machine's floor is about 8.3 ms with nobody playing). To audit: that no client code keys
anything else on a monster's entity id across places.

## 16. Instance plan stage D2: twenty danger rings, realms twice as wide (M3, M8, M4), 2026-12-14 (protocol 101)

Austin: the open world goes to danger 20 (Register 3 M3), harder outward from the entrance
(M8). Rings keep their width (about 43 tiles), so the island doubles: `TILES_PER_ROOT_SEAT`
80 to 160 (about 1,960 tiles at 150 seats, 2,262 at 200; the whole map 7,040 tiles across,
which positions allow since stages B, C1 and D1). `terrain::RINGS` 20, and with it
`config::MAX_TIER`, `content::REALM_TIERS`, the danger colours on the HUD and the admin spawn
range.

Folded in from branch `lotl/world-20-rings-wip` (db7c4db, its two failing tests now fixed):
`realm.tiers` rows 11-20 in world.json (plain and harsh picks from enemies already in the
pack), `config::DROPS` rows 11-20 (less ore, more essence outward), lair boss pick spread over
rings 3-10 with the last bosses standing past 10, busier first rings kept as a list, ore and
coal by ring in `gather.rs` (metal steps up every three rings, coal from 9). Mine: regions
(`zones.rs` `SPANS`, several spans a region) reuse the ten regions across 11-20 (listed in
world.md); points of interest reach the new rings (irradiated bunker 6-18, quarantine zone
6-14, overrun hospital 7-15, renegade fortress 8-16, hulk crater 9-20, more of each); the
realm-elite portals now start at each dungeon's own danger (Grove 11, Observatory 12, Keep 13).

Kept as it was, for Austin to decide: the Wilderness (PvP where enabled, 10 s out of combat to
teleport) still starts at ring 9 and now covers rings 9-20.

Cost, measured on this machine at 200 seats, one world, no players: tick 13.3 ms against
7.1 ms before (117,850 monster slots against 35,203). Two cuts: the snapshot frame's per-cell
tables became sparse (only the cells holding anything, found with a two-pass radix sort;
dense tables over 780,000 cells cost 16 ms with three worlds on the machine), and the monster
step skips sleeping slots (`respawn_at == u32::MAX`, three in four of them: the realms not open)
instead of copying each out and back. Now 10.5 ms (sim 5.0, frame 5.1), 96 MB. Bots (20): all
in, snapshot gap p99 74 ms; tick mean 13.7 ms, p99 22.6 ms of the 33 ms budget (the bots
check's 8 ms line failed before this stage too). The rest of the cost is the live monsters of
the open realm (four times as many) and the frame rows built for all of them every tick, wanted
or not: the next cut is building rows only for cells a player can see, before the load test
(stage L).

Tests moved by the bigger ground (none of them about rings): abilities, devices and forms
scenes now put every other monster within 48 tiles to sleep (a roamer walked in and fought the
character); the sorcerer and archer scenes take the first open spot or side (from the branch);
`a_full_realm_opens_the_next` checks the map against 65,536 tiles (whole-tile u16 is what is
still sent) instead of 4,096; the C1 map prints are taken again (the ground changed, the
storage did not); the lair test uses a full-size 1,920-tile island; the real-damage runs: every
party of four or more clears Quarantine Sector (the pair and the solo knight lost close runs in
the new world), and the pinnacle may take up to seven worlds for the party of eight (it clears
in two of five before and in the third world now). Full suite passes.

Art: shots `thorn` (Primordial Grove's) and `feather` (Sky Predator's) were plain shapes. From
Austin's 2d-art repository (effects.zip is the PVFX pack already in art-src): `thorn` is
`projectiles/thorn-shot-flight`, `feather` is `wind/wind-blade` (a wing's cut of air; a fit,
there is no feather), via `tools/import_vfx.py`.

To audit: the realm-elite rings (M4); the region spans for 11-20 until regions of their own
come; whether the Wilderness should start further out; the tick cost above.

## 17. Austin's 2d-art repository catalogued (2026-12-14)

Austin gave his art repository (`Cannabusy/2d-art`, 41 zips in Git LFS). Listed every zip's
contents from its directory without unpacking: `docs/art-catalogue-2d-art.md`. Most packs are
the ones the import tools already read. All enemies in the danger 11-20 plan have real skins
(the Grove beasts were swapped earlier today) except Sky Predator and the First Beast's bird
form: no bird of prey exists in any pack, so they stay on `imp` and the bird sheets were asked
of Austin. Also missing: drone art (Blacksite, Drone device kind). Beholder, Golem2 and Plant1
are small 4-facing pixel art, unlike every other enemy, so left unused. The catalogue lists
unused art per unbuilt dungeon, to import only when each is built.

## 18. No Wilderness, one teleport cooldown; Austin's small pixel art (2026-12-14, protocol 102)

Austin (20:27 UTC): PvP is gone for good (maybe an arena event one day), so the Wilderness and
its fight lock go too; every teleport works the same, with the 10 s cooldown. 4-facing enemy
art is fine (only player classes need 8). No bird art exists anywhere: the First Beast's bird
form stays on the winged imp ("the shapeshifter had a hiccup"). He uploaded drone sheets, a Bat
pack, a top-down hunt animals pack and an animated traps pack.

- **Kernel owns the cooldown.** `Character::combat_until` became `tp_ready`; any teleport (R
  home from a realm, or to a friend or clan member) sets it to now + `TELEPORT_COOLDOWN` (10 s,
  `class::TELEPORT_COOLDOWN_SECS`, was `TELEPORT_CALM_SECS`). Hits no longer lock anything.
  Recall from the hideout is unchanged. The server's own `tp_ready` map is gone; `/tp` and the
  minimap click read the kernel.
- **Map.** The red Wilderness Ditch is no longer laid (tile 13 kept, never renumbered).
  `WILD_RING` became `OUTER_RING` (9): scorched ground and the two Overgrown portals still start
  there. `in_wilderness` deleted; the PvP bullet code stays switched off for a possible arena.
  Terrain prints re-recorded.
- **Wire (102).** `SELF_COMBAT` removed; `SELF_TP_SHIFT` (4) carries the cooldown's seconds.
  The client's top-right box now reads "Teleport  N s" while the cooldown runs; the danger note
  lost its "Wilderness" word. Editor text no longer mentions the ditch.
- **Art.** New `tools/import_small.py` (4-facing or 1-facing pixel art, whole-pixel scale).
  Sky Predator is now its own `sky-predator` skin: the black grouse's flight cycle (4 facings),
  with hurt and death. Devices that were plain markers now have pictures: Snare Trap (large bear
  trap), Turret (rusty gun), Mine (mine drone), Seeker (electric drone). Sources kept in
  `art-src/small/`. The electric drone's attack, death and explosion sheets wait for Blacksite's
  Assault Drone and a Drone item kind. Bat, the other animals and the other traps are catalogued
  only (`art-catalogue-2d-art.md`). Beholder, Golem2 and Plant1 are now usable.

Changed: `kernel/src/world.rs`, `kernel/src/devices.rs`, `kernel/src/config.rs`,
`shared/src/class.rs`, `shared/src/terrain.rs`, `protocol/src/lib.rs`, `server/src/frame.rs`,
`server/src/game.rs`, `client/src/ui.rs`, `client/src/game.rs`, `client/src/main.rs`,
`editor/src/panels.rs`, `kernel/tests/kernel.rs`, `content/enemies.json`, `content/skins.json`,
`content/sprites/chars/sky-predator/`, `content/sprites/props/` (four `dv-` pictures and index),
`tools/import_small.py`, `art-src/small/`; docs world.md, client.md, gameplay.md,
social-and-admin.md, vision-and-rules.md, roadmap.md, protocol.md (102), ARCHITECTURE-SPEC.md,
consolidated-requirements.md (M11), asset-mapping.md, art-catalogue-2d-art.md, README.md.
No release.

## 19. Waystones (2026-12-14, stage D3, protocol 103)

Austin's Register 3 M9 and his 18:07 and 18:15 UTC words: waystones across each realm as tiny
minimap icons, hover for name and difficulty, click to teleport, 10 s cooldown after any
teleport; a waystone works only once reached, kept per realm, wiped when the realm closes.

- **Placement** (`shared/src/terrain.rs`): the realm generator places them after the lairs,
  from ring 2 out, `1 + ring / 5` in each ring on a full-sized realm (53 in all; one every
  fourth ring on a small one), at most 64. Each stands on a 5x5 road plaza, roads join it to the
  network, and it gets a name from the new `WAYSTONE_NAMES` (72 names; lore riffs on the
  Architect's drafting: seams, hinges, margins, "The First Draft") that no other in the realm
  shares. Client and server place them from the same seed, so nothing about them is sent.
- **Unlocking** (`kernel/src/world.rs`): every fifth tick a character out in a realm marks the
  waystones within 4 tiles (`Character::waystones`: per realm, the island's seed and 64 bits).
  A new island in that realm has another seed, so its stones are found afresh. Not saved.
- **Teleport**: `Command::Waystone { index }` / `ACT_WAYSTONE` (12), checked by
  `World::waystone_check` (out in that realm, open, reached, alive, cooldown over); lands just
  south of the crystal and starts the shared 10 s cooldown.
- **Wire (103)**: `S_MATES` carries the reached bits (u64) after the wait.
- **Client**: the crystal (PVFX `ambient/crystal-glow`, imported by `tools/import_vfx.py` as
  the prop `waystone`), faded until reached, its name over it while you stand by it; a tiny
  crystal on the minimap, bright once reached; hover shows the name and "Danger N", then
  "Click to teleport", "Teleport in N s" or "Not reached yet".

Changed: `shared/src/terrain.rs` (Waystone, names, placement, plazas, test, prints re-recorded),
`kernel/src/world.rs`, `kernel/tests/kernel.rs` (new test), `protocol/src/lib.rs` (103,
`ACT_WAYSTONE`), `protocol/src/chat.rs` (`S_MATES`), `server/src/game.rs`,
`client/src/{game,ui,main,render,props}.rs`, `tools/import_vfx.py`,
`art-src/vfx/pvfx/ambient/crystal-glow`, `content/sprites/props/{waystone.png,index.json}`;
docs world.md, client.md, gameplay.md, protocol.md (103), ARCHITECTURE-SPEC.md (stage D3),
consolidated-requirements.md (M9, M10, M11). No release.

## 20. The Broken Vow: Vaela the Heartrender's own dungeon (2026-12-14, Register 3 M5, protocol 104)

Austin's 16:24 UTC words: each seasonal or world event boss opens only its own dungeon. Fifth
of eight, after the four in section 9: Heartsong's Vaela the Heartrender.

- **Dungeon** `the-broken-vow` (tier 7, danger 9, keep, ember portal, colour #FF5A7A):
  `"event": true`, `dropped_by: ["heartrender"]`, opens only where Vaela falls as the world
  event (Heartsong, Feb 7-21). Objective: light three Vow Candles (new device `vow-candle`).
- **Enemies** (6, all new rows, all on unused art from Austin's 2d-art `demons.zip`):
  Kindled Imp (Imp 5), Crimson Votary (Demon Spawn 5), Vowbanner Imp (Imp 3), Heartthorn
  Fiend (Demon Beast 2); miniboss Caddric, the Oathsworn (Demon Elite 5; two phases, calls
  Votaries, stagger); boss Vaela, Keeper of the Broken Vow (the event boss's `flame-knight`
  skin; four phases: guarded Vowbanner Imps and Fire Pools at 75%, a shield at 45%, Heartthorn
  Fiends at 20%; enrage at 240 s; stagger). Numbers follow Rimefather's Hall, its peer.
- **Loot** (existing Untiered pieces that dropped nowhere): Ashen Plate, Sacred Flame, Crown
  of Thorns; Caddric drops Twin Soul and Vaela drops Unbroken Promise (paired rings: the
  knight who kept his oath, the bride whose vow broke); Forge Plan 15.
- **Blueprint 15**: Oathkeeper from Vaela (10 kills, gold, 25 ingots, 25 essence, Knightly
  Longsword, forge tier 2). `item::PLANS` 15, protocol 104.
- **Feats**: Clear The Broken Vow 25 times (title Vowbreaker), Slay Vaela 50 times (Heartmender).
- **Art**: `tools/import_art.py` zip key `demons2` (Austin's `demons.zip`, `Demons/<name>/`),
  five new skins; `tools/import_vfx.py` device `vow-candle` (PVFX ambient/candle-flame).
- **Tests**: encounters (cast, tables, both bosses play their phases), dungeon_runs (real
  damage runs, cleared by most parties), journey (five event dungeons).

Changed: `content/{enemies,world,items,skins}.json`, `content/sprites/chars/{oathsworn-knight,
heart-fiend,banner-imp,crimson-votary,kindled-imp}`, `content/sprites/props/{dv-vow-candle.png,
index.json}`, `art-src/vfx/pvfx/ambient/candle-flame`, `shared/src/item.rs` (PLANS),
`protocol/src/lib.rs` (104), `kernel/tests/{encounters,dungeon_runs,journey}.rs`,
`tools/{import_art,import_vfx}.py`; docs world.md, gameplay.md, lore-and-progression-plan.md,
asset-mapping.md, art-catalogue-2d-art.md, consolidated-requirements.md (M5), protocol.md
(104), content-status.md. Drop calculator rebuilt. No release.

## 21. Economy, loot and monetization audit package (2026-12-14, tooling only)

Austin asked for an external audit package (16 sections). Built from code, nothing invented,
no balance change, no deploy. Audit this before relying on it:

- `tools/audit-export/exporter/src/main.rs`: read-only exporter over `lw-shared`, `lw-kernel`,
  `lw-protocol`. Copies the client's `icon_key` (keep in step with `client/src/assets.rs`).
- `tools/audit-export/build_package.py`: joins exporter output, `manual/`, the calculator,
  icons and source; writes schemas, `validation_report.md/json`, `data_dictionary.md`.
- `tools/audit-export/manual/`: hand-researched JSON with code references, `FINDINGS.md`
  (possible bugs and doc/code mismatches found while reading, none fixed: they need Austin).
- `tools/drop-calc/sim/src/lib.rs`: `one_kill` now takes the game's key and tick and uses
  `roll` with the game's purposes (gear, loot, pet find, portal salts), realm elites, all 20
  dangers; `exact_json` gives exact per-kill chances. Tests `exact_match_realm`,
  `exact_match_lair_elites`, `exact_match_dungeons`, `exact_agrees_with_runs`.
- `tools/drop-calc/template.html`: materials boost, seed, elites, exact panel, batch, JSON.

Unfinished: no production telemetry (server unreachable from the build machine), VPS cost and
specs, a p95 tick figure, art for 59 items without an atlas cell.

## 22. The Everspring: the Thornmother's own dungeon (2026-12-14, Register 3 M5, protocol 105)

Sixth of eight world event boss dungeons: Bloomtide's Thornmother (`bloom-warden`).

- **Dungeon** `the-everspring` (tier 7, danger 9, den, verdant portal, colour #9BE05A):
  `"event": true`, `dropped_by: ["bloom-warden"]`, opens only where the Thornmother falls as the
  world event (Bloomtide, Mar 20-Apr 20). Objective: tend three Unwilting Blooms (new device
  `unwilting-bloom`). New hazard device `pollen-haze` (pulses 25%, leaves players weak 2 s).
- **Enemies** (6 new rows, all on Austin's unused 4-facing 2d-art packs Plant1 and Golem2, via
  `tools/import_small.py`): Snapjaw Bloom, Bulbspitter (sickening spores), Thornmaw, Rootbound
  Golem; miniboss Bramblewarden (two phases, calls Snapjaw Blooms, stagger); boss The
  Thornmother, Keeper of the Everspring (the event boss's `tribal-shaman` skin; four phases:
  guarded Bulbspitters and Pollen Haze at 75%, a shield at 45%, Rootbound Golems at 20%;
  enrage at 240 s; stagger). Numbers follow Rimefather's Hall and The Broken Vow.
- **Loot** (Untiered pieces that dropped nowhere): the whole Wild Hunt set (plate, garb and
  vestment from the dungeon, Ring of the Hunt from Bramblewarden), Heart of the Elder Oak
  from the Thornmother, Forge Plan 16.
- **Blueprint 16**: Heart of the Elder Oak from the Thornmother (10 kills, gold, 25 ingots, 25
  essence, Charm of the Grove, forge tier 2). `item::PLANS` 16, protocol 105.
- **Feats**: Clear The Everspring 25 times (Seasonturner), Slay the Thornmother 50 times
  (Thornbreaker).
- **Tests**: encounters (cast, tables, both bosses play their phases), dungeon_runs (real
  damage runs, cleared by most parties), journey (six event dungeons).

Changed: `content/{enemies,world,items,skins}.json`, `content/sprites/chars/{snapjaw-bloom,
bulbspitter,thornmaw,rootbound-golem,bramblewarden}`, `content/sprites/props/{dv-unwilting-bloom,
dv-pollen-haze}.png` and `index.json`, `art-src/small/{plants,golems}`,
`art-src/vfx/pvfx/nature/{sprout-burst,pollen-drift}`, `shared/src/item.rs` (PLANS),
`protocol/src/lib.rs` (105), `kernel/tests/{encounters,dungeon_runs,journey}.rs`,
`tools/{import_small,import_vfx}.py`; docs world.md, gameplay.md, lore-and-progression-plan.md,
asset-mapping.md, art-catalogue-2d-art.md, consolidated-requirements.md (M5), protocol.md
(105), content-status.md. Drop calculator rebuilt. No release.

## 23. The Last Noon: Solgarath's own dungeon (2026-12-14, Register 3 M5, protocol 106)

Seventh of eight world event boss dungeons: Sunfire's Solgarath (`sun-wyrm`). Austin then put
the last one (the Hollow Harvester's) at P3, after the stability pass (21:46 UTC), so dungeon
work pauses here.

- **Dungeon** `the-last-noon` (tier 7, danger 9, den, ember portal, colour #FFC040):
  `"event": true`, `dropped_by: ["sun-wyrm"]`, opens only where Solgarath falls as the world
  event (Sunfire, Jun 21-Jul 20). Objective: turn three Stilled Sundials (new device
  `stilled-sundial`). Hazard: the existing `scorch`.
- **Enemies** (6 new rows on the dinosaur pet sheets via `tools/beast_skins.py`): Noon Raptor,
  Sunstalker, Spitfang (sickening bile), Sunhorn; miniboss Ashjaw, the Noon Tyrant (armoured
  T-rex; two phases, calls Noon Raptors, stagger); boss Solgarath, the Sun That Would Not Set
  (the event boss's `dragon-knight` skin; four phases like its peers: guarded Spitfangs and
  scorch at 75%, a shield at 45%, Sunhorns at 20%; enrage 240 s; stagger).
- **Loot** (Untiered pieces that dropped nowhere): Shattered Sky, Skybreaker, Dustwalker Coat;
  Ashjaw drops the Quiver of Falling Stars, Solgarath the Disc of Ra; Forge Plan 17. Lore riff:
  the falling sky the great beasts never saw.
- **Blueprint 17**: Shattered Sky from Solgarath (10 kills, gold, 25 ingots, 25 essence, Warbow,
  forge tier 2). `item::PLANS` 17, protocol 106.
- **Feats**: Clear The Last Noon 25 times (Sundowner), Slay Solgarath 50 times (Dusk-Bringer).
- **Tests**: encounters, dungeon_runs, journey (seven event dungeons).

Changed: `content/{enemies,world,items,skins}.json`, `content/sprites/props/{dv-stilled-sundial.png,
index.json}`, `art-src/vfx/pvfx/holy/divine-beam`, `shared/src/item.rs` (PLANS),
`protocol/src/lib.rs` (106), `kernel/tests/{encounters,dungeon_runs,journey}.rs`,
`tools/{beast_skins,import_vfx}.py`; docs world.md, gameplay.md, lore-and-progression-plan.md,
asset-mapping.md, consolidated-requirements.md (M5), protocol.md (106), content-status.md.
Drop calculator rebuilt. No release.

## 24. Icons for the items the economy audit found without one (2026-12-14, Austin's P2)

The audit package (f22b704) listed 59 non-retired items with no atlas cell. Austin: "Fix using
appropriate existing art". Dungeon work is paused for the stability pass; this round touches
only the item atlas, a new tool and docs (no code, no content rows, no protocol change).

- **40 Untiered rings** get their own pictures, `def/<items key>`, from Austin's 2d-art
  `rpg aresenal.zip` rings and necklaces (copies in `art-src/icons/unique/rpg-arsenal-rings/`),
  each with its gem or band recoloured so no two match; `Ring/11`, the Untiered ring family
  picture, is added too.
- **Sheath/0-8 and Sheath/UT** (Samurai ability, no scabbard art in any pack): each tier's
  Katana picture with its blade cased in a lacquered scabbard; Empty Sheath gets the bare
  scabbard (`def/sheath-empty-sheath`).
- **Shotgun/9 and Shotgun/10** (Pulse Scattergun, Rift Breaker), which showed a tinted T6:
  recolours of two existing shotgun pictures.
- Not changed: the 5 pet eggs (drawn from `pets/eggs.png` by the client; the audit's "egg"
  key is a false positive) and the Architect's Seal (already had `def/` art; covered now by
  `Ring/11` for the audit's family-key check).
- Recount against the package's items.json: every non-retired item now has atlas art, eggs
  aside. 54 new cells (630 total).

Changed: `content/sprites/items/{icons.png,index.json}`, new `tools/import_derived_icons.py`,
`art-src/icons/unique/rpg-arsenal-rings/`; docs asset-mapping.md, gameplay.md, roadmap.md.
Client tests pass. No release.

## 25. The Hollow Fields: the Hollow Harvester's own dungeon (2026-12-15, Register 3 M5, protocol 108, `dungeons/resume` branch)

Dungeon work resumed after Austin's Protocol 107 stability review, on its own branch
(`dungeons/resume`, cut from main at 9fbfd3e), as his directive's priority 5. Audited first:
sections 17-24 above are all in main unchanged; the stability pass renamed one device that
shared a ring's name (`set-hex-circle` is "Hex Circle"), nothing of this log's content else.
Loot now comes from `shared/src/loot.rs` (`RINGS`); dungeon table rows still drop plain, and
this round adds rows only, changes no price, odds or death or mode rule.

Eighth and last world event boss dungeon: Hollow Moon's Hollow Harvester (`hollow-harvester`).
- **Dungeon** `the-hollow-fields` (tier 7, danger 9, den, ember portal, colour #E08A30):
  `"event": true`, `dropped_by: ["hollow-harvester"]`, opens only where the Harvester falls as
  the world event (Hollow Moon, Oct 15-Nov 5). Objective: snuff three Harvest Lanterns (new
  device `harvest-lantern`). Hazard: the existing `grave-mist`.
- **Enemies** (6 new rows; five new skins from Austin's 2d-art Herosmith packs, unused until
  now): Reaped Villager, Hollow Priest (curses), Sown Dead (crawls up out of the furrows,
  slows), Harvest Yeoman (archer); miniboss Thresh, the Last Reeve (two-handed glaive; two
  phases, calls Reaped Villagers, stagger); boss The Hollow Harvester, Lord of the Last Sheaf
  (the event boss's `death-lord` skin; four phases like its peers: guarded Sown Dead and grave
  mist at 75%, a shield at 45%, Harvest Yeomen at 20%; enrage 240 s; stagger).
- **Loot** (Untiered pieces that no dungeon dropped): the Hollow Coven set (Witching Hour,
  False Idol, Coven Mother's Robe; the Harvester gives Binding Circle), Thresh the Soulstone,
  Forge Plan 18.
- **Blueprint 18**: Witching Hour from the Harvester (10 kills, gold, 25 ingots, 25 essence,
  Nightfang, forge tier 2). `item::PLANS` 18, protocol 108.
- **Feats**: Clear The Hollow Fields 25 times (Last Reaper), Slay the Hollow Harvester 50 times
  (Sheafbreaker).
- **Tests**: encounters, dungeon_runs, journey (eight event dungeons).

Changed: `content/{enemies,world,items,skins}.json`, `content/sprites/chars/{reaped-villager,
hollow-priest,sown-dead,harvest-yeoman,thresh-reeve}`, `content/sprites/props/{dv-harvest-lantern.png,
index.json}`, `art-src/vfx/pvfx/ambient/lantern-glow`, `shared/src/item.rs` (PLANS),
`protocol/src/lib.rs` (108), `kernel/tests/{encounters,dungeon_runs,journey}.rs`,
`tools/{import_art,import_vfx}.py`; docs world.md, gameplay.md, lore-and-progression-plan.md,
asset-mapping.md, art-catalogue-2d-art.md, consolidated-requirements.md (M5 done), protocol.md
(108), content-status.md. Drop calculator rebuilt. Not merged to main; no release.

## 26. Deadman's Crossing (phase 8, danger 14), 2026-12-15 (protocol 109, `dungeons/resume` branch)

Austin's master content design: "Danger 14 | Boss: Marshal Graves. Repeating frontier gunfight.
Mechanics: Precision, ricochet, duels", the source of the Sheriff's set The Last Lawman. Story
beat from the lore plan: a duel at noon that repeats forever.

- **Dungeon** `deadmans-crossing` (tier 10, danger 14, keep style, ember portal, colour
  #D8A050): portal from Sand Nomads, Dune Stalkers and the Tomb King (dune-sea, the lore plan's
  biome) at 10 in 1,000, and from realm elites from ring 14 at 5 in 1,000, as Crownless Keep.
  Objective: still three Noon Bells (new device `noon-bell`). Appended after the last dungeon
  row (rows are append-only).
- **Enemies** (6 new rows, six new skins, all unused Herosmith art until now): Outlaw (rifle,
  ricochets), Dead Gunslinger (close fan of magnum rounds), Bounty Hunter (keeps away, a
  telegraphed dead-eye shot that exposes), Spectral Deputy (rifle, slowing wisps); miniboss
  The Hangman (hook that slows, cleaves; at 50% blinks, ricochet ring, calls two Outlaws);
  boss Marshal Graves (four phases: ricochet rings; the duel at 75%, standing still behind
  three guarded Spectral Deputies with dust devils and a telegraphed dead-eye shot; a shield
  at 45%; fanning the hammer with two Bounty Hunters at 20%; enrage 240 s; stagger).
- **New shot** `ricochet-round`: a boomerang path (flies out and comes back), Magnum sprite.
  New hazard device `dust-devil` (pulses, exposes).
- **Loot** (rows only; no existing odds touched): The Last Lawman's Frontier Justice and
  Dustwalker Coat (6 each), Outlaw's End (8, from the Marshal), Hand of Fate (4), Forge Plan
  19 (4); the Hangman keeps Badge of the Marshal (8). Paired drops as the lore plan asked.
- **Blueprint 19**: Frontier Justice from Marshal Graves (10 kills, riftstone, 35 ingots, 35
  essence, FN Five-seveN, forge tier 3), as Kingsbane. `item::PLANS` 19, protocol 109.
- **Feats**: Clear Deadman's Crossing 25 times (Last Draw, the lore plan's title), Slay Marshal
  Graves 50 times (High Noon). `every-dungeon` (Wayfarer) 16: one more non-event dungeon.
- **Tests**: `the_deadmans_crossing_bosses_play_their_phases`; the cast, loot-table and
  real-damage tests (cleared by 6 of 6 parties at level 20, tier 10 gear). Not added to the
  stability pass's `class_bench.rs` lists (that tool is the audit thread's).

Changed: `content/{enemies,world,items,skins,shots}.json`, `content/sprites/chars/{deadman-outlaw,
dead-gunslinger,bounty-hunter,spectral-deputy,the-hangman,marshal-graves}`,
`content/sprites/props/{dv-noon-bell.png,dv-dust-devil.png,index.json}`,
`art-src/vfx/pvfx/{ui/checkpoint-lit,ambient/sandstorm}`, `shared/src/item.rs` (PLANS),
`protocol/src/lib.rs` (109), `kernel/tests/{encounters,dungeon_runs}.rs`,
`tools/{import_art,import_vfx}.py`; docs world.md, gameplay.md, lore-and-progression-plan.md,
asset-mapping.md, art-catalogue-2d-art.md, consolidated-requirements.md, roadmap.md,
protocol.md (109), content-status.md. Drop calculator rebuilt. Not merged to main; no release.
Not done: the region outside (waits for the danger 11+ world), the rare wanderer.

## 27. Blacksite (phase 8, danger 15), 2026-12-15 (protocol 110, `dungeons/resume` branch)

Austin's master content design: "Danger 15 | Boss: Director Zero. Weaponized incursion.
Mechanics: Drones, bombardment, crossfire. Enemies: Operative, Suppressor, Demolition Unit,
Assault Drone. Miniboss: Project Cerberus", the source of the Soldier's set The Black Division.
Story beat from the lore plan: a war machine nobody turned off.

- **Dungeon** `blacksite` (tier 10, danger 15, fort style, rift portal, colour #7A9098): portal
  from Renegade Breakers, Renegade Zealots and the Iron Warden (dead-city, the lore plan's
  biome) at 10 in 1,000, and from realm elites from ring 15 at 5 in 1,000. Objective: three
  Override Terminals (new device `override-terminal`). Appended after the last dungeon row.
- **Enemies** (6 new rows, six new skins, all unused art until now): Operative (bursts of
  full-auto fire, a frag grenade), Suppressor (spinning suppressive fire, a heavy round that
  slows), Demolition Unit (thrown boulder, frag ring, calls shelling on the player), Assault
  Drone (fast circling, a chain bolt that paralyzes, arc orbs); miniboss Project Cerberus
  (charges, claws that bleed, fireballs; at 50% two Assault Drones and burning ground); boss
  Director Zero (four phases: crossfire; at 75% stands still under artillery with three guarded
  drones and a telegraphed railgun shot that breaks armor; a shield and blinks at 45%; at 20%
  chases with two Operatives and more shelling; enrage 240 s; stagger).
- **New shot** `railgun` (fast, piercing, rifle-round sprite). New hazard device
  `artillery-mark` (delayed pulse that breaks armor).
- **Loot** (rows only; no existing odds touched): The Black Division's Final Directive, Project
  Overkill, Black Division Carrier (6 each), Command Insignia (8, from the Director), Forge Plan
  20 (4); Project Cerberus keeps Heart of the Incursion (8). The design's fifth piece, The Last
  Barricade, is a retired item, so it is left out.
- **Blueprint 20**: Final Directive from Director Zero (10 kills, riftstone, 35 ingots, 35
  essence, Coilgun, forge tier 3). `item::PLANS` 20, protocol 110.
- **Feats**: Clear Blacksite 25 times (Decommissioned, the lore plan's title), Slay Director
  Zero 50 times (Off the Books). `every-dungeon` (Wayfarer) 17.
- **Tests**: `the_blacksite_bosses_play_their_phases`; the cast, loot-table and real-damage
  tests (cleared by 5 of 6 parties at level 20, tier 10 gear; the solo knight timed out with the
  boss at 75%). Not added to `class_bench.rs` (the audit thread's tool).

Changed: `content/{enemies,world,items,skins,shots}.json`, `content/sprites/chars/{blacksite-operative,
blacksite-suppressor,demolition-unit,assault-drone,project-cerberus,director-zero}`,
`content/sprites/props/{dv-override-terminal.png,dv-artillery-mark.png,index.json}`,
`art-src/vfx/pvfx/{scifi,telegraphs}`, `art-src/small/drones/elec_drone_{idle,attack,death}.png`,
`shared/src/item.rs` (PLANS), `protocol/src/lib.rs` (110), `kernel/tests/{encounters,dungeon_runs}.rs`,
`tools/{import_art,import_vfx,import_small}.py`; docs world.md, gameplay.md,
lore-and-progression-plan.md, asset-mapping.md, art-catalogue-2d-art.md,
consolidated-requirements.md, roadmap.md, protocol.md (110), content-status.md. Drop calculator
rebuilt. Not merged to main; no release. Not done: the region outside (waits for the danger
11+ world), the rare wanderer.

## 28. Broken Hour (phase 8, danger 16), 2026-12-15 (protocol 111, `dungeons/resume` branch)

Austin's master content design: "Danger 16 | Boss: The Timekeeper. Fractured time. Mechanics:
Returning shots, echoes, Stasis. Enemies: Temporal Echo, Clockwork Guard, Paradox Wraith, Time
Fragment. Miniboss: The Second Hand", the source of the Mage's set The Timekeeper. Story beat
from the lore plan: the clock of a world stopped mid-tick.

- **Dungeon** `broken-hour` (tier 10, danger 16, keep style, arcane portal, colour #C8C0A8):
  portal from Ravenous Sprinters, Ward Nurses and General Rotgut (ruined-town, the lore plan's
  biome) at 10 in 1,000, and from realm elites from ring 16 at 5 in 1,000. Objective: three
  Hour Seals (new device `hour-seal`). Appended after the last dungeon row.
- **Enemies** (6 new rows, six new skins, all unused art until now): Temporal Echo (sword
  slashes, a returning hour hand), Clockwork Guard (slow; a telegraphed cleave and a two-sided
  ring that turns like a clock hand), Paradox Wraith (blinks; wisps that inflict Temporal Slow,
  a ring of returning hands), Time Fragment (circles; a slow bolt that suddenly speeds up);
  miniboss The Second Hand (charges with returning hands and accelerating rings; at 50% blinks,
  calls two Echoes over stilled moments); boss The Timekeeper (four phases: a full clock face of
  returning hands; at 75% stands still behind three guarded Time Fragments, stilled moments and
  a telegraphed shot that Time Locks for one second; a shield and blinks at 45%; at 20% chases
  with two Paradox Wraiths; enrage 240 s; stagger). Stasis on players is the existing Time
  Locked effect (short, with its resistance window).
- **New shots** `hour-hand` (boomerang path: flies out and comes back) and `second-surge`
  (accelerating path: the Second Hand's delayed acceleration). New hazard device
  `stilled-moment` (delayed pulse, Temporal Slow).
- **Loot** (rows only; no existing odds touched): Chronomancer's Mantle and Yesterday (6 each),
  Tomorrow (8, from the Timekeeper), Paradox (4), Forge Plan 21 (4); The Second Hand keeps The
  Final Second (8). Yesterday and Tomorrow already drop in Rimefather's Hall; Broken Hour is now
  a second source, as the design names it their source. (Blacksite's Command Insignia is also
  The Overseer's in The Prime Foundry.)
- **Blueprint 21**: The Final Second from the Timekeeper (10 kills, riftstone, 35 ingots, 35
  essence, Orb of Conflict, forge tier 3), since Yesterday already has one. `item::PLANS` 21,
  protocol 111.
- **Feats**: Clear Broken Hour 25 times (Out of Time, the lore plan's title), Slay the
  Timekeeper 50 times (Hour Breaker). `every-dungeon` (Wayfarer) 18.
- **Tests**: `the_broken_hour_bosses_play_their_phases`; the cast, loot-table and real-damage
  tests (cleared by 5 of 6 parties at level 20, tier 10 gear; the solo knight fell in 38 s).
  Not added to `class_bench.rs` (the audit thread's tool).

Changed: `content/{enemies,world,items,skins,shots}.json`, `content/sprites/chars/{temporal-echo,
clockwork-guard,paradox-wraith,time-fragment,the-second-hand,the-timekeeper}`,
`content/sprites/props/{dv-hour-seal.png,dv-stilled-moment.png,index.json}`,
`art-src/vfx/pvfx/arcane/{magic-circle,time-stop}`, `art-src/small/{golems/Golem3_*,beholders/}`,
`shared/src/item.rs` (PLANS), `protocol/src/lib.rs` (111), `kernel/tests/{encounters,dungeon_runs}.rs`,
`tools/{import_art,import_vfx,import_small}.py`; docs world.md, gameplay.md,
lore-and-progression-plan.md, asset-mapping.md, art-catalogue-2d-art.md,
consolidated-requirements.md, roadmap.md, protocol.md (111), content-status.md. Drop calculator
rebuilt. Not merged to main; no release. Not done: the region outside, the Fragment of the Hour
lore drop, Echoes wearing the classes of that day's dead.

## 29. Hollow Prison (phase 8, danger 17), 2026-12-15 (protocol 112, `dungeons/resume` branch)

Austin's master content design: "Danger 17 | Boss: The Gatekeeper. Impossible entity
containment. Mechanics: Guardians, seals, barriers. Enemies: Bound Horror, Chain Warden, Prison
Construct, Escaped Entity. Miniboss: The Jailer", the source of the Summoner's set The
Otherworldly Pact. Story beat from the lore plan: what could not be copied.

- **Dungeon** `hollow-prison` (tier 10, danger 17, keep style, ember portal, colour #B04030):
  portal from Brimstone Hellbeasts, Infernal Knights and Azgoroth the Demon Lord (hellscape, the
  lore plan's biome) at 10 in 1,000, and from realm elites from ring 17 at 5 in 1,000.
  Objective: three Prison Seals (new device `prison-seal`). Appended after the last dungeon row.
- **Enemies** (6 new rows, six skins from the unused Demons): Bound Horror (claws that bleed,
  a fireball star), Chain Warden (a telegraphed hook that slows, spinning blades), Prison
  Construct (slow; a thrown boulder, a turning ring), Escaped Entity (blinks; wisps that curse,
  bone shards); miniboss The Jailer (hook and cleave; at 50% stands still with two Chain
  Wardens over binding sigils); boss The Gatekeeper (four phases: a ring of fire and a great
  orb; at 75% the guardians: still behind three guarded Bound Horrors, binding sigils, a hook
  fan that silences; at 45% the barrier: a shield while it charges; at 20% two Escaped Entities
  break loose; enrage 240 s; stagger).
- **New hazard device** `binding-sigil` (delayed pulse that slows). No new shot.
- **Loot** (rows only; no existing odds touched): Covenant and Pactbound Robes (6 each), Mace
  of the Gatekeeper (8, from the Gatekeeper), Ring of the Familiar (4), Forge Plan 22 (4); the
  Jailer keeps Otherworld Seal (8).
- **Blueprint 22**: Covenant from the Gatekeeper (10 kills, riftstone, 35 ingots, 35 essence,
  Starcaller Wand, forge tier 3). `item::PLANS` 22, protocol 112.
- **Feats**: Clear Hollow Prison 25 times (Unbound, the lore plan's title), Slay the Gatekeeper
  50 times (Warden of the Gate). `every-dungeon` (Wayfarer) 19.
- **Tests**: `the_hollow_prison_bosses_play_their_phases`; the cast, loot-table and real-damage
  tests (cleared by 6 of 6 parties at level 20, tier 10 gear). Not added to `class_bench.rs`.

Changed: `content/{enemies,world,items,skins}.json`, `content/sprites/chars/{bound-horror,
chain-warden,prison-construct,escaped-entity,the-jailer,the-gatekeeper}`,
`content/sprites/props/{dv-prison-seal.png,dv-binding-sigil.png,index.json}`,
`art-src/vfx/pvfx/{ui/lock-unlock,arcane/rune-trap}`, `shared/src/item.rs` (PLANS),
`protocol/src/lib.rs` (112), `kernel/tests/{encounters,dungeon_runs}.rs`,
`tools/{import_art,import_vfx}.py`; docs world.md, gameplay.md, lore-and-progression-plan.md,
asset-mapping.md, art-catalogue-2d-art.md, consolidated-requirements.md, roadmap.md,
protocol.md (112), content-status.md. Drop calculator rebuilt. Not merged to main; no release.
Not done: the region outside, the rare wanderer (a Reflection copy, after Reflection exists).

## 30. Reflection (phase 8, danger 18), 2026-12-15 (protocol 113, `dungeons/resume` branch)

Austin's master content design: "Danger 18 | Boss: The False One. Imperfect reality copies.
Mechanics: Mirrored attacks, decoys, reflection. Enemies: False Knight, Mirror Mage, Hollow
Copy, Fractured Beast. Miniboss: The Doppelganger", the source of the Rogue's set The Unseen.
Story beat from the lore plan: the copies that came out wrong.

- **Dungeon** `reflection` (tier 10, danger 18, keep style, tide portal, colour #B8D8F0):
  portal from Frost Trolls, Frostborn Shamans and Old Tuskfrost (frostlands, the lore plan's
  biome) at 10 in 1,000, and from realm elites from ring 18 at 5 in 1,000. Objective: three
  True Mirrors (new device `true-mirror`). Appended after the last dungeon row. (Tried the cave
  style first: its packed rooms killed four of six parties in seconds.)
- **Enemies** (6 new rows, six skins of unused art in glassy tints): False Knight (slashes and
  a mirrored pair of shards that come back), Mirror Mage (circles; frost shards, a ring of
  returning shards), Hollow Copy (keeps away; arrows and mirrored shards), Fractured Beast
  (charges; claws that bleed, a frost ring); miniboss The Doppelganger (mirrored slashes; at 50%
  blinks with two Hollow Copies, the decoys, over glass storms); boss The False One (four
  phases: two rings turning opposite ways; at 75% still behind three guarded False Knights,
  glass storms and a telegraphed orb that Confuses for 1.5 s; a shield and blinks at 45%; at
  20% chases with two Mirror Mages and mirrored rings; enrage 240 s; stagger). Minion damage was
  tuned down once after the first party runs.
- **New shot** `mirror-shard` (boomerang path). New hazard device `glass-storm` (delayed pulse
  that bleeds).
- **Loot** (rows only; no existing odds touched): Silence and Shadowstitched Vest (6 each),
  Veil of Nothing (8, from the False One), Widow's Tear (4), Forge Plan 23 (4); the
  Doppelganger keeps The Missing Finger (8).
- **Blueprint 23**: Silence from the False One (10 kills, riftstone, 35 ingots, 35 essence,
  Shadow Fang, forge tier 3). `item::PLANS` 23, protocol 113.
- **Feats**: Clear Reflection 25 times (Original, the lore plan's title), Slay the False One 50
  times (Unmirrored). `every-dungeon` (Wayfarer) 20.
- **Tool**: `tools/import_art.py` rows take an optional `tint` for the skin layer.
- **Tests**: `the_reflection_bosses_play_their_phases`; the cast, loot-table and real-damage
  tests (cleared by 5 of 6 parties at level 20, tier 10 gear; the solo knight fell with the
  boss at 3%). Not added to `class_bench.rs`.

Changed: `content/{enemies,world,items,skins,shots}.json`, `content/sprites/chars/{false-knight,
mirror-mage,hollow-copy,fractured-beast,the-doppelganger,the-false-one}`,
`content/sprites/props/{dv-true-mirror.png,dv-glass-storm.png,index.json}`,
`art-src/vfx/pvfx/{holy/shield-bubble,ice/ice-shatter}`, `shared/src/item.rs` (PLANS),
`protocol/src/lib.rs` (113), `kernel/tests/{encounters,dungeon_runs}.rs`,
`tools/{import_art,import_vfx}.py`; docs world.md, gameplay.md, lore-and-progression-plan.md,
asset-mapping.md, art-catalogue-2d-art.md, consolidated-requirements.md, roadmap.md,
protocol.md (113), content-status.md. Drop calculator rebuilt. Not merged to main; no release.
Not done: the region outside, the Fragment of the Mirror, copies wearing the party's classes.

## 31. Uncreation (phase 8, danger 19), 2026-12-15 (protocol 114, `dungeons/resume` branch)

Austin's master content design: "Danger 19 | Boss: The Unmaker. Reality being erased.
Mechanics: Collapsing arena, survival. Enemies: Nullborn, Erased Soul, Void Stalker, Reality
Fragment. Miniboss: The Oblivion Herald." Story beat from the lore plan: a world being erased
to make room. This completes the danger 14-19 ladder of his 2026-12-15 directive (section 12).

- **Dungeon** `uncreation` (tier 10, danger 19, keep style, rift portal, colour #7A68C0):
  portal from Hellspawn, Cinder Imps and Hellbeasts (hellscape, nearest to the Abyss) at 10 in
  1,000, and from realm elites from ring 19 at 5 in 1,000. Objective: three Reality Anchors (new
  device `reality-anchor`). Appended after the last dungeon row. (Tried the pit style first: its
  packed rooms killed four of six parties.)
- **Enemies** (6 new rows, six skins of unused Demons art in violet tints): Nullborn (chases;
  hex bolts and a curving ring), Erased Soul (charges; a claw that Silences for 1.5 s), Void
  Stalker (circles; sparks and curving shots), Reality Fragment (keeps away; aimed orbs and a
  spark ring); miniboss The Oblivion Herald (circles; at 50% stands still over unmade ground
  with two Erased Souls and a telegraphed orb that Silences); boss The Unmaker (four phases:
  curving unmaking rings; at 75% still behind three guarded Nullborn while the floor around it
  is erased; a shield and blinks at 45% while more floor goes; at 20% chases with two Void
  Stalkers over unmade ground; enrage 240 s; stagger). The collapsing arena is the hazard
  `unmade-ground`: it lasts 20 s (other hazards about 9), up to 8 at once, pulses damage and
  Silence, so the room shrinks as the fight goes on. Minion damage was tuned down once after
  the first party runs.
- **New shot** `unmaking` (curving path, 40 degrees a second).
- **Loot** (rows only; no existing odds touched): Eye of Nowhere and Wand of the Last Word (6
  each), Book of Unwritten Names (8, from the Unmaker), Singularity (4), Forge Plan 24 (4); the
  Herald keeps Mantle of Nobody (8). All were in no dungeon before.
- **Blueprint 24**: Book of Unwritten Names from the Unmaker (10 kills, riftstone, 35 ingots,
  35 essence, Tome of the Dawn, forge tier 3). `item::PLANS` 24, protocol 114.
- **Feats**: Clear Uncreation 25 times (Unwritten, the lore plan's title), Slay the Unmaker 50
  times (Remembered). `every-dungeon` (Wayfarer) 21.
- **Source list**: `docs/dungeon-branch-item-sources.md` (for the section 4 register) now covers
  Uncreation; regenerated by the dungeon thread's script.
- **Tests**: `the_uncreation_bosses_play_their_phases`; the cast, loot-table and real-damage
  tests (cleared by 5 of 6 parties at level 20, tier 10 gear; the solo knight timed out with the
  boss at 45%, no deaths). Not added to `class_bench.rs`.

Changed: `content/{enemies,world,items,skins,shots}.json`, `content/sprites/chars/{nullborn,
erased-soul,void-stalker,reality-fragment,the-oblivion-herald,the-unmaker}`,
`content/sprites/props/{dv-reality-anchor.png,dv-unmade-ground.png,index.json}`,
`shared/src/item.rs` (PLANS), `protocol/src/lib.rs` (114), `kernel/tests/{encounters,
dungeon_runs}.rs`, `tools/{import_art,import_vfx}.py`; docs world.md, gameplay.md,
lore-and-progression-plan.md, asset-mapping.md, art-catalogue-2d-art.md,
consolidated-requirements.md, roadmap.md, protocol.md (114), content-status.md,
dungeon-branch-item-sources.md. Drop calculator rebuilt. Not merged to main; no release.
Not done: the region outside, the Fragment of the Unwritten.

## 32. Forgotten Hamlet (phase 8, danger 1), 2026-12-15 (protocol 115, `dungeons/resume` branch)

Austin's master content design: "Danger 1 | Boss: The Hollow Bailiff. Abandoned medieval
settlement. Mechanics: Aimed fans, rings. Enemies: Hollow Peasant, Lost Militia, Grave Hound,
Hollow Archer. Miniboss: The Constable." The coordinator relayed the go for the missing lower
levels (1, 6, 7, 8) on the same branch, under Austin's standing call of a dungeon for every
danger level.

- **Art** (`tools/import_art.py`): four packs from Austin's 2d-art repo that nothing used yet
  (2D Fantasy Dungeon, 2D Zombie pack 2, 2D HD Enemy pack 1, CharacterPack2) and new clip maps
  `FD`, `Z2`, `Z2_CRAWL`, `CP2`. All 23 skins of the four lower dungeons are imported here; the
  next three commits use them. Skins may now carry a layer `gain` (the pack already read it) so
  the near-black CharacterPack2 figures read on a dark floor.
- **Dungeon** `forgotten-hamlet` (tier 1, danger 1, den style, overgrown portal, colour
  #A89A80): portal from Grey Wolves, Tuskback Boars and Bramble Bears (the wilds) at 15 in
  1,000, and from realm elites from ring 1 at 5 in 1,000. Objective: relight two Cold Hearths
  (new device `cold-hearth`).
- **Enemies** (6 rows): Hollow Peasant (chases; a three-shot claw fan), Lost Militia (charges;
  sword fans), Grave Hound (fast; single bites), Hollow Archer (keeps away; arrows and arrow
  fans); miniboss The Constable (circles with sword fans and bone rings; at 50% stands with two
  Lost Militia over the Bailiff's writs, telegraphed); boss The Hollow Bailiff (four phases:
  cleaving fans and ember rings; at 75% still behind three guarded Hollow Peasants; at 45% a
  shield inside counter-turning rings; at 20% charges with two Grave Hounds; enrage 240 s).
  Hazard `bailiff-writ` (Writ of Seizure): a short pool that slows. No stagger meter and the
  shield break gives no Exposed window: at danger 1 a flat Exposed bonus melted both bosses in
  the boss test. The guarded adds stand at radius 3 (at 5 the solo knight could not reach them
  in the den's rooms and timed out).
- **Loot** (rows only; no existing odds touched): The Last Ballad's four pieces at 2 in 1,000
  each (the design names Hamlet and Crownless Keep; the Keep keeps its 3), Broken Compass (6,
  from the Bailiff) and Wanderer's Shroud (6, from the Constable), both in no dungeon before;
  Forge Plan 25 (4).
- **Blueprint 25**: Broken Compass from the Bailiff (10 kills, gold, 20 ingots, 20 essence,
  Silver Ring of Speed, forge tier 2). `item::PLANS` 25, protocol 115.
- **Feats**: Clear Forgotten Hamlet 25 times (Homecomer), Slay the Hollow Bailiff 50 times
  (Debt Forgiven). Wayfarer 22.
- **Tests**: `the_forgotten_hamlet_bosses_play_their_phases`; cast, loot-table and real-damage
  tests (6 of 6 parties clear at level 3 in tier 1 gear, no deaths). Not in `class_bench.rs`.

Changed: `content/{enemies,world,items,skins}.json`, `content/sprites/chars/` (23 new skins),
`content/sprites/props/{dv-cold-hearth.png,dv-bailiff-writ.png,index.json}`, `art-src/vfx`,
`shared/src/item.rs` (PLANS), `protocol/src/lib.rs` (115), `kernel/tests/{encounters,
dungeon_runs}.rs`, `tools/{import_art,import_vfx}.py`; docs world.md, gameplay.md,
lore-and-progression-plan.md, asset-mapping.md, art-catalogue-2d-art.md,
consolidated-requirements.md, roadmap.md, protocol.md (115), content-status.md,
dungeon-branch-item-sources.md. Drop calculator rebuilt on the branch. Not merged; no release.

## 33. Witchmire (phase 8, danger 6), 2026-12-15 (protocol 116, `dungeons/resume` branch)

Austin's master content design: "Danger 6 | Boss: Mother Malice. Poisonous coven wetland.
Mechanics: Decoys, Curse, Hexed. Enemies: Mire Witch, Hexling, Rot Spider, Bog Familiar.
Miniboss: Sister Rot."

- **Dungeon** `witchmire` (tier 5, danger 6, den style, tide portal, colour #6A8A4A): portal
  from Goblin Hexers, Gloomroot Witchdoctors and Toxic Zombies at 12 in 1,000, and from realm
  elites from ring 6 at 5 in 1,000. Objective: three Hag's Totems (new device `hag-totem`).
- **Enemies** (7 rows): Mire Witch (circles; hex bolts that Curse, spore rings), Hexling
  (charges; claws), Rot Spider (chases; bile that Slows), Bog Familiar (keeps away; orbs and hex
  rings); the decoy `malice-shade` (named Mother Malice, her skin, 40% of a minion's health);
  miniboss Sister Rot (bile fans and spore rings; at 50% still with two Bog Familiars, cursing
  rings and hex circles); boss Mother Malice (four phases: cursing hex fans; at 75% blinks among
  three decoy shades over hex circles; at 45% a shield and a telegraphed orb that Hexes; at 20%
  chases with two Rot Spiders; enrage 240 s; stagger). Hazard `hex-circle`: a pool that Curses.
- **New shot** `bog-hex` (weaving path, the poison ball sprite).
- **Loot** (rows only): The Hollow Coven's Witching Hour, False Idol, Coven Mother's Robe (4
  each) and Binding Circle (3) (the design names Witchmire; the Hollow Fields keep their rows),
  The Liar's Facet (8, from Malice) and The Living Tome (8, from Sister Rot), both in no dungeon
  before; Forge Plan 26 (4).
- **Blueprint 26**: The Liar's Facet from Malice (10 kills, gold, 25 ingots, 25 essence, Prism of
  Lies, forge tier 2). `item::PLANS` 26, protocol 116.
- **Feats**: Clear Witchmire 25 times (Hexbreaker), Slay Mother Malice 50 times (Unhexed).
  Wayfarer 23.
- **Tests**: `the_witchmire_bosses_play_their_phases`; cast, loot-table and real-damage tests
  (5 of 6 parties clear at level 13 in tier 5 gear; the knight and paladin pair died early).
- **Art note for Austin**: no spider exists in the packs; the Rot Spider is a crawling swamp
  zombie until spider art turns up.

Changed: `content/{enemies,world,items,shots}.json`, `content/sprites/props`, `art-src/vfx`,
`shared/src/item.rs` (PLANS), `protocol/src/lib.rs` (116), `kernel/tests/{encounters,
dungeon_runs}.rs`, `tools/import_vfx.py`; docs as for section 32. Not merged; no release.

## 34. Bunker 17 (phase 8, danger 7), 2026-12-15 (protocol 117, `dungeons/resume` branch)

Austin's master content design: "Danger 7 | Boss: Commander Voss. Military installation.
Mechanics: Crossfire, grenades, reinforcements. Enemies: Rifleman, Grenadier, Heavy Infantry,
Combat Drone. Miniboss: Captain Mercer."

- **Dungeon** `bunker-17` (tier 6, danger 7, fort style, ember portal, colour #8A8A5A): portal
  from Zombie Soldiers, Renegade Soldiers and Bandit Shooters at 12 in 1,000, and from realm
  elites from ring 7 at 5 in 1,000. Objective: three Signal Relays (new device `signal-relay`).
- **Enemies** (6 rows): Rifleman (circles; single rounds and bursts), Grenadier (keeps away;
  lobs a rock and drops a Grenade on its target), Heavy Infantry (slow, cannot be Slowed; spread
  fire), Combat Drone (fast, circles; tracer rounds); miniboss Captain Mercer (a rotating
  four-way crossfire and magnum fans; at 50% two counter-turning crossfires, telegraphed grenade
  lobs, two Rifleman reinforcements, grenades on the target); boss Commander Voss (four phases:
  magnum fans over a crossfire; at 75% still behind three guarded Riflemen with two crossfires
  and grenades; at 45% charges with full-auto sprays behind a shield; at 20% both crossfires,
  two Heavy Infantry and a telegraphed magnum that Dazes; enrage 240 s; stagger). Hazard
  `frag-mark`: a grenade that bursts after a 1.5 s fuse and Dazes.
- **New shot** `bunker-round` (12 tiles a second; the player rifle round is 24, too fast to
  dodge in a crossfire).
- **Loot** (rows only): The Black Division's Final Directive, Project Overkill and Black
  Division Carrier (4 each; the design names Blacksite and Bunker 17), Command Insignia (6, from
  Mercer), Legionbreaker (8, from Voss; The Iron Legion's sword, in no dungeon before; the
  first pick, Order's End, is a retired item), Forge Plan 27 (4).
- **Blueprint 27**: Legionbreaker from Voss (10 kills, gold, 25 ingots, 25 essence, Crusader
  Sword, forge tier 2). `item::PLANS` 27, protocol 117.
- **Feats**: Clear Bunker 17 25 times (Discharged), Slay Commander Voss 50 times (Mutineer).
  Wayfarer 24.
- **Tuning**: the first party runs lost the ranged four at the entrance in 20 s, so the four
  regular enemies' damage came down 15% once (Rifleman 85/75, Grenadier 95 and 50, Heavy
  Infantry 75, Drone 70); all six parties then cleared.
- **Tests**: `the_bunker_17_bosses_play_their_phases`; cast, loot-table and real-damage tests.

Changed: `content/{enemies,world,items,shots,skins}.json`, `content/sprites/chars/combat-drone`,
`content/sprites/props`, `art-src/vfx`, `shared/src/item.rs` (PLANS), `protocol/src/lib.rs`
(117), `kernel/tests/{encounters,dungeon_runs}.rs`, `tools/{import_small,import_vfx}.py`; docs as
for section 32. Not merged; no release.

## 35. Crimson Monastery (phase 8, danger 8), 2026-12-15 (protocol 118, `dungeons/resume` branch)

Austin's master content design: "Danger 8 | Boss: Lord Akatsume. Endless disciple war.
Mechanics: Dashes, delayed slashes, Exposed. Enemies: Fallen Disciple, Ronin, Shadow Archer,
Temple Guardian. Miniboss: The Head Disciple." The last of the missing danger levels: every
level 1-20 now has a dungeon on the branch.

- **Dungeon** `crimson-monastery` (tier 6, danger 8, keep style, ember portal, colour #B83A4A):
  portal from Renegade Assassins, Renegade Casters and Skeleton Warriors at 12 in 1,000, and
  from realm elites from ring 8 at 5 in 1,000. Objective: three Incense Altars (new device
  `incense-altar`).
- **Enemies** (6 rows): Fallen Disciple (dashes in; katana fans), Ronin (cuts and delayed
  slashes), Shadow Archer (keeps away; arrow fans and shuriken rings), Temple Guardian (slow;
  wide cleaves that Expose); miniboss The Head Disciple (dashes with katana fans and a
  telegraphed delayed slash; at 50% blinks with two Fallen Disciples, shuriken rings and
  Exposing slashes over Crimson Petals); boss Lord Akatsume (four phases: dashing cuts and a
  telegraphed delayed slash that Exposes; at 75% still behind three guarded Ronin inside a ring
  of delayed slashes; at 45% blinks behind a shield with doubled delayed slashes and shuriken;
  at 20% dashes with Exposing fans and two Shadow Archers; enrage 240 s; stagger). Hazard
  `crimson-petals`: a pool that Exposes.
- **New shot** `crimson-cut` (starts at 1.5 tiles a second and speeds up by 24 a second: it
  hangs, then whips forward).
- **Loot** (rows only, all in no dungeon before): The Silent Moon's Moonless Blade, Falling Star
  and Nightwalker Garb, The Exiled Shogun's Empty Sheath and Exile's Armor (4 each), Dishonor (8,
  from Akatsume), Broken Crest and Eclipse Band (6 each, from the Head Disciple), Forge Plan 28 (4).
- **Blueprint 28**: Dishonor from Akatsume (10 kills, gold, 25 ingots, 25 essence, Shadow Katana,
  forge tier 2). `item::PLANS` 28, protocol 118.
- **Feats**: Clear Crimson Monastery 25 times (Unbowed Disciple), Slay Lord Akatsume 50 times
  (Masterless). Wayfarer 25.
- **Tests**: `the_crimson_monastery_bosses_play_their_phases`; cast, loot-table and real-damage
  tests.

Changed: `content/{enemies,world,items,shots}.json`, `content/sprites/props`, `art-src/vfx`,
`shared/src/item.rs` (PLANS), `protocol/src/lib.rs` (118), `kernel/tests/{encounters,
dungeon_runs}.rs`, `tools/import_vfx.py`; docs as for section 32. Not merged; no release.

## 36. Dungeon roadmap complete, 2026-12-15 (`dungeons/resume` branch)

- Every danger level 1-20 has a dungeon: Forgotten Hamlet (1), Witchmire (6), Bunker 17 (7) and
  Crimson Monastery (8) filled the last gaps (sections 32-35).
- Art gap logged in `art-catalogue-2d-art.md`: no spider art, so the Rot Spider keeps the crawling
  Swamp 09 zombie. Austin: "i dont know probably not if you didnt see one".
- Next: integration with the balancing branch, which merges this branch first.
