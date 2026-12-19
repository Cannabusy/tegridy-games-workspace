# Dev client (`lotl-dev`) and live tuning

Added 2026-12-12 (protocol 42). Austin asked for a dev client that is "extremely simple and super
compact", talks to the running server in real time, and controls most of the game: projectiles,
weapons, abilities, items/loot, economy, server modifiers and boosts, realm and dungeon settings.

## What it is

- `crates/dev` (bin `lotl-dev`, `dev.bat`). A separate program, like the editor; players never
  get it. Shares the editor's widget kit (`editor/src/kit.rs`) and the client's WebSocket code
  (`client/src/net.rs`) by `#[path]`, so there is one copy of each.
- Signs in with an **admin account** (`admins.txt` beside `users.tsv` on the server; a fresh
  server has none: add your account's name to that file, operations.md "Admins"). It sends
  `auth::DEV_BUILD` ("dev") as its build, so a released server lets it in whatever build it is;
  such a connection can only send `C_DEV`, never play or delete (`Conn::dev_only`).
- Non-admins get no answer at all; the dev client says "not on the server's admin list" after 4 s.
- It asks for the state about once a second (`DV_STATE`), so everything shown is live.
- Remembers server, account and login key in `lotl-dev.cfg` beside the exe.
- Reads the local `content/` (or `content.pak`) for names and previews; the header warns in red
  if the local pack's hash differs from the server's.

## Pages (left rail)

| Page | What |
|---|---|
| Overview | Players, bots, load, realms open, dungeons, number of changes; realm table with Open / Close / Collapse; every changed setting and edit with Undo; Reset everything (click twice) |
| World / Combat / Loot / Economy / Realms / Dungeons | The knobs of that tab (`tune::KNOBS`). A blue dot marks a changed knob; the button beside it shows the default and puts it back. "Reset tab" |
| Combat | Plus the per-class table: weapon damage, fire rate, ability damage for each class |
| Realms | Plus the live realm table |
| Dungeons | Plus open instances (players in, time left) and "Open a portal" (any dungeon, beside any player) |
| Boosts | XP, Loot, Materials, Daily gold: multiplier and minutes, Start / Stop. Everyone is told in chat when one starts and ends |
| Projectiles | Every shot in the pack: speed, life, hit size, pierce, ignores DEF, through walls, path (straight/wave/boomerang/accel/curve/loop/orbit with its amount, start delay, limit or radius), shape, colour, picture (any shot picture in the pack, or none), picture size. Live preview stage |
| Enemies | Health %, XP reward, hit size, sight, boss, look (any skin); per phase: below-health, movement, distance, speed; per attack: projectile, count, spread, period, delay, aim, angle, damage. Preview of the phase's attack pattern; Spawn beside a player |
| Players | Online list; Heal, Kick, Ban (until lifted, no reason: a length and reason are typed in the in-game panel's ban-by-name field, social-and-admin.md, OPS-10), Mute 1h / 1d / until lifted, Unmute, give gold (bank), give item by id, spawn an enemy or open a dungeon portal beside them; Announce to the world; lift a ban by name |
| Items | "Open item viewer" (also on the sign-in screen, no server needed): see below |

Go-to and bring stay in the in-game `/admin` panel (they need a character). Since 2026-12-13
the panel also has the knob pages and boosts (its Tuning tab), bot summons and dungeon portals,
through the same server code.

## Item viewer (`crates/dev/src/viewer.rs`, `crates/dev/viewer/`)

Added 2026-12-14 (Austin: one app for dev testing and item design). The item review page Claude
first made as a local tool now lives in lotl-dev and in the repo (Austin's 12-14 choice).

- Button on the Items page and on the sign-in screen. It runs the game client beside lotl-dev
  (`lotl --item-catalogue`, so icons are drawn exactly as slots draw them; `dev.bat` builds both),
  encodes the icons as PNG, adds Claude's staged proposals (`viewer/seeds.json`) and the egg
  templates (`viewer/egg-*.png`), writes `item-review.html` beside lotl-dev and opens it in the
  browser. About 15 s, on a thread.
- The page (`viewer/item_viewer.html`) keeps every feature: Icon/Name/Stats/Good checkboxes,
  notes, edit details, PNG import (drag onto an item, "+ New item", missing tier cells), tier
  grid, gaps, pets, egg editor, recipes, staged-change Apply/Dismiss, and Export (review + images
  JSON, which `tools/apply_item_review.py` applies). Work is kept in the browser's local storage
  (`lotl-item-review-v1`), so rebuilding never loses it.
- Headless: `lotl-dev --item-viewer out.html [--content dir]`.
- New staged proposals: replace `viewer/seeds.json` (an array of `{id, summary, data}`; the page
  offers each id once).

## The knobs (`crates/shared/src/tune.rs`)

44 global knobs plus 3 per class (24). Indexes go on the wire (never renumber; adding one bumps
`PROTOCOL`), keys go in the file. At their defaults they change nothing (all kernel tests pass
unchanged). Where each is applied (`World::tune`, `crates/kernel/src/world.rs`):

- **World**: XP (`give_xp` callers), enemy health (the once-a-second health pass, now over every
  monster: realm monsters `MON_HP`, dungeon ones party % x `DUNGEON_HP`), enemy damage
  (`monster_attack`), enemy speed and sight, enemy respawn, roamers (applies to realms built after
  the change), player respawn.
- **Combat** (client predicts these too, from `S_LIVE`): weapon damage, ability damage, healing,
  fire rate (`Tune::fire_period`), move speed (`Tune::move_speed`), mana cost and cooldown
  (`Tune::ability_cost`), and the healing cap (`heal_cap`, 2026-12-13: scales every class's
  healing-per-second budget, `class::HEAL_CAP_PCT`). Per class: damage, fire rate, ability.
- **Loot**: gear, potion, material, elixir and Gold Pouch drop rates, dungeon portal drops,
  dungeon loot bonus (150%), bag lifetime, loot share line (5%), helper XP (50%).
- **Economy**: daily gold, starting gold, Market tax (`Exchange::tax_pct`, shown in the client),
  buy limits %, buy-limit window (hours), guide price drift period.
- **Realms**: elites to close, collapse on/off, close warning, Abyss time, empty realm closes,
  realm cap (max 200).
- **Dungeons**: health per extra player (70%), dungeon cap, Abyss cap, enemy health and damage
  in dungeons, time limit, close-after-clear.

- **Permadeath** and **Softcore** (protocol 95): the reward multipliers by character mode,
  fourteen each: All rewards, then one per category (experience, ordinary / rare / untiered /
  set equipment, stat elixirs, forge plans, gathering, boss materials, event, currency, quest,
  seasonal). A category at -5% ("All" in the in-game panel) follows All rewards. Where each is
  applied: gameplay.md "Permadeath or softcore". 75 global knobs now.
- **Combat candidates of DR-12** (protocol 128, both 0 = off by default): `druid_forms_c`
  (1: a Druid's Wolf and Bear Charms give the `wolf-c` and `bear-c` rows of world.json's
  `forms`, with the 3.3-tile `form-claw`; 2: the Hawk Charm gives `hawk-c` too) and
  `inspired_dmg` (Inspired, the Bard's Ballad, also adds that percent to weapon damage).
  Measured in docs/class-druid-bard-dr12-2026-12-16.md. 77 global knobs now.

Boosts multiply on top: XP, Loot (gear and potions), Materials, Daily gold. The server ends them
by the clock (`Tune::expire`), the kernel only sees the percentage.

## Projectile and enemy edits (`crates/shared/src/live.rs`)

One line per change: `shot.<id>.<field> = <value>`, `enemy.<id>.<field>`, `enemy.<id>.p<N>.<field>`,
`enemy.<id>.p<N>.a<M>.<field>`. `Live::apply` makes them on a copy of the pack (the pack's hash is
kept, so clients are not refused); a value equal to the pack's removes the edit. The field lists
(`SHOT_FIELDS`, `ENEMY_FIELDS`, `PHASE_FIELDS`, `ATTACK_FIELDS`) drive the dev client's editors.
Player weapons and abilities fly the pack's shots, so editing a shot edits those weapons' look and
flight too.

## Server side (`crates/server/src/dev.rs`, `game.rs` `dev_request` / `dev_state`)

- `tuning.cfg` beside `users.tsv`: knobs (non-default only), boosts, edits. Shared by every world
  on the machine; each re-reads it within a second when it changes. Delete it (or Reset
  everything) to go back to the pack and the constants. At most 4,000 edits.
- Every change: saved, installed (`World::set_tune`, `World::content` swapped for the edited
  pack), and sent to every player as `S_LIVE` (the file's text) via the frame's `live` revision;
  players get it on joining too. The client applies it to its own pack (`Game::content`,
  `Game::tune`) and rebuilds shot pictures (`Art::follow_content`).
- Every dev action but the state poll is written to the world's `admin.log` (announcements and
  ops with no answer too; refused requests from non-admins as `DENIED` lines; OPS-03/05).

## Testing

`lotl-dev --headless --frames 120 --server 127.0.0.1:7777 --user U --pass P --page Projectiles
--select 2 --shot out.png --do knob:xp=300 --do boost:xp=200,60 --do edit:shot.arrow.speed=220
--do realm:3=open`. Tests: `tune::tests`, `live::tests`, `protocol dev::tests`,
`server dev::tests::changes_are_saved_installed_and_read_by_other_worlds`.

## Not yet (next steps)

- Item stat editing per item (items are code in `shared/src/item.rs`; loot rates and per-class
  weapon/ability tuning are live now). The item viewer reviews and proposes; applying stats is
  still by hand or script.
- "Save to pack": write the live edits into `content/*.json` so they ship with the next build.
- Graphs over time (players, load), and the bug report list (still in `/admin`).

## In-game admin panel: free shop and god mode (2026-12-14, protocol 93)

Austin asked for a shop where everything is free, for testing, that he never has to update.
`/admin` has an **Items** tab: five groups (Weapons, Abilities, Armour, Rings, Supplies), the
families inside each read from the items themselves (`Item::kind_name`), a search box, and a
grid of every design `item::all_defs()` makes (so a new item, tier, Untiered piece, resource,
food, key or plan appears with no list to maintain). A click gives it to the player picked on
the Players tab, or to yourself: one piece, or a stack of 50 for materials, resources and
food, six for potions (`AD_GIVE`, `World::admin_give`; materials go through the ledger).

The Players tab has a **God** button per player (`AD_GOD`, `Character.god`): nothing hurts
them and health and mana stay full, until it is turned off. It is saved with the character
(`god=1`) so a tester keeps it across logins, and shown as `[God]` in the panel. Admin only,
like everything in the panel. Tested (`workshop.rs`
`the_free_shop_gives_every_design_and_god_mode_takes_no_harm`) and seen on screen.
