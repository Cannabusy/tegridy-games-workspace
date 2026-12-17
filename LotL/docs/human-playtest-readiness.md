# Extended human playtesting: readiness (ED-06 priority 8)

2026-12-17. What is ready for longer human test sessions on the private server, what testers
should exercise, what data to collect afterwards, and what is still missing. Kept short; the
register (`requirements-register.md`) stays the source of truth for statuses.

## Build and configuration under test

- **Live private build: 8fccfc9** (protocol 130), release run 49960907514, dispatched by the
  reviewer 2026-12-17 02:37 UTC on Austin's 02:31 UTC card OK. It contains every reviewer-approved batch to REV-068, including the
  UX-105 window polish (06888aa..e05976f) that REV-067 had held back.
- **Active flags** (`deploy/server.args`): `--rarity-b --egg-formula-d --egg-incubator-top=Rare
  --egg-hatch-up=off --gather-candidate --upgrade-candidate --recipe-candidate --scrap-candidate
  --kill-ore-candidate --egg-guaranteed-top=Rare --divine-catalyst --abyss-finale --ut-exclusive
  --ut-rare --market-rarity --dungeon-coins`.
- **Not active:** `--ut-homes`, `--boss-redistribution`, `--forge-f1` (SB-01..03, waiting on the
  ED-01..05 rerun and review), the Druid candidates incl. Bear Daze (CLASS-001, ED-06: to private
  testing after review), revised guide values, seasonal gold, monetization.
- **Next build (on main, not live):** STAB-011 (approved REV-069) aim assist off by default. A tester's old
  `lotl.cfg` loads it off once; it can be switched back on in Settings > General.

## What testers should exercise

Each line is a row that needs a person, not a bench (the "human playtested" ladder step).

| Area | What to do | Rows |
|---|---|---|
| Full loop | New character to danger 10+: realm, dungeons, loot bags, gathering, smelting, crafting, forge upgrades, Market listing and buying by rarity | DUNG-010, DR-09, DR-02 |
| Dungeon coins | Clear dungeons at several dangers in both modes; note any coin stack | SB-06, CD-05 |
| Convergence | Full four-player run; difficulty stays as is (Austin 2026-12-17) | DR-12, ED-06 |
| Deaths | Softcore and permadeath deaths in realms and dungeons, incl. a disconnect while dying | PERSIST rows, softcore directive |
| Network | Play from far away or on Wi-Fi; dungeon entry, realm close, world switch, reconnect | NET-003 |
| UI | Every station, Market, bank, Rewards hub at the tester's own resolution; any overlap or clipped text | UI-*, UX backlog |
| Aim | Play with aim assist off (new default) and on; say which feels right | STAB-011 |

Testers report in game with **Report a bug** (one line in the world's `reports.log`, rate
limited) and their client `lag.log` for drops or stutter.

## What to collect after a session

Read-only, from the VPS world data folders (see `operations.md`, "Logs and troubleshooting"):
`reports.log`, `slow.log`, the release run's "Server health" step, and for the economy
`economy.tsv`, `currency.tsv`, `coins-by-danger.tsv`, `market-trades.tsv`. The SB-06 pull spec is
in `stream-b-combined-2026-12-16.md`. Residents and admin accounts are excluded from every
economy figure.

**Gap:** there is no way yet to pull these files without SSH. Do not add a GitHub workflow that
uploads them as run artifacts: this repository is public and the logs hold account names. The
reviewer or release thread pulls them over the existing SSH key into a private location.
If a workflow job is built for this, it must print only aggregate per-mode and per-danger numbers,
with no account names (reviewer, REV-069).

## Still missing before longer or wider tests

- **Rollback drill** (DEPLOY-004, Partial): rollback points are kept by every release, and the
  `build_ref` path exists, but it has never been tried as a drill. Do it in a quiet hour, before
  the first long session if possible (release thread).
- **24-hour soak** (NET-004, Deferred): required before public testing, not for private sessions.
- **Real-client network validation** (NET-003, Partial): the human sessions above are the first
  part of it; record tester locations and `lag.log` files.
- **Windows startup log from a player PC** (CLIENT-007, Deferred by Austin to the UI polish pass).
- Public release is not authorized (ED-06).
