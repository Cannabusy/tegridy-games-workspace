# Unresolved decisions for the consolidated balancing and economic audit

Everything below is open. Nothing listed here was decided, priced or made live while building
this package. Measured, exact and projected figures are labelled; the reports named in each
line hold the method and the full tables (in `reports/` unless another file is named).

## Loot

1. **Adopt the candidate loot configuration or not** (`loot_candidate_comparison.md`). The
   candidate is off unless a server starts with `--loot-candidate`. Measured against live:
   realm danger 20 tiered gear rises from 110 to 150 per 1,000 kills, Convergence drops 14%
   more, Rare-or-better drops 18-52% more depending on the source.
2. **A side effect of the candidate**: the seven danger 8-9 event dungeons move from ring
   rows 6-7 to rows 8-9, which lowers their potion chance from 10.5% to 9% (exact).
3. **Choices made by the implementer, for confirmation** (`reports/loot-config.md` §6 and §9):
   the set quality profile (`Q_SET`: Rare 70%, Legendary 28.5%, Divine 1.5%), the signature
   uniques' candidate finish (fixed Rare, no unique enchantments), megarares and seasonal items
   left plain until each is set, and which inputs the danger selection moves.
4. **The 119 proposed acquisition classes** (`untiered_source_register.md`, "Flagged"): 94
   general items that also drop from bosses only (proposed boss-exclusive) and 25 with
   non-boss monster rows (proposed dungeon). Proposals only; no probability moved.
5. **Boss Divine rate, measured against exact**: 0.758% measured against 0.735% exact. Within
   what the sample allows is not yet shown; unexplained.

## Equipment

6. **Prospector and Alchemist 3- and 4-piece bonuses cannot be worn.** Both are shared sets
   with two wearable pieces (armour and ring), so only the 2-piece bonuses apply. Options: give
   the sets more pieces (new items need approval), move the 3- and 4-piece effects to the
   2-piece level, or drop them.
7. **Alchemist's 2-piece bonus** (+15% health and mana potion effect) made no measurable
   difference in the benchmark; the projected value of the unwearable 4-piece (15% chance not
   to consume) is about 21,500 gold an hour. Prospector's 2-piece measured +15% gathering yield
   (`reports/equipment-measurements.md`).
8. **Echo Chamber against Architect's Seal**: Echo Chamber adds 13.4% weapon damage and beats
   the Seal on 18 of 20 ability builds; for 15 classes the best ring
   other than the Seal is Echo Chamber (`reports/unique-utility.md` §4.6).
9. **Equilibrium** costs 13 classes 4-11% of their weapon damage.
10. **The six signature uniques' numbers** (`reports/unique-utility.md` §5 and §6, proposals only):
    Event Horizon's Singularity adds 0-1.4% on one target because it opens at full reach;
    Mantle of Creation heals each ally 9-11% of health a minute in a party with no healer;
    Architect's Seal's effect is +0.7% to +21.3% by class; the Vial clears a dense field 70%
    faster than T10 (lower `chain_targets` if that is too fast). Realitybreaker and The Origin
    look in line. The budgets written in `reports/unique-rewards.md` differ from what was
    measured.
11. **A pet's kill starts a Vial of Black Rot chain** (pets count as their owner's blows).
    Intended or not.
12. **Fishing gave one fish every time** (FINDINGS.md 26): fixed live in S47 at Austin's
    request (1-3 fish now; species fix in its own revertable commit c60ef39). Open: fish values
    now that yields are real (T6 rod about 3.75M value an hour, projected), keep or revert the
    species fix (`docs/fishing-rng-correction.md`).

## Classes and encounters

13. **Druid melee forms** (Wolf and Bear turn a 9.6-tile wand into a 2-tile claw), **Bard**
    (its Ballad adds range, not damage) and **Summoner** (wisps add little) are real
    weaknesses; Wizard is overstated by the benchmark; Mage was the Veil staff (fixed) plus
    Banish never being cast; Assassin was a controller artefact
    (`reports/combat-investigation.md`). No class was rebalanced.
14. **Convergence**: The Architect is beaten 86-99 times in 100 solo by dodging controllers,
    but parties clear Convergence 0 of 60 with the resident brain and 1 of 30 in the encounter
    benchmark, because danger 20 applies to the whole trash roster.
15. **Demon Pit** (danger 5) clears in 50% of standard-party runs, the lowest after
    Convergence; Blacksite 67%, Witchmire and Rimefather's Hall 73%
    (`reports/encounter-benchmarks.md`).

## Pets

16. **The egg formula** (A, B, C or another) and its **eight sub-decisions**: tier or danger,
    the incubator's Divine and Legendary prices, Forager, hatching up, duplicates, residents'
    eggs, telemetry (`reports/pet-economy-investigation.md` §9). Today tier 19 and up gives only
    Divine eggs. *(2026-12-15, S46: telemetry done (live); Formula C by danger, Legendary and
    Divine off the incubator, and a cap on hatching up built as options, off by default and
    measured; the choices are listed in §11.11 of that report.)*

## Economy and Market

17. **Final prices, drop rates and monetization**: none set. Market category buy limits are
    removed (S34); the global Market is design only.
18. **Mode conversion location check, mode segregation, seasons replacing the event rotation**
    (FINDINGS.md 9, 11, 13): still open.

## Infrastructure

19. **The 24-hour soak** is deferred, not waived; it must pass before production. Future load
    tests must also cover two 1,000-player worlds on one machine, dungeons and world transfers
    under load, and the intended production hardware (`reports/performance-1000-report.md`).

## Measurement limits to keep in mind

- Survival figures from the shared benchmark harness (`class_benchmarks/class_survival.csv`)
  are shaped by the monster leash: the scripted controller drifts out of range and the pack
  fights only about a third of each run. Damage-taken rows read low (`reports/unique-utility.md`
  finding 10;
  `reports/class-benchmarks.md` Limits).
- The scripted controller does not dodge; the resident brain dodges poorly. No figure here is
  a human time.
- The three Abyss stages open only when a realm collapses and are not in the encounter
  benchmark.

## Economy architecture (S48, 2026-12-15)

- **E1. Default-worth cap**: `town::VALUE_CAP` (2B) still clips default worths (a Divine
  unique T10 weapon is 27B uncapped). Lifting it changes Shop prices, insurance and residents'
  listing prices; the Market's price limit is already technical (`MAX_PRICE` raised).
- **E2. Guide band**: keep the 1/4..4x band or run `--guide-unbounded` (candidate, off). Unit
  test: after trades at 50,000 the unbounded guide follows, the live one stays at 4x the default.
- **E3. Plain listings**: adopt the `town::listing` proposal (keep rarity in the code) or not,
  and how to handle a rollback (`reports/market-normalization-review.md`).
- **E4. Residents' listing prices** for enchanted gear (rarity-inflated guide on a plain
  listing) and whether residents buy at all, with what gold
  (`reports/gold-generation-model.md`, options 1-3).
- **E5. Gold issuance by stage**: free time-gated gold is 46,000 a day, flat; it is above the
  beginner target and below late, endgame and exceptional targets for anyone playing more than
  about an hour a day. Kill gold and NPC selling do not exist.
- **E6. Abuse thresholds** (`watch::THRESHOLDS`, provisional) and chargeback policy
  (`reports/monetization-architecture.md`).

## Loot, pets and correctness (S45-S47, 2026-12-15)

- **L1. Witchmire potions**: 12% (restored to the tier row) or 10.5% like the other event
  dungeons, under the candidate.
- **L2. Acquisition review** (`docs/acquisition-review.md`, batches A-G): which batches to
  apply, and whether moved items redistribute their odds or keep them.
- **P1. Egg formula C** numbers; danger or tier for dungeons; the incubator option; hatch-up
  under C (live, no-divine, off); Forager; duplicate-pet sinks; residents selling eggs.
- **C1. Seasonal availability** options A-G (`docs/seasonal-availability-review.md`).
- **C2. Other always-zero `below` draws** in world layout (world.rs and dormancy.rs): reported,
  not fixed, because fixing them changes generated worlds.
- **T1. Telemetry overlap**: `economy.tsv` gained resident and tester egg columns (S46) while
  S48 moved residents to `economy-residents.tsv`; pick one home for resident egg counts.
