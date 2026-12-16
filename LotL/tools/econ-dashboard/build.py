#!/usr/bin/env python3
"""Offline economy dashboard (ECON-004/016, P121 §41). Writes one self-contained HTML file.

It complements the drop calculator (tools/drop-calc), which keeps the kill-for-kill loot
simulation, loot configuration comparison and Permadeath/Softcore comparison. This dashboard
adds the item registry with editable guide prices, profitability calculators, the dungeon coin
calculator and the currency / membership / battle pass / resident simulators (the same model
as tools/econ-sim). Edits stay in the browser (localStorage) and export to CSV/JSON with
stable item ids (def_id + key), marked proposed vs live. Nothing is sent to any server.

Data comes from the economy audit package (tools/audit-export), built from the game's code at
this commit. Usage:

    python3 tools/econ-dashboard/build.py [--package target/audit/LotL_Economy_Audit_Package] [--out tools/econ-dashboard/econ-dashboard.html]
    python3 tools/econ-dashboard/build.py --test     # build, then load it in headless Chromium and check every tab
"""
import argparse
import base64
import json
import pathlib
import re
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
LOTL = HERE.parent.parent
sys.path.insert(0, str(LOTL / "tools" / "econ-sim"))
import econ_sim  # noqa: E402


def load(p):
    return json.loads(pathlib.Path(p).read_text(encoding="utf-8"))


def code_table(path, name):
    """A `pub const NAME: [...] = [ (a, b, c), ... ];` table of integer tuples from Rust source."""
    src = (LOTL / path).read_text(encoding="utf-8")
    m = re.search(rf"pub const {name}\b[^=]*=\s*\[(.*?)\];", src, re.S)
    rows = re.findall(r"\(([^()]*)\)", m.group(1))
    return [[int(x.replace("_", "")) for x in r.split(",") if x.strip()] for r in rows]


def gold_targets():
    src = (LOTL / "crates/shared/src/pricing.rs").read_text(encoding="utf-8")
    return [{"stage": s, "low": int(lo.replace("_", "")), "high": int(hi.replace("_", ""))}
            for s, lo, hi in re.findall(r'stage: "(\w+)", levels: \(\d+, \d+\), low: ([\d_]+), high: ([\d_]+)', src)]


def build(pkg, out, candidate=None):
    pkg = pathlib.Path(pkg)
    cand = {}
    cp = pathlib.Path(candidate) if candidate else pkg / "valuation_candidate.json"
    if cp.exists():
        cand = load(cp)
    items = load(pkg / "items.json")
    loot = load(pkg / "loot_tables.json")
    crafting = load(pkg / "crafting.json")["from_code"]
    resources = load(pkg / "resources.json")
    prices = load(pkg / "price_tables.json")
    dungeons = load(pkg / "dungeons.json")
    build_info = load(pkg / "build_info.json")
    import csv
    with open(pkg / "untiered_source_register.csv", encoding="utf-8") as f:
        ut = list(csv.DictReader(f))
    with open(pkg / "named_item_acquisition_paths.csv", encoding="utf-8") as f:
        named = {int(r["def_id"]): r["paths"] for r in csv.DictReader(f)}

    # Per-kill chances we know exactly: dungeon table rows and the Untiered general pool.
    chances = {}
    for r in loot["dungeon_tables"]:
        chances.setdefault(r["def_id"], []).append({"where": f"{r['dungeon_id']}: {r['source_name']}", "p": r["probability"], "qty": r.get("quantity", 1), "unit": "per kill"})
    for r in ut:
        try:
            p = float(r["chance"])
        except (ValueError, KeyError):
            continue
        if p > 0:
            chances.setdefault(int(r["def_id"]), []).append({"where": r["source_place"], "p": p, "qty": 1, "unit": r["unit"]})

    # SB-05: one named piece's hours under the combined candidate (acquisition.py --candidate,
    # endgame player), by rarity: median, p90, p99.
    acq = {}
    ap = pkg / "sb" / "dr08_specific_item_acquisition.csv"
    if ap.exists():
        with open(ap, encoding="utf-8") as f:
            for r in csv.DictReader(f):
                if r["profile"] == "endgame" and r["median_h"]:
                    acq.setdefault(int(r["def_id"]), {})[r["rarity"]] = [float(r["median_h"]), float(r["p90_h"]), float(r["p99_h"])]

    it = []
    for x in items:
        if x["acquisition_status"] == "unused_id":
            continue
        it.append({
            "d": x["def_id"], "k": x.get("key") or "", "n": x["name"], "s": x["slot"], "f": x.get("family") or "",
            "t": x["tier_label"], "c": x.get("compatible_class_names") or [], "p": x["reference_price"],
            "ps": x.get("reference_price_source", ""), "sh": x.get("shop_price"), "st": x["acquisition_status"],
            "a": named.get(x["def_id"]) or "; ".join(a["type"] + (": " + a["detail"] if a.get("detail") else "") for a in x.get("acquisition", [])),
            "set": (x.get("set") or {}).get("name", "") if isinstance(x.get("set"), dict) else (x.get("set") or ""),
            "i": x.get("icon_key", ""), "ch": chances.get(x["def_id"], []),
        })

    dtables = {}
    for r in loot["dungeon_tables"]:
        dtables.setdefault(r["dungeon_id"], []).append({"d": r["def_id"], "n": r["item_name"], "src": r["source_name"], "p": r["probability"], "q": r.get("quantity", 1)})
    dun = [{"id": d["dungeon_id"], "n": d["name"], "danger": d["effective_danger"], "tier": d["tier"], "boss": d.get("boss_name", ""), "rows": dtables.get(d["dungeon_id"], [])} for d in dungeons]

    atlas = load(pkg / "icons" / "index.json")
    icons_b64 = base64.b64encode((pkg / "icons" / "icons.png").read_bytes()).decode()

    data = {
        "build": {"commit": build_info["export"]["commit_short"], "date": build_info["export"]["commit_date"], "protocol": build_info.get("protocol_version")},
        "items": it, "dungeons": dun,
        "rings": [{"danger": r["danger"], "rolls": r["independent_rolls"], "tiers": r["gear_roll"]["tier_distribution"]["ordinary"], "rarity": r["gear_roll"]["rarity"]["ordinary"]} for r in loot["realm_rings"]],
        "prices": {"weapon": prices["weapon_prices_t0_t10_ut"], "rarity_pct": prices["rarity_price_pct"], "stack": prices["stack_prices_herb_ore_essence_potion"]},
        "smelting": crafting["smelting"], "brews": crafting["brews"], "blueprints": crafting["blueprints"],
        "nodes": resources["nodes"], "metals": resources["best_metal_by_ring"], "gather_secs": resources["gather_secs"], "respawn_secs": resources["node_respawn_secs"],
        "res_prices": resources["resource_reference_prices"] + resources.get("material_items", []),
        "coins": code_table("crates/shared/src/progression.rs", "DUNGEON_COINS"),
        "targets": gold_targets(),
        "sim": econ_sim.DEFAULTS,
        "atlas": {"cell": atlas["cell"], "cols": atlas["cols"], "icons": atlas["icons"]},
        "tax_pct": 2,
        # DR-03: the candidate valuation (tools/valuation), when built: {def_id: {rarity|unit: [value, band, method]}}.
        "cand": cand, "acq": acq,
    }
    html = (HERE / "template.html").read_text(encoding="utf-8")
    html = html.replace("/*DATA*/null", json.dumps(data, separators=(",", ":"), ensure_ascii=False)).replace("ICONS_B64", icons_b64)
    pathlib.Path(out).write_text(html, encoding="utf-8")
    print(f"wrote {out} ({len(html) // 1024} KB, {len(it)} items, {len(dun)} dungeons)")


def test(out):
    js = r"""
const { chromium } = require('playwright');
(async () => {
  const b = await chromium.launch();
  const p = await b.newPage({ viewport: { width: 1600, height: 1000 } });
  const errs = [];
  p.on('pageerror', e => errs.push(String(e)));
  p.on('console', m => { if (m.type() === 'error') errs.push(m.text()); });
  await p.goto('file://' + process.argv[2]);
  const tabs = await p.$$eval('nav button', bs => bs.map(b => b.dataset.tab));
  const res = {};
  for (const t of tabs) {
    await p.click(`nav button[data-tab="${t}"]`);
    await p.waitForTimeout(150);
    res[t] = await p.$eval('#' + t, e => e.innerText.length);
    if (process.argv[3]) await p.screenshot({ path: `${process.argv[3]}/dash-${t}.png` });
  }
  await p.click('nav button[data-tab="sim"]');
  res.sim_year = await p.$eval('#simrows tr:nth-child(4)', r => [...r.cells].map(c => c.innerText));
  await p.click('nav button[data-tab="items"]');
  await p.fill('#q', 'crownbreaker');
  await p.waitForTimeout(150);
  res.search_rows = await p.$$eval('#itemrows tr', r => r.length);
  res.has_cand = await p.evaluate('Object.keys(DATA.cand || {}).length');
  await p.selectOption('#fr', '3');
  await p.waitForTimeout(150);
  res.cand_cell = await p.$eval('#itemrows tr', r => r.cells[8].innerText + ' | ' + r.cells[9].innerText);
  console.log(JSON.stringify({ tabs: res, errors: errs }));
  await b.close();
})();
"""
    script = pathlib.Path("/tmp/econ_dash_test.js")
    script.write_text(js)
    shots = "/tmp"
    r = subprocess.run(["node", str(script), str(pathlib.Path(out).resolve()), shots], capture_output=True, text=True, cwd="/tmp")
    if r.returncode != 0:
        print(r.stderr)
        sys.exit(1)
    res = json.loads(r.stdout.strip().splitlines()[-1])
    print(json.dumps(res, indent=1))
    assert not res["errors"], res["errors"]
    assert all(v > 100 for k, v in res["tabs"].items() if k not in ("search_rows", "sim_year", "has_cand", "cand_cell")), res["tabs"]
    assert res["tabs"]["search_rows"] >= 1, "search found nothing"
    # DR-03: with a candidate valuation built in, the Items tab shows it with its band.
    if res["tabs"]["has_cand"]:
        assert res["tabs"]["cand_cell"].strip(" |") and "|" in res["tabs"]["cand_cell"], res["tabs"]["cand_cell"]
    # The page's simulator is a port of econ_sim.run(): one year, defaults, must agree.
    py = econ_sim.run(econ_sim.DEFAULTS, 1000, 52, "monthly", "off", "medium")[-1]
    row = res["tabs"]["sim_year"]
    unit = {"K": 1e3, "M": 1e6, "B": 1e9, "T": 1e12}
    val = lambda t: float(t[:-1]) * unit[t[-1]] if t[-1] in unit else float(t)
    for col, key in ((1, "issued"), (3, "active_gold"), (7, "gold_per_good")):
        assert abs(val(row[col]) / py[key] - 1) < 0.01, (col, row[col], py[key])
    print("econ-dashboard: all tests passed")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--package", default=str(LOTL / "target" / "audit" / "LotL_Economy_Audit_Package"))
    ap.add_argument("--out", default=str(HERE / "econ-dashboard.html"))
    ap.add_argument("--test", action="store_true")
    ap.add_argument("--candidate", help="valuation_candidate.json from tools/valuation (DR-03); default: the package's own copy")
    a = ap.parse_args()
    if not (pathlib.Path(a.package) / "items.json").exists():
        subprocess.run([sys.executable, str(LOTL / "tools" / "audit-export" / "build_package.py"), "--no-calc"], check=True, cwd=LOTL)
    build(a.package, a.out, a.candidate)
    if a.test:
        test(a.out)


if __name__ == "__main__":
    main()
