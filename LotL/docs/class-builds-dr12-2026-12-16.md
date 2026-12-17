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
