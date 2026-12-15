# Measured class benchmarks (Protocol 107 section 7)

Austin's Protocol 107 directive, section 7 "Measurement": measured benchmarks for all 20
classes at early, mid and end gear, min, mid and max builds, untiered and set combinations;
damage, burst, sustained output, survivability, mana efficiency, healing, support, crowd
control, mobility and encounters; kill times, dungeon clears, boss success, death rates and
group scaling; exact loot probabilities beside seeded simulations; gold and item generation and
destruction, with measured and projected figures kept apart; no admin activity; no invented
data; theoretical benchmarks never described as measured gameplay.

**Everything on this page is measured in simulation with a fixed scripted controller (or, for
whole dungeons, the residents' own brain), not human play.** The formula-based reference
(`combat_benchmarks.csv` in the audit package: a reference character at level-20 stat caps, no
gear stats) is a different thing and stays labelled theoretical.

## How it is measured

`crates/kernel/tests/class_bench.rs`. The deterministic kernel runs the game's own code: weapon
and ability fire, damage after Defence, statuses, devices, forms, sets and their procs, enemy
phases and attacks, death, potions, loot rolls and the ledger. Seeds only; no clock, no network,
no client. Nothing in the game was changed for this: the file builds worlds and characters
through the public `World` API, as the other kernel tests do. The one thing it adds is a
training dummy row in its own in-memory copy of the content pack (a grey wolf's row with its
attacks removed, standing still, immune to nothing); the shipped pack is not touched.

- **The arena.** A fresh realm world per measurement, seeded; the realm's own monsters are put
  away for good, so only what the measurement spawns is there (a monster that comes up later,
  such as a roamer, is put away within a second).
- **Characters.** `add_character` + `grant_maturity` (level, starting potions), then the
  loadout's four items and elixirs, `recompute`, full health and mana, nothing on them. Every
  item is plain Common, made by `item::weapon` / `ability` / `armor` / `ring` or taken from a
  set row; no enchantments, prestige, class mastery, pets or food.
- **Gear stages.** Early T2, mid T5, end T10 (the top tier). Ring: health ring of tier T/2 (T1,
  T2, T5). Ability items stop at their own top tier (T8, `item::ABILITY_MAX_TIER`).
- **Builds.** min: the stage's first level (5, 12, 20) with no elixirs; mid: halfway to level 20
  (12, 16, 20) with half of each elixir cap; max: level 20 with every elixir the class can drink
  (`class::elixir_cap`).
- **Kits at end gear (mid build).** Tiered (above); class set (the four-piece set every piece of
  which the class can wear: Untiered set pieces with their bonuses and procs); untiered (the
  first Untiered weapon, ability and armour of the class's own families, tiered ring).
- **Matrix.** Every class at every stage and every build with tiered gear (9), plus the set and
  untiered kits at end gear: 11 loadouts a class, 220 in all (`LOTL_BENCH_FULL=0` drops the
  min and max builds at early and mid gear).

### The scripted controller (fixed policy, not optimal play)

Every tick, for each character it runs:

1. Target: the nearest live monster within 20 tiles that can be hurt now (one that is
   untouchable, such as a boss behind its guards, only if nothing else is there).
2. Aim at it and hold fire.
3. Hold 70% of the weapon's reach (between 1.5 and 6 tiles): close in when farther, back off when
   nearer, and in fights that can kill it circle the target, changing direction every 3 s. In
   dummy runs it stands still. In a form whose attack fires another shot (a Druid's wolf, bear
   or hawk, or Hexed) that shot's reach replaces the weapon's, and the controller closes to it
   even in the stand-still runs, since claws cannot hit from a wand's distance.
4. Cast the ability when it is off cooldown, there is mana for it, and it is useful: it deals
   damage or puts a status on what it hits (in range of the target); it heals and someone in its
   radius (itself included) is below 80% health; it gives a buff, ward or form not already on;
   it places a device. Hold-and-release abilities are held to full charge then released;
   channelled ones are held while there is mana. A movement-only step or dash is used to back
   off when an enemy is within half the holding range (and in the mobility run, along the
   path). In dummy runs Stasis casts are skipped (they shut the target away from damage), and a
   step's mark is never returned to.
5. In fights that allow potions: drink a health potion below 35% health (the 5 starting ones).

### What each measurement is

| Measurement | Set-up | Rows (`metric`) |
|---|---|---|
| Single target | One dummy at the stage's danger (2, 6, 14), 2.5 tiles away, 30 s after a 70-tick settle, standing still | `sustained_dps`, `burst_first_3s`, `burst_best_3s`, `volleys_fired`, `ability_casts`, `mana_spent`, `mana_per_1000_damage`, `enemy_cc_applications_per_min`, `enemy_cc_uptime_pct`, `enemy_debuff_applications_per_min` (status names and counts in `notes`) |
| Weapon only | The same with the ability key never pressed | `sustained_dps_weapon_only` |
| Group / area | Five dummies 0.6 tiles apart, 2.5-3.5 tiles away, 30 s | `aoe_dps_5_targets`, `aoe_scaling_vs_single` |
| Healing and support | The character and a Knight ally (same stage, 1 tile away) held at half health every tick for 20 s, with a dummy in range; minus the same run standing idle (regeneration alone) | `healing_self_per_s`, `healing_ally_per_s`, `support_points_20s` (the kernel's own support credit), `ally_buff_applications_per_min`, `ally_buff_uptime_pct` |
| Mobility | 10 s circling a dummy at holding range, dashing when it can | `move_tiles_per_s`, `dash_tiles_per_cast` |
| Survivability | A grey wolf, a renegade caster and an orc skullcrusher at the stage's danger, 6 tiles off, kept at full health; the controller without potions, until death or 120 s | `time_to_death_s`, `survived_120s`, `damage_taken_per_s` |
| Kill times | Each of those three alone at dangers 1, 5, 10, 15, 20, 7 tiles off; the controller with potions; 60 s limit | `kill_<enemy>_d<danger>_outcome`, `kill_<enemy>_d<danger>_s` (from the start, approach included) |
| Bosses | Seven shipped bosses at their dungeon's tier and danger, 7 tiles off in the open, by stage (early: Old Grizzly; mid: Renegade Commander, Patient Zero; end: The First Beast, The Last Astronomer, The Fallen King, The Architect); alone, potions, 300 s limit; 5 seeded attempts (worlds 1000-1004) | per attempt: `<boss>_cleared`, `_time_s`, `_deaths`, `_boss_health_left_pct`, `_damage_taken`; per cell: `_success_rate`, `_mean_clear_s`, `_deaths_total`, `_death_rate`, `_mean_boss_health_left_pct` |
| Group scaling | Parties of 1 (Knight), 3 (+ Priest, Archer) and 5 (+ Mage, Warrior) against the mid and end bosses, mid build, 5 seeded attempts. Out in the open a boss's health does not grow with the party (`PARTY_HP_PCT` is a dungeon rule) | `group_scaling.csv` |
| Dungeon clears | Parties of four of one class, mid build, played by the **resident brain** (the bots' own policy) through nine whole dungeons (two early, three mid, four end), boss health grown for the party as in play, 900 s limit, 3 worlds each | `dungeon_clears.csv`, `dungeon_clear_summary.csv` |
| Loot | 100,000 kills of two ordinary enemies and 50,000 of two bosses at realm rings 1, 10 and 20, each through the real `World::hurt_monster` and `World::roll_loot` by a plain permadeath looter; beside the exact per-1000 chance from the loot code's own functions (`loot::chance_per_1000`, `loot::ring`, `loot::MATERIALS`, the odds constants, the mode multipliers), with the standard error and a z score | `loot_measured_vs_exact.csv`, and kills until the first drop beside 1 / chance |
| Loot, live against candidate (S42, 2026-12-15) | Both loot configurations (`loot::LIVE`, `loot::CANDIDATE`) x both character modes x two loot builds (plain; Fortunate IV x4 and an Elixir of Fortune), the same seed for each place under all eight: `grey-wolf` at realm dangers 1-20, `old-grizzly` at 1, 5, 10, 15, 20, every enemy of every non-legendary dungeon; 50,000 kills a cell (bosses 25,000); exact per-kill figures beside; kill and clear times for per-hour projections. See [loot-candidate-comparison.md](loot-candidate-comparison.md) | `loot_live_vs_candidate.csv`, `_per_run.csv`, `_rates.csv`, `_hourly.csv` |
| Economy | 100 residents (bots), no players, no admin activity, matured, 5 minutes to settle then one simulated hour, 2 seeds; the World ledger before and after | `economy_residents.csv` |

Every CSV row carries the class, gear stage, tier, build, level, elixirs, kit, the four items, the
seed, the value with its units, and `measurement`, which says how it was measured, for example
`measured (kernel simulation, scripted controller, seed 107)`. Summary rows name their seed
range. Loot rows carry the exact figure and its source in their own columns; economy rows say
`residents (bots) only, no players and no admin activity`.

## How to run it

From `LotL/` (each writes to `LOTL_BENCH_OUT`, default `target/class-bench`):

```
cargo test --release -p lw-kernel --test class_bench                       # the fast tests
cargo test --release -p lw-kernel --test class_bench class_combat -- --ignored --nocapture
cargo test --release -p lw-kernel --test class_bench class_bosses -- --ignored --nocapture
cargo test --release -p lw-kernel --test class_bench group_scaling -- --ignored --nocapture
cargo test --release -p lw-kernel --test class_bench dungeon_clears -- --ignored --nocapture
cargo test --release -p lw-kernel --test class_bench loot_measured_vs_exact -- --ignored --nocapture
cargo test --release -p lw-kernel --test class_bench economy_residents -- --ignored --nocapture
cargo test --release -p lw-kernel --test class_bench loot_live_vs_candidate -- --ignored --nocapture
```

`LOTL_BENCH_CLASSES=1,12` limits a run to those class ids. `LOTL_BENCH_THREADS=2` runs on two threads (the default is every core). Then
`python tools/audit-export/build_package.py --bench target/class-bench` puts the CSVs, the notes
and this page in the audit package as `class_benchmarks/`.

## Limits

- **Scripted, not human.** A fixed policy: no dodging beyond circling, no choosing targets by
  threat, no timing abilities to an enemy's phases. A class whose strength is in decisions the
  policy does not make (a step to safety, a well-placed device, Stasis on the right enemy) reads
  weaker here than in good hands, and one that does well standing and shooting reads stronger.
- **No network.** Kernel only: no latency, no client prediction, no packet loss.
- *(Superseded 2026-12-15 by S53, see "Corrected method (S53)" below; kept as written.)*
  **The survival pack is leashed out of the fight much of the time** (found 2026-12-15,
  [unique-utility.md](unique-utility.md) section 4.2 and finding 10). The pack keeps the spot it
  was spawned at as its home, and the controller backs away without limit, drifting about 25
  tiles: the leash (`LEASH` 16 plus sight 9). The pack then walks home, so it fights only about
  a third of the 120 s. The survival rows (`damage_taken_per_s`, `time_to_death_s`,
  `survived_120s`) therefore measure partly how fast a class walks out of the leash; anything
  that holds enemies back looks worse than it is. In `unique_utility.rs`'s copy of the run (danger
  14), a Wizard with the T10 kit held in the fight loses 30.1 health a second against 9.9 leashed. `class_bench.rs` is unchanged.
- **One seed for the dummy, survival and kill-time rows** (seed 107); bosses, groups and dungeons
  use several. Another seed gives other damage and level rolls, so those rows would move a little;
  a rerun with the same seed gives the same rows exactly (`a_measurement_repeats_exactly`).
- **Plain gear.** No enchantments, rarity, prestige, mastery, pets or food. Real characters with
  rolled gear will differ.
- **Bosses in the open.** Fought outside their dungeons: no arena walls, no party health growth.
  The dungeon runs have both, played by the resident brain.
- **Loot** is per looter per kill, permadeath, no Fortunate, Elixir of Fortune or pet. Bosses'
  material stacks and the tier spread inside a gear roll are measured only (no exact figure is
  given for them here; the audit package's `realm_dangers.json` has the exact tier spread).
- **Economy** is residents only. Gear has no per-copy ledger, so only the net change of the gear
  residents hold is reported, not gross creation and destruction of gear; stackable goods and gold
  are ledgered and reported per simulated hour. No projection to players or to a live server is
  made here.
- **Acquisition time** is given in kills (kills until a first drop on one seeded sequence, beside
  the exact mean wait). Hours would need a kill rate for a real player: a projection, not given.

`notes.md`, written beside the CSVs, lists the same limits.

## Corrected method (S53, 2026-12-15)

The survival and kill-time rows were measured again with a corrected method
(`class_survival_kills_s53`; full write-up, old against new per class, and what was a
controller limit: [benchmark-method-and-encounters.md](benchmark-method-and-encounters.md)).
Harness only; the game is unchanged. The old method is kept word for word and its survival
rows rerun identically (220 of 220).

- **Leash bound**: the controller stays within 15 tiles of where it started, so it is never
  more than 24 tiles from a pack home (inside `LEASH` 16 + sight 9). Pack engagement rose from
  72% to 93% on average; casters from 33-38% to 93-100%.
- **Engaged time** reported: `engaged_s`, `pack_engaged_pct`, `target_losses`,
  `damage_taken_per_engaged_s`.
- **Target**: hurtable, then attacking this character, then nearest (was: nearest).
- **Stasis and Banish** never on the enemy being killed: at another enemy in reach, or alone
  below half health (was: whenever ready).
- **Dodging variant**: the same with combat-investigation's human-like dodge
  (`bench_dodge/`, 266 ms).

New metric names end in `_s53_bound`, `_s53` or `_s53_dodge`; the earlier names keep their
earlier meaning. The "Limits" bullet on the leash above is superseded: the old survival
ranking (casters surviving 120 s) was mostly the leash. Kill times hardly moved.

## Results (first full run)

Run on 2026-12-15 on the commit that added this page, written to a folder outside the
repository (the CSVs are not committed; rerun the commands above to get them back, row for
row). Run times on a 4-core machine, part of it shared with another load test, under `nice`:
loot 900,000 kills in about 12 s; dungeon clears 540 runs in 41 s; group scaling 14 s;
bosses 2,900 fights in 445 s; class combat 220 loadouts in 767 s; economy 2 worlds x 65
simulated minutes in 109 s.

### Damage, support, mobility and survival (seed 107)

DPS columns are the mid build with tiered gear unless the column says otherwise; "Survives
pack" is seconds alive against the three-enemy pack without potions (120 = the limit).

Measured: kernel simulation, scripted controller, seed 107. 220 loadouts.

| Class | DPS T2 | DPS T5 | DPS T10 | T10 max build | Class set | Untiered | Weapon only T10 | 5 targets T10 | Best 3 s T10 | Mana / 1k dmg | Ally healing / s | CC / min | Move tiles / s | Survives pack (s) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Rogue | 452 | 859 | 1722 | 2230 | 2093 | 1820 | 1722 | 1722 | 5663 | 4.6 | 0.0 | 0.0 | 8.99 | 120.0 |
| Wizard | 905 | 3287 | 4830 | 6049 | 5557 | 3472 | 1361 | 4830 | 16020 | 4.3 | 0.0 | 0.0 | 7.49 | 120.0 |
| Priest | 336 | 621 | 1204 | 1544 | 1048 | 1088 | 1204 | 1204 | 3943 | 9.6 | 86.8 | 0.0 | 8.14 | 120.0 |
| Warrior | 605 | 1137 | 2042 | 2722 | 2240 | 2044 | 1634 | 2042 | 6972 | 4.5 | 0.0 | 0.0 | 11.07 | 59.1 |
| Assassin | 781 | 2162 | 3088 | 4069 | 3275 | 3086 | 2037 | 3145 | 11832 | 4.5 | 0.0 | 0.0 | 8.79 | 33.3 |
| Necromancer | 718 | 2199 | 3618 | 4312 | 3216 | 2034 | 1374 | 3618 | 13528 | 5.5 | 37.3 | 0.0 | 7.35 | 120.0 |
| Mage | 399 | 699 | 1335 | 1716 | 1333 | 0 | 1335 | 1335 | 4536 | 0.0 | 0.0 | 0.0 | 8.14 | 120.0 |
| Witch | 520 | 1014 | 2037 | 2652 | 1919 | 2122 | 2037 | 2037 | 6693 | 6.9 | 0.0 | 0.0 | 10.86 | 79.1 |
| Sorcerer | 535 | 1003 | 1958 | 2507 | 2073 | 1839 | 1250 | 3152 | 6371 | 10.7 | 0.0 | 0.0 | 8.22 | 120.0 |
| Ninja | 688 | 1330 | 2536 | 3325 | 2515 | 2436 | 2135 | 17330 | 9304 | 3.9 | 0.0 | 0.0 | 11.33 | 60.4 |
| Bard | 236 | 389 | 790 | 1016 | 906 | 936 | 790 | 4727 | 2530 | 8.9 | 0.0 | 0.0 | 8.04 | 19.0 |
| Summoner | 462 | 833 | 1554 | 1974 | 1997 | 1486 | 1254 | 1554 | 5193 | 12.7 | 0.0 | 0.0 | 8.22 | 120.0 |
| Samurai | 831 | 1986 | 2589 | 3301 | 2803 | 2595 | 1573 | 14739 | 10100 | 4.6 | 0.0 | 0.0 | 10.65 | 26.8 |
| Druid | 392 | 743 | 1524 | 1977 | 1295 | 1523 | 1374 | 1524 | 4903 | 3.1 | 0.0 | 0.0 | 11.52 | 15.4 |
| Soldier | 788 | 3252 | 3512 | 4656 | 4030 | 3348 | 1282 | 3509 | 14840 | 4.0 | 0.0 | 0.0 | 7.42 | 120.0 |
| Sheriff | 672 | 1180 | 2270 | 3089 | 3083 | 2236 | 1317 | 2595 | 9294 | 6.1 | 0.0 | 0.0 | 8.71 | 21.4 |
| Archer | 433 | 757 | 1490 | 1875 | 1699 | 1079 | 1134 | 7798 | 5531 | 8.1 | 0.0 | 24.0 | 8.39 | 18.4 |
| Knight | 564 | 1034 | 1776 | 2289 | 1748 | 1714 | 1299 | 2094 | 6918 | 6.2 | 0.0 | 4.0 | 7.45 | 45.2 |
| Paladin | 465 | 840 | 1546 | 2069 | 1658 | 1575 | 1220 | 1555 | 5245 | 6.0 | 60.0 | 0.0 | 7.89 | 120.0 |
| Death Knight | 800 | 1434 | 2574 | 3804 | 2646 | 1033 | 1912 | 7021 | 9610 | 4.5 | 16.4 | 0.0 | 7.49 | 39.5 |

### Bosses alone

Measured: kernel simulation, scripted controller, 5 seeded attempts per cell (seeds 1000-1004), alone, 300 s limit, potions allowed. Success rate (deaths in the attempts).

| Class | old-grizzly T2 mid | renegade-commander T5 mid | patient-zero T5 mid | the-first-beast T10 mid | the-first-beast T10 max | the-last-astronomer T10 mid | the-last-astronomer T10 max | the-fallen-king T10 mid | the-fallen-king T10 max | the-architect T10 mid | the-architect T10 max |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Rogue | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 0% (5) | 0% (5) | 100% (0) | 80% (1) | 0% (5) | 0% (5) |
| Wizard | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 0% (5) | 0% (5) |
| Priest | 100% (0) | 100% (0) | 100% (0) | 80% (0) | 100% (0) | 20% (4) | 60% (2) | 100% (0) | 100% (0) | 0% (5) | 0% (5) |
| Warrior | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 0% (5) | 0% (5) | 100% (0) | 100% (0) | 0% (5) | 0% (5) |
| Assassin | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 0% (5) | 40% (3) | 20% (4) | 40% (3) | 0% (5) | 0% (5) |
| Necromancer | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 0% (5) | 0% (5) |
| Mage | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 0% (5) | 0% (5) | 100% (0) | 100% (0) | 0% (5) | 0% (5) |
| Witch | 100% (0) | 100% (0) | 100% (0) | 80% (1) | 100% (0) | 0% (5) | 0% (5) | 100% (0) | 100% (0) | 0% (5) | 0% (5) |
| Sorcerer | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 0% (5) | 0% (5) | 100% (0) | 100% (0) | 0% (5) | 0% (5) |
| Ninja | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 0% (5) | 0% (5) | 80% (1) | 100% (0) | 0% (5) | 0% (5) |
| Bard | 100% (0) | 100% (0) | 100% (0) | 40% (2) | 100% (0) | 0% (5) | 0% (5) | 100% (0) | 100% (0) | 0% (5) | 0% (5) |
| Summoner | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 0% (5) | 0% (5) | 100% (0) | 100% (0) | 0% (5) | 0% (5) |
| Samurai | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 0% (5) | 0% (5) | 100% (0) | 100% (0) | 0% (5) | 0% (5) |
| Druid | 100% (0) | 40% (4) | 60% (2) | 40% (3) | 60% (2) | 0% (5) | 0% (5) | 0% (5) | 20% (4) | 0% (5) | 0% (5) |
| Soldier | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 0% (5) | 0% (5) |
| Sheriff | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 0% (5) | 20% (4) | 80% (1) | 100% (0) | 0% (5) | 0% (5) |
| Archer | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 0% (5) | 0% (5) | 80% (1) | 100% (0) | 0% (5) | 0% (5) |
| Knight | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 20% (4) | 100% (0) | 100% (0) | 100% (0) | 0% (5) | 0% (5) |
| Paladin | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 0% (5) | 40% (3) | 100% (0) | 100% (0) | 0% (5) | 0% (5) |
| Death Knight | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 0% (5) | 60% (2) | 100% (0) | 100% (0) | 0% (5) | 0% (5) |

### Group scaling (Knight; + Priest, Archer; + Mage, Warrior; mid build, 5 seeds)

| Boss | Party | Cleared | Mean time (s) | Deaths in 5 attempts | Damage taken per attempt |
|---|---|---|---|---|---|
| renegade-commander | 1 | 100% | 9.9 | 0 | 83 |
| renegade-commander | 3 | 100% | 4.1 | 0 | 64 |
| renegade-commander | 5 | 100% | 2.5 | 0 | 21 |
| patient-zero | 1 | 100% | 12.6 | 0 | 128 |
| patient-zero | 3 | 100% | 3.3 | 0 | 0 |
| patient-zero | 5 | 100% | 1.8 | 0 | 0 |
| the-first-beast | 1 | 100% | 24.9 | 0 | 880 |
| the-first-beast | 3 | 100% | 8.7 | 0 | 350 |
| the-first-beast | 5 | 100% | 4.5 | 0 | 238 |
| the-last-astronomer | 1 | 20% | 30.6 | 4 | 1926 |
| the-last-astronomer | 3 | 100% | 12.7 | 0 | 2484 |
| the-last-astronomer | 5 | 100% | 7.4 | 0 | 1618 |
| the-fallen-king | 1 | 100% | 32.6 | 0 | 1219 |
| the-fallen-king | 3 | 100% | 12.6 | 0 | 1381 |
| the-fallen-king | 5 | 100% | 4.4 | 0 | 13 |
| the-architect | 1 | 0% | 51.6 | 5 | 3679 |
| the-architect | 3 | 0% | 31.3 | 15 | 8475 |
| the-architect | 5 | 0% | 20.7 | 25 | 11812 |

### Dungeon clears

Measured: kernel simulation, resident brain controller (the bots' own policy, not the scripted controller), parties of four of one class, mid build, 3 worlds per cell. Share cleared (deaths over the runs).

| Class | wolf-den T2 | goblin-warren T2 | renegade-keep T5 | quarantine-sector T5 | demon-pit T5 | primordial-grove T10 | dead-observatory T10 | crownless-keep T10 | convergence T10 |
|---|---|---|---|---|---|---|---|---|---|
| Rogue | 100% (0) | 100% (0) | 67% (0) | 100% (0) | 100% (2) | 100% (6) | 67% (5) | 100% (5) | 0% (11) |
| Wizard | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (1) | 100% (1) | 100% (1) | 100% (1) | 0% (12) |
| Priest | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (3) | 33% (10) | 100% (4) | 67% (8) | 0% (12) |
| Warrior | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 33% (10) | 67% (7) | 67% (11) | 0% (12) |
| Assassin | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (1) | 100% (6) | 100% (2) | 100% (2) | 0% (11) |
| Necromancer | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (1) | 100% (3) | 100% (1) | 100% (0) | 0% (11) |
| Mage | 100% (0) | 100% (0) | 100% (0) | 100% (1) | 67% (10) | 0% (12) | 67% (9) | 33% (8) | 0% (12) |
| Witch | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (2) | 100% (0) | 67% (3) | 100% (4) | 0% (9) |
| Sorcerer | 100% (0) | 67% (0) | 100% (0) | 100% (0) | 100% (1) | 67% (9) | 67% (6) | 100% (10) | 0% (12) |
| Ninja | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (2) | 100% (4) | 100% (6) | 100% (5) | 0% (12) |
| Bard | 100% (0) | 100% (1) | 100% (0) | 100% (2) | 33% (9) | 0% (12) | 0% (11) | 0% (11) | 0% (12) |
| Summoner | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 33% (10) | 33% (17) | 33% (13) | 100% (10) | 0% (12) |
| Samurai | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (1) | 100% (0) | 100% (4) | 100% (1) | 0% (12) |
| Druid | 100% (0) | 100% (3) | 67% (1) | 100% (2) | 0% (12) | 0% (12) | 0% (11) | 0% (12) | 0% (12) |
| Soldier | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (2) | 33% (12) | 67% (9) | 100% (10) | 0% (12) |
| Sheriff | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (2) | 100% (7) | 67% (13) | 100% (1) | 0% (11) |
| Archer | 100% (0) | 100% (2) | 100% (0) | 100% (1) | 100% (1) | 100% (6) | 100% (6) | 67% (11) | 0% (12) |
| Knight | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (0) | 100% (2) | 100% (0) | 67% (4) | 0% (12) |
| Paladin | 100% (0) | 100% (0) | 67% (0) | 100% (0) | 100% (1) | 100% (1) | 100% (2) | 100% (2) | 0% (12) |
| Death Knight | 100% (0) | 100% (1) | 100% (0) | 100% (0) | 100% (0) | 100% (3) | 33% (11) | 100% (8) | 0% (12) |

### Loot: measured against exact

900,000 kills in all. 72 measured figures have an exact one to compare with: the largest
|z| is 2.14, and 2 of 72 are beyond 2 (about 3 expected by chance). The main rows:

| Enemy | Ring | What | Measured per 1,000 kills | Exact per 1,000 kills | z |
|---|---|---|---|---|---|
| grey-wolf | 1 | gear pieces | 49.7 | 50.0 | -0.49 |
| grey-wolf | 1 | potions | 89.7 | 90.0 | -0.33 |
| grey-wolf | 1 | stat elixir | 0.0 | 0.0 | +0.00 |
| grey-wolf | 10 | gear pieces | 110.5 | 110.0 | +0.46 |
| grey-wolf | 10 | potions | 58.9 | 60.0 | -1.42 |
| grey-wolf | 10 | stat elixir | 2.5 | 2.5 | +0.00 |
| grey-wolf | 20 | gear pieces | 110.5 | 110.0 | +0.45 |
| grey-wolf | 20 | potions | 59.7 | 60.0 | -0.36 |
| grey-wolf | 20 | stat elixir | 2.4 | 2.5 | -0.45 |
| orc-skullcrusher | 1 | gear pieces | 50.6 | 50.0 | +0.94 |
| orc-skullcrusher | 1 | potions | 89.9 | 90.0 | -0.09 |
| orc-skullcrusher | 1 | stat elixir | 0.0 | 0.0 | +0.00 |
| orc-skullcrusher | 10 | gear pieces | 108.7 | 110.0 | -1.37 |
| orc-skullcrusher | 10 | potions | 59.6 | 60.0 | -0.47 |
| orc-skullcrusher | 10 | stat elixir | 2.5 | 2.5 | +0.06 |
| orc-skullcrusher | 20 | gear pieces | 110.0 | 110.0 | +0.04 |
| orc-skullcrusher | 20 | potions | 61.6 | 60.0 | +2.12 |
| orc-skullcrusher | 20 | stat elixir | 2.6 | 2.5 | +0.92 |
| old-grizzly | 1 | gear pieces | 1499.8 | 1500.0 | -0.09 |
| old-grizzly | 1 | Elixir of Fortune | 41.1 | 40.0 | +1.28 |
| old-grizzly | 1 | potions | 958.9 | 960.0 | -1.28 |
| old-grizzly | 1 | stat elixir | 0.0 | 0.0 | +0.00 |
| old-grizzly | 10 | gear pieces | 1497.6 | 1500.0 | -1.08 |
| old-grizzly | 10 | Elixir of Fortune | 39.8 | 40.0 | -0.23 |
| old-grizzly | 10 | potions | 960.2 | 960.0 | +0.23 |
| old-grizzly | 10 | stat elixir | 25.3 | 25.0 | +0.43 |
| old-grizzly | 20 | gear pieces | 1499.4 | 1500.0 | -0.25 |
| old-grizzly | 20 | Elixir of Fortune | 39.3 | 40.0 | -0.83 |
| old-grizzly | 20 | potions | 960.7 | 960.0 | +0.83 |
| old-grizzly | 20 | stat elixir | 26.5 | 25.0 | +2.14 |
| patient-zero | 1 | gear pieces | 1499.3 | 1500.0 | -0.33 |
| patient-zero | 1 | Elixir of Fortune | 38.8 | 40.0 | -1.39 |
| patient-zero | 1 | potions | 961.2 | 960.0 | +1.39 |
| patient-zero | 1 | stat elixir | 0.0 | 0.0 | +0.00 |
| patient-zero | 10 | gear pieces | 1498.4 | 1500.0 | -0.72 |
| patient-zero | 10 | Elixir of Fortune | 39.6 | 40.0 | -0.41 |
| patient-zero | 10 | potions | 960.4 | 960.0 | +0.41 |
| patient-zero | 10 | stat elixir | 25.0 | 25.0 | +0.00 |
| patient-zero | 20 | gear pieces | 1498.8 | 1500.0 | -0.56 |
| patient-zero | 20 | Elixir of Fortune | 40.6 | 40.0 | +0.72 |
| patient-zero | 20 | potions | 959.4 | 960.0 | -0.72 |
| patient-zero | 20 | stat elixir | 23.8 | 25.0 | -1.76 |

### Economy: residents only, per simulated hour

100 residents, matured, 5 minutes to settle, then 60 simulated minutes; no players, no admin
activity. This is a measurement of the bots' own economy, not a projection for players.

| Metric | Seed 107 | Seed 108 | Units |
|---|---|---|---|
| gold_minted_per_hour | 0 | 0 | gold per simulated hour |
| gold_burned_per_hour | 5,750,000 | 5,750,000 | gold per simulated hour |
| money_supply_change | -5,750,000 | -5,750,000 | gold |
| herb_minted_per_hour | 6,035 | 5,997 | units per simulated hour |
| herb_burned_per_hour | 3,873 | 4,260 | units per simulated hour |
| ore_minted_per_hour | 15,679 | 16,370 | units per simulated hour |
| ore_burned_per_hour | 5,748 | 8,076 | units per simulated hour |
| essence_minted_per_hour | 7,853 | 9,448 | units per simulated hour |
| essence_burned_per_hour | 2,793 | 4,403 | units per simulated hour |
| potion_minted_per_hour | 5,421 | 5,319 | units per simulated hour |
| potion_burned_per_hour | 2,655 | 3,102 | units per simulated hour |
| resident_gear_held_start | 677 | 667 | pieces |
| resident_gear_held_end | 2,366 | 2,367 | pieces |
| resident_deaths_per_hour | 239 | 311 | deaths per simulated hour |

Residents minted no gold in the hour: their only gold income is the daily gold, paid once per
day of uptime, so none falls inside one hour. The gold burned is the smith's weapon-upgrade fee
(`config::upgrade_cost`); in a 10-minute look at seed 107 every burn was one resident paying the
250,000-gold first upgrade. Gear held by residents rose by about 1,700 pieces an hour
(net; gear has no per-copy ledger).

### Things the run showed that need a look

Investigated in [combat-investigation.md](combat-investigation.md) (S40): the Architect
failures below are this controller not dodging (a dodging controller clears it 86-99 of 100
alone); the Ninja and Samurai area figures are inflated by a piercing re-hit bug; the Wizard's
30 s figure is a full mana bar (300 s sustained: 2,921).

- **The Architect was never beaten** by any class alone (0 of 200 attempts), by any party of 1,
  3 or 5 (0 of 15), or in Convergence by any party of four (0 of 60, resident brain). Alone at
  max build, characters die after 26 s on average (5-71 s) with the boss at 59-88% health.
  Under these controllers it is out of reach.
- **The Last Astronomer alone**: only Wizard, Necromancer and Soldier clear it every time at
  mid build; 11 of the 20 classes clear it in none of the 10 attempts (mid and max build). With
  three players it is cleared every time.
- **Druid** is the weakest class against bosses alone and the shortest-lived against the pack
  (15 s); in the dungeon runs (resident brain) its parties clear none of the four end dungeons
  or demon-pit. Its ability puts it in wolf form, so the scripted controller fights at claw
  range (see the controller note above). The first run, before that rule, had Druids standing
  at wand range in wolf form doing next to no damage; bosses and combat were rerun.
- **Bard** has the lowest single-target damage (790 DPS at T10, mid build) and fails every end
  dungeon; its five-target damage is six times its single-target damage.
- **Staff of the Shattered Veil** (the Staff family's untiered weapon: Wizard, Necromancer and
  Mage) does no damage to one dummy at 2.5 tiles while the character stands still: its three
  wave-path bolts pass around a lone target at that distance. It hits five dummies (1,243 DPS
  for the Mage) and kills every enemy in the moving kill-time fights. Fixed in S37
  (2026-12-15): the bolts weave a third of a period apart and are wider, so one always crosses
  the aim line (see gameplay.md). Not rerun in this benchmark; `equipment_fixes.rs` measures it.
- **Mage and Stasis**: the Mage's Banish puts the target in Stasis, which shuts it away from
  damage, so the dummy runs never cast it (mana per 1,000 damage 0).
- **Area damage above five times single-target** (Ninja 6.8, Bard 6.0, Samurai 5.7, Archer
  5.2): spread volleys that mostly miss one target hit a cluster of five.
- Healing on the ally is non-zero for Priest, Paladin, Necromancer and Death Knight only, and
  crowd control on the dummy for Archer and Knight only.
