#!/usr/bin/env python3
"""CD-02 (Austin's continuation directive 2026-12-16 §2): candidate home sources for the 49
Untiered pieces that only the general pool gives (event bosses, the Abyss), whose endgame Rare
median is ~86K h today (DR-08). A candidate table only: nothing here changes the game.

Each piece gets a home dungeon row (the existing `loot` mechanism, world.json dungeon rows
{item, from, per_1000}, rolled per looter on a clear, divided by UT_ROW_DIV under --ut-rare) and
one of Austin's provisional mean-time categories. per_1000 is solved from the category's target
mean for the DR-08 endgame profile (9 clears an hour in dungeons, half the played hour in
dungeons, all of it in this dungeon), rounded to a whole number, then the times are recomputed
from the rounded value. Rarer copies follow the home-row rarity split (Rare or better 1.0,
Legendary 0.4, Divine 0.04: acquisition.UT_SHARE).

    python3 tools/valuation/ut_sources.py --out <dir>      # writes cd02_ut_source_candidates.csv
    python3 tools/valuation/ut_sources.py --test
"""
import argparse
import csv
import json
import math
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import acquisition as A  # noqa: E402
import valuation as V  # noqa: E402

CATEGORIES = {  # Austin's provisional mean-time categories (hours): design references
    "Accessible": (5, 20), "Uncommon": (20, 50), "Rare": (50, 150),
    "Exceptional": (150, 350), "Mega-rare": (350, 1000), "Mythical": (1000, 3000),
}
DUNGEON_SHARE = 0.5  # endgame profile: half the played hour in dungeons
# (key, home dungeon id, from enemy or None, category, target mean h, why)
PLAN = [
    # Single-piece signature effects: build-defining for one class or one role.
    ("robe-mantle-of-the-first-mage", "dead-observatory", None, "Exceptional", 250, "caster robe with 15% mana refund; the observatory is the mage dungeon"),
    ("skull-budas-blessing", "overgrown-crypt", None, "Exceptional", 200, "DK/Necromancer lifesteal skull; undead crypt with no loot table yet"),
    ("shuriken-star-of-the-rift", "riftbloom-hollow", None, "Exceptional", 200, "Ninja-only proc; rift dungeon with no loot table yet"),
    ("lute-lyre-of-legends", "crownless-keep", None, "Exceptional", 200, "Bard-only proc; the keep already holds the bard pieces"),
    ("mace-the-shepherd-s-bell", "hollow-prison", None, "Exceptional", 250, "Summoner +25% summon power; pact/familiar dungeon"),
    ("sheath-sheath-of-the-empty-hand", "crimson-monastery", None, "Exceptional", 200, "Samurai execute/crit; the samurai dungeon"),
    ("ring-ring-of-equilibrium", "witchmire", "mother-malice", "Mega-rare", 500, "equalize effect fits every class; Alchemist set ring beside its armour"),
    # Power-9 weapons (+315%): the strongest Untiered weapons, many classes each.
    ("greatsword-riftreaver", "convergence", "the-architect", "Mythical", 1500, "top melee weapon for four classes; the final dungeon's boss"),
    ("dagger-riftfang", "reflection", None, "Mega-rare", 700, "top dagger for four classes"),
    ("katana-thousand-cuts", "broken-hour", None, "Mega-rare", 700, "top katana for three classes"),
    ("crossbow-voidstring", "uncreation", None, "Mega-rare", 700, "top crossbow for three classes; void dungeon"),
    ("staff-staff-of-the-shattered-veil", "hollow-prison", "the-gatekeeper", "Mega-rare", 700, "top staff for seven classes: the most contested"),
    # Four-piece set pieces: placed with the set's existing pieces so the set has one home.
    ("wand-benediction", "overgrown-crypt", None, "Rare", 120, "The Forgotten Saint: whole set had no home"),
    ("tome-testament-of-grace", "overgrown-crypt", None, "Rare", 100, "The Forgotten Saint"),
    ("robe-saint-s-vestments", "overgrown-crypt", None, "Rare", 80, "The Forgotten Saint"),
    ("ring-halo-of-mercy", "overgrown-crypt", "sir-mordrake", "Rare", 80, "The Forgotten Saint"),
    ("plate-legionnaire-plate", "dread-court", None, "Rare", 100, "The Iron Legion: helm and signet already here"),
    ("staff-shepherd-s-crook", "rimefathers-hall", None, "Rare", 120, "The Pale Shepherd: robe already here"),
    ("skull-skull-of-the-nameless", "rimefathers-hall", None, "Rare", 100, "The Pale Shepherd"),
    ("ring-soulkeeper-s-band", "rimefathers-hall", "rimefather-enthroned", "Rare", 80, "The Pale Shepherd"),
    ("quiver-endless-quiver", "primordial-grove", None, "Rare", 100, "The Last Hunt: bow and ring already here"),
    ("leather-stalker-s-hide", "primordial-grove", None, "Rare", 80, "The Last Hunt"),
    ("sword-oathkeeper", "prime-foundry", None, "Rare", 120, "The Eternal Bastion: shield already here"),
    ("ring-guardian-s-signet", "prime-foundry", "the-overseer", "Rare", 80, "The Eternal Bastion"),
    ("relic-seal-of-redemption", "the-broken-vow", None, "Rare", 100, "The Ashen Crusade: sword and plate already here"),
    ("ring-ring-of-faith", "the-broken-vow", "vaela-unwed", "Rare", 80, "The Ashen Crusade"),
    # Two-piece sets (any armour + the set ring). Plain stat bonuses are the most accessible;
    # Prospector changes gathering supply, so it is kept Rare.
    ("plate-prospector-plate", "goblin-warren", None, "Rare", 60, "Prospector +15% gathering yield touches resource supply"),
    ("robe-prospector-vestment", "goblin-warren", None, "Rare", 60, "Prospector"),
    ("leather-prospector-garb", "goblin-warren", None, "Rare", 60, "Prospector"),
    ("ring-ring-of-the-wanderer", "goblin-warren", "orc-warlord", "Rare", 60, "Prospector ring, +10 SPD"),
    ("plate-survivor-plate", "quarantine-sector", None, "Accessible", 20, "Survivor: garb and ring already here; plain +VIT/HP bonus"),
    ("robe-survivor-vestment", "quarantine-sector", None, "Accessible", 20, "Survivor"),
    ("plate-iron-vanguard-plate", "renegade-keep", None, "Accessible", 15, "Iron Vanguard: plain +DEF/HP bonus; early dungeon with no loot table"),
    ("robe-iron-vanguard-vestment", "renegade-keep", None, "Accessible", 15, "Iron Vanguard"),
    ("leather-iron-vanguard-garb", "renegade-keep", None, "Accessible", 15, "Iron Vanguard"),
    ("plate-alchemist-plate", "witchmire", None, "Uncommon", 30, "Alchemist +15% potion power"),
    ("robe-alchemist-vestment", "witchmire", None, "Uncommon", 30, "Alchemist"),
    ("leather-alchemist-garb", "witchmire", None, "Uncommon", 30, "Alchemist"),
    ("plate-revenant-plate", "demon-pit", None, "Uncommon", 40, "Revenant on-kill hex; demon dungeon with no loot table"),
    ("robe-revenant-vestment", "demon-pit", None, "Uncommon", 40, "Revenant"),
    ("leather-revenant-garb", "demon-pit", None, "Uncommon", 40, "Revenant"),
    ("plate-nullguard-plate", "orc-stronghold", None, "Uncommon", 40, "Nullguard 15% status resist; orc stronghold has no loot table"),
    ("robe-nullguard-vestment", "orc-stronghold", None, "Uncommon", 40, "Nullguard"),
    ("leather-nullguard-garb", "orc-stronghold", None, "Uncommon", 40, "Nullguard"),
    ("plate-astral-conductor-plate", "dead-observatory", None, "Uncommon", 50, "Astral Conductor: vestment and ring already here"),
    ("leather-astral-conductor-garb", "dead-observatory", None, "Uncommon", 50, "Astral Conductor"),
    ("plate-soulbound-plate", "hollow-prison", None, "Uncommon", 50, "Soulbound wisp proc: ring already here"),
    ("robe-soulbound-vestment", "hollow-prison", None, "Uncommon", 50, "Soulbound"),
    ("leather-soulbound-garb", "hollow-prison", None, "Uncommon", 50, "Soulbound"),
]


# Dungeon names as players see them (the audit package's dungeons.json has them; world.json
# rows carry only ids).
NAMES = {
    "dead-observatory": "Dead Observatory", "overgrown-crypt": "The Overgrown Crypt", "riftbloom-hollow": "Riftbloom Hollow",
    "crownless-keep": "Crownless Keep", "hollow-prison": "Hollow Prison", "crimson-monastery": "Crimson Monastery",
    "witchmire": "Witchmire", "convergence": "Convergence", "reflection": "Reflection", "broken-hour": "Broken Hour",
    "uncreation": "Uncreation", "dread-court": "The Dread Court", "rimefathers-hall": "Rimefather's Hall",
    "primordial-grove": "Primordial Grove", "prime-foundry": "The Prime Foundry", "the-broken-vow": "The Broken Vow",
    "goblin-warren": "Goblin Warren", "quarantine-sector": "Quarantine Sector", "renegade-keep": "Renegade Keep",
    "demon-pit": "Demon Pit", "orc-stronghold": "Orc Stronghold",
}


def extra_sources(csv_path):
    """The candidate rows as register entries (def_id -> [(kind, place, chance, unit)]), the shape
    valuation.py and acquisition.py read from untiered_source_register.csv."""
    out = {}
    for r in csv.DictReader(open(csv_path)):
        out.setdefault(int(r["def_id"]), []).append(("dungeon table", f"{r['from_enemy']} in {r['home_dungeon']}", int(r["per_1000"]) / 1000, "per kill (one a run)"))
    return out


# Clears an hour (5 min between runs), measured by the gameplay thread after the piercing re-hit
# fix (docs/dungeon-progression-dr12-2026-12-16.md §2, human-like dodge): (mixed eight, mixed
# four). Danger 10+ only; below that the ECON-010 clear times (dungeon_coins.rs
# measure_gold_per_hour) where measured, else 9 (A.CLEARS_H). 0 = never cleared.
CLEARS = {
    "riftbloom-hollow": (10.8, 8.8), "primordial-grove": (10.8, 10.2), "dead-observatory": (10.1, 9.2),
    "crownless-keep": (10.2, 9.2), "deadmans-crossing": (10.1, 9.3), "blacksite": (10.3, 8.1),
    "broken-hour": (9.7, 8.7), "hollow-prison": (9.5, 6.9), "reflection": (9.3, 3.6),
    "uncreation": (9.0, 5.6), "convergence": (2.9, 0.0),
    "quarantine-sector": (10.1, 10.1), "witchmire": (8.7, 8.7), "demon-pit": (10.0, 10.0),
    "crimson-monastery": (9.9, 9.9), "rimefathers-hall": (10.3, 10.3),
}


def clears(home, party=0):
    return CLEARS.get(home, (A.CLEARS_H, A.CLEARS_H))[party]


def rate(per_1000, share=DUNGEON_SHARE, clears_h=A.CLEARS_H):
    """Copies an hour (Rare or better) from a home row: half the played hour in that dungeon."""
    return per_1000 / 1000 / V.CONFIG["ut_row_div"] * clears_h * share


def solve(target_h, clears_h=A.CLEARS_H):
    return max(1, round(1000 * V.CONFIG["ut_row_div"] / (clears_h * DUNGEON_SHARE * target_h)))


def build(out):
    out = pathlib.Path(out)
    out.mkdir(parents=True, exist_ok=True)
    w = json.load(open(V.LOTL / "content/world.json"))
    items = {x["key"]: x for x in json.load(open(V.LOTL / "content/items.json"))["items"]}
    dun = {d["id"]: (i, d) for i, d in enumerate(w["dungeons"])}
    existing = {}
    for d in w["dungeons"]:
        for l in d.get("loot", []):
            existing.setdefault(l["item"], []).append((d["id"], l["per_1000"]))
    rows = []
    for key, home, frm, cat, target, why in PLAN:
        assert key in items, key
        assert home in dun, home
        assert key not in existing, f"{key} already has a home row"
        lo, hi = CATEGORIES[cat]
        assert lo <= target <= hi, (key, cat, target)
        # Sized for a mixed eight at the measured clear rate (DR-12); a four is reported beside it.
        p = solve(target, clears(home))
        lam = rate(p, clears_h=clears(home))
        x = items[key]
        d = dun[home][1]
        r = {"def_id": x["def"], "key": key, "name": x.get("name", key), "slot": x.get("slot", ""), "home_dungeon": NAMES.get(home, home), "home_id": home,
             "danger": d.get("danger") or d.get("tier"), "from_enemy": frm or "(the clearing boss)", "category": cat,
             "target_mean_h": target, "per_1000": p}
        for name, share in (("Rare", 1.0), ("Legendary", 0.4), ("Divine", 0.04)):
            q = A.quantiles(lam * share)
            r[f"{name}_mean_h"] = round(q[0])
            r[f"{name}_median_h"] = round(q[1])
            r[f"{name}_p90_h"] = round(q[2])
            r[f"{name}_p99_h"] = round(q[3])
        r["dedicated_rare_mean_h"] = round(1 / rate(p, 1.0, clears(home)))
        r["clears_h_eight"] = clears(home)
        r["clears_h_four"] = clears(home, 1)
        l4 = rate(p, clears_h=clears(home, 1))
        r["four_Rare_mean_h"] = round(1 / l4) if l4 > 0 else "never cleared"
        r["reason"] = why
        rows.append(r)
    with open(out / "cd02_ut_source_candidates.csv", "w", newline="") as f:
        wr = csv.DictWriter(f, fieldnames=list(rows[0].keys()))
        wr.writeheader()
        wr.writerows(rows)
    # Reference: the Untiered pieces that already have home rows, at the same metric.
    ref = []
    for key, homes in sorted(existing.items()):
        x = items.get(key)
        if not x or x.get("class") != "untiered":
            continue
        lam = sum(rate(p, clears_h=clears(h)) for h, p in homes)
        mean = 1 / lam
        cat = next((c for c, (lo, hi) in CATEGORIES.items() if mean < hi), "Mythical")
        ref.append({"key": key, "homes": " ".join(f"{h}:{p}" for h, p in homes), "Rare_mean_h": round(mean), "category_now": cat})
    with open(out / "cd02_existing_home_rows_reference.csv", "w", newline="") as f:
        wr = csv.DictWriter(f, fieldnames=["key", "homes", "Rare_mean_h", "category_now"])
        wr.writeheader()
        wr.writerows(ref)
    return rows, ref


def test():
    assert len(PLAN) == 49 and len({p[0] for p in PLAN}) == 49
    assert abs(1 / rate(solve(100)) - 100) / 100 < 0.05
    assert abs(1 / rate(solve(1500, 2.9), clears_h=2.9) - 1500) / 1500 < 0.1
    print("ut_sources: self-test passed")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=str(V.LOTL / "target" / "ut-sources"))
    ap.add_argument("--test", action="store_true")
    a = ap.parse_args()
    if a.test:
        return test()
    rows, ref = build(a.out)
    from collections import Counter
    print(Counter(r["category"] for r in rows))
    print(Counter(r["category_now"] for r in ref), len(ref))


if __name__ == "__main__":
    main()
