#!/usr/bin/env python3
"""DR-04 (Austin's decision response 2026-12-16): the seasonal reward model, as a candidate.
MODELED results from tools/econ-sim, not measured live data, and nothing in the game changes.

Austin's direction:
- one 75-day season;
- a free track worth 15M and a member track worth 30M, inclusive (a member's 30M includes the
  free 15M, so it is not 45M);
- 60 / 75 / 90-day variants;
- a premium pass that returns about 75% of its price in gold;
- scenarios with no, low and high purchased gold;
- total supply kept apart from circulating supply.

Adoption, completion and retention variants are added on top. The grid runs at 1,000 active
players for 90 days, one season, one year and three years.

    python3 tools/econ-sim/seasonal_dr04.py [--out dir]
    python3 tools/econ-sim/seasonal_dr04.py --test
"""
import argparse
import copy
import csv
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import econ_sim as E  # noqa: E402

M = 1_000_000

# Purchased gold scenarios. "none": nobody buys gold, a pass or membership. Low and high come
# from econ-sim's monetization table; the premium pass price is unchanged.
MONEY = {
    "none": {"member": 0.0, "pass": 0.0, "buyer": 0.0, "buyer_usd_month": 0},
    "low": E.DEFAULTS["monetization"]["low"],
    "high": E.DEFAULTS["monetization"]["high"],
}
SEASONS = [60, 75, 90]
COMPLETION = {"low": 0.4, "base": 0.6, "high": 0.9}
RETENTION = {"low": 0.25, "base": 0.35, "high": 0.5}
ADOPTION = {"base": 1.0, "double": 2.0}  # pass and membership adoption x
PASS_RETURN = 0.75  # gold back per dollar of pass price, at GOLD_PER_DOLLAR
HORIZONS = [("90 days", 90), ("one season", None), ("1 year", 365), ("3 years", 1095)]


def config(season, completion, retention, adoption, money):
    c = copy.deepcopy(E.DEFAULTS)
    c["season_days"] = season
    c["reward_completion"] = COMPLETION[completion]
    c["week1_retention"] = RETENTION[retention]
    m = dict(MONEY[money])
    m["member"] *= ADOPTION[adoption]
    m["pass"] *= ADOPTION[adoption]
    c["monetization"] = {"x": m}
    # The pass returns ~75% of its price in gold; its completion is the season completion.
    c["pass_gold"] = PASS_RETURN * c["pass_price_usd"] * c["gold_per_usd"]
    c["pass_completion"] = COMPLETION[completion]
    return c


def one(season, completion, retention, adoption, money, days, pop=1000):
    c = config(season, completion, retention, adoption, money)
    rows = E.run(c, pop, E.weeks_of(days), "seasonal", "off", "x")
    r = rows[-1]
    total = r["issued"] - r["removed"]
    circulating = r["active_gold"]
    return {
        "season_days": season, "completion": completion, "retention": retention, "adoption": adoption, "money": money,
        "days": days, "players": pop,
        "issued": round(r["issued"]), "recurring": round(r["issued_recurring"]), "pass": round(r["issued_pass"]),
        "bought": round(r["issued_bought"]), "pouch": round(r["issued_pouch"]), "removed": round(r["removed"]),
        "total_supply": round(total), "circulating": round(circulating), "dormant": round(r["dormant_gold"]),
        "residents": round(r["resident_gold"]), "circulating_share": round(circulating / total, 3) if total > 0 else 0,
        "gold_per_active": round(r["gold_per_active"]), "price_index": round(r["price_index"], 2),
        "season_reward_free": round(15 * M * COMPLETION[completion]), "season_reward_member": round(30 * M * COMPLETION[completion]),
        "revenue_month_usd": round(r["revenue_month_usd"]),
    }


def grid():
    out = []
    for season in SEASONS:
        for money in MONEY:
            for completion in COMPLETION:
                for retention in RETENTION:
                    for adoption in ADOPTION:
                        if money == "none" and adoption != "base":
                            continue
                        for name, days in HORIZONS:
                            out.append(one(season, completion, retention, adoption, money, days or season))
    return out


def summary(rows):
    s = ["# DR-04 seasonal model grid (modeled, 1,000 active players)", "",
         "Base case: 60% completion, week-one retention 35%, base adoption. Gold is shown as total supply (minted minus removed) / circulating (held by active players).", "",
         "| Season | Purchased gold | One season | 1 year | 3 years | Circulating share at 1 year | Price index at 1 year |", "|---|---|---|---|---|---:|---:|"]
    pick = lambda **k: next(r for r in rows if all(r[a] == b for a, b in k.items()))
    for season in SEASONS:
        for money in MONEY:
            b = dict(season_days=season, money=money, completion="base", retention="base", adoption="base")
            one_s, yr, y3 = pick(days=season, **b), pick(days=365, **b), pick(days=1095, **b)
            cell = lambda r: f"{E.short(r['total_supply'])} / {E.short(r['circulating'])}"
            s.append(f"| {season} d | {money} | {cell(one_s)} | {cell(yr)} | {cell(y3)} | {yr['circulating_share']:.0%} | {yr['price_index']} |")
    s += ["", "Sensitivity at 75 days, 1 year, low purchased gold:", "", "| Variant | Total supply | Circulating | Recurring | Pass | Bought |", "|---|---|---|---|---|---|"]
    for label, k in (("base", {}), ("completion low (40%)", {"completion": "low"}), ("completion high (90%)", {"completion": "high"}),
                     ("retention low (25%)", {"retention": "low"}), ("retention high (50%)", {"retention": "high"}), ("pass and membership adoption x2", {"adoption": "double"})):
        b = dict(season_days=75, money="low", completion="base", retention="base", adoption="base", days=365)
        b.update(k)
        r = pick(**b)
        s.append(f"| {label} | {E.short(r['total_supply'])} | {E.short(r['circulating'])} | {E.short(r['recurring'])} | {E.short(r['pass'])} | {E.short(r['bought'])} |")
    return "\n".join(s) + "\n"


def test():
    c = config(75, "base", "base", "base", "none")
    assert abs(c["pass_gold"] - 7.4925 * M) < 1
    # No purchased gold: nothing from the pass or from buying.
    r = one(75, "base", "base", "base", "none", 365)
    assert r["pass"] == 0 and r["bought"] == 0 and r["recurring"] > 0
    # Inclusive tracks: a member's season earns 30M x completion, not 45M.
    assert E.recurring_week("seasonal", c["member_budget"], c) * 75 / 7 <= 30 * M
    # A longer season spreads the same budget thinner: less recurring gold in a year.
    a, b = one(60, "base", "base", "base", "low", 365), one(90, "base", "base", "base", "low", 365)
    assert a["recurring"] > b["recurring"]
    # Circulating never exceeds total supply.
    for r in grid()[:40]:
        assert r["circulating"] <= r["total_supply"] + 1, r
    print("seasonal_dr04: self-test passed")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=str(HERE.parent.parent / "target" / "dr04"))
    ap.add_argument("--test", action="store_true")
    a = ap.parse_args()
    if a.test:
        return test()
    out = pathlib.Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    rows = grid()
    with open(out / "dr04_seasonal_grid.csv", "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0].keys()))
        w.writeheader()
        w.writerows(rows)
    (out / "dr04_seasonal_summary.md").write_text(summary(rows))
    print(summary(rows))


if __name__ == "__main__":
    main()
