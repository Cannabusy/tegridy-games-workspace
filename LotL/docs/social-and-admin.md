# Social and admin

Checked against the code on 2026-12-12 (commit `8fd6b42`; clans, staff mute and minimap ally
icons added the same day, protocol 38).

## Chat (`client/src/chat.rs`, `protocol/src/chat.rs`)

- Enter opens the line, Enter sends, Esc cancels; while typing, keys go only to chat. Closed,
  the box is only "Press Enter to chat (N new)". The box sits `chat::MARGIN` (10 px) from the
  view's left and bottom edges (Austin, 2026-12-13). No hint text in the typing line: chat
  commands are listed in Settings > Controls.
- World-wide chat plus clan chat (`/c`; no local or party channels, and no parties at all). Lines are cleaned and
  rate-limited (one per 0.8 s) in the network worker; the server keeps the last 64, joiners get
  the last 8. Lines meant for one player (whispers, notices) go only to them.
- Kinds: world, whisper from, whisper to (pink), notice (system lines), `KIND_TRADE` (purple
  trade asks), `KIND_CLAN` (light blue, "[Clan] name:", no chat bubble).
- Profanity filter is client-side (`chat::mask`, Settings, on by default).
- Chat bubbles float over a speaker for 6 s (Settings `chat_bubbles`).
- No global chat spam about world events (Austin): realm state is shown quietly on the minimap.
- Server announcements (`KIND_ANNOUNCE`: the admin panel's Announce and the release's
  "Server restart in 10 min" heads-up, sent once) never go into chat: the client shows each
  once across the top of the view for 6 s (`restart.rs`), hiding the boss bar and event banner
  while it stands. Joiners do not get old ones. The restart countdown (`S_RESTART`) is a slim
  "Server restart in 0:42" banner (Austin, 2026-12-13: short, no spam).

### Slash commands (`protocol/src/chat.rs` `command`)

| Command | Does |
|---|---|
| `/w name text` (`/msg`, `/whisper`, `/t`, `/tell`) | Whisper, also across worlds on this machine |
| `/add name` (`/friend`) | Add a friend |
| `/del name` (`/remove`, `/unfriend`) | Remove a friend |
| `/tp name` (`/teleport`) | Teleport to a friend or clan member out in an open realm of this world (not from a dungeon; 10 s cooldown after any teleport, R home included) |
| `/ignore name` (`/block`), `/unignore name` (`/unblock`) | Hide their world chat and drop their whispers and trade asks |
| `/dps` | In your hideout: start the damage meter at the training dummies (see world.md) |
| `/c text` (`/cc`) | Say it to your clan, on every world of this machine |
| `/clan create name` | Found a clan (3-20 letters, digits, single spaces; unique) |
| `/clan invite name` | Leader/officers: invite a player (invite lasts 3 days) |
| `/clan join [clan]`, `/clan decline clan` | Answer an invite (`join` alone if there is one) |
| `/clan leave` | Leave; a leader hands on to the oldest officer, else oldest member; the last member ends the clan |
| `/clan kick name` | Leader/officers: remove a member of a lower rank |
| `/clan promote name`, `/clan demote name`, `/clan leader name`, `/clan disband` | Leader only |
| `/clan` | Lists the clan commands |
| `/admin` | Admin panel (admins only; others get "unknown command") |

## Friends and ignore (`server/src/social.rs`)

- Social tab has three small pages: **Friends**, **Clan**, **Ignored** (`Hud::social_page`,
  headless `--tab social|clan|ignored`). Friends show where they are (Here / world name /
  Offline). Click to whisper; right-click for Message, Teleport to, Hop to (signs in on the
  friend's world and teleports), Remove, Invite to the clan (officers), Ignore.
- Friends draw **solid** (exempt from the other-players fade) with a **green outline**, clan
  members solid with a **light blue outline** (`Game::ally` = `friend` or `clanmate`,
  `render::CLAN_GLOW`); health bars default to yourself + friends and clan.
- Minimap: friends are tiny **green figures**, clan members **light blue dots**, drawn over
  everyone else, named on hover. Out in a realm they show **anywhere in that realm**, not only
  in view (`S_MATES`, once a second), and a **click teleports** to them (`/tp name`); hover
  shows "Click to teleport" or the seconds left on the 10 s cooldown that follows any teleport.
- Files beside `users.tsv`: `friends/<account>.txt`, `ignore/<account>.txt`,
  `presence/<world>.tsv` (who is on, every 3 s), `mail/<world>/*.msg` (cross-world whispers,
  read twice a second). **Worlds on other machines can't see each other's players** (all
  sharing is through the local accounts folder).
- Names: `S_NAMES` maps entity ids to names; hovering a character shows its name.

## Clans (`server/src/clans.rs`)

Austin (2026-12-12): **clans only, no parties** (the friends list covers the rest).

- One clan per account, up to 50 members (`CLAN_MAX`). Ranks: Member, Officer, Leader. Officers
  invite and remove lower ranks; the leader also promotes/demotes, hands on and disbands.
- Social > Clan: no clan = Create button and open invites (Join / No); in a clan = name, member
  count and your rank, members with rank tag and where they are (click to whisper, right-click
  for Message, Teleport, Hop to, promote/demote/leader/remove as your rank allows, Add friend),
  "/c" hint and Leave clan (click twice). A new invite also shows as a chat notice.
- Files beside `users.tsv`, shared by every world on the machine: `clans/<slug>.tsv` (`name`,
  `member name rank`, `invite name expires`), written whole and renamed in; re-read when the
  time stamp changes (every 3 s and before each command). `clanmail/<world>/*.msg` carries clan
  lines and notices to members on other worlds (read twice a second, deleted once read).
- `S_CLAN` (`ClanView`) is sent to each member when anything in it changes (members, where
  they are, invites).
- No clan tag over heads, clan bank or clan cost yet.

## Admin panel (`client/src/admin.rs`, `protocol/src/admin.rs`, `server/src/admin.rs`)

- `/admin` in chat. Only accounts in `admins.txt` beside `users.tsv` get `S_ADMIN` (a missing
  file is written naming nobody, OPS-01; add a name by hand, see operations.md "Admins"); every request is re-checked on the kernel
  thread, non-admin requests are dropped silently. The check comes first, from the requesting
  character alone, before any player list is built (SEC-06, `game.rs` `admin_of`).
- Finished player-to-player trades are logged server-side (OPS-08) to `trades.tsv` in the
  world's data folder: time, world, both accounts, and what each side gave (gear with its
  instance id, coins and other stackables by count). Never published (operations.md "Log files").
- Trade asks (`TR_P_ASK`): one a second per connection (faster ones dropped in `net.rs`), and
  the server looks up only the two players (`trade_pair`), never a list of everyone (SEC-06).
- Actions: go to, bring, heal, kick, ban / unban (online player or any account name), gold to
  a player's bank (ledgered, max 1M at a time), give an item by base id, spawn an enemy beside
  you (not in safe places), announce to the world (shown across the top, not in chat).
- Tabs: Players, Bots, Tuning, Reports, Mutes, Server (window 680 x 440).
- **Players** (2026-12-13): also **Make admin / Remove admin** (`AD_SET_ADMIN`; writes
  `admins.txt`, the player is told; you can't remove yourself; an "A" marks admins in the list)
  and **Rename** (`AD_RENAME`, type a name, Enter or the button): every class of that character
  on the account takes the new name (same rules as a new character: valid, not another
  account's). Clan membership/invites and every friends and ignore list on disk follow the new
  name; the save is written at once and the player is told.
- **Bots**: where you stand and its count/cap, `+5 +10 +25 Fill` and **Send home**
  (`AD_SUMMON` arg = count, `AD_SEND_HOME`). Only in a dungeon instance or an open realm (not
  Pocket Dim or the hideout); never past the cap (`tune` dungeon 50, Abyss 200, realm 200).
  `Harness::summon_residents` takes residents in Pocket Dim or out in realms, highest level first,
  never ones in another dungeon or winding down; they land in a ring round you, a dungeon's way
  out leads back where they were (or Pocket Dim). In a dungeon they fight on toward the boss,
  in a realm they pick a camp there (`Brain::summoned`). Send home = one recall each
  (`Brain::send_home`). Also **Dungeon portal beside you** (`AD_DUNGEON`, any dungeon kind).
- **Tuning**: the dev client's knob pages (World, Combat, Loot, Economy, Realms, Dungeons) as
  `- value +` rows, a blue dot and a default button when changed, Reset page; Boosts page:
  x1.5 / x2 / x3 for an hour, Stop. Sent as `AD_KNOB`/`AD_BOOST`/`AD_RESET`, carried out by the
  same code as the dev client (`dev_request`), so `tuning.cfg`, `S_LIVE` and boost announcements
  are identical. Values shown come from the client's own `S_LIVE` table. Per-class knobs,
  projectile/enemy edits and realm controls stay in `lotl-dev`.
- **Server**: also **Edit layout** (EDIT-004, enabled inside an ordinary dungeon): closes the
  window and starts the live dungeon layout editor (Walls / Props / Ground / Spawn: left
  adds, right deletes) (`client/src/layout_edit.rs`; world.md
  "Live editing"). Layout ops 27-30 answer with a chat note and the map itself, not a fresh
  panel, and a panel that arrives while the editor is on does not pop the window open.
- `bans.txt` beside `users.tsv`; the sign-in thread refuses banned accounts (`ACC_BANNED`).
- **Maintenance mode** (OPS-11): a `maintenance` file beside `users.tsv` lets only admins sign
  in (others get "The server is busy"); logged in `admin.log` when it changes (operations.md).
- **Ban and mute reasons and lengths** (OPS-10, 2026-12-19; no protocol change): the ban-by-name
  and mute-by-name fields read `account [length] [reason]`, a length being `30m`, `12h`, `7d`
  or `perm` (`admin::parse_sanction`; account names have no spaces, so a plain name reads as
  before). A ban with no length lasts until lifted; a mute with none takes the button's length.
  A ban of a picked player (Players tab) has no text, so it lasts until lifted with no reason.
  `bans.tsv` beside `bans.txt` keeps each ban's end (0: until lifted), the admin and the reason;
  `bans.txt` still names every banned account, so a build from before still refuses them all
  (temporary ones as lasting). A ban whose end has passed no longer counts at sign-in or in the
  panel's list, and leaves both files at the next ban or unban. Mutes keep their reason in
  `mutes.tsv` (the column was always there, written empty). The result line in `admin.log`
  says the length and the reason ("Banned x for 7 days: botting."); `server --inspect` shows a
  ban's end, admin and reason. The panel's lists still show names and time left only (showing
  reasons there is a client change).
- **Staff mute** (`AD_MUTE` arg = minutes, 0 = until lifted; `AD_UNMUTE`): an admin-only
  punishment. A muted account can play and trade but its world chat, whispers and clan chat
  are refused with "You are muted for N more hours". Players tab: Mute 1 hour / 1 day / no end
  or Unmute (muted players have a red M in the list); Mutes tab: mute any account by name and
  the muted list with time left. Stored in `mutes.tsv` beside `users.tsv` (account, until unix
  time, by, reason; shared by all worlds; ended mutes pruned on the next write). Admins can't
  be muted. Players are told when muted and unmuted. Not a player feature (players have ignore).
- Every admin action is logged to `admin.log` in the world's data folder (`data/admin.log` for the main world, `data/<world>/admin.log` for a child): time to the second, the op by number and name, the target's name and account, the result; refused requests from non-admins as `DENIED` lines (once a minute per account); dev-client ops too, announcements included (OPS-03/04/05, format in operations.md). So is every character mode conversion (a `mode` line: account, class, level and the dated entry `day:tick:from:to:place:x:y`; S47), which is also kept in the character's save (`modes=`).

- **Offline accounts** (OPS-06): the panel lists online players only; `server --inspect
  <account>` on the server machine prints an offline account's characters, gear, pack and
  bank with instance ids, gold, holder world, ban and mute (operations.md "Looking up an account").

## Dev client

Live control of a running world (knobs, boosts, projectiles, enemies, realms, dungeons and the
same moderation as the panel, minus go-to/bring) is the separate `lotl-dev` program: see
[dev-client.md](dev-client.md). Same admin list, same `data/admin.log`.

## Bug reports (`client/src/report.rs`, `server/src/reports.rs`)

- Bug button top-right of the view: up to 200 bytes plus fps, frame ms and KB/s. The server
  adds time, world, account, class, level and position.
- Limits: 1 a minute per connection, 1 per 2 minutes and 10 a day per account, 60 an hour per
  world. No screenshots (bandwidth and disk).
- `data/reports.log`; newest 30 in the admin panel's Reports tab. Logs rotate at 512 KB into
  one `.old.log`.
