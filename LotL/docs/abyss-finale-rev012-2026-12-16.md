# REV-012: the Abyss finale row (candidate `--abyss-finale`, off) (2026-12-16)

The reviewer decided, in REV-012, that the Abyss's last boss gets a row of its own. It is not the
danger-20 boss row. The Abyss stays the best single reward, but it is no longer a Divine fountain.

Today every player in the throne room gets three T8 pieces on the chained `loot::Q_FINAL_*` odds.
That is about **0.69 Legendary and 0.16 Divine a clear**, or one Divine every 6 clears.

The reviewer's targets per clear are about 0.10-0.20 Legendary and 0.015-0.03 Divine, so a Divine
comes roughly every month or two of daily clears. Measured per hour against the real clear time,
the finale should beat danger-20 endgame ordinary farming by no more than 2x.

## What was built

| Part | Where |
|---|---|
| Own piece (at least Rare): Legendary 5%, Divine 0.75% | `progression::FINALE_OWN` = `[0, 0, 942500, 50000, 7500]` ppm |
| Each of the other two (at least Uncommon): Legendary 2.5%, Divine 0.375% | `progression::FINALE_OTHER` = `[0, 600000, 371250, 25000, 3750]` ppm |
| All three: **0.10 Legendary and 0.015 Divine a clear** (one Divine in 67 clears) | `progression::finale_per_clear` |
| Draw: the same class, slot, tier and enchantments as live from the same roll; only the rarity comes from the row | `item::drop_final_boss_with` |
| Both throne paths: the killer (`World::roll_loot`) and everyone else in the room (`legendary_stage_cleared`) | `world.rs` |
| Flag | `--abyss-finale` (`EconConfig::finale`; `EconConfig::FLAGS` now has 9) |
| Drop calculator: a "REV-012 Abyss finale row" switch for runs, expected Legendary and Divine lines in the exact panel, and an Abyss finale table in the Economy panel with clear time, collapse cycle and danger-20 kill rate as inputs | `tools/drop-calc` (`Sim::finale`, `set_finale`, `economy_json` `finale`) |

There is no protocol change: the client never rolls loot.

Tests are in `kernel/tests/abyss_finale.rs`:
- The flag parses, and with it off the throne's pieces are bit-for-bit live.
- The rows sum to a million, and 200,000 draws land on 0.10 / 0.015. Live draws stay above
  0.6 / 0.12, and both give the same pieces apart from rarity.
- A real collapse and clear through the game, with the row on and off, gives the killer the same
  three pieces with their rarity drawn from the row.

The drop calculator's `build.py --test` passes, including the economy JSON check of the finale rows.

## Measured: the real clear and the real cycle

**The clear.** `measure_abyss_clear` collapses a realm with an endgame party inside: level 20,
T10 in every slot, all elixirs. That is the only way in (`World::close_realm`). The run then times
all three stages, from the collapse to the throne boss's death, with 10 worlds per party size.

| Party | Cleared | Median clear | Range |
|---|---:|---:|---|
| 5 (mixed) | 9 / 10 | **203 s** | 176-219 s (one party wiped at the throne) |
| 8 (mixed) | 10 / 10 | **156 s** | 152-168 s |

These are bot parties, which walk straight through. Players will be somewhat slower. The
calculator's default clear is 3.4 min.

**The cycle.** The Abyss cannot be farmed back to back. A realm collapses only after 90 elites from
ring 2 out. `measure_collapse_cadence` ran a 175-resident world for 4 world-hours. Realm collapses
came 44, 52 and 53 minutes apart in the same realm, about one every **50 minutes per realm**. Across
the whole world (3 realms up) that was about 2.4 an hour. Players killing elites too make it faster.

## Against danger-20 endgame ordinary farming

Danger 20 on rarity B at 2,600 kills an hour gives 0.200 Legendary/h and 0.0286 Divine/h (one in
35 h).

| Per hour | Legendary/h | Divine/h | x D20 ordinary (L / D) |
|---|---:|---:|---|
| D20 ordinary farming | 0.200 | 0.0286 | 1.0 / 1.0 |
| **Finale row, one realm's cycle** (50 min: farm D20 until it collapses, then clear) | **0.306** | **0.0447** | **1.53x / 1.56x** |
| Finale row, following every collapse in the world (~2.4/h) | ~0.41 | ~0.061 | ~2.1x / ~2.1x |
| Finale row, the clear minutes alone (3.4 min) | 1.8 | 0.26 | 8.8x / 9.3x |
| Live odds, one realm's cycle | 1.02 | 0.22 | 5.1x / 7.6x |

(Calculator: Economy panel, "Abyss finale"; screenshot
`/mnt/project-files/previews/abyss-finale-rev012/drop-calc-finale.png`.)

**How to read the 2x test.** With the real clear time on its own (3.4 minutes), no row inside the
reviewer's per-clear targets can stay under 2x. At 0.10 Legendary a clear, those minutes earn
1.8 Legendary an hour, 9x the D20 rate. Meeting 2x on clear minutes alone would mean about 0.023
Legendary and 0.003 Divine a clear, one Divine in about 300 daily clears, which would make the
finale pointless. So I measured the finale the way it is played: a realm has to collapse first,
and that is about 50 minutes of D20 play per clear.

On that cycle, the row is **1.53x for Legendary and 1.56x for Divine**, inside 2x.

**REV-017 (reviewer, 2026-12-16):** approved on the cycle measure, and taken down from the first
build's 0.12 / 0.018 to **0.10 / 0.015** a clear, because Austin's rule leans rarer. That keeps
players who chase every collapse in the world near 2x. At this population that is about 2.1x for
both Legendary and Divine. More players killing elites mean more collapses.

At a clear a day, the row gives a Legendary about every 10 days and a Divine about every 67 days,
a little past two months. Live gives about 250 Legendary and 58 Divine pieces a year; the row gives
about 37 and 5.5.

Not changed: the 1-in-1,000 Untiered piece, the throne's materials, the Abyss's other 26 monsters,
and the stage bosses.

Rerun:

    cargo test --release -p lw-kernel --test abyss_finale -- --nocapture
    cargo test --release -p lw-kernel --test abyss_finale measure_abyss_clear -- --ignored --nocapture
    ABYSS_HOURS=4 cargo test --release -p lw-kernel --test abyss_finale measure_collapse_cadence -- --ignored --nocapture
