# Technical changes made in the stability pass, and migrations

Register 3 S1-S22 in docs/consolidated-requirements.md. No price, drop rate, store price or
Market guide price was changed. No monetization was added. Nothing was deployed.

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

## Proposed, not made (need Austin's approval)

1. **Speed work before 1,000 players a world**: measured 53 ms a step at 1,000 against a 33 ms
   budget (docs/stability-pass-load-report.md). ARCHITECTURE-SPEC 4b steps 1-2.
2. **Cross-world Market**: requirements in docs/cross-world-market-requirements.md.
3. **Server-side location check for mode conversion** (finding 9) and a dated history entry.
4. **A cross-mode trade test** (finding 11) to pin the unified economy.
5. **Loot decisions** (P2 report): ring 11-20 gear and potion chances, plain dungeon-table
   drops, the generic Untiered pool, double-weighted effect rings, the six unique rewards.
6. **Names**: the "Insurance Agent" NPC now only converts to Softcore; "Budas Blessing" vs
   "Buda's Blessing".
