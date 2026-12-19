#!/usr/bin/env python3
"""D-BASE-3 (Austin 2026-12-19 00:16 UTC): every forge step priced against what it adds.

For every Untiered identity and every tier, each forge step's complete cost (the piece it
starts from, ingots, essence and Divine Catalysts, at the day-zero baseline guides) against the
guide of the piece it makes, under today's F1 rule (catalysts 3/10 for every Untiered, T10
amounts of ingots and essence) and under the `--ut-forge-categories` candidate (Austin's
catalysts by acquisition category, materials of the category's tier).

    premium = (price of the piece forged from + ingots + essence + catalysts) / price made

1.00 is break-even: forging costs what buying the better piece costs. Austin: "a modest premium
for guaranteed progression is acceptable. Spending several times the finished item's value on a
single upgrade is not." The report flags a step over 1.5x (more than modest) and over 2x
(several times).

It also compares the forge path in hours with the natural drop (SB-01 per item: Rare mean hours
plus catalysts at the endgame realm rate, against the Divine mean hours), so a cheaper forge is
seen next to what it does to Divine scarcity.

    python3 tools/valuation/forge_ut.py --registry baseline_registry.csv \\
        --chains-live day_zero_chains.tsv --chains-cand chains_cand.tsv \\
        --sb01 sb01_ut_categories.csv --cat-h 0.0393 --out <dir>

Inputs: the registry from baseline.py, two runs of the day_zero_chains kernel test (deployed
flags, and LOTL_EXTRA="--ut-forge-categories"), SB-01's categories and hours. `--cat-h`:
catalysts an hour of the endgame realm (danger 20) as deployed (docs/forge-categories-2026-12-19.md).
"""
import argparse
import collections
import csv
import os
import statistics as st

R = ["Common", "Uncommon", "Rare", "Legendary", "Divine"]
CATS = ["Accessible", "Uncommon", "Rare", "Exceptional", "Mega-rare", "Mythical"]
NAMES = {"Accessible": "Accessible", "Uncommon": "Desirable", "Rare": "Rare endgame", "Exceptional": "Exceptional", "Mega-rare": "Mega-rare", "Mythical": "Mythical"}


def load_prices(path):
    p = {}
    for r in csv.DictReader(open(path)):
        rr = R.index(r["rarity"]) if r["rarity"] in R else None
        p[(r["key"], rr)] = float(r["baseline"])
    return p


def load_steps(path, price):
    """{(key, to): (tier label, materials gold, catalysts)} for every forge row."""
    out = {}
    for r in csv.DictReader(open(path), delimiter="\t"):
        if r["op"] != "forge":
            continue
        k, to = r["output_key"], int(r["output_rarity"])
        tier = next(x[5:] for x in r["notes"].split("; ") if x.startswith("tier="))
        ins = dict(x.rsplit(":", 1) for x in r["inputs"].split(";"))
        mat = sum(float(q) * price[(n, None)] for n, q in ins.items() if "@" not in n and n != k and n != "Divine Catalyst")
        out[(k, to)] = (tier, mat, int(ins.get("Divine Catalyst", 0)))
    return out


def premium(price, k, to, mat, cats, cat_price):
    return (price[(k, to - 1)] + mat + cats * cat_price) / price[(k, to)]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--registry", required=True)
    ap.add_argument("--chains-live", required=True)
    ap.add_argument("--chains-cand", required=True)
    ap.add_argument("--sb01", required=True)
    ap.add_argument("--cat-h", type=float, default=0.0393, help="catalysts an endgame realm hour")
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    price = load_prices(a.registry)
    P = price[("Divine Catalyst", None)]
    live, cand = load_steps(a.chains_live, price), load_steps(a.chains_cand, price)
    sb = {r["key"]: r for r in csv.DictReader(open(a.sb01))}
    os.makedirs(a.out, exist_ok=True)
    rows = []
    for k, s in sb.items():
        row = {"key": k, "name": s["name"], "category": NAMES[s["category"]], "divine_value": price[(k, 4)]}
        for tag, steps in (("now", live), ("cand", cand)):
            path_cost = price[(k, 2)]
            for to in range(1, 5):
                _, mat, c = steps[(k, to)]
                row[f"{tag}_{R[to][:3].lower()}_cats"] = c
                row[f"{tag}_{R[to][:3].lower()}_premium"] = round(premium(price, k, to, mat, c, P), 2)
                if to >= 3:
                    path_cost += mat + c * P
            row[f"{tag}_rare_to_divine_premium"] = round(path_cost / price[(k, 4)], 2)
            cats = sum(steps[(k, to)][2] for to in (3, 4))
            row[f"{tag}_forge_hours"] = round(float(s["Rare_mean_h"]) + cats / a.cat_h)
        row["natural_divine_hours"] = round(float(s["Divine_mean_h"]))
        row["cand_forge_vs_drop"] = round(row["natural_divine_hours"] / max(row["cand_forge_hours"], 1), 1)
        rows.append(row)
    rows.sort(key=lambda r: (CATS.index(next(c for c, n in NAMES.items() if n == r["category"])), r["divine_value"]))
    with open(os.path.join(a.out, "forge_ut_items.csv"), "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0]))
        w.writeheader()
        w.writerows(rows)

    md = [f"# Untiered forge steps against what they add (catalyst {P/1e6:.0f}M)\n",
          "Premium = (piece forged from + ingots + essence + catalysts) / piece made, at the day-zero guides. "
          "1.00 break-even; over 1.5 more than modest; over 2 several times. Per item: forge_ut_items.csv.\n",
          "| Category | Items | Divine value | Step | Now: catalysts, premium median (max) | Candidate: catalysts, premium median (max) | Over 1.5x now / cand |",
          "|---|---|---|---|---|---|---|"]
    for c in CATS:
        g = [r for r in rows if r["category"] == NAMES[c]]
        vals = sorted(r["divine_value"] for r in g)
        for to in range(1, 5):
            t = R[to][:3].lower()
            now = [r[f"now_{t}_premium"] for r in g]
            cd = [r[f"cand_{t}_premium"] for r in g]
            md.append(f"| {NAMES[c]} | {len(g)} | {vals[0]/1e6:.0f}-{vals[-1]/1e6:.0f}M | {R[to-1]} to {R[to]} | {g[0][f'now_{t}_cats']}, {st.median(now):.2f} ({max(now):.2f}) | {g[0][f'cand_{t}_cats']}, {st.median(cd):.2f} ({max(cd):.2f}) | {sum(x > 1.5 for x in now)} / {sum(x > 1.5 for x in cd)} |")
        now = [r["now_rare_to_divine_premium"] for r in g]
        cd = [r["cand_rare_to_divine_premium"] for r in g]
        fh = [r["cand_forge_vs_drop"] for r in g]
        md.append(f"| {NAMES[c]} | | | **Rare to Divine** | {st.median(now):.2f} ({max(now):.2f}) | {st.median(cd):.2f} ({max(cd):.2f}); forge path {st.median(fh):.0f}x faster than the drop | {sum(x > 1.5 for x in now)} / {sum(x > 1.5 for x in cd)} |")
    # Tiered: the same steps (tiered rows are the same in both runs).
    md += ["\n# Tiered forge steps (now / candidate; `--forge-low-steps` changes only Common to Rare)\n",
           "| Tier | Step | Catalysts | Materials now | Premium now | Materials cand | Premium cand | Catalyst price that breaks even |", "|---|---|---|---|---|---|---|---|"]
    by = collections.defaultdict(list)
    for (k, to), (tier, mat, c) in live.items():
        if tier != "UT":
            by[(int(tier[1:]), to)].append((k, mat, c, cand[(k, to)][1]))
    for (t, to) in sorted(by):
        v = by[(t, to)]
        pm = st.median(premium(price, k, to, m, c, P) for k, m, c, _ in v)
        pc = st.median(premium(price, k, to, m2, c, P) for k, _, c, m2 in v)
        mat = st.median(x[1] for x in v)
        mat2 = st.median(x[3] for x in v)
        c = v[0][2]
        be = st.median((price[(k, to)] - price[(k, to - 1)] - m) / c for k, m, c, _ in v) if c else None
        md.append(f"| T{t} | {R[to-1]} to {R[to]} | {c} | {mat/1e6:.3f}M | {pm:.2f} | {mat2/1e6:.3f}M | {pc:.2f} | {'' if be is None else ('none (materials alone exceed it)' if be <= 0 else f'{be/1e6:.2f}M')} |")
    open(os.path.join(a.out, "forge_ut.md"), "w").write("\n".join(md) + "\n")
    print("\n".join(md))


if __name__ == "__main__":
    main()
