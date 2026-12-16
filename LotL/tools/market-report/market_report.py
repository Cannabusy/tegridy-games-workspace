#!/usr/bin/env python3
"""Market reports from the server's logs (MKT-007/008, P121 §32-§33). Informational only.

Reads `market-stats.tsv` (MKT-005/006: one line per thing per 5m/1h/1d window) and, if given,
`market-events.tsv` (world starts: build, protocol, economy flags). Writes two Markdown tables:

1. **Spread and flipping** (§32): for each thing with enough trading, the buy price (best bid + 1),
   resale price (best ask - 1), gross margin, Market tax, net margin, return on investment, a
   realistic quantity, the capital it needs, and an estimated time to fill. The quantity never
   exceeds the depth waiting on either side or a share (`--share`, default 25%) of the average
   hourly units traded, so no profit is projected from history alone and no waiting order is
   assumed to fill. Flipping is legitimate: this suggests no restriction.
2. **Shocks and dips** (§33): things whose latest hourly VWAP is far from their own history
   (the median of the earlier hourly medians, in units of their median hourly volatility), with
   the volume against its average, the depth, and any world start (a new build or new economy
   flags) in the last day. A move that holds for the last three hours is marked `persistent`,
   otherwise `temporary`. Nothing is changed in the game.

Usage:
    python3 tools/market-report/market_report.py market-stats.tsv [--events market-events.tsv] [--tax-pct 2] [--tax-cap 5000000] [--share 25]
    python3 tools/market-report/market_report.py --test
"""
import argparse
import statistics
import sys

THIN = {"none", "thin"}


def load(path):
    with open(path, encoding="utf-8") as f:
        lines = [l.rstrip("\n").split("\t") for l in f if l.strip()]
    head, rows = lines[0], lines[1:]
    return [labelled(dict(zip(head, r))) for r in rows if len(r) == len(head)]


def labelled(r):
    """DR-02: each rarity of a design is its own Market book. The last column, `rarity`, names
    it; a row without the column (written before protocol 127) is Common. A non-Common book
    shows its rarity beside the item's name."""
    rar = r.get("rarity") or "Common"
    r["rarity"] = rar if r.get("item") is not None else ""
    if rar != "Common" and r.get("item"):
        r["item"] = f"{r['item']} ({rar})"
    return r


def num(v, default=0.0):
    try:
        return float(v) if v != "" else default
    except ValueError:
        return default


def by_code(rows, window):
    out = {}
    for r in rows:
        if r["window"] == window:
            out.setdefault(r["code"], []).append(r)
    for v in out.values():
        v.sort(key=lambda r: int(r["unix_time"]))
    return out


def tax(price, pct, cap):
    return min(int(price * pct // 100), cap)


def flips(rows, pct=2, cap=5_000_000, share=25):
    """§32 rows, best net margin a fill-hour first."""
    out = []
    for code, hours in by_code(rows, "1h").items():
        last = hours[-1]
        recent = hours[-24:]
        traded = [num(h["qty"]) for h in recent]
        avg_qty = sum(traded) / len(traded) if traded else 0
        bid, ask = num(last["bid"]), num(last["ask"])
        if last["data"] in THIN or avg_qty <= 0 or bid <= 0 or ask <= 0:
            continue
        buy, sell = bid + 1, ask - 1
        gross = sell - buy
        t = tax(sell, pct, cap)
        net = gross - t
        if net <= 0:
            continue
        depth = min(num(last["bid_depth"]), num(last["ask_depth"]))
        qty = int(min(depth, avg_qty * share / 100))
        if qty <= 0:
            continue
        hours_to_fill = qty / (avg_qty * share / 100)
        out.append({
            "code": code, "item": last["item"], "buy": int(buy), "sell": int(sell), "gross": int(gross), "tax": t, "net": int(net),
            "roi": net / buy * 100, "qty": qty, "capital": int(buy * qty), "profit": int(net * qty), "hours": hours_to_fill,
            "volume": int(sum(traded)), "depth": int(depth),
        })
    out.sort(key=lambda r: -r["profit"] / max(r["hours"], 1e-9))
    return out


def shocks(rows, events=(), z_limit=3.0, now=None):
    """§33 rows: |move| of at least `z_limit` of the thing's own median hourly volatility."""
    out = []
    for code, hours in by_code(rows, "1h").items():
        traded = [h for h in hours if h["data"] not in THIN and h["vwap"] != ""]
        if len(traded) < 6:
            continue
        hist, last3 = traded[:-3], traded[-3:]
        base = statistics.median(num(h["median"]) for h in hist)
        vol = statistics.median(num(h["volatility_pct"]) for h in hist) / 100 * base
        if base <= 0:
            continue
        sigma = max(vol, base * 0.01)
        z = [(num(h["vwap"]) - base) / sigma for h in last3]
        if abs(z[-1]) < z_limit:
            continue
        persistent = all(abs(x) >= 2 and (x > 0) == (z[-1] > 0) for x in z)
        avg_qty = sum(num(h["qty"]) for h in hist) / len(hist)
        t = int(traded[-1]["unix_time"])
        update = [e for e in events if 0 <= t - int(e["unix_time"]) <= 86_400]
        out.append({
            "code": code, "item": traded[-1]["item"], "now": int(num(traded[-1]["vwap"])), "history": int(base), "move_pct": (num(traded[-1]["vwap"]) / base - 1) * 100,
            "z": z[-1], "kind": "persistent" if persistent else "temporary", "volume_x": num(traded[-1]["qty"]) / avg_qty if avg_qty else 0,
            "bid_depth": int(num(traded[-1]["bid_depth"])), "ask_depth": int(num(traded[-1]["ask_depth"])),
            "update": ", ".join(f"start {e['build']} ({e['econ']})" for e in update),
        })
    out.sort(key=lambda r: -abs(r["z"]))
    return out


def report(rows, events, pct, cap, share):
    s = ["## Spread and flipping (P121 §32, informational)", "",
         f"Buy at best bid + 1, resell at best ask - 1, tax {pct}% capped at {cap:,}. Quantity is at most the depth on either side and {share}% of the average hourly units traded (last 24 hours).", "",
         "| Item | Buy | Resell | Gross | Tax | Net | ROI | Qty | Capital | Net for qty | Hours to fill | Units traded (24 h) | Depth |",
         "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|"]
    for r in flips(rows, pct, cap, share):
        s.append(f"| {r['item']} | {r['buy']:,} | {r['sell']:,} | {r['gross']:,} | {r['tax']:,} | {r['net']:,} | {r['roi']:.1f}% | {r['qty']} | {r['capital']:,} | {r['profit']:,} | {r['hours']:.1f} | {r['volume']} | {r['depth']} |")
    s += ["", "## Shocks and dips (P121 §33, informational)", "",
          "Latest hourly VWAP against the median of earlier hourly medians, in units of the median hourly volatility; flagged at 3 or more. Persistent: the last three hours all moved the same way by 2 or more.", "",
          "| Item | Now | History | Move | z | Kind | Volume vs average | Bid depth | Ask depth | Game update in the last day |",
          "|---|---:|---:|---:|---:|---|---:|---:|---:|---|"]
    for r in shocks(rows, events):
        s.append(f"| {r['item']} | {r['now']:,} | {r['history']:,} | {r['move_pct']:+.0f}% | {r['z']:+.1f} | {r['kind']} | {r['volume_x']:.1f}x | {r['bid_depth']} | {r['ask_depth']} | {r['update'] or '-'} |")
    return "\n".join(s) + "\n"


def self_test():
    head = "unix_time\twindow\tcode\titem\ttrades\tqty\tgross\tvwap\tmedian\tlow\thigh\tvolatility_pct\tlast_buy_taker\tlast_sell_taker\thuman_qty\tresident_qty\tadmin_qty\tfill_secs_avg\tbid\task\tspread\tbid_depth\task_depth\tdata".split("\t")

    def row(t, code, vwap, qty=40, bid=990, ask=1100, bd=30, ad=50, data="ok", vol="2.0"):
        v = [str(t), "1h", code, "Thing " + code, "10", str(qty), str(vwap * qty), str(vwap), str(vwap), "", "", vol, "", "", "", "", "", "", str(bid), str(ask), "", str(bd), str(ad), data]
        return dict(zip(head, v))

    rows = [row(3600 * h, "a", 1000) for h in range(24)]
    # A thin thing and a thing whose waiting offers would lose money are never flips.
    rows += [row(3600 * h, "b", 1000, data="thin") for h in range(24)]
    rows += [row(3600 * h, "c", 1000, bid=1000, ask=1010) for h in range(24)]
    f = flips(rows)
    assert [r["code"] for r in f] == ["a"], f
    a = f[0]
    assert (a["buy"], a["sell"], a["gross"], a["tax"], a["net"]) == (991, 1099, 108, 21, 87), a
    assert a["qty"] == 10, "25% of 40 an hour, under both depths"
    assert a["capital"] == 9910 and abs(a["hours"] - 1.0) < 1e-9
    # A crash that holds for three hours is persistent; a one-hour spike is temporary.
    crash = [row(3600 * h, "d", 1000) for h in range(20)] + [row(3600 * (20 + h), "d", 700, qty=200) for h in range(3)]
    spike = [row(3600 * h, "e", 1000) for h in range(22)] + [row(3600 * 22, "e", 1400)]
    calm = [row(3600 * h, "f", 1000 + (h % 3)) for h in range(23)]
    ev = [{"unix_time": str(3600 * 21), "build": "b9", "econ": "live"}]
    sh = {r["code"]: r for r in shocks(crash + spike + calm, ev)}
    assert set(sh) == {"d", "e"}, sh
    assert sh["d"]["kind"] == "persistent" and sh["d"]["move_pct"] < -29 and sh["d"]["volume_x"] == 5.0
    assert sh["e"]["kind"] == "temporary" and sh["d"]["update"].startswith("start b9")
    assert "| Thing a |" in report(rows + crash, ev, 2, 5_000_000, 25)
    # DR-02: a rarity book is labelled; a row from before the column reads as Common.
    assert labelled({"item": "Sword", "rarity": "Legendary"})["item"] == "Sword (Legendary)"
    assert labelled({"item": "Sword"}) == {"item": "Sword", "rarity": "Common"}
    print("market_report self-test: ok")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("stats", nargs="?")
    ap.add_argument("--events")
    ap.add_argument("--tax-pct", type=int, default=2)
    ap.add_argument("--tax-cap", type=int, default=5_000_000)
    ap.add_argument("--share", type=int, default=25)
    ap.add_argument("--test", action="store_true")
    a = ap.parse_args()
    if a.test:
        return self_test()
    if not a.stats:
        ap.error("give market-stats.tsv or --test")
    events = load(a.events) if a.events else []
    sys.stdout.write(report(load(a.stats), events, a.tax_pct, a.tax_cap, a.share))


if __name__ == "__main__":
    main()
