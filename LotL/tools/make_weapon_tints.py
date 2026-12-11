#!/usr/bin/env python3
# Usage: python3 tools/make_weapon_tints.py <LotL folder>. Writes fx/<Shot><Palette>.png and
# prints the new shot ids; shots.json and world.json weapon_fx were filled from its plan once.
# Generates tier looks for every weapon family by gradient-mapping each family's own shot.
import json, sys
from PIL import Image
ROOT = sys.argv[1]
PAL = {
    "gold": (0x5A3A00, 0xE0A020, 0xFFF4C0),
    "azure": (0x0A2A6A, 0x3A9AFF, 0xE0F8FF),
    "crimson": (0x5A0A10, 0xE03030, 0xFFD8D0),
    "violet": (0x2A0A5A, 0xA050FF, 0xF0E0FF),
    "emerald": (0x0A4A1A, 0x30D060, 0xE0FFE0),
    "frost": (0x1A4A6A, 0x8AE8FF, 0xFFFFFF),
}
# (family, own shot, [(tiers, palette)])
PLAN = [
    ("Sword", "sword-slash", [((2, 3), "gold"), ((4, 5), "azure"), ((6, 6), "crimson")]),
    ("Baton", "sword-slash", [((2, 3), "emerald"), ((4, 5), "azure"), ((6, 6), "gold")]),
    ("Greatsword", "wand-bolt", [((2, 3), "emerald"), ((4, 5), "azure"), ((6, 6), "crimson")]),
    ("Greatsword", "great-cleave", [((2, 3), "crimson"), ((4, 5), "emerald"), ((6, 6), "frost")]),
    ("Crossbow", "crossbow-bolt", [((2, 3), "gold"), ((4, 5), "emerald"), ((6, 6), "crimson")]),
    ("Bow", "arrow", [((2, 4), "azure")]),
]
def lerp(a, b, t):
    return tuple(int(((a >> s) & 255) * (1 - t) + ((b >> s) & 255) * t) for s in (16, 8, 0))
def gmap(im, pal):
    im = im.convert("RGBA"); px = im.load()
    lo, mid, hi = pal
    for y in range(im.height):
        for x in range(im.width):
            r, g, b, a = px[x, y]
            if a == 0: continue
            l = (0.3 * r + 0.59 * g + 0.11 * b) / 255
            c = lerp(lo, mid, l / 0.8) if l < 0.8 else lerp(mid, hi, (l - 0.8) / 0.2 * 0.7)
            px[x, y] = (*c, a)
    return im
shots = json.load(open(f"{ROOT}/content/shots.json"))
by = {s["id"]: s for s in shots}
rules, new = [], []
for fam, own, bands in PLAN:
    base = by[own]
    for i, (tiers, pal) in enumerate(bands):
        sid = f"{own}-{pal}"
        if sid not in [n["id"] for n in new]:
            fname = "".join(w.title() for w in sid.split("-")) + ".png"
            gmap(Image.open(f"{ROOT}/content/sprites/{base['sprite']['file']}"), PAL[pal]).save(f"{ROOT}/content/sprites/fx/{fname}")
            s = json.loads(json.dumps(base)); s["id"] = sid; s["name"] = f"{base['name']} ({pal})"
            s["color"] = "#%06X" % PAL[pal][1]; s["sprite"]["file"] = f"fx/{fname}"
            new.append(s)
        rules.append((fam, tiers, sid))
print(json.dumps([n["id"] for n in new]))
json.dump({"shots": new, "rules": rules}, open("/tmp/work/tints.json", "w"))
