# GATH-004: optimized gathering against ordinary (2026-12-16)

GATH-004 asks that optimized gathering bonuses not trivialize the investment, while tool and
skill progression stay. The reviewer's ratio, from REV-017's priority list and register target:
an optimized setup stays within about **1.5x** an ordinary one.

## What a gatherer can improve

| Lever | What it does | Investment? |
|---|---|---|
| Pickaxe / rod tier | Which veins and fish a player can work: a pickaxe reaches one metal past its own, and a rod of tier t lands the first t+2 fish. It does not change the rate | Yes: tool progression, kept as is |
| Gathering skill | None exists | - |
| Prospector set | 2 pieces: +15% yield. It is the only row in the content that gives gathering (`gather_yield_pct`); no row gives `gather_speed_pct` | Yes |
| Movement speed (SPD) and the route | How fast a player walks between veins | Character, not gathering gear |

The S36 projection of a 3- and 4-piece Prospector (+15% speed, +41.5% yield) **can never be
worn**. The set's four pieces are three armours (robe, plate, leather) and a ring, so two is the
most anyone can wear. `econ_progression::MINERS` still used that projection for "optimized",
which is where the GATH-003 figure of 1.8x came from. It now uses what can be worn: Prospector 2
pieces.

## Measured (candidate gathering as deployed; `measure_gathering`, 5 realms of a 210-seat world)

Ordinary is SPD 25, no Prospector and a winding path. Advanced is SPD 50 and Prospector 2. Optimized
is SPD 75, Prospector 2 and a tight route.

| Node | Ordinary / advanced / optimized per hour | Optimized / ordinary |
|---|---|---:|
| Copper | 389 / 486 / 514 | 1.32x |
| Iron | 350 / 448 / 476 | 1.36x |
| Silver | 341 / 430 / 457 | 1.34x |
| Gold | 311 / 400 / 421 | 1.35x |
| Cobalt | 289 / 368 / 387 | 1.34x |
| Crimsonite | 251 / 318 / 336 | 1.34x |
| Riftstone | 203 / 255 / 268 | 1.32x |
| Coal | 229 / 307 / 330 | 1.44x |
| Fish (no candidate: 3 s working) | 561 / 878 / 1,080 | 1.93x |

**Every ore and coal is inside 1.5x (1.32-1.44x).** Of that, gear is +15%. The rest is walking
speed and the route, which the candidate's 20-36 s workings keep small.

Fishing is 1.9x because its working is still 3 s, so walking between spots is most of its time.
That goes with fish value under GATH-006, not here.

## Guard

`kernel/tests/gathering.rs` `gathering_gear_cannot_trivialize_the_work` counts every set's
gathering yield and speed at the most pieces that can be worn together. It checks that the gear
share stays at or under 1.5x, and it fails on any new gathering bonus so GATH-004 is remeasured.

No numbers in the game were changed.

    cargo test --release -p lw-kernel --test econ_progression measure_gathering -- --ignored --nocapture
