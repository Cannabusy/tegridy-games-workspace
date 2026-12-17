#!/usr/bin/env python3
"""DR-08: specific-item acquisition times across all sources combined (Austin's decision
response 2026-12-16). An analysis only: nothing here changes the game.

For one named piece at a rarity (or better: a rarer copy serves the same player), the time to
get it is the first of these to happen, for a player who plays the best danger within reach:

- Drops: ordinary kills in the realm, dungeon boss kills, world event bosses and the Abyss's last
  boss. All are drawn in the same played hour (the profile's time split), so their rates add up.
  The waiting time is exponential.
- The forge: the workbench (Common), then upgrade steps (the gathering hours for bars and
  essence) and the Divine Catalyst for the last step, whose own wait is exponential.
  The time is fixed, plus the catalyst wait.

    S(t) = exp(-lambda t) * S_forge(t)
    mean = integral of S
    median, p90, p99 by bisection

Untiered pieces have no forge and come from their home row (clears) and the general pool (event
bosses, the Abyss). The script also measures the 49 pieces that only the general pool gives
under three candidate pool changes (section "pool candidates"). Those are candidates only.

    python3 tools/valuation/acquisition.py --package <audit package dir> --shares shares.csv --craft craft.csv --out <dir>
    python3 tools/valuation/acquisition.py --test
"""
import argparse
import csv
import json
import math
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import valuation as V  # noqa: E402
import candidate as C  # noqa: E402
import random

# Player profiles. Assumptions, stated in the report. `realm` and `dungeon` are the share of a
# played hour; `reach` is the highest danger the player can farm.
PROFILES = {
    "fresh": {"reach": 8, "kills_h": 700, "realm": 0.75, "dungeon": 0.25, "event_h": 0.25, "abyss_h": 0.0, "craft": "fresh"},
    "intermediate": {"reach": 14, "kills_h": 1500, "realm": 0.6, "dungeon": 0.4, "event_h": 0.5, "abyss_h": 0.1, "craft": "mid"},
    "endgame": {"reach": 20, "kills_h": 2600, "realm": 0.5, "dungeon": 0.5, "event_h": 0.5, "abyss_h": 0.25, "craft": "endgame"},
}
CLEARS_H = 9.0  # dungeon clears an hour spent in dungeons (ECON-010 measured 8.5-10.9)
BOSS_PIECES = 1.5  # boss gear pieces a kill: 1 + a 50% second piece at loot rate 100
PAYER_RING = [5, 5, 5, 5, 5, 6, 9, 12, 15, 18, 20]  # progression::PAYER_RING
UT_SHARE = {2: 1.0, 3: 0.40, 4: 0.04}
RARITY = V.RARITY


def rarity_table(name):
    src = (V.LOTL / "crates/shared/src/progression.rs").read_text()
    body = re.search(r"pub const " + name + r": RarityTable = RarityTable \{(.*?)\n\};", src, re.S).group(1)
    rows = [V.nums(r) for r in re.findall(r"\[([\d_,\s]+)\]", body)]
    assert len(rows) == 20, name
    return rows


def at_least(row, r):
    """The share (0-1) of drops at rarity r or better, from a ppm row."""
    return sum(row[r:]) / 1e6


def quantiles(lam, fixed=None, mu=None):
    """mean, median, p90, p99 of min(Exp(lam), fixed + Exp(mu)); fixed None = no forge route;
    mu None = no catalyst wait."""
    if lam <= 0 and fixed is None:
        return None

    def surv(t):
        s = math.exp(-lam * t) if lam > 0 else 1.0
        if fixed is not None and t >= fixed:
            s *= 0.0 if mu is None else math.exp(-mu * (t - fixed))
        return s

    # mean
    if fixed is None:
        mean = 1 / lam
    else:
        a = (1 - math.exp(-lam * fixed)) / lam if lam > 0 else fixed
        tail = 0.0 if mu is None else math.exp(-lam * fixed) / (lam + mu) if lam > 0 else (1 / mu)
        mean = a + tail
    out = [mean]
    for q in (0.5, 0.9, 0.99):
        lo, hi = 0.0, 1.0
        while surv(hi) > 1 - q:
            hi *= 2
            if hi > 1e12:
                break
        for _ in range(80):
            m = (lo + hi) / 2
            if surv(m) > 1 - q:
                lo = m
            else:
                hi = m
        out.append(hi)
    return out


def build(pkg, shares_csv, craft_csv, out, profiles=PROFILES, ut_sources=None, candidate=False):
    """candidate: SB-02 B+C boss loot and SB-03 F1 forge together (candidate.py)."""
    pkg, out = pathlib.Path(pkg), pathlib.Path(out)
    out.mkdir(parents=True, exist_ok=True)
    items = json.load(open(pkg / "items.json"))
    rings = {r["danger"]: r for r in json.load(open(pkg / "loot_tables.json"))["realm_rings"]}
    gear = {d: rings[d]["independent_rolls"]["ordinary_gear_per_1000"] / 1000 for d in range(1, 21)}
    RB, RBB = C.rows(candidate)
    share = {"ordinary": {}, "boss": {}}
    for r in csv.DictReader(open(shares_csv)):
        share[r["kind"]].setdefault(int(r["def_id"]), {})[int(r["danger"])] = float(r["share"])
    craft = {}
    for r in csv.DictReader(open(craft_csv)):
        f, e = float(r["hours_fresh"]), float(r["hours_endgame"])
        craft[(int(r["tier"]), r["step"])] = {"fresh": f, "mid": (f + e) / 2, "endgame": e, "catalysts": int(r["catalysts"])}
    dangers = sorted({d["effective_danger"] for d in json.load(open(pkg / "dungeons.json"))})
    dungeon_at = {d["name"]: d["effective_danger"] for d in json.load(open(pkg / "dungeons.json"))}
    ut_src = {}
    gen_share = {}
    for r in csv.DictReader(open(pkg / "untiered_source_register.csv")):
        try:
            p = float(r["chance"])
        except ValueError:
            continue
        ut_src.setdefault(int(r["def_id"]), []).append((r["source_kind"], r["source_place"], p, r["unit"]))
        try:
            gen_share[int(r["def_id"])] = float(r["general_share_now"])
        except ValueError:
            pass

    if ut_sources:
        # CD-02 candidate home rows for the event-pool-only Untiered pieces (ut_sources.py).
        import ut_sources as U
        # SB-01: the candidate rows replace the item's live dungeon rows (the other sources stay).
        for i, extra in U.extra_sources(ut_sources).items():
            ut_src[i] = [s for s in ut_src.get(i, []) if s[0] != "dungeon table"] + extra

    def catalyst_rate(p):
        """Divine Catalysts an hour at the best danger within reach: realm kills and dungeon
        bosses (CATALYST_PPM x CATALYST_X, or CATALYST_X_F1 under the candidate)."""
        return max(p["kills_h"] * p["realm"] * C.open_catalysts_per_kill(d, gear[d], candidate)
                   + (CLEARS_H * p["dungeon"] * C.boss_catalysts_per_kill(d, candidate) if d in dangers else 0.0)
                   for d in range(1, p["reach"] + 1))

    rows = []
    rng = random.Random(0x5B03)

    def emit(x, rarity, prof, q, lam_parts, forge_h, danger):
        tot = sum(lam_parts.values())
        mix = "; ".join(f"{k} {v / tot:.0%}" for k, v in sorted(lam_parts.items(), key=lambda kv: -kv[1]) if v > 0) if tot > 0 else ""
        rows.append({
            "def_id": x["def_id"], "key": x.get("key") or "", "name": x["name"], "slot": x["slot"], "tier": x["tier_label"],
            "rarity": rarity, "profile": prof,
            "mean_h": f"{q[0]:.1f}" if q else "", "median_h": f"{q[1]:.1f}" if q else "", "p90_h": f"{q[2]:.1f}" if q else "", "p99_h": f"{q[3]:.1f}" if q else "",
            "drop_rate_per_h": f"{tot:.3g}", "drop_sources": mix, "forge_h": "" if forge_h is None else f"{forge_h:.1f}", "best_danger": danger or "",
            "reachable": "yes" if q else "no",
        })

    for x in items:
        if x["acquisition_status"] in ("unused_id", "retired") or x.get("retired") or x["slot"] not in ("weapon", "armor", "ability", "ring"):
            # Retired families' designs: nothing makes them (kernel/tests/retired_never_drop.rs).
            continue
        ut = x.get("untiered") or x["tier_label"] == "UT"
        for prof, p in profiles.items():
            if not ut:
                t = x["tier"]
                so, sb = share["ordinary"].get(x["def_id"], {}), share["boss"].get(x["def_id"], {})
                cat = catalyst_rate(p)
                fixed = None
                steps = []
                b = craft.get((t, "bench"))
                # The forge needs the tier's bars and essence, paid from its ring (PAYER_RING).
                if b and PAYER_RING[min(t, 10)] <= p["reach"]:
                    fixed = b[p["craft"]]
                for r in range(5):
                    best = None
                    for d in range(1, p["reach"] + 1):
                        parts = {
                            "realm kills": p["kills_h"] * p["realm"] * gear[d] * so.get(d, 0) * at_least(RB[d - 1], r),
                            "dungeon bosses": (CLEARS_H * p["dungeon"] * BOSS_PIECES * sb.get(d, 0) * at_least(RBB[d - 1], r)) if d in dangers else 0.0,
                        }
                        lam = sum(parts.values())
                        if best is None or lam > best[0]:
                            best = (lam, parts, d)
                    if r > 0 and fixed is not None:
                        s = craft.get((t, str(r)))
                        if s:
                            fixed += s[p["craft"]]
                            steps.append(C.catalysts(r, candidate, t))
                        else:
                            fixed = None
                    ncat = sum(steps)
                    # k catalysts: an Erlang(k) wait after the fixed input hours.
                    q = C.route_quantiles(best[0], fixed, ncat, cat) if (best[0] > 0 or fixed is not None) else None
                    parts = dict(best[1])
                    emit(x, RARITY[r], prof, q, parts, fixed, best[2])
            else:
                lam_base = {}
                for kind, place, pr, unit in ut_src.get(x["def_id"], []):
                    if "holiday" in place:
                        continue
                    if "one a run" in unit:
                        dn = next((v for k, v in dungeon_at.items() if k in place), 10)
                        if dn <= p["reach"]:
                            lam_base["home dungeon"] = lam_base.get("home dungeon", 0) + pr / V.CONFIG["ut_row_div"] * CLEARS_H * p["dungeon"]
                    elif "Abyss" in place:
                        if "killer" in place:
                            lam_base["Abyss"] = lam_base.get("Abyss", 0) + pr * p["abyss_h"]
                    else:
                        lam_base["event bosses"] = lam_base.get("event bosses", 0) + pr * p["event_h"]
                # The forge raises an Untiered piece like a T10 one (workshop::forge_plan; bars and
                # essence clamp at tier 10): Rare copy, then the Legendary (and Divine) step.
                rare_lam = sum(lam_base.values())
                ok = PAYER_RING[10] <= p["reach"]
                for r in (2, 3, 4):
                    parts = {k: v * UT_SHARE[r] for k, v in lam_base.items()}
                    lam = sum(parts.values())
                    if r == 2 or not ok or rare_lam <= 0:
                        emit(x, RARITY[r], prof, quantiles(lam) if lam > 0 else None, parts, None, None)
                        continue
                    fixed = sum(craft[(10, str(s))][p["craft"]] for s in range(3, r + 1))
                    k = sum(C.catalysts(s, candidate, C.UT_TIER) for s in range(3, r + 1))
                    q = ut_forge_quantiles(rng, lam, rare_lam, fixed, k, catalyst_rate(p))
                    emit(x, RARITY[r], prof, q, parts, fixed, None)

    fields = list(rows[0].keys())
    with open(out / "dr08_specific_item_acquisition.csv", "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=fields)
        w.writeheader()
        w.writerows(rows)

    # Pool candidates for Untiered pieces only the general pool gives.
    pool_only = sorted({int(r["def_id"]) for r in rows if r["tier"] == "UT" and r["profile"] == "endgame" and r["rarity"] == "Rare"
                        and r["drop_sources"] and "home dungeon" not in r["drop_sources"]})
    in_pool = sum(gen_share.values())
    only_share = sum(gen_share.get(i, 0) for i in pool_only)
    cands = []
    p = profiles["endgame"]
    for i in pool_only:
        base = [r for r in rows if r["def_id"] == i and r["profile"] == "endgame"]
        rare = next(r for r in base if r["rarity"] == "Rare")
        lam = float(rare["drop_rate_per_h"])
        name = rare["name"]
        # (b) the general pool holds only the pool-only pieces: each share grows by in_pool/only_share.
        k = in_pool / only_share if only_share else 1
        # (c) a rotation of 10 pool-only pieces at a time, each event: the same long-run rate as (b)
        # but 49/10x while a piece is featured.
        rot = len(pool_only) / 10
        for r in (2, 3, 4):
            l0 = lam * UT_SHARE[r]
            cands.append({
                "def_id": i, "name": name, "rarity": RARITY[r],
                "now_median_h": f"{quantiles(l0)[1]:.0f}",
                "smaller_pool_median_h": f"{quantiles(l0 * k)[1]:.0f}",
                "rotation_featured_median_h": f"{quantiles(l0 * k * rot)[1]:.0f}",
                # (d) the pool chance multiplier that puts the endgame median at 1,000 h.
                "x_for_1000h_median": f"{quantiles(l0)[1] / 1000:.0f}",
            })
    if cands:
        with open(out / "dr08_untiered_pool_candidates.csv", "w", newline="") as f:
            w = csv.DictWriter(f, fieldnames=list(cands[0].keys()))
            w.writeheader()
            w.writerows(cands)
    summary = {"rows": len(rows), "pool_only": len(pool_only), "pool_factor_smaller": round(in_pool / only_share, 2) if only_share else None,
               "profiles": profiles, "clears_h": CLEARS_H, "boss_pieces": BOSS_PIECES, "ut_share": UT_SHARE}
    json.dump(summary, open(out / "dr08_summary.json", "w"), indent=1)
    return rows, cands, summary


def ut_forge_quantiles(rng, lam, rare_lam, fixed, k, mu, n=4000):
    """First of: the rarity's own drop (Exp lam), or a Rare copy (Exp rare_lam) taken through the
    forge (fixed hours plus k catalyst waits). Monte Carlo, n players."""
    xs = []
    for _ in range(n):
        drop = rng.expovariate(lam) if lam > 0 else float("inf")
        forge = rng.expovariate(rare_lam) + fixed + sum(rng.expovariate(mu) for _ in range(k))
        xs.append(min(drop, forge))
    xs.sort()
    return [sum(xs) / n, xs[n // 2], xs[int(n * .9)], xs[int(n * .99)]]


def test():
    m, med, p90, p99 = quantiles(0.01)
    assert abs(m - 100) < 1e-6 and abs(med - 100 * math.log(2)) < 0.01 and abs(p99 - 100 * math.log(100)) < 0.05
    # Forge only, no catalyst: every quantile is the fixed time.
    q = quantiles(0.0, 10.0)
    assert abs(q[0] - 10) < 1e-6 and abs(q[1] - 10) < 1e-3
    # Forge cuts the tail: p99 never above the fixed time.
    q = quantiles(0.001, 50.0)
    assert q[3] <= 50.0 + 1e-3 and q[0] < 50
    # Catalyst wait adds an exponential tail after the fixed time.
    q = quantiles(1e-9, 10.0, 0.1)
    assert abs(q[0] - 20) < 0.01 and abs(q[1] - (10 + 10 * math.log(2))) < 0.01
    assert at_least([600_000, 260_000, 105_000, 34_300, 700], 3) == 0.035
    print("acquisition: self-test passed")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--package")
    ap.add_argument("--shares")
    ap.add_argument("--craft")
    ap.add_argument("--out", default=str(V.LOTL / "target" / "acquisition"))
    ap.add_argument("--ut-sources", help="SB-01 candidate home rows (ut_sources.py sb01_ut_categories.csv); they replace the live dungeon rows")
    ap.add_argument("--candidate", action="store_true", help="SB-02 B+C boss loot and SB-03 F1 forge (candidate.py)")
    ap.add_argument("--test", action="store_true")
    a = ap.parse_args()
    if a.test:
        return test()
    rows, cands, s = build(a.package, a.shares, a.craft, a.out, ut_sources=a.ut_sources, candidate=a.candidate)
    print(json.dumps({k: v for k, v in s.items() if k not in ("profiles",)}, indent=1))


if __name__ == "__main__":
    main()
