# Read-only Market API: design (MKT-009, P121 §35)

Status: **design only**. Nothing here is built or exposed. Turning a public API on is Austin's
decision (P121 §45 "Public API activation"). This document says how to build it cheaply later
from data the server already writes, and what it must never show.

## 1. Shape: static snapshots, not live queries

The game server must never answer public web traffic from the game loop. So the API is a set
of JSON files that the server rewrites on its own thread at fixed times, and nginx (already on
the VPS for `updates.tegridy.games`) serves them with caching and request limits.

```
game loop --(Stats windows, quotes, guides)--> api writer thread --> data/<world>/market-api/*.json
                                                                           |
                                         nginx  /market/<world>/...  <-----+  (cache, limit_req, gzip)
```

- The writer gets the same values that already go to `market-stats.tsv` (MKT-005/006),
  `market-prices.tsv` and `Exchange::quote`/`depth`, over a channel like `persist::rotating`.
- Files are written to `name.tmp` then renamed, so a reader never sees half a file.
- The game port (`net.rs`, `/status`) is not used: it serves players, sends
  `Access-Control-Allow-Origin: *` and has no request limits.
- Switch: a server flag `--market-api` (off by default, like every candidate). Off means no
  writer thread and no files. nginx exposure is a separate deploy step.
- Disk: each file is overwritten, not appended; `history` is capped (section 3), so the folder
  stays under about 20 MB per world (Austin's capped-files rule, PERSIST-013).

## 2. Endpoints

All `GET`, JSON, under `/market/<world>/`. `<world>` is the public world name. Every response
has `{"generated": unix, "delay_secs": n, "build": "...", "data": ...}`.

| Path | Rewritten | Contents | Source |
|---|---|---|---|
| `mapping` | at start | every tradeable thing: `code`, `def` key, name, icon key, family, tier, stack size, tax % | `lotl --item-catalogue` rows + `town::EXCHANGE_TAX_PCT` (no buy limits exist, P121 §13) |
| `latest` | 5 min | per code: last trade price and time, current best bid/ask (price only), guide price | `market-stats` 5m + `Exchange::quote` |
| `5m` | 5 min | the last closed 5-minute window per code: trades, qty, vwap, median, low, high, data mark | `market-stats.tsv` `5m` rows |
| `1h` | hourly | same fields, last closed hour | `1h` rows |
| `24h` | daily | same fields, last closed day | `1d` rows |
| `history?code=N&step=1h` | hourly | time series for one code: up to 30 days hourly or 365 days daily | rotated `market-stats` files, compacted |
| `depth?code=N` | 5 min | units waiting per side in price bands (not per order) | `Exchange::depth` |
| `recipes` | at start | input and output codes per recipe (smelting, forge, bench, cooking) | CRAFT-003 graph export |
| `processing` | hourly | per recipe: input cost and output value at last-hour vwap, margin, tax | CRAFT-006 margins at live prices |
| `spreads` | hourly | bid/ask spread and net after tax, depth-capped quantity | `tools/market-report` flips() logic (MKT-007) |
| `movers` | hourly | biggest hourly vwap moves against own volatility, persistent vs temporary | `tools/market-report` shocks() logic (MKT-008) |

`spreads` and `movers` reuse the report code: the logic moves from Python into a Rust module only
if the API is switched on; until then the report stays the one implementation.

### Pagination and caching

- Lists over 500 codes are split into pages: `latest?page=2` with `"next": 3 | null`. The file
  set is `latest-1.json`, `latest-2.json`, ... (static, so nginx needs no logic).
- `Cache-Control: public, max-age=<seconds until the next rewrite>` and an `ETag` (nginx default
  for static files). Clients that poll faster get 304s or cached copies.
- `history` and `depth` with a query string are mapped by nginx to files
  (`history-<code>-1h.json`), so they stay static too.

### Request limits (nginx)

- `limit_req zone=market rate=2r/s burst=20 nodelay` per IP; `limit_conn` 10 per IP.
- 429 with `Retry-After` when over; no API keys in the first version (nothing private to
  protect, and keys would be account data).
- Only `GET`/`HEAD`; body size 0; gzip on.

## 3. Privacy: what is never exposed

| Never | How it is kept out |
|---|---|
| Account or character names, ids | The writer gets aggregates only; `market-trades.tsv` (which names accounts) is never read by it |
| Balances, bank, purse | Not in any source above |
| Who owns an order, order slots, order ids, trade ids | `depth` is summed in price bands; trade ids are run-local and stay in the private log |
| Login or session data | Not in any source |
| Admin telemetry, economy flags, abuse flags | `economy*.tsv`, `abuse.tsv`, `admin.log` are not sources; the `econ` column is dropped |
| Human vs resident share per item | Dropped from public files (it would say when one known resident sells); kept in private reports |

Small-sample rule: a window with fewer than 3 distinct traders on either side is published as
`"data": "thin"` with only `trades` and `qty`, no prices, so one player's trade can't be read off
the price. (The stats already mark thin data; this adds a distinct-trader count to the writer.)

Delay: every price file is at least one closed 5-minute window old (`delay_secs` ≥ 300), so the
API can't be used to watch one listing fill in real time.

## 4. What the data architecture already has, and what is missing

Have: per-window statistics with thin marks (MKT-005/006), trade records (MKT-003), quotes and
depth (`Exchange`), item catalogue export, crafting graph (CRAFT-003), margins (CRAFT-006), spread
and shock logic (MKT-007/008), capped logs (PERSIST-013).

Missing before activation (small):
1. Distinct-trader count per window in `Stats` (for the small-sample rule).
2. A compact daily history file (one row per code per day) so `history` doesn't scan 96 MB of
   rotated 5-minute rows.
3. The writer thread and `--market-api` flag; nginx `location /market/` block in the deploy.
4. A public world name map (internal world names may differ).

## 5. Decisions for Austin (not asked now)

- Whether to switch it on at all, and when (P121 §45).
- Delay length (design default 5 minutes; OSRS-style sites use near-live data).
- Whether resident (bot) trades count in public prices. Design default: yes, they are real
  trades in the shared economy, but the per-kind split stays private.
