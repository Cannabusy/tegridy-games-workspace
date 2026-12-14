#!/usr/bin/env python3
"""Individual power budgets for Untiered items (Austin, integration review 2, item 1).

An Untiered item is not "tier 8" by rule any more. Each one's strength is written in its
items.json row (`power` for weapons and abilities, `stats` for armour), and this script is
where the budget comes from, so it can be changed in one place and run again:

    python3 tools/ut_budgets.py            (from LotL/)

The budget goes by how hard the item is to get: the danger of the hardest place it drops
(the master content catalogue's "Source:" of each class set), and 1-in-400 event-boss and
Abyss drops count as danger 16. A weapon counts as: tier 8 up to danger 13, tier 9 for
danger 14-16, tier 10 for danger 17-20. Abilities sit two tiers under (their ladder ends at
8), and armour gets the base stats of the tiered armour of its kind at the weapon's tier.
Rings are budgeted one by one in the item code (`UT_RING_BONUS`) and are left alone here.
All of it is provisional: the numbers are Claude's, for Austin to move after play.
"""
import json, re, sys

# Class set -> the danger of its hardest source (docs/content-design-2026-12-14.md).
SET_DANGER = {
    "the-unseen": 18, "the-last-astronomer": 12, "the-forgotten-saint": 10, "the-iron-legion": 5,
    "the-black-plague": 9, "the-pale-shepherd": 3, "the-timekeeper": 16, "the-hollow-coven": 6,
    "the-living-storm": 12, "the-silent-moon": 8, "the-last-ballad": 13, "the-otherworldly-pact": 17,
    "the-exiled-shogun": 8, "the-first-wild": 11, "the-last-hunt": 11, "the-eternal-bastion": 13,
    "the-ashen-crusade": 10, "the-fallen-king": 13, "the-last-lawman": 14, "the-black-division": 15,
}
# Single pieces with a known source that is not a set's (integration review 2, item 6): the
# slice dungeons' own rewards, by the danger of the dungeon that drops them.
ITEM_DANGER = {
    "poison-vial-of-black-rot": 4, "staff-event-horizon": 12,
    "greatsword-realitybreaker": 20, "orb-the-origin": 20, "robe-mantle-of-creation": 20,
}
# Everything Untiered that is in no class set: event bosses and the Abyss, 1 in 400 or rarer.
OTHER_DANGER = 16


def weapon_tier(danger):
    return 8 if danger <= 13 else 9 if danger <= 16 else 10


def main():
    items_path, world_path = "content/items.json", "content/world.json"
    text = open(items_path).read()
    rows = json.loads(text)["items"]
    by_key = {r["key"]: r for r in rows}
    sets = json.load(open(world_path))["sets"]
    danger = {}
    for s in sets:
        if s["id"] in SET_DANGER:
            for k in s["pieces"]:
                danger[k] = SET_DANGER[s["id"]]
    danger.update(ITEM_DANGER)
    tiered_armor = {(r["family"], r["tier"]): r.get("stats", {}) for r in rows if r["slot"] == "armor" and r.get("class") == "tiered"}
    changed = 0
    lines = text.split("\n")
    for n, line in enumerate(lines):
        m = re.search(r'"key": "([^"]+)"', line)
        if not m or '"class": "untiered"' not in line:
            continue
        r = by_key[m.group(1)]
        d = danger.get(r["key"], OTHER_DANGER)
        t = weapon_tier(d)
        new = dict(r)
        if r["slot"] == "weapon":
            new["power"] = t
        elif r["slot"] == "ability":
            new["power"] = t - 2
        elif r["slot"] == "armor" and r["key"] in danger:
            # A class set's armour: the tiered armour of its kind at that tier. Other Untiered
            # armour keeps its own stats (each already has an effect of its own).
            new["stats"] = tiered_armor[(r["family"], t)]
        if new != r:
            changed += 1
            indent = line[: len(line) - len(line.lstrip())]
            lines[n] = indent + json.dumps(new, ensure_ascii=False) + ("," if line.rstrip().endswith(",") else "")
    open(items_path, "w").write("\n".join(lines))
    json.loads(open(items_path).read())
    print(f"{changed} Untiered rows rebudgeted")
    for sid, d in sorted(SET_DANGER.items(), key=lambda x: x[1]):
        print(f"  {sid:<24} danger {d:>2} -> weapon tier {weapon_tier(d)}, ability {weapon_tier(d) - 2}")


if __name__ == "__main__":
    sys.exit(main())
