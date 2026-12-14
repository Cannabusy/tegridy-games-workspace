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

- **Called as is:** `item::drop_for`, `potion_drop`, `drop_untiered`, `drop_final_boss`,
  `forge_rarity`, `def_gear`, `bag_color_of`, `config::boss_materials` and `DROPS`,
  `pet::egg_chance` and `found_rarity`, `world::loot_category`, `Tune` (knobs, boosts,
  `mode_pct`) and `Content::parse`.
- **Mirrored:** `World::roll_loot` is a private method of `World`, so `Sim::one_kill` copies
  its steps with the same hashes. **Whoever changes `roll_loot` changes `one_kill` the same
  way** and runs `build.py --test`: `matches_the_real_world` kills the same monsters in a real
  `World` and fails if gear, potion or egg rates, mean tier or rarity drift apart.
- Where a monster dies sets its tier and danger as in `World::open_pocket` and `World::kill`:
  a dungeon's tier and danger, the realm ring you pick, or tier 6 for world event bosses.

## What it does not model exactly

- **Several looters**: everyone who dealt 5% of the health (or earned support) rolls the whole
  table for themselves, so the rates shown are per player whatever the party.
- **The Abyss's last boss**: the killer's roll. The others in the throne room get three pieces
  and materials from `World::legendary_stage_cleared`, not shown.
- **Eggs from kills and dungeon portals** use the calculator's own random draws, at the game's
  odds (the game rolls them on other hashes).
- **Realm rings**: you pick the ring. Regions and points of interest decide where an enemy
  really stands; the list does not limit the ring.
- **Live server values**: the knobs start at the code's defaults; a server's `tuning.cfg` or a
  timed boost may differ. Set them under Game knobs.
- Residents (bots), gathering, missions and the battle pass are not included.
