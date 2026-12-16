# Stream B: CD-02 to CD-05 (continuation directive, 2026-12-16)

Austin's continuation directive (`continuation-directive-2026-12-16.md`), sections 2-5. Every
change to play below is a **candidate**: nothing is switched on. The one code change that ships
is telemetry (CD-05). Tools and data come out of the audit package (`tools/audit-export`, step 4b):

- `cd02_ut_source_candidates.csv` and `cd02_existing_home_rows_reference.csv` (`tools/valuation/ut_sources.py`)
- `cd03_forge_candidates.csv` and `cd03_forge_factors.csv` (`tools/valuation/forge_candidates.py`)
- `valuation_candidate.csv` (now valued with the CD-02 rows) and `cd02/dr08_specific_item_acquisition.csv`
- `econ-dashboard.html`

## CD-02: home sources for the 49 Untiered pieces only the event pool gave

**Problem.** These 49 pieces came only from the general Untiered pool (world event bosses and the
Abyss). Their endgame Rare median was about 86,000 h.

**Candidate.** Each piece gets one home row in an existing dungeon. That is the existing
`loot` row mechanism: a roll per looter on the clear, divided by 25 under `--ut-rare`. No new
equipment is added and every identity stays as it is.

- Each row's `per_1000` is solved from a target in Austin's category. The basis is the DR-08
  endgame profile: 9 clears an hour, with half the played hour spent in this dungeon.
- Legendary copies take 2.5x as long as Rare and Divine copies 25x (the home-row rarity split).
- Six dungeons that had no loot table get one: Goblin Warren, Orc Stronghold, Renegade Keep, Demon
  Pit, The Overgrown Crypt and Riftbloom Hollow. The Abyss dungeons are left alone.

| Category (mean, Rare) | Pieces | What they are | Homes |
|---|---|---|---|
| Accessible 5-20 h | 5 | Iron Vanguard and Survivor armours: plain stat 2-piece bonuses | Renegade Keep (D4), Quarantine Sector (D4, beside the Survivor garb and ring) |
| Uncommon 20-50 h | 14 | Armours of five 2-piece sets: Alchemist, Revenant, Nullguard, Astral Conductor, Soulbound | Witchmire, Demon Pit, Orc Stronghold, Dead Observatory, Hollow Prison (beside existing set pieces where there are any) |
| Rare 50-150 h | 18 | Pieces of six 4-piece sets, each placed with its set's existing pieces, plus Prospector, kept Rare because +15% gathering yield touches resource supply | The Overgrown Crypt (all of The Forgotten Saint), Dread Court, Rimefather's Hall, Primordial Grove, Prime Foundry, The Broken Vow, Goblin Warren |
| Exceptional 150-350 h | 6 | One-piece signature effects: Mantle of the First Mage, Buda's Blessing, Star of the Rift, Lyre of Legends, The Shepherd's Bell, Sheath of the Empty Hand | The class's own dungeon where one exists |
| Mega-rare 350-1,000 h | 5 | The four power-9 (+315%) weapons and Ring of Equilibrium | Reflection, Broken Hour, Uncreation, Hollow Prison, Witchmire |
| Mythical 1,000-3,000 h | 1 | Riftreaver | Convergence, from The Architect |

Each row's reason (utility, classes, set, competition) is in the CSV.

**Result** (acquisition re-run with the rows; median of the 49, Rare):

| Profile | Before | After |
|---|---|---|
| Endgame | 86K h | 56 h (10-954) |
| Intermediate | 79K h | 70 h |
| Fresh (reach D8) | 160K h | 138K h |

Most of the new homes are D9 or higher, so fresh players still rely on the event pool for them.

**Values.** All 147 rows of the 49 pieces (3 rarities each) were "Beyond mythical (review)",
with a Rare median of 140B gold. Under the candidate the Rare median is 28M gold, and the rows
spread from "Useful progression" to "Mythical jackpot". Examples (Rare / Legendary / Divine):

| Piece | Rare | Legendary | Divine |
|---|---|---|---|
| Iron Vanguard Plate | 750K | 1.9M | 19M |
| Benediction | 42M | 110M | 1.1B |
| Mantle of the First Mage | 88M | 220M | 2.2B |
| Riftreaver | 1.7B | 4.3B | 43B (still "Beyond mythical") |

**Decision for Austin.** The 125 Untiered pieces that already had home rows sit at 253-1,852 h
(median 926 h) on the same metric. That is all Mega-rare or Mythical
(`cd02_existing_home_rows_reference.csv`). The candidate therefore makes the 49 much easier than
their set siblings. For example, Survivor Plate would be 20 h while the Survivor Garb next to it
is 1,852 h. Options:

- (a) Apply the categories to all 174 Untiered pieces. This is recommended, and the same tool
  does it.
- (b) Apply them to the 49 only.

## CD-03: why the forge is fast, factor by factor, and targeted candidates

**Today, one named piece takes this long** (medians, endgame profile, DR-08):

| Piece | Forge, Legendary | Forge, Divine | Drop only, Legendary (mean) | Drop only, Divine (mean) |
|---|---|---|---|---|
| T6 | 2.3 h | 10.6 h | 1,951 h | 37,807 h |
| T10 | 12.3 h | 35 h | 403 h | 3,086 h |

So the forge is 30-800x faster than drops.

The factors, separated:

1. **Existing equipment acquisition: none needed.** The workbench makes a Common piece of the
   class's own design for a tier (`OP_CRAFT`, `bench_item`). The player skips the draw among
   17-38 designs of the tier, and this is the largest single factor. It costs 0.7 h (T6) to
   4.0 h (T10).
2. **Upgrade requirements: certain.** Every forge step succeeds (`OP_FORGE`), so the player
   skips the rarity draw too. From the drop tables, Legendary is about 1 in 400 and Divine about
   1 in 6,000 of a design's drops.
3. **Ore and refined materials (bars)** are most of the forge's hours at endgame. A T10
   Legendary path is 940 bars (11.1 h); the Divine step adds 1,391 bars (16.4 h). They follow
   Austin's §6 hour bands: T10 Common to Divine is 37.5 h.
4. **Essence** is about 10% of the hours at endgame. 2,600 kills an hour at ring 20 brings it in
   fast: a T10 Legendary needs 1,460 essence, 1.2 h.
5. **Enemy resource drops (kill ore):** about 68% of the Iron bars arrive while killing (DR-09),
   so the bar hours above overstate the time for players who kill.
6. **Divine Catalyst:** one, on the Divine step only. At endgame one drops every 7 h on average,
   and it is generic (any item). Under F1 below, this would become the main cost.
7. **Trading:** bars, essence and catalysts are all on the Market, so a richer player turns gold
   into forge hours. The forged piece trades too (Market rarity is on).

**Root cause.** Austin's §6 upgrade hours (2-50 h from Common to Divine) were met exactly. With
a certain workbench and certain steps, those hours are the whole wait. That conflicts with his
later rule of "days to weeks for Legendary, about a month for Divine". The candidates below
change only the Legendary and Divine steps. Gathering, stations and the lower steps stay as
deployed.

| Candidate | T6 Leg | T10 Leg | T6 Div | T10 Div |
|---|---|---|---|---|
| now | 2.3 h | 12.3 h | 10.6 h | 35 h |
| **F1** The Legendary step takes 1 Divine Catalyst; the Divine step 3; catalyst chance 10x → 3x | 18 h (p90 55 h) | 27 h (p90 62 h) | 91 h (p90 162 h) | 114 h (p90 183 h) |
| F2 The Legendary step uses up a second Rare-or-better copy of the same design | 3.4 h | 12.3 h | 11 h | 35 h |
| F3 Success chance: Legendary 25%, Divine 10% (a failed try burns that step's inputs; the item stays) | 4.6 h | 25 h | 38 h | 159 h (p90 419 h) |

All figures are endgame medians.

- **F1 is recommended.** It is one knob (`CATALYST_X`) plus a catalyst count on two steps.
  - At 2-3 active hours a day it lands a Legendary in about 1-2 weeks and a Divine in about 5-8
    weeks, which matches Austin's words.
  - The catalyst stays generic and tradeable, so the Market sets its price.
  - Its cost: tiers converge at Divine (T6 91 h, T10 114 h) because the catalyst wait dominates.
    A per-tier catalyst count can fix that if Austin wants it.
- **F2 barely moves anything,** because Rare copies are common. It is shown as evidence.
- **F3 adds gambling-style variance.** It is not recommended.
- Intermediate players (T6 only in reach) under F1: Legendary 101 h, Divine 543 h, because they
  find catalysts more slowly.

## CD-04: the valuation registry, acquisition and dashboard, shipped together

- The registry has 2,841 rows. It is valued with the CD-02 rows, so no value now rests on an
  effectively unobtainable piece.
- 41 rows are still "Beyond mythical (review)": mostly Divine copies of pieces with no realistic
  route, such as Riftreaver Divine at 43B.
- Unit and stack prices: every stackable row (ores, bars, essence, herbs, potions, elixirs, food,
  the catalyst) is valued per unit, and the dashboard now labels both columns "each".
- The revised guide values and `--uncapped-values` stay off. There are no floors, ceilings or
  buy limits.

## CD-05: live coin telemetry

`economy.tsv` gains four columns per mode: `coin_rolls`, `coin_stacks`, `coin_gold` and
`coin_expected`. Expected means Table B's chance times the mean stack, summed by each roll's own
danger. The coin gold is counted before the mode's currency multiplier, and the minted gold
stays `mint_dungeon_coins` in currency.tsv.

`tools/econ-report` shows a "Dungeon coin stacks" table with:

- rolls, stacks won and win rate;
- gold won against what Table B expects for those rolls;
- gold per clear and per played hour.

How each concern is covered:

- **Residents:** they never roll (the roll is for `Kind::Visitor` only).
- **Testers:** their rolls are left out of the mode counters.
- **Luck:** it does not touch the roll; the test pins one roll per clear.
- **Pouches:** they stop dropping under the flag.

The file's new header rotates the old file aside (`persist::rotating`), so old lines are kept.

Observed issuance needs the deployed server's logs, which this thread can't reach. The
reviewer's next log pull runs `econ_report.py --economy economy.tsv --currency currency.tsv`.
Coins are 2-3% jackpots, so a few hundred clears are needed before the won/expected ratio means
much.

## Update 2026-12-16 20:00 UTC: measured clear rates and the boss loot gap (with DR-12)

The gameplay thread's DR-12 (docs/dungeon-progression-dr12-2026-12-16.md) measured danger
10-20 clears after the piercing re-hit fix, which had inflated Archer and Bard group damage on
bosses about 3x.

**CD-02 resized.** `ut_sources.py` now sizes each home row with that dungeon's measured clear
rate:

- Danger 10+ uses DR-12, mixed eight, human-like dodge.
- Lower dungeons use the ECON-010 clear times where they were measured, and 9 clears an hour
  otherwise.
- A mixed four's time is reported beside each row.

Categories and homes are unchanged. Changes worth knowing:

- **Riftreaver (Convergence):** eights clear it only 2.9 times an hour, so its row rises from 4
  to 11 per 1,000 to stay at about 1,500 h for them. A mixed four never clears Convergence
  today, so for a four it has no source except the event pool.
- **Pieces in Reflection, Hollow Prison and Broken Hour** take a four 1.2-2.6x the eight's time.
  For example, Riftfang is 672 h for an eight and 1,736 h for a four.
- **The existing 125 home-row pieces** now measure 240-2,874 h (median 926 h). The question
  for Austin is unchanged.

The earlier clear times below danger 10 (ECON-010) were measured before the piercing fix, so
Archer and Bard parties there may clear somewhat slower. With 5 minutes between runs that is a
few percent of clears an hour. Table B coins stay inside their stage bands either way.

**Boss gear against open-world farming.** At danger 10-20 a dungeon boss pays about a tenth of
the open world's Legendaries an hour (Convergence a 37th). Three options:

| Option | Boss rows (Legendary / Divine) | Open world D10-20 | Generic Legendary supply, 50/50 player |
|---|---|---|---|
| (a) keep; dungeons pay through their own rows (CD-02 homes, plans) | x1 | x1 | unchanged |
| (b) parity boost | x10-12 (D10-19), x37 (D20) | x1 | +105-119% |
| **(b+c) supply-neutral, recommended** | Legendary x6.2-7.3 and Divine x4.1-5.0 (D10-19); x21 / x14 at Convergence | Legendary and Divine x0.48 | unchanged |

**Recommended: (b+c) together with CD-02's homes.**

- A dungeon hour then pays 1.25x an open-world hour at the same danger, so harder content pays
  more.
- The supply of Legendary and Divine gear is unchanged. Austin wants scarcity, and this keeps it.
- Convergence pays the most to a party that can clear it.
- Nothing about forge costs, gathering or prices changes.
- The forge still sets the time to one named piece (CD-03), so (b+c) moves the generic supply
  and the Market. It does not change how long a named piece takes.
- Interaction with F1: the Divine Catalyst's chance is pinned to rarity B's Divine chance. If
  the open-world Divine rows halve, so do catalysts. Under (b+c), set `CATALYST_X` to 6 instead
  of 3 to keep F1's times.

It would ship as one off-by-default flag scaling the two rarity rows by danger. That is a
shared-rule change, so it needs a protocol bump. It gets built once Austin picks an option.
