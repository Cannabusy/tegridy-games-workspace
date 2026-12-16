# econ-report (ECON-014, P121 §39)

An administrative economy report, run offline on a world's logs. It has no in-game window
(reviewer ruling REV-033) and changes nothing: alerts only print.

```
python3 tools/econ-report/econ_report.py --currency data/currency.tsv.1 --currency data/currency.tsv \
    --economy data/economy.tsv --residents data/economy-residents.tsv --abuse data/abuse.tsv \
    --stats data/market-stats.tsv --catalogue LotL_Economy_Audit_Package/items.json [--alerts alerts.json] [--hours 24]
python3 tools/econ-report/econ_report.py --test
```

Each option can be given more than once, for example for a rotated `.1` file and the live file.
Every input except `--currency` is optional.

Sections:

- **Alerts** at the top.
- **Currency supply.** Supply and where it is: human active, carried, bank and escrow; resident
  (sequestered); tester; on the ground; unreconciled.
- **Issuance by source and removal by sink.** In the window and per hour.
- **Wealth distribution.** For players: p25 to p99, max, top 1% and top 10% shares, Gini, and
  rare gear held.
- **By mode.** Market turnover and volume, gold made and kills per played hour, and item counts:
  dropped, rare, lost to death, destroyed, consumed, used in crafting and normalized.
- **Resident stock.** Gold, gear, offers, unsold units, listings (each placement counts, relists
  too), sales to humans, and gold by origin.
- **Market.** Spreads and shocks (tools/market-report) and category price indices (with
  `--catalogue`).
- **Abuse flags** by signal.

The logs' counters restart with the server. A value that goes down marks a new run, and the
report adds up the increase within each run.

Alert defaults are in `ALERTS` in the script. Override any of them with a JSON file; `null`
switches one off:

- `unreconciled_nonzero`
- `supply_growth_pct_per_day` (5)
- `issued_per_played_hour` (60K)
- `top1_share_permille` (400)
- `gini_permille` (850)
- `abuse_flags_per_hour` (5)
- `shocks` (10)
- `resident_unsold_units` (5,000)

Sample logs from a 60-resident world (no players, so no gold) can be written with
`ECON_LOGS_OUT=/tmp/econ cargo test --release -p lw-kernel --test currency_accounting sample_logs -- --ignored`.

Not covered: farming and recipe profitability at prices (use tools/econ-dashboard), and the
seasonal item population (the game has no seasonal items yet).
