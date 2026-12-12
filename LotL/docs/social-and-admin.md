# Social and admin

Checked against the code on 2026-12-12 (commit `8fd6b42`). **Clans, staff mute and minimap
ally dots are being built now**; update this file when they land.

## Chat (`client/src/chat.rs`, `protocol/src/chat.rs`)

- Enter opens the line, Enter sends, Esc cancels; while typing, keys go only to chat. Closed,
  the box is only "Press Enter to chat (N new)".
- World-wide chat for now (no local, clan or party channels). Lines are cleaned and
  rate-limited (one per 0.8 s) in the network worker; the server keeps the last 64, joiners get
  the last 8. Lines meant for one player (whispers, notices) go only to them.
- Kinds: world, whisper from, whisper to (pink), notice (system lines), `KIND_TRADE` (purple
  trade asks).
- Profanity filter is client-side (`chat::mask`, Settings, on by default).
- Chat bubbles float over a speaker for 6 s (Settings `chat_bubbles`).
- No global chat spam about world events (Austin): realm state is shown quietly on the minimap.
- Server notices for planned restarts: "update in about 10 minutes" (every 3 min) and the
  countdown banner (`S_RESTART`).

### Slash commands (`protocol/src/chat.rs` `command`)

| Command | Does |
|---|---|
| `/w name text` (`/msg`, `/whisper`, `/t`, `/tell`) | Whisper, also across worlds on this machine |
| `/add name` (`/friend`) | Add a friend |
| `/del name` (`/remove`, `/unfriend`) | Remove a friend |
| `/tp name` (`/teleport`) | Teleport to a friend out in an open realm of this world (not from a dungeon, not mid-fight in the Wilderness, once per 10 s) |
| `/ignore name` (`/block`), `/unignore name` (`/unblock`) | Hide their world chat and drop their whispers and trade asks |
| `/admin` | Admin panel (admins only; others get "unknown command") |

## Friends and ignore (`server/src/social.rs`)

- Social tab: friends with where they are (Here / world name / Offline). Click to whisper;
  right-click for Message, Teleport to, Hop to (signs in on the friend's world and teleports),
  Remove. Ignore list in the same tab.
- Friends draw **solid** (exempt from the other-players fade) with a **green outline**
  (`Game::ally`, `Look::glow`); health bars default to yourself + friends.
- Files beside `users.tsv`: `friends/<account>.txt`, `ignore/<account>.txt`,
  `presence/<world>.tsv` (who is on, every 3 s), `mail/<world>/*.msg` (cross-world whispers,
  read twice a second). **Worlds on other machines can't see each other's players** (all
  sharing is through the local accounts folder).
- Names: `S_NAMES` maps entity ids to names; hovering a character shows its name.

## Clans (planned, in progress)

Austin (2026-12-12): **clans only, no parties**. Clan members are exempt from the opacity fade
like friends, and show on the minimap as **light blue** dots (friends **green**). The minimap
should be higher resolution.

## Admin panel (`client/src/admin.rs`, `protocol/src/admin.rs`, `server/src/admin.rs`)

- `/admin` in chat. Only accounts in `admins.txt` beside `users.tsv` (auto-written with
  `cannabis`, Austin's admin account) get `S_ADMIN`; every request is re-checked on the kernel
  thread, non-admin requests are dropped silently.
- Actions: go to, bring, heal, kick, ban / unban (online player or any account name), gold to
  a player's bank (ledgered, max 1M at a time), give an item by base id, spawn an enemy beside
  you (not in safe places), announce to the world.
- Tabs: players, reports, server.
- `bans.txt` beside `users.tsv`; the sign-in thread refuses banned accounts (`ACC_BANNED`).
- **Staff mute** (planned, in progress): an admin-only punishment that stops a player chatting.
  Not a player feature (players have ignore).
- Every admin action is logged to `data/admin.log`.

## Bug reports (`client/src/report.rs`, `server/src/reports.rs`)

- Bug button top-right of the view: up to 200 bytes plus fps, frame ms and KB/s. The server
  adds time, world, account, class, level and position.
- Limits: 1 a minute per connection, 1 per 2 minutes and 10 a day per account, 60 an hour per
  world. No screenshots (bandwidth and disk).
- `data/reports.log`; newest 30 in the admin panel's Reports tab. Logs rotate at 512 KB into
  one `.old.log`.
