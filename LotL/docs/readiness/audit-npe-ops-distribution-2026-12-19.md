# LotL pre-alpha audit: new player experience, ops/admin, distribution

2026-12-19. Read-only audit of `LotL/` at protocol 146 (`crates/protocol/src/lib.rs` `PROTOCOL`).
I checked the code, not only the docs. Nothing was built or run. Severity: **S1** blocks or
misleads a player or an operator, **S2** real gap, **S3** polish.
Authority: **AUTO** means it is within autonomous authority (bug fix, validation, logging,
tooling, docs, or non-intrusive QoL that uses existing systems). **AUSTIN** means it needs his
decision, and the alternatives are listed.

---------------------------------------------------------------------------------------------
## A. New player experience

### NPE-01 S1: every death shows the permadeath screen, Softcore included. AUTO
- Evidence: `crates/client/src/game.rs` (snapshot handling, `if dead && !self.was_dead`) sets
  `self.fell_for_good = true` on every death. The comment there dates from before Softcore
  existed ("Every player death is for good"). The client does know the mode (`Game::soft`, from
  the `S_INV` mode byte). `crates/client/src/ui.rs` (death overlay) then shows "FALLEN FOR GOOD",
  "Prestige and elixirs are lost" and "Waking in Pocket Dim at level 1..." to a Softcore player
  who keeps their level, worn gear, elixirs and prestige (`kernel/src/world.rs` `fall_soft`).
- Change: `self.fell_for_good = !self.soft;`. Give the Softcore branch one short accurate line,
  e.g. "Your pack is lost. Waking in Pocket Dim...". Add a client test for both modes. This is
  the single most confusing moment for a new Softcore player.

### NPE-02 S1: death text says gear "lies where you fell", but it is destroyed. AUTO
- The kernel destroys everything worn and carried on a permadeath, in the same step as the
  death, with no bags (`kernel/src/world.rs` `fall_for_good`, Austin 2026-12-14 22:03).
  These texts are wrong:
  - `client/src/ui.rs` death overlay: "Your gear lies where you fell."
  - `client/src/ui.rs` (~l.1640, Stats mode tooltip): "gear drops for anyone"
  - `server/src/game.rs` (~l.1031-1032, graveyard notice): "Its items were left where it
    fell." It also has an insured-items branch, but insurance was removed.
  - `docs/gameplay.md` "Death": the death screen and "Stats tab always shows Permadeath".
- Change: use one accurate wording everywhere ("Your gear is destroyed."). Drop the insured
  branch from the notice, or leave it as dead-but-harmless code.

### NPE-03 S1: new characters default to Permadeath, and the choice is under-explained. AUSTIN
- `client/src/front.rs` `Front::new` sets `new_soft: false`. On `create_screen` the toggle row
  reads "Permadeath | Softcore", with a one-line description under it. A first-time player who
  clicks straight through gets permadeath at level 1. The screen does not say that a Permadeath
  character can convert to Softcore later, once and one way, at the Fatekeeper
  (`client/src/insurance.rs`). Knowing that removes most of the anxiety.
- Alternatives: (a) default to Softcore on an account with no characters, and keep Permadeath
  as the remembered default after that. (b) Keep Permadeath as the default, and add a few words
  to the line: "Can switch to Softcore later at the Fatekeeper." (c) Show no default: the "Create
  and play" button stays disabled until a mode is clicked.
- Whatever Austin picks, the Softcore line "Half XP, rare loot 1 in 4." is cryptic. AUTO
  rewording within the minimal-text rule: "Keeps worn gear and level. Half XP, fewer rare drops."

### NPE-04 S2: first launch opens on "Sign in", not "Create account". AUTO
- `front.rs` `Front::new` sets `creating: false` even when `lotl.cfg` gave no username, which
  means a first launch. A brand-new player sees a sign-in form for an account they don't have.
- Change: `creating: user.is_empty()` (the remembered-login path already sets `focus`). An
  experienced player is not affected: their `lotl.cfg` holds a username.

### NPE-05 S2: the name rule on the create screen disagrees with the server. AUTO
- The hint in `front.rs` `login_screen` reads "Name: 3-16 letters or digits." The rule in
  `protocol/src/auth.rs` `account_message(ACC_BAD_NAME)` is "3 to 16 letters, digits, _ or -,
  starting with a letter". A name like "1abc" passes the hint and is then refused.
- Change: use one string, ideally the same constant, in both places.

### NPE-06 S2: no in-game way to find the controls or the first steps, apart from an audio line. AUSTIN (scope)
- Onboarding today is the 17 s `NewAccountIntro` voice line (`client/src/main.rs`
  `Announcer`), Space prompts, item tooltips, the "Danger N" edge note and Settings > Controls
  (`ui.rs` `FIXED_KEYS`). Nothing points a new player at the Wayfinder (missions), the hideout
  portal, the bank or the workbench, or says that R teleports home. The roadmap has had
  "Onboarding: new-account tutorial" planned since 2026-12-13 (`docs/roadmap.md` item 7).
  `docs/client.md` says "a tutorial comes later".
- Non-intrusive options that use existing systems:
  - (a) Add a "First steps" journey to the existing Missions system (`shared/src/journey.rs`):
    3-5 one-time missions such as "Speak to the Wayfinder", "Enter a realm", "Open your bank
    chest", "Make a Driftwood Rod". It gets the existing reward chest and is ignorable.
  - (b) Show minimap markers on the Wayfinder and the hideout portal for an account's first
    session only (the minimap already draws station icons).
  - (c) Do nothing beyond NPE-07.
- My recommendation is (a): no on-screen text, nothing mandatory, and it reuses missions.

### NPE-07 S2: the controls page omits keys a new player needs. AUTO
- `ui.rs` `FIXED_KEYS` lists Move, Attack, Ability, R, camera, Space, chat and F3. It leaves
  out F (gather/interact; that one is rebindable and listed above it, fine), right-click on an
  item, double-click to eat or drink food, shift-click from a bag (`docs/gameplay.md`), the
  number keys that swap ability styles, `/dps`, and the "Report a bug" button. Austin's rule is
  that controls live only on that page, so the page has to be complete.
- Change: add the missing rows, one short label each.

### NPE-08 S2: portal prompts don't say how hard the place is. AUTO (QoL, existing data)
- The dungeon prompt in `ui.rs` (`Here::Dungeon`) gives the name, seconds left and
  players/cap; Overgrown dungeons also show the tier. Neither shows a danger level, though
  dungeons carry danger 1-20 (`shared/src/dungeon.rs`). A new player can't tell a lethal
  permadeath dungeon from a starter one.
- Change: append "Danger N" in the same colour as the minimap edge. It is one token, not lore.

### NPE-09 S3: first-time gathering is hard to discover. AUTO (docs and tooltip)
- A new character starts with `item::starter`: weapon, ability, armour, and no ring, potions,
  gold or tools. The first pickaxe needs 5 Ditch Weed and 5 Iron Ore at the workbench in the
  hideout (`shared/src/workshop.rs`, `docs/gameplay.md` "Workbench"). Both drop from kills
  (`config::DROPS`), so nothing blocks progress. But the client's message is only "needs a
  pickaxe" (`client/src/gather.rs` l.52), with no hint of where to get one.
- Change: say "Make one at the workbench in your hideout" in the node tooltip. Also confirm
  that a level-1 character can reach the workbench tier the Copper Pickaxe needs.

### NPE-10 S3: "Iron Ore" is both a material and a resource. AUTO (verify first)
- `shared/src/item.rs` `MATERIAL_NAMES` = ["Ditch Weed", "Iron Ore", "Essence"], and there is
  also an Iron Ore resource (`docs/gameplay.md`: "iron ore is the old 'Iron Ore' material").
  If two stacks with the same name can co-exist in the pack, recipes will confuse players.
  Check in the client. If both exist, rename the display name of one; item ids are untouched.

### NPE-11 S3: the class picker gives no starting guidance. AUSTIN (optional)
- `ui.rs` `class_cards` shows a blurb, the weapon/ability rows and the armour. There is no
  range or difficulty cue. Options: (a) a "Range: close / medium / long" chip drawn from data
  that already exists; (b) leave it.

---------------------------------------------------------------------------------------------
## B. Production infrastructure (admin, moderation, telemetry, live ops)

How it works now: one flat admin role (`admins.txt`, `server/src/admin.rs` `NameList`). Every
`AD_*` op is re-checked in `server/src/game.rs` `Cmd::Admin` and logged to `admin.log` via
`reports::Logs`, in tab-separated lines with time, world, account, op number, target, arg, text
and result. Dev-client ops go through `Cmd::Dev` to the same log. Item instance ids are logged
in `items.log` (`item_log_text`). Economy, Market and abuse TSVs rotate
(`docs/operations.md` "Log files"). `/status` and `tools/ops-report.sh` cover health.

### OPS-01 S1: the hard-coded default admin can be taken by registering the name. AUTO (fix) / AUSTIN (policy)
- `server/src/admin.rs` `NameList::admins` writes `admins.txt` containing `DEFAULT_ADMIN =
  "<owner account>"` whenever the file is missing. Account creation is open
  (`server/src/users.rs` `Users::create`). On any fresh data folder (a new VPS, a wiped data
  folder, a Steam dedicated server, someone running the packaged `1 Start server.bat`), the
  first person to create the account "<owner account>" becomes a full admin. The live VPS is safe only
  because that account already exists.
- AUTO fix: write `admins.txt` empty (header only), and add a server flag
  `--grant-admin <account>`, run once from the shell, to name the first admin. As an
  alternative, reserve `DEFAULT_ADMIN` in `valid_name` for creation. Document it in
  `operations.md`.

### OPS-02 S1: one flat admin role, and any admin can strip every other admin, the owner included. AUSTIN
- `AD_SET_ADMIN` (`game.rs` `admin_request`) only refuses "take admin from yourself". Any admin
  can grant admin, de-admin the owner, ban by name, mint up to 1M gold per click with no
  cumulative limit (`AD_GOLD`, `GOLD_MAX`), create any item (`AD_GIVE`/`AD_ITEM`), turn on god
  mode, and change live economy knobs.
- Alternatives:
  - (a) Owner list: a new `owners.txt` that only the shell edits. Owners can't be de-admined,
    kicked or muted from the panel, and only owners can grant or remove admin. Small change.
  - (b) Three roles: Moderator (kick, mute, ban, reports, goto), GM (adds announce, summon,
    spawn, layout), Owner (gold, items, god, knobs, admin list). Each `AD_*` op maps to a
    minimum role. Needs a panel change.
  - (c) (a) plus per-admin daily caps on gold and items, enforced server-side and logged.
- My recommendation: (a) now, (b) before any public test.

### OPS-03 S2: refused privileged requests are not logged. AUTO
- `Cmd::Admin` and `Cmd::Dev` do `if !admins.has(..) { continue; }`. A tampered client
  probing admin ops leaves no trace.
- Change: write a rate-limited `DENIED op N` line to `admin.log`, at most 1 a minute per
  account.

### OPS-04 S2: the audit log is short-lived and hard to read. AUTO
- `reports.rs` `append` rotates at `LOG_MAX` = 512 KB into a single `.old.log`, so roughly 1 MB
  of history, and mode-conversion lines share the file (`game.rs` ~l.706). On a busy server the
  gold and item grants from a month ago are gone. `stamp()` has minute resolution. Ops are
  numbers (`op 7`), not names. Contrast: `items.log` keeps 3 x 8 MB.
- Change: (1) move `admin.log` to `persist::rotating` with more generations (e.g. 4 MB x 4),
  and make sure the daily backup includes it. (2) Log the op name (a `const NAMES` table in
  `protocol/src/admin.rs`) and seconds. (3) Log the target account as well as its display
  name: today a ban by name logs `target -`. (4) Log the result for `AD_ANNOUNCE`: it returns
  an empty note.

### OPS-05 S2: dev-client announcements are not in the admin log. AUTO
- `Cmd::Dev` logs only when `!note.is_empty()`. `admin_request(AD_ANNOUNCE)` returns
  `String::new()`, so an announcement sent through `DV_ADMIN` leaves no line. A `DV_KNOB` that
  `live.handle` answers with an empty note is also unlogged.
- Change: always log every op except `DV_STATE`, or make `AD_ANNOUNCE` return "Announced: ...".

### OPS-06 S2: no offline account inspection. AUTO (tooling)
- The panel's Players tab lists online players only. Gold, item, quarantine and rename ops need
  the target online (`needs_target`). To see an offline account's characters, modes, bank,
  gold, Market offers, quarantine, ban/mute state and graveyard, today you have to read raw
  `characters/<account>.tsv` over SSH.
- Change: a read-only server CLI `server --inspect <account> --data <dir>`, in the style of
  `--scan-items` and safe beside a running server, that prints a summary with item names and
  instance ids. Later, an admin-panel "Look up account" (needs a protocol bump).

### OPS-07 S2: item tracking is good on movement but records no cause, and breaks at the Market. AUTO (logging) / AUSTIN (Market identity)
- `kernel/src/copies.rs` `What::{Made, Moved, Gone, ...}` and `item_log_text` record no reason,
  so a drop, craft, Shop buy, admin give, death, scrap and Market listing look the same. Market
  listings wipe identity (rarity and enchantments, `town::listing`), so an item's history ends
  at "gone" and a new id is "made" for the buyer.
- AUTO: add a cause tag (drop / craft / shop / market / admin / death / scrap / bag-expired) to
  `ItemEvent`. This is logging only; check `ENGINE-RULES.md`, because the event is built in the
  kernel. Add `tools/item-history <id>`, which reads `items.log*` and `admin.log*`.
- AUSTIN: whether Market fills should log `listed id -> filled id`, keeping a chain for
  investigations without changing stacking. The alternatives are (a) a log-only link in
  `market-trades.tsv`, or (b) nothing.

### OPS-08 S2: player-to-player trades are not logged. AUTO
- `kernel/src/barter.rs` `barter_finish` calls only `watch_barter`, which flags above
  thresholds into `abuse.tsv`. Stackables (coins, ores, materials, keys, food) have no instance
  ids, so a gold transfer between two accounts below the watch thresholds leaves no record.
  Coins trade as items (vision-and-rules, Economy).
- Change: a rotating `trades.tsv` with time, both accounts, and each side's codes, quantities
  and instance ids. It is server-side only and never published (the repo is public).

### OPS-09 S2: no chat log, and no "report player". AUSTIN
- Chat is not persisted (`server/src/social.rs`; only the last 64 lines are kept in memory).
  Bug reports (`reports.rs`) are 200 bytes of free text. A harassment report can't be checked.
  Roadmap item 10 lists "report-player".
- Alternatives:
  - (a) A rotating `chat.log` for world, clan and whisper lines. This has a privacy cost, so
    disclose it in the terms.
  - (b) Report-player from the friends list's right-click menu or a name hover, which snapshots
    that player's last 64 lines into `reports.log`.
  - (c) (b) only, with nothing persisted otherwise.
- My recommendation: (c), which is enough for pre-alpha.

### OPS-10 S2: bans and mutes carry no reason, and bans have no duration. AUTO (reason) / AUSTIN (temporary bans)
- `bans.txt` holds names only (`NameList`). `MuteList::set` takes `reason`, but every caller
  passes `""` (`game.rs` `AD_MUTE`). For a ban, the admin's free text is used as the account
  name.
- AUTO: accept "account reason..." in the text field, record it, and show it in the Mutes tab.
- AUSTIN: temporary bans. Alternatives: (a) reuse the `MuteList` expiry format for `bans.tsv`;
  (b) bans stay permanent and mutes cover short punishments.

### OPS-11 S2: no maintenance mode or login lock. AUTO
- Live ops can only restart (`data/restart`, `data/update-soon`). There is no way to keep
  players out while someone inspects or restores saves on a running server.
- Change: a `data/maintenance` file. While it exists, the sign-in thread refuses non-admins with
  a new `ACC_*` code ("Server maintenance. Try again soon."). That is a protocol constant, so it
  needs a bump.

### OPS-12 S2: world events can't be started, stopped or scheduled by staff. AUSTIN
- `kernel/src/journeys.rs` `start_event` is called only from `events_step` (on its own
  schedule) and from tests. There is no `AD_*` or `DV_*` op for events. Alternatives: (a) a
  dev-client "Start/End event" button that reuses `start_event` and `end_event`, logged;
  (b) a schedule file read at start; (c) leave events automatic.

### OPS-13 S2: no per-account restore. AUTO (tooling)
- Recovery today means whole-server `pre-release` and daily `.tgz` backups (2 local, no
  off-site; `operations.md` "Known operational gaps"). A single player's lost or duped
  character can only be fixed by hand.
- Change: `tools/restore-account.sh <account> <backup.tgz>`. It refuses while that account is
  online, writes the journal-safe way, and logs to `admin.log`. Off-site backups stay an
  AUSTIN item: cost and provider.

### OPS-14 S2: admin credentials travel in cleartext. AUSTIN
- Game traffic is plain WebSocket. The login key is a password hash, which can be replayed
  (`protocol/src/auth.rs` `encode_login`), so anyone who sniffs an admin login has a full admin
  session. Alternatives: (a) terminate `wss://` at the nginx already on the VPS (certbot is set
  up for `updates.`); the client needs a TLS-free path, so put a local TLS shim in the launcher
  or keep plain for players. (b) Allow admin logins only from an IP allow-list
  (`admins.txt` `account ip`). (c) Accept the risk until Steam auth.

### OPS-15 S3: no password change or account recovery. AUSTIN
- `users.rs` has no change or reset path; roadmap "Safety net" lists password change.
  Under Steam this is replaced by Steam auth tickets. Decide whether to build it pre-Steam.

### OPS-16 S3: `admin.log` location is described inconsistently. AUTO (docs)
- The code writes to `cfg.data` (`Logs::start(cfg.data.clone())`), one log per world folder.
  `operations.md` says "accounts folder" and `social-and-admin.md` says `data/admin.log`.
  Fix the docs so ops know which file to read.

---------------------------------------------------------------------------------------------
## C. Distribution readiness (Steam later)

### DIST-01 S1: the protocol byte is a u8 at 146 and has been bumped about 16 times a day. AUTO (plan) / AUSTIN (timing)
- `protocol/src/lib.rs` `pub const PROTOCOL: u8 = 146`. `C_LOGIN` sends it as one byte
  (`auth.rs` `encode_login_as`), and the server compares bytes (`server/src/net.rs` ~l.573).
  It went from 36 on 2026-12-12 to 146 on 2026-12-19. At that rate 255 arrives in about a
  week. Bumping past it is a compile error, so the wire header has to change at a forced,
  unplanned moment.
- AUTO now: a plan and a test (`assert!(PROTOCOL < 240)` with a message pointing at the plan).
- AUSTIN, when: (a) widen it to u16 at the next bump. Today's clients would still be refused
  cleanly, because their first byte mismatches (the release path forces an update anyway).
  (b) Stop bumping the protocol for shared-rule changes that the build string already gates
  (every release already requires an exact build match, `auth::build_ok`). (c) Both.
- My recommendation: (c).

### DIST-02 S1: client crashes and start failures are silent. AUTO
- `client/src/main.rs` is built with `windows_subsystem = "windows"`. Start failures go to
  `eprintln!`, which a Windows player never sees: "content.pak cannot be read", "The content
  folder cannot be used", and a window open error. The process just exits. The client and the
  server have no `std::panic::set_hook` anywhere (grep), so a panic produces no file either.
  `lag.log` is truncated on every start (`main.rs` `std::fs::write(beside("lag.log"), ...)`),
  so the evidence from a crashed session is wiped when the player relaunches.
- Change: (1) add a panic hook that appends message, location, `auth::BUILD`, OS and the last
  `boot::mark`s to `crash.log`, size-capped, written beside the other logs. (2) Show start
  failures in a `MessageBoxW` through the existing win32 FFI (`draw/src/platform/win32.rs`;
  no crates). (3) Rotate `lag.log` to `lag.old.log` instead of truncating. (4) Optionally, on
  the next start, offer "Send last crash" through the existing bug-report path; it must stay
  within its 200-byte limit, so send only the first line.

### DIST-03 S1: the Windows client needs the VC++ runtime, and nothing provides it. AUTO
- The release workflow builds `lotl.exe` on `windows-latest` with the default
  `x86_64-pc-windows-msvc` target. There is no `+crt-static` (no `.cargo/config.toml`;
  `Cargo.toml` `[profile.release]`), so `LotL.exe` imports `VCRUNTIME140.dll`. On a clean
  Windows install without the redistributable, it fails to start with a system dialog. The
  launcher has the same issue.
- Change: `.cargo/config.toml` with `[target.x86_64-pc-windows-msvc] rustflags =
  ["-C","target-feature=+crt-static"]`, in both workspaces. Verify on the
  `lotl-windows-timing` runner with `dumpbin /dependents`. Under Steam, the VC redist install
  script is the alternative.

### DIST-04 S2: no toolchain pin and no `--locked` builds. AUTO
- There is no `rust-toolchain.toml` in `LotL/` or `launcher/`. The workflows use whatever Rust
  the runner image ships. `cargo build --release` runs without `--locked` (release.yml "Build
  LotL.exe", "Build LotL Launcher.exe", "Build the server"). The launcher depends on a git rev
  of `Cannabusy/dank-ui`, so the build fails if that repo goes private.
- Change: pin the toolchain (operations.md says 1.84+), add `--locked` to every release build,
  and consider `cargo vendor` for the launcher, or mirroring dank-ui.

### DIST-05 S2: no debug symbols kept, and no version visible to players. AUTO
- `Cargo.toml` `[profile.release] debug = false`. Crash addresses can't be symbolised. The
  client never displays `auth::BUILD` (grep finds no use in `crates/client`), so testers can't
  say which build they're on, and `Report` doesn't include it.
- Change: `debug = "line-tables-only"` plus `split-debuginfo = "packed"`, upload the `.pdb` as
  a private, non-public artifact or keep it on the VPS (not in the public repo), draw a tiny
  build string in a corner of the login screen, and add it to bug reports server-side (the
  server already knows its own build).

### DIST-06 S2: user files live beside the executable. AUTO (with migration)
- `main.rs` `beside()` puts `lotl.cfg`, `settings.cfg`, `login.dat`, `lag.log`,
  `startup.log` and `sound.log` next to `LotL.exe`. That works for the launcher install
  (`%LOCALAPPDATA%\LotL\game`). Under a Steam library or an installer in `Program Files`, the
  writes fail silently (`let _ = std::fs::write`), so settings never save. Uninstalling or
  verifying in Steam also loses them, and Steam Cloud needs a stable path.
- Change: write user files to `%APPDATA%\LotL\`, or `$XDG_CONFIG_HOME/lotl` on other systems;
  on first run, copy any old file found beside the exe; keep reading beside-exe as a fallback.
  The launcher's "never delete user files" list then becomes moot.

### DIST-07 S2: the exact-build check means a server deploy and a Steam rollout must happen together. AUSTIN
- `auth::build_ok` lets in only clients whose build string equals the server's. With the
  launcher this works, because the launcher updates first. On Steam, a content update reaches
  players minutes to hours after you push it. The client's message is also launcher-specific:
  `ACC_VERSION` says "open the LotL Launcher to update", and `main.rs` has "Reopen the LotL
  Launcher" after a restart.
- Alternatives:
  - (a) The server accepts a small allow-list of builds (`compatible_builds` in
    `server.args`) that share the protocol.
  - (b) Gate on protocol only, and keep the build string for telemetry.
  - (c) Keep the exact match, and always ship to Steam's beta branch before deploying the
    server.
- AUTO regardless: make the update message platform-neutral ("A new version is out. Restart
  the game to update.") or pick the text by a `--steam` flag.

### DIST-08 S2: unsigned executables. AUSTIN (cost)
- No Authenticode signing in `lotl-release.yml` (no signtool, grep). Downloads of
  `LotL-Launcher.exe` trigger SmartScreen "unknown publisher". Steam builds are less affected.
  Alternatives: (a) an OV/EV code-signing certificate, signed in CI; (b) Azure Trusted Signing;
  (c) accept it until Steam.

### DIST-09 S2: the Steam overlay won't hook a GDI-blitted window. AUSTIN
- `draw/src/platform/win32.rs` presents frames with `StretchDIBits` (software renderer). The
  Steam overlay, screenshots (F12) and Steam Input hook D3D, OpenGL or Vulkan presents.
  Alternatives: (a) a minimal D3D11 or GL present path (a texture upload plus a quad) through
  raw FFI; (b) ship without the overlay; (c) defer until Steam approval.

### DIST-10 S3: the packaged zip is a dev bundle. AUTO (docs) / AUSTIN (player package)
- `package.sh` and `package.bat` ship `server.exe`, the editor, the raw `content/` folder (not
  `content.pak`), and `1 Start server.bat` running `--free-gold`. That's fine for Austin's
  local use, but it isn't a player package. Document it as such. A Steam depot needs a
  player-only layout: `LotL.exe`, `content.pak`, the icon, and the redist if DIST-03 isn't done.
  The `lotl-release build` tool already produces that layout for the launcher, so reuse it for
  a depot.

### DIST-11 S3: no single-instance guard and no clean first-launch default. AUTO
- Two `LotL.exe` processes write the same `lag.log`, `settings.cfg` and `login.dat` (no
  `CreateMutex`, grep). A first launch also opens the Sign-in tab (NPE-04).
- Change: a named mutex. A second launch focuses the first window or exits.

---------------------------------------------------------------------------------------------
## Autonomous fixes to do first (ordered)

1. **NPE-01**: set `fell_for_good = !soft`, and give the Softcore death screen accurate text.
2. **NPE-02**: correct "gear lies where you fell" and "drops for anyone" in the client, the
   server notice and the docs.
3. **OPS-01**: stop auto-writing `<owner account>` into a fresh `admins.txt`. Add a one-time
   `--grant-admin`, or reserve the name.
4. **DIST-02**: add the panic hook and `crash.log`, a MessageBox on start failures, and rotate
   `lag.log` instead of truncating it.
5. **DIST-03**: `+crt-static` for the Windows client and launcher; verify on the timing
   runner.
6. **DIST-01 (guard)**: a test or `const` assertion on protocol headroom, plus a written plan
   for u16. Raise the timing question with Austin at once.
7. **OPS-04 + OPS-05**: a longer-lived `admin.log` with op names, seconds and the target
   account; log announcements and empty-note dev ops.
8. **OPS-03**: log refused admin and dev requests, rate-limited.
9. **OPS-08**: server-only `trades.tsv` for player-to-player trades (stackables included).
10. **NPE-04 + NPE-05**: on first launch, open "Create account"; unify the name-rule text.
11. **DIST-04**: pin the toolchain and use `--locked` in the release workflows.
12. **OPS-06**: read-only `server --inspect <account>`.

Next tier: NPE-07 (complete the Controls page), NPE-08 (Danger N on portal prompts), DIST-05
(symbols and a visible build), DIST-06 (user files in `%APPDATA%`), OPS-10 (ban and mute
reasons), OPS-11 (maintenance mode), OPS-07 (item event causes).

Decisions for Austin: NPE-03 (default mode), NPE-06 (first-steps journey), OPS-02 (roles or an
owner list), OPS-09 (chat log or report-player), OPS-12 (event controls), OPS-14 (admin over
cleartext), DIST-01 timing, DIST-07 (build compatibility under Steam), DIST-08 (signing),
DIST-09 (overlay).
