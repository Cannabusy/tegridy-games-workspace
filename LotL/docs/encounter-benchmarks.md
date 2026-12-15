# Encounter benchmarks: every dungeon (2026-12-15)

Measured, resident brain controller (bots dodge poorly; not human times). Every number here
comes from the kernel simulation on commit f08f57d's content: parties of residents played by
the resident brain, who are hurt, drink, die and flee. Nothing is scripted and nobody is
invulnerable. Read the numbers as a relative yardstick between dungeons, not as how long a
person would take.

## Findings

- **No dungeon goes uncleared, but Convergence (danger 20) nearly does.** It was cleared once
  in 30 runs (3%), by the party of eight, in 125 s. The other five parties never cleared it;
  they lost the party within 22-155 s with the boss at 43-100% health (3.67 deaths a run).
  Every other dungeon was cleared in at least half its runs.
- **The hardest after Convergence are Demon Pit (danger 5, 50% cleared, 2.93 deaths a run),
  Blacksite (danger 15, 67%), Witchmire (danger 6, 73%), Rimefather's Hall (danger 9, 73%) and
  Quarantine Sector (danger 4, 77%).** Demon Pit is the deadliest dungeon below danger 20, and
  every party fails it at least once.
- **The easiest: dungeons no run failed.** Forgotten Hamlet (danger 1, 0.03 deaths a run),
  Wolf Den (2, 0.20), The Prime Foundry (8, no deaths in 30 runs), The Everspring (9, 0.40) and
  Dead Observatory (12, 0.50). The Prime Foundry is the only one past danger 2 with no deaths
  at all; it and the other danger 8 event dungeons (Titan's Breach, Dread Court) clear 97-100%
  of the time.
- **Danger 10-20: clear time follows danger closely** (rank correlation 0.93): median clear
  time goes from about 40 s at danger 10-11 to 110-125 s at danger 18-20. Clear share stays at
  67-100% up to danger 19 and falls to 3% at 20.
- **Danger 1-9: danger and clear time hardly line up** (rank correlation 0.35). Witchmire
  (danger 6, 112.5 s) and Bunker 17 (danger 7, 111 s) are the slowest dungeons below danger 17,
  about twice as long as the danger 8-9 event dungeons (51.5-69.5 s) and The Overgrown Crypt
  (danger 9, 42 s). Demon Pit (5) is harder by clear share and deaths than anything up to
  danger 19. Part of this is the gear step: danger 8-9 parties carry the endgame kit (T7 weapon
  and armour, a T5 ring, every elixir), danger 6-7 parties the plain T5-T6 kit (see Method).
- **The gear step at danger 10 shows.** Riftbloom Hollow (10) and Primordial Grove (11), run at
  level 20 in T10, are cleared faster (median 39-40 s) than every danger 8-9 dungeon run at
  level 15-16 in T7.
- **Party size matters more than the mix.** Of the 134 failed runs, 61 were the solo knight,
  24 the knight + paladin pair, 20 mixed four, 16 ranged four, 8 melee four and 5 mixed eight.
  The solo knight never cleared Reflection (0/5) or Convergence. Only 3 runs reached the 900 s
  limit (solo knight and the pair in Riftbloom Hollow, mixed four in The Overgrown Crypt);
  every other failure was the party dying or leaving.
- **Not measured: the three Abyss stages** (The Abyssal Gate, Halls of Cinder, The Hollow
  Throne). They are legendary dungeons: `World::open_instance` refuses them, and the only way
  in is a realm collapsing (`World::close_realm`), so this harness cannot open them. Every
  other dungeon in `content/world.json` (30 of 33) opened and was measured.

## Per-dungeon summary

Six parties x 5 worlds = 30 runs per dungeon, 900 s limit. "Median clear" is over cleared runs
only. Clears by party are in the order solo knight / knight + paladin / mixed four / ranged
four / melee four / mixed eight.

| Dungeon | Danger | Tier | Level, gear | Runs | Cleared | Median clear (s) | Deaths per run | Clears by party (solo knight / knight + paladin / mixed four / ranged four / melee four / mixed eight) |
|---|---|---|---|---|---|---|---|---|
| Forgotten Hamlet (forgotten-hamlet) | 1 | 1 | 3, T1 | 30 | 100% | 31.0 | 0.03 | 5/5 5/5 5/5 5/5 5/5 5/5 |
| Wolf Den (wolf-den) | 2 | 2 | 5, T2 | 30 | 100% | 35.0 | 0.20 | 5/5 5/5 5/5 5/5 5/5 5/5 |
| Goblin Warren (goblin-warren) | 3 | 3 | 8, T3 | 30 | 87% | 48.0 | 1.23 | 4/5 4/5 4/5 4/5 5/5 5/5 |
| Orc Stronghold (orc-stronghold) | 3 | 3 | 8, T3 | 30 | 97% | 37.0 | 0.27 | 4/5 5/5 5/5 5/5 5/5 5/5 |
| Renegade Keep (renegade-keep) | 4 | 4 | 12, T4 | 30 | 93% | 59.5 | 0.40 | 4/5 5/5 4/5 5/5 5/5 5/5 |
| Quarantine Sector (quarantine-sector) | 4 | 4 | 12, T4 | 30 | 77% | 57.0 | 1.30 | 1/5 2/5 5/5 5/5 5/5 5/5 |
| Demon Pit (demon-pit) | 5 | 5 | 12, T5 | 30 | 50% | 61.0 | 2.93 | 1/5 2/5 3/5 1/5 4/5 4/5 |
| Witchmire (witchmire) | 6 | 5 | 13, T5 | 30 | 73% | 112.5 | 1.90 | 3/5 4/5 3/5 3/5 4/5 5/5 |
| Bunker 17 (bunker-17) | 7 | 6 | 14, T6 | 30 | 93% | 111.0 | 0.50 | 5/5 5/5 5/5 3/5 5/5 5/5 |
| Titan's Breach (titans-breach) | 8 | 6 | 15, T7 | 30 | 97% | 55.0 | 0.17 | 4/5 5/5 5/5 5/5 5/5 5/5 |
| The Dread Court (dread-court) | 8 | 6 | 15, T7 | 30 | 97% | 68.0 | 0.20 | 5/5 4/5 5/5 5/5 5/5 5/5 |
| The Prime Foundry (prime-foundry) | 8 | 6 | 15, T7 | 30 | 100% | 58.5 | 0.00 | 5/5 5/5 5/5 5/5 5/5 5/5 |
| Crimson Monastery (crimson-monastery) | 8 | 6 | 15, T7 | 30 | 97% | 67.0 | 0.30 | 4/5 5/5 5/5 5/5 5/5 5/5 |
| The Overgrown Crypt (overgrown-crypt) | 9 | 9 | 16, T7 | 30 | 93% | 42.0 | 0.33 | 4/5 5/5 4/5 5/5 5/5 5/5 |
| Rimefather's Hall (rimefathers-hall) | 9 | 7 | 16, T7 | 30 | 73% | 58.0 | 0.83 | 1/5 3/5 3/5 5/5 5/5 5/5 |
| The Broken Vow (the-broken-vow) | 9 | 7 | 16, T7 | 30 | 97% | 65.0 | 0.17 | 4/5 5/5 5/5 5/5 5/5 5/5 |
| The Everspring (the-everspring) | 9 | 7 | 16, T7 | 30 | 100% | 69.5 | 0.40 | 5/5 5/5 5/5 5/5 5/5 5/5 |
| The Last Noon (the-last-noon) | 9 | 7 | 16, T7 | 30 | 90% | 57.0 | 0.33 | 3/5 4/5 5/5 5/5 5/5 5/5 |
| The Hollow Fields (the-hollow-fields) | 9 | 7 | 16, T7 | 30 | 93% | 51.5 | 0.20 | 3/5 5/5 5/5 5/5 5/5 5/5 |
| Riftbloom Hollow (riftbloom-hollow) | 10 | 10 | 20, T10 | 30 | 83% | 40.0 | 0.67 | 3/5 3/5 4/5 5/5 5/5 5/5 |
| Primordial Grove (primordial-grove) | 11 | 10 | 20, T10 | 30 | 83% | 39.0 | 0.87 | 1/5 4/5 5/5 5/5 5/5 5/5 |
| Dead Observatory (dead-observatory) | 12 | 10 | 20, T10 | 30 | 100% | 77.5 | 0.50 | 5/5 5/5 5/5 5/5 5/5 5/5 |
| Crownless Keep (crownless-keep) | 13 | 10 | 20, T10 | 30 | 90% | 63.0 | 0.60 | 2/5 5/5 5/5 5/5 5/5 5/5 |
| Deadman's Crossing (deadmans-crossing) | 14 | 10 | 20, T10 | 30 | 90% | 70.0 | 0.27 | 2/5 5/5 5/5 5/5 5/5 5/5 |
| Blacksite (blacksite) | 15 | 10 | 20, T10 | 30 | 67% | 63.5 | 1.43 | 1/5 3/5 2/5 4/5 5/5 5/5 |
| Broken Hour (broken-hour) | 16 | 10 | 20, T10 | 30 | 87% | 84.5 | 1.13 | 2/5 5/5 5/5 4/5 5/5 5/5 |
| Hollow Prison (hollow-prison) | 17 | 10 | 20, T10 | 30 | 80% | 103.0 | 1.07 | 2/5 3/5 4/5 5/5 5/5 5/5 |
| Reflection (reflection) | 18 | 10 | 20, T10 | 30 | 83% | 110.0 | 1.37 | 0/5 5/5 5/5 5/5 5/5 5/5 |
| Uncreation (uncreation) | 19 | 10 | 20, T10 | 30 | 80% | 119.0 | 0.80 | 1/5 5/5 4/5 5/5 4/5 5/5 |
| Convergence (convergence) | 20 | 10 | 20, T10 | 30 | 3% | 125.0 | 3.67 | 0/5 0/5 0/5 0/5 0/5 1/5 |

## Method

- Harness: `crates/kernel/tests/dungeon_runs.rs`, test `encounter_benchmarks_every_dungeon`
  (ignored by default). It reuses `run_seeded`, the same harness as
  `real_damage_runs_of_the_slice_dungeons_and_their_peers`: a fresh world, the dungeon opened
  by portal, the party placed at its entrance and handed to the resident brain, the kernel
  stepped at 30 ticks a second until the boss dies by a blow, nobody of the party is left
  inside, or 900 s pass.
- Dungeons: every row of `Content::shipped().dungeons`, read from the content, not a list in
  the test. A dungeon that `World::open_instance` refuses is listed with the reason.
- Parties: the six standard parties of the existing real-damage test (`standard_parties`):
  solo knight; knight + paladin; mixed four (knight, paladin, archer, mage); ranged four
  (archer, mage, wizard, hunter); melee four (knight, warrior, samurai, ninja); mixed eight
  (knight, paladin, archer, mage, warrior, necromancer, hunter, wizard).
- Level and gear by danger (`level_and_gear_for`), taken from the choices of the existing
  real-damage test and class_bench's gear stages:

  | Danger | Level | Gear tier | Where the choice comes from |
  |---|---|---|---|
  | 1 | 3 | T1 | real-damage test (Forgotten Hamlet) |
  | 2 | 5 | T2 | class_bench early stage |
  | 3 | 8 | T3 | between danger 2 and 4 (no earlier choice) |
  | 4 | 12 | T4 | real-damage test (Renegade Keep, Quarantine Sector) |
  | 5 | 12 | T5 | class_bench mid stage (Demon Pit) |
  | 6 | 13 | T5 | real-damage test (Witchmire) |
  | 7 | 14 | T6 | real-damage test (Bunker 17) |
  | 8 | 15 | T7 | real-damage test (Crimson Monastery, danger 8 event dungeons) |
  | 9 | 16 | T7 | real-damage test (danger 9 event dungeons) |
  | 10-20 | 20 | T10 | real-damage test and docs/gameplay.md "Real-damage runs" |

  Danger is the row's `danger` (its `tier` where none is given). Up to T6 the kit is
  `grant_maturity`'s (that tier's weapon and armour, an ability of half the tier, no ring, five
  potions). Past T6 it is `run_seeded`'s endgame kit: that tier's weapon, ability and armour, a
  T5 ring and every elixir. No class sets, no Untiered items.
- Worlds: salts 0-4 for every party (`LOTL_ENC_SEEDS`, default 5, at least 2). Salt 0 is the
  same world as the existing real-damage test's row. The world seed is
  `0xD06 + party size + (salt << 20)`; it is in the CSV.
- Recorded per run (`encounter_clears.csv`): dungeon id, name, danger, tier, party label,
  classes, level, gear tier, salt, world seed, cleared, seconds, deaths, fled (walked or
  recalled out alive), hits taken, lowest boss health left in percent (0 when cleared),
  objective done, minions left. Per dungeon (`encounter_clears_summary.csv`): runs, cleared,
  clear share, median clear time, deaths, fled and hits per run, mean boss health left in the
  runs not cleared, parties that cleared at least once, clears by party.
  `summary_encounters.md` is the plain table above.

## How to run

From `LotL/`:

```
LOTL_BENCH_OUT=/path/to/folder LOTL_BENCH_THREADS=2 \
  cargo test --release -p lw-kernel -j 2 --test dungeon_runs encounter_benchmarks_every_dungeon -- --ignored --nocapture
```

`LOTL_BENCH_OUT` defaults to `target/bench`; `LOTL_BENCH_THREADS` (default 2) is the number of
runs played at once; `LOTL_ENC_SEEDS` the worlds per party. The run that made this page wrote
to `/home/claude/bench-int` beside the class benchmark outputs: 900 runs on 2 threads in 97 s
(the build was already done). The results do not depend on the thread count.

## Limits

- Bots dodge poorly. A person would clear faster and die less; a party that fails here may be
  fine for people. Compare dungeons with each other, not with human play.
- Five worlds per party: a clear share of 4/5 against 5/5 is within luck. The per-dungeon
  shares (30 runs) are steadier than the per-party ones.
- The level and gear per danger is one choice; danger 3 is interpolated and danger 5 shares
  level 12 with danger 4. The step from the plain kit (T6 and under) to the endgame kit (T7
  and over, with ring and elixirs) between danger 7 and 8, and to level 20 T10 at danger 10,
  moves clear times as much as danger does.
- Boss health grows with party size in dungeons (`PARTY_HP_PCT`), so a larger party is not
  simply more damage.
- The Abyss stages are not measured (see Findings).
- Building a world generates its realms' islands on parallel threads inside the terrain code,
  so a run briefly uses more cores than `LOTL_BENCH_THREADS` while each world is built.
