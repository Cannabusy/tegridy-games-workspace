#!/usr/bin/env python3
"""DR-03: candidate item valuation registry (Austin's decision response 2026-12-16, decision 2).

A CANDIDATE only: nothing here is read by the game or the server, and no live price changes.
Every registered item gets an estimated value; equipment gets one per obtainable rarity. The
value is the replacement cost of the item through its cheapest route, priced at the
gold-equivalent value of an active hour where that route is played:

    value = min over routes ( hours of that route x HOUR_VALUE[danger played] )

Routes:
- Tiered equipment: the specific design dropping at the given rarity at the best danger
  (kills an hour x gear chance x the design's share among drops x the rarity B share), or the
  workbench (a Common of the design) plus the forge steps to that rarity (bars + essence hours,
  plus a Divine Catalyst valued by its own drop route).
- Untiered: its register chance at a realistic cadence (home rows under --ut-rare, clears an hour
  with time between clears; REV-019's measured hours count clear time only and are noted); the
  share of drops at least that rarity (100% / 40% / 4%) divides the rate.
- Ores, ingots, essence, herbs, the catalyst, eggs: hours to gather or find one.
- Everything else (keys, potions, elixirs, food, tools, plans, tokens): the live guide, marked
  "kept".

Each value is put in Austin's provisional appraisal band. The band describes the value; it does
not set it. The knobs are in CONFIG; the inputs are the game's own tables at this commit.

    python3 tools/valuation/valuation.py --package <audit package dir> --shares <shares.csv> --craft <craft.csv> --out <dir>
    python3 tools/valuation/valuation.py --test
"""
import argparse
import csv
import json
import math
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
LOTL = HERE.parent.parent

CONFIG = {
    # Kills an hour of the player who supplies the Market (the cheapest supplier sets the price).
    "supplier_kills_h": 2600,
    # Gold-equivalent value of an active hour by the danger it is played at: P121 §17 mid-band
    # targets (beginner 50-150K, midgame 400K-1M, late 1-2.5M; endgame between late and
    # pinnacle bossing 1.5-6M). An assumption for Austin to set.
    "hour_value": [(4, 100_000), (8, 300_000), (12, 700_000), (16, 1_750_000), (20, 2_500_000)],
    # Untiered pieces: the share of drops at least this rarity (`Q_UNTIERED`: Rare 60%,
    # Legendary 36%, Divine 4%; a rarer copy serves as well, so a Rare costs one drop of any).
    "ut_rarity_share": {2: 1.0, 3: 0.40, 4: 0.04},
    # Dungeon clears an hour where no measured clear exists (ECON-010 measured 8.5-10.9).
    "clears_h": 9.0,  # also used for the REV-019 items, whose measured hours count clear time only
    # World event boss kills an active hour for a player who follows events (assumption).
    "event_boss_kills_h": 0.5,
    "ut_row_div": 25,  # --ut-rare (live since REV-021)
}

BANDS = [
    ("Abundant ordinary", 1_000, 100_000),
    ("Useful progression", 100_000, 1_000_000),
    ("Desirable endgame", 1_000_000, 10_000_000),
    ("Scarce specialist", 10_000_000, 40_000_000),
    ("Exceptional", 40_000_000, 150_000_000),
    ("Rare best-in-slot", 150_000_000, 500_000_000),
    ("Mega-rare", 500_000_000, 1_500_000_000),
    ("Mythical jackpot", 1_500_000_000, 20_000_000_000),
    ("Beyond mythical (review)", 20_000_000_000, float("inf")),
]
RARITY = ["Common", "Uncommon", "Rare", "Legendary", "Divine"]


def band(v):
    if v < BANDS[0][1]:
        return "Below abundant"
    return next(n for n, lo, hi in BANDS if lo <= v < hi)


def hour_value(d, c=CONFIG):
    return next(v for top, v in c["hour_value"] if d <= top)


def nums(s):
    return [int(x.replace("_", "")) for x in re.findall(r"-?[\d_]+", s)]


def rarity_b():
    src = (LOTL / "crates/shared/src/progression.rs").read_text()
    body = re.search(r"pub const RARITY_B: RarityTable = RarityTable \{(.*?)\n\};", src, re.S).group(1)
    rows = [nums(r) for r in re.findall(r"\[([\d_,\s]+)\]", body)]
    assert len(rows) == 20
    return rows


def round_sig(v):
    if v <= 0:
        return 0
    p = 10 ** max(0, int(math.log10(v)) - 1)
    return int(round(v / p) * p)


def build(pkg, shares_csv, craft_csv, out, c=CONFIG):
    pkg, out = pathlib.Path(pkg), pathlib.Path(out)
    out.mkdir(parents=True, exist_ok=True)
    items = json.load(open(pkg / "items.json"))
    rings = {r["danger"]: r for r in json.load(open(pkg / "loot_tables.json"))["realm_rings"]}
    gear = {d: rings[d]["independent_rolls"]["ordinary_gear_per_1000"] / 1000 for d in range(1, 21)}
    ess_pct = {d: rings[d]["independent_rolls"]["essence_pct"] / 100 for d in range(1, 21)}
    herb_pct = {d: rings[d]["independent_rolls"]["herb_pct"] / 100 for d in range(1, 21)}
    RB = rarity_b()
    pet_src = (LOTL / "crates/shared/src/pet.rs").read_text()
    DQ = [nums(r) for r in re.findall(r"\[([\d_,\s]+)\]", re.search(r"pub const D_QUALITY[^=]*=\s*\[(.*?)\];", pet_src, re.S).group(1))]
    kph = c["supplier_kills_h"]
    share = {}
    for r in csv.DictReader(open(shares_csv)):
        if r["kind"] == "ordinary":
            share.setdefault(int(r["def_id"]), {})[int(r["danger"])] = float(r["share"])
    craft = {}
    for r in csv.DictReader(open(craft_csv)):
        craft[(int(r["tier"]), r["step"])] = r

    def best(rate_fn):
        """The cheapest (danger, hours, gold) over dangers 1-20 for a per-hour rate."""
        opts = [(d, 1 / rate_fn(d), hour_value(d, c) / rate_fn(d)) for d in range(1, 21) if rate_fn(d) > 0]
        return min(opts, key=lambda o: o[2]) if opts else None

    # The Divine Catalyst: 10x rarity B's Divine gear chance a kill.
    cat = best(lambda d: kph * gear[d] * RB[d - 1][4] * 10 / 1e6)
    essence = best(lambda d: kph * ess_pct[d])
    herb = best(lambda d: kph * herb_pct[d])
    payer = [5, 5, 5, 5, 5, 6, 9, 12, 15, 18, 20]  # progression::PAYER_RING
    rows = []

    def add(x, rarity, value, method, hours, danger, note=""):
        v = round_sig(value)
        rows.append({
            "def_id": x["def_id"], "key": x.get("key") or "", "name": x["name"], "slot": x["slot"], "tier": x["tier_label"],
            "rarity": rarity, "live_guide": live_guide(x, rarity), "candidate_value": v, "band": band(v),
            "method": method, "hours": "" if hours is None else f"{hours:.2f}", "danger": danger or "", "note": note,
        })

    def live_guide(x, rarity):
        pct = [100, 200, 500, 2000, 10000]
        if rarity in RARITY:
            return min(x["reference_price"] * pct[RARITY.index(rarity)] // 100, 2_000_000_000)
        return x["reference_price"]

    # Untiered measured hours (REV-019 drop route, fresh), by item name.
    ut_doc = (LOTL / "docs/ut-rare-rev019-2026-12-16.md").read_text()
    ut_hours = {}
    for m in re.finditer(r"^\| ([^|]+?) \| [^|]+? \(D(\d+)\) \| (\d+) h \|", ut_doc, re.M):
        for name in m.group(1).split(" / "):
            ut_hours[name.strip()] = (float(m.group(3)), int(m.group(2)))
    ut_src = {}
    for r in csv.DictReader(open(pkg / "untiered_source_register.csv")):
        try:
            p = float(r["chance"])
        except ValueError:
            continue
        ut_src.setdefault(int(r["def_id"]), []).append((r["source_kind"], r["source_place"], p, r["unit"]))
    dungeons = {d["name"]: d["effective_danger"] for d in json.load(open(pkg / "dungeons.json"))}
    if c.get("ut_sources"):
        # CD-02 candidate home rows for the event-pool-only Untiered pieces (ut_sources.py).
        import ut_sources
        for i, extra in ut_sources.extra_sources(c["ut_sources"]).items():
            ut_src.setdefault(i, []).extend(extra)

    metals = ["copper", "iron", "silver", "gold", "cobalt", "crimsonite", "riftstone"]
    src = (LOTL / "crates/shared/src/progression.rs").read_text()
    ore_h = nums(re.search(r"pub const CANDIDATE_ORE_H[^=]*=\s*\[([^\]]+)\]", src).group(1))
    ore_danger = [2, 6, 8, 10, 14, 17, 20]  # where each metal is the best vein (resources.json best_metal_by_ring)
    try:
        best_by_ring = json.load(open(pkg / "resources.json"))["best_metal_by_ring"]
        for i in range(7):
            ds = [int(r["ring"]) for r in best_by_ring if int(r.get("metal", -1)) == i]
            if ds:
                ore_danger[i] = min(20, max(1, (min(ds) + max(ds)) // 2))
    except (KeyError, TypeError, ValueError):
        pass
    ore_val = [hour_value(ore_danger[i], c) / ore_h[i] for i in range(7)]
    coal_val = hour_value(14, c) / ore_h[7]

    for x in items:
        if x["acquisition_status"] == "unused_id":
            continue
        slot, tl = x["slot"], x["tier_label"]
        if x["acquisition_status"] == "retired" or x.get("retired"):
            # A retired family's design: old pieces load, nothing makes it (item::retired_defs).
            for r in (range(5) if slot in ("weapon", "armor", "ability", "ring") else [None]):
                add(x, RARITY[r] if r is not None else "", x["reference_price"], "kept (retired: nothing makes it)", None, None)
            continue
        key = (x.get("key") or "")
        if slot in ("weapon", "armor", "ability", "ring") and not x.get("untiered") and tl != "UT":
            t = x["tier"]
            s = share.get(x["def_id"], {})
            bench = craft.get((t, "bench"))
            bench_h = float(bench["hours_endgame"]) if bench else None
            bench_gold = bench_h * hour_value(payer[min(t, 10)], c) if bench else float("inf")
            best_prev = None
            for r in range(5):
                drop = best(lambda d: kph * gear[d] * s.get(d, 0) * RB[d - 1][r] / 1e6) if s else None
                drop_gold = drop[2] if drop else float("inf")
                if r == 0:
                    made = bench_gold
                else:
                    step = craft.get((t, str(r)))
                    made = best_prev + float(step["hours_endgame"]) * hour_value(payer[min(t, 10)], c) + int(step["catalysts"]) * cat[2] if step else float("inf")
                value = min(drop_gold, made)
                best_prev = value
                if value == float("inf"):
                    add(x, RARITY[r], x["reference_price"], "kept (no drop or recipe found)", None, None)
                    continue
                if made < drop_gold:
                    how = "workbench" if r == 0 else "forge up from the rarity below"
                    add(x, RARITY[r], value, how, bench_h if r == 0 else None, payer[min(t, 10)], f"drop route {drop[1]:.0f} h at D{drop[0]}" if drop else "no ordinary drop")
                else:
                    add(x, RARITY[r], value, "drop", drop[1], drop[0])
                if r == 4 and t <= 5:
                    rows[-1]["note"] = (rows[-1]["note"] + "; " if rows[-1]["note"] else "") + "catalyst-bound: a low-tier Divine costs a Divine Catalyst whatever its use (utility review)"
        elif slot in ("weapon", "armor", "ability", "ring"):
            m = ut_hours.get(x["name"])
            if True:
                srcs = ut_src.get(x["def_id"], [])
                rates = []
                for kind, place, p, unit in srcs:
                    if "one a run" in unit:
                        dn = next((v for k, v in dungeons.items() if k in place), 10)
                        rates.append((p / c["ut_row_div"] * c["clears_h"], dn, "Untiered home row (register chance)"))
                    elif "holiday" not in place:
                        rates.append((p * c["event_boss_kills_h"], 15, "Untiered general pool (event bosses)"))
                if not rates:
                    for r in range(2, 5):
                        add(x, RARITY[r], x["reference_price"], "kept (no source in the register)", None, None)
                    continue
                rate = sum(q for q, _, _ in rates)
                d = max(rates)[1]
                hours, how = 1 / rate, max(rates)[2]
            note = f"REV-019 measured {m[0]:.0f} h on clear time alone (no time between clears)" if m else ""
            for r in range(2, 5):
                h = hours / c["ut_rarity_share"][r]
                add(x, RARITY[r], h * hour_value(d, c), how, h, d, note)
        elif slot == "resource" and "ore" in key:
            i = next(k for k, mtl in enumerate(metals) if mtl in key)
            add(x, "", ore_val[i], "gathered (candidate ore rate)", 1 / ore_h[i], ore_danger[i])
        elif slot == "resource" and "coal" in key:
            add(x, "", coal_val, "gathered (candidate coal rate)", 1 / ore_h[7], 14)
        elif slot == "resource" and "ingot" in key:
            i = next((k for k, mtl in enumerate(metals) if mtl in key), 6 if "riftsteel" in key else 0)
            v = 2 * ore_val[i] + (coal_val if i >= 4 else 0)
            add(x, "", v, "2 ore a bar (+1 coal from cobalt)", None, ore_danger[i])
        elif slot == "resource" and "catalyst" in key:
            add(x, "", cat[2], "drop (10x rarity B Divine gear chance)", cat[1], cat[0])
        elif slot == "material" and "essence" in key:
            add(x, "", essence[2], "drop (essence chance by ring)", essence[1], essence[0], "unit value; resolves D2 (one price for the item row and the stack)")
        elif slot == "material" and ("weed" in key or "herb" in key):
            add(x, "", herb[2], "drop (herb chance by ring)", herb[1], herb[0], "unit value; resolves D2")
        elif slot == "material" and "iron-ore" in key:
            add(x, "", ore_val[1], "gathered (candidate ore rate)", 1 / ore_h[1], ore_danger[1], "unit value; resolves D2")
        elif slot == "token" and key.endswith("-egg"):
            r = ["common", "uncommon", "rare", "legendary", "divine"].index(key.split("-")[1])
            if r <= 2:
                add(x, "", [30_000, 100_000, 400_000][r], "Pet Sitter price (buyable up to Rare)", None, None)
            else:
                e = best(lambda d: kph * (40 + 30 * min(d, 10)) / 10_000 * DQ[d - 1][r] / 1e6)
                add(x, "", e[2], "found egg (Formula D)", e[1], e[0])
        else:
            add(x, "", x["reference_price"], "kept (not equipment or a gathered unit)", None, None)

    fields = ["def_id", "key", "name", "slot", "tier", "rarity", "live_guide", "candidate_value", "band", "method", "hours", "danger", "note"]
    with open(out / "valuation_candidate.csv", "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=fields)
        w.writeheader()
        w.writerows(rows)
    by_band = {}
    for r in rows:
        by_band.setdefault(r["band"], 0)
        by_band[r["band"]] += 1
    summary = {"rows": len(rows), "items": len({r["def_id"] for r in rows}), "by_band": by_band, "config": c,
               "catalyst": {"danger": cat[0], "hours": round(cat[1], 2), "value": round_sig(cat[2])},
               "essence": round_sig(essence[2]), "herb": round_sig(herb[2]), "ore": [round_sig(v) for v in ore_val], "coal": round_sig(coal_val)}
    json.dump(summary, open(out / "valuation_summary.json", "w"), indent=1)
    # For the dashboard: per item, candidate value by rarity.
    cand = {}
    for r in rows:
        cand.setdefault(r["def_id"], {})[r["rarity"] or "unit"] = [r["candidate_value"], r["band"], r["method"]]
    json.dump(cand, open(out / "valuation_candidate.json", "w"), separators=(",", ":"))
    return rows, summary


def test():
    assert band(50_000) == "Abundant ordinary" and band(2_000_000_000) == "Mythical jackpot" and band(500) == "Below abundant"
    assert hour_value(1) == 100_000 and hour_value(20) == 2_500_000
    assert round_sig(123_456) == 120_000 and round_sig(9) == 9
    assert len(rarity_b()) == 20
    print("valuation: self-test passed")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--package")
    ap.add_argument("--shares")
    ap.add_argument("--craft")
    ap.add_argument("--out", default=str(LOTL / "target" / "valuation"))
    ap.add_argument("--ut-sources", help="CD-02 candidate home rows (ut_sources.py CSV) to value the 49 event-pool-only Untiered pieces with")
    ap.add_argument("--test", action="store_true")
    a = ap.parse_args()
    if a.test:
        return test()
    rows, s = build(a.package, a.shares, a.craft, a.out, dict(CONFIG, ut_sources=a.ut_sources) if a.ut_sources else CONFIG)
    print(json.dumps({k: v for k, v in s.items() if k != "config"}, indent=1))


if __name__ == "__main__":
    main()
