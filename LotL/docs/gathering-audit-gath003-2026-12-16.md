# GATH-003 / GATH-005: gathering audit per resource (2026-12-16)

This collects in one place the per-resource audit amendment A §4 asks for. Mining was measured
in S59 ([economy-progression-2026-12-16.md](economy-progression-2026-12-16.md) part 3, test
`measure_gathering`) and fishing in S47
([fishing-rng-correction.md](fishing-rng-correction.md)). This note adds the herb, essence and
kill-ore income by danger and the comparison across professions. The server now runs with
`--gather-candidate` and `--kill-ore-candidate` (REV-002, REV-007).

## Rules that apply to every node (`shared/src/gather.rs`, checked today)

| Item | Value |
|---|---|
| Density | A vein on 1 open tile in 600 (`VEIN_EVERY`), a fishing spot on 1 shore tile in 40 (`FISH_EVERY`). That is 290-870 veins of each metal per realm, and about 800 spots |
| Which metal | The ring's best metal or one of the two below it; each metal spans nine rings (copper 1-9 ... riftstone 19-20). Coal is 1 vein in 7 from ring 9 |
| Capacity | Each node is each player's own: no shared depletion, no racing, no camping |
| Respawn | 600 s per player (`RESPAWN_SECS`). It never binds, because a miner always has a closer fresh vein |
| Action time | Live 3 s. Candidate 20 s (copper) up to 36 s (riftstone), coal 24 s, fishing 3 s (`GATHER_SECS_P121A`) |
| Success | Always |
| Yield | Live 5-25 ore, fish 1-3. Candidate: 16-21% of the ore roll, fraction rolled for, at least 1 (`GATHER_P121A`); fishing unchanged |
| Tools | A pickaxe works veins up to one metal past its own, a rod of tier t lands the first t+2 fish. Tool tier changes nothing else |
| Skill | None: there is no gathering level |
| Prospector | 2 pieces: +15% yield (wearable). 3 pieces: +15% speed and 4 pieces: +25% more yield (not wearable today) |
| Mode multiplier | `tune::M_GATHER` 100% in both modes |
| Residents | Do not gather (no brain code issues `Command::Gather`); all ore and fish are player supply |
| Travel and routes | The real limit. Measured by a greedy route over every vein of the kind in all five realms (S59) |

## Per resource, per active hour (candidate, as deployed)

| Resource | Where (rings) | Ordinary / advanced / optimized per hour | 999 in (advanced) | §4 band | Live, for scale |
|---|---|---|---:|---|---|
| Copper ore | 1-9 | 389 / 486 / 713 | 2.1 h | 450-500 | 5,705 / 8,387 / 13,288 |
| Iron ore | 4-12 | 350 / 448 / 661 | 2.2 h | 425-475 | 4,505 / 6,741 / 10,642 |
| Silver ore | 7-15 | 341 / 430 / 635 | 2.3 h | 400-450 | 4,237 / 6,621 / 10,576 |
| Gold ore | 10-18 | 311 / 400 / 582 | 2.5 h | 375-425 | 3,956 / 6,107 / 9,716 |
| Cobalt ore | 13-20 | 289 / 368 / 533 | 2.7 h | 350-400 | 4,224 / 6,326 / 10,248 |
| Crimsonite ore | 16-20 | 251 / 318 / 472 | 3.1 h | 275-350 | 4,025 / 6,177 / 9,737 |
| Riftstone ore | 19-20 | 203 / 255 / 375 | 3.9 h | 200-300 | 3,537 / 5,444 / 8,753 |
| Coal | 9-20 | 229 / 307 / 446 | 3.3 h | - | 3,233 / 5,043 / 8,064 |
| Fish (all kinds) | shore | 561 / 878 / 1,375 | 1.1 h | - | same (no candidate) |

Ingots are two ore each (plus one coal from cobalt up), so bars come at half the ore rate.

## Kill materials by ring (GATH-005: herbs are not gathered)

There are no herb nodes. Ditch Weed (herb), Iron Ore and Essence drop one at a time from kills
at the ring's percent (`loot::MATERIALS`). The table shows the drop % (herb / ore / essence), then
items per hour at 700 kills an hour (fresh) and 2,600 (endgame). The last column is Iron Ore
with `--kill-ore-candidate` (20% of the live chance).

| Ring | Herb / ore / essence % | Per hour at 700 kills | Per hour at 2,600 kills | Kill ore, candidate (700 / 2,600) |
|---:|---|---|---|---|
| 1 | 12 / 8 / 0 | 84 / 56 / 0 | 312 / 208 / 0 | 11 / 41 |
| 3 | 5 / 14 / 5 | 35 / 98 / 35 | 130 / 364 / 130 | 19 / 72 |
| 5 | 2 / 15 / 11 | 14 / 105 / 77 | 52 / 390 / 286 | 21 / 78 |
| 7 | 1 / 15 / 15 | 7 / 105 / 105 | 26 / 390 / 390 | 21 / 78 |
| 10 | 1 / 13 / 19 | 7 / 91 / 133 | 26 / 338 / 494 | 18 / 67 |
| 15 | 1 / 11 / 24 | 7 / 77 / 168 | 26 / 286 / 624 | 15 / 57 |
| 20 | 1 / 8 / 30 | 7 / 56 / 210 | 26 / 208 / 780 | 11 / 41 |

(Every ring: `cargo test --release -p lw-kernel --test econ_loops print_kill -- --ignored --nocapture`.)
Bosses add `boss_materials` stacks on top, with ore cut to 20% under the candidate.

Findings:
- **Herb is the scarcest kill material past ring 3**: 7 an hour fresh, 26 endgame. Herb now
  feeds only alchemy and cooking, since the candidate recipes (bench, stations, tools) use no
  herb. A tincture or food that needs tens of herbs is hours of income above ring 6. This is
  the alchemy table's cost to watch, under CRAFT-006.
- **Essence** grows with danger (0 to 210 an hour fresh, up to 780 endgame), and is now the
  main upgrade currency (S62).
- **Kill ore** with the candidate is 11-21 an hour fresh, under 5% of mining's iron band, so
  it no longer undercuts mining (GATH-009).

## Fishing against mining (GATH-005, feeds GATH-006)

Fishing is unchanged: 878 fish an hour advanced, 1-3 a working, rod tier sets the species. By
reference value (S47, continuous) it gives 291k an hour with a T0 rod and 3.75M with a T6. At
guide prices, candidate mining gives about 58k an hour for copper (486 x 120) and 3.1M for
riftstone (255 x 12,000). So **early fishing is worth about 5x early mining**, and late fishing
about the same as riftstone. Fish feed only food and the Market. They are no crafting input, so
they do not bypass any crafting cost. P121 §18 says not to nerf fishing, and GATH-006 leaves fish
values to Austin, so nothing is changed. If fishing should sit in the same hours band as mining,
the lever is the working time (3 s now) or the fish reference prices, both his call.

## Open after this

- GATH-004 (optimized stays within about 1.5x ordinary): measured 1.8-1.85x ordinary and 1.45-1.5x
  advanced. Austin has not set the ratio. **Superseded (S67):** "optimized" here used the
  unwearable 4-piece Prospector projection. With what can be worn, it is 1.32-1.44x for ores
  ([gathering-gath004-2026-12-16.md](gathering-gath004-2026-12-16.md)).
- Prospector 3 and 4 pieces cannot be worn today, so their figures are projections. (S67: they
  never can be, because the set is three armours and a ring.)
