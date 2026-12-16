#!/usr/bin/env python3
"""CD-03 (Austin's continuation directive 2026-12-16 §3): why the forge makes one named
Legendary or Divine piece so much faster than drops do, factor by factor, and targeted
candidates that touch only the Legendary and Divine forge steps. Gathering rates, station costs
and the lower forge steps stay as deployed. An analysis only: nothing here changes the game.

Inputs: the forge hours CSV (kernel/tests/valuation.rs craft_hours: bars, essence and hours of
the workbench and each step by tier) and the DR-08 table (drop rates of one named piece by
rarity and profile). Times are Monte Carlo (40,000 players a cell): forge route = fixed input
hours + catalyst waits (exponential each) + any copy wait, raced against the drop route.

    python3 tools/valuation/forge_candidates.py --craft craft.csv --dr08 dr08_specific_item_acquisition.csv --out <dir>
    python3 tools/valuation/forge_candidates.py --test
"""
import argparse
import csv
import json
import pathlib
import random
import statistics as st
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import valuation as V  # noqa: E402

N = 40_000
# Divine Catalysts an hour at the best danger in reach with the live CATALYST_X = 10
# (acquisition.catalyst_rate): intermediate 0.0228, endgame 0.143.
CAT_H = {"intermediate": 0.0228, "endgame": 0.143}
PROFILE_CRAFT = {"intermediate": "mid", "endgame": "endgame"}

# Candidates: Legendary step = forge step 3, Divine = step 4. Each changes only those steps.
#   cats: catalysts the Legendary / Divine step take; cat_x: catalyst chance multiplier (live 10)
#   copy: the Legendary step also uses up a second Rare-or-better copy of the same design
#   p: success chance of the Legendary / Divine step (a failed try burns that step's inputs,
#      the item stays)
SCENARIOS = {
    "now": {"cats": (0, 1), "cat_x": 10, "copy": False, "p": (1.0, 1.0)},
    "F1 catalyst on Legendary (1), Divine 3, chance x3": {"cats": (1, 3), "cat_x": 3, "copy": False, "p": (1.0, 1.0)},
    "F2 Legendary uses up a second Rare copy": {"cats": (0, 1), "cat_x": 10, "copy": True, "p": (1.0, 1.0)},
    "F3 success chance Legendary 25%, Divine 10%": {"cats": (0, 1), "cat_x": 10, "copy": False, "p": (0.25, 0.10)},
    "F1+F2": {"cats": (1, 3), "cat_x": 3, "copy": True, "p": (1.0, 1.0)},
}


def load(craft_csv, dr08_csv):
    craft = {}
    for r in csv.DictReader(open(craft_csv)):
        f, e = float(r["hours_fresh"]), float(r["hours_endgame"])
        craft[(int(r["tier"]), r["step"])] = {"fresh": f, "mid": (f + e) / 2, "endgame": e, "bars": int(r["bars"]), "essence": int(r["essence"])}
    drops = {}
    for r in csv.DictReader(open(dr08_csv)):
        if r["tier"].startswith("T") and r["profile"] in CAT_H:
            drops.setdefault((int(r["tier"][1:]), r["profile"], r["rarity"]), []).append(float(r["drop_rate_per_h"]))
    return craft, drops


def sample(rng, fixed, steps, cat_rate, cats, copy_rate, drop_rate):
    """One player's hours to a named piece: forge route vs drop route, whichever is first."""
    t = fixed
    for step_h, p in steps:  # a step with success chance p: geometric tries, each paying step_h
        tries = 1
        while rng.random() >= p:
            tries += 1
        t += step_h * tries
    for _ in range(cats):
        t += rng.expovariate(cat_rate)
    if copy_rate:
        t = max(t, rng.expovariate(copy_rate))  # the copy drops while the player farms inputs
    if drop_rate > 0:
        t = min(t, rng.expovariate(drop_rate))
    return t


def cell(craft, drops, tier, prof, target, sc, rng):
    k = PROFILE_CRAFT[prof]
    step = lambda s: craft[(tier, s)][k]
    fixed = step("bench") + step("1") + step("2")
    lam = st.median(drops[(tier, prof, target)])
    rare_rate = st.median(drops[(tier, prof, "Rare")])
    cat_rate = CAT_H[prof] * sc["cat_x"] / 10
    steps = [(step("3"), sc["p"][0])]
    cats = sc["cats"][0]
    if target == "Divine":
        steps.append((step("4"), sc["p"][1]))
        cats += sc["cats"][1]
    xs = sorted(sample(rng, fixed, steps, cat_rate, cats, rare_rate if sc["copy"] else 0, lam) for _ in range(N))
    return {"mean": sum(xs) / N, "median": xs[N // 2], "p90": xs[int(N * .9)], "p99": xs[int(N * .99)]}


def factors(craft, tier, prof):
    """Where the forge's hours go for one named Legendary / Divine piece (no luck involved)."""
    k = PROFILE_CRAFT[prof]
    out = {}
    for s in ("bench", "1", "2", "3", "4"):
        out[s] = craft[(tier, s)][k]
    out["catalyst_wait_mean"] = 1 / CAT_H[prof]
    return out


def build(craft_csv, dr08_csv, out):
    out = pathlib.Path(out)
    out.mkdir(parents=True, exist_ok=True)
    craft, drops = load(craft_csv, dr08_csv)
    rng = random.Random(0xF06E)
    rows = []
    for prof in ("intermediate", "endgame"):
        for tier in (6, 7, 8, 9, 10):
            if (tier, prof, "Legendary") not in drops:
                continue
            for target in ("Legendary", "Divine"):
                lam = st.median(drops[(tier, prof, target)])
                for name, sc in SCENARIOS.items():
                    if prof == "intermediate" and tier > 6:
                        continue  # the forge needs the tier's paying ring (PAYER_RING) in reach
                    c = cell(craft, drops, tier, prof, target, sc, rng)
                    rows.append({"profile": prof, "tier": f"T{tier}", "rarity": target, "scenario": name,
                                 "mean_h": round(c["mean"], 1), "median_h": round(c["median"], 1), "p90_h": round(c["p90"], 1), "p99_h": round(c["p99"], 1),
                                 "drop_only_mean_h": round(1 / lam) if lam else ""})
    with open(out / "cd03_forge_candidates.csv", "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0].keys()))
        w.writeheader()
        w.writerows(rows)
    fac = [{"tier": f"T{t}", "profile": "endgame", **{k: round(v, 2) for k, v in factors(craft, t, "endgame").items()}} for t in (6, 8, 10)]
    with open(out / "cd03_forge_factors.csv", "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=list(fac[0].keys()))
        w.writeheader()
        w.writerows(fac)
    return rows, fac


def test():
    rng = random.Random(1)
    xs = [sample(rng, 5.0, [(1.0, 1.0)], 1.0, 0, 0, 0) for _ in range(100)]
    assert all(abs(x - 6.0) < 1e-9 for x in xs)
    xs = [sample(rng, 0.0, [(1.0, 0.5)], 1.0, 0, 0, 0) for _ in range(20000)]
    assert abs(sum(xs) / len(xs) - 2.0) < 0.05  # geometric tries, mean 1/p
    xs = [sample(rng, 0.0, [], 0.5, 2, 0, 0) for _ in range(20000)]
    assert abs(sum(xs) / len(xs) - 4.0) < 0.1  # two catalyst waits of mean 2
    print("forge_candidates: self-test passed")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--craft")
    ap.add_argument("--dr08")
    ap.add_argument("--out", default=str(V.LOTL / "target" / "forge"))
    ap.add_argument("--test", action="store_true")
    a = ap.parse_args()
    if a.test:
        return test()
    rows, fac = build(a.craft, a.dr08, a.out)
    for r in rows:
        print(r)
    for r in fac:
        print(r)


if __name__ == "__main__":
    main()
