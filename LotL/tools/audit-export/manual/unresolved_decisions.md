# Unresolved decisions for the consolidated balancing and economic audit

Updated 2026-12-15 for the build on the private test server (bc14a3f, protocol 121). The first
part lists what is genuinely open: nothing in it was decided, priced or made live while building
this package. The last part lists what was settled since the previous package, so it is not
read as still open. Measured, exact and projected figures are labelled; the reports named in
each line hold the method and the full tables (in `reports/` unless another file is named).

All prices, drop rates, rarity multipliers, gold generation rates and monetization values are
provisional until the audit ends. Candidate loot (`--loot-candidate`) and egg Formula C are
built and off by default.

## Loot

1. **Adopt the candidate loot configuration or not** (`loot_candidate_comparison.md`). Measured
   against live: realm danger 20 tiered gear rises from 110 to 150 per 1,000 kills,
   Convergence drops 14% more, Rare-or-better drops 18-52% more depending on the source.
2. **A side effect of the candidate**: the seven danger 8-9 event dungeons move from ring
   rows 6-7 to rows 8-9, which lowers their potion chance from 10.5% to 9% (exact).
   Related: **L1, Witchmire potions**, 12% (restored to the tier row) or 10.5% like the other
   event dungeons under the candidate.
3. **Choices made by the implementer, for confirmation** (`reports/loot-config.md` §6 and §9):
   the set quality profile (`Q_SET`: Rare 70%, Legendary 28.5%, Divine 1.5%), the signature
   uniques' candidate finish (fixed Rare, no unique enchantments), megarares and seasonal items
   left plain until each is set, and which inputs the danger selection moves.
4. **Acquisition classes**: the 119 proposed classes (`untiered_source_register.md`,
   "Flagged": 94 proposed boss-exclusive, 25 proposed dungeon) and **L2**, the acquisition
   review batches A-G (`docs/acquisition-review.md`): which to apply, and whether moved items
   redistribute their odds or keep them. Proposals only; no probability moved.
5. **Boss Divine rate**: resolved 2026-12-17 (BUG-006 Done). The loot_rng audit rerun at
   e60d811 measures 0.7357% and 0.7354% against 0.7350% exact (z 0.35 and 0.22); the 0.758% was
   sampling noise. No decision needed.

## Equipment (S50 measurements not yet run)

6. **Prospector and Alchemist 3- and 4-piece bonuses cannot be worn**: both sets have two
   wearable pieces (armour and ring). Options: more pieces (new items need approval), move the
   3- and 4-piece effects to the 2-piece level, or drop them.
7. **Alchemist's 2-piece bonus** (+15% potion effect) made no measurable difference; the
   unwearable 4-piece's projected value is about 21,500 gold-equivalent an hour. Prospector's
   2-piece measured +15% gathering yield (`reports/equipment-measurements.md`). Utility is to be
   measured separately from combat DPS.
8. **Echo Chamber against Architect's Seal**: Echo Chamber adds 13.4% weapon damage and beats
   the Seal on 18 of 20 ability builds (`reports/unique-utility.md` §4.6).
9. **Equilibrium** costs 13 classes 4-11% of their weapon damage.
10. **The six signature uniques' numbers** (`reports/unique-utility.md` §5 and §6): Event
    Horizon's Singularity adds 0-1.4% on one target (dense groups not yet measured); Mantle of
    Creation heals each ally 9-11% of health a minute with no healer; Architect's Seal +0.7% to
    +21.3% by class; the Vial clears a dense field 70% faster than T10. Realitybreaker and The
    Origin look in line.
11. **A pet's kill starts a Vial of Black Rot chain** (pets count as their owner's blows).
    Intended or not.

## Classes and encounters

12. **Survival figures (D1): decided** by Austin's consolidated directive (§4): the corrected
    S53 rows are primary, with the human-like dodge rows beside them; the old rows are kept
    for history only (the leash defect made them unreadable).
13. **Class weaknesses still standing after the corrected method**: Druid (Wolf and Bear forms
    turn a 9.6-tile wand into a 2-tile claw; 72 health lost per engaged second, the most of any
    class, and dodging barely helps), Bard (Ballad adds range, not damage; 63 per engaged
    second), Summoner (wisps add little), and to a lesser degree Assassin and Archer. Mage
    surviving worse with the dodge at end gear (42.6 to 25.1 s) is unexplained on one seed.
    No class was rebalanced.
14. **Convergence's ordinary enemies (D2)**: the Architect is beaten 86-99 times in 100 solo by
    dodging controllers, but parties clear 1 of 30 with the resident brain and 2 of 30 with a
    human-like dodge; about 75% of killing blows come from trash and the Arbiter. A perfect dodge
    clears 19 of 30, and the trash at danger 13 (test only) clears 18 of 30. Options: keep as
    the pinnacle; an off-by-default candidate lowering the trash's danger or count (not the
    Architect's); or measure first with a controller that dodges like a human and plans its
    route, which is the figure that would decide it.
15. **Demon Pit's demon-spawn (D3)**: the 12 demon-spawn fire the Demon Lord's own two attacks
    at full damage (7.9 bullets/s and 756 damage/s on the row, against 2.2-5.2 bullets/s for
    danger 2-4 minions) and deal 178 of 212 killing blows. Clears: 15 of 30 with the brain,
    20 with a human-like dodge, 28 with all enemies at danger 4 (test only). Options: keep, or
    an off-by-default candidate with a minion-sized attack table.

## Pets

16. **Egg formula (P1)**: Formula C numbers; danger or tier for dungeons; the incubator option;
    hatch-up under C (live, no-divine, off); Forager; duplicate-pet sinks; residents selling
    eggs (`reports/pet-economy-investigation.md` §9 and §11.11). Today tier 19 and up gives
    only Divine eggs. Telemetry is live; Formula C, the incubator change and the hatch-up cap
    are built as options, off by default.
17. **Telemetry overlap (T1)**: `economy.tsv` has resident and tester egg columns while
    residents also have `economy-residents.tsv`; pick one home for resident egg counts.

## Fishing

18. **Fish values now that yields are real.** The T6 rod projects to about 3.75M an hour in
    **item value** (what the fish would sell for), which is not gold entering the economy; the
    two are reported separately. No fish price or gathering yield was changed. Also open: keep
    or revert the species fix (its own commit c60ef39, `docs/fishing-rng-correction.md`).

## Economy and Market

19. **Final prices, drop rates and monetization**: none set. Market category buy limits are
    removed; the global Market is design only.
20. **E1. Default-worth cap**: `town::VALUE_CAP` (2B) still clips default worths (a Divine
    unique T10 weapon is 27B uncapped). Lifting it changes Shop prices and residents' listing
    prices.
21. **E2. Guide band**: keep the 1/4..4x band or run `--guide-unbounded` (candidate, off).
22. **E3. Plain listings**: adopt the `town::listing` proposal or not, and how to roll it back
    (`reports/market-normalization-review.md`).
23. **E4. Residents' listing prices** for enchanted gear and whether residents buy at all,
    with what gold (`reports/gold-generation-model.md`, options 1-3).
24. **E5. Gold issuance by stage**: free time-gated gold is 46,000 a day, flat. Kill gold and
    NPC selling do not exist.
25. **E6. Abuse thresholds** (`watch::THRESHOLDS`, provisional) and chargeback policy
    (`reports/monetization-architecture.md`).
26. **Mode conversion location check, mode segregation, seasons replacing the event rotation**
    (FINDINGS.md 9, 11, 13), and **C1, seasonal availability** options A-G
    (`docs/seasonal-availability-review.md`).

## World layout and infrastructure

27. **C2. Other always-zero `below` draws** in world layout (world.rs and dormancy.rs):
    reported, not fixed, because fixing them changes generated worlds.
28. **The 24-hour soak** is deferred, not waived; it must pass before production. Future load
    tests must also cover two 1,000-player worlds on one machine, dungeons and world transfers
    under load, and the production hardware (`reports/performance-1000-report.md`).
29. **Remaining disk reads on the game thread**: the wants folder every 0.5 s, the restart and
    update files and the tuning file's date every 1 s (`reports/server-pause-investigation.md`).
    They are small and were left in place; moving them too is optional.
30. **Snapshot gaps on lossy links**: from 1% packet loss, the 99th-percentile gap between
    snapshots reaches 285-573 ms at 150-300 ms latency, because the game runs over TCP and a
    lost packet holds back the ones after it (`reports/network-latency-report.md`). Server tick
    times stayed at a 10 ms P99 throughout. A UDP or unreliable channel for snapshots would be
    a larger architectural change.

## Measurement limits to keep in mind

- Every figure is from scripted controllers or the resident brain in the kernel, not human
  play. The human-like dodge is an overlay on the brain, which still walks into packs.
- Survival rows: the old rows were shaped by the leash (the pack fought about a third of each
  run for casters); the corrected S53 rows sit beside them in `class_benchmarks/`.
- One seed for the class survival runs: differences of a few seconds are noise.
- The three Abyss stages open only when a realm collapses and are not benchmarked yet.
- Network figures use latency emulated inside the bot client (the build machine has no
  kernel traffic shaping) against one local server.

## Settled since the previous package (not open)

- **Server pauses of 650-1,090 ms** (both worlds at the same tick, every 90 ticks): cause found
  as file reads and writes for friends, whispers and clans done on the game thread, which wait
  out machine-wide disk stalls. That work now runs on a separate thread; a stalled disk no
  longer holds the game (`reports/server-pause-investigation.md`). Live on the test server.
- **Networking at 30-300 ms** with jitter, loss and reconnects: server tick P99 9-10 ms and
  maximum 17 ms at 200 bots, no missed ticks, no refused rejoins
  (`reports/network-latency-report.md`).
- **Benchmark method**: leash, target choice, Stasis and Banish use and a dodge variant
  corrected in the harness; the game itself did not change. Earlier class "weaknesses" that
  were the controller: the survival of Necromancer, Death Knight, Sorcerer, Soldier, Summoner,
  Warrior, Ninja and Samurai improves sharply with the dodge; Wizard was overstated; Mage was
  the Veil staff (fixed) plus Banish misuse. Assassin's earlier combat-investigation result was
  a controller artefact, though its survival held in the fight is still low (item 13).
- **Fishing gave one fish every time**: fixed live (1-3 fish), at Austin's request.
- **Enemies invisible in dungeons** (Austin's playtest): the server filed each entity's
  snapshot row by a 16-bit position that wraps every 4,096 tiles, and every dungeon lies past
  that, so enemies there were never sent (their bullets were). Fixed; the deaths were real
  server-side hits (`reports/live-bugfixes-2026-12-15.md`).
- **Potion of Recall** could not be used by double-click or put in a quick slot; fixed
  (protocol 121). **Double-click** no longer starts a drag.
- **Client start and login lag**: every sprite skin was built before the window opened (16-19 s,
  7.7 GB). The window now opens at once with a loading card; connecting and building the world
  map no longer freeze the screen (`reports/client-smoothness-2026-12-15.md`).
