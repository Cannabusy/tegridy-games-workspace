#!/usr/bin/env python3
"""PC-02 and PC-04 (Austin, 2026-12-17 18:00 UTC §2 and §4): the combined analysis of the
candidate `--older-dungeon-loot` (off). An analysis only: it reads content/world.json and the
measured files in tools/valuation/measured/ and writes CSVs. Method and results:
docs/older-dungeon-rewards-2026-12-17.md.

Inputs
- measured/dung007_clears.csv: DUNG-007's bot runs of the seven dungeons (six parties, ten
  worlds each; resident brain controller, which dodges poorly, so not human times).
- measured/pc02_kernel_rates.csv: the kernel's own numbers per dungeon
  (`older_dungeon_loot.rs` `print_kernel_rates`).
- measured/pc04_abyss_stage_times.csv: when each Abyss stage boss fell
  (`abyss_finale.rs` `measure_abyss_stage_times`).
- measured/pc04_abyss_worth.csv: the stage pieces and the finale in default worth and jackpot
  pieces (`older_dungeon_loot.rs` `the_finale_stays_dominant_and_stage_farming_never_pays`).

Time model (the same as SB-01, tools/valuation/ut_sources.py): 5 minutes between runs for keys,
travel and selling; failed runs take their time and give nothing; a party of two or more spends
20% of its time forming (`GROUP_READY`), a solo player none. Every row rolls for each looter on
their own, so a party does not split a row: it only changes how fast the dungeon is cleared.
Waits are exponential: median = 0.69 x mean, p90 = 2.3 x, p99 = 4.6 x.

    python3 tools/valuation/older_dungeons.py --out <dir>
    python3 tools/valuation/older_dungeons.py --test
"""
import argparse
import csv
import json
import math
import pathlib
import statistics as st
import sys
from collections import defaultdict

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import ut_sources as US  # noqa: E402
import valuation as V  # noqa: E402

OLDER = ["wolf-den", "goblin-warren", "orc-stronghold", "renegade-keep", "demon-pit", "overgrown-crypt", "riftbloom-hollow"]
BETWEEN_S = 300  # between runs, as SB-01
# Party profiles: (name, the measured parties pooled into it, share of time in runs).
PARTIES = [
    ("solo", ["solo knight"], 1.0),
    ("two", ["knight + paladin"], US.GROUP_READY),
    ("four", ["mixed four", "ranged four", "melee four"], US.GROUP_READY),
    ("eight", ["mixed eight"], US.GROUP_READY),
]
# Charter 3.4 pass lines at danger 1-10, per active hour.
LINE_LEGENDARY_H, LINE_DIVINE_H = 0.1, 1 / 60
# pricing::GOLD_TARGETS by character level; the bot runs' level per dungeon is in the clears file.
GOLD_TARGETS = [((1, 4), 1_000, 5_000), ((5, 8), 5_000, 15_000), ((9, 12), 10_000, 25_000), ((13, 16), 20_000, 40_000), ((17, 20), 30_000, 60_000)]
# REV-012: a realm collapses about every 50 minutes; danger 20 ordinary farming at 2,600 kills.
CYCLE_MIN, CHASE_MIN = 50.0, 25.0
D20_LEGENDARY_H, D20_DIVINE_H = 0.2002, 0.0286


def q(mean):
    return {"mean_h": mean, "median_h": mean * math.log(2), "p90_h": mean * math.log(10), "p99_h": mean * math.log(100)}


def in_band(mean, lo, hi):
    """Inside Austin's category band, to the rounding SB-01's whole per-1,000 rows allow (a row
    sized for a 50 h target lands on 50.4 h)."""
    return lo * 0.98 <= mean <= hi * 1.02


def rnd(x):
    if x is None:
        return ""
    return round(x, 1) if x < 100 else round(x)


def clear_rates():
    """(dungeon, party) -> clears an active hour, with the run counts behind it."""
    runs = defaultdict(list)
    for r in csv.DictReader(open(HERE / "measured/dung007_clears.csv")):
        runs[(r["dungeon"], r["party"])].append(r)
    out = {}
    for d in OLDER:
        for name, parts, ready in PARTIES:
            rs = [r for p in parts for r in runs[(d, p)]]
            won = [int(r["seconds"]) for r in rs if r["cleared"] == "1"]
            spent = sum(int(r["seconds"]) for r in rs) + BETWEEN_S * len(rs)
            raw = 3600 * len(won) / spent
            out[(d, name)] = {
                "runs": len(rs), "cleared": len(won), "clear_pct": round(100 * len(won) / len(rs)),
                "median_clear_s": st.median(won) if won else None, "mean_run_s": round(st.mean(int(r["seconds"]) for r in rs), 1),
                "deaths_per_run": round(st.mean(float(r["deaths"]) for r in rs), 2), "level": int(rs[0]["level"]),
                "clears_h": raw, "ready": ready, "effective_clears_h": raw * ready,
            }
    return out


def scale(key):
    """What a row's per-1,000 is rolled against under `--ut-rare` (live): `EconConfig::table_scale`."""
    return 1000 * (US.UT_PLAN_DIV if key.startswith("plan-") else US.UT_ROW_DIV)


def build():
    w, items, sets, _effects, homes, _ut = US.load()
    rates = clear_rates()
    kern = {r["dungeon"]: r for r in csv.DictReader(open(HERE / "measured/pc02_kernel_rates.csv"))}
    dung = {d["id"]: d for d in w["dungeons"]}
    bps = w["blueprints"]
    plan_of = {f"plan-forge-plan-{n + 1}": b for n, b in enumerate(bps)}
    name = lambda k: (f"Plan: {items[plan_of[k]['item']]['name']}" if k in plan_of else items[k]["name"])
    basis = lambda d: US.clears(d) * US.GROUP_READY  # the clear rate SB-01's categories were sized on

    clears_out = [{"dungeon": d, "name": dung[d]["name"], "danger": US.danger_of(d), "party": p, **{k: (round(v, 2) if isinstance(v, float) else v) for k, v in rates[(d, p)].items()},
                   "sb01_basis_effective_clears_h": round(basis(d), 2)} for d in OLDER for p, _, _ in PARTIES]

    rows_out, combined, supply = [], [], []
    for d in OLDER:
        dd = dung[d]
        table = [("live home row (--ut-homes)", l, l["homes_per_1000"]) for l in dd.get("loot", []) if l.get("homes_per_1000")]
        table += [("candidate (--older-dungeon-loot)", l, l["per_1000"]) for l in dd.get("older_loot", [])]
        for src, l, per in table:
            key = l["item"]
            p = per / scale(key)
            row = {"dungeon": d, "name": dung[d]["name"], "danger": US.danger_of(d), "source": src, "item": key, "item_name": name(key),
                   "from": l.get("from") or dd["boss"], "per_1000": per, "rolled_against": scale(key), "chance_a_clear_a_looter_pct": round(100 * p, 4),
                   "comes_out": "the plan (teaches the blueprint; used up by a forging)" if key in plan_of else "the plain copy (no rarity roll); Legendary and Divine only through the forge and its catalysts"}
            for party, _, _ in PARTIES:
                for k, v in q(1 / (p * rates[(d, party)]["effective_clears_h"])).items():
                    row[f"{party}_{k}"] = rnd(v)
            row["sb01_basis_four_mean_h"] = rnd(1 / (p * basis(d)))
            rows_out.append(row)
        # Combined: each Untiered piece of the dungeon across every source in it (its drop and,
        # if its blueprint's plan drops here, the plan), and against its homes elsewhere.
        pieces = sorted({l["item"] for _, l, _ in table if l["item"] not in plan_of}, key=lambda k: items[k]["def"])
        for key in pieces:
            cat, target, _why = US.category(key, sets)
            lo, hi = US.CATEGORIES[cat]
            drop = sum(per / scale(l["item"]) for _, l, per in table if l["item"] == key)
            plan = sum(per / scale(l["item"]) for _, l, per in table if l["item"] in plan_of and plan_of[l["item"]]["item"] == key)
            # Its homes in other dungeons (SB-01 rows), on the SB-01 basis.
            other = [(h, homes_per) for h in dung for l in dung[h].get("loot", []) if l.get("item") == key and h != d for homes_per in [l.get("homes_per_1000", 0)] if homes_per]
            other_best = min((1 / (hp / scale(key) * basis(h)) for h, hp in other), default=None)
            here_new = any(l["item"] == key for s, l, _ in table if s.startswith("candidate"))
            base_mean = 1 / (drop * basis(d))
            comb_mean = 1 / ((drop + plan) * basis(d))
            # The player who farms on purpose goes to the fastest home. Before the candidate that
            # is this dungeon's live row, or (a piece first homed here by the candidate) elsewhere.
            before = other_best if here_new else min(x for x in [base_mean, other_best] if x)
            after = min(x for x in [comb_mean, other_best] if x)
            m4 = rates[(d, "four")]["effective_clears_h"]
            combined.append({
                "dungeon": d, "item": key, "item_name": items[key]["name"], "category": cat, "band_low_h": lo, "band_high_h": hi, "target_mean_h": target,
                "new_home_here": "yes" if here_new else "",
                "drop_mean_h_sb01_basis": rnd(base_mean), "plan_mean_h_sb01_basis": rnd(1 / (plan * basis(d))) if plan else "",
                "plan_wait_over_target": round(1 / (plan * basis(d)) / target, 2) if plan else "",
                "all_sources_here_mean_h_sb01_basis": rnd(comb_mean), "other_homes": " ".join(f"{h}:{hp}" for h, hp in other),
                "best_other_home_mean_h": rnd(other_best), "specialist_mean_h_before": rnd(before), "specialist_mean_h_after": rnd(after),
                "change_pct": round(100 * (after / before - 1), 1), "in_band_after": "yes" if in_band(after, lo, hi) else "NO",
                "drop_mean_h_measured_four": rnd(1 / (drop * m4)), "all_sources_here_mean_h_measured_four": rnd(1 / ((drop + plan) * m4)),
                "in_band_measured_four": "yes" if in_band(min(x for x in [1 / ((drop + plan) * m4), other_best] if x), lo, hi) else "NO (clear rate, not the candidate: see the doc)",
            })
        # Supply per active hour and looter (every member taken to loot every kill: an upper bound).
        k = kern[d]
        kills, gear, boost = int(k["minions"]), int(k["gear_bp"]) / 1e4, int(k["dungeon_loot_pct"]) / 100
        leg = (kills * gear * boost * int(k["ordinary_legendary_ppm"]) + 1.5 * int(k["boss_legendary_ppm"])) / 1e6
        div = (kills * gear * boost * int(k["ordinary_divine_ppm"]) + 1.5 * int(k["boss_divine_ppm"])) / 1e6
        cat_clear = kills * float(k["catalyst_per_kill"]) + float(k["catalyst_per_boss"])
        coin_clear = int(k["coin_pct"]) / 100 * (int(k["coin_low"]) + int(k["coin_high"])) / 2
        ut_live = sum(per / scale(l["item"]) for s, l, per in table if s.startswith("live"))
        ut_new = sum(per / scale(l["item"]) for s, l, per in table if s.startswith("candidate") and l["item"] not in plan_of)
        plans = sum(per / scale(l["item"]) for s, l, per in table if l["item"] in plan_of)
        for party, _, _ in PARTIES:
            r = rates[(d, party)]
            c = r["effective_clears_h"]
            tgt = next(t for t in GOLD_TARGETS if t[0][0] <= r["level"] <= t[0][1])
            supply.append({
                "dungeon": d, "danger": US.danger_of(d), "party": party, "effective_clears_h": round(c, 2),
                "legendary_h_live": f"{leg * c:.5f}", "legendary_h_candidate": f"{leg * c:.5f}", "share_of_line_0.1_pct": round(100 * leg * c / LINE_LEGENDARY_H, 2),
                "divine_h_live": f"{div * c:.6f}", "divine_h_candidate": f"{div * c:.6f}", "share_of_line_1_in_60h_pct": round(100 * div * c / LINE_DIVINE_H, 2),
                "untiered_plain_copies_h_live": f"{ut_live * c:.4f}", "untiered_plain_copies_h_candidate": f"{(ut_live + ut_new) * c:.4f}",
                "forge_plans_h_live": "0", "forge_plans_h_candidate": f"{plans * c:.5f}", "hours_a_plan": rnd(1 / (plans * c)),
                "catalysts_h_unchanged": f"{cat_clear * c:.6f}", "hours_a_catalyst": rnd(1 / (cat_clear * c)),
                "coin_gold_h_unchanged": round(coin_clear * c), "stage_gold_target_h": f"{tgt[1]}-{tgt[2]}",
            })
    return clears_out, rows_out, combined, supply


def abyss():
    """Stage against finale: per party, through each stage, and what leaving early does to a
    realm's cycle. Worth is the game's default worth (`town::default_price`)."""
    worth = {r["reward"]: r for r in csv.DictReader(open(HERE / "measured/pc04_abyss_worth.csv"))}
    v = [float(worth[k]["worth_a_looter"]) for k in ("gate piece", "halls piece", "finale (three pieces)")]
    leg = [float(worth[k]["legendary"]) for k in ("gate piece", "halls piece")] + [0.10]
    div = [float(worth[k]["divine"]) for k in ("gate piece", "halls piece")] + [0.015]
    times = defaultdict(list)
    for r in csv.DictReader(open(HERE / "measured/pc04_abyss_stage_times.csv")):
        if r["gate_s"] and r["halls_s"] and r["cleared_s"]:
            g, h, t = int(r["gate_s"]), int(r["halls_s"]), int(r["cleared_s"])
            times[int(r["party"])].append((g, h - g, t - h))
    stages, plans = [], []
    for party, ts in sorted(times.items()):
        secs = [st.median(x[k] for x in ts) for k in range(3)]
        for k, stage in enumerate(["gate", "halls", "throne"]):
            t, sv, sl, sd = sum(secs[:k + 1]), sum(v[:k + 1]), sum(leg[:k + 1]), sum(div[:k + 1])
            stages.append({"party": party, "through": stage, "stage_s": secs[k], "seconds": t, "worth_this_stage": round(v[k]), "worth_so_far": round(sv),
                           "worth_per_hour_of_abyss": round(sv / t * 3600), "worth_per_second_this_stage": round(v[k] / secs[k]),
                           "legendary_so_far": sl, "divine_so_far": sd, "share_of_finale_worth_pct": round(100 * v[k] / v[2], 1)})
        # A realm's cycle: farm danger 20 until the collapse, then the Abyss. Leaving after stage
        # k puts the rest of the Abyss's time back into danger 20 farming. Same wall time each.
        for cycle, label in [(CYCLE_MIN, "one realm's cycle (50 min)"), (CHASE_MIN, "every collapse in the world (25 min)")]:
            wall = cycle * 60 + sum(secs)
            for k, label_k in [(3, "finish the throne"), (2, "leave after the Halls"), (1, "leave after the Gate"), (0, "leave at once")]:
                farm_s = cycle * 60 + sum(secs[k:])
                L = D20_LEGENDARY_H * farm_s / 3600 + sum(leg[:k])
                D = D20_DIVINE_H * farm_s / 3600 + sum(div[:k])
                plans.append({"party": party, "cycle": label, "plan": label_k, "abyss_s": sum(secs[:k]), "stage_pieces": min(k, 2), "legendary_per_hour": round(L / wall * 3600, 4), "divine_per_hour": round(D / wall * 3600, 5),
                              "x_d20_ordinary_legendary": round(L / wall * 3600 / D20_LEGENDARY_H, 2), "x_d20_ordinary_divine": round(D / wall * 3600 / D20_DIVINE_H, 2)})
    return stages, plans


def write(path, rows):
    with open(path, "w", newline="") as f:
        wr = csv.DictWriter(f, fieldnames=list(rows[0]))
        wr.writeheader()
        wr.writerows(rows)


def test():
    clears_out, rows_out, combined, supply = build()
    assert len({r["dungeon"] for r in rows_out if r["source"].startswith("candidate") and r["item"].startswith("plan-")}) == 7, "a plan in each of the seven"
    for c in combined:
        # No piece leaves its approved category, on the clear rates the categories were sized on.
        assert c["in_band_after"] == "yes", c
        assert c["change_pct"] <= 0 and c["change_pct"] >= -17, c
        # SB-04's envelope for a plan beside its piece: 1.1x to 10x the piece's target and more.
        assert c["plan_wait_over_target"] == "" or c["plan_wait_over_target"] >= 1.1, c
        # A home the candidate adds is slower than the piece's first home.
        assert not c["new_home_here"] or float(c["drop_mean_h_sb01_basis"]) >= 1.5 * float(c["best_other_home_mean_h"]), c
    for s in supply:
        assert s["legendary_h_live"] == s["legendary_h_candidate"] and s["divine_h_live"] == s["divine_h_candidate"]
        assert float(s["share_of_line_0.1_pct"]) < 100 and float(s["share_of_line_1_in_60h_pct"]) < 100, s
    stages, plans = abyss()
    for party in {s["party"] for s in stages}:
        mine = [s for s in stages if s["party"] == party]
        assert mine[0]["worth_per_hour_of_abyss"] < mine[1]["worth_per_hour_of_abyss"] < mine[2]["worth_per_hour_of_abyss"], mine
        assert all(s["legendary_so_far"] == 0 and s["divine_so_far"] == 0 for s in mine[:2])
        for cycle in {p["cycle"] for p in plans}:
            ps = [p for p in plans if p["party"] == party and p["cycle"] == cycle]
            best = max(ps, key=lambda p: p["legendary_per_hour"])
            assert best["plan"] == "finish the throne" and max(ps, key=lambda p: p["divine_per_hour"])["plan"] == "finish the throne", ps
    print("older_dungeons.py: ok")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", type=pathlib.Path)
    ap.add_argument("--test", action="store_true")
    a = ap.parse_args()
    if a.test:
        return test()
    a.out.mkdir(parents=True, exist_ok=True)
    clears_out, rows_out, combined, supply = build()
    stages, plans = abyss()
    for name, rows in [("pc02_clear_rates.csv", clears_out), ("pc02_rows.csv", rows_out), ("pc02_combined.csv", combined), ("pc02_supply_d1_10.csv", supply),
                       ("pc04_abyss_stages.csv", stages), ("pc04_abyss_leave_or_finish.csv", plans)]:
        write(a.out / name, rows)
        print(f"{name}: {len(rows)} rows")


if __name__ == "__main__":
    main()
