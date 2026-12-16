# Market reports (MKT-007/008)

`market_report.py` reads the server's `market-stats.tsv` (and `market-events.tsv`) from a world's
data folder and prints two informational Markdown tables. It uses only the Python standard library.

- **Spread and flipping** (P121 §32): buy at best bid + 1, resell at best ask - 1, the Market tax
  (2%, capped at 5M per item, as `town::tax_at`), net margin, ROI, a realistic quantity, the
  capital it needs, net profit for that quantity, and hours to fill. The quantity is capped by the
  depth waiting on both sides and by `--share` (25%) of the average hourly units traded over the
  last 24 hours. So it never projects profit from history alone, and it never assumes every waiting
  offer fills. Things marked `thin` or `none` are skipped.
- **Shocks and dips** (P121 §33): the latest hourly VWAP against the median of the thing's earlier
  hourly medians, measured in its own median hourly volatility (at least 1% of price), and flagged
  at 3 or more. A move that holds 2 or more the same way for three hours is `persistent` (likely a
  supply or demand change); anything else is `temporary`. Each row shows volume against the
  average, the depth, and any world start (a new build or new economy flags) in the day before.

Nothing here changes prices, drop rates or anyone's trading.

    python3 tools/market-report/market_report.py /path/to/data/market-stats.tsv --events /path/to/data/market-events.tsv > market-report.md
    python3 tools/market-report/market_report.py --test
