# Client smoothness: start, sign in, switch character, quit (S55, 2026-12-15)

Austin's report (2026-12-15): the game takes 10-25 seconds before its window opens, with no
loading screen; there is lag on log in, log out and quit; things feel chunkier than before.
Earlier performance work measured only the server's tick. This round measured the client.

## Method

- `crates/client/src/boot.rs` marks each step with the time since the process began. The marks
  are written to `startup.log` beside the game (after the first frame, and again on quit), and
  printed live with `LOTL_TIMING=1`. A player's own `startup.log` gives these numbers for their
  machine.
- Linux build machine, 4 cores, release build, the headless client (`--headless`), content
  folder from the source tree, a local server (`server --seats 20`). Each number is one of
  2-3 runs that agreed within about 10%.
- `lotl --headless ... --relog` (new): once in the world, switch character, come back in, then
  quit; each step is marked.
- Memory: `VmRSS`/`VmHWM` of the client process.
- Baseline: `0dafe93` (`baseline/p119-0dafe93`) built in a separate worktree, same content.
  `7c72e19` contains the same start-up code (the cause below landed in `f22b704`, before both);
  the clone is shallow, so nothing older than `f22b704` could be built.

## Numbers

| Step | Before (main 4ab2493; 0dafe93 the same) | After |
|---|---|---|
| Start to window open | 16.4-19.0 s | 0.02 s (a "Loading..." card) |
| Start to menu (first frame drawn) | 16.4-19.0 s | 0.47 s |
| Client memory once warm | 7.7 GB (0dafe93: 7.7 GB) | 0.61 GB 9 s into play, 0.75 GB after 40 s of play |
| Log in click to in world (local server) | 2.9 s, screen frozen for 2.8 s of it | 2.2-2.6 s, screen never frozen (frames drawn throughout) |
| Switch character click to in world | about 2-3 s frozen (same path as log in: connect on the screen's thread, world map remade) | 0.10-0.21 s, never frozen |
| Log out click to login screen | immediate (no network) | immediate |
| Quit click to process gone | 0.35 s on Linux after the art was built (freeing 7 GB; longer on Windows) | 0.03 s |
| Slowest frame in 40 s of realm play | not measured before | 18-33 ms, none over 50 ms |

Log in includes making the world map (1.8 s on 4 idle cores, five realm islands of 2,080
tiles); on a player's 8-16 thread machine it is about 1 s. It now runs on its own thread while
"Entering the world..." stays on screen.

## Causes and fixes

1. **Every skin built before the window opened** (`crates/client/src/assets.rs`, `Art::rescale`
   first call, `self.atlas.warm(&skins)`; added in `f22b704`, 2026-12-14). It built all 198
   skins (every monster, class and keeper), every layer and clip, at both atlas sizes: 15.8 s of
   work on 4 cores, 5.1 GB of built sprites and 7.7 GB of process memory, all before
   `Window::open`. This is the 10-25 s start and, through memory pressure, likely much of the
   "chunkier" feel. **Fix**: the window opens first with a "Loading..." card (`main.rs`), then
   the art loads (0.45 s). A thread "art ahead" builds skins on the side at the size drawn now
   (`Atlas::build_skin`): the classes and town keepers at once, and each monster when it first
   appears in a snapshot (`Art::want`, called from the main loop for every monster entity),
   which is usually before it is on screen. A skin drawn before it is built is built then, as
   the atlas always did. The decoded sheet is let go once built. `Atlas::warm` (everything,
   every size) remains for the editor and tests.
2. **Connecting on the screen's thread** (`crates/client/src/front.rs` `sign_in`, which called
   `net::connect`): DNS, the TCP connect (up to 3 s timeout) and the WebSocket handshake (one
   more round trip, up to 3 s) froze the screen on every log in, world pick and switch
   character; against the VPS that is two round trips plus DNS per click, more on a poor
   connection. **Fix**: `sign_in` connects and sends the login on a "connect" thread; the screen
   shows "Connecting..." and `receive` takes the link when it is ready (`Front::connecting`). A
   failed connect shows the same messages as before.
3. **The world map made on the screen's thread** (`front.rs` welcome branch calling
   `Game::new`, which makes the whole map with `Terrain::generate_with`): 1.8-2.9 s frozen on
   every entry, and made again on every switch character. **Fix**: `Game::new` runs on a "world
   map" thread; the link waits with it (`Front::building`) so no message is lost, and the game
   takes the link once built. The map as made is kept (`game.rs` `world_map`, keyed by the
   seeds, size and content hash) and copied on the next entry to the same world (30 ms instead
   of 1.8 s). `Terrain` now derives `Clone` (no wire or rule change).
4. **Quit freed everything one by one** (`main.rs`, end of `main`): returning from `main`
   dropped every sprite, map and cache. **Fix**: on quit the session is dropped first (the
   socket closes and the server logs the character out and saves it, exactly as before), the
   `startup.log` is written, and the process exits.

## Regression

`cargo test --release --workspace`: 495 passed, 0 failed, 54 ignored (as before this change).
UI checked with headless shots of the character screen and the realm (monsters, class and
keepers drawn).

## Checked and not a cause

- Content pack read: 20 ms. Sounds (decoded on Windows at start): 30 ms. Music map: under 1 ms.
- Settings are written only when they change, without a disk flush.
- Server: no tick over 100 ms in `slow.log` during any of the logins (new accounts claimed with
  a flushed write). Roster 30-60 ms and welcome 20-50 ms after the request, locally.

## Not changed, for later

- Server: account claim, take-over and hand-over write with `sync_all` on the tick thread
  (`store.rs` `write_whole`, `game.rs` `acquire`/`handover`, which waits for the saver); and
  `store.wants()` lists a folder twice a second there. Harmless locally; on the VPS a slow disk
  flush would show as a slow tick at the moment someone first enters a world or changes world.
  The VPS's `data/slow.log` would show it. A cross-world hop waits up to half a second on each
  side for the hand-over polling.
- ~~The sprites built for monsters met stay in memory for the session~~: done in S56, held to
  a budget with eviction, and dungeon rosters built ahead ([phase-a-stability.md](phase-a-stability.md)).
- Log in still waits about 1-2 s for the world map on a first entry; making it on the side
  while the character screen is up would need the realm seeds in the roster (a wire change).
- Numbers are from Linux; Windows numbers come from a player's `startup.log`.

## Loading screen (S55b, 2026-12-15 evening)

Austin asked for a proper loading screen like the launcher's splash, held until everything the
menu shows is ready. The window opens with a plain "Loading..." line on the night backdrop
(0.02 s); once the fonts and art are read (0.45 s) the loading screen shows the turning portal,
the game's name, a progress bar and "Preparing heroes and keepers n / 25". It closes when the 25
skins of the first batch (the playable classes and the town's keepers) are built, then the main
menu opens with them ready. The builders now run three side by side (one core is left for the
game): measured here, menu at **2.4 s** with everything ready (5.6 s with one builder). Monsters
are still built as they come near. `LOTL_LOADING_SHOT=out.png` saves a picture of the screen.
Code: `front::loading_screen`, `front::first_card`, `Art::loading`, the loop after `Art::load`
in `main.rs`.
