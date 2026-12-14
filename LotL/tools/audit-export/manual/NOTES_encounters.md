# Encounter benchmark notes (LotL @ f22b704)

Companion to `encounter_benchmarks.csv`. Paths are relative to `LotL/`.

## What the measured rows are
- **Source:** `docs/gameplay.md#Real-damage runs (protocols 75-76, table of protocol 87)`. The harness is `crates/kernel/tests/dungeon_runs.rs`.
  - Parties are resident AI bots and nothing is scripted. Bots dodge poorly, so read rows against the older yardstick dungeons, not as human times.
- **Gear:**
  - Tier-4 dungeons: level 12, T4.
  - All others: level 20, T10 weapon and armour, T8 ability, T5 ring, all elixirs. No sets and no Untiered, except the "class sets" Convergence rows.
- **Dates:** the doc gives none for most rows. The Grove and Keep rows were added 2026-12-14 (`docs/main-chat-work-log.md#1`, `#4`).
- **Event dungeon party counts:** from `docs/main-chat-work-log.md#9` (2026-12-14, protocol 97).
  - Gear: level 15, T7 (level 16 for Rimefather's Hall).
  - At level 14 with T6 gear, most parties died.
- **Danger column:** blank where `content/world.json` sets only `tier`.

## Theoretical rows
- Event boss rows (hp 5000% of `monster_hp(6)`, base XP 38,000, 1200 s lifetime) are computed from configured values, not measured.

## Key readings
- **Convergence (danger 20):**
  - Cleared once in nine runs, by the mixed eight with 5 deaths.
  - Every party of four loses in 23–45 s. Class sets do not fix it: the best was the boss at 57%.
  - The D2 log says a mixed eight may need up to 7 worlds.
- **Quarantine Sector:** every party of 4+ clears it. One disconnect in a four loses the run.
- **Rimefather's Hall (tier 7, danger 9):** the hardest event dungeon, 3/6 parties. Two parties ran out the 600 s clock (`crates/shared/src/dungeon.rs::LIMIT_SECS`).
- **Knight + paladin pairs** fail where a solo knight clears (Renegade Keep, Riftbloom, Grove).
  - Party HP scaling (+70% per extra player, `crates/kernel/src/config.rs::PARTY_HP_PCT`) is the likely cause. This is not verified.

## Gaps (null / not measured)
- No measured clear times for: wolf-den, goblin-warren, orc-stronghold, demon-pit, the Abyss stages, overgrown-crypt, or the event dungeons (only clear counts).
- No human-player benchmarks anywhere.
- No per-encounter drops-per-hour or gold-per-hour measurements. Farming yield is theoretical only (see `progression.json`).
- No dungeon exists for 9 of 20 danger levels (`docs/content-status.md`).
- No dungeon exists for 4 of 8 event bosses (heartrender, bloom-warden, sun-wyrm, hollow-harvester).
