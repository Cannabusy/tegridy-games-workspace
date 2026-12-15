# Equipment measurements (S39, 2026-12-15)

Measurements for the Protocol 107 equipment work on branch `bal/equipment`:

- S35: the poison chain safeguards.
- S36: the five item corrections, Echo Chamber, Prospector and Alchemist.

Every parameter measured here is **provisional**. Austin benchmarks them, and nothing here
finalises balance.

**Measured** means the deterministic kernel produced the number in the seeded runs below.
**Projected** means the number is arithmetic on measured numbers, or comes from a test set
that no character can wear. Each table says which kind it is.

## Reproducing

The runs live in `crates/kernel/tests/equipment_measure.rs`. Every test there is `#[ignore]`:
they measure and pin nothing. The fast tests in `equipment_*.rs` are the ones that pin
behaviour. Run everything (about 3 minutes in release on 4 cores; the output is the same on
every machine):

```text
cargo test --release -p lw-kernel --test equipment_measure -- --ignored --nocapture --test-threads 1
```

To run one test, add its name: `measure_echo_chamber`, `measure_rings`, `measure_prospector`,
`measure_alchemist` or `measure_poison_chains`.

How each effect is measured:

- **Against the same thing without it.** Each effect is compared with the same character, the
  same world and the same seed, using a pack whose set row lacks that effect. The pack is
  installed for the run, which holds a lock because `set::install` is global.
- **"Today" for the poison items** is the pack with the S35 limits taken out of the rows. That is
  the code path these items took before S35:
  - `spreads` 0 for The Black Plague and Widow's Tear: a pool from each kill that is not a
    device's.
  - The Vial: 3 deep, with no other limit.
- **The arena and character** are the class benchmark's helpers, reused through `tests/eq_common`:
  - a training dummy that stands and never fires;
  - a level-20 character in T10 gear with half of every elixir and a tier-5 Health ring (the
    "T5 ring");
  - standing still.
- **Gathering and farming** use the kernel's own gathering and the resident brain.

## Summary

| Change | Provisional parameter | Result | Kind |
|---|---|---|---|
| Echo Chamber | every 4th weapon attack again 5 ticks later at 60% | +13.4% weapon damage on average from the echo alone (+11.6% to +14.3%, every class); +26% over the T5 ring with the ring's base stats | measured |
| Echo Chamber vs Architect's Seal | ability builds | Echo +26.1%, Seal +13.0% over the T5 ring; the Seal does more only for Necromancer and Summoner | measured |
| Ring of the Hunt | +8% to elites and bosses | +8.7% damage against an elite (+8.3% to +9.9%), nothing against others | measured |
| Black Sun | +10% to Cursed enemies | +11.0% against a Cursed dummy, nothing against others | measured (upper bound) |
| Ring of Equilibrium | 25% of the gap, at most 12 points | 5-10 points moved; weapon damage -4% to -11% for 13 classes, +11% for the Paladin, unchanged for 6 | measured |
| Riftwalker | movement abilities | Witch 24 and Samurai 40 Slipstreams a minute, as before; the other 18 classes 0 (before: 12-45) | measured |
| Nullguard 2 pieces | 15% status resistance | a 10 s debuff: 6.0 s with the Nullstone alone, 4.5 s with both pieces | measured |
| Prospector 2 pieces | +15% yield | ore +15.0%, fish +14.2%, the same speed | measured |
| Prospector 3 / 4 pieces | +15% speed / +25% more yield | +33.6% / +62.6% resources an hour of back-to-back working | projected (cannot be worn) |
| Alchemist 2 pieces | +15% potion effect | no measurable change in potions drunk or deaths an hour in T10 farming | measured |
| Alchemist 4 pieces | 15% of potions kept | about 21,500 gold an hour a character at T10 farming rates | projected (cannot be worn) |
| Poison chains | depth 5, 4 a death, 64 a chain, 85% a generation | Black Plague and Widow's Tear chains reach 64 in every large-field world (today: 17 to 197 poisoned); the Vial falls from 141-159 to 4-24 in dense fields; the largest tick about the same, fewer events a tick in sustained fighting | measured |

The measurements found two faults. Both are fixed, with regression tests:

- **An echo cancelled an attack in the same tick.** An Echo Chamber echo that came due in the
  tick of a new attack, from the same spot at the same aim, had that attack's bullet key, so a
  piercing weapon lost one of the two. The Samurai attacks every 4.5 ticks with piercing
  slashes, and its echo added +1.2% instead of +14%. Bows lost some echoes the same way (+10.0%
  before the fix, +11.6% after). Device volleys now have keys of their own
  (`Volley::bullet_key`). Test: `equipment_echo.rs`
  `an_echo_in_the_tick_of_an_attack_does_not_cancel_it`.
- **A chain dropped the enemies it had infected.** A chain pool refused to re-poison an enemy
  that its own chain had already infected, so that enemy's poison ran out while it still stood
  in the pool. Today every pulse refreshes it. An enemy the chain holds at the pool's own
  generation is now kept poisoned without being counted again. Test: `equipment_chains.rs`
  `a_pool_keeps_its_own_infected_poisoned`.

## 1. Echo Chamber (measured)

**Setup.** One dummy at 2.5 tiles, or the class benchmark's five-dummy cluster 2.5 to 3.5
tiles away, for 30 s, weapon only.

**Columns.** "no echo" is the Echo Chamber ring with its echo taken out, so the "effect" column
is the echo alone. "vs T5 ring" adds the ring's own base stats against the kit's tier-5 Health
ring.

| Class | Weapon family | One dummy: T5 ring | no echo | Echo | effect | vs T5 ring | Cluster: T5 ring | no echo | Echo | effect | vs T5 ring |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Rogue | Dagger | 1727 | 1918 | 2180 | +13.7% | +26.3% | 1727 | 1918 | 2180 | +13.7% | +26.3% |
| Wizard | Staff | 1353 | 1514 | 1699 | +12.3% | +25.6% | 1353 | 1514 | 1699 | +12.3% | +25.6% |
| Priest | Wand | 1218 | 1426 | 1630 | +14.3% | +33.9% | 1218 | 1426 | 1630 | +14.3% | +33.9% |
| Warrior | Sword | 1610 | 1929 | 2203 | +14.2% | +36.8% | 1610 | 1929 | 2203 | +14.2% | +36.8% |
| Assassin | Dagger | 2066 | 2295 | 2614 | +13.9% | +26.5% | 2066 | 2295 | 2614 | +13.9% | +26.5% |
| Necromancer | Staff | 1393 | 1649 | 1874 | +13.7% | +34.5% | 1393 | 1649 | 1874 | +13.7% | +34.5% |
| Mage | Staff | 1365 | 1497 | 1691 | +12.9% | +23.9% | 1365 | 1497 | 1691 | +12.9% | +23.9% |
| Witch | Dagger | 2066 | 2295 | 2614 | +13.9% | +26.5% | 2066 | 2295 | 2614 | +13.9% | +26.5% |
| Sorcerer | Wand | 1264 | 1481 | 1693 | +14.3% | +33.9% | 1264 | 1481 | 1693 | +14.3% | +33.9% |
| Ninja | Katana | 2121 | 2392 | 2734 | +14.3% | +28.9% | 10597 | 11951 | 13662 | +14.3% | +28.9% |
| Bard | Bow | 778 | 882 | 984 | +11.6% | +26.6% | 3105 | 3522 | 3931 | +11.6% | +26.6% |
| Summoner | Wand | 1228 | 1396 | 1585 | +13.6% | +29.1% | 1228 | 1396 | 1585 | +13.6% | +29.1% |
| Samurai | Katana | 1611 | 1841 | 2101 | +14.1% | +30.5% | 8045 | 9187 | 10487 | +14.2% | +30.4% |
| Druid | Wand | 1366 | 1510 | 1718 | +13.8% | +25.8% | 1366 | 1510 | 1718 | +13.8% | +25.8% |
| Soldier | Rifle | 1316 | 1477 | 1669 | +13.0% | +26.8% | 1316 | 1477 | 1669 | +13.0% | +26.8% |
| Sheriff | Pistol | 1371 | 1532 | 1711 | +11.6% | +24.8% | 1371 | 1532 | 1711 | +11.6% | +24.8% |
| Archer | Bow | 1190 | 1350 | 1508 | +11.7% | +26.6% | 4355 | 4941 | 5518 | +11.7% | +26.7% |
| Knight | Sword | 1266 | 1516 | 1729 | +14.0% | +36.6% | 1266 | 1516 | 1729 | +14.0% | +36.6% |
| Paladin | Greatsword | 1192 | 1413 | 1608 | +13.8% | +34.8% | 1192 | 1413 | 1608 | +13.8% | +34.8% |
| Death Knight | Greatsword | 1864 | 2225 | 2526 | +13.5% | +35.5% | 6212 | 7416 | 8419 | +13.5% | +35.5% |

**By weapon family:**

| Weapon family | Classes | One dummy | Cluster |
|---|---|---|---|
| Bow | 2 | +11.6% | +11.6% |
| Dagger | 3 | +13.8% | +13.8% |
| Greatsword | 2 | +13.6% | +13.6% |
| Katana | 2 | +14.2% | +14.2% |
| Pistol | 1 | +11.6% | +11.6% |
| Rifle | 1 | +13.0% | +13.0% |
| Staff | 3 | +13.0% | +13.0% |
| Sword | 2 | +14.1% | +14.1% |
| Wand | 4 | +14.0% | +14.0% |

Findings:

- **The echo alone is worth +13.4% on average.** The arithmetic ceiling is 60% / 4 = +15% of
  weapon damage. Defence takes a little off a 60% hit, which explains the gap.
- **Bows and the pistol gain least.** Both gain +11.6%; the cause was not isolated. Every
  family gains between +11.6% and +14.2%.
- **A cluster gives the same share as one dummy.** The echo keeps the attack's pattern, spread
  and piercing, so it multiplies whatever the attack hits.

**Ability builds.** The ability is pressed whenever it is ready, with mana as it comes, against
one dummy:

| Class | T5 ring | Architect's Seal | vs T5 | Echo Chamber | vs T5 | Echo, no echo | Echo effect |
|---|---|---|---|---|---|---|---|
| Rogue | 1727 | 1941 | +12.4% | 2180 | +26.3% | 1918 | +13.7% |
| Wizard | 4763 | 5270 | +10.6% | 5299 | +11.2% | 5114 | +3.6% |
| Priest | 1218 | 1369 | +12.5% | 1630 | +33.9% | 1426 | +14.3% |
| Warrior | 2004 | 2217 | +10.6% | 2781 | +38.8% | 2433 | +14.3% |
| Assassin | 3122 | 3474 | +11.3% | 3835 | +22.9% | 3517 | +9.1% |
| Necromancer | 3565 | 4113 | +15.4% | 4046 | +13.5% | 3821 | +5.9% |
| Mage | 1249 | 1407 | +12.6% | 1439 | +15.2% | 1327 | +8.4% |
| Witch | 2066 | 2286 | +10.6% | 2614 | +26.5% | 2295 | +13.9% |
| Sorcerer | 1922 | 2120 | +10.3% | 2428 | +26.4% | 2216 | +9.6% |
| Ninja | 2121 | 2306 | +8.7% | 2734 | +28.9% | 2392 | +14.3% |
| Bard | 778 | 889 | +14.2% | 984 | +26.6% | 882 | +11.6% |
| Summoner | 1522 | 2058 | +35.2% | 1879 | +23.5% | 1690 | +11.2% |
| Samurai | 2547 | 2756 | +8.2% | 3245 | +27.4% | 2959 | +9.7% |
| Druid | 1516 | 1696 | +11.8% | 1898 | +25.2% | 1675 | +13.3% |
| Soldier | 3375 | 3792 | +12.4% | 4175 | +23.7% | 3923 | +6.4% |
| Sheriff | 2316 | 2546 | +9.9% | 2835 | +22.4% | 2616 | +8.4% |
| Archer | 1517 | 1765 | +16.4% | 1893 | +24.8% | 1736 | +9.1% |
| Knight | 1744 | 1943 | +11.4% | 2295 | +31.6% | 2082 | +10.2% |
| Paladin | 1511 | 1715 | +13.6% | 2040 | +35.1% | 1791 | +13.9% |
| Death Knight | 2462 | 2730 | +10.9% | 3385 | +37.5% | 3020 | +12.1% |

Findings:

- **Echo Chamber is ahead for 18 of 20 classes.** Echo Chamber gives +26.1% over the T5 ring and
  Architect's Seal +13.0%. The Seal does more only for the Summoner (wisps) and the
  Necromancer.
- **The echo gains least for ability-heavy builds.** Wizard (+3.6%), Necromancer (+5.9%) and
  Soldier (+6.4%) gain least from the echo itself, because there most damage is the ability's.
- **Most of the ring's lead over the Seal is base stats.** Part of the gap over the T5 ring is
  the Echo Chamber ring's base stats (+10% to +20% before the echo). The provisional numbers
  make Echo Chamber the stronger damage ring on almost every build. Austin should look at that
  when benchmarking, together with the ring's base stats, which this work did not change.

## 2. The rings and Nullguard (measured)

### Ring of the Hunt and Black Sun

**Setup.** One dummy, 30 s, weapon only. The comparison is the same ring with the effect held
at 0.

- **Ring of the Hunt.** The dummy is listed as a dungeon elite in a copy of the pack.
- **Black Sun.** The dummy is kept Cursed all the time. The "not Cursed" column is the same
  ring against a dummy that is not Cursed, where the effect does nothing.

| Class | Hunt on an elite | effect off | gain | Black Sun on a Cursed dummy | effect off | gain | not Cursed |
|---|---|---|---|---|---|---|---|
| Rogue | 2219 | 2045 | +8.5% | 2710 | 2449 | +10.7% | 1961 |
| Wizard | 1788 | 1641 | +9.0% | 2143 | 1922 | +11.5% | 1543 |
| Priest | 1598 | 1472 | +8.5% | 1877 | 1696 | +10.7% | 1359 |
| Warrior | 2200 | 2031 | +8.3% | 2458 | 2226 | +10.4% | 1782 |
| Assassin | 2623 | 2419 | +8.4% | 3175 | 2872 | +10.6% | 2300 |
| Necromancer | 1839 | 1689 | +8.9% | 2157 | 1940 | +11.2% | 1555 |
| Mage | 1752 | 1607 | +9.0% | 2164 | 1945 | +11.2% | 1560 |
| Witch | 2623 | 2419 | +8.4% | 3175 | 2872 | +10.6% | 2300 |
| Sorcerer | 1656 | 1526 | +8.5% | 1942 | 1756 | +10.6% | 1406 |
| Ninja | 2703 | 2494 | +8.4% | 3256 | 2945 | +10.5% | 2359 |
| Bard | 1036 | 943 | +9.9% | 1267 | 1132 | +11.9% | 909 |
| Summoner | 1582 | 1457 | +8.6% | 1927 | 1739 | +10.8% | 1393 |
| Samurai | 2103 | 1940 | +8.4% | 2483 | 2247 | +10.5% | 1799 |
| Druid | 1757 | 1618 | +8.6% | 2137 | 1930 | +10.8% | 1546 |
| Soldier | 1709 | 1569 | +8.9% | 2052 | 1844 | +11.3% | 1479 |
| Sheriff | 1796 | 1639 | +9.6% | 2179 | 1945 | +12.0% | 1562 |
| Archer | 1547 | 1412 | +9.6% | 1895 | 1690 | +12.1% | 1360 |
| Knight | 1758 | 1622 | +8.4% | 1985 | 1796 | +10.5% | 1438 |
| Paladin | 1598 | 1475 | +8.4% | 1875 | 1696 | +10.5% | 1358 |
| Death Knight | 2515 | 2316 | +8.6% | 2893 | 2612 | +10.8% | 2092 |

Findings:

- **Both gain a little more than their percentage.** They add a share before Defence, and
  Defence takes a flat amount, so Hunt gives +8.7% and Black Sun +11.0%.
- **Ring of the Hunt hits the same targets as before.** In the shipped data every elite a
  dungeon lists is also a boss. The change is that it is now its own effect, outside the Slayer
  cap.
- **Black Sun's number is an upper bound.** Its real gain is about 11% times the share of
  damage dealt to Cursed enemies (projected). No playable kit here keeps a target Cursed.

### Ring of Equilibrium

**Setup.** Stats from the same kit, with the conversion held at 0 and with it on.

| Class | From | To | Points | Weapon damage a second | change | Health | Mana |
|---|---|---|---|---|---|---|---|
| Rogue | dex | vit | 9 | 1856 -> 1647 | -11.2% | 654 -> 654 | 228 -> 228 |
| Wizard | wis | vit | 7 | 1460 -> 1403 | -3.9% | 601 -> 601 | 399 -> 399 |
| Priest | wis | vit | 10 | 1296 -> 1296 | +0.0% | 601 -> 601 | 399 -> 399 |
| Warrior | att | wis | 9 | 1706 -> 1534 | -10.1% | 871 -> 871 | 224 -> 224 |
| Assassin | dex | vit | 9 | 2196 -> 1949 | -11.2% | 645 -> 645 | 257 -> 257 |
| Necromancer | wis | vit | 10 | 1482 -> 1482 | +0.0% | 601 -> 601 | 399 -> 399 |
| Mage | wis | vit | 10 | 1473 -> 1473 | +0.0% | 601 -> 601 | 399 -> 399 |
| Witch | dex | vit | 9 | 2196 -> 1949 | -11.2% | 645 -> 645 | 233 -> 233 |
| Sorcerer | att | def | 8 | 1344 -> 1234 | -8.2% | 601 -> 601 | 399 -> 399 |
| Ninja | dex | def | 5 | 2253 -> 2128 | -5.6% | 718 -> 718 | 224 -> 224 |
| Bard | wis | vit | 9 | 855 -> 855 | +0.0% | 645 -> 645 | 370 -> 370 |
| Summoner | wis | vit | 10 | 1320 -> 1320 | +0.0% | 601 -> 601 | 399 -> 399 |
| Samurai | att | wis | 7 | 1716 -> 1549 | -9.7% | 837 -> 837 | 224 -> 224 |
| Druid | dex | vit | 8 | 1465 -> 1317 | -10.1% | 650 -> 650 | 262 -> 262 |
| Soldier | att | vit | 7 | 1407 -> 1280 | -9.0% | 645 -> 645 | 262 -> 262 |
| Sheriff | att | vit | 7 | 1474 -> 1331 | -9.8% | 625 -> 625 | 267 -> 267 |
| Archer | att | wis | 8 | 1285 -> 1139 | -11.3% | 625 -> 625 | 227 -> 227 |
| Knight | def | wis | 8 | 1362 -> 1362 | +0.0% | 866 -> 866 | 224 -> 224 |
| Paladin | wis | dex | 7 | 1285 -> 1428 | +11.1% | 745 -> 745 | 285 -> 285 |
| Death Knight | att | wis | 7 | 1990 -> 1788 | -10.2% | 876 -> 876 | 224 -> 224 |

Findings:

- **Most classes lose weapon damage.** The conversion moves 5 to 10 points from the highest
  combat stat into the lowest. For most classes the highest stat is Attack or Dexterity, so
  13 classes lose 4% to 11% of weapon damage.
- **Only the Paladin gains damage (+11%).** Its Wisdom moves into Dexterity.
- **Six classes are unchanged.** Their Wisdom moves into Vitality and their weapon damage stays
  the same.
- **Health and mana do not change.** Only the six combat stats take part.
- **The ring now evens a build out rather than adding to it.** That is what the corrected row
  asks for. The percentage and the cap are data (`equalize_pct`, `set::EQUALIZE_MAX`).

### Riftwalker

**Setup.** Slipstreams in a minute of pressing the ability whenever it is ready, with mana kept
full. "Before S36" is the old row, which procced on every ability.

| Class | Ability | Moves | Casts | Before S36 | Now |
|---|---|---|---|---|---|
| Rogue | Vanish | no | 12 | 12 | 0 |
| Wizard | Arcane Burst | no | 40 | 40 | 0 |
| Priest | Prayer | no | 30 | 30 | 0 |
| Warrior | War Cry | no | 20 | 20 | 0 |
| Assassin | Poison Vial | no | 40 | 40 | 0 |
| Necromancer | Drain | no | 30 | 30 | 0 |
| Mage | Banish | no | 20 | 20 | 0 |
| Witch | Mirror Step | yes | 24 | 24 | 24 |
| Sorcerer | Lightning | no | 40 | 40 | 0 |
| Ninja | Star Throw | no | 36 | 36 | 0 |
| Bard | Ballad | no | 30 | 30 | 0 |
| Summoner | Summon | no | 30 | 30 | 0 |
| Samurai | Dash | yes | 40 | 40 | 40 |
| Druid | Wolf Form | no | 20 | 20 | 0 |
| Soldier | Frag Grenade | no | 40 | 40 | 0 |
| Sheriff | Fan the Hammer | no | 45 | 45 | 0 |
| Archer | Longshot | no | 40 | 40 | 0 |
| Knight | Shield Bash | no | 30 | 30 | 0 |
| Paladin | Mend | no | 30 | 30 | 0 |
| Death Knight | Soul Reap | no | 30 | 30 | 0 |

Only the Witch (Mirror Step) and the Samurai (Dash) have a movement ability as their first
ability among the 20 playable classes. The Samurai's other abilities, Gale and Open Vein, also
move. The Rogue's Vanish does not count as movement.

### Nullguard

How long a 10.0 s debuff lasts on a Wizard in the T10 kit:

| Worn | Debuff |
|---|---|
| T10 robe, T5 ring | 10.0 s |
| Nullguard Vestment alone | 10.0 s |
| Nullstone alone | 6.0 s |
| both (2 pieces) | 4.5 s |

The 2-piece bonus adds 15 points of status resistance to the Nullstone's own. On its own it
would make a debuff 15% shorter; next to the Nullstone it takes the debuff from 6.0 s to
4.5 s. Status resistance adds up and is capped at `set::RESIST_MAX` (60).

## 3. Prospector (measured at 2 pieces; 3 and 4 pieces projected)

**Setup.** 6,000 workings each of a copper vein and a fishing spot, by a Knight with tier-3
tools.

**Measured and projected parts.** "Ore/Fish a working" and "Ticks a working" are measured.
"Workings an hour" and "Resources an hour" are projected: back-to-back workings with no walking
and no node coming back, so they are an upper bound. The 3- and 4-piece rows use a test set
whose pieces fill all four slots. No character can wear them, because a shared set has only
two wearable pieces (armour and ring).

| Worn | Ore a working | vs none | Fish a working | vs none | Ticks a working | Workings an hour | Resources an hour | vs none |
|---|---|---|---|---|---|---|---|---|
| nothing (shipped pack) | 14.80 | +0.0% | 1.00 | +0.0% | 90.0 | 1200 | 9482 | +0.0% |
| 2 shipped pieces (Plate + Ring of the Wanderer) | 17.02 | +15.0% | 1.14 | +14.2% | 90.0 | 1200 | 10899 | +14.9% |
| 0 pieces of the test set | 14.80 | +0.0% | 1.00 | +0.0% | 90.0 | 1200 | 9482 | +0.0% |
| 2 pieces of the test set | 17.02 | +15.0% | 1.14 | +14.2% | 90.0 | 1200 | 10899 | +14.9% |
| 3 pieces of the test set | 17.20 | +16.2% | 1.15 | +15.0% | 78.3 | 1380 | 12663 | +33.6% |
| 4 pieces of the test set | 20.95 | +41.5% | 1.40 | +40.3% | 78.3 | 1380 | 15421 | +62.6% |

Findings:

- **The 2-piece bonus is +15%, with no bias.** The fraction is rolled once, after the
  character mode's gathering multiplier.
- **Speed and yield are separate.** Speed only shortens the work (90 to 78.3 ticks), and the
  two multiply.
- **Fish start at exactly 1.00 a working because of a fault.** A pre-existing fault in
  `gather::roll` (`below(r >> 40, 3)` is always 0) makes every fishing working give exactly
  one fish before the bonus ([FINDINGS #26](../tools/audit-export/manual/FINDINGS.md)). The
  yield bonus is what lifts fish above 1 at all.
- **The Prospector stacks with only one other gathering bonus.** That bonus is the character
  mode's multiplier (`tune::M_GATHER`); the tool tier only decides what can be gathered.
  Nothing else adds gathering yield or speed, and gold, experience, rewards, eggs and loot are
  never multiplied.

## 4. Alchemist (measured at 2 pieces and on a test set; T10 4 pieces projected)

**Setup.** A party of four (Knight, Paladin, Archer, Mage) played by the resident brain farms
a dungeon once in each of 64 worlds. Each member carries 60 health potions.

**Columns:**

- "Drinks": a potion cooldown begun.
- "Used up": the potion count fell in that tick, which leaves out what a death takes.
- "Kept": drinks that used nothing up.
- "Gold": counted at the shop price (1,000 a potion).
- Per-hour figures are per character-hour inside the dungeon.

**Comparisons.** The T10 rows compare the same gear, the Alchemist armour and the Ring of
Equilibrium, with and without the Alchemist row. The tier-4 rows use a test set made of each
member's own tier-4 weapon, ability and armour and the tier-4 Health ring, with 0, 2, 3 or 4
rows of the bonus.

| Worn | Cleared | Seconds a run | Deaths a run | Deaths /h | Hits taken /h | Drinks /h | Used up /h | Kept /h | Gold kept /h | Gold saved /h vs no bonus |
|---|---|---|---|---|---|---|---|---|---|---|
| Riftbloom Hollow, T10, Alchemist armour + Ring of Equilibrium, no Alchemist bonus | 54/64 | 126 | 2.25 | 30.0 | 2976.0 | 143.6 | 143.6 | 0.0 | 0 | 0 |
| the same, Alchemist 2 pieces (+15% potions) | 56/64 | 72 | 1.70 | 30.2 | 3300.2 | 158.5 | 158.2 | 0.3 | 277 | -14624 |
| Quarantine Sector, tier 4, level 12, no bonus | 64/64 | 45 | 0.09 | 1.9 | 3284.5 | 12.7 | 12.7 | 0.0 | 0 | 0 |
| the test set, 2 pieces | 64/64 | 45 | 0.09 | 1.9 | 3329.0 | 12.7 | 12.7 | 0.0 | 0 | -13 |
| 3 pieces | 64/64 | 45 | 0.09 | 1.9 | 3329.0 | 12.7 | 12.7 | 0.0 | 0 | -13 |
| 4 pieces | 64/64 | 45 | 0.09 | 1.9 | 3329.0 | 12.7 | 10.2 | 2.5 | 2542 | 2528 |

Findings:

- **2 pieces (measured): no measurable change at this sample.** A potion restores 15% more
  (pinned in `equipment_utility.rs`), but the brain drinks below a health threshold whenever
  its cooldown allows. With 64 worlds the differences sit inside run-to-run spread: one changed
  potion changes the whole run. That holds for potions drunk (144 against 159 an hour), potions
  used up and deaths an hour (30.0 against 30.2). Gold saved by the 2-piece bonus in farming:
  none measurable.
- **3 pieces (measured on the test set): no change in farming.** The resident brain drinks no
  tinctures and eats no food in a dungeon. The 20% longer duration is pinned by the fast tests.
- **4 pieces (measured on the test set at tier 4).** About 20% of drinks were kept, against the
  15% roll, over a small count: Quarantine Sector at tier 4 barely threatens a party of four,
  at 12.7 drinks an hour. That came to about 2,500 gold an hour a character.
- **4 pieces at T10 (projected): about 21,500 gold an hour a character.** The calculation is
  15% of 143.6 drinks an hour, or 21.5 potions, at the shop price. This is large next to the
  other utility bonuses. It is moot while a fourth piece cannot be worn, but it should be
  weighed before any 4-piece Alchemist becomes wearable.

## 5. Poison chains (measured)

**Setup.** An Assassin in the T10 kit wears one of the three items and kills one poisoned enemy
in a field of held enemies. It then stands for 25 s while what the kill set off runs. Each
setting runs in 8 worlds.

**Columns:**

- Quantiles are least / median / 90th / most.
- "Enemies poisoned": enemies ever Poisoned.
- "Chain size": a chain's infections (S35 only; today has no chains for Black Plague and
  Widow's Tear).
- "Events": the server events of a tick, counted as new volleys, devices placed and deaths.

| Item | Field | Rules | Enemies poisoned | Deaths | Devices | Chain size (infected) | Deepest | Most events a tick | Mean events a tick |
|---|---|---|---|---|---|---|---|---|---|
| The Black Plague (4) | 14x14, 0.9 tiles apart, 400 health | today | 13 / 91 / 99 / 118 | 12 / 71 / 86 / 92 | 1 / 17 / 22 / 26 | - | - | 11 | 0.08 |
| The Black Plague (4) | 14x14, 0.9 tiles apart, 400 health | S35 | 60 / 63 / 65 / 65 | 37 / 42 / 59 / 66 | 25 / 29 / 34 / 41 | 59 / 62 / 64 / 64 | 5 | 8 | 0.10 |
| The Black Plague (4) | 16x16, 0.6 apart, 60 health | today | 34 / 34 / 34 / 34 | 33 / 33 / 33 / 33 | 2 / 2 / 2 / 2 | - | - | 23 | 0.05 |
| The Black Plague (4) | 16x16, 0.6 apart, 60 health | S35 | 38 / 41 / 41 / 41 | 81 / 83 / 83 / 83 | 13 / 14 / 15 / 15 | 37 / 40 / 40 / 40 | 5 | 24 | 0.13 |
| The Black Plague (4) | 12x12, 1.5 apart, 400 health | today | 6 / 26 / 33 / 33 | 5 / 22 / 28 / 28 | 1 / 8 / 12 / 12 | - | - | 4 | 0.03 |
| The Black Plague (4) | 12x12, 1.5 apart, 400 health | S35 | 33 / 34 / 34 / 34 | 22 / 24 / 25 / 25 | 16 / 17 / 18 / 18 | 32 / 33 / 33 / 33 | 5 | 4 | 0.05 |
| The Black Plague (4) | 24x24, 0.8 apart, 200 health | today | 17 / 17 / 161 / 197 | 16 / 16 / 159 / 179 | 2 / 2 / 25 / 31 | - | - | 12 | 0.08 |
| The Black Plague (4) | 24x24, 0.8 apart, 200 health | S35 | 65 / 65 / 65 / 65 | 88 / 95 / 100 / 106 | 47 / 53 / 54 / 55 | 64 / 64 / 64 / 64 | 5 | 12 | 0.20 |
| Widow's Tear | 14x14, 0.9 tiles apart, 400 health | today | 13 / 13 / 13 / 13 | 1 / 1 / 1 / 1 | 1 / 1 / 1 / 1 | - | - | 1 | 0.00 |
| Widow's Tear | 14x14, 0.9 tiles apart, 400 health | S35 | 54 / 65 / 65 / 65 | 34 / 48 / 48 / 51 | 21 / 29 / 31 / 33 | 53 / 64 / 64 / 64 | 5 | 8 | 0.10 |
| Widow's Tear | 16x16, 0.6 apart, 60 health | today | 34 / 34 / 34 / 34 | 33 / 33 / 33 / 33 | 2 / 2 / 2 / 2 | - | - | 23 | 0.05 |
| Widow's Tear | 16x16, 0.6 apart, 60 health | S35 | 57 / 60 / 60 / 60 | 86 / 88 / 88 / 88 | 19 / 19 / 19 / 19 | 56 / 59 / 59 / 59 | 5 | 24 | 0.14 |
| Widow's Tear | 12x12, 1.5 apart, 400 health | today | 6 / 6 / 9 / 9 | 1 / 1 / 5 / 5 | 1 / 1 / 2 / 2 | - | - | 4 | 0.00 |
| Widow's Tear | 12x12, 1.5 apart, 400 health | S35 | 17 / 29 / 32 / 32 | 8 / 18 / 19 / 19 | 7 / 15 / 16 / 16 | 16 / 28 / 31 / 31 | 5 | 4 | 0.04 |
| Widow's Tear | 24x24, 0.8 apart, 200 health | today | 17 / 57 / 138 / 161 | 16 / 42 / 122 / 152 | 2 / 13 / 22 / 24 | - | - | 12 | 0.10 |
| Widow's Tear | 24x24, 0.8 apart, 200 health | S35 | 65 / 65 / 65 / 65 | 72 / 84 / 84 / 95 | 42 / 53 / 53 / 54 | 64 / 64 / 64 / 64 | 5 | 12 | 0.17 |
| Vial of Black Rot | 14x14, 0.9 tiles apart, 400 health | today | 18 / 22 / 22 / 22 | 0 / 1 / 1 / 1 | 1 / 2 / 2 / 2 | 17 / 21 / 21 / 21 | 2 | 1 | 0.00 |
| Vial of Black Rot | 14x14, 0.9 tiles apart, 400 health | S35 | 5 / 9 / 9 / 9 | 0 / 1 / 1 / 1 | 1 / 2 / 2 / 2 | 4 / 8 / 8 / 8 | 2 | 1 | 0.00 |
| Vial of Black Rot | 16x16, 0.6 apart, 60 health | today | 160 / 160 / 160 / 160 | 159 / 159 / 159 / 159 | 21 / 21 / 21 / 21 | 159 / 159 / 159 / 159 | 3 | 65 | 0.24 |
| Vial of Black Rot | 16x16, 0.6 apart, 60 health | S35 | 25 / 25 / 25 / 25 | 96 / 96 / 96 / 96 | 12 / 12 / 12 / 12 | 24 / 24 / 24 / 24 | 3 | 36 | 0.14 |
| Vial of Black Rot | 12x12, 1.5 apart, 400 health | today | 6 / 9 / 9 / 9 | 0 / 1 / 1 / 1 | 1 / 2 / 2 / 2 | 5 / 8 / 8 / 8 | 2 | 1 | 0.00 |
| Vial of Black Rot | 12x12, 1.5 apart, 400 health | S35 | 5 / 9 / 9 / 9 | 0 / 1 / 1 / 1 | 1 / 2 / 2 / 2 | 4 / 8 / 8 / 8 | 2 | 1 | 0.00 |
| Vial of Black Rot | 24x24, 0.8 apart, 200 health | today | 136 / 142 / 143 / 144 | 108 / 116 / 120 / 121 | 40 / 46 / 47 / 48 | 135 / 141 / 142 / 143 | 3 | 19 | 0.21 |
| Vial of Black Rot | 24x24, 0.8 apart, 200 health | S35 | 5 / 5 / 5 / 5 | 1 / 1 / 1 / 1 | 1 / 1 / 1 / 1 | 4 / 4 / 4 / 4 | 1 | 1 | 0.00 |

**Fighting on.** The same character then keeps firing and casting at the nearest enemy for
30 s in the large field:

| Item | Rules | Enemies poisoned | Deaths | Devices | Chains | Largest chain | Most events a tick | Mean events a tick |
|---|---|---|---|---|---|---|---|---|
| The Black Plague (4) | today | 384 / 425 / 473 / 493 | 352 / 390 / 431 / 470 | 107 / 111 / 121 / 140 | 0 / 0 / 0 / 0 | - | 11 | 0.92 |
| The Black Plague (4) | S35 | 150 / 234 / 294 / 298 | 192 / 304 / 358 / 374 | 108 / 165 / 210 / 226 | 3 / 5 / 7 / 8 | 64 | 9 | 0.83 |
| Widow's Tear | today | 142 / 238 / 266 / 317 | 174 / 233 / 255 / 305 | 55 / 72 / 81 / 94 | 0 / 0 / 0 / 0 | - | 14 | 0.64 |
| Widow's Tear | S35 | 65 / 65 / 65 / 65 | 163 / 167 / 167 / 170 | 52 / 55 / 55 / 57 | 1 / 1 / 1 / 1 | 64 | 5 | 0.56 |
| Vial of Black Rot | today | 332 / 390 / 398 / 408 | 308 / 367 / 376 / 379 | 118 / 153 / 160 / 161 | 4 / 5 / 5 / 6 | 143 | 21 | 0.87 |
| Vial of Black Rot | S35 | 221 / 257 / 272 / 284 | 260 / 276 / 301 / 308 | 87 / 92 / 97 / 99 | 6 / 7 / 8 / 8 | 64 | 14 | 0.72 |

### Black Plague and Widow's Tear

- **Today they spread without limit.** A pool comes from every kill that is not a device's:
  in a held field, every kill by poison ticks.
- **Today's size is erratic.** In the large field the median is 17 poisoned, but some worlds
  run away to 161-197.
- **With S35 every large-field world reaches the 64 cap.** It does so at depth 5 with no enemy
  infected twice.
- **More dies than the chain infects.** Pools still hurt everything in reach, which gives 72
  to 106 deaths.
- **Tough, sparse fields now chain where they did not.** With 400 health, kills by a pool
  continue its chain, so Widow's Tear goes from 13 to 54-65 poisoned and from 1 to 34-51 deaths.
- **Large chain reactions remain.** They are bounded and consistent instead of erratic.

### Vial of Black Rot

The Vial keeps its identity: 3 spreads at full strength, against 5 at 85% for the others. Under
the shared per-death and per-chain limits, though, it is much smaller in dense fields:

| Field | Today | S35 |
|---|---|---|
| Weak and packed | 159 | 24 |
| Large | 141 | 4 |

- **The cause is the 4-target limit.** A Vial pool lives 1.5 s, and its 4 infections rarely
  die from its 60%-power pulses and poison before it is gone. Today it infects everything in
  reach, and the weakest of those die and carry it on.
- **Fighting on is still close to today.** The Vial poisons 257 against 390 in the median
  world, because new kills start new chains.
- **This is a decision for Austin.** The limits are data on the Vial's row (`chain_targets`,
  `chain_total`). If the Vial should keep its large single-kill reactions, its `chain_targets`
  is the number to benchmark. The S35 values are unchanged here.

### Server events

**After one kill.** The largest tick is about the same with S35:

| Field | Item | Today | S35 |
|---|---|---|---|
| Weak and packed | Black Plague / Widow's Tear | 23 | 24 |
| Weak and packed | Vial | 65 | 36 |
| Large | Black Plague / Widow's Tear | 12 | 12 |

The mean events a tick after one kill rise for Black Plague and Widow's Tear (0.05-0.10 to
0.13-0.20), because more of the field dies.

**Fighting on.** Mean events a tick fall with S35:

| Item | Today | S35 |
|---|---|---|
| The Black Plague | 0.92 | 0.83 |
| Widow's Tear | 0.64 | 0.56 |
| Vial | 0.87 | 0.72 |

The most in a tick falls too:

| Item | Today | S35 |
|---|---|---|
| The Black Plague | 11 | 9 |
| Widow's Tear | 14 | 5 |
| Vial | 21 | 14 |

**Rewards.** Each death is credited once: kills equal deaths in the fast tests, two players'
chains included.

## What is measured and what is projected

Measured: every table above, except the following columns and rows.

Projected:

- Prospector "Workings an hour" and "Resources an hour". These assume back-to-back working
  with no travel.
- Prospector 3- and 4-piece rows. These come from a test set that cannot be worn.
- Alchemist 4-piece gold at T10 (15% of measured drinks).
- Black Sun's real-world gain (its effect times the share of damage dealt to Cursed enemies).
- The Echo Chamber ceiling of +15%.

Not measured:

- Alchemist 3- and 4-piece effects in real T10 play (not wearable).
- Tincture and food use in farming (the brain uses neither).
- Real-player potion habits.
