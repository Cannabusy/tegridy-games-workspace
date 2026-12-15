# Technical changes made in the stability pass, and migrations

Register 3 S1-S22 in docs/consolidated-requirements.md. No price, drop rate, store price or
Market guide price was changed. No monetization was added. These changes are now on the
private test server (deployed 2026-12-15 with the later builds); there is no public release.

## Made (on main)

| Area | Change | Migration for existing saves |
|---|---|---|
| Softcore death | Saved at once (`save_soon`), so a crash cannot undo it | none |
| Market escrow | Restored on every restore path; closed offers keep what they hold | none; offers load as saved |
| Account hand-over | Goes through the saver with the accounts it traded with; take-over reads only whole batches; fsync on saves | none |
| Barter | Both sides re-checked at finish; no substitute can be handed over | none |
| Permadeath | Worn and carried items and coins destroyed, no public bags, counted in telemetry | none |
| Softcore | Unequipped carried items destroyed; worn gear, levels and stats kept | none |
| Insurance | Removed; `Command::Insure` does nothing | cover saved by older builds is paid back to the bank at its saved cost once on load (`restore_insurance`, minted in the ledger) |
| Market buy limit | No limit on equipment | none |
| NPC shop | Tiered gear T0-T3 only; consumables unchanged | none |
| Telemetry | Admin gold and items counted apart (`admin` line); calendar gold counted (`calendar_gold`, 18th column of economy.tsv) | readers of economy.tsv must accept 18 columns and the `admin` line |
| Market tax on purse moves | Burned like any other tax | none |
| Market history | `market-trades.tsv` (each second), `market-prices.tsv` (hourly) | new files; no old history exists |
| 64-bit prices | Protocol 107: prices u64 on the wire | clients older than 107 cannot connect (normal protocol bump) |
| Tooltips and text | Untiered items show their own stats; proc conditions named; Hex Circle renamed | none |
| Keys | "Key for your level" only gives keys that open something | none |
| Tests | `economic_integrity.rs`, `asset_paths.rs` (random abuse), `stress.rs` (extremes, load report) | n/a |

## Made in the Protocol 107 pass (2026-12-15)

Register 3 S25-S32. No production price, no drop probability (except the duplicated Untiered
pool entries the directive asked to correct), no death or mode rule and no Market behaviour was
changed. Now on the private test server with the later builds.

| Area | Change | Migration for existing saves |
|---|---|---|
| Speed (S25) | Sleeping monsters far from every player (exact: they would have done nothing), frames write only what a visitor can be sent. 1,000 players a world measured within the 20/25/30 ms budgets (docs/performance-1000-report.md) | none |
| Loot (S26) | One explicit table for danger rings 1-20 (no clamp; rings 11-20 keep ring 10's chances); quality, enchantment eligibility and fixed-quality rows configurable per dungeon (default Plain, as before); pool types (general, region, dungeon, boss, seasonal, megarare); Untiered pool lists each item once (docs/loot-config.md) | none |
| Uniques (S27) | The six unique rewards do what their approved identities say, with cooldowns and no chaining (docs/unique-rewards.md) | none: same item ids; their effects change |
| Names (S28) | Fatekeeper; Buda's Blessing | none: ids and keys kept |
| Package (S29-S30) | Egg art exported, telemetry text, pass tiers, availability classes, ignored tests | n/a |
| Market design (S31) | One global Market, design only | n/a |
| Measurement (S32) | `kernel/tests/class_bench.rs` and `--bench` in the package | n/a |

## Made in the stability and measurement pass (S49, S51, S53; 2026-12-15)

No price, drop rate, gold amount, item value or store change. Protocol 121 since S54 (a quick
slot can hold the Potion of Recall; a server rolled back to 120 empties such a slot).

| Area | Change | Migration for existing saves |
|---|---|---|
| Server (S49) | Friends, whispers and clans file reads and writes moved to a separate disk thread, so a slow disk no longer pauses the game (`reports/server-pause-investigation.md`) | None: same files and formats |
| Bots (S51) | Bad-network profiles (latency, jitter, loss, cuts) and timing of what a player feels (`reports/network-latency-report.md`) | None: test tool only |
| Live fixes (S54) | Enemies in dungeons sent again; Potion of Recall usable and quick-slottable; double-click uses instead of dragging (`reports/live-bugfixes-2026-12-15.md`) | Quick-slot kind 4 added; older saves load unchanged |
| Client (S55) | Loading card, background sprite builds, connect and world map off the UI thread, fast quit (`reports/client-smoothness-2026-12-15.md`) | None |
| Benchmarks (S53) | Harness corrections: leash bound, threat targeting, Stasis and Banish rules, dodge variant; new rows beside the old ones (`reports/benchmark-method-and-encounters.md`) | None: test code only |

## Proposed, not made (need Austin's approval)

1. **Speed work before 1,000 players a world**: done in the Protocol 107 pass (S25).
2. **Global Market**: designed (docs/cross-world-market-requirements.md); implementation not
   authorized.
3. **Server-side location check for mode conversion** (finding 9) and a dated history entry.
4. **A cross-mode trade test** (finding 11) to pin the unified economy.
5. **Loot decisions** (docs/loot-config.md section 6): ring 11-20 gear and potion chances, which
   dungeon rows get quality or enchantments, exclusive Untiered pools, region/seasonal/megarare
   pools. The double-weighted effect rings and the six unique rewards were done (S26, S27).
6. **Names**: done (S28). Firearm names: register only (docs/firearm-names-register.md).
7. **Unique numbers** (docs/unique-rewards.md) are provisional; the correction register there
   lists Prospector, Alchemist, Nullguard and others for Austin.
8. **Market buy limits on non-equipment** (eggs, stacks, tokens) remain in the code; Austin's
   global Market rule says no purchase limits. Not changed.
