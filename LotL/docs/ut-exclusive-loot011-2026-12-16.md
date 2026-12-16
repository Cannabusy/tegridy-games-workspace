# LOOT-011 / LOOT-014: Untiered exclusives off the general pool (candidate `--ut-exclusive`, off) (2026-12-16)

## The question

World event bosses (1 in 400 kills, 1 in 200 in a holiday season) and the Abyss's last boss
(1 in 1,000 per player rewarded) drop from the general Untiered pool. That pool takes every
Untiered item a class can wear. So 174 of 177 "exclusive" Untiered items, the ones with their own
dungeon table rows or a boss-taught recipe, also drop from it (LOOT-014). The S45 acquisition
review ([acquisition-review.md](acquisition-review.md)) put the 119 flagged items into batches
A-G, and LOOT-011 waited on a decision.

Austin, 2026-12-15 §1: "Preserve exclusive acquisition paths for genuinely special equipment.
Do not silently redistribute existing item probabilities." On 2026-12-16 he said Legendary,
Divine and special drops should be really rare.

## What was built

The review's recommendation is batches A, B, C, E and F. Those are 95 items, each with its own
dungeon row or recipe, recommended for a class. The candidate applies it the second way the
review describes, **with no redistribution**:

- When the general pool picks one of the 95 (`sources::exclusive_candidates`), it **rolls a blank**
  instead of dropping it (`World::general_untiered`, used by the event boss, the Abyss killer and
  the throne room).
- Every other item keeps exactly the chance it has today, kill for kill, from the same roll.
- The 95 keep their own dungeon rows and recipes, so their chance from their home does not change.
- Batches D (partly sourced sets) and G (rings outside sets) stay general, as the review advised.

The flag is `--ut-exclusive` (`EconConfig::ut_exclusive`; `EconConfig::FLAGS` now has 10). There
is no protocol change.

## Effect

| | Live | `--ut-exclusive` |
|---|---|---|
| General-pool picks that drop | 100% | **56%** (measured 55.95% over 40,000 picks; the review's 43.87% moved out) |
| A world event boss gives an Untiered piece | 1 in 400 | **1 in 713** (holiday 1 in 200 to 1 in 356) |
| The Abyss throne gives an Untiered piece, per player | 1 in 1,000 | **1 in 1,782** |
| Chance of any one of the other 82 pool items | unchanged | unchanged |
| The 95 exclusives | from their home **and** the pool | from their home only (dungeon row or recipe) |

## Checks

`kernel/tests/ut_exclusive.rs`:
- The flag parses. The blanked set is exactly batches A, B, C, E and F of the review (95 items),
  none from D or G, and each keeps a source besides the general pool.
- Off, every pick is live. On, only the exclusives turn into blanks, and every other pick drops
  exactly as before; 55.95% of picks still drop.

The drop calculator has a "LOOT-011 Untiered exclusives off the general pool" switch: runs blank
the same picks, and the exact panel scales the Untiered line. `build.py --test` passes.

## Decision asked of the reviewer

Switch `--ut-exclusive` on, or keep the pool as is. Recommendation: on. It is what the review
recommended, it redistributes nothing (Austin's §1), and it makes the rarest drops in the game
rarer, in line with his 2026-12-16 direction.
