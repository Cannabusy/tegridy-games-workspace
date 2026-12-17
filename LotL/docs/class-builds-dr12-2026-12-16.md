# DR-12: three endgame builds per class, measured (2026-12-16)

Directive: DR-12 / CD-06, register CLASS-004 (Austin 2026-12-14: balance each class set on its
own for endgame, three builds per class at least; never homogenize). **Measurement only:
nothing changed.** Run after the piercing re-hit fix (STAB-013), with the DR-12 candidates off.

Builds (as `builds.rs` writes them down): (1) **damage**: tier 10 weapon, ability and armour,
standard ability, attack ring (Mythril), every elixir; (2) the **class set** (its four Untiered
pieces); (3) **another family**: the class's second weapon family at T10, ability style 1 and a
shared set (picked in turn from the twelve shared sets). Measured per build: health, Defence,
Speed, whether the ability controls (stun or a status on enemies), damage on one boss-sized
dummy and on five clustered dummies (60 s, ability used), mana a second, bosses alone (the four
end bosses x 3 seeds, human-like controller, 600 s), health lost a second alive in those fights,
four of the build through the three end dungeons (8 worlds each, resident brain) and the build
with Knight, Priest and Archer. `combat_investigation.rs` `dr12_builds`, 712 s on 4 threads; CSV
`dr12_builds.csv` (project files `dr12/`).

| Class | Build | Health | Def | Speed | Control | One target | Five targets | Mana/s | Bosses alone | Lost/s alive | Four of it, end dungeons | With Knight, Priest, Archer |
|---|---|---:|---:|---:|---|---:|---:|---:|---|---:|---|---|
| Rogue | damage: T10, attack ring | 720 | 41 | 68 | - | 2592 | 2592 | 8.0 | 12/12 | 2 | 18/24 | 20/24 |
|  | class set | 720 | 41 | 56 | - | 2708 | 2708 | 8.0 | 12/12 | 2 | 18/24 | 21/24 |
|  | T10 Crossbow, Ambush, Riftwalker | 720 | 38 | 56 | - | 1723 | 5157 | 8.7 | 10/12 | 0 | 14/24 | 22/24 |
| Wizard | damage: T10, attack ring | 667 | 35 | 74 | - | 5120 | 5120 | 16.3 | 12/12 | 0 | 24/24 | 23/24 |
|  | class set | 667 | 33 | 74 | - | 5804 | 5804 | 19.8 | 12/12 | 0 | 24/24 | 23/24 |
|  | T10 Wand, Frost Burst, Bloodbound | 667 | 33 | 73 | Slowed | 4148 | 4148 | 16.3 | 12/12 | 0 | 24/24 | 21/24 |
| Priest | damage: T10, attack ring | 667 | 35 | 82 | - | 1758 | 1758 | 11.5 | 11/12 | 0 | 22/24 | 19/24 |
|  | class set | 847 | 33 | 70 | - | 1345 | 1345 | 11.7 | 10/12 | 0 | 24/24 | 23/24 |
|  | T10 Staff, Grace, Prospector | 667 | 33 | 70 | - | 1672 | 1672 | 0.0 | 10/12 | 0 | 14/24 | 20/24 |
| Warrior | damage: T10, attack ring | 947 | 52 | 88 | - | 3052 | 3052 | 8.7 | 12/12 | 10 | 22/24 | 22/24 |
|  | class set | 1147 | 52 | 90 | - | 2887 | 2887 | 8.7 | 12/12 | 8 | 23/24 | 23/24 |
|  | T10 Axe, Fury, Survivor | 1027 | 58 | 76 | - | 2346 | 4677 | 10.0 | 12/12 | 18 | 20/24 | 23/24 |
| Assassin | damage: T10, attack ring | 710 | 41 | 83 | Poisoned | 4022 | 4022 | 12.2 | 12/12 | 3 | 23/24 | 23/24 |
|  | class set | 770 | 38 | 75 | Poisoned | 3740 | 3947 | 14.6 | 12/12 | 2 | 23/24 | 23/24 |
|  | T10 Katana, Venom, Nullguard | 850 | 45 | 71 | Bleeding | 4083 | 9755 | 12.5 | 12/12 | 6 | 24/24 | 24/24 |
| Necromancer | damage: T10, attack ring | 667 | 35 | 89 | - | 4394 | 4394 | 18.5 | 12/12 | 0 | 24/24 | 23/24 |
|  | class set | 747 | 33 | 77 | - | 3818 | 3818 | 19.8 | 12/12 | 1 | 24/24 | 22/24 |
|  | T10 Scythe, Dread, Astral Conductor | 667 | 33 | 77 | Cursed | 5847 | 9335 | 15.8 | 12/12 | 1 | 24/24 | 22/24 |
| Mage | damage: T10, attack ring | 667 | 35 | 73 | Stasis | 2031 | 2031 | 0.0 | 12/12 | 0 | 9/24 | 23/24 |
|  | class set | 727 | 34 | 64 | Stasis | 1731 | 1731 | 0.0 | 12/12 | 0 | 6/24 | 20/24 |
|  | T10 Wand, Stillness, Iron Vanguard | 947 | 49 | 61 | Time Locked | 2534 | 2534 | 13.2 | 12/12 | 0 | 23/24 | 22/24 |
| Witch | damage: T10, attack ring | 710 | 41 | 83 | - | 3012 | 3012 | 12.2 | 12/12 | 4 | 19/24 | 23/24 |
|  | class set | 790 | 38 | 74 | - | 2449 | 2449 | 14.0 | 12/12 | 5 | 18/24 | 22/24 |
|  | T10 Wand, Shadow Step, Wild Hunt | 710 | 38 | 80 | - | 3250 | 3246 | 8.7 | 12/12 | 1 | 22/24 | 22/24 |
| Sorcerer | damage: T10, attack ring | 667 | 35 | 88 | - | 2461 | 3470 | 16.3 | 12/12 | 1 | 18/24 | 22/24 |
|  | class set | 667 | 33 | 86 | - | 2558 | 3782 | 17.5 | 12/12 | 0 | 22/24 | 22/24 |
|  | T10 Staff, Storm, Soulbound | 667 | 33 | 76 | - | 4073 | 4073 | 20.8 | 12/12 | 0 | 11/24 | 22/24 |
| Ninja | damage: T10, attack ring | 794 | 44 | 86 | - | 3719 | 11139 | 10.3 | 12/12 | 7 | 22/24 | 23/24 |
|  | class set | 854 | 41 | 85 | - | 3923 | 10489 | 10.3 | 12/12 | 8 | 21/24 | 24/24 |
|  | T10 Dagger, Shadow Stars, Revenant | 794 | 41 | 89 | - | 3789 | 5315 | 13.9 | 12/12 | 1 | 24/24 | 22/24 |
| Bard | damage: T10, attack ring | 710 | 35 | 67 | - | 1237 | 3700 | 7.0 | 12/12 | 1 | 0/24 | 22/24 |
|  | class set | 710 | 33 | 55 | - | 1193 | 3569 | 7.0 | 12/12 | 1 | 1/24 | 21/24 |
|  | T10 Crossbow, Song of Vigor, Mechanist | 710 | 37 | 55 | - | 1483 | 4448 | 0.0 | 11/12 | 0 | 20/24 | 23/24 |
| Summoner | damage: T10, attack ring | 667 | 35 | 70 | - | 2253 | 2253 | 18.5 | 12/12 | 1 | 9/24 | 21/24 |
|  | class set | 727 | 35 | 58 | - | 2493 | 2493 | 19.8 | 12/12 | 0 | 14/24 | 21/24 |
|  | T10 Staff, Swarm, Alchemist | 667 | 49 | 63 | - | 3026 | 3026 | 16.9 | 12/12 | 0 | 17/24 | 18/24 |
| Samurai | damage: T10, attack ring | 913 | 51 | 78 | Exposed | 3162 | 9460 | 10.0 | 12/12 | 9 | 23/24 | 23/24 |
|  | class set | 973 | 47 | 79 | Exposed | 3051 | 8941 | 10.0 | 12/12 | 10 | 22/24 | 23/24 |
|  | T10 Greatsword, Gale, Riftwalker | 893 | 47 | 66 | - | 2630 | 4378 | 7.5 | 7/12 | 66 | 2/24 | 21/24 |
| Druid | damage: T10, attack ring | 715 | 42 | 72 | - | 2281 | 2277 | 4.7 | 0/12 | 129 | 0/24 | 19/24 |
|  | class set | 935 | 42 | 60 | - | 1675 | 1672 | 4.7 | 2/12 | 136 | 0/24 | 18/24 |
|  | T10 Staff, Bear Form, Bloodbound | 715 | 39 | 71 | - | 3181 | 3175 | 4.7 | 7/12 | 96 | 0/24 | 17/24 |
| Soldier | damage: T10, attack ring | 711 | 44 | 82 | - | 4082 | 4082 | 12.8 | 12/12 | 0 | 15/24 | 20/24 |
|  | class set | 921 | 45 | 80 | - | 4318 | 4337 | 12.8 | 12/12 | 1 | 24/24 | 22/24 |
|  | T10 Shotgun, Cluster Bomb, Prospector | 711 | 41 | 70 | - | 3769 | 4297 | 12.6 | 11/12 | 22 | 0/24 | 23/24 |
| Sheriff | damage: T10, attack ring | 676 | 42 | 83 | - | 3504 | 3501 | 13.0 | 12/12 | 0 | 18/24 | 23/24 |
|  | class set | 676 | 40 | 75 | - | 4086 | 4086 | 13.4 | 12/12 | 0 | 23/24 | 20/24 |
|  | T10 Rifle, Execution, Survivor | 776 | 49 | 71 | Exposed | 2152 | 2149 | 12.8 | 12/12 | 0 | 23/24 | 23/24 |
| Archer | damage: T10, attack ring | 676 | 42 | 87 | Paralyzed | 1984 | 5944 | 10.0 | 12/12 | 0 | 15/24 | 23/24 |
|  | class set | 676 | 39 | 83 | Paralyzed | 1892 | 5470 | 10.5 | 12/12 | 1 | 16/24 | 23/24 |
|  | T10 Crossbow, Volley, Nullguard | 816 | 46 | 75 | - | 1944 | 5833 | 9.9 | 12/12 | 0 | 24/24 | 23/24 |
| Knight | damage: T10, attack ring | 942 | 67 | 64 | stun | 2702 | 2702 | 10.9 | 12/12 | 6 | 23/24 | 24/24 |
|  | class set | 1182 | 79 | 52 | stun | 2309 | 2309 | 10.9 | 12/12 | 4 | 24/24 | 24/24 |
|  | T10 Hammer, Bulwark, Astral Conductor | 922 | 63 | 52 | - | 1567 | 1560 | 6.0 | 12/12 | 23 | 24/24 | 23/24 |
| Paladin | damage: T10, attack ring | 811 | 52 | 65 | - | 2391 | 2391 | 8.8 | 12/12 | 9 | 23/24 | 23/24 |
|  | class set | 871 | 59 | 56 | - | 2186 | 2186 | 8.8 | 12/12 | 7 | 23/24 | 23/24 |
|  | T10 Sword, Valor, Iron Vanguard | 1071 | 64 | 53 | - | 2278 | 2272 | 10.0 | 12/12 | 6 | 24/24 | 20/24 |
| Death Knight | damage: T10, attack ring | 952 | 51 | 84 | Cursed | 4022 | 6091 | 10.4 | 11/12 | 23 | 24/24 | 23/24 |
|  | class set | 1032 | 50 | 83 | Cursed | 3580 | 5458 | 10.4 | 12/12 | 14 | 23/24 | 22/24 |
|  | T10 Scythe, Dread, Wild Hunt | 932 | 47 | 81 | Weak | 2258 | 6349 | 10.4 | 12/12 | 2 | 24/24 | 23/24 |

## Findings

Most classes have three builds that each win somewhere (one target, five targets, survival or
control), and no class is carried by one build only. Mechanical flags (a build that does less
damage on one and five targets than another of its class and survives no better) and weak
spots:

- Necromancer, class set: dominated by another build of its class (less damage on one and five, no better survival)
- Mage, class set: dominated by another build of its class (less damage on one and five, no better survival)
- Samurai, T10 Greatsword, Gale, Riftwalker: bosses 7/12
- Druid, damage: T10, attack ring: bosses 0/12
- Druid, class set: bosses 2/12; dominated by another build of its class (less damage on one and five, no better survival)
- Druid, T10 Staff, Bear Form, Bloodbound: bosses 7/12
- Knight, T10 Hammer, Bulwark, Astral Conductor: dominated by another build of its class (less damage on one and five, no better survival)
- **Druid**: every live build is weak alone against bosses (0-7/12) and four Druids clear 0/24,
  because the standard Charm is Wolf Form (see class-druid-bard-dr12: the melee forms). The
  `druid_forms_c` candidate is the proposed fix; the Bear build here (7/12) is the best live one.
- **Bard**: the two bow builds clear 0-1/24 as four Bards; the crossbow + Song of Vigor build
  20/24. The Bard's weakness alone is its bow and its default song, not the class shell.
- **Mage**: tiered and set builds 9/24 and 6/24 as four Mages (Stasis on the target slows the
  party), the third build 23/24.
- **Samurai third build** (Greatsword, Gale, Riftwalker): 7/12 bosses, 66 lost a second. Gale
  is a dash-and-return; the scripted controller dashes into the boss with it. Likely partly the
  controller; needs a look before any conclusion.
- **Soldier third build** (Shotgun, Cluster Bomb, Prospector): 0/24 as four, 22 lost a second:
  the shotgun's short reach.
- **Summoner**: 9-17/24 as four (minions die; combat-investigation.md).
- Highest single-target builds: Wizard class set 5,804, Necromancer Scythe + Dread 5,847.
  Highest area: Ninja 11,139, Assassin Katana + Venom 9,755, Necromancer 9,335, Samurai 9,460.

## Limits

- The third build's shared set is picked in turn, not chosen for the class: some are gathering
  sets (Prospector, Alchemist) that are not combat builds. A designed third build per class
  (with Austin's or the reviewer's picks) would be the better yardstick.
- Scripted controllers; "four of it" is a stress test, not a normal party; 3 boss seeds and 8
  dungeon worlds per row.
- No change proposed here beyond the Druid and Bard candidates; the flags above are for the
  reviewer and the next gameplay batch.


## 2026-12-17: 60 builds with designed third builds and the route controller (CLASS-004)

Austin 2026-12-17 asked for at least three meaningful endgame builds per class (60), assessed on
single target, area, survival, mobility, control, group utility, resource use, equipment
interactions, solo and group play, with no new equipment. Two changes from the 2026-12-16 run:

- **The third build is designed**, not a shared set picked in turn: each class gets a role its
  damage and set builds do not cover, from its own weapon families, ability styles and the
  shared 2-piece sets (`designed_third` in `combat_investigation.rs`).
- **Dungeons are played with the route controller** (DUNG-002), human-like dodge, and include
  Convergence: the four end dungeons, 5 worlds each, as four of the build and with Knight,
  Priest and Archer (20 runs each). Bosses alone and the dummies are as before. Pierce fix in;
  every candidate off (Bear Daze was off in this run). `dr12_builds_route` (590 s, 4 threads),
  `dr12_build_mobility`; CSV `/mnt/project-files/dr12/dr12_builds_route.csv`.

| Class | Build | Health | Def | Speed | Control | One target | Five targets | Mana/s | Bosses alone | Lost/s | Four of it (Convergence) | With Knight, Priest, Archer (Convergence) |
|---|---|---:|---:|---:|---|---:|---:|---:|---|---:|---|---|
| Rogue | damage: T10, attack ring | 720 | 41 | 68 | - | 2592 | 2592 | 7.97 | 12/12 | 2.2 | 12/20 (0/5) | 20/20 (5/5) |
|  | class set | 720 | 41 | 56 | - | 2708 | 2708 | 7.97 | 12/12 | 1.6 | 13/20 (1/5) | 20/20 (5/5) |
|  | ranged control: T10 Crossbow, Smoke Bomb, Wild Hunt | 720 | 38 | 65 | Slowed | 1922 | 5422 | 10.50 | 12/12 | 0.3 | 17/20 (4/5) | 19/20 (5/5) |
| Wizard | damage: T10, attack ring | 667 | 35 | 74 | - | 5120 | 5120 | 16.33 | 12/12 | 0.0 | 20/20 (5/5) | 19/20 (5/5) |
|  | class set | 667 | 33 | 74 | - | 5804 | 5804 | 19.83 | 12/12 | 0.3 | 20/20 (5/5) | 19/20 (5/5) |
|  | control caster: T10 Wand, Frost Burst, Astral Conductor | 667 | 33 | 62 | Slowed | 5266 | 5266 | 16.80 | 12/12 | 0.2 | 19/20 (5/5) | 19/20 (5/5) |
| Priest | damage: T10, attack ring | 667 | 35 | 82 | - | 1758 | 1758 | 11.53 | 11/12 | 0.1 | 19/20 (5/5) | 20/20 (5/5) |
|  | class set | 847 | 33 | 70 | - | 1345 | 1345 | 11.67 | 10/12 | 0.0 | 18/20 (4/5) | 18/20 (5/5) |
|  | battle priest: T10 Staff, Judgment, Revenant | 667 | 33 | 85 | Weak | 4443 | 4436 | 19.25 | 12/12 | 0.2 | 18/20 (5/5) | 20/20 (5/5) |
| Warrior | damage: T10, attack ring | 947 | 52 | 88 | - | 3052 | 3052 | 8.70 | 12/12 | 9.5 | 20/20 (5/5) | 19/20 (5/5) |
|  | class set | 1147 | 52 | 90 | - | 2887 | 2887 | 8.70 | 12/12 | 8.5 | 20/20 (5/5) | 20/20 (5/5) |
|  | bulwark: T10 Axe, Iron Will, Iron Vanguard | 1207 | 64 | 76 | - | 1994 | 3976 | 8.70 | 12/12 | 8.7 | 19/20 (4/5) | 19/20 (5/5) |
| Assassin | damage: T10, attack ring | 710 | 41 | 83 | Poisoned | 4022 | 4022 | 12.25 | 12/12 | 2.6 | 20/20 (5/5) | 19/20 (4/5) |
|  | class set | 770 | 38 | 75 | Poisoned | 3740 | 3947 | 14.58 | 12/12 | 2.3 | 18/20 (5/5) | 19/20 (5/5) |
|  | paralyser: T10 Katana, Nerve Toxin, Riftwalker | 710 | 38 | 71 | Paralyzed | 3458 | 9316 | 14.00 | 12/12 | 7.4 | 19/20 (5/5) | 19/20 (4/5) |
| Necromancer | damage: T10, attack ring | 667 | 35 | 89 | - | 4394 | 4394 | 18.53 | 12/12 | 0.2 | 20/20 (5/5) | 19/20 (5/5) |
|  | class set | 747 | 33 | 77 | - | 3818 | 3818 | 19.78 | 12/12 | 0.6 | 17/20 (5/5) | 20/20 (5/5) |
|  | blood sustain: T10 Scythe, Blood Rite, Survivor | 767 | 43 | 77 | - | 1748 | 5236 | 0.00 | 12/12 | 1.6 | 19/20 (5/5) | 20/20 (5/5) |
| Mage | damage: T10, attack ring | 667 | 35 | 73 | Stasis | 2031 | 2031 | 0.00 | 12/12 | 0.3 | 16/20 (5/5) | 19/20 (5/5) |
|  | class set | 727 | 34 | 64 | Stasis | 1731 | 1731 | 0.00 | 12/12 | 0.0 | 17/20 (5/5) | 19/20 (4/5) |
|  | time weaver: T10 Wand, Slow Time, Soulbound | 667 | 33 | 61 | Temporal Slow | 2630 | 2630 | 11.67 | 12/12 | 0.4 | 16/20 (5/5) | 19/20 (5/5) |
| Witch | damage: T10, attack ring | 710 | 41 | 83 | - | 3012 | 3012 | 12.25 | 12/12 | 4.2 | 15/20 (2/5) | 20/20 (5/5) |
|  | class set | 790 | 38 | 74 | - | 2449 | 2449 | 14.00 | 12/12 | 5.1 | 12/20 (1/5) | 19/20 (5/5) |
|  | trickster: T10 Wand, Trick, Bloodbound | 710 | 38 | 82 + 6-tile blink | Slowed | 3402 | 3398 | 12.20 | 12/12 | 1.9 | 20/20 (5/5) | 20/20 (5/5) |
| Sorcerer | damage: T10, attack ring | 667 | 35 | 88 | - | 2461 | 3470 | 16.33 | 12/12 | 0.6 | 19/20 (5/5) | 20/20 (5/5) |
|  | class set | 667 | 33 | 86 | - | 2558 | 3782 | 17.50 | 12/12 | 0.2 | 18/20 (5/5) | 19/20 (5/5) |
|  | stunner: T10 Staff, Spark, Astral Conductor | 667 | 33 | 76 | stun | 2786 | 2786 | 16.00 | 12/12 | 0.5 | 18/20 (5/5) | 19/20 (4/5) |
| Ninja | damage: T10, attack ring | 794 | 44 | 86 | - | 3719 | 11139 | 10.32 | 12/12 | 7.1 | 20/20 (5/5) | 19/20 (5/5) |
|  | class set | 854 | 41 | 85 | - | 3923 | 10489 | 10.32 | 12/12 | 8.1 | 19/20 (5/5) | 18/20 (5/5) |
|  | bleeder: T10 Dagger, Venom Star, Wild Hunt | 794 | 41 | 83 | Bleeding | 3831 | 4620 | 13.00 | 12/12 | 3.9 | 19/20 (5/5) | 20/20 (5/5) |
| Bard | damage: T10, attack ring | 710 | 35 | 67 | - | 1237 | 3700 | 7.00 | 12/12 | 1.1 | 18/20 (4/5) | 17/20 (3/5) |
|  | class set | 710 | 33 | 55 | - | 1193 | 3569 | 7.00 | 12/12 | 0.6 | 16/20 (3/5) | 20/20 (5/5) |
|  | field medic: T10 Crossbow, Song of Vigor, Survivor | 810 | 43 | 55 | - | 1106 | 3303 | 0.00 | 9/12 | 0.1 | 18/20 (3/5) | 19/20 (5/5) |
| Summoner | damage: T10, attack ring | 667 | 35 | 70 | - | 2253 | 2253 | 18.53 | 12/12 | 0.7 | 16/20 (4/5) | 19/20 (4/5) |
|  | class set | 727 | 35 | 58 | - | 2493 | 2493 | 19.77 | 12/12 | 0.1 | 20/20 (5/5) | 19/20 (5/5) |
|  | warden: T10 Staff, Guardian, Soulbound | 667 | 33 | 58 | - | 1804 | 1804 | 9.00 | 12/12 | 0.3 | 20/20 (5/5) | 20/20 (5/5) |
| Samurai | damage: T10, attack ring | 913 | 51 | 78 | Exposed | 3162 | 9460 | 10.00 | 12/12 | 8.9 | 19/20 (5/5) | 20/20 (5/5) |
|  | class set | 973 | 47 | 79 | Exposed | 3051 | 8941 | 10.00 | 12/12 | 9.6 | 20/20 (5/5) | 19/20 (5/5) |
|  | berserker: T10 Greatsword, Focus, Bloodbound | 893 | 47 | 77 | - | 3527 | 5872 | 7.45 | 11/12 | 24.1 | 20/20 (5/5) | 17/20 (4/5) |
| Druid | damage: T10, attack ring | 715 | 42 | 72 | - | 2281 | 2277 | 4.67 | 0/12 | 129.4 | 1/20 (0/5) | 20/20 (5/5) |
|  | class set | 935 | 42 | 60 | - | 1675 | 1672 | 4.67 | 2/12 | 136.1 | 9/20 (0/5) | 19/20 (4/5) |
|  | hawk caster: T10 Staff, Hawk Form, Astral Conductor | 715 | 39 | 60 (Hawk 120%) | - | 3531 | 7033 | 3.73 | 12/12 | 0.5 | 20/20 (5/5) | 20/20 (5/5) |
| Soldier | damage: T10, attack ring | 711 | 44 | 82 | - | 4082 | 4082 | 12.83 | 12/12 | 0.0 | 17/20 (5/5) | 19/20 (5/5) |
|  | class set | 921 | 45 | 80 | - | 4318 | 4337 | 12.83 | 12/12 | 0.6 | 17/20 (5/5) | 19/20 (5/5) |
|  | bunker: T10 Shotgun, Sentry, Iron Vanguard | 991 | 57 | 70 | - | 3411 | 3407 | 9.93 | 11/12 | 12.5 | 18/20 (4/5) | 19/20 (4/5) |
| Sheriff | damage: T10, attack ring | 676 | 42 | 83 | - | 3504 | 3501 | 12.97 | 12/12 | 0.5 | 20/20 (5/5) | 20/20 (5/5) |
|  | class set | 676 | 40 | 75 | - | 4086 | 4086 | 13.45 | 12/12 | 0.5 | 20/20 (5/5) | 20/20 (5/5) |
|  | marksman: T10 Rifle, Execution, Wild Hunt | 676 | 39 | 80 | Exposed | 2678 | 2678 | 12.75 | 12/12 | 0.1 | 19/20 (5/5) | 18/20 (5/5) |
| Archer | damage: T10, attack ring | 676 | 42 | 87 | Paralyzed | 1984 | 5944 | 10.00 | 12/12 | 0.5 | 17/20 (4/5) | 17/20 (5/5) |
|  | class set | 676 | 39 | 83 | Paralyzed | 1892 | 5470 | 10.50 | 12/12 | 0.6 | 19/20 (5/5) | 18/20 (5/5) |
|  | trapper: T10 Crossbow, Snare, Riftwalker | 676 | 39 | 75 | - | 1432 | 4545 | 11.45 | 11/12 | 0.1 | 16/20 (4/5) | 17/20 (3/5) |
| Knight | damage: T10, attack ring | 942 | 67 | 64 | stun | 2702 | 2702 | 10.93 | 12/12 | 5.7 | 20/20 (5/5) | 20/20 (5/5) |
|  | class set | 1182 | 79 | 52 | stun | 2309 | 2309 | 10.93 | 12/12 | 3.9 | 19/20 (4/5) | 19/20 (4/5) |
|  | breaker: T10 Hammer, Sunder, Bloodbound | 922 | 63 | 63 | Armor Broken | 2680 | 2672 | 10.45 | 12/12 | 18.4 | 20/20 (5/5) | 20/20 (5/5) |
| Paladin | damage: T10, attack ring | 811 | 52 | 65 | - | 2391 | 2391 | 8.75 | 12/12 | 8.7 | 18/20 (4/5) | 18/20 (5/5) |
|  | class set | 871 | 59 | 56 | - | 2186 | 2186 | 8.75 | 12/12 | 7.0 | 20/20 (5/5) | 19/20 (4/5) |
|  | aura bearer: T10 Hammer, Warding, Survivor | 891 | 58 | 53 | - | 1726 | 1726 | 10.00 | 12/12 | 13.5 | 18/20 (4/5) | 19/20 (4/5) |
| Death Knight | damage: T10, attack ring | 952 | 51 | 84 | Cursed | 4022 | 6091 | 10.45 | 11/12 | 23.4 | 20/20 (5/5) | 19/20 (5/5) |
|  | class set | 1032 | 50 | 83 | Cursed | 3580 | 5458 | 10.45 | 12/12 | 14.3 | 20/20 (5/5) | 20/20 (5/5) |
|  | grasping guard: T10 Sword, Grasp, Iron Vanguard | 1212 | 63 | 72 | stun | 2740 | 2733 | 10.50 | 12/12 | 7.7 | 20/20 (5/5) | 19/20 (5/5) |

What it says:

- **With an organised controller nearly every build is viable in a group.** 54 of 60 builds clear
  16-20 of 20 end-dungeon runs as four of themselves, and all 60 clear 17-20 of 20 with Knight,
  Priest and Archer, Convergence included. The six below 16 as four: Druid's two Wolf builds
  (1 and 9), Rogue's damage and set (12, 13; their third build 17) and Witch's damage and set
  (15, 12; their third build 20): four of a fragile melee or blink class with no healer. Several 2026-12-16 flags were the resident brain:
  Mage's Stasis builds (6-9/24 then, 16-17/20 now), Soldier's shotgun (0/24 then; the bunker
  build 18/20 now), Bard's bow builds (0-1/24 then, 16-18/20 now).
- **The three builds play differently.** Typical splits: a single-target build, an area or
  control build (Rogue Smoke Bomb 5.4k on five, Assassin Nerve Toxin 9.3k on five with Paralyze,
  Priest Judgment 4.4k with Weak), and a durable or support build (Warrior Iron Will 1,207 health
  / 64 Defence and 0 deaths as four, Death Knight 1,212 / 63 with a stun, Necromancer Blood Rite
  self-heal, Paladin Warding aura, Summoner Guardian 0.15 deaths a run). Mobility differs by
  class and build: Witch's 6-tile blink, Hawk's 120%, speed 53-89.
- **Still weak, and why:**
  - **Druid**: the two Wolf Form builds (the standard Charm) fail alone: 0-2 of 12 bosses, 1-9
    of 20 as four, 129-136 health lost a second. The Hawk caster is the class's strong build (12/12,
    20/20, 7.0k on five). The off `druid_forms_c` candidate is the measured fix (class-druid-bard
    §2); Austin wants Bear Daze feedback before more Druid changes.
  - **Bard**: viable in every party now, but its own damage is the lowest of any class (1.1-1.2k
    one target) and the field medic clears 9/12 bosses alone. Its value is the group songs; the
    off `inspired_dmg` candidate is the measured option (class-druid-bard §3).
  - **Archer trapper** (Snare): 16/20 and 17/20, 1.15-1.2 deaths a run, the weakest third build:
    the trap needs enemies to walk into it, which a pulled enemy often does not.
  - **Near-duplicates** (the same play, slightly different numbers): Rogue and Sorcerer's damage
    and class-set builds, Knight's damage and class set. The third build is what makes them three.
- **Group utility** (buffs, auras, heals, Weak/Cursed/Armor Broken on enemies) shows here only
  as deaths a run and clear rates, which are near the ceiling with this controller. A
  per-build "party with and without it" measure is the next refinement.

Limits: scripted controllers; 3 boss seeds and 5 worlds a dungeon; the route controller knows
every enemy's position. Nothing in the game was changed by this run.

## 2026-12-17 (second pass): distinct builds, the Druid plan and group value (CLASS-004, REV-076)

The reviewer (REV-076) asked for: (1) a distinct third build for Rogue, Witch and Knight, whose
damage and set builds play alike; (2) a Druid plan with existing items while `druid_forms_c`
stays off; (3) better Bard damage and Archer third builds; (4) each build's group value, with and
without it in the party. Test code only, no game change; every candidate off except Bear Daze,
which is live and is used only in the Bear build. Same controllers as above (route, human-like).

### Extra builds (`dr12_builds_more`, 138 s, CSV `dr12_builds_more.csv`)

| Class | Build | Health | Def | One target | Five targets | Mana/s | Bosses alone | Lost/s | Four of it (Convergence) | Deaths/run | With Knight, Priest, Archer (Convergence) |
|---|---|---:|---:|---:|---:|---:|---|---:|---|---:|---|
| Rogue | shadow: own, Vanish, Riftwalker | 720 | 38 | 2277 | 2277 | 8.0 | 12/12 | 2 | 11/20 (0/5) | 1.00 | 19/20 (5/5) |
| Rogue | **sprinter**: own, Haste, Survivor | 820 | 48 | 2190 | 2190 | 5.0 | 12/12 | 2 | 20/20 (5/5) | 0.40 | 19/20 (5/5) |
| Witch | decoy: own, Mirror Step, Survivor | 810 | 48 | 2605 | 2605 | 12.2 | 12/12 | 5 | 14/20 (3/5) | 0.85 | 20/20 (5/5) |
| Witch | **flyer**: own, Flight, Wild Hunt | 710 | 38 | 3443 | 3443 | 9.9 | 11/12 | 9 | 20/20 (5/5) | 0.20 | 19/20 (5/5) |
| Knight | **rallier**: own, Rally, Wild Hunt | 922 | 63 | 3244 | 3239 | 9.9 | 12/12 | 5 | 20/20 (5/5) | 0.00 | 20/20 (5/5) |
| Knight | **warden**: own, Bulwark, Iron Vanguard | 1202 | 79 | 1634 | 1634 | 7.5 | 12/12 | 5 | 20/20 (5/5) | 0.00 | 20/20 (5/5) |
| Druid | **serpent poisoner**: Staff, Serpent Form, Bloodbound | 715 | 39 | 2501 | 2501 | 14.0 | 12/12 | 0 | 20/20 (5/5) | 0.70 | 19/20 (5/5) |
| Druid | serpent poisoner: own weapon, Astral Conductor | 715 | 39 | 2351 | 2351 | 16.8 | 10/12 | 0 | 20/20 (5/5) | 0.60 | 20/20 (5/5) |
| Druid | **bear guard** (live Bear Daze): Staff, Bear Form, Iron Vanguard | 995 | 55 | 2761 | 2755 | 4.7 | 7/12 | 26 | 12/20 (0/5) | 1.50 | 20/20 (5/5) |
| Bard | discordant: Crossbow, Discord, Wild Hunt, attack ring | 710 | 33 | 1686 | 4242 | 17.5 | 11/12 | 0 | 16/20 (3/5) | 0.95 | 20/20 (5/5) |
| Bard | **war drummer**: Crossbow, War Song, Wild Hunt | 710 | 33 | 1886 | 5642 | 13.2 | 12/12 | 1 | 17/20 (5/5) | 1.10 | 19/20 (5/5) |
| Archer | **seeker**: Crossbow, Seeker, Wild Hunt | 676 | 39 | 1934 | 5308 | 10.0 | 12/12 | 0 | 18/20 (5/5) | 1.00 | 20/20 (5/5) |
| Archer | volley skirmisher: Crossbow, Volley, Riftwalker | 676 | 39 | 2093 | 6270 | 11.1 | 12/12 | 0 | 16/20 (4/5) | 1.25 | 19/20 (4/5) |

### Group value (`dr12_group_utility`, 1,480 runs, 264 s, CSV `dr12_group_utility.csv`)

Knight, Priest and Archer (T10, no ring) play the four end dungeons incl. Convergence, 5 worlds
each, alone and then with each of the 73 builds added. Measured: clears, clear time, the three
mates' damage taken a minute (`EncRun.member_taken`) and party deaths. Alone the three clear
18/20, median 124 s, take 1,559 a minute and lose 0.40 lives a run. Any fourth player splits
enemy fire, so the typical build lowers the mates' damage by about 4% (median of 73) and the
median clear falls to 108 s. Read only gaps well past that as real: with 20 runs a build, I have
not measured repeat-run spread, so gaps under about 15% may be noise.

*Superseded by the correction below: these numbers include a test-bot stall at The Last Astronomer.* Builds that protect the party most (mates' damage vs the three alone): Paladin aura bearer -39%,
Wizard class set -32%, Warrior bulwark -26%, Death Knight damage -26%, Mage time weaver -25%,
Samurai class set -25%, Death Knight grasping guard -22%, Priest battle priest -20%, Knight
breaker -20%, Druid hawk caster -19%, Archer trapper -19%. Builds that raise it: Sorcerer damage
+67% (longest runs, mean 195 s), Soldier damage +36% and class set +37%, Samurai berserker +27%,
Bard discordant +25%, Sheriff damage +24%, Druid class set +23% (1.05 deaths a run), Assassin
damage +20%, Witch trickster +19%. Fastest clears: Wizard control caster 78 s and damage 79 s,
Priest battle priest 86 s, Wizard class set 86 s. Full table in the CSV.

### Per-class answers

- **Rogue**: dagger damage, Crossbow ranged control, and the **sprinter** (Haste, Survivor:
  20/20 as four, 5/5 Convergence, 0.40 deaths) replace the class set as the third distinct
  build. The shadow (Vanish) is weak here (11/20 as four, 0/5 Convergence), but the scripted
  controller does not play around invisibility, so that is not a balance finding.
- **Witch**: damage, trickster (blink), and the **flyer** (Flight, Wild Hunt: 3,443 single
  target, 20/20 as four, -10% mates' damage). Decoy is weaker (14/20).
- **Knight**: breaker (Sunder), **rallier** (Rally, Wild Hunt: 3,244 single target, 0 deaths
  as four and in mixed parties) and **warden** (Bulwark, Iron Vanguard: 1,202 health, 79 Def).
  The Knight now has four distinct builds.
- **Druid (plan with existing items, `druid_forms_c` stays off)**: Hawk caster (Staff, Astral
  Conductor) for area damage; **Serpent poisoner** (Staff, Bloodbound: 2,501 single target, 12/12
  bosses alone, 20/20 as four) for single target; **Bear guard** with the live Bear Daze (Staff,
  Iron Vanguard) as the party front line (20/20 mixed). The Bear stays poor alone (7/12 bosses,
  loses 26 health/s) and as four (12/20); a mixed party with it takes 3% less here and 9% less in
  `dr12_bear_daze`. The Wolf damage and set builds stay weak (0/12 and 2/12 bosses alone) until
  the `druid_forms_c` decision, which waits on human Bear Daze feedback (Austin 14:03). No change
  to the Bear before that feedback.
- **Bard**: the **war drummer** (Crossbow, War Song, Wild Hunt) is the Bard's damage build: 1,886
  single / 5,642 five targets against 1,237 / 3,700 for the old damage build (+52%), 12/12 bosses,
  20/20 in a mixed party at -3% mates' damage. The discordant (Discord) curses but raises the
  mates' damage (+25%) and clears 16/20 with them, so it is not the recommended group pick. The
  Bard's own damage stays the lowest of all classes; `inspired_dmg` (off) is still the lever for
  its party role and needs Austin.
- **Archer**: the **seeker** (Seeker, Wild Hunt: 18/20 as four, 5/5 Convergence, 12/12 bosses)
  is the better solo and four-of-a-kind third build than the trapper (16-17/20). In a party the
  trapper is the better pick (-19% mates' damage, 20/20, 0.15 deaths, against the seeker's +10%),
  so both stay: seeker for solo, trapper for groups.

Each class now has at least three builds that differ in role and in how they play; 73 builds in
all. Remaining limits: scripted controllers (no human play), 20 runs a build, no repeat-run
spread measured, invisibility and decoys not exploited by the controller.

### Repeat-run spread and the builds that raise mates' damage (REV-077, `dr12_group_spread`)

The baseline and eight builds were rerun on 20 worlds per dungeon (80 runs each, 720 runs,
127 s), split into four batches of 20 runs. Each batch is the size of one `dr12_group_utility`
sample. CSV: `dr12_group_spread.csv`.

- **Spread.** The three alone take 1,456 to 1,851 damage a minute from one batch of 20 to the
  next, about ±12%. One build's gap swings by up to 50 points between batches: Rogue class set
  went +2%, -18%, +24%, -11%. **A single 20-run gap in the table above is not evidence.** Over
  80 runs with a bootstrap 90% interval, only the Paladin aura bearer is clearly real: -23%
  (-39% to -6%).
- **Sorcerer damage and the Soldier builds.** The +67% and +36% were the first batch. Over 80
  runs they are +18% (-6% to +45%), +9% (-11% to +32%) and +1% (Soldier class set). Samurai
  berserker is +8%. None of these intervals excludes zero.
- **Not pulling or aggro.** With any of them in the party, fewer enemies target each mate at
  once (0.71-0.87 against 0.95 alone), and engaged enemies stay the same (2.6-2.9). The extra
  damage sits almost all in one boss, The Last Astronomer (Dead Observatory). Mates take 161 a
  minute from it alone, 811 with Sorcerer damage, 597 with Soldier damage, 416 with Soldier
  set and 349 with Samurai berserker. The other enemies hardly move. Which Astronomer mechanic
  does this, and in how many runs, is not yet traced (a few long or bad fights would match the
  batch pattern).
- **Rule for balancing.** Use the 80-run interval, not a 20-run gap. Re-measure any build
  before balancing on its group number.

### Correction: the Last Astronomer stall was a test-bot defect (REV-078)

A per-run trace (`dr12_astronomer_trace`, Dead Observatory, 20 worlds × 4 parties) found the
cause of the 5x Astronomer damage. At 75% health the boss calls three guarded Shield Anchors
(260 health, no attacks) and cannot be hurt while they stand. Sometimes the party has fought
from the hall's south door. A fast party (Sorcerer or Soldier damage) gets the boss to 75%
before it walks in. The anchors north and east of the boss are then behind the wall from
the door. The route controller had picked the right anchor, but `skilled_focus` would not
shoot through the wall. Every move under the boss's spinning orbs looked as dangerous as
standing still, so the bots stayed in the door. The boss stayed untouchable until the 600 s
limit, while its spin kept hitting them (40-50k damage a run, no deaths thanks to the Priest).
Sorcerer damage hit it in 3 of 20 runs, Soldier damage in 2, the three alone and Wizard in 0.

This is not a dungeon defect. Nothing skips or stacks: the phase opens once, the anchors
spawn in the hall in reach, and a player walks in and breaks them. I made **no change to the
dungeon or the boss**. The fix is in the controller: during a boss fight, a member who cannot
shoot the chosen add walks to it round the walls (`Route::walk`) when that add never attacks
(`harmless`, the anchors). A first version that did this for any add broke Convergence (7/20)
and Primordial Grove, so it is limited to harmless adds. After the fix Dead Observatory clears
20/20 for all four parties with no fight over 240 s. Convergence, Primordial Grove and Crownless
Keep clears are identical to before.

Re-measured with the fix:
- `dr12_builds_route` and `dr12_builds_more` move by at most one clear in 20 for any build.
  The tables above stand.
- `dr12_group_utility`: the three alone take 1,667 a minute and clear 18/20, median 116 s.
  The median build now lowers the mates' damage by 9%.
- Best protectors: Paladin aura bearer -41%, Wizard class set -33%, Summoner class set -30%,
  Death Knight damage -29%, Warrior bulwark -29%, Mage time weaver -27%, Samurai class set -24%,
  Archer trapper -23%, Death Knight grasping guard -23%.
- Highest: Druid class set +18% (1.05 deaths a run), Assassin damage +14%, Bard discordant +11%,
  Archer damage +11%, Soldier bunker +6%, Archer seeker +6%, Sorcerer damage +2%.
- `dr12_group_spread` (80 runs): Paladin aura bearer -33% (90%: -42% to -23%) is the only gap
  that is clearly real. Sorcerer damage is -9% (-19% to +2%), Soldier damage -8% and Soldier
  set -9%, all near the typical build. Samurai berserker is -1%. A 20-run gap still swings by
  up to 30 points between batches, so the 80-run rule stands.
- Readability (for human play, not measured): the anchors have no attacks and use the
  arcane-elemental look. Whether players notice that the boss is shielded and why is a
  playtest question.

## 2026-12-17 18:00 directive §5: solo progression and each build's own contribution

Austin (18:00 UTC) said a build is not viable just because three others carry it. The new test
`dr12_individual` (1,971 runs, 174 s, CSV `dr12_individual.csv`; needs `--features
investigation`) measures each of the 73 builds two ways:
- **solo**, alone with the route controller through Witchmire (D6), The Broken Vow (D9), Dead
  Observatory (D12), Crownless Keep (D13) and Convergence (D20), 3 worlds each;
- **in a Knight/Priest/Archer party**, its own share of the party's damage dealt and taken
  (`EncRun.member_dealt`, from `World::dealt`). The share slightly undercounts killing blows,
  about one hit per kill, for every member alike.

A fair share of four is 25%.

What it shows (T10 gear, level 20, human-like dodge):
- **Solo, almost every build clears D6-D13 3/3.** The ones that fail are:
  - Druid Wolf damage and set builds: 0/3 from D12 up, 0.60 deaths a run;
  - Bear guard: 0/3 at D12 and D20;
  - Bard damage build: 2/3 at D9-D13 and 0/3 at D20.
- **Convergence solo** separates builds. 0/3: Bard damage and set, Paladin aura bearer, Druid
  Wolf and Bear. 1/3: Bard field medic and war drummer, Archer damage and volley, Samurai set and
  berserker, Ninja bleeder, Soldier bunker, Death Knight damage, Priest set.
  - Caution: with only 3 worlds, and since enemy health scales with party size (+70% a member,
    `PARTY_HP_PCT`), solo Convergence clears more often than four of the same build did
    (e.g. Rogue). That needs its own look before anyone reads solo-versus-group difficulty from it.
- **Own share in a group.**
  - Highest damage: Wizard control caster 57%, Wizard set and damage 52-53%, Priest battle
    priest 51%, Assassin damage 50%.
  - Lowest damage: Druid Wolf builds 10% and 16%, Bard set 21%, Bard damage 24%, Bear guard 25%,
    Knight warden 25%.
  - Taking the most hits (the guards): Death Knight damage 50%, Samurai berserker 49%, Druid
    class set 46%, Knight breaker 45%, Warrior bulwark 44%, Bear guard 43%, Paladin aura bearer
    42%.

### The classes Austin named

- **Rogue**: three roles that differ solo and in a group.
  - Dagger damage: 15/15 solo, 37% share.
  - Crossbow ranged control: 15/15 solo. It takes the fewest hits of any Rogue (16%) because it
    fights at range.
  - Sprinter: 14/15 solo. Speed is its identity.
  - The class set duplicates the damage build and is not counted as a third build.
- **Witch**: damage, trickster (blink) and flyer (Flight). The flyer is 15/15 solo with a 45%
  share. Decoy is a fourth that is also 15/15 solo.
- **Knight**:
  - Breaker (Sunder): the guard, takes 45% of hits, 15/15 solo.
  - Rallier (Rally): 39% damage share, 15/15 solo, 0 deaths.
  - Warden (Bulwark): 25% share; a defensive build, weaker in damage.
- **Bard**:
  - The war drummer is the solo and progression build: 13/15 solo, 1/3 Convergence, 33% share.
    The old damage build is 10/15 with 0.40 deaths a run.
  - Bard's own damage stays the lowest of any class. No existing item closes that gap.
  - The remaining lever is the `inspired_dmg` candidate, which is off and is Austin's call.
- **Archer**:
  - The trapper is 14/15 solo with a 29% share. Its value is group protection: -23% to the mates'
    damage taken (20 runs).
  - The seeker is the solo build: 15/15, 36% share.
  - Recommendation: keep the trapper as the group control build; no change.
- **Druid** (live config unchanged; `druid_forms_c` stays off):
  - Hawk is the area-damage caster: 14/15 solo, 46% share.
  - Serpent is the poisoner: 13-14/15 solo, 26-33% share.
  - Bear with Daze is the guard: 43% of hits, 25% share, 0/3 solo at D12.
  - The Wolf builds are the identity gap: 0/3 solo from D12 and a 10-16% share. The
    `druid_forms_c` candidate (Wolf+Bear rework) addresses exactly that. It waits on Austin's
    gameplay feedback on Bear Daze.

## 2026-12-17 18:12 decisions: Bard Inspired, Druid Wolf and Bear, group support, party size

Austin approved Bard Inspired damage for private testing once it has been reviewed (PC-11). He
asked for the Druid Wolf and Bear to be investigated from danger 12, with targeted candidates
(PC-12). The reviewer (REV-084) asked for group support beyond damage and a separate look at
party HP scaling. Everything new is off by default. CSVs are in `/mnt/project-files/dr12/`.

### Bard Inspired (`--inspired-dmg`, `dr12_bard_inspired`, 10 worlds a cell)

The switch is a server.args line, so removing it reverts the change. It gives Inspired weapons
+20% and runs the same code path as the dev knob `inspired_dmg` at 20. Original (off) and revised
(on) results:

- **The Bard's own damage, one dummy:**

  | Stage | Ballad off | Ballad on | Other styles (unaffected) |
  |---|---:|---:|---|
  | Goblin Warren (T3) | 102 | 162 | Vigor 102, War Song 122, Discord 149 |
  | Broken Vow (D9) | 527 | 680 | Vigor 527, War Song 632, Discord 710 |
  | Endgame (T10) | 1,027 | 1,287 | Vigor 1,027, War Song 1,273, Discord 1,358 |

  The early gain is largest because armour takes a fixed bite before the +20% shows. With the
  switch on, Ballad sits between War Song and Discord in own damage, so the other styles stay
  relevant.
- **Ballad solo clears:**

  | Dungeon | Off | On |
  |---|---|---|
  | Goblin Warren | 10/10 | 10/10 |
  | Broken Vow (D9) | 9/10, 203 s | 9/10, 159 s |
  | Broken Hour (D16) | 1/10 | 4/10 |
  | Convergence (D20) | 0/10 | 5/10 |

  The other styles, unchanged, do Broken Hour 3-6/10 and Convergence 2-3/10. Ballad was the
  worst Bard style solo at endgame and is now on par.
- **Party damage (four end dungeons):** Knight, Priest and Archer alone deal 118k a minute.

  | Fourth member | Off | On |
  |---|---|---|
  | Ballad Bard | 152k (mates 119k) | 172k (mates 131k, +9.5%) |
  | Wizard damage build (no Bard) | 210k, median clear 80 s | - |
  | War Song Bard | 161k | 162k |

  So Inspired does amplify the party. A Bard is not required: the Wizard as fourth is still far
  stronger than a Ballad Bard (210k against 172k, 80 s against 104 s median clears).
- **Stacking:** Inspired is one status bit. Several Bards only keep it up longer; they never
  multiply it.
  - Two Ballad Bards with Knight and Priest: the others gain +18% (82k to 97k) against +9.5%
    with one Bard. That is coverage, not compounding.
  - Four Ballad Bards: +26% (117k to 147k), still below the three alone plus a Wizard.
  - The most a weapon gains is 1.2x, or 1.5x with Damaging (1.25 x 1.2).
- **Ballad text** (REV-085): now "All nearby are Inspired: shots fly farther and, if enabled, hit harder", true with the switch on or off. (Earlier it said only "their shots fly farther".)

### Druid Wolf and Bear from danger 12 (`dr12_druid_diag`, solo, 10 worlds a cell)

| Variant | Broken Vow D9 | Dead Observatory D12 | Crownless Keep D13 | Taken a minute (D12-13) | Damage taken from point-blank bullets | Form uptime | Short of mana | One dummy, form / weapon only |
|---|---|---|---|---:|---:|---:|---:|---:|
| Wolf (live) | 7/10 | 0/10 | 0/10 | 2,174-5,023 | 63-67% | 66-83% | 0% | 2,277 / 2,046 |
| Wolf, `wolf-c` | 10/10 | 9/10 | 10/10 | 1,117-1,165 | 10-36% | 62-79% | 0% | 4,270 / 2,046 |
| Bear guard, live Daze | 10/10 | 2/10 | 7/10 | 1,721-1,905 | 48-65% | 76% | 0% | 2,755 / 1,854 |
| Bear guard, `bear-c` | 10/10 | 10/10 | 10/10 | 344-528 | 12-40% | 67-90% | 0% | 3,556 / 1,854 |
| Hawk caster | 10/10 | 10/10 | 9/10 | 435-457 | 18-22% | 75-82% | 0% | 3,531 / 1,854 |

**Cause.** Mana, uptime and equipment are not the problem: no variant is ever short of mana for
a form, and uptime is 66-90%. Two things are:
- **Melee exposure.** The live claw (`claw`, speed 7 x life 7) reaches about 1.5 tiles. The Wolf
  and Bear take 48-67% of their damage from bullets under 0.2 s old, which there is no time to
  dodge. Hawk takes 18-22%. At D12+ bosses fire dense close-range volleys: the Astronomer's frost
  shards kill the Wolf in every Dead Observatory run, and the Usurper's daggers and archers do it
  in Crownless Keep.
- **Wolf damage scaling.** Wolf Form adds only 11% over the bare weapon (form damage 90%, fire
  rate 125%). The Wolf takes melee risk for almost no damage, so it loses health faster than it
  kills.

**Targeted candidates (off).** These are new server.args switches using the existing `-c` rows,
one form each, not the `druid_forms_c` rework:
- **`--druid-wolf-c`** (`wolf-c`: speed 140, fire rate 135, damage 150%, Def +10, immune Slowed,
  longer `form-claw`). Wolf becomes the mobile striker: best Druid single target (4,270), 9-10/10
  at D12-13, half the point-blank damage. I recommend this one for review.
- **`--druid-bear-c`** (`bear-c`: Def +30, immune to Slowed, Dazed, Stunned and Paralyzed, Daze on
  hit, longer claw). It fixes survival (10/10, 0 deaths, the least damage taken of any Druid
  form). However, its damage (53-59k a minute, 3,556 on the dummy) nearly matches the Hawk's, so a
  guard would also be a top damage dealer. It needs the reviewer's judgement on identity; a
  lower `damage_pct` may be wanted.

Tests: `forms.rs::druid_wolf_and_bear_switches_pick_only_their_own_rows` (each switch changes
only its own form; `bear-c` beats `bear-daze`; Hawk is untouched) and
`progression::class_candidate_flags_parse_and_are_forwarded`.

### Group support beyond damage (`dr12_group_support`, 73 builds, 20 runs each)

Each build was measured against Knight, Priest and Archer alone.
- **Buff uptime on the mates:**
  - Paladin aura bearer: Armored +52 points
  - Bard Ballad builds: Inspired +45-49; the Bard set adds Damaging +46
  - Warrior bulwark: Armored +30
  - Knight warden: Warded +21
  - Sorcerer stunner: Damaging +6
- **Statuses on fighting enemies:**
  - Priest battle priest: Weak +28 per 100 enemy-seconds
  - Assassin damage: Poisoned +21
  - Ninja bleeder: Bleeding +18
  - Samurai: Exposed +14-16
  - Death Knight damage: Cursed +11
  - Mage time weaver: Temporal Slow +14
- **Health the mates regained:** this tracks the damage they took. Builds that prevent damage
  show less healing. It is not a measure of healing given and is reported only for completeness.
- Treat gaps from 20 runs as indicative (the 80-run rule above).

### Party size (`dr12_party_size`, 1-4 of one build, 10 worlds)

Enemy health grows 70% for each member past the first.
- **Ranged and mixed builds** clear more reliably in groups than alone. Convergence goes from
  7-8/10 solo to 10/10 with 2-4 Wizards, Knight ralliers or War Song Bards.
- **Rogue dagger damage** gets worse with size:
  - Convergence: 9/10 solo, 6/10 with two, 1/10 with three or four;
  - damage a member drops from 73k to 20-22k a minute.

  The scaling formula is not the cause, because the other builds handle it. It points at four
  melee players crowding one target or the controller's melee spacing. That needs a melee-group
  look before any change to `PARTY_HP_PCT`.

### Melee spacing (REV-085, `dr12_melee_spacing`, 1/2/4 of one build, 6 worlds)

This is **not melee spacing and not `PARTY_HP_PCT`**: four Samurai (Greatsword) scale fine
(Convergence 4/6 alone → 6/6 as four, 58k a member). The fall-off belongs to the Rogue damage
build's ability, **Vanish** (style 0). Measured with Vanish, by party size 1 → 2 → 4:
- members fire 73% → 32% → 17% of their alive time in Convergence;
- the controller spends 5% → 21% → 25% of its time falling back;
- point-blank damage stays low (0-11%).

The same build with Ambush instead (style 1) holds up: 69% → 64% → 54% firing, Convergence 6/6
as four, Crownless Keep 110-114 s at every size.

Cause: while party members are invisible, ordinary enemies lose their target. The route
controller then sees no fight and regroups. An enemy that has lost every target heals 10% of
its health a second (bosses only after `BOSS_CALM_SECS`), so trash heals back between Vanishes.

Reading: a Vanish Rogue is an escape build. In a group, Ambush is its damage pick (the class
set and the sprinter already play that way). Two questions for review, with no change made:
- whether to keep the instant heal of an enemy that loses every target to invisibility;
- whether the controller should hold position through a Vanish.

Group support (`dr12_group_support`) already covers all 20 playable classes, 73 builds.

### Vanish: test bots hold the fight, and the `--regen-after-hurt` candidate (`dr12_vanish`)

The reviewer asked for two things at 19:05 UTC.

**1. Test bots.** The route controller now holds its fight through a Vanish. While any member
is invisible, and for up to 6 s after the last fight tick, it keeps fighting the wounded enemies
within 12 tiles. This changes results only for builds that turn invisible.

**2. Candidate `--regen-after-hurt` (off by default).** An ordinary monster that has lost every
target heals only once it has gone `REGEN_AFTER_HURT_SECS` (8 s) without losing health (new
`Monster::hurt_at`). Live, it starts healing 10% a second at once. Bosses keep `BOSS_CALM_SECS`.
Test: `forms.rs::regen_after_hurt_waits_before_an_ordinary_monster_heals`.

Results in Crownless Keep and Convergence, 6 worlds each (12 runs per cell), off → on:

| Build | Party | Cleared | Party damage a minute |
|---|---|---|---|
| Rogue damage (Vanish) | alone | 7 → 9 | 31k → 55k |
| Rogue damage (Vanish) | four of it | 9 → 12 | 110k → 204k |
| Rogue shadow (Vanish) | alone | 6 → 9 | - |
| Rogue shadow (Vanish) | four of it | 10 → 12 | 146k → 206k |
| Witch decoy (Mirror Step, unseen) | alone | 7 → 10 | - |
| Witch decoy (Mirror Step, unseen) | four of it | 10 → 12 | 143k → 203k |
| Witch flyer (Flight, no invisibility; control) | any | unchanged | unchanged |
| All builds | with Knight, Priest and Archer | 10-12 → 10-12 | within 5% |

In the mixed party, enemies switch to the visible members, so nothing heals.

**Reading.** Live, a Vanish or Mirror Step lets ordinary enemies heal while the user hides. That
undoes a solo player's or an all-stealth group's damage: firing time falls to 26-40% and
falling back rises to 13-25% of the time. With the candidate on, the same builds fire 48-56%
of the time, and the escape still works because the enemies still lose them. It fixes a real
defect, not a balance number, and it is off until review.
