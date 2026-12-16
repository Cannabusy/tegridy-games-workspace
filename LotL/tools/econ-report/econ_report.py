#!/usr/bin/env python3
"""Administrative economy report (ECON-014, P121 §39). Offline, informational only.

Reads the server's economy logs from a world's data folder and prints one Markdown report over a
time window, with configurable alerts. Nothing here changes the game: alerts only print.

Inputs (each may be given more than once, e.g. a rotated `name.1` and the live file; lines are
merged by time):
  --currency   currency.tsv            (ECON-011: flows, holdings, wealth distribution, rare gear)
  --economy    economy.tsv             (by mode: played time, gold made/removed, kills, Market,
                                        gear dropped/held, deaths, consumed, destroyed, ...)
  --residents  economy-residents.tsv   (RES-004: residents' stock, sales, gold by origin)
  --abuse      abuse.tsv               (abuse signals)
  --stats      market-stats.tsv        (MKT-005/006: spreads, shocks, category price indices)
  --catalogue  items.json from the audit package (maps Market codes to categories)
  --alerts     alerts.json             (thresholds; defaults in ALERTS)

Counters in the logs run from each server start, so a value that goes down marks a restart: the
report adds up the increase within each run.

Usage:
    python3 tools/econ-report/econ_report.py --currency data/currency.tsv [--economy ...] [--hours 24]
    python3 tools/econ-report/econ_report.py --test
"""
import argparse
import json
import os
import statistics
import sys
import tempfile

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "market-report"))
import market_report  # noqa: E402

# Alert thresholds (override any with --alerts file.json). None switches one off.
ALERTS = {
    "unreconciled_nonzero": True,          # currency.tsv `unreconciled` != 0 (a ledger bug)
    "supply_growth_pct_per_day": 5.0,      # total supply growing faster than this
    "issued_per_played_hour": 60_000,      # new gold per player hour above the top stage target
    "top1_share_permille": 400,            # richest 1% of players hold more than 40%
    "gini_permille": 850,
    "abuse_flags_per_hour": 5.0,
    "shocks": 10,                          # more than this many price shocks in the window
    "resident_unsold_units": 5_000,        # residents' unsold stock piling up
}


def load_many(paths):
    rows = []
    for p in paths or []:
        if os.path.exists(p):
            rows += market_report.load(p)
    rows.sort(key=lambda r: (int(r.get("unix_time", 0) or 0)))
    return rows


def f(v):
    return market_report.num(v)


def grown(values):
    """Increase of a running counter over a list of samples, across restarts (a drop = new run)."""
    total, prev = 0.0, None
    for v in values:
        if prev is not None:
            total += v - prev if v >= prev else v
        prev = v
    return total


def window(rows, hours):
    if not rows:
        return rows
    end = int(rows[-1]["unix_time"])
    return [r for r in rows if int(r["unix_time"]) >= end - hours * 3600]


def short(v):
    a = abs(v)
    for d, s in ((1e12, "T"), (1e9, "B"), (1e6, "M"), (1e3, "K")):
        if a >= d:
            return f"{v / d:.1f}{s}"
    return f"{v:.0f}"


def span_hours(rows):
    return max(1e-9, (int(rows[-1]["unix_time"]) - int(rows[0]["unix_time"])) / 3600) if len(rows) > 1 else 0


def build(a, alerts):
    cur = window(load_many(a.currency), a.hours)
    eco = window(load_many(a.economy), a.hours)
    res = window(load_many(a.residents), a.hours)
    abuse = window(load_many(a.abuse), a.hours)
    stats = load_many(a.stats)
    out, fired = [], []

    def alert(name, cond, text):
        if alerts.get(name) is not None and cond:
            fired.append(f"- **{name}**: {text}")

    played_h = grown([f(r["played_secs"]) for r in eco if r.get("mode") in ("permadeath", "softcore")]) / 3600 if eco else 0
    # 1. Supply and where it is.
    if cur:
        last, first = cur[-1], cur[0]
        hrs = span_hours(cur)
        out += ["## Currency supply (§39)", "", f"Window: {hrs:.1f} h, {len(cur)} lines of currency.tsv.", "",
                "| Measure | Now | Change in window |", "|---|---:|---:|"]
        for k in ("supply", "human_active", "human_carried", "human_bank", "human_escrow", "resident_carried", "resident_bank", "resident_escrow", "tester_held", "on_ground", "unreconciled"):
            out.append(f"| {k} | {short(f(last[k]))} | {short(f(last[k]) - f(first[k]))} |")
        resident = sum(f(last[k]) for k in ("resident_carried", "resident_bank", "resident_escrow"))
        out += ["", f"Resident-held (sequestered, not destroyed): {short(resident)}.", ""]
        alert("unreconciled_nonzero", f(last["unreconciled"]) != 0, f"unreconciled = {short(f(last['unreconciled']))}")
        if hrs > 0 and f(first["supply"]) > 0:
            g = (f(last["supply"]) / f(first["supply"]) - 1) * 100 * 24 / hrs
            alert("supply_growth_pct_per_day", g > (alerts.get("supply_growth_pct_per_day") or 1e18), f"supply growing {g:.1f}% a day")
        # 2. Issuance and removal by flow.
        flows = [k for k in last if k.startswith(("mint_", "burn_"))]
        mints = {k: grown([f(r[k]) for r in cur]) for k in flows if k.startswith("mint_")}
        burns = {k: grown([f(r[k]) for r in cur]) for k in flows if k.startswith("burn_")}
        per = (lambda v: f"{short(v / hrs)}") if hrs > 0 else (lambda v: "-")
        out += ["## Issuance by source and removal by sink (§39)", "", "| Flow | In window | Per hour |", "|---|---:|---:|"]
        for k, v in list(mints.items()) + list(burns.items()):
            if v:
                out.append(f"| {k} | {short(v)} | {per(v)} |")
        issued = sum(v for k, v in mints.items() if k not in ("mint_restored", "mint_escrow_restored", "mint_admin"))
        out += ["", f"New gold (not restores or admin): {short(issued)}; removed: {short(sum(v for k, v in burns.items() if k not in ('burn_restored', 'burn_escrow_evicted')))}.", ""]
        if played_h > 0:
            alert("issued_per_played_hour", issued / played_h > (alerts.get("issued_per_played_hour") or 1e18), f"{short(issued / played_h)} new gold per player hour")
        # 3. Wealth.
        if "wealth_players" in last:
            out += ["## Wealth distribution (§39, players, not testers)", "", "| Players | p25 | Median | p75 | p90 | p99 | Max | Top 1% share | Top 10% share | Gini | Rare gear held |",
                    "|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|",
                    f"| {int(f(last['wealth_players']))} | {short(f(last['wealth_p25']))} | {short(f(last['wealth_median']))} | {short(f(last['wealth_p75']))} | {short(f(last['wealth_p90']))} | {short(f(last['wealth_p99']))} | {short(f(last['wealth_max']))} | {f(last['top1_share_permille']) / 10:.1f}% | {f(last['top10_share_permille']) / 10:.1f}% | {f(last['gini_permille']) / 1000:.2f} | {int(f(last['rare_held']))} |", ""]
            alert("top1_share_permille", f(last["top1_share_permille"]) > (alerts.get("top1_share_permille") or 1e18), f"top 1% hold {f(last['top1_share_permille']) / 10:.1f}%")
            alert("gini_permille", f(last["gini_permille"]) > (alerts.get("gini_permille") or 1e18), f"Gini {f(last['gini_permille']) / 1000:.2f}")
    # 4. Modes: Market turnover, items, farming.
    if eco:
        out += ["## Market, items and farming by mode (§39)", "",
                "| Mode | Played h | Gold made/h | Kills/h | Market units | Market gold | Gear dropped | Rare dropped | Lost to death | Destroyed | Consumed | Used in crafting | Normalized | Gear held now |",
                "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|"]
        for mode in ("permadeath", "softcore"):
            rs = [r for r in eco if r.get("mode") == mode]
            if not rs:
                continue
            g = {k: grown([f(r[k]) for r in rs]) for k in ("played_secs", "gold_made", "kills", "market_units", "market_gold", "gear_dropped", "rare_dropped", "lost_to_death", "destroyed", "consumed", "used_in_crafting", "normalized") if k in rs[-1]}
            h = g["played_secs"] / 3600
            ph = (lambda v: short(v / h)) if h > 0 else (lambda v: "-")
            out.append(f"| {mode} | {h:.1f} | {ph(g['gold_made'])} | {ph(g['kills'])} | {short(g['market_units'])} | {short(g['market_gold'])} | {short(g['gear_dropped'])} | {short(g['rare_dropped'])} | {short(g['lost_to_death'])} | {short(g.get('destroyed', 0))} | {short(g.get('consumed', 0))} | {short(g['used_in_crafting'])} | {short(g.get('normalized', 0))} | {short(f(rs[-1]['gear_held']))} |")
        out += ["", "Normalized: gear listed with something wiped. Under `--market-rarity` (DR-02, protocol 127) only enchantments are wiped; a listed piece and the gear held in Market escrow keep their rarity, each in its own rarity's book."]
        out += ["", "Recipe and farming profitability at prices: the offline dashboard (tools/econ-dashboard), and spreads below when market-stats.tsv is given.", ""]
    # 4b. Dungeon clear coin stacks (CD-05, Table B under --dungeon-coins): rolls, stacks won and
    # their gold against what Table B expects for the same rolls (whatever the mix of dangers),
    # per clear and per played hour, beside the gold actually minted (currency.tsv, all
    # characters; residents never roll, testers' rolls are not in the mode counters).
    if eco and "coin_rolls" in eco[-1]:
        out += ["## Dungeon coin stacks (CD-05, Table B)", "",
                "| Mode | Played h | Clears | Rolls | Stacks won | Win rate | Gold won | Table B expects | Won / expected | Gold won / clear | Gold won / played h |",
                "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|"]
        for mode in ("permadeath", "softcore"):
            rs = [r for r in eco if r.get("mode") == mode and "coin_rolls" in r]
            if not rs:
                continue
            g = {k: grown([f(r[k]) for r in rs]) for k in ("played_secs", "clears", "coin_rolls", "coin_stacks", "coin_gold", "coin_expected")}
            h = g["played_secs"] / 3600
            rate = f"{g['coin_stacks'] / g['coin_rolls'] * 100:.1f}%" if g["coin_rolls"] else "-"
            ratio = f"{g['coin_gold'] / g['coin_expected']:.2f}" if g["coin_expected"] else "-"
            per_clear = short(g["coin_gold"] / g["clears"]) if g["clears"] else "-"
            out.append(f"| {mode} | {h:.1f} | {int(g['clears'])} | {int(g['coin_rolls'])} | {int(g['coin_stacks'])} | {rate} | {short(g['coin_gold'])} | {short(g['coin_expected'])} | {ratio} | {per_clear} | {short(g['coin_gold'] / h) if h > 0 else '-'} |")
        if cur and "mint_dungeon_coins" in cur[-1]:
            out += ["", f"Minted as dungeon coins in the window (currency.tsv, after the mode's currency multiplier, every character): {short(grown([f(r['mint_dungeon_coins']) for r in cur]))}. Pouches minted: {short(grown([f(r['mint_pouch']) for r in cur])) if 'mint_pouch' in cur[-1] else '-'} (pouches owned before still open)."]
        out += ["", "Won / expected near 1.00 means the rolls pay what Table B says for the dungeons played. A stack is a jackpot (2-3% a clear), so a few hundred rolls are needed before the ratio means much.", ""]
    # 5. Residents.
    if res:
        last = res[-1]
        out += ["## Resident stock (§39, RES-004)", "", "| Online | Gold held (sequestered) | Gear held | Offers live | Unsold units | Listed (window) | Sold to humans (window) | Gold from sales (window) | Gold from loot (window) |",
                "|---:|---:|---:|---:|---:|---:|---:|---:|---:|"]
        gw = lambda k: short(grown([f(r[k]) for r in res])) if k in last else "-"
        out.append(f"| {int(f(last['online']))} | {short(f(last['gold_held']))} | {short(f(last['gear_held']))} | {int(f(last['offers_live']))} | {short(f(last.get('unsold_units', 0)))} | {gw('listed_units')} | {gw('sold_to_humans_units')} | {gw('gold_from_sales')} | {gw('gold_from_loot')} |")
        out.append("")
        alert("resident_unsold_units", f(last.get("unsold_units", 0)) > (alerts.get("resident_unsold_units") or 1e18), f"{short(f(last.get('unsold_units', 0)))} unsold resident units")
    # 6. Market spreads, shocks, category price indices.
    if stats:
        out.append(market_report.report(stats, [], 2, 5_000_000, 25))
        sh = market_report.shocks(stats, [])
        alert("shocks", len(sh) > (alerts.get("shocks") or 1e18), f"{len(sh)} price shocks")
        cats = {}
        if a.catalogue and os.path.exists(a.catalogue):
            with open(a.catalogue, encoding="utf-8") as fh:
                for it in json.load(fh):
                    if it.get("market_code"):
                        cats[int(it["market_code"], 16)] = it["slot"]
        idx = {}
        for code, hours in market_report.by_code(stats, "1h").items():
            traded = [h for h in hours if h["data"] not in market_report.THIN and h["vwap"] != ""]
            if len(traded) < 2 or f(traded[0]["vwap"]) <= 0:
                continue
            key = cats.get(int(code, 16) if isinstance(code, str) else code, "all" if not cats else "other")
            idx.setdefault(key, []).append(f(traded[-1]["vwap"]) / f(traded[0]["vwap"]))
        if idx:
            out += ["## Category price indices (§39)", "", "Median of each item's latest hourly VWAP over its first in the file (1.00 = unchanged).", "", "| Category | Items | Index |", "|---|---:|---:|"]
            for k in sorted(idx):
                out.append(f"| {k} | {len(idx[k])} | {statistics.median(idx[k]):.2f} |")
            out.append("")
    else:
        out += ["## Market spreads, shocks and price indices", "", "No market-stats.tsv given.", ""]
    # 7. Abuse.
    if abuse:
        counts = {}
        for r in abuse:
            counts[r["signal"]] = counts.get(r["signal"], 0) + 1
        # Rate over the time the logs cover (the currency log's span, else the window asked for).
        hrs = max(1e-9, span_hours(cur) if len(cur) > 1 else a.hours)
        out += ["## Abuse indicators (§39)", "", "| Signal | Flags in window |", "|---|---:|"] + [f"| {k} | {v} |" for k, v in sorted(counts.items())] + [""]
        alert("abuse_flags_per_hour", len(abuse) / hrs > (alerts.get("abuse_flags_per_hour") or 1e18), f"{len(abuse) / hrs:.1f} abuse flags an hour")
    out += ["Seasonal item population: the game has no seasonal items yet (§39 asks for it; reported when they exist).", ""]
    head = ["# Economy report (ECON-014), informational", "", f"Window: the last {a.hours} h of each log. Alerts never change the game.", "",
            "## Alerts", ""] + (fired or ["None."]) + [""]
    return "\n".join(head + out), fired


def self_test():
    d = tempfile.mkdtemp()
    flows = ["mint_start_gold", "mint_daily_login", "mint_pouch", "burn_market_tax", "burn_shop"]
    hold = ["human_carried", "human_bank", "human_escrow", "human_active", "resident_carried", "resident_bank", "resident_escrow", "tester_held", "on_ground", "supply", "unreconciled",
            "wealth_players", "wealth_p25", "wealth_median", "wealth_p75", "wealth_p90", "wealth_p99", "wealth_max", "top1_share_permille", "top10_share_permille", "gini_permille", "rare_held"]
    cur = ["unix_time\tworld_secs\t" + "\t".join(flows + hold)]
    # Two runs: the counters restart at the third line.
    for t, (mint, burn, sup) in enumerate([(100, 10, 1000), (200, 20, 1100), (50, 5, 1150), (150, 15, 1250)]):
        vals = [0, mint, 0, burn, 0] + [500, 400, 0, 900, 100, 50, 0, 0, 0, sup, 0, 10, 10, 50, 90, 200, 300, 300, 500, 800, 900, 7]
        cur.append(f"{1000 + t * 3600}\t{t * 3600}\t" + "\t".join(str(v) for v in vals))
    open(os.path.join(d, "currency.tsv"), "w").write("\n".join(cur) + "\n")
    eco = ["unix_time\tworld_secs\tmode\tplayed_secs\tlevels\tkills\tgold_made\tgold_removed\tgear_dropped\trare_dropped\tlost_to_death\tused_in_crafting\tdeaths\tclears\tclear_secs\tmarket_units\tmarket_gold\tgathered\tgear_held\tcalendar_gold\tcoin_rolls\tcoin_stacks\tcoin_gold\tcoin_expected"]
    for t in range(4):
        eco.append(f"{1000 + t * 3600}\t0\tsoftcore\t{t * 3600}\t0\t{t * 100}\t{t * 1000}\t0\t{t * 5}\t0\t0\t0\t0\t{t * 10}\t0\t{t}\t{t * 50}\t0\t{t}\t0\t{t * 10}\t{t}\t{t * 4000}\t{t * 4400}")
    open(os.path.join(d, "economy.tsv"), "w").write("\n".join(eco) + "\n")
    abuse = ["unix_time\tworld_secs\tsignal\twho\tother\tcode\tqty\tvalue\treference"] + [f"{1000 + k * 100}\t0\tgold_rate\tx\t-\t0\t0\t0\t0" for k in range(30)]
    open(os.path.join(d, "abuse.tsv"), "w").write("\n".join(abuse) + "\n")
    assert grown([1, 5, 2, 6]) == 4 + 2 + 4
    a = argparse.Namespace(currency=[os.path.join(d, "currency.tsv")], economy=[os.path.join(d, "economy.tsv")], residents=[], abuse=[os.path.join(d, "abuse.tsv")], stats=[], catalogue=None, hours=24)
    text, fired = build(a, dict(ALERTS))
    assert "mint_daily_login | 250 |" in text, text  # 100->200 (+100), restart to 50 (+50), 150 (+100)
    assert "top1_share_permille" in "".join(fired) and "gini_permille" in "".join(fired), fired
    assert "abuse_flags_per_hour" in "".join(fired)
    assert "softcore | 3.0 | 1.0K | 100 |" in text, text
    assert "Dungeon coin stacks" in text and "| 0.91 |" in text, text  # 12K won against 13.2K expected
    print("econ_report: all tests passed")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    for k in ("currency", "economy", "residents", "abuse", "stats"):
        ap.add_argument("--" + k, action="append")
    ap.add_argument("--catalogue")
    ap.add_argument("--alerts")
    ap.add_argument("--hours", type=float, default=24)
    ap.add_argument("--test", action="store_true")
    a = ap.parse_args()
    if a.test:
        self_test()
        return
    alerts = dict(ALERTS)
    if a.alerts:
        with open(a.alerts, encoding="utf-8") as fh:
            alerts.update(json.load(fh))
    text, _ = build(a, alerts)
    sys.stdout.write(text)


if __name__ == "__main__":
    main()
