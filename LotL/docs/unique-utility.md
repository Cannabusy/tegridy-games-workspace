# The six signature uniques measured (S43, 2026-12-15)

Austin's "Protocol 107 Completion Review and Balancing Authorization", section 5: keep the
restored identities of Vial of Black Rot, Event Horizon, Realitybreaker, The Origin, Mantle of
Creation and Architect's Seal, keep their numbers as provisional development parameters, and
measure what they actually give against ordinary equipment, the other Untiered (UT) items and
the sets, with their class interactions, pets, enchantments, group effects, cooldowns,
recursion protection and proc combinations. Branch `bal/uniques`. **Nothing was rebalanced and
no gameplay number changed.** Every proposal below is for the consolidated balancing audit.

**Measured** means the deterministic kernel produced the number in the seeded runs below.
**Projected** means arithmetic on measured numbers; each projected number says so.

## Findings first

1. **Every interaction is safe.** Cooldowns hold through swaps, nothing recurses, every
   device's damage and kill is its owner's exactly once, attack procs count attacks and never
   Echo Chamber's echoes, devices take no weapon enchantments, the ability procs stack on one
   Mage without feeding each other, the Vial keeps the shared contagion limits beside The Black
   Plague and with two wearers, and a charged ability (the Ninja's Star Throw) answers the Seal
   when it is let go. 13 fast tests pin this (section 2).
2. **Event Horizon: a strong field weapon with a weak single-target effect; the survival
   lead is the harness, not the staff** (explained 2026-12-15, branch `bal/eh-lead`). Its
   pull clears a loose field 40-42% faster than the same staff with the effect off (49-67%
   faster than the T10 staff). On one target its Singularity adds 0-1%: it opens at the end of
   the weapon's reach (9.3 tiles), behind anything closer, and a pulse of 15% of a hit loses
   much of itself to Defence. **The lead** (a staff wearer took 42-71% more damage with the
   effect on in the survival runs) comes from the survival harness's leash: with the effect
   off the pack spends two thirds of the run walking back to where it was spawned, and the
   Singularity keeps it in the fight. Held in the fight, the Singularity *lowers* damage taken
   by 12-17%. No kernel bug; nothing changed in gameplay (section 4.2).
3. **Vial of Black Rot: a clearing item, as intended, and the strongest clearer measured.** In
   a dense 144-enemy field it clears 70% faster than the T10 poison and 3.5 times faster than
   itself with the effect off, ahead of Widow's Tear and The Black Plague's 4 pieces. On one
   target it is 4.5% below the T10 vial (UT ability power 6 against T10). In a loose field it
   barely helps (-8% time against effect off).
4. **Realitybreaker: in line.** Its effect adds 17.5% on one target and 29% on a cluster
   (against effect off), 28% at the end of its reach; its Armor Broken raises an ally's damage
   on the same target by 22-29%, and the Fallen King dies 12-21% faster for a Paladin. It stays
   below Riftreaver (-8.7% one target, -19% cluster).
5. **The Origin: in line, and mostly a vulnerability item.** +12.6% one target, +16.4%
   cluster, +19% to an ally's damage, nearly all of it from Exposed (Defence -20). Bosses get
   only Exposed, so its boss value is small (-1.8% Fallen King time). The UT Eye of Nowhere is
   5.7% ahead on one target, 6.1% behind on a cluster.
6. **Mantle of Creation: weak support that a healer cancels.** 1.6-2.0 Pulses a minute at
   510-585 mana a minute: each ally gains 9-11% of maximum health a minute and is Armored
   8-10% of the time, in a party without a healer. With a Priest or Necromancer wearing it,
   the party is already healed to the heal-over-time cap and the Pulse adds 0. It gives no
   damage (the UT Mantle of the First Mage gives a Wizard 22% more).
7. **Architect's Seal: a generalist ring behind Echo Chamber.** +13.6% over the T5 HP ring on
   average over 20 classes (its own stats about 8 points, the Echo about 5), 12.4% behind the
   best UT ring (Echo Chamber for 15 classes). What it adds depends on where the cast lands: a
   cast that lands on the target puts the 12-spark ring on it (Summoner +21 points, Wizard +10),
   a cast from the caster lets 2-3 sparks reach it (Bard +1).
8. **Doc and budget mismatches** (no code bug): the Seal's echo is not "the cast's burst again
   at 40%" but 12 sparks each at 40% of one of the cast's shots; the Vial's "up to 4 rots from
   one kill chain" is 10 in a measured chain (up to 21 by the limits); the Singularity's "about
   22% added to each attack" measures 0-1.4% (section 6).
9. **A harness flaw shared with older benches**: the bench dummy has 2,250 health at danger 13
   and dies to big bursts (an Assassin's Poison Vial kills it about every 1.5 s), which fires
   kill effects on a target meant never to die. The measurements here use a dummy with a
   thousand times the health and assert it never dies; `class_bench.rs` and
   `equipment_measure.rs` still use the old one.
10. **A second harness flaw, in every survival run** (`measure_survival` here and
    `class_bench.rs` `survival`): the pack is spawned with no camp (`World::spawn_monster`),
    so it keeps the spot it was spawned at as its home, and the controller backs away and
    circles without limit. It drifts about 25 tiles from its start, which is the leash
    (`config::LEASH`, 16 tiles, plus the enemies' sight, 9, from their home): there each enemy
    gives up the chase and walks home. With ordinary gear the pack fights only 33-36% of a
    run (Wizard, Mage, Priest, T10 kit and Event Horizon with its effect off). Every
    survival figure built on it, here (sections 4.2-4.5) and in class-benchmarks.md, measures
    partly how fast the controller walks out of the pack's leash. Held in the fight (each
    enemy's home moved with it), a Wizard with the T10 kit loses 30.1 health a second, not 9.9.

## 1. Reproducing

`crates/kernel/tests/unique_utility.rs`. The fast tests run with the crate's tests:

```text
cargo test --release -p lw-kernel -j 2 --test unique_utility
```

Each measurement is `#[ignore]` and runs by name (output identical on every machine and thread
count; times on a loaded 4-core machine with two threads):

```text
LOTL_BENCH_THREADS=2 cargo test --release -p lw-kernel -j 2 --test unique_utility -- --ignored --nocapture --test-threads 1 measure_damage
```

| Test | What | Time |
|---|---|---|
| `measure_damage` | Every unique on every class that can wear it against its options: one dummy and the 5-dummy cluster for 60 s, the same at the end of the weapon's reach (weapon uniques), the full build on one dummy for 300 s. `LOTL_UNIQUES=5` and `LOTL_CLASSES=Ninja` narrow it | 25 min |
| `measure_vial_fields` | An Assassin clearing three fields, 8 worlds | 30 s |
| `measure_pull` | Wizard, Mage, Priest clearing a loose field, 8 worlds | 1 min |
| `measure_group` | An ally's damage beside Realitybreaker and The Origin; Mantle in a party of four | 15 s |
| `measure_survival` | The class benchmark's survival pack, 5 seeds | 1.5 min |
| `measure_horizon_survival` | Event Horizon's survival with the Singularity's parts taken away one at a time, 10 seeds, with the pack leashed (as the benchmark) and held in the fight; how much of the run the pack fights, how far the character drifts, the pack's volleys | 1.5 min |
| `measure_bosses` | The Last Astronomer and the Fallen King alone, 5 seeds | 1.5 min |
| `probe` | Each wearer's ability, attack rate, mana, weapon reach, and the options compared | seconds |
| `expect_event_horizon_not_to_raise_damage_taken` | The expectation of section 4.2 in the leashed harness: it fails because of the leash, so it stays ignored | 5 s |

How the comparisons are kept fair:

- **The same character**: level 20, half of every elixir, the T10 kit (`eq_common::kit`), with
  only the item in the unique's slot changed. The same world seed and dummies for every row.
- **Effect off** is the unique with its proc taken out of its row, stats and resistance kept,
  installed for the run (`set::install` is global, so every test holds `LOCK`).
- **The options** for each unique and class: the T10 item in that slot; the unique; the unique
  with its effect off; every other UT item that fits the slot; every set with three or more
  wearable pieces that has a piece for the slot, whole and with the unique in place of that
  piece.
- **The dummy** (`measure_content`): the class benchmark's, immune to what bosses are immune to
  (a Mage's Banish would otherwise shut it away; Exposed and Armor Broken still land) and with a
  thousand times the health; every run asserts it never died.
- **Policies**: the dummy runs stand still and attack (and cast whenever ready, mana as it
  comes). A charged ability is held to full and let go. The field clears walk toward the
  nearest enemy when it is beyond 70% of the weapon's reach. Survival and bosses use the class
  benchmark's scripted controller (`class_bench.rs` `control`), which does not dodge.

## 2. Interaction tests (fast, run by default)

All pass. Numbers are what the tests print.

| Test | What it pins | Result |
|---|---|---|
| `every_contagion_needs_the_ability_slot` | Only one contagion can be worn | The three (Black Plague, Widow's Tear, Vial) all need the ability slot |
| `black_rot_keeps_the_shared_safeguards_beside_black_plague_pieces` | Vial with 3 Black Plague pieces, 16 x 16 field | One chain: 25 infected, 3 deep, 10 devices, 114 infections refused; 76 deaths = 76 kills |
| `two_vial_wearers_keep_their_own_chains` | Two Assassins in one field | Two chains, owners 0 and 1; 109 deaths = 109 kills |
| `attack_procs_count_attacks_not_echoes` | Echo Chamber with Event Horizon, with Realitybreaker | 90 attacks, 22 Singularities, 22 echoes; 41 swings, 13 Fractures, 10 echoes |
| `four_uniques_on_one_mage_never_feed_each_other` | Event Horizon, The Origin, Mantle and Seal on one Mage, 300 casts and 133 attacks | 33 Singularities, 150 Anomalies, 40 Pulses, 5 Echoes (ticks 1, 121, 241, 361, 481) |
| `the_seal_cooldown_outlasts_a_swap` | Taking the Seal off and on every 0.5 s | Echoes at ticks 1 and 121 only |
| `a_released_star_answers_the_seal` | A Ninja holding Star Throw 2 s, letting go, 6 times | 6 throws, 6 Echoes |
| `device_damage_takes_no_weapon_enchantments` | Life Steal 50 and Critical 100 from a set, on and off | Every device's damage and healing identical; the weapon hit does take them |
| `pets_start_black_rot_but_open_no_singularity` | A pet's kill, an Echo's kill, a pet's volley | A POUNCE pet's kill of a Poisoned enemy starts Black Rot (pets are the owner's blows); an Echo's kill starts none; a pet's volley opens no Singularity |
| `two_wearers_split_kills_once` | A Mage (Event Horizon, Origin, Seal) and a Death Knight (Realitybreaker) | 9 deaths = 5 + 4 kills; device owners 0 and 1 |
| `group_effects_reach_allies_in_range` | Pulse of Creation, pull, another player's Anomaly | Wearer and near ally healed and Armored, ally 6 tiles off not; a boss in a Singularity moves 0, an ordinary enemy 1.8 tiles; an Archer deals 37% more inside another player's Anomaly |
| `a_second_anomaly_replaces_the_first` | Anomaly limit 1 | One live |
| `event_horizon_lowers_damage_taken_in_a_held_fight` | The survival lead's cause (section 4.2), Wizard, 4 seeds, 3 s | Leashed: pack fights 57% of the run with the effect, 37% without (15.9 against 12.0 health a second). Held: 98% both, 23.0 against 26.8 |

Two behaviours worth a decision (not bugs by the rules as written):

- **A pet's kill starts a Black Rot chain** (`world.rs:4235-4243`: a kill that is not a
  device's starts a chain; `pets.rs:305-319` pet volleys carry `V_PET`, not `V_DEVICE`).
  Consistent with "pets are the owner's blows". If the Vial should answer only its wearer's
  own blows, a pet's kill would be treated like a device's.
- **Attack and ability counters survive removing one unique** when another proc of the same
  trigger is still worn (`world.rs:724-731` resets `set_count[on]` only when no worn proc uses
  that trigger). With Echo Chamber worn, attacks with another weapon count toward
  Realitybreaker's every 3rd after a swap back. The gain is at most two attacks; no change
  proposed.

## 3. Summary (measured, means over the classes that can wear each)

Damage a second on dummies, the unique against each option. "One" is one dummy at 2.5 tiles,
"cluster" the five dummies at 2.5-3.5 tiles, "300 s" the full build on one dummy.

| Unique | Classes | vs T10 one / cluster / 300 s | vs its effect off one / cluster | vs best other UT one / cluster | Devices a minute |
|---|---|---|---|---|---|
| Vial of Black Rot | 1 | -4.5% / -4.8% / -3.5% | 0 / 0 (no kills on dummies) | -2.4% / -2.5% | 0 on dummies |
| Event Horizon | 7 | -5.3% / +183.7% / -1.6% | 0.0% / 0.0% | -3.7% / -4.9% | 87-140 |
| Event Horizon at its reach | 7 | -4.2% / +360% | +1.4% / -2.6% | -0.9% / +77.4% | |
| Realitybreaker | 4 | +7.6% / +200.8% / +6.4% | +17.5% / +29.1% | -8.7% / -19.4% | 57-83 |
| Realitybreaker at its reach | 4 | +16.9% / +228.2% | +28.0% / +29.3% | -0.5% / -9.0% | |
| The Origin | 1 | +12.6% / +16.4% / +9.7% | +12.6% / +16.4% | -5.7% / +6.1% | 7.8 |
| Mantle of Creation | 7 | 0.0% / 0.0% / 0.0% | 0.0% / 0.0% | -5.7% / -6.6% | 1.6-2.4 |
| Architect's Seal | 20 | +13.6% / +12.6% / +14.4% | +5.2% / +4.4% | -12.4% / -12.4% | 7-14 |

The large cluster gains of the two weapons against the T10 kit come from the weapons
themselves (Event Horizon's converging bolts and Realitybreaker's sweeps pierce; most of the T10
staves and swords do not), not from their effects: the effect-off rows have the same gains.

Against sets (full build, 300 s, mean over classes): the unique alone against the best whole
set, and the best "set with the unique in place of its piece" against the best whole set.

| Unique | Alone vs best set | Best set + unique vs best set |
|---|---|---|
| Vial of Black Rot | -3.7% | -4.0% |
| Event Horizon | -9.4% | +6.2% |
| Realitybreaker | -3.2% | +11.7% |
| The Origin | -5.4% | +0.2% |
| Mantle of Creation | -13.2% | -9.7% |
| Architect's Seal | +2.8% | -0.8% |

Where the identity is not single-target damage:

| Unique | Identity measured | Result |
|---|---|---|
| Vial of Black Rot | Dense field clear (144 enemies, 0.8 apart) | 11.3 s against 37.3 (T10), 39.0 (effect off), 23.2 (Widow's Tear), 17.4 (Black Plague 4) |
| Event Horizon | Loose field clear (49 enemies, 2.2 apart) | 40-42% faster than effect off; 49-67% faster than T10 |
| Realitybreaker | An ally's damage on the same target | +22% to +29% against effect off |
| The Origin | An ally's damage on the same target | +19% against effect off |
| Mantle of Creation | Party of four losing 2% health a second | +8.9 to 11.1% of an ally's maximum health a minute, Armored 8-10% of the time, without a healer; 0 with a healer wearing it |
| Architect's Seal | Fallen King alone | 12.8% faster (Mage), 10.6% (Archer), 5.3% (Knight) than T10 |

## 4. Per item

### 4.1 Vial of Black Rot (Assassin, ability)

Measured, `measure_vial_fields`, an Assassin with weapon and ability at the nearest, one enemy
Poisoned and nearly dead at the start, 8 worlds, all cleared:

| Field | T10 | Vial | Vial, effect off | Widow's Tear | Black Plague (4) | Black Plague (3) + Vial |
|---|---|---|---|---|---|---|
| 8 x 8, 1 tile apart, 1,500 health | 34.3 s | 23.6 s (37 rots) | 35.8 s | 25.6 s | 20.2 s | 22.6 s (38 rots) |
| 12 x 12, 0.8 apart, 600 health | 37.3 s | **11.3 s** (67 rots) | 39.0 s | 23.2 s | 17.4 s | 12.7 s (67 rots) |
| 6 x 6, 1.8 apart, 3,000 health | 38.8 s | 36.8 s (23 rots) | 40.2 s | 37.5 s | 33.4 s | 34.0 s (25 rots) |

On dummies (no kills, so no rot), the Vial is the UT ability at power 6 against the T10 vial:
-4.5% one target, -3.5% full build. The Fallen King alone: 2 of 5 cleared in every loadout
(21-22 s), so no boss difference was measured.

Each chain keeps the shared safeguards (section 2): one measured chain made 10 Black Rots and
infected 25. A dense field starts many chains, one from every kill that is not a device's of
an enemy no chain of the wearer holds, so the whole clear made 67.

### 4.2 Event Horizon (staff: Wizard, Priest, Necromancer, Mage, Sorcerer, Summoner, Druid)

Measured, `measure_pull` (enemies 2.2 tiles apart, 2,500 health, 8 worlds, all cleared):

| Class | T10 | Event Horizon | Effect off | Best other UT staff |
|---|---|---|---|---|
| Wizard | 42.9 s | **21.9 s** | 36.6 s | 40.2 s (Wand of the Last Word) |
| Mage | 66.6 s | **29.4 s** | 48.8 s | 50.3 s (Wand of the Last Word) |
| Priest | 106.5 s | **35.3 s** | 60.8 s | 61.3 s (Wand of the Last Word) |

36 of 49 enemies were moved by the pull in every run.

On dummies the effect adds nothing at 2.5 tiles (0.0%) and 1.4% at the end of the reach.
Three reasons, all from the rows as written:

- The Singularity opens where the bolts end, at the full reach (9.3 tiles, `world.rs:2706-2711`
  uses the volley's whole life), not at the first enemy hit or the aim point, so anything
  closer is in front of it.
- A pulse is 15% of a weapon hit, and Defence takes a flat amount off every hit
  (`class::after_defense`), so a small hit loses much more of itself than a full one.
- The limit of 2 cuts most Singularities short for fast casters: in 300 s a Wizard made 509
  and 507 ended early (Mage 500 of 502, Summoner 513 of 515, Druid 700 of 702); a Priest's
  slower attacks made 437 with none cut.

Bosses: the pull skips them and they are immune to Slowed, so the Singularity gives only its
damage. The Fallen King took the same time with the T10 staff and with Event Horizon (Wizard
12 s, Mage 36 s), 7% longer with the effect off.

**The survival lead, explained: the harness's leash, not the staff.** `measure_horizon_survival`,
the class benchmark's survival pack (grey wolf, renegade caster, orc skullcrusher at danger 14,
never dying), its controller without potions, 120 s, 10 seeds. Health lost a second against the
same staff with the effect off; "engaged" is the share of the run each pack enemy has the
character as its target (mean over the pack), "drift" the character's mean distance from where
it started, "volleys" what the pack fires a second.

Leashed, as the class benchmark has it (the pack keeps the spot it was spawned at as its home):

| Loadout | Wizard lost/s | engaged | drift | volleys | Mage lost/s | engaged | Priest lost/s | engaged |
|---|---|---|---|---|---|---|---|---|
| T10 kit | 9.9 | 36% | 25.4 | 0.65 | 7.4 | 33% | 12.8 | 36% |
| Effect off | 10.0 | 36% | 25.2 | 0.62 | 6.4 | 33% | 12.5 | 36% |
| Event Horizon | **17.1 (+71%)** | **59%** | **19.2** | **1.33** | **10.9 (+69%)** | **49%** | **17.8 (+42%)** | **52%** |
| No pull | 9.9 (-1%) | 37% | 24.6 | 0.66 | 7.0 (+9%) | 37% | 12.4 (-1%) | 37% |
| No Slowed | 9.9 (-2%) | 38% | 25.7 | 0.58 | 7.8 (+22%) | 39% | 13.6 (+9%) | 39% |
| No damage (pull and Slowed) | 15.7 (+57%) | 55% | 19.8 | 1.27 | 11.3 (+76%) | 53% | 14.2 (+14%) | 47% |
| Pull only | 9.9 (-1%) | 38% | 24.9 | 0.60 | 7.5 (+16%) | 38% | 13.0 (+4%) | 38% |

Held in the fight (each pack enemy's home moved to where it stands every tick, so the leash
never ends its chase):

| Loadout | Wizard lost/s | Mage lost/s | Priest lost/s | Pack engaged |
|---|---|---|---|---|
| T10 kit | 30.1 | 27.1 | 39.9 | 96-100% |
| Effect off | 26.1 | 25.8 | 40.0 | 98-100% |
| Event Horizon | **23.1 (-11.5%)** | **21.7 (-15.9%)** | **33.4 (-16.5%)** | 98-100% |
| No pull | 21.9 (-16.0%) | 24.8 (-4.1%) | 30.3 (-24.3%) | 99-100% |
| No Slowed | 25.2 (-3.6%) | 23.7 (-8.4%) | 32.7 (-18.2%) | 98-100% |

What happens, step by step:

1. The pack is spawned with no camp (`eq_common::spawn`, `World::spawn_monster`), so each enemy
   keeps the spot it was spawned at as its home; in the realm most enemies are roamers, which
   make their home where they lose their quarry.
2. The controller keeps 6 tiles from the nearest enemy, backing away and circling, and has no
   limit on where it goes. It drifts about 25 tiles from its start, which is the leash: an
   ordinary enemy drops its target when the target is farther than `config::LEASH` (16 tiles)
   plus its sight (9) from its home (`World::step`, the target check before `status::step`).
   It then walks home and takes the character up again when it comes within sight (or is
   hit); in a diagnostic run the grey wolf gave up the chase about every 2 seconds. So with the effect off the pack
   fights about a third of the run (36%) and fires 0.62 volleys a second.
3. The Singularity opens at the staff's full reach (9.3 tiles), 2.6 tiles across, beyond the
   6 tiles the controller keeps, so it catches an enemy that strays past about 6 tiles and
   pulls it farther from the character, and its Slowed halves the walk back out of the pull.
   Together they hold the pack back, and the controller ends up 19 tiles from its start
   instead of 25. The pack stays inside its leash,
   fights 59% of the run and fires twice the volleys (1.33 a second). Either part alone moves
   the drift by under a tile, which is why the effect needs both.
4. Nothing else changes. The nearest enemy stays 5.7-5.8 tiles away in every row; the
   wearer's own Singularity never hurts it; health lost per pack volley is the same or lower
   with the effect (Wizard 12.9 against 16.1, Mage 10.8 against 10.8, Priest 12.4 against
   13.7); and with the pack held in the fight, where every row fights the whole run and fires
   the same 2.2-2.7 volleys a second, the Singularity lowers damage taken by 12-17%.

So it is the harness, not a kernel bug: the leash is intended (world.md "Monsters"; a room
boss has its own, "Boss leash"), the Slowed does not change attack timing (`World::step`
counts attacks on the enemy's clock, which Slowed does not touch), the pull resets no cooldown
(`devices.rs` `pull_monster` only moves the enemy and wakes it from dormancy) and none of the
pack winds up a telegraphed attack. A player who stays near the pack, or a dodging controller,
meets no such effect. `expect_event_horizon_not_to_raise_damage_taken` stays `#[ignore]` with a
comment saying why (it measures the leash), and the fast
`event_horizon_lowers_damage_taken_in_a_held_fight` pins the explanation (section 2). The same
leash flaw shapes every survival figure in this file and in class-benchmarks.md (finding 10).

### 4.3 Realitybreaker (greatsword: Warrior, Samurai, Paladin, Death Knight)

| Class | vs T10 one / cluster | vs effect off one / cluster | At reach vs effect off one | Fractures a minute |
|---|---|---|---|---|
| Warrior | +9.5% / +315% | +23.2% / +27.4% | +23.2% | 57 |
| Samurai | +31.3% / -0.2% | +24.2% / +28.4% | +24.2% | 72 |
| Paladin | -14.4% / +470% | 0.0% / +33.6% | +42.0% | 83 |
| Death Knight | +4.3% / +18.4% | +22.6% / +26.9% | +22.6% | 58 |

The Fracture opens at the end of the sweep; a Paladin's reach is 4.4 tiles, so a dummy at 2.5
tiles is outside its 1.8-tile blast. Group (`measure_group`, an Archer beside the wearer on one
dummy, 60 s; the ally's share is the pair's damage less the wearer's alone):

| Wearer | Ally's share beside T10 | Beside Realitybreaker | Beside effect off | Effect's gain |
|---|---|---|---|---|
| Warrior | 1,466 | 2,109 | 1,706 | +23.6% |
| Samurai | 2,475 | 2,389 | 1,965 | +21.6% |
| Paladin | 1,555 | 1,935 | 1,555 | +24.4% |
| Death Knight | 1,360 | 2,069 | 1,603 | +29.1% |

Fallen King alone (5 of 5 cleared): Paladin 34 s against 39 (T10) and 43 (effect off), Death
Knight 22 s against 22 and 25. Survival: the same as effect off for every class; Warrior and
Samurai lose health twice as fast as with the T10 sword because the greatsword reaches 2.7
tiles against the T10 sword's 4.4-4.8, so the controller fights closer. That is the weapon,
not the effect.

### 4.4 The Origin (Mage, ability)

| Measure | T10 | The Origin | Effect off | UT Eye of Nowhere | Timekeeper (4) | Timekeeper (3) + Origin |
|---|---|---|---|---|---|---|
| One dummy | 1,975 | 2,224 | 1,975 | 2,358 | 2,206 | 2,228 |
| Cluster | 1,975 | 2,299 | 1,975 | 2,166 | 2,206 | 2,310 |
| Full build, 300 s | 1,836 | 2,014 | 1,836 | 2,167 | 2,129 | 2,134 |

7.8 Anomalies a minute. An Archer beside the Mage gains 19.0% (1,175 to 1,398); in another
player's Anomaly an Archer's 3 s rose 37% (fast test). Survival: 19% less health lost than T10
and effect off (Temporal Slow on the pack). Bosses get only Exposed: Fallen King 36 s in every
loadout; the Last Astronomer 1 of 5 cleared with The Origin, 0 of 5 otherwise.

### 4.5 Mantle of Creation (robe: Wizard, Priest, Necromancer, Mage, Sorcerer, Bard, Summoner)

`measure_group`, the wearer attacking and casting whenever ready with a Knight, an Archer and a
Rogue within 2 tiles, everyone losing 2% of maximum health a second, 300 s:

| Wearer | Mana a minute | Pulses a minute | Ally healed %/min (with / off) | Allies Armored |
|---|---|---|---|---|
| Wizard | 519 | 1.6 | 82.7 / 73.8 | 8.0% |
| Priest | 585 | 2.0 | 116.5 / 116.5 | 10.0% |
| Necromancer | 578 | 2.0 | 116.1 / 116.1 | 10.0% |
| Mage | 582 | 2.0 | 84.9 / 73.8 | 10.0% |
| Sorcerer | 512 | 1.6 | 82.7 / 73.8 | 8.0% |
| Bard | 551 | 1.8 | 83.9 / 73.8 | 9.0% |
| Summoner | 578 | 2.0 | 84.9 / 73.8 | 10.0% |

The Pulse heals through the heal-over-time cap (`Character::soak`): with a Priest or
Necromancer wearing it, their own heals already keep the party at the cap and the Pulse adds
nothing. Alone in the survival pack, the robe with its effect loses 3-7 points less health than
with it off (Wizard, Mage, Sorcerer, Summoner); most of its gain over the T10 robe is its
stats. It adds no damage, and the other UT robes do (Mantle of the First Mage: Wizard +21.8%).

### 4.6 Architect's Seal (ring: all 20 classes)

Over 20 classes: +13.6% one target against the T5 HP ring (its stats alone +8.1%), +5.2%
from the Echo, 12.4% behind the best other UT ring (Echo Chamber for 15 classes, Ring of the
Familiar for 3, Endless Circuit for 2). 7-14 Echoes a minute (the 4 s cooldown allows 15).

| Class | vs effect off (one target) | Class | vs effect off |
|---|---|---|---|
| Summoner | +21.3% | Archer | +7.4% |
| Necromancer | +11.6% | Mage | +5.0% |
| Wizard | +10.3% | Sorcerer | +5.2% |
| Soldier | +9.8% | Assassin | +5.2% |
| Ninja | +4.6% | Sheriff | +2.3% |
| Samurai | +2.3% | Warrior | +2.1% |
| Druid | +1.5% | Knight | +3.1% |
| Witch | +1.5% | Rogue | +1.6% |
| Priest | +2.8% | Paladin | +2.7% |
| Death Knight | +1.9% | Bard | +0.7% |

The Echo is placed where the cast landed (`world.rs:2846-2851`): a ring cast at the aim point
puts all 12 sparks on the target; a cast from the caster sends them outward and 2-3 reach it.
Fallen King alone: Mage 32 s against 36 (T10) and 35 (effect off); Archer 36 against 41 and 37;
Knight 31 against 33 and 31.

## 5. What looks out of line: proposals for the balancing audit only

Nothing here was changed. Projected numbers are labelled.

1. **Event Horizon's survival lead: explained, no change** (2026-12-15). It was the survival
   harness's leash (section 4.2); held in the fight the Singularity lowers damage taken by
   12-17%. For the harness, not the item: give the survival pack a home that follows the
   fight (as `survival_run` with `held` does), or stop the controller drifting, before quoting
   any survival figure (finding 10).
2. **Event Horizon's Singularity on single targets.** Two options, both behaviour changes:
   open it at the first enemy the bolts strike or at the aim point (`input.reach`) instead of
   the full reach, or raise the limit from 2 to 3 so fast casters keep their pulses. The pull's
   field value (40% faster) should be kept.
3. **Vial of Black Rot in dense fields** (70% faster than T10, 35% faster than The Black
   Plague's 4 pieces). If that is too fast, `chain_targets` (4) is the number to lower; its
   loose-field and single-target values are already modest.
4. **Mantle of Creation is weak and vanishes beside a healer.** Options: 200 mana instead of
   300 (projected: 2.4-3.0 Pulses a minute, +13-17% of an ally's health a minute without a
   healer; arithmetic on the measured 1.6-2.0), or let the Pulse land outside the heal cap.
5. **Architect's Seal sits 12% behind Echo Chamber.** If the two should compete, power 60
   instead of 40 (projected: the Echo's mean +5.2% becomes about +7.8%, linear in power; still
   behind). Its very uneven value by class (+0.7% to +21.3%) comes from where each cast lands;
   placing the Echo at the aim point for every cast would even it out (a behaviour change).
6. **Realitybreaker and The Origin** look in line with the other UT items; no change proposed.

## 6. Budgets against measurement, and doc mismatches

`unique-rewards.md` "Balance budgets" against what was measured on one target:

| Device | Budget | Measured |
|---|---|---|
| Black Rot | 75% a spread, up to 4 rots from one kill chain | 10 rots in a measured chain (the limits allow 1 + 4 + 16 = 21); 67 in a 144-enemy clear |
| Singularity | about 22% added to each attack | 0.0% at 2.5 tiles, 1.4% at the end of the reach |
| Dimensional Fracture | 40% added to each swing | 17.5% at 2.5 tiles, 28% at the end of the reach (with Armor Broken) |
| Temporal Anomaly | 120% every 2 casts | +12.6% to the Mage's damage, mostly Exposed |
| Architect's Echo | 40% of one cast | 12 sparks, each 40% of one of the cast's shots (or of the weapon hit), placed where the cast landed: 2-12 reach one target |
| Pulse of Creation | 8% of maximum health every 300 mana | 8% to allies in 4 tiles, less when the heal cap is full |

Doc mismatches, to be corrected in the text (behaviour is as the rows say; the in-game
tooltip names the device and is right):

- `unique-rewards.md` line 23, Architect's Seal: "the cast's burst again at 40%". The device
  (`content/world.json` `ut-architect-echo`: a burst of 12 `spell-spark` shots at 100% of its
  power) is powered at 40% of one of the cast's shots (`world.rs:2849`), so it is a ring of
  12 sparks, not the cast's own pattern. Proposed text: "a ring of 12 sparks where the cast
  landed, each at 40% of one of the cast's shots".
- `unique-rewards.md` line 72, the budgets above.

## 7. Not measured

- **Real players' dodging.** The scripted controller does not dodge; `combat_investigation.rs`
  has a dodging one at fixed reaction times that was not used here. Survival numbers may differ
  for real players; the Event Horizon lead was the harness's leash, not dodging (section 4.2).
- **Echo Chamber with Architect's Seal on one character**: both are rings, so no one can wear
  them together.
- **The pull against walls** (it stops at a wall by its own rule); only open arenas were used.
- **Dungeon runs with parties**: the bosses were fought alone in the open; The Last Astronomer
  killed nearly every solo character, so its rows say little.
- **The Vial on bosses**: no kills, so no rot; and the Druid's forms, the Bard's and Summoner's
  allies were measured as the bench plays them, not as a player would.
