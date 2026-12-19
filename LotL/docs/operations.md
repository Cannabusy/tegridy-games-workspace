# Operations: build, release, host

Checked 2026-12-12. Austin is not a server person: give him paste-ready commands (Hostinger web
terminal as root on the VPS, PowerShell on his PC). Never store the VPS password.

## Build and run locally

Rust 1.84+ (`https://rustup.rs`). From `LotL/`:

| Windows | Any system | Does |
|---|---|---|
| `run.bat` | `cargo run --release --bin server -- --seats 150 --mature --free-gold` | Server (World 1, starts the other `worlds.cfg` worlds as children). `http://localhost:7777/status` |
| `play.bat` | `cargo run --release --bin lotl` | Client (window on Windows; headless elsewhere) |
| `editor.bat` | `cargo run --release --bin lotl-editor` | Editor |
| `bots.bat` | `cargo run --release --bin bots -- --count 200 --seconds 60` | Load test, PASS/FAIL |
| | `cargo test --release` | All tests |

`[profile.dev] opt-level = 2`: plain `cargo run` is fast enough to play. Set `LOTL_SERVER`
before building a client meant for another server (it is baked in).
In cloud sessions build with `CARGO_TARGET_DIR` outside `/mnt/project-files` (that mount can't
run programs).

## Packaging (exes are never in Git)

`package.bat` (Windows) or `./package.sh` (Linux, cross-compiles; needs
`rustup target add x86_64-pc-windows-gnu` and `gcc-mingw-w64-x86-64 zip`) make `release/LotL/`
and `LotL-windows.zip`: `server.exe`, `LotL.exe`, `LotL-editor.exe`, `content/`, `web/`,
`worlds.cfg` and the launchers in `packaging/windows/` (`1 Start server.bat`, `2 Play.bat`,
`3 Editor.bat`). App icon: `assets/icon/lotl.png` > `tools/make_icon.py` > `lotl.ico`/`lotl.res`,
linked by `crates/winres.rs`.

## The test server

- **VPS**: Hostinger KVM 2, Boston, Ubuntu 24.04, `2.24.223.62`. Set up once by
  `LotL/deploy/setup-vps.sh` (user `lotl`, `/home/lotl/live` with `data/` saves, systemd service
  `lotl` restarting on crash, nginx serving `/srv/lotl-updates`, firewall 22/80/443/7777/7778,
  deploy SSH key, daily save backup at 05:00).
- **Domain** `tegridy.games` (DNS at IONOS): `play.tegridy.games` (game, port 7777) and
  `updates.tegridy.games` (launcher files, HTTPS via certbot) point at the VPS, no CDN. `www` is
  on Cloudflare; never proxy `play`.
- Measured: one world with 150 bots ~21 MB RAM, ~10% of a core, ticks ~0.6 ms; ~3 KB/s per
  player; ~70 ms ping from Chicago.
- The live server runs **without** `--free-gold` (no free gold packs).
- Backups: the `lotl` crontab keeps only the 2 newest daily backups (prunes at 05:10; installed
  by each release). Austin wants file cleanliness.
- **Daily backup** (SEC-13, 2026-12-19; takes effect at the next release): `deploy/backup.sh`,
  copied to `~/live/backup.sh` and run by the `lotl` crontab at 05:05. It copies `data/characters`
  while holding `characters/.lock` (`flock`), the lock every world holds while it writes a batch
  of account files, so the backup never holds one side of a trade without the other (a plain
  `tar` of the live folder could). Everything else in `data/` is copied too, except the analysis
  logs (`market-*`, `economy*`, `coins-by-danger`, `currency`, `abuse`, `tickstats`, `slow`: up
  to about 240 MB a world) and `presence/`; `items.log`, `admin.log`, `reports.log` and
  `crash.log` stay in. Then it unpacks the archive into a scratch folder, counts the account files
  against the copy and runs `server --scan-items` on it; only a backup that passes replaces
  `~/backups/data-<date>.tgz`. One line per run in `~/backups/backup.log` (size, accounts, seconds
  under the lock, scan result; last 400 lines). The 2 newest daily backups are kept.
  The machine's old `/etc/cron.d/lotl-backup` tar (05:00) still runs on the existing VPS until
  someone with root reruns `setup-vps.sh` or deletes that file; the 05:05 run replaces its file
  the same day. The pre-release backup in the release workflow is still a plain `tar` of the live
  folder (taken during the restart warning).
- **Restore from a daily backup**: stop the service (`sudo systemctl stop lotl`), move
  `~/live/data` aside, `tar -xzf ~/backups/data-<date>.tgz -C ~/live`, run
  `~/live/server --scan-items --data ~/live/data` (exit 0), start the service. A journal under
  `characters/journal/` in the backup is finished at start, as after a crash.
- **Admins**: `admins.txt` beside `users.tsv` (the owner account is listed there; its name is not published here).
  A server that finds no `admins.txt` (a fresh data folder, a new machine, a packaged server)
  writes one naming **nobody** and prints `admins: none. To make an account an admin, add its
  name on a line of <path>` (OPS-01, 2026-12-19; it used to write the owner's account name, which
  the first person to register that name on a fresh server would have become). To name the first
  admin: create the account in game, then add its name on its own line of `admins.txt` (read
  again within a second of the file changing, by each world's claims thread; no restart; SEC-08:
  the tick no longer checks the file's date on every admin request and chat line). An existing `admins.txt` is never changed at start.
- **Bans** (OPS-10): `bans.txt` (names) and `bans.tsv` (end, admin, reason) beside
  `users.tsv`. Ban by name in the admin panel as `account 7d reason` (`30m`, `12h`, `7d`,
  `perm`); a temporary ban ends by itself. To lift one by hand, delete its line from both files
  (read again within a second).
- **Live tuning**: `tuning.cfg` beside `users.tsv`, written by the dev client (`lotl-dev`, see
  [dev-client.md](dev-client.md)), read by every world on the machine; survives restarts and
  releases. Delete it to go back to the defaults.
- Claude cloud sessions **cannot SSH out or reach tegridy.games**. The VPS changes only through
  the release workflow or Austin. `gh api` can dispatch the workflow and read runs and logs.

## Releasing: GitHub Actions "LotL release"

`.github/workflows/lotl-release.yml`, run by hand (`workflow_dispatch`). Inputs: `run_tests`
(default on), `warn_secs` (in-game countdown, default 60), `wipe_saves` (wipes all live data and
backups; used once on 2026-12-11).

1. **heads_up**: writes `~/live/data/update-soon`; each world announces "Server restart in 10
   min" once across the top of the view (not in chat).
2. **linux**: tests, builds the server and the `lotl-release` tool, installs the tool on the
   VPS and reads the public signing key.
3. **windows**: builds `LotL.exe` (with `vars.LOTL_SERVER` = `play.tegridy.games:7777` and
   `LOTL_BUILD` = commit) and `LotL Launcher.exe`.
4. **publish**: builds update files (`files/<sha256>` + body.json) into
   `/srv/lotl-updates/test`, logs **server health since the last release** (restarts, crash
   lines, `slow.log`, net counters), writes `~/live/data/restart` (countdown banner; worlds save
   3 s before), deploys to `/home/lotl/live` and restarts, then signs the manifest on the VPS
   with `/home/lotl/.lotl-signing.key` (ed25519; the key never leaves the VPS).
5. **call_off**: on failure or cancel, removes the heads-up.

**Candidate switches on the VPS (2026-12-16).** `deploy/server.args` lists the economy candidate
flags the reviewer approved (REV rows in the register). The release copies it to
`~/live/server.args`; the main server reads it at start (only candidate flags: `EconConfig::FLAGS`,
`--loot-candidate`, `--egg-*`) and forwards them to its child worlds. Remove a line and release to
turn one off; saves are untouched either way.

Before the publish step replaces anything, it keeps a **rollback point** (Austin, 2026-12-15:
preserve rollback builds and save backups): the running build (server, content, web,
worlds.cfg, server.args, VERSION) in `~/rollback/<old commit>-<time>/` and every save in
`~/backups/pre-release-<time>-<old commit>.tgz`; the five newest of each are kept.

**Rolling back** (DR-02 guard, stream A): dispatch the release workflow with `build_ref` set to
the earlier commit's full sha (only commits from `d41873e` on: older ones have no
`deploy/update-signing.pub`, so the workflow's linux job fails before anything changes). That builds and publishes the older server and client together
(an old server lets in only its own client), and before anything changes its **Market rollback
guard** step runs: when the build being released reads only plain Market codes (no
`town::listing`, protocol 126 and before) and the live build knows `--rollback-check`, it runs
`cd ~/live && ./server --rollback-check` on the VPS. That check reads every saved Market offer
(account files and an unfinished save batch in `characters/journal/`) and every guide price
(`data/guides.tsv` and each world folder's); exit 1 lists the rarity-keyed ones, which an older
build would misread as Common, and the release stops there. Recovery is then turning
`--market-rarity` off in `server.args` (offers stay in their books and still fill and collect),
or restoring a `pre-release` backup; never a conversion.

By hand on the VPS (when GitHub cannot reach it): run the same check first and stop on exit 1.
Then `sudo systemctl stop lotl`, copy the rollback folder's files over `~/live/` (never
`data/`), restore the matching `pre-release` saves if the newer build wrote saves the old one
cannot read (a lower protocol reads newer fields as absent; see docs/protocol.md), then
`sudo systemctl start lotl`. Launchers keep the newer client, which the older server refuses,
until a release of the older commit is published, so the workflow is the normal way.

Secrets: `VPS_HOST`, `VPS_SSH_KEY`, `VPS_KNOWN_HOSTS`. Every release restarts the server, and
because of the build check every player must update through the launcher.

Austin's rule (2026-12-11): when a batch he asked for is finished and tested, release it
without waiting, unless he says to hold.

**Maintenance mode** (OPS-11, 2026-12-19): `touch /home/lotl/live/data/maintenance` (the
accounts folder, beside `users.tsv`; one file for every world on the machine). While it is
there, sign-ins and new accounts from anyone not in `admins.txt` are refused with the existing
"The server is busy. Try again in a moment." (`ACC_BUSY`, no client change); admins sign in as
usual; players already in play stay (kick or restart to empty a world). Checked by the sign-in
thread at each sign-in, never by the tick. Each world writes `maintenance on` / `maintenance
off` to its `admin.log` within a second of the file appearing or going. Delete the file to
open sign-ins again. There is no panel button for it (that would be a protocol and client
change).

Warn players by hand on the VPS:
`echo $(( $(date +%s) + 120 )) > /home/lotl/live/data/restart` (delete the file to call it off).

## The launcher (`LotL/launcher/`, its own cargo workspace, crates allowed)

- `app` = `LotL Launcher.exe` (egui + Austin's dank-ui splash, pinned by git rev), `manifest` =
  the signed manifest format, `tool` = `lotl-release`.
- Testers download `https://updates.tegridy.games/LotL-Launcher.exe`. It installs the game to
  `%LOCALAPPDATA%\LotL\game`, checks `https://updates.tegridy.games/test/manifest.json`
  (ed25519-signed), updates itself first if needed, downloads only files whose SHA-256 differs
  (8 at a time), removes files the old release had (never `lotl.cfg`, `login.dat`,
  `settings.cfg`), then starts `LotL.exe`. Flags: `--check` (no window), `--steam` (skip
  updates), `--dir`, `--url`.
- **content.pak** (`lw_shared::pak`): players get `LotL.exe` + `content.pak` (the content
  folder in one scrambled file with a SHA-256 index), rebuilt locally from changed files. Make
  one by hand: `lotl-release pack --dir content --out content.pak`.
- Austin has his own app-selling backend with encrypted-vault auto-updates; details never
  given, the VPS setup is what is used. No invite codes. **Steam later** (he has the SDK,
  awaiting approval).

## Logs and troubleshooting

| Where | What |
|---|---|
| `data/slow.log` (server) | Ticks with 50 ms or more of work, or starting over 100 ms after the last (STAB-015; 100/250 ms before), with nine phases (input, sim, brains, frame, status, social, save, logs, handover), players online (not saved characters, which older lines counted), and what the tick did (commands by kind with their time, save batch, social refresh, economy/Market lines, instances opened). The file outlives releases: each server start writes `started build <commit> at unix <t>` and each slow line starts with `unix <t>`, so lines above the last start line are from older builds |
| `/status` JSON | Players, residents, tick stats, net counters (`net.silent` = dropped silent clients; `net.refused` = sockets closed at accept for the connection caps, `net.expired` = sockets closed past a deadline, SEC-04; caps set with `--conns-per-ip` (16) and `--max-conns` (4,096), passed on to child worlds). `ticks` (STAB-015): every tick since the start, whole work and gap between tick starts, p50/p95/p99/p999/max/mean and counts at 50/100/250/500 ms and over, each phase's worst and mean; `ticks5m` the same for the last finished five minutes. Public and aggregate: read it in a browser at `http://play.tegridy.games:7777/status` (world 2: 7778) |
| `data/tickstats.log` (server, STAB-015) | One tab-separated line per five minutes: work and gap percentiles and over-50/100/250/500 counts, worst phase, each phase's worst, players/residents/monsters/connections, snapshots skipped and kicks, KB/s out, machine CPU busy/iowait/steal, this process's CPU, pressure stalls (cpu, io, io full, memory) where the kernel has them, game-thread involuntary context switches (it waited for a CPU), memory, load, and commands by kind (count / total ms / worst tick ms). Aggregates only |
| `data/crash.log`, `data/<world>/crash.log` (SEC-07) | One line per panic: `unix <t>`, `build <commit>`, `thread <name>`, message, `at <file:line>`, also printed to stderr as `PANIC ...`. A panic on **any** thread (saver, claims, sign-in, a network worker, the tick) now ends the world's process at once (abort, non-zero): systemd restarts the main world after 5 s, and the main world restarts a child world that stopped after 5 s (`world <name> stopped (...)` in the main world's crash.log). Before, a dead saver let the world play on with no save reaching the disk. 256 KB, one `crash.log.1` kept |
| `data/reports.log` | Bug reports (512 KB + one `.old.log`) |
| `data/admin.log` (each world's own data folder: `data/admin.log` for the main world, `data/<world>/admin.log` for a child) | The audit trail (OPS-03/04/05, 2026-12-19). One tab-separated line per privileged action: time to the second (UTC), world, admin account, what (`op 7 gold`, `dev 2 knob`, `dev 6 admin, op 9 announce`), `target <name> (<account>)` or `-`, `arg`, the text, the result (`-` if none; announcements say `announced`). Every admin-panel op but refresh and every dev-client op but the state poll is logged, whatever its answer. Refused requests from accounts that are not admins are `DENIED op ...` / `DENIED dev ...` lines, at most one a minute per account. Character mode conversions are `mode` lines. 4 MB, then `admin.log.1` .. `admin.log.3` (16 MB; an `admin.old.log` from before stays until deleted) |
| `data/<world>/…` logs below | Capped and rotated (REV-028): see "Log files" |
| `lag.log` (client) | Frames over 250 ms, server silences over 500 ms, reconnects. The last session's file is kept as `lag.old.log` (DIST-02) |
| `crash.log` (client, DIST-02) | Panics and failed starts (content pack, window): message, file and line, build, OS, the last start-up steps. 64 KB, then one `crash.old.log` |
| `sound.log` (client) | Audio device, music changes, levels |
| Ops report (`LotL ops report` workflow, every 6 h or on dispatch; `tools/ops-report.sh`) | Aggregates only, safe for the public repo: host CPU/memory/disk/steal, restarts, per-world tick percentiles and counts over 50/100 ms since start, slow ticks since the last start by phase, tickstats.log tail, economy deltas by mode, coins by danger, Market fills by buyer/seller kind. Never names, IPs or raw rows; no artifacts |
| Release run heads_up job | Courtesy notice only. If its runner has no SSH (DEPLOY-008) it warns and the summary says "heads-up NOT sent"; that is not a deploy failure. The deploy is judged by publish's Verify step |
| Release run "Server health" step | Restarts, crashes, slow ticks since the last release: check it when players report drops |

"N ms of work" large in `slow.log` means our code; "since the last tick began" large with little
work means the machine paused the process.

## Log files

Austin's standing rule: every file the server writes on the VPS is capped or rotated. The
analysis logs use `persist::rotating` (server/src/persist.rs): before a write would take the file
past its cap, `name` becomes `name.1`, `name.1` becomes `name.2`, and the oldest is deleted; each
new file starts with the header. A file whose header differs from the build's (a column change)
is rotated at start instead of being mixed. Sizes are picked to hold several days of history at
a busy world's rate; the `.1`/`.2` files are where to look for older data (tools/market-report
reads them like the live file).

| File (world data folder) | Cap | Old files kept | Most on disk |
|---|---|---|---|
| `market-stats.tsv` (MKT-005/006 windows) | 32 MB | 2 | 96 MB |
| `market-trades.tsv` (MKT-003 fills) | 16 MB | 2 | 48 MB |
| `market-prices.tsv` | 8 MB | 2 | 24 MB |
| `items.log` (item instance events with their cause, OPS-07) | 8 MB | 2 | 24 MB |
| `economy.tsv` (ECON-012 telemetry, every 10 min) | 4 MB | 2 | 12 MB |
| `coins-by-danger.tsv` (SB-06: dungeon coin rolls, stacks, gold won and expected by mode and danger, every 10 min) | 4 MB | 2 | 12 MB |
| `abuse.tsv` (watch flags) | 4 MB | 2 | 12 MB |
| `trades.tsv` (OPS-08: player-to-player trades: time, world, both accounts, what each gave with instance ids; coins and other stackables by count) | 4 MB | 2 | 12 MB |
| `currency.tsv` (ECON-011 flows and holdings) | 4 MB | 2 | 12 MB |
| `economy-residents.tsv` | 2 MB | 2 | 6 MB |
| `market-events.tsv` (thin data, restarts) | 1 MB | 1 | 2 MB |
| `slow.log` (also 500 lines a run) | 1 MB | 1 | 2 MB |
| `tickstats.log` (STAB-015, one line per 5 min, ~0.5 KB) | 1 MB | 2 | 3 MB |
| `reports.log` (world data folder) | 512 KB | 1 (`.old.log`) | 1 MB |
| `admin.log` (world data folder, OPS-04) | 4 MB | 3 (`.1`-`.3`) | 16 MB |
| `crash.log` (SEC-07, written at once by the panic hook) | 256 KB | 1 | 512 KB |

All together at most about 270 MB per world (admin.log now keeps 16 MB, crash.log 0.5 MB, trades.tsv 12 MB). Saves and backups are not logs and are not
rotated (2 local daily backups, see above; the daily backup leaves the analysis logs out, SEC-13).

## Known operational gaps

- No TLS on game traffic (login key in the clear); updates are HTTPS + signed.
- No save on an unplanned shutdown (20 s save cadence; planned restarts save).
- Off-site backups: none (only 2 local daily backups). Per-account restore from those exists
  (OPS-13, "Incident recovery runbook").
- Real payments: none (`TR_BUY_GOLD` is a placeholder).
- Accounts are per machine (`users.tsv`); worlds on different machines share nothing.

## Looking up an account (OPS-06, 2026-12-19)

`server --inspect <account> --data <dir> [--content <dir>]` prints one account as saved, whether
it is online or not, and stops before anything listens (safe beside a running server; it
writes nothing). It shows the world that holds the account and whether that world is running,
when the account file was last written (the last save that changed something: "last seen" for
an offline account), whether it is online now and as which character (fresh presence files),
ban and mute, the Graveyard count, then each character: class, level, mode, gold (bank, carried
coins, Market takings), worn gear, pack and bank with item names and instance ids, Market offers,
quarantined copies and loot bags, and the account's gold in all. It never reads `users.tsv`, so
no password hash or salt is printed. Run it from the folder that holds `content/` for item
names (else items show their code names). Do not paste its output into the repo or a workflow
log: it names the account.

## Following an item (OPS-07, 2026-12-19)

`items.log` (each world's data folder) has one line per event of a player's gear copy:
`unix time, tick, id, design, what, where, cause, link`. `what` is made, moved from ..., gone,
reworked, DUPLICATE quarantined or released from quarantine as ...; `where` is
`held:<account>#<n>`, `bank:<account>#<n>` or `bag:<account>`. `cause` says why:
`kill-drop`, `pickup`, `dropped` (into one's own bag), `move`, `craft`, `forge`, `enchant`,
`scrap`, `trade`, `market-list`, `market-collect` (bought, or handed back from a stopped sale),
`bank`, `death`, `admin` (grant, quarantine release or discard), `shop`, `use`, `reward`,
`bag-expired` (a bag that ran out, closed with its realm or was pushed out by a newer one),
`account` (the bank following the account to the character in play), `load` (first seen in an
old save, or a duplicate found at load) and `-` (nothing named it: gear put straight in by a
reward path). `link` is the other copy's id when the forge made a copy into another design (on
both lines), or the Market code of a listing and of a collection; `-` otherwise. Lines written
before this change have six columns.

`server --item-history <id> --data <dir>` follows one id (hex) through `items.log` and its
rotated files in `<dir>` and every child world folder in it, oldest first; on through forge
upgrades and quarantine releases to the new ids; across the Market as far as identity allows (a
listed piece loses its identity: the tool lists that listing's fills from `market-trades.tsv`
and the copies each buyer then collected under the same code, as candidates); and the
`admin.log` lines that name one of the ids. Read-only, safe beside a running server. Its output
names accounts: keep it off the repo and workflow logs.

## Incident recovery runbook (OPS-13, 2026-12-19)

Pick the smallest tool that fixes it. Every step below is on the VPS as `lotl`, in `~/live`.
Output of these tools names accounts: never paste it into the repo, an issue or a workflow log.

1. **Look first, change nothing.** `./server --inspect <account> --data data` (characters,
   gear and ids, gold, holder, ban) and `./server --item-history <id> --data data` (where a
   copy came from and went, with causes, across the Market as far as possible). `./server
   --scan-items --data data` for duplicate ids anywhere. Read `data/trades.tsv`,
   `data/admin.log` and `data/market-trades.tsv` for that account's trades, admin actions and
   Market fills around the time.
2. **Keep players out if needed.** `touch data/maintenance` (only admins can sign in; logged).
   Fix a single item in game where you can: the admin panel's quarantine Release/Discard,
   give, rename.
3. **One account lost or broke something** (a bad hand-over, a bug that ate a bank): restore
   only that account from the newest good backup.
   - Unpack the backup to a scratch folder: `mkdir -p ~/restore && tar -xzf
     ~/backups/data-<date>.tgz -C ~/restore` (gives `~/restore/data/`). Pre-release backups
     (`pre-release-*.tgz`) unpack the same way.
   - `./server --inspect <account> --data ~/restore/data` and compare with the live one.
   - Stop the server: `sudo systemctl stop lotl` (every world on the machine stops; their
     leases go stale within 60 s, and the tool refuses until they have).
   - `./server --restore-account <account> --from ~/restore/data --data data`. It refuses,
     changing nothing, if a world is still running, if the backup's file does not read whole
     as characters this build plays, if it holds a gear id twice, if another account holds one
     of its gear ids now (that item moved on since the backup: restoring would duplicate it;
     decide by hand from `--item-history`), or if an unfinished save batch names the account
     (start and stop the server once first). Otherwise it keeps the live file as
     `data/characters/<account>.tsv.bak` (replacing an older one), writes the backup's
     characters with the world that holds the account now and the later login-gold day, and
     adds a `restore-account` line to `data/admin.log`.
   - Start the server: `sudo systemctl start lotl`. Check with `--inspect` or in game.
   - What it cannot check: coins and stackables traded or sold since the backup (no ids). A
     restore gives back gold spent since; read `trades.tsv` and `market-trades.tsv` first and
     prefer an in-game admin grant for small losses.
   - Undo: stop the server, `cp data/characters/<account>.tsv.bak
     data/characters/<account>.tsv`, start it.
   - Delete `~/restore` afterwards (file cleanliness).
4. **Many accounts or the whole world are wrong:** restore the whole data folder from a daily
   backup (see "Restore from a daily backup" above), which loses everyone's play since then.
   That is a rollback of every player's progress: it needs Austin's word (charter section 2).
5. `rm data/maintenance` to open sign-ins. Note what happened and what was restored in the
   admin log's own lines (they are already there) and tell the lead; never in the public repo
   with names.

## Item duplicates (protocol 88)

- At start the server prints how many item ids more than one save claims; those copies are
  quarantined when their characters load, and each is a `DUPLICATE` line in `items.log`.
- `server --scan-items --data <dir>` prints the same report without starting a world (exit
  code 1 when there are any). Safe beside a running server.
- In game: admin panel, Players tab, pick the player: Quarantine lists what is held back,
  Release gives the first one back, Discard removes it. Decide from `items.log` (who had the
  id first, where it moved).
- `characters/journal/<world>.batch` exists only while a save is being written. If it is
  there after a crash, the next start finishes that save; do not delete it by hand.


## Character name clashes (SEC-02, 2026-12-19)

- Characters are keyed `name#class` on a world. If an account file names a character that is
  already loaded on this world under another account (or names one twice), the server prints
  `REFUSED <account>: ...` to its output and loads nothing of that account. Its file is not
  touched: no save rewrites it, so no character is lost. Before, the clashing character was
  skipped and the next save wrote the file without it.
- The player is told the account is elsewhere. On the other world the account loads as
  usual (hand-over works: the saver writes it from the file). To fix it, rename one of the two
  characters (admin Rename on the world where it loads, or edit the file with the server
  stopped), then the account loads here too.

## Account leases (SEC-03, 2026-12-19)

- Another world takes an account over only when the holding world's presence file
  (`presence/<world>.tsv`) has not been touched for **60 s** (was 12 s). Each world touches its
  own every second from a `lease` thread of its own (`server/src/lease.rs`), not behind the
  friends and clan disk jobs.
- A world whose own lease is 6 s old stops: no command, no world step, no save, and the saver
  refuses any batch built under the old lease. It prints and writes to `slow.log`
  `lease lapsed at tick N`; once the lease has been whole for 2 s the claims thread reads every
  account file the world holds, and accounts another world took over meanwhile are let go of
  unsaved (`<account> is held by another world now: let go of here, unsaved (SEC-03)`; their
  players see "Your account was signed in on another world."). Then `lease whole again at tick N
  after X s`. The saver also reports any account whose file names another world and the tick
  lets go of it the same way.
- If the pause fell inside a tick and an account was lost, the world cannot tell what moved after
  the take-over: it panics (`SEC-03: ... starting again from the last save` in `crash.log`) and
  systemd or the main world restarts it from its last save, which is whole.
- What players see: a world paused 6 s or more stands still about 2-3 s longer while it checks.
  A world that crashed and is not restarted keeps its accounts 60 s before another world can
  take them (a crash restarted by systemd is back within about 5 s and hands them over normally).
