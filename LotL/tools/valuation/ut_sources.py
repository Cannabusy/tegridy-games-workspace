#!/usr/bin/env python3
"""SB-01 (Austin's Stream B decisions, 2026-12-16 22:19 UTC, §1; first pass CD-02): Austin's
acquisition-time categories for all 174 Untiered pieces, each piece judged on its own, its home
dungeon rows sized to the category, and complete-set acquisition times. An analysis and a
candidate: the rows go to world.json as `homes_per_1000`, read only with `--ut-homes` (off).

What a target means. Austin's categories are **mean** active hours for one specific piece at
Rare quality or better. Here that is a player who farms the piece's home on purpose:

- an organised party of four at the dungeon's measured clear rate (DR-12 after the piercing
  re-hit fix; the route controller where measured, else the resident runs; `CLEARS`), which
  already counts failed attempts;
- 5 minutes between runs for keys, travel and selling (in the clear rates);
- 20% of the time spent forming a group (`GROUP_READY`);
- the row rolled per looter, divided by `UT_ROW_DIV` (25) under `--ut-rare`, which is live.

Medians, p90 and p99 come out of the same exponential (median = 0.69 x mean, p90 = 2.3 x,
p99 = 4.6 x) and are labelled as such everywhere. Times for a solo player and a party of eight
are reported beside the four's. Legendary and Divine copies keep their extra scarcity from the
home rows' own rarity (`loot::Q_UNTIERED`: Legendary or better 40% of copies, Divine 4%), so a
Legendary takes 2.5x and a Divine 25x a Rare's time.

Complete sets: Monte Carlo over clears. A player farms the set's homes one after another, the
home with the most missing pieces first, and every row in the dungeon rolls each clear, so pieces
that share a home come in parallel and duplicates are counted. A four-piece set is all four
pieces; a two-piece set is one armour of the player's type and the ring.

    python3 tools/valuation/ut_sources.py --out <dir>                 # CSVs
    python3 tools/valuation/ut_sources.py --out <dir> --write-content # also world.json rows
    python3 tools/valuation/ut_sources.py --test
"""
import argparse
import csv
import json
import math
import pathlib
import random
import statistics as st
import sys
from collections import Counter, defaultdict

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import valuation as V  # noqa: E402

CATEGORIES = {  # Austin's provisional MEAN-time categories (hours), Rare quality, one piece
    "Accessible": (5, 20), "Uncommon": (20, 50), "Rare": (50, 150),
    "Exceptional": (150, 350), "Mega-rare": (350, 1000), "Mythical": (1000, 3000),
}
UT_ROW_DIV = 25
GROUP_READY = 0.8  # share of dungeon time spent in runs, not forming a group (assumption)
UT_PLAN_DIV = 20  # progression::UT_PLAN_DIV
Q_LEG, Q_DIV = 0.40, 0.04  # loot::Q_UNTIERED: Legendary or better, Divine

# Clears an hour (5 min between runs, failures counted) by party: (solo, four, eight).
# Danger 10+: DR-12 (docs/dungeon-progression-dr12-2026-12-16.md), route controller at Primordial
# Grove, Dead Observatory, Crownless Keep and Convergence (dr12_route.csv, human-like), resident
# runs with the human-like dodge elsewhere (§2; the four's figure from the brain runs is
# pessimistic where the route controller was not run, so the eight's is used for an organised
# four there). Below 10: ECON-010's clear times (dungeon_coins.rs measure_gold_per_hour), the
# same for every party, 9 where not measured. Solo below 10 is taken as the four's x0.7 and is an
# estimate; solo at 10+ only where the route controller measured it.
CLEARS = {
    "convergence": (0.9, 6.3, 8.0), "crownless-keep": (8.5, 9.2, 9.8), "dead-observatory": (5.5, 9.3, 9.7),
    "primordial-grove": (7.5, 10.2, 10.5), "riftbloom-hollow": (None, 10.8, 10.8), "deadmans-crossing": (None, 10.1, 10.1),
    "blacksite": (None, 10.3, 10.3), "broken-hour": (None, 9.7, 9.7), "hollow-prison": (None, 9.5, 9.5),
    "reflection": (None, 9.3, 9.3), "uncreation": (None, 9.0, 9.0),
    "quarantine-sector": (None, 10.1, 10.1), "witchmire": (None, 8.7, 8.7), "demon-pit": (None, 10.0, 10.0),
    "crimson-monastery": (None, 9.9, 9.9), "rimefathers-hall": (None, 10.3, 10.3), "titans-breach": (None, 10.0, 10.0),
    "bunker-17": (None, 8.7, 8.7), "the-everspring": (None, 10.0, 10.0), "the-last-noon": (None, 10.1, 10.1),
    "the-hollow-fields": (None, 10.4, 10.4), "forgotten-hamlet": (None, 10.9, 10.9),
}
DEFAULT_CLEARS = 9.0


def clears(home, party=1):
    """Clears an hour at `home` for party 0 solo, 1 organised four, 2 eight (None: not soloable)."""
    row = CLEARS.get(home, (None, DEFAULT_CLEARS, DEFAULT_CLEARS))
    if row[party] is not None:
        return row[party]
    return row[1] * 0.7 if danger_of(home) < 10 else None


_DANGER = {}


def danger_of(home):
    return _DANGER.get(home, 0)


# Dungeon names as players see them.
NAMES = {}

# ---- Austin's categories, judged piece by piece ------------------------------------------------
#
# Sets: every piece of a set sits in one category unless a piece is clearly stronger on its own
# (a power-10 weapon in a set of power-8 pieces, or a two-piece set's ring with its own effect
# that every class wants), which is named in the reason. Four-piece class sets (a weapon, an
# ability, an armour and a ring, with a set proc) climb with their home's danger; two-piece sets
# (any one armour and the ring) are cheaper, plain stat bonuses most of all.
SETS = {
    # 4-piece class sets: (category, target mean h, why)
    "the-black-plague": ("Rare", 60, "four-piece set from a danger 4 dungeon: the first set a class can finish"),
    "the-hollow-coven": ("Rare", 90, "four-piece set, homes at danger 6 and 9"),
    "the-iron-legion": ("Rare", 100, "four-piece set, homes at danger 7-8"),
    "the-silent-moon": ("Rare", 100, "four-piece set, danger 8"),
    "the-exiled-shogun": ("Rare", 100, "four-piece set, danger 8"),
    "the-last-ballad": ("Rare", 100, "four-piece set with an early home (danger 1) beside its danger 13 one"),
    "the-eternal-bastion": ("Rare", 110, "four-piece set, homes at danger 8-9"),
    "the-ashen-crusade": ("Rare", 120, "four-piece set, danger 9"),
    "the-pale-shepherd": ("Rare", 120, "four-piece set, danger 9"),
    "the-forgotten-saint": ("Rare", 120, "four-piece set, danger 9 (The Overgrown Crypt)"),
    "the-first-wild": ("Exceptional", 160, "four-piece set, danger 11"),
    "the-last-hunt": ("Exceptional", 160, "four-piece set, danger 11"),
    "the-living-storm": ("Exceptional", 180, "four-piece set, danger 12"),
    "the-last-astronomer": ("Exceptional", 180, "four-piece set, danger 12"),
    "the-fallen-king": ("Exceptional", 200, "four-piece set, danger 13"),
    "the-last-lawman": ("Exceptional", 220, "four-piece set, danger 14 (coat also at 9)"),
    "the-black-division": ("Exceptional", 250, "four-piece set, danger 15 (also danger 7-8 homes)"),
    "the-timekeeper": ("Exceptional", 280, "four-piece set, danger 16 (weapon and ring also at 9)"),
    "the-otherworldly-pact": ("Exceptional", 320, "four-piece set, danger 17"),
    "the-unseen": ("Mega-rare", 450, "four-piece set, danger 18"),
    # 2-piece sets (armour of the wearer's type + the ring)
    "survivor": ("Accessible", 15, "two-piece plain stat bonus (+VIT/HP), danger 4"),
    "iron-vanguard": ("Accessible", 15, "two-piece plain stat bonus (+DEF/HP), danger 4"),
    "alchemist": ("Uncommon", 30, "two-piece +15% potion power, danger 6"),
    "revenant": ("Uncommon", 40, "two-piece on-kill hex, danger 5"),
    "nullguard": ("Uncommon", 40, "two-piece 15% status resist, danger 3"),
    "bloodbound": ("Uncommon", 50, "two-piece on-kill proc, danger 8"),
    "mechanist": ("Uncommon", 50, "two-piece turret proc, danger 8"),
    "wild-hunt": ("Uncommon", 50, "two-piece +DEX/ATT and weapon damage, danger 9"),
    "astral-conductor": ("Uncommon", 50, "two-piece echo proc, danger 12"),
    "prospector": ("Rare", 60, "two-piece +15% gathering yield: touches resource supply, so kept Rare"),
    "soulbound": ("Rare", 60, "two-piece wisp proc, danger 17"),
    "riftwalker": ("Exceptional", 250, "two-piece set from Convergence (danger 20)"),
}
# Pieces judged apart from their set's category (with why), and pieces in no set.
PIECES = {
    # Set pieces that differ, with the reason
    "wand-covenant": ("Mega-rare", 450, "power-10 wand in a power-8 set: the strongest wand, many classes"),
    "dagger-silence": ("Mega-rare", 600, "power-10 dagger: the set's centre and one of the strongest daggers"),
    "ring-heart-of-the-mountain": ("Uncommon", 40, "Iron Vanguard ring is also a general stat ring with danger 8 homes"),
    "ring-ring-of-equilibrium": ("Mega-rare", 500, "Alchemist ring with its own equalize effect every class can use"),
    "ring-black-sun": ("Exceptional", 300, "Revenant ring with its own effect, from Convergence"),
    "ring-nullstone": ("Exceptional", 300, "Nullguard ring: 40% status resist on its own, from Convergence"),
    "ring-echo-chamber": ("Exceptional", 300, "Mechanist ring with its own effect, from Convergence"),
    "ring-bloodstone": ("Rare", 80, "Bloodbound ring with its own effect"),
    "ring-ring-of-the-hunt": ("Rare", 80, "Wild Hunt ring with its own effect"),
    "ring-endless-circuit": ("Rare", 100, "Astral Conductor ring with its own effect"),
    "ring-ring-of-the-familiar": ("Exceptional", 200, "Soulbound ring: +20% summon power on its own"),
    "ring-riftwalker": ("Mega-rare", 500, "Riftwalker ring with its own effect, Convergence"),
    "ring-last-breath": ("Uncommon", 25, "Survivor ring with its own effect"),
    # Weapons in no set
    "greatsword-realitybreaker": ("Mythical", 2000, "power-10 greatsword with its own effect, Convergence"),
    "greatsword-riftreaver": ("Mythical", 1500, "power-9 (+315%) greatsword for four classes, Convergence's Architect"),
    "sword-crownbreaker": ("Mega-rare", 400, "power-9 sword for four classes, danger 8"),
    "rifle-worldsplitter": ("Mega-rare", 400, "power-9 rifle for two classes, danger 8"),
    "bow-shattered-sky": ("Mega-rare", 450, "power-9 bow, danger 9"),
    "pistol-paradox": ("Mega-rare", 500, "power-9 pistol, danger 16"),
    "wand-wand-of-the-last-word": ("Mega-rare", 700, "power-9 wand for seven classes, danger 19"),
    "dagger-riftfang": ("Mega-rare", 700, "power-9 dagger for four classes"),
    "katana-thousand-cuts": ("Mega-rare", 700, "power-9 katana for three classes"),
    "crossbow-voidstring": ("Mega-rare", 700, "power-9 crossbow for three classes"),
    "staff-staff-of-the-shattered-veil": ("Mega-rare", 700, "power-9 staff for seven classes: the most contested"),
    "staff-event-horizon": ("Exceptional", 250, "power-8 staff with its own effect, danger 12"),
    # Armour in no set
    "robe-mantle-of-the-first-mage": ("Exceptional", 250, "caster robe with 15% mana refund, seven classes"),
    "plate-riftforged-plate": ("Exceptional", 200, "plate with its own effect, danger 8"),
    "leather-wanderer-s-shroud": ("Rare", 100, "leather with its own effect from the first dungeon"),
    "robe-mantle-of-creation": ("Mega-rare", 600, "robe with its own effect, Convergence"),
    # Abilities with their own effect (one class each unless said)
    "poison-vial-of-black-rot": ("Rare", 120, "signature ability, danger 4"),
    "spellbook-the-living-tome": ("Exceptional", 160, "signature ability, danger 6"),
    "prism-the-liar-s-facet": ("Exceptional", 160, "signature ability, danger 6"),
    "helm-crown-of-the-unbowed": ("Exceptional", 180, "signature ability, danger 8"),
    "shield-disc-of-ra": ("Exceptional", 200, "signature ability, danger 9"),
    "quiver-quiver-of-falling-stars": ("Exceptional", 200, "signature ability, danger 9"),
    "scepter-skybreaker": ("Exceptional", 200, "signature ability, danger 9"),
    "charm-heart-of-the-elder-oak": ("Exceptional", 200, "signature ability, danger 9"),
    "skull-budas-blessing": ("Exceptional", 200, "lifesteal skull for two classes"),
    "shuriken-star-of-the-rift": ("Exceptional", 200, "Ninja-only proc"),
    "lute-lyre-of-legends": ("Exceptional", 200, "Bard-only proc"),
    "sheath-sheath-of-the-empty-hand": ("Exceptional", 200, "Samurai execute and crit"),
    "mace-the-shepherd-s-bell": ("Exceptional", 250, "Summoner +25% summon power"),
    "speedloader-hand-of-fate": ("Exceptional", 250, "signature ability, danger 14"),
    "relic-heart-of-the-incursion": ("Exceptional", 250, "signature ability, danger 15"),
    "poison-widow-s-tear": ("Exceptional", 300, "signature ability, danger 18"),
    "grenade-singularity": ("Exceptional", 340, "signature ability, danger 19"),
    "cloak-mantle-of-nobody": ("Exceptional", 340, "signature ability, danger 19"),
    "tome-book-of-unwritten-names": ("Exceptional", 340, "signature ability, danger 19"),
    "orb-eye-of-nowhere": ("Exceptional", 340, "signature ability, danger 19"),
    "orb-the-origin": ("Mega-rare", 800, "power-8 orb with its own effect, Convergence"),
    # Rings in no set
    "ring-band-of-the-berserker": ("Rare", 100, "plain stat ring, danger 8"),
    "ring-ring-of-the-colossus": ("Rare", 100, "plain stat ring, danger 8"),
    "ring-glass-halo": ("Rare", 100, "plain stat ring, danger 9"),
    "ring-soulstone": ("Rare", 100, "plain stat ring, danger 9"),
    "ring-broken-compass": ("Rare", 120, "ring with its own effect from the first dungeon"),
    "ring-crown-of-thorns": ("Exceptional", 160, "ring with its own effect, danger 9"),
    "ring-twin-soul": ("Exceptional", 160, "ring with its own effect, danger 9"),
    "ring-unbroken-promise": ("Exceptional", 160, "ring with its own effect, danger 9"),
    "ring-architect-s-seal": ("Mega-rare", 700, "ring with its own effect, Convergence"),
}
# Homes for the 49 pieces that had none (event pool only): (dungeon, from enemy or None).
NEW_HOMES = {
    "robe-mantle-of-the-first-mage": ("dead-observatory", None), "skull-budas-blessing": ("overgrown-crypt", None),
    "shuriken-star-of-the-rift": ("riftbloom-hollow", None), "lute-lyre-of-legends": ("crownless-keep", None),
    "mace-the-shepherd-s-bell": ("hollow-prison", None), "sheath-sheath-of-the-empty-hand": ("crimson-monastery", None),
    "ring-ring-of-equilibrium": ("witchmire", "mother-malice"), "greatsword-riftreaver": ("convergence", "the-architect"),
    "dagger-riftfang": ("reflection", None), "katana-thousand-cuts": ("broken-hour", None), "crossbow-voidstring": ("uncreation", None),
    "staff-staff-of-the-shattered-veil": ("hollow-prison", "the-gatekeeper"),
    "wand-benediction": ("overgrown-crypt", None), "tome-testament-of-grace": ("overgrown-crypt", None),
    "robe-saint-s-vestments": ("overgrown-crypt", None), "ring-halo-of-mercy": ("overgrown-crypt", "sir-mordrake"),
    "plate-legionnaire-plate": ("dread-court", None), "staff-shepherd-s-crook": ("rimefathers-hall", None),
    "skull-skull-of-the-nameless": ("rimefathers-hall", None), "ring-soulkeeper-s-band": ("rimefathers-hall", "rimefather-enthroned"),
    "quiver-endless-quiver": ("primordial-grove", None), "leather-stalker-s-hide": ("primordial-grove", None),
    "sword-oathkeeper": ("prime-foundry", None), "ring-guardian-s-signet": ("prime-foundry", "the-overseer"),
    "relic-seal-of-redemption": ("the-broken-vow", None), "ring-ring-of-faith": ("the-broken-vow", "vaela-unwed"),
    "plate-prospector-plate": ("goblin-warren", None), "robe-prospector-vestment": ("goblin-warren", None),
    "leather-prospector-garb": ("goblin-warren", None), "ring-ring-of-the-wanderer": ("goblin-warren", "orc-warlord"),
    "plate-survivor-plate": ("quarantine-sector", None), "robe-survivor-vestment": ("quarantine-sector", None),
    "plate-iron-vanguard-plate": ("renegade-keep", None), "robe-iron-vanguard-vestment": ("renegade-keep", None),
    "leather-iron-vanguard-garb": ("renegade-keep", None),
    "plate-alchemist-plate": ("witchmire", None), "robe-alchemist-vestment": ("witchmire", None), "leather-alchemist-garb": ("witchmire", None),
    "plate-revenant-plate": ("demon-pit", None), "robe-revenant-vestment": ("demon-pit", None), "leather-revenant-garb": ("demon-pit", None),
    "plate-nullguard-plate": ("orc-stronghold", None), "robe-nullguard-vestment": ("orc-stronghold", None), "leather-nullguard-garb": ("orc-stronghold", None),
    "plate-astral-conductor-plate": ("dead-observatory", None), "leather-astral-conductor-garb": ("dead-observatory", None),
    "plate-soulbound-plate": ("hollow-prison", None), "robe-soulbound-vestment": ("hollow-prison", None), "leather-soulbound-garb": ("hollow-prison", None),
}


def load():
    w = json.load(open(V.LOTL / "content/world.json"))
    items = {x["key"]: x for x in json.load(open(V.LOTL / "content/items.json"))["items"]}
    for d in w["dungeons"]:
        _DANGER[d["id"]] = d.get("danger") or d.get("tier") or 0
        NAMES[d["id"]] = d.get("name") or d["id"].replace("-", " ").title()
    sets = {}
    for s in w["sets"]:
        if not s["id"].startswith("effect-"):
            for p in s["pieces"]:
                sets.setdefault(p, s)
    effects = {s["pieces"][0] for s in w["sets"] if s["id"].startswith("effect-")}
    homes = defaultdict(list)  # key -> [(dungeon, from, per_1000 live)]
    for d in w["dungeons"]:
        for l in d.get("loot", []):
            if "item" in l:
                homes[l["item"]].append((d["id"], l.get("from"), l.get("per_1000", 0)))
    ut = sorted((k for k, x in items.items() if x.get("class") == "untiered" and not x.get("retired") and x.get("slot") in ("weapon", "armor", "ability", "ring")),
                key=lambda k: items[k]["def"])
    return w, items, sets, effects, homes, ut


def category(key, sets):
    if key in PIECES:
        return PIECES[key]
    s = sets.get(key)
    if s and s["id"] in SETS:
        return SETS[s["id"]]
    raise KeyError(f"no category for {key}")


def per_clear(per_1000):
    return per_1000 / 1000 / UT_ROW_DIV


def rate_h(per_1000, home, party=1):
    c = clears(home, party)
    return None if not c else per_clear(per_1000) * c * GROUP_READY


def solve(target_h, home):
    """per_1000 at the primary home for a mean of `target_h` hours (organised four)."""
    return max(1, min(1000, round(UT_ROW_DIV * 1000 / (target_h * clears(home) * GROUP_READY))))


def q(mean):
    """mean, median, p90, p99 of an exponential with this mean."""
    return mean, mean * math.log(2), mean * math.log(10), mean * math.log(100)


def plan(w, items, sets, effects, homes, ut):
    """Every piece: category, target, its rows (dungeon, from, live per_1000, candidate per_1000)."""
    out = []
    for key in ut:
        cat, target, why = category(key, sets)
        lo, hi = CATEGORIES[cat]
        assert lo <= target <= hi + (1000 if cat == "Mythical" else 0), (key, cat, target)
        rows = list(homes.get(key, []))
        new = not rows
        if new:
            h, frm = NEW_HOMES[key]
            rows = [(h, frm, 0)]
        # The primary home sets the target: the highest-danger home (where the design belongs);
        # other homes keep their live ratio to it.
        prim = max(rows, key=lambda r: (danger_of(r[0]), r[2]))
        p = solve(target, prim[0])
        cand = []
        for h, frm, live in rows:
            c = p if (h, frm) == (prim[0], prim[1]) or new else max(1, round(p * live / prim[2]))
            cand.append((h, frm, live, c))
        out.append({"key": key, "cat": cat, "target": target, "why": why, "rows": cand, "new": new, "primary": prim[0]})
    return out


def write_content(pl):
    """Set `homes_per_1000` on every Untiered row in world.json, and add the new homes with
    `per_1000` 0 (they roll only with `--ut-homes`). A text edit, so the file keeps its layout;
    the result is checked against the same change made on the parsed file."""
    import re
    path = V.LOTL / "content/world.json"
    text = path.read_text()
    want = json.load(open(path))
    by = {p["key"]: p for p in pl}

    def cand(d, l):
        p = by.get(l.get("item"))
        if p:
            for h, frm, live, c in p["rows"]:
                if h == d and frm == l.get("from"):
                    return c
        return None

    adds = defaultdict(list)
    for p in pl:
        if p["new"]:
            for h, frm, live, c in p["rows"]:
                row = {"item": p["key"]}
                if frm:
                    row["from"] = frm
                row["per_1000"] = 0
                row["homes_per_1000"] = c
                adds[h].append(row)
    for d in want["dungeons"]:
        for l in d.get("loot", []):
            c = cand(d["id"], l)
            if c is not None:
                l["homes_per_1000"] = c
        d.setdefault("loot", []) if adds[d["id"]] else None
        d.get("loot", []).extend(r for r in adds[d["id"]] if not any(x.get("item") == r["item"] for x in d.get("loot", [])))
        assert len(d.get("loot", [])) <= 24, d["id"]
    # Dungeon spans in the text, in file order.
    base = text.index('"dungeons"')
    ids = [d["id"] for d in want["dungeons"]]
    starts = []
    at = base
    for i in ids:
        at = text.index(f'"id": "{i}"', at)
        starts.append(at)
    stop = text.index('"pois"', starts[-1]) if '"pois"' in text[starts[-1]:] else len(text)
    pieces, last = [], 0
    for n, i in enumerate(ids):
        a, b = starts[n], starts[n + 1] if n + 1 < len(ids) else stop
        span = text[a:b]

        def fix(m):
            o = json.loads(m.group(0))
            c = cand(i, o)
            if c is None or "homes_per_1000" in o:
                return m.group(0)
            o["homes_per_1000"] = c
            return json.dumps(o, ensure_ascii=False)
        span = re.sub(r'\{"item": [^{}]*\}', fix, span)
        new = [r for r in adds[i] if f'"item": "{r["item"]}"' not in span]
        if new:
            rows = ",\n".join("        " + json.dumps(r, ensure_ascii=False) for r in new)
            if '"loot": [' in span:
                k = span.index('"loot": [')
                close = span.index("\n      ]", k)
                span = span[:close] + ",\n" + rows + span[close:]
            else:
                k = span.index("\n", span.index(f'"id": "{i}"'))
                span = span[:k + 1] + '      "loot": [\n' + rows + "\n      ],\n" + span[k + 1:]
        pieces.append(text[last:a] + span)
        last = b
    out = "".join(pieces) + text[last:]
    assert json.loads(out) == want, "text edit and parsed edit differ"
    path.write_text(out)


def set_times(pl, sets, items, rng, n=4000):
    """Complete-set acquisition by Monte Carlo (organised four), per set and armour type."""
    by = {p["key"]: p for p in pl}
    rows_at = defaultdict(list)  # dungeon -> [(key, per clear)]
    for p in pl:
        for h, frm, live, c in p["rows"]:
            rows_at[h].append((p["key"], per_clear(c)))
    out = []
    done = set()
    for key, s in sets.items():
        if s["id"] in done or s["id"] not in SETS and not any(pk in by for pk in s["pieces"]):
            continue
        done.add(s["id"])
        pieces = [pk for pk in s["pieces"] if pk in by]
        if len(pieces) != len(s["pieces"]):
            continue  # a set with tiered pieces: not an Untiered set
        two = s["bonuses"][0]["pieces"] == 2 and len(s["bonuses"]) == 1
        variants = [[a, r] for a in pieces if items[a]["slot"] == "armor" for r in pieces if items[r]["slot"] == "ring"] if two else [pieces]
        for need in variants:
            hours, dups = [], []
            for _ in range(n):
                have, t, dup = set(), 0.0, 0.0
                while len(have) < len(need):
                    missing = [k for k in need if k not in have]
                    # Farm the home holding the most missing pieces (ties: the faster one).
                    homes = Counter(h for k in missing for h, _, _, _ in by[k]["rows"])
                    h = max(homes, key=lambda x: (homes[x], clears(x)))
                    here = {k: pc for k, pc in rows_at[h] if k in need}
                    # Clears until each piece first drops here (geometric), farming until every
                    # missing piece with a row here has dropped; the rest come along if lucky.
                    first = {k: math.ceil(math.log(1 - rng.random()) / math.log(1 - pc)) for k, pc in here.items()}
                    n_clears = max(first[k] for k in missing if k in first)
                    t += n_clears / (clears(h) * GROUP_READY)
                    for k, g in first.items():
                        if g <= n_clears:
                            dup += (n_clears - g) * here[k] + (1 if k in have else 0) * 0
                            have.add(k)
                hours.append(t)
                dups.append(dup)
            hours.sort()
            label = s["name"] + (f" ({items[need[0]]['family']})" if two else "")
            out.append({"set": label, "pieces": " + ".join(items[k]["name"] for k in need), "category_of_pieces": "/".join(sorted({by[k]["cat"] for k in need})),
                        "mean_h": round(sum(hours) / n), "median_h": round(hours[n // 2]), "p90_h": round(hours[int(n * .9)]), "p99_h": round(hours[int(n * .99)]),
                        "duplicate_drops_mean": round(sum(dups) / n, 1), "homes": " ".join(sorted({by[k]["primary"] for k in need}))})
    return out


def blueprints(w, pl):
    """SB-04: the forge plan is the other way to an Untiered piece. Under `--ut-rare` a blueprint
    uses up one plan copy, and plan rows roll UT_PLAN_DIV (20) times less often, so the plan wait
    is the blueprint's time (bars and essence come on top). It must not beat the drop's category
    time, or the plan would undercut the category."""
    prow = defaultdict(list)
    for d in w["dungeons"]:
        for l in d.get("loot", []):
            k = l.get("item", "")
            if k.startswith("plan-forge-plan-"):
                prow[int(k.rsplit("-", 1)[1]) - 1].append((d["id"], l["per_1000"]))
    by = {p["key"]: p for p in pl}
    out = []
    for i, b in enumerate(w["blueprints"]):
        p = by.get(b["item"])
        lam = sum(per / 1000 / UT_PLAN_DIV * (clears(h) or 0) * GROUP_READY for h, per in prow.get(i, []))
        wait = 1 / lam if lam else None
        out.append({"blueprint": i, "item": b["item"], "category": p["cat"] if p else "", "target_mean_h": p["target"] if p else "",
                    "plan_rows": " ".join(f"{h}:{per}" for h, per in prow.get(i, [])), "plan_wait_mean_h_four": round(wait) if wait else "no plan drops",
                    "plan_over_target": round(wait / p["target"], 2) if wait and p else "",
                    "makes": "the base copy (no rarity roll); Legendary/Divine still need the forge and its catalysts"})
    return out


def build(out, write=False):
    out = pathlib.Path(out)
    out.mkdir(parents=True, exist_ok=True)
    w, items, sets, effects, homes, ut = load()
    pl = plan(w, items, sets, effects, homes, ut)
    rows = []
    for p in pl:
        x = items[p["key"]]
        lam4 = sum(rate_h(c, h) for h, _, _, c in p["rows"] if h == p["primary"])
        lam8 = sum(rate_h(c, h, 2) or 0 for h, _, _, c in p["rows"] if h == p["primary"])
        lam1 = sum(rate_h(c, h, 0) or 0 for h, _, _, c in p["rows"] if h == p["primary"])
        live = sum(rate_h(l, h) for h, _, l, _ in p["rows"] if h == p["primary"] and l)
        r = {"def_id": x["def"], "key": p["key"], "name": x["name"], "slot": x["slot"], "family": x.get("family", ""), "power": x.get("power", ""),
             "set": sets[p["key"]]["name"] if p["key"] in sets else "", "own_effect": "yes" if p["key"] in effects else "",
             "category": p["cat"], "target_mean_h": p["target"],
             "home": NAMES.get(p["primary"], p["primary"]), "home_id": p["primary"], "danger": danger_of(p["primary"]),
             "new_home": "yes" if p["new"] else "",
             "rows": " ".join(f"{h}{'/' + f if f else ''}:{l}->{c}" for h, f, l, c in p["rows"]),
             "live_rare_mean_h": round(1 / live) if live else "event pool only"}
        for name, share in (("Rare", 1.0), ("Legendary", Q_LEG), ("Divine", Q_DIV)):
            m, md, p90, p99 = q(1 / (lam4 * share))
            r[f"{name}_mean_h"], r[f"{name}_median_h"], r[f"{name}_p90_h"], r[f"{name}_p99_h"] = round(m), round(md), round(p90), round(p99)
        r["Rare_mean_h_eight"] = round(1 / lam8) if lam8 else ""
        r["Rare_mean_h_solo"] = round(1 / lam1) if lam1 else "not soloable (measured)"
        r["reason"] = p["why"]
        rows.append(r)
    with open(out / "sb01_ut_categories.csv", "w", newline="") as f:
        wr = csv.DictWriter(f, fieldnames=list(rows[0].keys()))
        wr.writeheader()
        wr.writerows(rows)
    sets_out = set_times(pl, sets, items, random.Random(0x5E7))
    with open(out / "sb01_complete_sets.csv", "w", newline="") as f:
        wr = csv.DictWriter(f, fieldnames=list(sets_out[0].keys()))
        wr.writeheader()
        wr.writerows(sets_out)
    bps = blueprints(w, pl)
    with open(out / "sb04_blueprints.csv", "w", newline="") as f:
        wr = csv.DictWriter(f, fieldnames=list(bps[0].keys()))
        wr.writeheader()
        wr.writerows(bps)
    if write:
        write_content(pl)
    return rows, sets_out, pl


def extra_sources(csv_path):
    """The candidate rows as register entries for valuation.py and acquisition.py:
    def_id -> [(kind, place, chance, unit)], scaled so their 9-clears-an-hour formula gives this
    tool's measured clear rate and group overhead. They replace the item's live dungeon rows."""
    if not NAMES:
        load()
    out = {}
    for r in csv.DictReader(open(csv_path)):
        for part in r["rows"].split():
            where, val = part.split(":")
            h = where.split("/")[0]
            c = int(val.split("->")[1])
            eff = c / 1000 * (clears(h) or 0) * GROUP_READY / V.CONFIG["clears_h"]
            out.setdefault(int(r["def_id"]), []).append(("dungeon table", f"candidate row in {NAMES.get(h, h)}", eff, "per kill (one a run)"))
    return out


def test():
    w, items, sets, effects, homes, ut = load()
    assert len(ut) == 174, len(ut)
    pl = plan(w, items, sets, effects, homes, ut)
    assert len({p["key"] for p in pl}) == 174
    for p in pl:
        lam = sum(rate_h(c, h) for h, _, _, c in p["rows"] if h == p["primary"])
        lo, hi = CATEGORIES[p["cat"]]
        assert lo * 0.85 <= 1 / lam <= hi * 1.35 + (2000 if p["cat"] == "Mythical" else 0), (p["key"], p["cat"], 1 / lam)
    # Pieces of one set share a category unless named in PIECES.
    for s in {s["id"]: s for s in sets.values()}.values():
        cats = {category(k, sets)[0] for k in s["pieces"] if k in ut and k not in PIECES}
        assert len(cats) <= 1, (s["id"], cats)
    # SB-04: no plan is a faster way to a piece than its category time.
    for b in blueprints(w, pl):
        assert isinstance(b["plan_over_target"], float) and b["plan_over_target"] >= 1.0, b
    print("ut_sources: self-test passed")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=str(V.LOTL / "target" / "ut-sources"))
    ap.add_argument("--write-content", action="store_true")
    ap.add_argument("--test", action="store_true")
    a = ap.parse_args()
    if a.test:
        return test()
    rows, sets_out, pl = build(a.out, a.write_content)
    print(Counter(r["category"] for r in rows))
    for s in sets_out:
        print(s)


if __name__ == "__main__":
    main()
