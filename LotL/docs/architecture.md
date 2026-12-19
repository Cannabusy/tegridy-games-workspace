# Architecture

Everything in this file was checked against the code on 2026-12-12 (audit at `8fd6b42`, final pass at protocol 39).

## The big picture

LotL is written entirely in **Rust with no third-party crates** (the original build machine
could not download any). The window, software renderer, PNG and MP3 decoders, WebSocket
framing, JSON reader, SHA-256/PBKDF2 and the editor's widgets are all in this repository.
The **launcher** (`LotL/launcher/`) is the one exception: its own cargo workspace, allowed to
use crates (egui, ed25519, Austin's dank-ui).

It is a real client/server game:

- **Server** owns the world. The kernel runs the rules at **30 ticks a second** and sends each
  player only what they can see. Clients send only intentions (keys held, aim, actions), so
  editing a client cannot cheat.
- **Client** (`lotl`, LotL.exe) draws the world, sends inputs and **predicts** its own movement
  with the same code the server runs, so your character never lags.
- **Editor** (`lotl-editor`) edits `content/` and runs a private test arena. No network code.
- **Dev client** (`lotl-dev`) signs in as an admin and changes the running world live
  (`lw_shared::tune` knobs, `lw_shared::live` projectile/enemy edits): [dev-client.md](dev-client.md).
- **Residents** are AI characters ("bots") living in the world through the same inputs and
  commands as players.

## Crates (`LotL/Cargo.toml`, ten members)

| Crate | Package | What it is | Key files |
|---|---|---|---|
| `crates/shared` | `lw-shared` | Rules both server and client run (so they can never disagree), and the content pack reader | `class.rs` classes/stats, `item.rs` items/gear/loot/prices of gear, `shot.rs` projectiles, `status.rs` status effects, `terrain.rs` map generation and movement, `zones.rs` regions, `dungeon.rs` instances, `dens.rs` dungeon layouts, `abyss.rs`, `town.rs` Pocket Dim/hideout/shop/market prices, `pet.rs`, `workshop.rs`, `content.rs`, `json.rs`, `pak.rs` content.pak, `fx.rs` fixed point, `rng.rs` |
| `crates/kernel` | `lw-kernel` | **The game rules**: the deterministic world. No sockets, files or clocks | `world.rs` (the tick, ~3,900 lines), `config.rs` (balance numbers), `brain.rs` + `director.rs` (residents), `exchange.rs` (Market), `barter.rs` (player trades), `pets.rs`, `stations.rs` (hideout stations), `seats.rs`, `nav.rs` (A*), `grid.rs` (spatial hash), `harness.rs` (test world), `market.rs` (old resident order book, unused) |
| `crates/protocol` | `lw-protocol` | Exact bytes on the wire, WebSocket framing | `lib.rs` core messages + `PROTOCOL`, `auth.rs`, `chat.rs`, `trade.rs`, `admin.rs`, `restart.rs`, `ws.rs` |
| `crates/server` | `lw-server` (bin `server`) | Runs the kernel on one thread, replication, networking, saving | `game.rs` (kernel thread), `frame.rs` (what each player sees), `net.rs` (workers), `persist.rs` (character lines), `store.rs` (account store and world handover), `claims.rs` (claims, hand-over requests and release files off the tick thread), `sidedisk.rs` (social disk thread), `users.rs` (accounts, sign-in thread), `characters.rs` (roster), `worlds.rs` (`worlds.cfg`), `social.rs`, `admin.rs`, `reports.rs`, `petframe.rs` |
| `crates/draw` | `lw-draw` | Window (Win32), software renderer, sprite atlas, PNG | `gfx.rs`, `atlas.rs` (animation poses), `paint.rs`, `ground.rs`, `png.rs`, `platform/win32.rs` |
| `crates/client` | `lw-client` (bin `lotl`) | The game client | see [client.md](client.md) |
| `crates/editor` | `lw-editor` (bin `lotl-editor`) | Content editor with live arena; Dungeons tab edits layout overlays | `main.rs`, `panels.rs`, `arena.rs`, `places.rs`, `layouts.rs`, `preview.rs`, `kit.rs` |
| `crates/dev` | `lw-dev` (bin `lotl-dev`) | Dev client: an admin's live control of a running world ([dev-client.md](dev-client.md)) | `main.rs` (uses the editor's `kit.rs` and the client's `net.rs`) |
| `crates/bots` | (bin `bots`) | Load tester: fake players speaking the real protocol, prints PASS/FAIL | `main.rs` |
| `crates/worldd` | (bin `worldd`) | Kernel benchmarks, soak and determinism checks | `main.rs` |

Dependency rule: the client links `shared`, `protocol` and `draw`, never the kernel. The
editor links `kernel` and `draw`, never the protocol or server.

## The server process

One process = one **world** (e.g. "US North East 1"). Threads:

- **Kernel thread** (`server/src/game.rs`): the only writer of world state. Each tick: apply
  queued inputs (one per player per tick, `Pilot`), run residents' brains (`Director`), step
  the world (`World::step`), build frames.
- **Network workers** (`server/src/net.rs`, `--workers`, default cores-1 up to 4): sockets in,
  snapshots out (15 Hz per client), flood and slow-client limits.
- **Sign-in thread** (`server/src/users.rs`): password checks off the tick.
- **Saver thread** (`server/src/persist.rs`): writes characters every 20 s.
- An HTTP status page at `http://host:port/status` (JSON: players, residents, tick stats,
  net counters) and `web/index.html`.

The first server started (`run.bat`, or the VPS service) is World 1 and starts every other
world on this machine listed in `worlds.cfg` as a `--child` process, each saving to
`data/<world-slug>/`. Server flags: `--port`, `--seats` (residents: N, or N-M; random in it each start, 150-200 by default), `--workers`,
`--data`, `--users`, `--worlds`, `--world`, `--content`, `--web`, `--seed`, `--child`,
`--mature`, `--free-gold`.

## Determinism and prediction

- The kernel uses **integers only** (fixed point `fx.rs`), the seeded `roll`/`mix` RNG
  (`rng.rs`), no hash maps with random order, no clocks. Same inputs give the same world.
- **Prediction**: the client numbers each input, moves with the same `terrain::walk_step`
  as the server, and replays unacknowledged inputs when a snapshot arrives. Other players are
  drawn 0.1 s in the past, interpolated. Every server step of a character, the catch-up input
  included (a second queued input applied in one tick), goes through the kernel's one `walk`
  (Confused steering, form speed, the live move-speed knob; SEC-09, 2026-12-19).
- **Bullets are maths**: a volley is sent once; each bullet's position is
  `shot_pos(shot, origin, angle, index, age)`. Clients draw thousands of bullets for free.
- **The map is a seed**: the welcome carries the seed; both sides generate the same terrain.
  Dungeons too: a portal carries slot + seed and the client carves the same cave.
- **Content hash**: the welcome carries a hash of the content rules; a client with a different
  pack is refused. Changing `content/*.json` rules makes old clients update.
- **Interest management**: 8x8-tile cells; a player gets the 5x5 cells around them (inner 3x3
  at 15 Hz, outer ring 7.5 Hz), max 320 entities per snapshot.

Read [ENGINE-RULES.md](ENGINE-RULES.md) before touching the kernel, protocol or server: it has
the budgets (tick p99 < 8 ms), sizes and overload protections, each pinned by a test.

## The map and instances

> **Changing (Austin, 2026-12-14):** every realm, Pocket Dim and dungeon is to become an
> instance with its own coordinates and state, built in stages (ARCHITECTURE-SPEC.md section
> 4b). This section describes the code until each stage lands.

A world is **one big tile map in one simulation**, but every place on it is an **instance** of
its own (`terrain::Space`, `Terrain::space_at`): a realm, Pocket Dim, a dungeon slot or the
hideout. Nothing of one place is drawn, put on the minimap or replicated in another.

```
 (0,0) realm 0 ─ REALM_GAP (64 ocean) ─ realm 1 ─ REALM_GAP ─ realm 3 ─┐ strip of dungeon "pockets"
 realm 2 ──────────────────────── Pocket Dim square ────────── realm 4 │ (x = 3*(island+GAP)-GAP):
                                 (platform in the middle)              │ Abyss slots 0..4, dungeon
                                                                       │ slots, last slot = hideout
```
Five realms (Austin 2026-12-12: 5 x `REALM_CAP` 200 = `WORLD_CAP` 1,000), `SQUARE_COLUMNS` 3.
The map side at 200 seats is about 3,700 tiles. Snapshot and volley positions no longer limit
it (protocol 98: a wrapping u16 in 1/16 tile, read nearest the viewer); ground bags and the
portal list still carry absolute u16 tiles, so the map stays under 4,096 tiles until stage C or
D of ARCHITECTURE-SPEC.md 4b (pinned by `a_full_realm_opens_the_next`). (Superseded: at 150-200 seats the map is now about 6,000-7,000 tiles across and the
dungeon strip lies past tile 4,096; the server files each snapshot row by the entity's real
position, keeping the high bits the wire drops: live fix 2026-12-15,
[live-bugfixes-2026-12-15.md](live-bugfixes-2026-12-15.md).) Islands are built side by side
on threads (`Terrain::generate_with`).

- **Seeing**: `Terrain::bounds(space)` / `Terrain::seen(x, y, space)` give the square (or pocket)
  a player in `space` can see and what lies beyond it (ocean, or wall in a pocket). The client's
  ground renderer and minimap use them with `Game::space()`.
- **Realms** (`terrain::REALMS` = 5): islands side by side (`realm_origin`). The island side is
  `sqrt(seats) * TILES_PER_ROOT_SEAT` (80): 960 tiles at 150 seats. **A realm is made new every
  time it opens** (Austin 2026-12-12): when it closes (an extra realm left empty for
  `REALM_IDLE_SECS`) or collapses into its Abyss, `World::retire_realm` puts its monsters to
  sleep, drops its portals and ground loot, sends anyone whose way back led there to Pocket
  Dim, and starts the next island (`Terrain::island`, seed `realm_seed_n(world seed, k, n)`).
  The server builds it on a thread of its own (`World::regen_async`, about 0.2 s for a
  960-tile island); `take_island` then installs it (`Terrain::install`) and restocks the
  realm's block (`realm_stock` + `lay_block`, about 13 ms in one tick). The realm can't open
  until it is in place (`realm_ready`). Its monsters appear when it opens (`wake_realm`);
  realms that are not up have no live monsters and their standing sites open no portals.
- **Realm blocks** (`RealmBlock`): each realm's camps and monsters sit in a fixed block of
  `World::camps` / `World::monsters` with spare room (count + 25% + 16), so a rebuilt realm
  fits back in place and the dungeon pockets' monster ranges after them never move. Spare
  camps are `NO_CAMP` (realm 255); spare monsters sleep for good.
- **Clients** get each realm's seed in the welcome (after the 28-byte head) and `S_REALMS`
  (seeds + camps) whenever a realm is rebuilt (`World::map_rev`); they build the new island on a
  thread and install it the same way, so both sides still hold the same map.
- **Pocket Dim** (code: lobby/town, `terrain.lobby()`, `LOBBY_RADIUS` 14) is a marble platform
  in the middle of the fourth square (`lobby_origin`), hundreds of tiles of sea from any realm.
- **Pockets / instances** (`shared/src/dungeon.rs`): isolated slots in the strip, each further
  from every other slot and from the realms (24 tiles) than anything is replicated (23 tiles), so
  no filter is needed. Each dungeon opening carves a fresh layout in a free slot (50 players
  max; the Abyss 200). Slots `0..REALMS` are each realm's Abyss; the last slot is the hideout.
  Since protocol 132 (DUNG-001) a slot is 64 tiles square, the generated 40-tile map in its
  middle and rock round it for the live editor to dig into; the strip is as many 88-tile
  columns wide as keep the slot count and Abyss rows the old 3 x 64 pitch gave
  (`dungeon::slot_plan`; 5 columns at 150-200 seats).
- **Hideout**: one walled room for everyone; the server replicates nobody inside it to anybody
  (`frame.rs`), so each player sees it as private.
- **Load**: a realm that is not up costs nothing but a skipped loop entry per spare monster;
  memory is unchanged (the squares are always allocated, about 4.7 MB of tiles at 150 seats).

## Accounts, worlds and characters

- **Accounts**: `data/users.tsv`, shared by every world on the machine. Salted
  PBKDF2-HMAC-SHA256 (12,000 rounds). The password never leaves the client; it sends a SHA-256
  "login key". Five wrong passwords from one address lock that name for that address for a
  minute (SEC-05: per address, so nobody can lock the owner out by name alone; at most 10,000
  failures remembered). New accounts: 5 an hour per address and 60 a minute in all, loopback
  exempt (local bots); past either the answer is `ACC_BUSY`. The sign-in thread reads only the
  new tail of `users.tsv` (it is append-only), never the whole file after each creation.
  Two worlds making one name at once (SEC-10): after its append a world reads the file back,
  and the name is its only if its line is the first for that name (the rule every restart
  applies); otherwise the answer is `ACC_TAKEN`.
  "Remember me" stores the masked
  login key in `login.dat` beside the game. **No TLS yet**: the login key crosses the network
  in the clear.
- **Server address is hidden** (anti private-server, Austin): no server field; the client bakes
  `LOTL_SERVER` at build time (release: `play.tegridy.games:7777`); `--server` for dev only.
- **Build check**: a released server accepts only clients of its exact build (`LOTL_BUILD` =
  commit sha, `ACC_VERSION`: "open the LotL Launcher to update"). Hand builds skip the check.
- **Worlds**: `worlds.cfg` lines `region | name | address | seats | note`. The client asks each
  world's `/status` for population and ping.
- **Characters**: 8 slots per account, one per class, named after the account. Characters are
  **account-wide on every world**: one store `data/characters/<account>.tsv` whose first line
  `#holder<TAB><world-slug>` names the world playing them. Picking a character on another world
  asks the holder to hand them over (`data/characters/wants/<account>`, `World::evict`, under a
  second); if they are online there the player is told to log out first (`ACC_ELSEWHERE`). One
  world at a time per account.
- **Account lease** (SEC-03, 2026-12-19, `server/src/lease.rs`): a world whose presence file is
  60 s old (was 12 s) can have its accounts taken over. The holder touches its file every second
  from a thread of its own and stops acting (no command, step or save) once its own lease is 6 s
  old, until the lease has been whole 2 s and the claims thread has read its account files again
  (`claims::Job::Verify`); accounts taken over meanwhile are let go of unsaved (`game::let_go`).
  The saver refuses batches stamped with an older lease epoch (`store::Refused::Lapsed`) and
  reports accounts whose file names another world (`Refused::Lost`). A lapse inside a tick that
  lost an account restarts the world from its last save (a panic, SEC-07). The take-over
  re-checks the holder's presence just before writing, and the saver re-checks each file's
  holder just before writing it.
- **Starter kit once per account** (SEC-01, 2026-12-19, decision D-PRR-08 pending with Austin):
  the header carries `kit=1` once the account has had its first character's Renegade Keep key
  and start gold (`store::header_kit`). A later character, including one made after deleting
  every other, starts with the T0 gear and potions but no key (`World::forfeit_start_key`) and
  gives back start gold (`forfeit_start_gold`). Files from before the field: an account with a
  character counts as having had its kit. Deleting the last character writes the file once
  more, empty with `kit=1` (before, the deleted character stayed in the file and came back).
- **Account-wide things** move to whichever character joins (`World::move_purse`): gold, bank,
  Market offers, pets/eggs/incubator, hideout stations.

## Saving

- Characters are saved every 20 s by the saver thread, and at once on create/delete, as one
  line of named `key=value` fields (`server/src/persist.rs`). Unknown fields are kept, missing
  ones default, so adding a feature never breaks saves. Item ids are **never renumbered**.
- Account-wide/world files: `data/<world>/daily.tsv` (daily gold), `guides.tsv` (Market guide
  prices), `deleted.tsv` (deleted characters' last state).
- **Store lock** (SEC-13): `characters/.lock`, taken (`File::lock`) by every world while it
  writes a batch of two or more account files or finishes a journal, and by the daily backup
  (`deploy/backup.sh`, `flock`) while it copies `characters/`: a backup is always between batches.
- **No file work on the tick** (SEC-08, 2026-12-19): `daily.tsv` (whole, sorted, at most once a
  second), `deleted.tsv` (appended), `admins.txt`, `bans.txt`, `mutes.tsv` and `tuning.cfg` are
  written by the "admin disk" thread (`sidedisk.rs`); the lists and the tuning file are read by
  the claims thread once a second (`claims::Job::Files`) and handed to the tick, which keeps
  them in memory (`NameList::fed`, `MuteList::fed`, `LiveStore::fed`). A list's own write that
  comes back as a stale read does not undo it. Still on the tick, admin-only and rare: the live
  layout editor's save/revert (`layouts.rs`, it reports errors to the admin at once), and the
  Graveyard read for a roster (`graveyard::read`).
- Beside `users.tsv`: `admins.txt`, `bans.txt`, `friends/<account>.txt`,
  `ignore/<account>.txt`, `presence/<world>.tsv`, `mail/<world>/*.msg`, `restart`, `update-soon`.
- Logs (each world's data folder): `slow.log` (ticks > 100 ms), `reports.log` (rotates at
  512 KB to one `.old.log`), `admin.log` (admin and dev actions, refused requests, and since S47
  character mode conversions; times to the second, op names; 4 MB x 4, OPS-04), `crash.log`
  (panics, SEC-07).
- **Not saved**: the realms, monsters and residents are new on every start. Only characters
  and account data persist. There is no save on shutdown besides the planned-restart save.
- **Loot bags** (D4, 2026-12-16): a character's own bags are saved in its line (`bags=`, kernel
  `bag_store.rs`) in the same snapshot as its pack, so a crash never leaves an item in both or in
  neither. After a restart or a hand-over they wait for the owner and are put down at their
  feet with the time they had (at least 60 s). A hand-over takes them out of the old world.
- **Timers** (STAB-010): station upgrades and the incubator save a wall-clock completion beside
  their seconds (`wsdone=`, `hatchdone=` `<unix>/<secs>`), so they run on while the server is
  down; never longer than the saved seconds.

## Networking

- WebSocket over TCP (`protocol/src/ws.rs`), binary messages. See [protocol.md](protocol.md).
- Server closes a playing connection silent for 20 s. A re-login of a character still in the
  world takes it over in place (old connection gets `REFUSED_REPLACED`). Signing in on another
  world logs the character out of the holder world.
- Client: 6 s without server data or a failed send = lost; retries sign-in + same character
  every 2 s for 10 s ("Connection lost, Reconnecting" card), then the login screen. Not after a
  planned restart or an admin kick. Events go to `lag.log`.
- Flood limit 300 messages per real second; slow clients skipped at 256 KB queued, closed at 4 MB.
- Connection caps (SEC-04, `net::Limits`): 16 open connections per address (loopback exempt) and
  4,096 in all, enforced at accept (`net.refused` in /status). Deadlines close sockets that
  never finish an HTTP request (10 s), never sign in (30 s), sit signed in with no character and
  silent (60 min), or do not read before a close (5 s) (`net.expired`). When `accept` fails (out
  of file descriptors) the acceptor waits 50 ms instead of spinning.
- Cheat checks: a per-player time credit (`Pilot`) so fast input senders gain at most 1% speed;
  Shop gold packs only with `--free-gold`; the kernel fuzz test fires 60k garbage commands.

## The ledger (anti-dupe)

Every coin and good is minted or burned through `World::ledger`; tests audit that nothing
appears from nowhere (`hideout_bank_shop_and_exchange`, `hostile_commands_never_crash_or_mint`,
barter tests). Any new feature that creates or destroys gold or items must go through the
ledger and be covered by the audit.
