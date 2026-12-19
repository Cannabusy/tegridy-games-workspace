# Drop rate calculator

`drop-calc.html` simulates kills with the game's own loot code, so drop rates, prices and loot
tables can be checked without grinding. One file, opens straight from disk in any browser.

Pick an enemy or boss (by dungeon, realm ring or world event), the character mode, the class,
Fortunate on each worn piece, the Elixir of Fortune, the server loot boost and the pet's
Forager, and a number of kills. The grid shows every item that dropped: count, 1 in N kills,
the kill it first dropped at, its rarity spread, its bag colour, and the same item's rate over
a 200K-kill long run. **Pin this run** keeps a run to compare the next one against (for
example permadeath against softcore). **Download CSV** saves the grid. **Game knobs** holds
every loot and mode knob at the code's defaults, to try a change before making it.

Added for the economy audit (2026-12-14): all 20 realm dangers, effective danger shown, a
materials boost, realm elites (lair bosses opening dungeon portals) on or off, a seed (blank =
random) so any run can be repeated, an **Exact chances** panel (per-kill probability of each
drop category, chance of at least one, expected copies by mode), **Batch: every enemy** (exact
chances and a run for every place, as JSON), **Download JSON**, and CSV columns for the seed
and the chance of at least one.

Added for the loot architecture work (S38, S42, 2026-12-15): a **Loot configuration** switch.
**Live** is the game (`loot::LIVE`); **Candidate** is Austin's experimental configuration
(`loot::CANDIDATE`, not in the game; docs/loot-config.md section 9); **Side by side** runs the same
kills with the same seed under both and shows the candidate's totals and each item's candidate
rate beside live's, both exact panels, a candidate column in the CSV and both runs in the JSON
and the batch. The exact panel names the ring row a kill's chances come from and the danger its
gear tier goes by, which the candidate can pick differently (by encounter danger).

Added for amendment P121-A (S59, 2026-12-16): an **S59 rarity by danger** box (the
`--rarity-candidate` table mirrored in the simulator; `exact_match_realm` checks it kill for kill
against a `World` with the candidate on) and an **Economy** panel: at a chosen danger, kill rate
and luck build, each rarity per hour, mean and median waits and guide value per hour, live
against the candidate; every danger in one table with the boss rates; gathering per ore (live and
candidate rates, working time and yield, hours to 999, bars per hour at an ore-a-bar you set);
and every tier's Common-to-Divine upgrade, live iron ore against candidate bars (scalable), with
self-farmed hours and guide gained per hour of upgrading. The Legendary and Divine price
multipliers, ore rates, ore a bar and bar counts are inputs, so their relationship can be tried
before any change. Data from the game's code (`Sim::economy_json`, `progression.rs`).

Added for REV-012 (S66, 2026-12-16): a **REV-012 Abyss finale row** switch (`--abyss-finale`: the
last boss's three pieces from `progression::FINALE_OWN`/`FINALE_OTHER`), expected Legendary and
Divine lines for the last boss in the exact panel, and an **Abyss finale** table in the Economy
panel: per clear live against the row, and per hour against danger-20 ordinary farming on rarity B
over the clear alone and over a realm's whole collapse cycle (clear minutes, cycle minutes and
danger-20 kill rate are inputs; defaults are the measured 3.4 min and 50 min, 2,600 kills an hour).

Added for LOOT-011/014 (S68, 2026-12-16): a **LOOT-011 Untiered exclusives** switch
(`--ut-exclusive`): the 95 items the acquisition review recommends for a class roll a blank in the
general Untiered pool (world event bosses, the Abyss), and the exact panel's Untiered line scales by
the share kept (mean over looter classes).

Added for CRAFT-005 (S69, REV-019): a **REV-019 Untiered rows /25** switch (`--ut-rare`): the
dungeon tables' Untiered item rows roll 25 times less often and plan rows 20 times; the row roll
and the exact panel both use `EconConfig::table_scale`.

Added for PC-02/PC-04 (2026-12-17): a **PC-02 older dungeon rows and Abyss stage pieces** switch
(`--older-dungeon-loot`): the seven older dungeons' candidate rows (`"older_loot"` in world.json)
roll on rolls of their own after the dungeon's table, on the same scale as the table's rows, and an
Abyss stage boss before the throne gives one piece for the looter's class from
`progression::ABYSS_STAGE_PIECE`. The exact panel lists them as "candidate row" and "stage piece";
`exact_match_dungeons_older` holds the rows to the kernel kill for kill.

Changed for ECON-003 (S69, 2026-12-16): the Economy panel compares **old live** against
**deployed** (what `deploy/server.args` switches on): rarity B for kills and bosses (the never
deployed P121-A candidate stays in brackets in the every-danger table), deployed gathering and
bars, and in the upgrade table the essence, the Divine Catalyst (one on the Legendary to Divine
step, waited for at the tier's payer ring at the kills-an-hour input) and the inputs at guide
prices.

Changed for REV-103 (2026-12-18): the kill simulator now runs **as deployed** by default (the
"As deployed" box: every loot flag in `deploy/server.args` at build time, through
`Sim::with_args`, the same `EconConfig::from_args` the server uses): rarity B with its boss
table, boss redistribution, Formula D eggs (found and event eggs, each with its family, UX-139),
kill ore, no gold pouches from kills under dungeon coins, Untiered homes, older dungeon rows,
Untiered rows /25, Untiered exclusives and the Abyss finale. Untick it to set candidates one by
one. A **fewer ordinary drops** box adds the ECON-BASE `--fewer-drops` candidate. Before this,
every exact check failed (5/5) because eggs gained family bits the calculator did not draw;
`exact_match_realm_deployed` and `exact_match_dungeons_deployed` now hold the deployed config,
with and without `--fewer-drops`, to the kernel kill for kill (12 checks pass).

## Build or refresh it

From `LotL/`:

    python tools/drop-calc/build.py --test

(or double-click `tools/drop-calc/build.bat`). It writes `tools/drop-calc/drop-calc.html`,
which is not committed. Run it again after any change to `content/*.json` (a new dungeon, enemy
or loot row) or to the loot code. `--test` first checks the calculator against the real game.

Needs the WebAssembly target once: `rustup target add wasm32-unknown-unknown`.

## How it works

`sim/` is a small Rust crate with its own workspace (the game's workspace is untouched). It
compiles `lw-shared`, `lw-kernel` and the content pack to WebAssembly, and `build.py` embeds the
result in `template.html`.

- **Called as is:** `item::drop_for_q`, `potion_drop`, `drop_untiered`, `drop_final_boss`,
  `forge_rarity`, `def_gear`, `bag_color_of`, `config::boss_materials` and `DROPS`,
  `pet::egg_chance` and `found_rarity`, `world::loot_category`, `Tune` (knobs, boosts,
  `mode_pct`), `Content::parse`, and the configuration's own rules (`LootConfig::kill_rules`,
  `ring_bp`, `row_finish`, `loot::chance_per_10000`, `loot::pool_drops`,
  `world::dungeon_row_item`).
- **Mirrored:** `World::roll_loot` is a private method of `World`, so `Sim::one_kill` copies
  its steps with the same hashes. **Whoever changes `roll_loot` changes `one_kill` the same
  way** and runs `build.py --test`. `one_kill` uses the game's own hashes (`roll` with
  `P_GEAR`, `P_LOOT`, `P_PET_FIND` and the portal salts), so the tests compare kill for kill:
  `exact_match_realm` (rings 1 to 20), `exact_match_lair_elites` and `exact_match_dungeons`
  kill the same monsters with the same seed and tick in a real `World` and fail if a single
  item, material total or portal differs. `exact_agrees_with_runs` checks the exact panel
  against long runs. The three kill-for-kill tests run once for every configuration in
  `loot::CONFIGS` (live and candidate), with the real `World` switched to the same one
  (`World::loot`).
- Where a monster dies sets its tier and danger as in `World::open_pocket` and `World::kill`:
  a dungeon's tier and danger, the realm ring you pick, or tier 6 for world event bosses.

## What it does not model exactly

- **Several looters**: everyone who dealt 5% of the health (or earned support) rolls the whole
  table for themselves, so the rates shown are per player whatever the party.
- **The Abyss's last boss**: the killer's roll. The others in the throne room get three pieces
  and materials from `World::legendary_stage_cleared`, not shown.
- **Realm rings**: you pick the ring. Regions and points of interest decide where an enemy
  really stands; the list does not limit the ring.
- **Live server values**: the knobs start at the code's defaults; a server's `tuning.cfg` or a
  timed boost may differ. Set them under Game knobs.
- Residents (bots), gathering, missions and the battle pass are not included.
