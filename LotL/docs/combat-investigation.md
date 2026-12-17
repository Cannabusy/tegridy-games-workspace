# Combat investigation: The Architect, Convergence and eight class flags

Protocol 107 completion review, section 10 (register S40, 2026-12-15). **Investigation only:
no gameplay number, item, enemy or kernel behaviour was changed.** Everything below was
measured in the kernel by `crates/kernel/tests/combat_investigation.rs` (how to run it is at
the end). Every proposal is marked **Proposal** and is not done.

## Findings first

1. **The Architect is beatable and still hard.** The class benchmark's 0 of 200 came from
   its controller, which never dodges. A scripted controller that dodges with a human-like
   reaction time (266 ms) clears it alone with 18 of 20 classes on every seed (94 of 100
   fights), on endgame builds, in about two minutes. A slower, sloppier controller (333 ms,
   20% lapses) still clears 86 of 100. What remains: phase 1's frost shards and phase 3's
   29-bullet great-orb burst are what kill a careless player. Keep it as the pinnacle.
2. **Two real class problems at the Architect:** the Druid's melee forms (Wolf and Bear)
   cannot survive it at any human reaction time (0 of 5; most hits come from bullets under
   0.2 s old, because the form fights at about two tiles from a boss whose bullets start at
   its body); the Death Knight's 2.7-tile reach makes the fight slow (about four minutes) and
   lapse-sensitive. Hawk Form and fighting without forms clear it every time.
3. **A likely encounter mechanic problem in parties:** four-player parties in Convergence's
   boss hall stall at 81% boss health on some seeds. The boss is guarded by four dimensional
   anchors, and the kernel places them by stepping out from the boss until it meets a wall,
   with no check that anyone can reach or see them. On the stalled seeds some anchors have no
   open spot within 5 tiles, with a clear shot, that can be walked to.
4. **Convergence's wall is its trash, not its boss.** Parties of four run by the resident
   brain clear the other three T10 dungeons (same layout, 13 enemies) 133 of 180 times but
   Convergence 0 of 60; half the deaths are before the boss hall and the boss is left at 90%
   on average. The difference is danger 20 against 11-13: monsters with 1.47 times the health
   and 1.22 times the damage, with elite rosters (the Arbiter fires 5-7 great cleaves, 12 arc
   orbs and 8 whirl blades). A crude dodge overlay lifts the other dungeons but not
   Convergence (1 of 60). Whether a skilled human party clears it was not measured.
5. **Two kernel and data bugs** distort the area-damage flags (details in "Bugs"):
   - Piercing bullets remember only the last two monsters they passed through, so with three
     or more enemies overlapping, one cut hits each of them again and again (seven times its
     single-target damage). This is most of the Ninja's and Samurai's "multi-target scaling".
   - Riftreaver (the Greatsword's untiered weapon) sets one shot per swing for every
     wielder. For the Paladin (one slash) that is right; for the Death Knight (a three-blade
     cleave) it is a third of the damage. This is the Death Knight's untiered shortfall.
6. **The other flags:**

   | Class | Verdict |
   |---|---|
   | Mage | Zero untiered damage is the Staff of the Shattered Veil (out of scope here) plus a benchmark that never casts Banish |
   | Wizard | Real but overstated: sustained damage (300 s) is about 2,700-2,900, still the top single-target class but only just, and limited by mana. The 4,830 figure is a full mana bar spent in 30 s |
   | Bard | Real: the standard Ballad adds no damage to a party (it only makes shots fly farther) and Bard parties clear almost nothing. War Song is the one style that pulls its weight |
   | Summoner | Real: wisps die (79-92% of them are destroyed, not expired) and add little, so dungeon results swing widely |
   | Assassin | Controller artifact: with dodging it clears all four end bosses on every seed, among the fastest |

## How it was measured

- **Kernel, not a model.** Each fight is a real `World` stepped at 30 Hz through
  `Harness`, with the shipped content, on fixed seeds.
- **Instrumentation.** Every hit on a character is matched to the enemy attack and boss phase
  that fired it, with its damage after Defence and the bullet's age when it hit, along with
  the killing blows, the boss's deepest phase, the time the boss was in reach and the
  untouchable time.
- **Controllers.** Five were used. All except the baseline cast their abilities, drink
  potions at half health, blink away from danger and stand off an untouchable boss.

  | Name in this doc (code) | Reaction | Re-plans every | Lapses | Sees |
  |---|---|---|---|---|
  | baseline (`baseline`) | none (never dodges) | - | - | - |
  | average (`AVERAGE`) | 333 ms | 166 ms | 20% | 8 nearest bullets, 0.4 s ahead |
  | human-like (`HUMANLIKE`) | 266 ms | 100 ms | 10% | all, 0.5 s ahead |
  | skilled (`SKILLED`) | 200 ms | every tick | none | all, 0.5 s ahead |
  | perfect (`PERFECT`) | 0 ms | every tick | none | all, 0.5 s ahead |

  - **baseline** is word for word `class_bench.rs` `control`.
  - The **dodging controllers** read the bullets in flight from the volleys (a bullet's path
    is known when it is drawn). Each tick, after their reaction delay, they pick the move,
    out of standing still and 16 directions, that the predicted bullets hit least.
  - **Resident brain** (dungeons only): the kernel's own player brain, as the class benchmark
    uses. It walks, fights and drinks potions, but has no bullet dodging. A *dodge overlay*
    lays the human-like controller's dodge step over its movement; the brain still picks the
    route and the targets.
- **Builds.** Endgame: T10 max build, or the class set where the class has one, for the
  Architect fights. T10 mid build for the dungeon and damage runs, as in the benchmark.
- **Samples.** 5 seeds for the Architect alone, 3 for parties, bosses and Convergence, and 8
  shared seeds for the dungeon consistency runs. These are small samples: read 4 of 5 and 5
  of 5 as the same.

## The Architect and Convergence: each failure classified

Categories, as the directive lists them: encounter mechanics, controller limitations,
equipment deficiencies, unavoidable damage, scaling, time limits, actual balance problems.

| # | Failure | Cause | Evidence | Category | Proposed next step |
|---|---|---|---|---|---|
| A1 | Benchmark: 0 of 200 solo, 0 of 15 parties | The controller stands and shoots; it never dodges | Same kits, dodging controllers: 86 (average), 94 (human-like), 95 (skilled), 99 (perfect) of 100 solo; parties of 1, 3 and 5: human-like 5/5 each. Baseline deaths are ember-star x4 sprays in phase 2 and the phase 3 great-orb burst | Controller limitation | **Proposal:** quote the human-like row as the Architect's measured clear rate; keep the baseline only as a "no dodging" floor |
| A2 | Druid in Wolf or Bear Form: 0 of 5 at any reaction above 0 ms; dies in 3-5 s | The forms' claw reaches about two tiles (shot `claw`: speed 7, 7 ticks, radius 0.45), so the Druid fights at the boss's body, where its bullets have had no time to spread. 87-98% of the hits come from bullets under 0.2 s old, faster than any reaction | Hawk Form and no forms: 3/3 on all four end bosses. Perfect reaction (0 ms) in Wolf Form: 4/5 but at 521 s, past the 480 s enrage | Unavoidable damage at that range, so an actual balance problem in the melee forms (see Druid below) | See Druid |
| A3 | Death Knight: average 1/5, human-like 4/5, skilled 5/5; clears take 223-262 s | 2.7-tile reach: the boss is in reach only 7-13% of the fight, against 20-50% for other classes | Fastest clears: Wizard 45 s, Necromancer 55 s, Soldier 57 s, Assassin 66 s. Death Knight is the slowest, Knight and Paladin next (about 190 s) | Controller limitation for the failures; the slowness is the class's reach | Measure with a human; no change proposed for the fight |
| A4 | Party of four in Convergence's hall: stalls at 81% boss health with nobody dead (average and human-like 46-47 of 60 clear, baseline 4 of 60) | Guarded anchors placed where the party cannot reach or see them, so the boss stays invulnerable | `architect_anchors`, seed 2000 (four Rogues): two anchors 3.5 and 4.5 tiles from the boss, and no walkable open spot within 5 tiles of either has a clear shot (961 tiles searched). Seed 2001: one such anchor; seed 2002 clears in 102 s. `world.rs` `World::encounter_openings` places each add by stepping out from the boss toward its radius and stopping at the first blocked tile, with no check of reach or line of sight | Encounter mechanics (suspected bug) | **Proposal:** when placing a guarded add, keep only spots that can be walked to from the boss and that have a clear line to the boss's room; fall back to the boss's own tile. First, confirm by hand in the client that a player cannot reach them |
| A5 | Enrage (480 s) | Reached only by the Druid in Wolf Form with perfect reaction (521 s) | The slowest other clears took about 260 s (Death Knight) | Time limit, working as designed | None |
| A6 | Careless play: the average controller loses one seed each for Rogue, Witch, Ninja, Bard and Samurai | Phase 1 frost-shard x5 (fast, untelegraphed) and the phase 3 great-orb x29 burst | Human-like damage taken is led by frost-shard x5 (14,533) and phase 4 fireball x5 (10,124); the telegraphed great-orbs are rarely hit | The pinnacle working as intended | None. This is the difficulty to keep |
| C1 | Convergence with the resident brain: 0 of 60; 233 deaths, 114 before the boss hall; the boss is reached in 52 runs and left at 90% on average | Danger 20 applies to the whole trash roster: health 3,300 against 2,250 at danger 13 (`config::monster_hp`), bullet damage 115 against 94 (`config::monster_dmg`), Defence 27 against 20, with dense attacks | The same parties clear Crownless Keep 48, Dead Observatory 43 and Primordial Grove 42 of 60, in the same layout. Top killers are trash: great-cleave x3 and x5 (rift guardian, Arbiter), arc-orb x6 (convergent entity), fireball x3 (architect's hand), boulder x5 (world fragment), arc-orb x12 (Arbiter) | Scaling, plus a controller limitation (the brain does not dodge) | **Proposal:** run a dodging controller with pathfinding through Convergence before deciding; if skilled parties still die mostly to trash, look at the danger 20 trash (count or attack density), not the Architect |
| C2 | Convergence with the dodge overlay: 1 of 60 (Necromancer once) | The overlay sidesteps bullets but does not plan a route, so it is pulled into packs | The overlay lifts the other three dungeons (48, 52, 47 of 60) but not Convergence | Controller limitation (the overlay is crude) | As C1 |
| C3 | Equipment | Not a cause found: the Architect falls to T10 tiered max builds and class sets; dungeon runs used mid builds, as the benchmark did | - | Equipment: not a factor measured | **Proposal:** rerun C1 at max build with set gear |

### The Architect's attacks (measured from content)

| Phase | Attack | Bullets | Every (s) | Telegraph | Damage per bullet (after Defence 30) | Reach (tiles) |
|---|---|---|---|---|---|---|
| 1 (below 100%) | arc-orb (twice) | 18 | 2.33 | none | 85 | 13.4 |
| 1 | frost-shard | 5 | 1.47 | none | 102 | 13.0 |
| 2 (below 80%) | ember-star | 4 | 0.30 | none | 79 | 13.1 |
| 2 | great-orb | 3 | 2.67 | cone | 177 | 10.7 |
| 3 (below 60%) | great-orb | 29 | 1.67 | burst | 165 | 10.7 |
| 3 | frost-shard | 3 | 1.20 | none | 96 | 13.0 |
| 4 (below 40%) | arc-orb | 14 | 2.13 | none | 85 | 13.4 |
| 4 | fireball | 5 | 1.33 | none | 108 | 12.6 |
| 5 (below 20%) | arc-orb | 18 | 2.33 | none | 90 | 13.4 |
| 5 | ember-star | 4 | 0.30 | none | 79 | 13.1 |
| 5 | great-orb | 5 | 2.00 | wide cone | 177 | 10.7 |

79,200 health, Defence 27. At 80% it calls four dimensional anchors (11,220 health each,
times the party's health percent in a dungeon) that make it invulnerable while they live.
Phase 3 opens with a 20 s guard, and it enrages at 480 s.

### The Architect alone (endgame build, 5 seeds a class, 600 s limit)

| Controller | Cleared | Mean clear (s) | Classes that missed a seed |
|---|---|---|---|
| baseline | 0/200 (two kits a class) | - | all |
| average | 86/100 | 100 | Druid 0/5, Death Knight 1/5, one seed each for Rogue, Witch, Ninja, Bard, Samurai |
| human-like | 94/100 | 115 | Druid 0/5, Death Knight 4/5 |
| skilled | 95/100 | 108 | Druid 0/5 |
| perfect | 99/100 | 129 | Druid 4/5 (at 521 s) |

## The eight class flags

| Class | Flag | Cause | Evidence | Category | Artifact, bug or real | Proposed next step |
|---|---|---|---|---|---|---|
| Druid | Survivability and transformation | Wolf Form (the default) and Bear Form turn a 9.6-tile wand into a claw of about 2 tiles on a leather character (970-1,035 health, Defence 39-42). At that range end-game bullets land before anyone can react | **Architect:** forms 0/5 at every human reaction; Hawk and no forms 3/3 on all four end bosses. **Bear Form** alone: Fallen King 3/3, others 0-2/3. **Dungeons** (parties of four, resident brain, 8 seeds, the three end dungeons): Wolf 0/24, Bear 0/24, Hawk 23/24, Serpent 12/24, no forms 11/24; Archer 16/24 on the same worlds | Actual balance problem (form design), with unavoidable damage at claw range | Real | **Proposal:** give the melee forms a way to live at claw range (much higher Defence or damage reduction while in form, or a longer claw), or make Hawk the default form. The forms are the Druid's identity ("Druid" reference role), so fix the forms rather than the wand |
| Bard | Survivability and total party contribution | The standard Ballad makes allies Inspired, which only lengthens their shots (`status::far`, +2 range steps). It adds no damage. The Bard's own bow does 790 DPS against the Archer's 1,134. Its robe gives Defence 32 | **Party of Knight, Archer and Wizard plus a fourth**, boss-sized dummy, 60 s: Bard with Ballad adds 778 (its own damage 782, so −4 from the song); Song of Vigor 778; Discord 1,091 (its own 1,097); War Song 1,900 (its own 962, so +938 from Berserk on the others); Archer 1,406; Rogue 1,743; Priest 1,203; Paladin with Mend 2,648. **Dungeons**: Ballad 0/24, Vigor 3/24, War Song 1/24, Discord 7/24, not cast 0/24; Archer 16/24. **Bosses alone (dodging)**: every style clears all four except Song of Vigor on the Fallen King (1/3) | Actual balance problem (support value and survival) | Real | **Proposal:** make the default song a damage or survival buff (War Song shows that Berserk on three allies is worth about one extra damage dealer), or give Ballad a damage share. Do not chase identical DPS: a Bard should be judged on party damage added, as in this table |
| Mage | Zero damage in the untiered benchmark | (1) The untiered Staff of the Shattered Veil's wave bolts pass around a lone small target (out of scope here: another workstream). (2) The benchmark never casts Banish, because Banish puts the target in Stasis, which makes it untouchable | **Untiered kit, small dummy, 60 s:** 0 DPS without Banish; 577 with Banish (Eye of Nowhere procs), the target untouchable 21 s of 60. **Same kit with the T10 tiered staff:** 1,339 without, 1,589 with. **Untiered staff on a boss-sized dummy:** 1,248 / 1,523. **Tiered Mage with Banish:** 1,337 against 1,339 without, so standard Banish adds nothing to single-target damage (Stasis takes back what the ring gives). Styles: Stillness 2,165, Slow Time 2,043, Curse 3,307 | Equipment deficiency (the staff) plus a measurement artifact (Banish skipped) | Artifact and out-of-scope item; Banish's zero is a design trait | **Proposal:** in the benchmark, report the Mage's untiered kit with the tiered staff alongside it, and cast Banish where the target is a group. The Mage's role ("Mystic", control) is crowd control: Banish is a control tool, not damage, by design |
| Summoner | Consistency of dungeon completion | Wisps are fragile and add little. On average 2.6-3.5 are alive across a party of four (under one per Summoner out of three) and 79-92% are destroyed rather than timing out. So the class rests mostly on its wand, which alone clears 3 of 24 | **8 shared seeds, the three end dungeons:** Summon 6/24, Swarm 8/24, Guardian 11/24 (7/8 in the observatory, 1/8 in the grove), Hunger 9/24; ability never cast 3/24; Sorcerer 24/24 and Necromancer 24/24 on the same worlds (Sorcerer without its ability: 4/24). With the dodge overlay: Summon 10/24. **Bosses alone (dodging):** every style clears every boss | Actual balance problem (minion survival in trash fights), with a controller part (the brain does not keep wisps out of fire) | Real | **Proposal:** measure what kills wisps and how much damage they deal (not instrumented here), then look at wisp health or the cap of three. The Summoner role is "the minions fight", and today they do not last |
| Assassin | Performance in endgame encounters | The benchmark controller does not dodge. The Assassin has 5.6-tile daggers and leather armour, so it stands where bullets are dense | **Dodging (average and human-like), 3 seeds:** 3/3 on all four end bosses (Architect 64 s, Fallen King 13 s, Last Astronomer 16 s, First Beast 10 s); Architect alone 5/5 at every dodging skill (66 s). **Dungeons (brain):** 3/3 in the three end dungeons. Sustained single target: 2,645 (300 s), third of all | Controller limitation | Artifact | None. Its role (burst damage plus Poison) holds |
| Death Knight | Untiered underperformance | Riftreaver's pattern sets one shot per swing (`items.json` greatsword-riftreaver `pattern.shots: 1`, applied by `item::fire_spec`). The pattern replaces the wielder's shot count, but the damage and rate stay the class's. The Death Knight's Greatsword is a three-blade cleave at 22-32 a blade and 75% rate, so Riftreaver keeps one blade; the Paladin's is one 34-50 slash, so for it nothing is lost | **Weapon only, one dummy / five, 30 s:** Death Knight with Endbringer 1,912 / 6,358, with Riftreaver 644 / 4,491 (34% on one target); Paladin with Endbringer 1,220 / 1,228, with Riftreaver 1,242 / 8,644. `gameplay.md` measured Riftreaver only in the Paladin's hands. **Architect:** slow (A3) but clears | Bug (data and kernel: one pattern for two classes with different shot counts) | Bug | **Proposal:** see Bug B2 |
| Wizard | Sustained single-target damage | Arcane Burst rings at the cursor, so all 14 sparks hit the aimed target (5,782 a cast), and 30 s is short enough to spend a full mana bar | **One dummy, T10 mid build:** 30 s 4,830; 300 s 2,921; last 30 s of 300: 2,705; weapon only 1,379; ability 53% of damage; 80 casts; mana at the end 16 of 398. Next: Assassin 2,645 / 2,652, Necromancer 2,603 / 2,586, Soldier 2,366 / 2,109. Five dummies: 5,782 a cast, the same as one (a single-target nuke) | Time limit of the benchmark window; the sustained lead is real but small | Real, but the benchmark overstates it by 1.65 times | **Proposal:** quote 300 s sustained damage in `class-benchmarks.md`. A small lead fits a fragile robe caster whose Arcane Burst only hits one target; no change suggested before a human check |
| Ninja, Samurai | Multi-target scaling | Bug B1: a piercing cut re-hits overlapping enemies once three or more overlap it. With enemies spread out, a single cut that passes through gives only modest area damage | **Weapon only, 30 s** (ratio to one dummy): Ninja: one 2,135; five at gap 0.6 14,926 (7.0); gap 1.2 6,391 (3.0); gap 2.0 2,135 (1.0); stacked 2: 2.00, stacked 3: 7.00, stacked 5: 7.00. Samurai: 1,573; 10,989 (7.0); 4,704; 1,573; stacked 3: 6.99. The same signature for Death Knight (stacked 3: 4.99), Archer and Bard (3.99). Non-piercing weapons (Sorcerer, Rogue, Knight): 1.00 | Bug | Bug (inflates the flag) | **Proposal:** fix Bug B1, then measure again at realistic spacing; any remaining scaling is a pass-through melee cut doing what it says |

### Role fit (docs/gameplay.md)

- **Druid** ("Druid" role, forms are its ability): the forms are the problem, not the class
  shell. Hawk Form already works.
- **Bard** ("two piercing arrows", songs for allies): support whose default song adds no
  damage.
- **Mage** ("Mystic": Banish, Stasis 3 s): control by design. Its single-target zero is not
  its role failing.
- **Summoner** (a wisp that follows and fights, three at most): the role depends on minions
  that do not survive.
- **Assassin** (Poison burst): performs.
- **Death Knight** (greatsword cleave that passes through): loses the cleave with the
  untiered weapon.
- **Wizard** (Arcane Burst ring at the cursor): a single-target nuke, which explains the
  front-loaded number.
- **Ninja and Samurai** (a cut that passes through): the pass-through is intended; the
  re-hits are not.

## Bugs found

B1 and B2 were fixed and B3 was tested and refuted on branch `bal/equipment` (S37,
2026-12-15); the status line under each bug says what changed. The rest of this section is
the investigation as written.

### B1. Piercing bullets re-hit monsters when three or more overlap

- **Where:**
  - `crates/kernel/src/world.rs`, `Volley::pierced` (line 940), declared as
    `[u32; 6]`, "the last two monsters each of the first three bullets passed through".
  - The player-volley hit loop in `World::step`, the branch where a player's bullet meets
    monsters (lines 3355-3373):

    ```rust
    let pierce = v.flags & V_PIERCE != 0 && b < 3 && !chained;
    let slot = 2 * b as usize % 6;
    let skip = if pierce { (pierced[slot], pierced[slot + 1]) } else { (NONE, NONE) };
    ...
    (pierced[slot], pierced[slot + 1]) = (hit, pierced[slot]);
    ```

- **What happens:** a bullet hits at most one monster a tick and skips only the last two it
  hit. With monsters A, B and C all under it, it hits A, B, C, A, B, C... once a tick for its
  whole life.
- **Size:**
  - Ninja: three stacked dummies take 7.00 times one dummy's damage. With two they take 2.00
    (correct).
  - Five dummies 0.6 tiles apart: Ninja 7.0 times, Samurai 7.0, Crownbreaker about 9 times
    (Warrior and Knight), Riftreaver 7 times (Paladin).
- **Also:** only a volley's first three bullets pierce (`b < 3`). A fourth or later bullet
  of a piercing volley stops on its first hit. This may be intended, but it is undocumented.
- **Proposal (not applied):** remember every monster a piercing bullet has struck, as the
  chain path already does with `v.pierced.contains(&id)`. For example, give each piercing
  bullet its own small set and stop it from piercing further once the set is full, instead of
  rotating. The player-side `Character::pierced_by` already keeps 16
  (`config::PIERCE_MEMORY`), so the same idea works here. After the fix, rerun the area rows
  of `class_bench` and `class_flags_damage`.
- **Status: fixed (S37, 2026-12-15).** Each monster now remembers the last 8 piercing
  bullets that struck it (`Monster::struck_by`, `config::MON_PIERCE_MEMORY`), keyed by
  volley, shot and bullet (`Volley::bullet_key`), so a bullet strikes each monster once
  however many overlap. Every bullet of a piercing volley now pierces (the `b < 3` limit is
  gone). Chaining shots keep `Volley::pierced`. Measured (`equipment_fixes.rs`
  `piercing_strikes_each_stacked_enemy_once`): Ninja, Samurai and Death Knight against 2, 3
  and 5 stacked dummies do 0.94-1.00 times one dummy's damage per dummy (was 7.00 for three).
  An Archer's five-arrow Shattered Sky with the Piercing enchantment: one dummy 1,415, three
  stacked 4,219 (`every_bullet_of_a_piercing_volley_pierces`).

### B2. A shared-family untiered weapon pattern ignores the wielder's shot count

- **Where:**
  - `crates/shared/src/item.rs` `fire_spec` (lines 2621-2639): `shots` comes from the
    pattern, `p.and_then(|p| p.shots).unwrap_or(w.shots)`, while the damage range and the
    rate still come from the class's own weapon, `class::wielded`.
  - `content/items.json` line 157, `greatsword-riftreaver` (def 165):
    `"pattern": {"shot": "ut-rift-cleave", "shots": 1, ..., "damage_pct": 110}`.
- **What happens:** the Death Knight's three 22-32 blades become one. Riftreaver does 34% of
  Endbringer's single-target damage in its hands, and 102% in the Paladin's.
- **Proposal (not applied), either of:**
  - Scale `dmg_pct` by the wielder's shots over the pattern's shots when a pattern lowers
    the count.
  - Let a pattern name its shots per class.

  Check the other shared families' untiered patterns (Dagger, Staff, Wand, Bow, Katana,
  Sword) for the same mismatch.
- **Status: fixed (S37, 2026-12-15),** the first proposal. When a pattern lowers the shot
  count, `item::fire_spec` scales the pattern's damage by the wielder's shots over the larger
  of the pattern's shots and the fewest shots any playable class that can wear the item fires
  (`item::fewest_shots`), so the item's damage stays its own in the class it was measured on.
  Riftreaver: 330% a blade for the Death Knight (and Warrior, Samurai), 110% for the Paladin
  as before. Pistol Paradox (Sheriff 2 to 1) keeps its 170%: every class that wears it fires
  at least two. No other shared untiered pattern lowers the count. Measured
  (`riftreaver_damage_in_each_hand`, one dummy, T10 kit): Death Knight T10 greatsword 1,701,
  Riftreaver 1,857 (109%, was 34%); Paladin 1,168 and 1,216 (104%).

### B3 (suspected). Guarded boss adds can be placed out of reach

- **Where:** `crates/kernel/src/world.rs`, `World::encounter_openings` (lines 3550-3582).
  Lines 3561-3568 step each add out from the boss and stop at the first blocked tile.
- **What happens:** the placement never checks that the spot can be walked to, or that it has
  a line to the boss's room. For the Architect's dimensional anchors, which make the boss
  invulnerable, an anchor behind a pillar can stall the fight. This is measured as A4. It is
  not yet confirmed by a human in the client.
- **Proposal (not applied):** for guarded adds, accept a spot only if
  `Terrain::line_open(boss, spot, r, true)` holds, or a short walk check from the boss
  succeeds; otherwise use the last spot that passed, or the boss's own tile.
- **Status: refuted, not changed (S37, 2026-12-15).** `equipment_fixes.rs`
  `architect_anchors_can_be_reached_and_hit` spawns the Architect on 12 seeds, finds for
  each of the 48 anchors the nearest walkable tile within 5 tiles with a clear shot (no
  boss or anchor body in the line), puts a Wizard there and fires: every anchor took damage.
  The fewest shootable tiles within 6 tiles of an anchor was 30 (median 84). One anchor a seed
  usually stands against the hall wall 4.5 tiles out, still on open floor. The investigation's
  "no spot" came from requiring a 0.4-tile walking line to the anchor's centre; the stalls in
  A4 are the scripted controller (it backs off 7 tiles), not placement.

## What could not be measured

- **No humans.** All controllers are scripted. The dodging controllers see the bullets from
  the volleys, not the screen. Their reaction times stand in for a human, but nothing
  validates them against real play.
- **No skilled controller in full dungeons.** The resident brain does no pathfinding around
  bullets, and the dodge overlay is crude. So Convergence's clear rate for a skilled party is
  unknown (C1, C2).
- **Anchor reach is unconfirmed for a human** (B3; the S37 test above shows every anchor
  can be shot from open floor, still not by a human). The test checks open tiles within 5
  tiles with a breadth-first walk and line of sight. It does not check whether the
  character's radius fits through gaps.
- **Not instrumented:**
  - Wisp damage dealt.
  - What kills wisps.
  - Where Banish's sparks go, beyond the net figures.
  - The exact Druid form uptime.
- **Kernel quirks in the open:** in the open world, monster health percent is reset to the
  realm's each update, so dummy and arena runs hold party health by hand each tick
  (`run_fight`'s `hold_pct`), as `class_bench` does.
- **Staff of the Shattered Veil** was skipped, as directed (another workstream).
- **Small samples:** 3-8 seeds per row. Single-seed differences are noise.

## Running it

Every measurement is an `#[ignore]` test in `crates/kernel/tests/combat_investigation.rs`;
each stays under about 15 minutes on two cores:

```
cargo test --release -p lw-kernel --features investigation --test combat_investigation <name> -- --ignored --nocapture
```

| Test | What |
|---|---|
| `probe` | Kits, bosses, dungeon layouts, the Architect's attack table |
| `architect_solo` | 20 classes, 5 seeds, all controllers |
| `architect_party` | Parties of 1, 3, 5 |
| `architect_arena` | Four of a class in Convergence's boss hall |
| `architect_anchors` | Anchor positions, line of sight and reach (`LOTL_INV_CLASSES` picks classes) |
| `convergence_brain`, `convergence_brain_dodge` | Four T10 dungeons, resident brain, with and without the dodge overlay |
| `class_flags_damage` | Wizard, Mage, greatswords, bows, area damage |
| `bard_party` | Party damage added by a fourth member |
| `class_bosses` | Druid, Bard, Summoner, Assassin, Death Knight and others against the four end bosses, with dodging |
| `summoner_dungeons`, `druid_bard_dungeons` | Dungeon consistency by style, 8 shared seeds |
| `encounters_s53` | S53: Convergence and Demon Pit, standard parties, brain with and without dodges, by enemy ([benchmark-method-and-encounters.md](benchmark-method-and-encounters.md)) |

Since S53 the skilled controller's `Skill`, bullet tracks, `move_danger` and `dodge` live in
`tests/bench_dodge/` (moved unchanged), shared with `class_bench.rs`.

- **Output:** each test prints its tables and writes a CSV to `LOTL_INV_OUT` (default
  `target/combat-investigation`).
- **Settings:** `LOTL_INV_THREADS` (default 2) sets the worker threads, and `LOTL_INV_CLASSES`
  (comma-separated class ids) limits the classes.
- **Default tests:** two fast tests run by default. They pin the hit attribution, the repeat
  of a fight, and that the skilled controller dodges.
