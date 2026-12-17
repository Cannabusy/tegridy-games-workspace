# Benchmark method corrections, Convergence and Demon Pit (S53, 2026-12-15)

Austin's directive of 2026-12-15 19:33 UTC, item 2 "Benchmark methodology": correct enemy
leashing, dodging, ability usage, target selection and survival measurement; tell controller
limitations from class weaknesses; investigate Convergence's ordinary encounters and Demon
Pit's difficulty; **do not nerf encounters or rebalance classes from scripted results.**

**Measurement harness only. Nothing in the game changed:** no content row, kernel rule, price,
drop rate or item was touched. Every figure here is measured in the deterministic kernel with
scripted controllers or the resident brain, not human play. Options for Austin at the end are
proposals only; none is built.

Outputs: `/home/claude/bench-s53/` (machine-local, a copy of the fdbfb36 benchmark folder with
the changed files added): `class_survival.csv` and `class_kill_times.csv` (earlier rows kept
unchanged, S53 rows beside them), `class_survival_s53.csv`, `class_kill_times_s53.csv`,
`summary_s53.md`, `encounters_s53.csv`, `summary_encounters_s53.md`, `notes.md`.

## 1. What was corrected in the class benchmark harness

Code: `crates/kernel/tests/class_bench.rs` (`Method`, `survival_s53`, `kills_s53`,
`class_survival_kills_s53`), and the dodge now shared in `crates/kernel/tests/bench_dodge/`
(moved unchanged from `combat_investigation.rs`). The old method is kept word for word
(`Method::Old`): its survival rows were rerun and match the earlier run in **220 of 220
loadouts**.

| # | Correction | Old method | S53 method | Effect (measured) |
|---|---|---|---|---|
| M1 | **Leash bound** | The controller backed away without limit, about 25 tiles, past the pack's leash (`LEASH` 16 + sight 9 from its home). The pack gave up and walked home | The controller stays within 15 tiles of where it started (2 more at most when a dodge pushes it): never more than 24 tiles from a pack home. A move with an outward part at the edge is turned along it; a step or dash used to back off likewise | Pack engagement, mean over 220 loadouts: **72% to 93%**. Ranged and caster classes went from 30-38% engaged to 93-100%. Survived 120 s: **115 to 67** of 220 loadouts |
| M2 | **Engaged time** | Damage per second alive, including the seconds the pack was walking home | New rows: `engaged_s`, `pack_engaged_pct`, `target_losses`, `damage_taken_per_engaged_s` (for every method, the old one included) | Old method: 22.7 lost per engaged second against 21.7 per second alive (melee classes are engaged all the time either way, so the mean hides the casters' gap) |
| M3 | **Target selection** | The nearest enemy | Hurtable first, then an enemy that has this character as its target, then the nearest | Small on its own: survived 120 s 67 to 63; individual classes move a few seconds either way (Witch 79 to 58 s at end gear; Wizard 21.5 to 26.4 s) |
| M4 | **Stasis and Banish** | Cast at the enemy being killed whenever ready, so the target spent part of every fight untouchable | Never on the enemy being killed: at another enemy in reach (it stops that one's fire), or, alone, only below half health | Mage end-gear kill time (common fights) **3.0 to 1.8 s**; Mage survival with M1 alone 42.5 s, with M3+M4 42.6 s at end, 28.0 to 45.6 s at mid gear |
| M5 | **Dodging variant** | None (circling only) | The same with the human-like dodge laid over the move (266 ms reaction, a choice every 100 ms, 10% lapses: `HUMANLIKE`, as in combat-investigation.md) | Lost per engaged second, mean: **32.6 to 27.6** (-15%); survived 120 s 63 to 72 of 220 |

Kill times (each pack enemy alone, dangers 1-20, 7 tiles off, potions) were hardly shaped by
the leash: on the same fights, mean kill times are unchanged for 19 classes at end gear. The
fights that were "neither dead at 60 s" before (early gear: Priest, Summoner, Sheriff, Archer,
Bard, one fight each) are now won, because the enemy no longer walks home and regenerates.
The dodge changes kill times by under 0.1 s on the means; it adds one death (Druid early).

Remaining `target_losses` after M1 are almost all Rogue (Cloak of the Void: invisibility) and
Witch (Prism of Apparitions: decoys): the class's own tools dropping the pack's aggro, not the
leash. Those two classes' survival stays high for that reason, which is real class behaviour.

## 2. Corrected survival per class (seed 107, mid build, tiered gear)

The pack: grey wolf, renegade caster and orc skullcrusher at the stage's danger (6 mid, 14
end), never dying, no potions, 120 s. "lost/engaged s" is health lost per second at least one
pack enemy had the character as its target. One seed: single-seed differences of a few
seconds are noise.

| Class | Mid: old alive (s) | Mid: S53 | Mid: S53+dodge | End: old alive (s) | End: old engaged % | End: old lost/s alive | End: S53 alive (s) | End: S53 lost/engaged s | End: S53+dodge alive (s) | End: S53+dodge lost/engaged s | Dodge change in lost/engaged s |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Rogue | 120.0 | 120.0 | 120.0 | 120.0 | 30 | 6.2 | 120.0 | 13.7 | 120.0 | 11.7 | -15% |
| Wizard | 120.0 | 72.3 | 120.0 | 120.0 | 38 | 8.6 | 26.4 | 38.4 | 31.0 | 31.4 | -18% |
| Priest | 120.0 | 120.0 | 120.0 | 120.0 | 36 | 15.5 | 120.0 | 41.6 | 120.0 | 35.1 | -16% |
| Warrior | 90.5 | 90.5 | 120.0 | 59.1 | 100 | 28.3 | 59.1 | 28.3 | 81.3 | 23.1 | -18% |
| Assassin | 120.0 | 38.5 | 36.4 | 33.3 | 99 | 30.7 | 33.3 | 29.9 | 36.5 | 30.6 | +2% |
| Necromancer | 120.0 | 120.0 | 120.0 | 120.0 | 35 | 20.9 | 45.8 | 48.3 | 90.2 | 32.0 | -34% |
| Mage | 120.0 | 45.6 | 44.7 | 120.0 | 33 | 11.1 | 42.6 | 24.3 | 25.1 | 38.5 | +58% |
| Witch | 120.0 | 89.6 | 71.0 | 79.1 | 43 | 15.0 | 57.9 | 29.6 | 51.4 | 30.9 | +4% |
| Sorcerer | 120.0 | 22.0 | 24.3 | 120.0 | 36 | 14.6 | 11.7 | 77.6 | 31.2 | 35.5 | -54% |
| Ninja | 84.4 | 84.4 | 120.0 | 60.4 | 100 | 22.7 | 60.4 | 22.7 | 84.4 | 19.4 | -15% |
| Bard | 15.8 | 16.9 | 24.7 | 19.0 | 99 | 53.8 | 15.8 | 62.8 | 17.0 | 58.4 | -7% |
| Summoner | 102.8 | 18.9 | 18.9 | 120.0 | 36 | 12.8 | 11.7 | 77.6 | 25.2 | 39.3 | -49% |
| Samurai | 30.2 | 18.6 | 56.7 | 26.8 | 99 | 44.6 | 26.8 | 44.6 | 33.6 | 36.7 | -18% |
| Druid | 15.1 | 12.7 | 30.9 | 15.4 | 99 | 60.8 | 13.5 | 71.6 | 15.5 | 64.2 | -10% |
| Soldier | 120.0 | 24.2 | 19.0 | 120.0 | 35 | 12.7 | 10.5 | 90.2 | 25.0 | 40.7 | -55% |
| Sheriff | 25.1 | 15.8 | 16.8 | 21.4 | 99 | 47.2 | 33.3 | 31.5 | 39.7 | 28.1 | -11% |
| Archer | 27.4 | 25.3 | 26.1 | 18.4 | 99 | 53.4 | 21.4 | 47.0 | 25.3 | 38.5 | -18% |
| Knight | 78.3 | 120.0 | 117.2 | 45.2 | 100 | 33.5 | 45.2 | 33.5 | 56.8 | 28.4 | -15% |
| Paladin | 87.5 | 82.5 | 101.9 | 120.0 | 100 | 36.7 | 120.0 | 36.7 | 120.0 | 27.4 | -25% |
| Death Knight | 53.2 | 53.2 | 87.4 | 39.5 | 100 | 50.2 | 39.5 | 50.2 | 66.8 | 38.6 | -23% |

Every class at every stage and build, and the kill-time table, are in `summary_s53.md` and the
CSVs.

### Which earlier "weaknesses" were the controller or the harness

- **The old survival ranking was mostly the leash.** Under the old method the robe and
  long-range classes (Wizard, Necromancer, Mage, Sorcerer, Summoner, Soldier, Priest) "survived
  120 s" because they were engaged only 33-38% of the run. Held in the fight, Sorcerer,
  Summoner and Soldier last 10-12 s at end gear without dodging and 25-31 s with it, shorter
  than Warrior, Ninja, Knight or Death Knight. So the melee classes' short old times
  (Warrior 59, Ninja 60, Knight 45, Death Knight 40, Assassin 33, Samurai 27 s) were **not** a
  weakness relative to the others: they were the only classes measured fighting.
- **Controller limitation, the dodge helps a lot** (end gear, alive time without to with the
  dodge): Necromancer 46 to 90 s, Death Knight 40 to 67, Sorcerer 12 to 31, Soldier 11 to 25,
  Summoner 12 to 25, Warrior 59 to 81, Ninja 60 to 84, Sheriff 33 to 40, Knight 45 to 57;
  at mid gear Samurai 19 to 57 and Druid 13 to 31.
- **Close to a real weakness in this fight** (dodging changes little): **Druid** at end gear
  (13.5 to 15.5 s, 64 lost per engaged second, the highest; Wolf Form at claw range, as
  combat-investigation.md found), **Bard** (15.8 to 17.0 s, 58 per second), **Assassin**
  (33 to 37 s; the dodge does not lower its damage taken), **Archer** (21 to 25 s).
- **Mage** gets worse with the dodge at end gear (42.6 to 25.1 s). The dodge moves it off the
  line it holds Banish on; on one seed this is not separable from noise and is reported, not
  explained.
- Rogue and Witch survive by dropping aggro (cloak, decoys): class behaviour, not the harness.

This is one pack, one seed, no potions. It ranks how classes stand up when held in a fight; it
is not a balance verdict, and no class was changed.

## 3. Convergence: why parties fail the ordinary encounters

Code: `combat_investigation.rs` `encounters_s53` (`enc_run`). The six standard parties of the
encounter benchmark, its world seeds (salts 0-4), level 20 with the T10 endgame kit, 900 s,
30 runs per row. The plain brain row repeats the encounter benchmark exactly (1 of 30, 3.67
deaths a run). Hits are attributed to the enemy nearest the volley's origin when it appears
(enemy volleys carry no owner); 7-10% of damage could not be attributed (32% with the perfect dodge, where little else hits). The lower-danger rows
are a **measurement counterfactual only** (every monster's danger set to 13, Crownless Keep's,
after the dungeon opens); the game is unchanged.

| Controller | Cleared /30 | Deaths per run | Deaths outside boss hall | Boss health left (mean %) | Trash killed (mean %) | Clears by party (solo / K+P / mixed 4 / ranged 4 / melee 4 / mixed 8) |
|---|---|---|---|---|---|---|
| Resident brain (as benchmarked) | 1 | 3.67 | 50 of 110 | 83 | 39 | 0 0 0 0 0 1 |
| Brain + human-like dodge | 2 | 3.37 | 44 of 101 | 72 | 48 | 0 0 0 1 0 1 |
| Brain + perfect dodge (0 ms) | **19** | 0.97 | 17 of 29 | 21 | 94 | 0 0 4 5 5 5 |
| Brain, roster at danger 13 | **18** | 2.17 | 16 of 65 | 21 | 74 | 0 4 3 1 5 5 |
| Brain + human-like dodge, danger 13 | 22 | 1.63 | 17 of 49 | 17 | 70 | 2 3 3 4 5 5 |

The roster (11 trash, 2 elites and the boss; health at danger 20 against 13):

| Enemy | Count | Health (d20 / d13) | First-phase attacks |
|---|---|---|---|
| rift-guardian | 3 | 7,260 / 4,950 | great-cleave x3 every 1.13 s; whirl-blade x6 every 3.33 s |
| architects-hand | 3 | 5,610 / 3,825 | fireball x3 every 1.00 s; wisp every 0.40 s |
| convergent-entity | 3 | 4,620 / 3,150 | arc-orb x6 every 1.33 s; star-orbit x4 every 5.00 s |
| world-fragment | 2 | 9,900 / 6,750 | boulder x5 every 1.87 s; ember-star x12 every 3.33 s |
| the-arbiter | 1 | 25,080 / 17,100 | great-cleave x5 every 1.20 s; arc-orb x12 twice every 2.67 s |
| the-architect (boss) | 1 | 79,200 / 54,000 | arc-orb x18 twice every 2.33 s; frost-shard x5 every 1.47 s |

Killing blows, brain as benchmarked (267): rift-guardian 73, the-arbiter 64, the-architect 54,
world-fragment 42, architects-hand 22, unattributed 10, convergent-entity 2. **About 75% of
deaths are to the trash and the Arbiter**; damage taken: Architect 28%, rift-guardian 16%,
architects-hand 16%, Arbiter 12%, world-fragment 12%. With the perfect dodge the trash kills
almost vanish (rift-guardian 10, world-fragment 1) and the Architect's phase-3 great-orb x29
burst becomes the main killer (56 of 119).

What this says:

- **Mostly a controller limitation, with a real danger-20 component.** A party that dodges
  every bullet it can see clears 19 of 30 (every four- and eight-player party 4-5 of 5; solo
  and pairs never). The human-like dodge laid over the resident brain lifts only 1 to 2: the
  overlay sidesteps bullets but the brain still walks into packs and never plans a route
  (combat-investigation.md C2 said the same). So the 0-3% figures say little about skilled
  human parties.
- **Danger 20 on the trash is worth about as much as perfect dodging.** The same brain with
  the roster at danger 13 clears 18 of 30. The trash at danger 20 has 1.47 times the health of
  danger 13, and the parties kill on average only 39% of it before wiping.
- **Not measured: a human-like controller with route planning through the trash.** That is
  the figure that would decide whether Convergence's trash is too hard for real parties.
  *Measured 2026-12-16 (DR-12, DUNG-002):* the route controller clears it 26-28 of 30 (every
  party of two or more 4-5 of 5, 0.1-0.4 deaths a run); see
  [dungeon-progression-dr12-2026-12-16.md](dungeon-progression-dr12-2026-12-16.md) §1b.

## 4. Demon Pit: what kills parties

Same method: level 12, T5 (the encounter benchmark's choice for danger 5), 30 runs a row; the
brain row repeats the benchmark exactly (15 of 30, 2.93 deaths). Counterfactual danger: 4.

| Controller | Cleared /30 | Deaths per run | Deaths outside boss hall | Boss health left (mean %) | Clears by party |
|---|---|---|---|---|---|
| Resident brain (as benchmarked) | 15 | 2.93 | 35 of 88 | 29 | 1 2 3 1 4 4 |
| Brain + human-like dodge | 20 | 2.20 | 21 of 66 | 24 | 2 1 4 3 5 5 |
| Brain + perfect dodge | **29** | 0.10 | 0 of 3 | 3 | 4 5 5 5 5 5 |
| Brain, roster at danger 4 | **28** | 0.87 | 8 of 26 | 1 | 4 5 5 4 5 5 |
| Brain + human-like dodge, danger 4 | 29 | 0.70 | 15 of 21 | 1 | 5 5 4 5 5 5 |

Killing blows, brain (212): **demon-spawn 178**, demon-lord 29, unattributed 5; by attack,
ember-star x14 123 and fireball x5 73. Damage taken: demon-spawn 58%, demon-lord 30%.

**The cause is the demon-spawn row** (content data, read from `content/enemies.json`; not
changed): Demon Pit's 12 trash enemies fire the boss's own two attacks at the boss's damage per
bullet: fireball x5 every 34 ticks (the Demon Lord every 30) and a spinning ember-star x14
every 120 ticks (the Demon Lord every 110), 100 and 90 damage a bullet. Nominal output before
danger scaling, from the rows:

| Enemy | Dungeon (danger) | Bullets per s | Damage per s (row) |
|---|---|---|---|
| **demon-spawn** | Demon Pit (5) | **7.9** | **756** |
| demon-lord (boss) | Demon Pit (5) | 8.8 | 844 |
| renegade-soldier | Renegade Keep (4) | 5.2 | 476 |
| infected-survivor | Quarantine Sector (4) | 2.6 | 216 |
| mire-witch | Witchmire (6) | 3.4 | 319 |
| grey-wolf / goblin-scout / orc-berserker | danger 2-3 | 1.5-2.4 | 205-237 |
| astral-wraith / dire-wolf / rift-guardian | end dungeons (danger 10+) | 4.4-6.2 | 542-575 |

A demon-spawn puts out 90% of its boss's fire and more than any end-dungeon minion, and there
are twelve. So Demon Pit's difficulty is **mostly encounter data, partly controller**: perfect
dodging clears 29 of 30, human-like dodging 20 of 30, and one step of danger less clears 28 of
30 with no dodging. It is not the danger number itself (5 is in line with its neighbours): it
is the trash's attack table.

## 5. Abyss stages

Not measured in S53 (time-boxed; see HANDOFF). `World::open_instance` refuses legendary
dungeons; the stages open only through `World::close_realm`, so a harness has to collapse a
realm and walk the party through the Abyss portal. Left for a later stream.

## 6. Options for Austin (proposals only; nothing built, nothing changed)

| # | Decision | Options | Deciding figure |
|---|---|---|---|
| D1 | Which survival figures to quote | (a) the S53 corrected rows (fight held inside the leash), with the dodge rows beside them; (b) keep the old rows as the headline | Old: 115 of 220 loadouts "survive 120 s" while engaged 72% of the time on average; S53: 63 of 220, engaged 93% |
| D2 | Convergence trash | (a) keep as the pinnacle and treat 0-3% as a bot figure; (b) an off-by-default candidate lowering the trash's danger (not the Architect's) or thinning its count, measured side by side; (c) measure first with a route-planning human-like controller | Perfect dodge 19/30; trash at danger 13 18/30; human-like overlay 2/30 |
| D3 | Demon Pit's demon-spawn | (a) keep; (b) an off-by-default candidate giving demon-spawn a minion-sized attack table (one of its two attacks, or its fire slowed to a danger-5 minion's rate), measured side by side | demon-spawn 7.9 bullets/s and 756 damage/s on the row against 2.2-5.2 for danger 2-4 minions; 178 of 212 killing blows; danger 4 clears 28/30 |
| D4 | Druid and Bard survival | Already open (unresolved_decisions 13); S53 adds that, held in the fight, they take the most damage per engaged second of all classes (Druid 72, Bard 63) and dodging barely helps | Druid 13.5 to 15.5 s, Bard 15.8 to 17.0 s at end gear, with and without the dodge |

No class was rebalanced and no encounter was nerfed.

## 7. How to run

From `LotL/` (each stays under 20 minutes on 3 threads; the class run took 1,179 s, the
encounter run 33 s):

```
LOTL_BENCH_OUT=/path LOTL_BENCH_PREV=/path/to/earlier/run LOTL_BENCH_THREADS=3 \
  cargo test --release -p lw-kernel --test class_bench class_survival_kills_s53 -- --ignored --nocapture
LOTL_INV_OUT=/path LOTL_INV_THREADS=3 \
  cargo test --release -p lw-kernel --features investigation --test combat_investigation encounters_s53 -- --ignored --nocapture
```

`LOTL_ENC_DUNGEON=demon-pit` runs one dungeon. The fast test
`s53_survival_stays_in_the_leash` pins the leash bound.

## 8. Limits

- Scripted controllers and the resident brain, not humans. The dodge sees bullets from the
  volleys, not the screen.
- One seed (107) for the class survival and kill rows; five worlds per party in the
  encounters. A difference of a few seconds or one clear in five is noise.
- The leash bound is a choice (15 tiles from the start); a player can also kite across a
  wider area and leash enemies on purpose. The old rows stay in the CSVs for that reading.
- Hit attribution by volley origin leaves 0-13% of damage unattributed (32% in Convergence with the perfect dodge); a few hostile hits
  match bullets of other volleys by key (rare labels such as rifle-round in Demon Pit).
