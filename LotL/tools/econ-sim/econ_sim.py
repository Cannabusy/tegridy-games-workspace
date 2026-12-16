#!/usr/bin/env python3
"""Economy simulation (ECON-013, P121 §38). MODELED results, not measured live data.

A weekly cohort model of a LotL world population. Every assumption is a number in DEFAULTS
(override any of them with `--config file.json`, same keys). It compares:

- population scenarios (active players held at N: new players replace those who leave),
- time horizons (30 days to 10 years),
- recurring reward budgets: "live" (today's flat 46,000 gold a day), "monthly" (P121 §19 A:
  15M free / 30M member per month) and "seasonal" (§19 B: the same per 75-day season),
- dungeon coin configurations (off, the ECON-010 candidate table, a quarter of it),
- low / medium / high monetization participation.

What it tracks each week: gold issued by source, gold removed by sink, gold held by active
players, by players who left (dormant) and by residents (sequestered: residents never buy),
Market turnover and tax, items generated / destroyed / consumed / kept, resident unsold stock,
liquidity, revenue, and a price pressure index.

Prices are NOT assumed to rise in proportion to gold supply. The index is
(active gold x velocity / goods traded) relative to week 1, raised to an elasticity (default
0.5), so it moves with spendable money, how fast it is spent, and how many goods exist. Gold held
by players who left and by residents does not chase goods.

Usage:
    python3 tools/econ-sim/econ_sim.py [--config c.json] [--out report.md] [--csv all.csv]
    python3 tools/econ-sim/econ_sim.py --test
"""
import argparse
import csv
import json
import math
import sys

M = 1_000_000

DEFAULTS = {
    # Population and play (assumptions; P121 §38 asks for these to be modeled)
    "populations": [10, 50, 100, 500, 1000, 5000, 10000],
    "horizons_days": [30, 90, 180, 365, 1095, 1825, 3650],
    "week1_retention": 0.35,        # share of a week's new players still active a week later
    "retention_decay": 0.55,        # survival after w weeks = week1_retention * w^-decay
    "days_active_per_week": 4.0,
    "hours_per_active_day": 2.0,
    # Stage by cumulative active hours (pricing::GOLD_TARGETS stages; mapping is an assumption)
    "stage_hours": [0, 10, 40, 120, 300],   # beginner, early, midgame, late, endgame from
    "stages": ["beginner", "early", "midgame", "late", "endgame"],
    # Recurring rewards (gold), P121 §19; completion = share of the budget an active player earns
    "free_budget": 15 * M,
    "member_budget": 30 * M,
    "season_days": 75,
    "reward_completion": 0.6,
    "live_daily_gold": 46_000,       # gold-generation-model.md: missions + calendar + free pass
    # Premium pass (P121 §20): bought with money, returns gold through play
    "pass_price_usd": 9.99,
    "pass_gold": 7.5 * M,
    "pass_completion": 0.7,
    "membership_usd": 7.99,
    # Monetization participation (share of active players), low / medium / high
    "monetization": {
        "low": {"member": 0.02, "pass": 0.03, "buyer": 0.01, "buyer_usd_month": 10},
        "medium": {"member": 0.05, "pass": 0.08, "buyer": 0.03, "buyer_usd_month": 15},
        "high": {"member": 0.10, "pass": 0.15, "buyer": 0.06, "buyer_usd_month": 25},
    },
    "gold_per_usd": 1 * M,           # pricing::GOLD_PER_DOLLAR
    # Fighting
    "pouch_gold_per_hour": 80,       # measured (gold-generation-model.md)
    "dungeon_share": 0.35,           # share of play time in dungeons
    "dungeon_clear_rate": 0.8,       # share of dungeon runs that clear (coins drop on a clear)
    # ECON-010 candidate, gold per dungeon hour with 5 min between clears, by stage
    # (dungeon-coins-econ010-2026-12-16.md, typical dungeon of each stage)
    "dungeon_coins": {"off": [0, 0, 0, 0, 0],
                      "econ010": [4_000, 20_000, 40_000, 130_000, 240_000],
                      "quarter": [1_000, 5_000, 10_000, 32_500, 60_000]},
    # Sinks
    "shop_gold_per_hour": [500, 2_000, 4_000, 6_000, 8_000],   # potions, fees (wanted, capped by gold held)
    "market_velocity": 0.25,         # share of an active player's gold spent on the Market a week
    "market_tax_pct": 2.0,           # town::EXCHANGE_TAX_PCT
    "resident_supply_share": 0.3,    # share of Market purchases that buy resident listings
    "residents_per_world": 175,
    "players_per_world": 1000,
    "resident_listings_per_hour": 2.0,   # per resident
    "resident_offer_cap": 8,         # unsold offers a resident can hold
    # Items (per active hour by stage unless noted)
    "gear_per_hour": [20, 45, 55, 55, 50],    # measured residents: ~55 gear a resident hour
    "gear_kept_share": 0.15,         # the rest is left in bags (expires)
    "consumables_per_hour": [10, 25, 30, 35, 40],
    "deaths_per_hour": [0.4, 0.3, 0.2, 0.15, 0.12],
    "softcore_share": 0.7,
    "items_lost_softcore": 10,       # whole pack
    "items_lost_permadeath": 24,     # pack + worn
    # Price index
    "price_elasticity": 0.5,
}


def survival(w, c):
    """Share of a cohort still active w weeks after joining (w = 0: all)."""
    return 1.0 if w == 0 else min(1.0, c["week1_retention"] * w ** -c["retention_decay"])


def stage_of(hours, c):
    s = 0
    for i, h in enumerate(c["stage_hours"]):
        if hours >= h:
            s = i
    return s


def recurring_week(reward, budget, c):
    """Recurring gold one active player earns in a week under a reward interpretation."""
    if reward == "live":
        return c["live_daily_gold"] * c["days_active_per_week"]
    per_day = budget / (30.0 if reward == "monthly" else c["season_days"])
    return per_day * 7 * c["reward_completion"]


def run(c, pop, weeks, reward="monthly", coins="off", money="medium"):
    """Simulate `weeks` weeks for a world population held at `pop` active players."""
    mon = c["monetization"][money]
    hours_wk = c["days_active_per_week"] * c["hours_per_active_day"]
    surv = [survival(w, c) for w in range(weeks + 2)]
    cohorts = []          # [size at join, gold per player, age in weeks]
    dormant = 0.0
    resident_gold = 0.0
    resident_stock = 0.0
    residents = c["residents_per_world"] * max(1, math.ceil(pop / c["players_per_world"]))
    t = {k: 0.0 for k in ("issued_recurring", "issued_pass", "issued_bought", "issued_coins",
                          "issued_pouch", "removed_shop", "removed_tax", "to_residents",
                          "turnover", "gear_generated", "gear_kept", "gear_destroyed",
                          "consumed", "acquired", "revenue_usd", "resident_sold")}
    base = None
    rows = []
    for wk in range(weeks):
        # Players who leave this week take their gold out of circulation (dormant).
        active = 0.0
        for co in cohorts:
            age = co[2]
            now, nxt = co[0] * surv[age], co[0] * surv[age + 1]
            dormant += (now - nxt) * co[1]
            co[2] += 1
            active += nxt
        new = max(0.0, pop - active)
        t["acquired"] += new
        cohorts.append([new, 0.0, 0])
        week_turnover = 0.0
        week_goods = 0.0
        active_gold = 0.0
        stage_count = [0.0] * len(c["stages"])
        for co in cohorts:
            n = co[0] * surv[co[2]]
            if n <= 0:
                continue
            st = stage_of(co[2] * hours_wk, c)
            stage_count[st] += n
            g = co[1]
            rec = (1 - mon["member"]) * recurring_week(reward, c["free_budget"], c) + \
                mon["member"] * recurring_week(reward, c["member_budget"], c)
            pas = mon["pass"] * c["pass_gold"] * c["pass_completion"] * 7 / c["season_days"]
            buy = mon["buyer"] * mon["buyer_usd_month"] * c["gold_per_usd"] * 7 / 30
            coin = hours_wk * c["dungeon_share"] * c["dungeon_clear_rate"] * c["dungeon_coins"][coins][st]
            pouch = hours_wk * c["pouch_gold_per_hour"]
            inflow = rec + pas + buy + coin + pouch
            g += inflow
            shop = min(g, hours_wk * c["shop_gold_per_hour"][st])
            g -= shop
            spend = g * c["market_velocity"]
            # Market: gold moves between players (net zero) except tax and resident purchases.
            tax = spend * c["market_tax_pct"] / 100
            res = spend * c["resident_supply_share"]
            g -= res + tax * (1 - c["resident_supply_share"])  # players pay tax as sellers
            co[1] = g
            for k, v in (("issued_recurring", rec), ("issued_pass", pas), ("issued_bought", buy),
                         ("issued_coins", coin), ("issued_pouch", pouch), ("removed_shop", shop)):
                t[k] += v * n
            t["removed_tax"] += tax * n
            t["to_residents"] += (res - tax * c["resident_supply_share"]) * n
            week_turnover += spend * n
            active_gold += g * n
            gear = hours_wk * c["gear_per_hour"][st]
            kept = gear * c["gear_kept_share"]
            deaths = hours_wk * c["deaths_per_hour"][st]
            lost = deaths * (c["softcore_share"] * c["items_lost_softcore"] +
                             (1 - c["softcore_share"]) * c["items_lost_permadeath"])
            t["gear_generated"] += gear * n
            t["gear_kept"] += kept * n
            t["gear_destroyed"] += min(lost, kept) * n
            t["consumed"] += hours_wk * c["consumables_per_hour"][st] * n
            week_goods += kept * n
        # Residents: list items, sell what players buy from them, keep the gold (never buy).
        listed = residents * c["resident_listings_per_hour"] * 24 * 7
        cap = residents * c["resident_offer_cap"]
        avg_price = (week_turnover / max(1.0, week_goods)) or 1.0
        bought = (week_turnover * c["resident_supply_share"]) / avg_price
        sold = min(resident_stock + listed, bought)
        resident_stock = min(cap, resident_stock + listed - sold)
        t["resident_sold"] += sold
        resident_gold += week_turnover * c["resident_supply_share"] * (1 - c["market_tax_pct"] / 100)
        t["turnover"] += week_turnover
        # Price pressure: spendable money x velocity per good traded, vs week 1.
        goods = week_goods + sold
        pressure = (active_gold * c["market_velocity"]) / max(1.0, goods)
        if base is None and pressure > 0:
            base = pressure
        index = (pressure / base) ** c["price_elasticity"] if base else 1.0
        monthly_rev = pop * (mon["member"] * c["membership_usd"] +
                             mon["pass"] * c["pass_price_usd"] * 30 / c["season_days"] +
                             mon["buyer"] * mon["buyer_usd_month"])
        t["revenue_usd"] += monthly_rev * 7 / 30
        issued = sum(v for k, v in t.items() if k.startswith("issued_"))
        removed = t["removed_shop"] + t["removed_tax"]
        rows.append({
            "week": wk + 1, "active": round(active + new), "acquired": round(t["acquired"]),
            "issued": issued, "removed": removed, "active_gold": active_gold,
            "dormant_gold": dormant, "resident_gold": resident_gold,
            "gold_per_active": active_gold / max(1.0, pop), "turnover": t["turnover"],
            "price_index": index, "gold_per_good": pressure, "liquidity": sold / max(1.0, resident_stock + listed),
            "resident_stock": resident_stock, "revenue_month_usd": monthly_rev,
            "stage_share": [s / max(1.0, sum(stage_count)) for s in stage_count],
            **{k: v for k, v in t.items()},
        })
    return rows


def short(v):
    a = abs(v)
    for d, s in ((1e12, "T"), (1e9, "B"), (1e6, "M"), (1e3, "K")):
        if a >= d:
            return f"{v / d:.1f}{s}"
    return f"{v:.0f}"


def weeks_of(days):
    return max(1, round(days / 7))


def report(c):
    out = ["# Economy simulation (ECON-013), MODELED", "",
           "Generated by `tools/econ-sim/econ_sim.py`. Every number below is a model output from the",
           "assumptions in the script's DEFAULTS, not measured live data. Gold in the game's units",
           "(1M gold = $1 reference). 'Dormant' = held by players who left; 'residents' = paid to",
           "resident sellers, who never buy (sequestered). 'Spend per good' = active gold x velocity /",
           "goods reaching the Market that week (a price level, comparable across runs). Price index",
           "= spend per good against the same run's week 1, to the elasticity (default 0.5).", ""]
    yr = weeks_of(365)

    def line(r):
        return (f"| {short(r['issued'])} | {short(r['removed'])} | {short(r['active_gold'])} | "
                f"{short(r['dormant_gold'])} | {short(r['resident_gold'])} | {short(r['gold_per_active'])} | "
                f"{short(r['gold_per_good'])} | {r['price_index']:.2f} |")

    head = "| Issued | Removed | Active held | Dormant | Residents | Per active player | Spend per good | Price index |"
    out += ["## 1. Population scenarios after one year (medium monetization, coins off)", ""]
    for reward in ("live", "monthly", "seasonal"):
        out += [f"**Rewards: {reward}**", "", "| Active players " + head, "|---:" * 9 + "|"]
        for p in c["populations"]:
            r = run(c, p, yr, reward)[-1]
            out.append(f"| {p} " + line(r))
        out.append("")
    out += ["## 2. Time horizons, 1,000 active players (medium monetization, coins off)", "",
            "| Days | Rewards " + head + " Acquired players |", "|---:|---" + "|---:" * 9 + "|"]
    longest = weeks_of(max(c["horizons_days"]))
    for reward in ("live", "monthly", "seasonal"):
        rows = run(c, 1000, longest, reward)
        for d in c["horizons_days"]:
            r = rows[weeks_of(d) - 1]
            out.append(f"| {d} | {reward} " + line(r) + f" {r['acquired']:,.0f} |")
    out += ["", "## 3. Issued gold by source, 1,000 active players, one year (medium monetization)", "",
            "| Rewards | Coins | Recurring | Premium pass | Bought | Dungeon coins | Pouch | Shop sink | Tax | To residents |",
            "|---|---|---:|---:|---:|---:|---:|---:|---:|---:|"]
    for reward in ("live", "monthly", "seasonal"):
        for coins in ("off", "quarter", "econ010"):
            r = run(c, 1000, yr, reward, coins)[-1]
            out.append(f"| {reward} | {coins} | {short(r['issued_recurring'])} | {short(r['issued_pass'])} | "
                       f"{short(r['issued_bought'])} | {short(r['issued_coins'])} | {short(r['issued_pouch'])} | "
                       f"{short(r['removed_shop'])} | {short(r['removed_tax'])} | {short(r['to_residents'])} |")
    out += ["", "## 4. Monetization participation, 1,000 active players, one year (monthly rewards, coins off)", "",
            "| Level | Revenue a month (USD) | Bought gold share of issued | Per active player | Spend per good |",
            "|---|---:|---:|---:|---:|"]
    for money in ("low", "medium", "high"):
        r = run(c, 1000, yr, "monthly", "off", money)[-1]
        out.append(f"| {money} | {r['revenue_month_usd']:,.0f} | {100 * r['issued_bought'] / max(1, r['issued']):.1f}% | "
                   f"{short(r['gold_per_active'])} | {short(r['gold_per_good'])} |")
    r = run(c, 1000, yr)[-1]
    out += ["", "## 5. Items and Market, 1,000 active players, one year (monthly rewards, coins off)", "",
            "| Gear generated | Kept | Destroyed on death | Consumables used | Market turnover | Resident items sold | Resident unsold stock | Liquidity (week) |",
            "|---:|---:|---:|---:|---:|---:|---:|---:|",
            f"| {short(r['gear_generated'])} | {short(r['gear_kept'])} | {short(r['gear_destroyed'])} | "
            f"{short(r['consumed'])} | {short(r['turnover'])} | {short(r['resident_sold'])} | "
            f"{short(r['resident_stock'])} | {r['liquidity']:.2f} |", "",
            "Stage mix of active players at one year: " +
            ", ".join(f"{s} {100 * v:.0f}%" for s, v in zip(c["stages"], r["stage_share"])), ""]
    return "\n".join(out)


def all_rows(c):
    longest = weeks_of(max(c["horizons_days"]))
    for p in c["populations"]:
        for reward in ("live", "monthly", "seasonal"):
            for coins in c["dungeon_coins"]:
                for money in c["monetization"]:
                    rows = run(c, p, longest, reward, coins, money)
                    for d in c["horizons_days"]:
                        r = dict(rows[weeks_of(d) - 1])
                        r.pop("stage_share")
                        yield {"population": p, "days": d, "rewards": reward, "coins": coins,
                               "monetization": money, **r}


def test():
    c = dict(DEFAULTS)
    rows = run(c, 1000, 52)
    # Population is held at N.
    assert all(abs(r["active"] - 1000) <= 1 for r in rows), rows[-1]["active"]
    # Gold is conserved: issued - removed = active + dormant + residents.
    r = rows[-1]
    held = r["active_gold"] + r["dormant_gold"] + r["to_residents"]
    assert abs((r["issued"] - r["removed"]) - held) < 1e-6 * max(1, r["issued"]), (r["issued"] - r["removed"], held)
    # Seasonal issues 30/75 of monthly recurring gold.
    m = run(c, 100, 52, "monthly")[-1]["issued_recurring"]
    s = run(c, 100, 52, "seasonal")[-1]["issued_recurring"]
    assert abs(s / m - 30 / 75) < 1e-9, s / m
    # Coins off issue none; more coins issue more.
    assert run(c, 100, 26, coins="off")[-1]["issued_coins"] == 0
    assert run(c, 100, 26, coins="econ010")[-1]["issued_coins"] > run(c, 100, 26, coins="quarter")[-1]["issued_coins"] > 0
    # More monetization, more revenue and more bought gold.
    lo, hi = run(c, 100, 26, money="low")[-1], run(c, 100, 26, money="high")[-1]
    assert hi["revenue_month_usd"] > lo["revenue_month_usd"] and hi["issued_bought"] > lo["issued_bought"]
    # Price index starts at 1 and is not proportional to total supply (dormant gold doesn't count).
    assert abs(rows[0]["price_index"] - 1) < 1e-9
    assert report(c).startswith("# Economy simulation")
    print("econ_sim: all tests passed")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--config")
    ap.add_argument("--out")
    ap.add_argument("--csv")
    ap.add_argument("--test", action="store_true")
    a = ap.parse_args()
    if a.test:
        test()
        return
    c = dict(DEFAULTS)
    if a.config:
        with open(a.config, encoding="utf-8") as f:
            c.update(json.load(f))
    text = report(c)
    if a.out:
        with open(a.out, "w", encoding="utf-8") as f:
            f.write(text + "\n")
    else:
        sys.stdout.write(text + "\n")
    if a.csv:
        rows = list(all_rows(c))
        with open(a.csv, "w", newline="", encoding="utf-8") as f:
            w = csv.DictWriter(f, fieldnames=list(rows[0]))
            w.writeheader()
            w.writerows(rows)


if __name__ == "__main__":
    main()
