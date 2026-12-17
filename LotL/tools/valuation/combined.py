#!/usr/bin/env python3
"""SB-04 (Austin 2026-12-16 22:19 UTC §2-4): the three Stream B candidates together, the
Untiered time categories (SB-01, `--ut-homes`), B+C boss loot (SB-02, `--boss-redistribution`)
and the F1 forge (SB-03, `--forge-f1`), against today's live rules. An analysis only: every
flag stays off and nothing here changes the game.

Sections, each its own CSV:

  sb02_activity_mix.csv   generic Legendary / Divine per active hour by stage, party, class
                          composition and dungeon/open-world split (100/0 .. 0/100), live and
                          B+C, the dungeon-to-open ratio, and where a player who follows the
                          better hour would move (the attractiveness shift).
  sb03_catalysts.csv      Divine Catalyst supply per hour (live X=10 vs F1 X=3) by stage and
                          split; demand of a full kit; what an intermediate player pays in hours
                          when buying catalysts on the Market from endgame farmers.
  sb03_forge_tiers.csv    named Legendary / Divine median, p90 by tier and stage (acquisition.py
                          output, live vs candidate), with the tier gap.
  sb04_supply.csv         per 1,000 active hours of a population: generic Legendary / Divine
                          minted by drops and by the forge, catalysts, Untiered pieces by
                          category, the rarity split, and what deaths destroy (assumed rates).
  sb04_group_vs_solo.csv  per-player Legendary per hour by party at the endgame and intermediate
                          dungeon.
  sb04_findings.md        the short reading of all of it.

Inputs: the audit package (loot_tables.json, the ring gear chances), the forge hours
(craft.csv), the measured clears (DR-12 route controller, dr12_route.csv, when given; otherwise
ut_sources.CLEARS), acquisition.py output live and candidate, ut_sources.py output.
Assumptions are named in ASSUME and printed in the findings.

    python3 tools/valuation/combined.py --package <pkg> --craft craft.csv --acq-live <dir> \
        --acq-cand <dir> --ut <ut_sources out dir> [--dr12 dr12_route.csv] --out <dir>
    python3 tools/valuation/combined.py --test
"""
import argparse
import collections
import csv
import json
import pathlib
import statistics as st
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import candidate as C  # noqa: E402
import ut_sources as U  # noqa: E402
import valuation as V  # noqa: E402

ASSUME = {
    # Kills an hour in the open world (acquisition.PROFILES) and the danger played.
    "kills_h": {"intermediate": 1500, "endgame": 2600},
    "danger": {"intermediate": 14, "endgame": 20},
    # The dungeon played at that danger (measured clears in ut_sources.CLEARS / dr12_route.csv).
    "dungeon": {"intermediate": "deadmans-crossing", "endgame": "convergence"},
    "boss_pieces": 1.5,  # 1 + a 50% second piece
    "trash_per_clear": 12,  # DR-12 route runs: 12 ordinary kills a clear; their loot is not redistributed
    "between_clears_s": 300,  # DR-12 human-like gap between runs
    # Population of active hours (an assumption until telemetry): fresh (danger 1-9, untouched by
    # B+C), intermediate, endgame; and each stage's dungeon share of time today.
    "population": {"fresh": 0.40, "intermediate": 0.35, "endgame": 0.25},
    "dungeon_share_now": {"intermediate": 0.40, "endgame": 0.50},
    "softcore_share": 0.5, "softcore_rare_pct": 25,  # tune::MODE_BASE softcore rare loot 25%
    # Deaths that destroy worn gear: permadeath only (softcore keeps the four worn pieces).
    "permadeath_deaths_per_100h": [1.0, 2.0, 4.0],
    "worn_legendary_plus": {"intermediate": 1.0, "endgame": 3.0},  # of 4 worn pieces
    # The share of a stage's catalysts its players spend themselves (the rest go to the Market).
    "event_bosses_h": 0.5,
}
MIXES = [1.0, 0.75, 0.5, 0.25, 0.0]  # dungeon share of the played hour


def clears_by_comp(dr12):
    """(dungeon, party) -> clears an hour, route controller human-like."""
    g = collections.defaultdict(list)
    for r in csv.DictReader(open(dr12)):
        if r["controller"] == "route + human-like":
            g[(r["dungeon"], r["party"])].append(r)
    out = {}
    for k, v in g.items():
        ok = sum(int(x["cleared"]) for x in v) / len(v)
        secs = st.mean(float(x["secs"]) for x in v)
        out[k] = round(ok * 3600 / (secs + ASSUME["between_clears_s"]), 2)
    return out


def parties(stage, comps):
    """[(party label, clears an hour)] for the stage's dungeon."""
    d = ASSUME["dungeon"][stage]
    got = sorted((p, c) for (dn, p), c in comps.items() if dn == d)
    if got:
        return got
    solo, four, eight = U.CLEARS.get(d, (None, U.DEFAULT_CLEARS, U.DEFAULT_CLEARS))
    return [("solo", solo or 0.0), ("organised four", four), ("eight", eight)]


def rates(stage, clears, gear, bc):
    """Legendary-or-better and Divine per hour in the open world and per hour in the dungeon."""
    d = ASSUME["danger"][stage]
    o, b = C.rows(bc)
    live_o, _ = C.rows(False)
    kph = ASSUME["kills_h"][stage]
    open_l = kph * gear[d] * (o[d - 1][3] + o[d - 1][4]) / 1e6
    open_d = kph * gear[d] * o[d - 1][4] / 1e6
    # Dungeon: the boss's pieces (redistributed under B+C) plus the trash's ordinary loot (never).
    trash = clears * ASSUME["trash_per_clear"] * gear[d]
    dun_l = clears * ASSUME["boss_pieces"] * (b[d - 1][3] + b[d - 1][4]) / 1e6 + trash * (live_o[d - 1][3] + live_o[d - 1][4]) / 1e6
    dun_d = clears * ASSUME["boss_pieces"] * b[d - 1][4] / 1e6 + trash * live_o[d - 1][4] / 1e6
    return open_l, open_d, dun_l, dun_d


def catalysts_h(stage, clears, gear, f1, mix):
    d = ASSUME["danger"][stage]
    kph = ASSUME["kills_h"][stage]
    open_c = kph * C.open_catalysts_per_kill(d, gear[d], f1)
    dun_c = clears * (C.boss_catalysts_per_kill(d, f1) + ASSUME["trash_per_clear"] * C.open_catalysts_per_kill(d, gear[d], f1))
    return (1 - mix) * open_c + mix * dun_c


def activity(gear, comps):
    out = []
    for stage in ("intermediate", "endgame"):
        for party, cl in parties(stage, comps):
            live = rates(stage, cl, gear, False)
            bc = rates(stage, cl, gear, True)
            for m in MIXES:
                ll = (1 - m) * live[0] + m * live[2]
                bl = (1 - m) * bc[0] + m * bc[2]
                ld = (1 - m) * live[1] + m * live[3]
                bd = (1 - m) * bc[1] + m * bc[3]
                out.append({
                    "stage": stage, "danger": ASSUME["danger"][stage], "dungeon": U.NAMES.get(ASSUME["dungeon"][stage], ASSUME["dungeon"][stage]),
                    "party": party, "clears_h": cl, "dungeon_share": f"{m:.0%}",
                    "legendary_plus_h_live": round(ll, 4), "legendary_plus_h_bc": round(bl, 4), "legendary_after_over_before": round(bl / ll, 2) if ll else "",
                    "divine_h_live": round(ld, 5), "divine_h_bc": round(bd, 5), "divine_after_over_before": round(bd / ld, 2) if ld else "",
                    "dungeon_over_open_live": round(live[2] / live[0], 2) if live[0] else "",
                    "dungeon_over_open_bc": round(bc[2] / bc[0], 2) if bc[0] else "",
                    # A player who follows the better hour moves all the way to it.
                    "better_hour_under_bc": "dungeon" if bc[2] > bc[0] else "open world",
                })
    return out


KIT_TIERS = {"T6-T7": 6, "T8": 8, "T9-T10": 10, "Untiered": 11}
# The tier a stage mostly forges (supply): intermediate players T6-T7, endgame T9-T10.
FORGE_TIER = {"intermediate": 6, "endgame": 10}


def catalyst_table(gear, comps, craft, hour_gold):
    out = []
    for f1 in (False, True):
        # The Market price of a catalyst is set by its cheapest maker: the stage whose hour is
        # worth least per catalyst.
        price = min(hour_gold(ASSUME["danger"][st_]) / max(catalysts_h(st_, dict(parties(st_, comps)).get("mixed four") or U.clears(ASSUME["dungeon"][st_]), gear, f1, m) for m in MIXES)
                    for st_ in ("intermediate", "endgame"))
        for stage in ("intermediate", "endgame"):
            cl = dict(parties(stage, comps)).get("mixed four") or U.clears(ASSUME["dungeon"][stage])
            for m in MIXES:
                c = catalysts_h(stage, cl, gear, f1, m)
                buy_h = price / hour_gold(ASSUME["danger"][stage])  # active hours of own income for one catalyst
                row = {"rule": "F1 + D1-D4 (X=3, x2 at D10-15, by tier)" if f1 else "live (X=10, Divine 1)", "stage": stage, "dungeon_share": f"{m:.0%}",
                       "catalysts_h": round(c, 4), "hours_per_catalyst": round(1 / c, 1) if c else "",
                       "market_price_gold": V.round_sig(price), "own_income_hours_to_buy_one": round(buy_h, 1),
                       "cheaper_to_buy": "yes" if c and buy_h < 1 / c else "no"}
                for name, t in KIT_TIERS.items():
                    need = C.catalysts(3, f1, t) + C.catalysts(4, f1, t)
                    row[f"rare_to_divine_catalysts_{name}"] = need
                    row[f"four_divine_pieces_catalyst_hours_{name}"] = round(4 * need / c) if c else ""
                out.append(row)
    return out


def forge_tiers(acq_live, acq_cand):
    def load(p):
        return list(csv.DictReader(open(pathlib.Path(p) / "dr08_specific_item_acquisition.csv")))
    live, cand = load(acq_live), load(acq_cand)
    out = []
    for tier in ("T6", "T7", "T8", "T9", "T10", "UT"):
        for prof in ("intermediate", "endgame"):
            for rar in ("Legendary", "Divine"):
                def med(rows, col):
                    xs = [float(r[col]) for r in rows if r["tier"] == tier and r["profile"] == prof and r["rarity"] == rar and r[col]]
                    return round(st.median(xs)) if xs else ""
                if med(live, "median_h") == "":
                    continue
                out.append({"tier": tier, "stage": prof, "rarity": rar,
                            "median_h_live": med(live, "median_h"), "p90_h_live": med(live, "p90_h"),
                            "median_h_candidate": med(cand, "median_h"), "p90_h_candidate": med(cand, "p90_h"), "p99_h_candidate": med(cand, "p99_h")})
    return out


# Population compositions (Austin's D2: recalculate across compositions and activity splits).
# share of active hours by stage; each stage's dungeon share; who runs the dungeon time
# ("four" = an organised four's clears, "solo" = a solo player's measured clears).
POPULATIONS = {
    "default (40/35/25, groups 40-50% in dungeons)": ({"intermediate": 0.35, "endgame": 0.25}, {"intermediate": 0.40, "endgame": 0.50}, "four"),
    "low population, mostly solo (10% in dungeons)": ({"intermediate": 0.35, "endgame": 0.25}, {"intermediate": 0.10, "endgame": 0.10}, "solo"),
    "endgame-heavy (20/30/50)": ({"intermediate": 0.30, "endgame": 0.50}, {"intermediate": 0.40, "endgame": 0.50}, "four"),
    "group-heavy (75% in dungeons)": ({"intermediate": 0.35, "endgame": 0.25}, {"intermediate": 0.75, "endgame": 0.75}, "four"),
}


def supply(gear, comps, ut_rows):
    """Per 1,000 active hours of the population, for each population composition."""
    soft = ASSUME["softcore_share"]
    mode = (1 - soft) + soft * ASSUME["softcore_rare_pct"] / 100
    res = []
    for pname, (pop, share, who) in POPULATIONS.items():
        for rule, bc, f1 in (("live", False, False), ("candidate", True, True)):
            tot = collections.Counter()
            for stage in ("intermediate", "endgame"):
                hrs = 1000 * pop[stage]
                ps = dict(parties(stage, comps))
                if who == "solo":
                    cl = ps.get("solo knight") or ps.get("solo") or 0.0
                else:
                    cl = ps.get("mixed four") or U.clears(ASSUME["dungeon"][stage])
                m = share[stage] if cl else 0.0
                r = rates(stage, cl, gear, bc)
                tot["drop_legendary_plus"] += hrs * mode * ((1 - m) * r[0] + m * r[2])
                tot["drop_divine"] += hrs * mode * ((1 - m) * r[1] + m * r[3])
                cats = hrs * mode * catalysts_h(stage, cl, gear, f1, m)
                tot["catalysts"] += cats
                # Forged if every catalyst is spent at the stage's usual tier: the two ends,
                # all on Legendary steps or all on Rare-to-Divine. Live: Legendary needs none.
                t = FORGE_TIER[stage]
                need_l, need_d = C.catalysts(3, f1, t), C.catalysts(3, f1, t) + C.catalysts(4, f1, t)
                tot["forged_legendary_max"] += cats / need_l if need_l else float("inf")
                tot["forged_divine_max"] += cats / need_d
            tot["drop_divine_share_of_legendary_plus"] = tot["drop_divine"] / tot["drop_legendary_plus"]
            for k, v in tot.items():
                res.append({"population": pname, "rule": rule, "measure": k, "per_1000_active_h": "unlimited (no catalyst)" if v == float("inf") else round(v, 3)})
    # Untiered pieces by category (Rare copies, organised four at the home; a per-player figure).
    cats = collections.Counter()
    for r in ut_rows:
        cats[r["category"]] += 1000 / float(r["Rare_mean_h"])
    for c, v in sorted(cats.items()):
        res.append({"population": "", "rule": "candidate (SB-01)", "measure": f"ut_{c.lower()}_rare_copies_per_1000h_if_one_player_farmed_every_home", "per_1000_active_h": round(v, 2)})
    # Destruction: permadeath deaths take the worn pieces.
    pop = ASSUME["population"]
    for rate in ASSUME["permadeath_deaths_per_100h"]:
        lost = sum(1000 * pop[s] * (1 - soft) * rate / 100 * ASSUME["worn_legendary_plus"][s] for s in ("intermediate", "endgame"))
        res.append({"population": "default", "rule": "both", "measure": f"legendary_plus_destroyed_at_{rate}_permadeath_deaths_per_100h", "per_1000_active_h": round(lost, 2)})
    return res


def ut_forge_by_category(ut_rows, gear, comps):
    """Austin's D1: should Accessible and Uncommon Untiered pieces take fewer catalysts? For each
    category, the Rare mean and the extra hours the forge's catalysts add at endgame (50/50
    split, organised four) for 3/10 and for a lighter 2/6, against the drops' own ratios
    (Legendary 2.5x, Divine 25x a Rare)."""
    cl = dict(parties("endgame", comps)).get("mixed four") or U.clears("convergence")
    rate = catalysts_h("endgame", cl, gear, True, 0.5)
    out = []
    by = collections.defaultdict(list)
    for r in ut_rows:
        by[r["category"]].append(float(r["Rare_mean_h"]))
    for cat, xs in by.items():
        rare = st.mean(xs)
        row = {"category": cat, "pieces": len(xs), "rare_mean_h": round(rare)}
        for label, (l, d) in (("3_10", (3, 10)), ("2_6", (2, 6))):
            row[f"legendary_mean_h_{label}"] = round(rare + l / rate)
            row[f"divine_mean_h_{label}"] = round(rare + (l + d) / rate)
            row[f"divine_over_rare_{label}"] = round((rare + (l + d) / rate) / rare, 1)
        out.append(row)
    order = ["Accessible", "Uncommon", "Rare", "Exceptional", "Mega-rare", "Mythical"]
    return sorted(out, key=lambda r: order.index(r["category"]))


def group_vs_solo(gear, comps):
    out = []
    for stage in ("intermediate", "endgame"):
        for party, cl in parties(stage, comps):
            for bc in (False, True):
                r = rates(stage, cl, gear, bc)
                out.append({"stage": stage, "party": party, "rule": "B+C" if bc else "live", "clears_h": cl,
                            "dungeon_legendary_plus_h": round(r[2], 4), "open_legendary_plus_h": round(r[0], 4),
                            "dungeon_over_open": round(r[2] / r[0], 2)})
    return out


def write(path, rows):
    with open(path, "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0].keys()))
        w.writeheader()
        w.writerows(rows)


def build(pkg, craft_csv, acq_live, acq_cand, ut_dir, out, dr12=None):
    out = pathlib.Path(out)
    out.mkdir(parents=True, exist_ok=True)
    U.load()
    rings = {r["danger"]: r for r in json.load(open(pathlib.Path(pkg) / "loot_tables.json"))["realm_rings"]}
    gear = {d: rings[d]["independent_rolls"]["ordinary_gear_per_1000"] / 1000 for d in range(1, 21)}
    comps = clears_by_comp(dr12) if dr12 and pathlib.Path(dr12).exists() else {}
    craft = list(csv.DictReader(open(craft_csv)))
    ut_rows = list(csv.DictReader(open(pathlib.Path(ut_dir) / "sb01_ut_categories.csv")))
    hour_gold = lambda d: V.hour_value(d)  # noqa: E731
    act = activity(gear, comps)
    cat = catalyst_table(gear, comps, craft, hour_gold)
    tiers = forge_tiers(acq_live, acq_cand)
    sup = supply(gear, comps, ut_rows)
    gvs = group_vs_solo(gear, comps)
    utc = ut_forge_by_category(ut_rows, gear, comps)
    for name, rows in (("sb02_activity_mix.csv", act), ("sb03_catalysts.csv", cat), ("sb03_forge_tiers.csv", tiers),
                       ("sb04_supply.csv", sup), ("sb04_group_vs_solo.csv", gvs), ("sb03_ut_forge_by_category.csv", utc)):
        write(out / name, rows)
    json.dump({"assumptions": ASSUME, "clears_by_comp": {f"{k[0]}|{k[1]}": v for k, v in comps.items()},
               "bc_boss_pct": C.BC_BOSS_PCT, "bc_open_pct": C.BC_OPEN_PCT, "catalyst_x": C.CATALYST_X, "catalyst_x_f1": C.CATALYST_X_F1},
              open(out / "sb04_inputs.json", "w"), indent=1)
    return act, cat, tiers, sup, gvs, utc


def test():
    U.load()
    gear = {d: 0.11 for d in range(1, 21)}
    # Below danger 10 B+C changes nothing; at 10+ the open world pays 48%.
    o1 = rates("endgame", 6.3, gear, False)
    o2 = rates("endgame", 6.3, gear, True)
    assert abs(o2[0] / o1[0] - C.BC_OPEN_PCT / 100) < 0.01, (o1, o2)
    assert o2[2] > o1[2] * 3
    # F1 catalysts are 3/10 of live at danger 20 (D3 doubles 10-15 only).
    a = catalysts_h("endgame", 6.3, gear, False, 0.5)
    b = catalysts_h("endgame", 6.3, gear, True, 0.5)
    assert abs(b / a - C.CATALYST_X_F1 / C.CATALYST_X) < 1e-9
    a = catalysts_h("intermediate", 10.1, gear, False, 0.5)
    b = catalysts_h("intermediate", 10.1, gear, True, 0.5)
    assert abs(b / a - 2 * C.CATALYST_X_F1 / C.CATALYST_X) < 1e-9
    print("combined: self-test passed")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--package")
    ap.add_argument("--craft")
    ap.add_argument("--acq-live")
    ap.add_argument("--acq-cand")
    ap.add_argument("--ut")
    ap.add_argument("--dr12")
    ap.add_argument("--out", default=str(V.LOTL / "target" / "combined"))
    ap.add_argument("--test", action="store_true")
    a = ap.parse_args()
    if a.test:
        return test()
    build(a.package, a.craft, a.acq_live, a.acq_cand, a.ut, a.out, a.dr12)


if __name__ == "__main__":
    main()
