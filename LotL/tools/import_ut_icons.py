#!/usr/bin/env python3
"""Own pictures for every Untiered item that still shows its family's `<Family>/UT` picture,
and for the forge plan and the Potion of Recall (FX-014). Austin, 2026-12-16: pick art that
has not been used yet; he swaps any he dislikes later in the item viewer.

Each family has a list of candidate icons (craftpix packs from the 2d-art repo, Craftpix
licence), in preference order. An item takes the first candidate that is not already in the
icon atlas (compared picture by picture) and not taken by an earlier item. Keys are
`def/<items.json key>`, as in tools/import_unique_icons.py; the plan and recall keep their keys.
Sources are copied to art-src/icons/ut/<pack>/ so the atlas can be rebuilt without 2d-art.

    python3 tools/import_ut_icons.py --icons DIR   (DIR: the craftpix zips from 2d-art, unpacked
                                                    one folder per zip)
    python3 tools/import_ut_icons.py --icons DIR --repick def/a,def/b   (choose again)
    python3 tools/import_ut_icons.py               (rebuild from art-src/icons/ut and PICKED)
"""
import json
import re
import shutil
import sys
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
ITEMS = ROOT / "content" / "sprites" / "items"
SRC = ROOT / "art-src" / "icons" / "ut"
PICKED = SRC / "picked.json"

PACK = {
    "339915": "craftpix-net-339915-100-pixel-art-armor-icons",
    "566763": "craftpix-net-566763-medieval-clothing-icons-pixel-art",
    "856004": "craftpix-net-856004-100-rpg-armor-icons-pixel-art",
    "553509": "craftpix-net-553509-100-pixel-art-armor-icons-pack-6",
    "872304": "craftpix-net-872304-magic-wand-and-book-icon-pack",
    "666382": "craftpix-net-666382-staff-pixel-art-rpg-icons",
    "572657": "craftpix-net-572657-magic-artifacts-pixel-art-icons",
    "463078": "craftpix-net-463078-sword-rpg-icons-pixel-art",
    "409789": "craftpix-net-409789-dagger-icons-pixel-art",
    "996288": "craftpix-net-996288-free-bow-and-crossbow-pixel-art-icons",
    "637065": "craftpix-net-637065-skull-and-bone-pixel-art-icons",
    "523267": "craftpix-net-523267-medieval-weapons-pixel-art-32x32-icon-pack",
    "159039": "craftpix-net-159039-free-pirate-stuff-pixel-art-icons",
    "528631": "craftpix-net-528631-shield-rpg-icons-32x32-pixel-art",
    "912769": "craftpix-net-912769-arrow-and-bolt-icons-pixel-art",
    "979843": "craftpix-net-979843-the-exotic-weapon-icons-32x32-pixel-art",
    "177937": "craftpix-net-177937-fantasy-rpg-pixel-musical-instrument-32x32-icons",
    "441387": "craftpix-net-441387-cloak-and-belt-pixel-art-32x32-icon-pack",
    "361566": "craftpix-net-361566-helmet-pixel-art-game-icons",
    "652520": "craftpix-net-652520-potion-icons-pixel-art-pack",
    "754441": "craftpix-754441-magic-gems-pixel-art-icons",
    "368239": "craftpix-net-368239-mace-pixel-art-game-icons",
    "539335": "craftpix-net-539335-ring-earring-and-amulet-pixel-art-icons",
    "675655": "craftpix-net-675655-scroll-pixel-art-icons",
    "198003": "craftpix-net-198003-magic-books-pixel-art-icons-pack",
    "901759": "craftpix-net-901759-pixel-art-knight-armor-32x32-icons",
    "316145": "craftpix-net-316145-cuirass-rpg-pixel-art-icons",
    "mystic": "mystic",
    # Already the source of the tier gun icons; no licence file in the zip (Austin's collection).
    "guns": "free-guns-pixel-art",
    "128598": "craftpix-net-128598-free-magic-potions-pixel-art-icons",
    # Made here from pack icons (tools/make_sheath_icons.py); --icons DIR must hold a copy.
    "derived": "derived",
}
R = lambda a, b: list(range(a, b + 1))
# The clothing armour pack's jerkins and tunics (no trousers, hoods or boots).
LEATHER = [10, 11, 12, 13, 15, 17, 19, 40, 41, 42, 43, 44, 45, 47, 48, 49, 70, 71, 72, 73, 75, 77, 78, 79]
# Family -> [(pack, [index in the pack's sorted file list])], chosen by eye from contact sheets.
FAMILY = {
    # Body armour: chest pieces only, of the right kind (Austin 2026-12-16: a skirt is not a
    # robe). Robes are the cuirass pack's long robes, then the same robes recoloured ((index,
    # hue turn in degrees)); Austin allows recolours.
    # Leather: jerkins, tunics and hide vests (the clothing armour pack), never metal or robes.
    "Leather": [("339915", LEATHER), ("553509", [50, 51, 52, 53]), ("856004", [10, 11]),
                ("339915", [(i, h) for h in (30, 330, 200) for i in LEATHER])],
    "Robe": [("316145", [0, 4, 8, 9, 10, 11, 18, 19, 28]
                        + [(i, h) for h in (120, 240, 60, 180, 300) for i in (8, 9, 10, 11, 18, 19, 28, 0, 4)])],
    # Plate: metal breastplates only (no scale, leather straps or full figures).
    "Plate": [("316145", [2, 3, 12, 13, 14, 21, 29, 30, 31, 33, 34, 37, 44, 45]), ("553509", R(11, 19)),
              ("856004", [(i, "steel") for i in (18, 19, 60, 61, 63, 64, 65, 66, 67, 68, 69)]),
              ("316145", [(i, h) for h in (60, 180, 300) for i in (14, 33, 37, 44, 45, 3, 21)]), ("856004", [(i, h) for h in (60, 180, 300) for i in (64, 69, 61, 68)])],
    "Wand": [("872304", [12, 0, 32, 33, 14, 17, 21, 26, 31, 36, 38, 4, 22, 24, 34] + R(0, 49))],
    "Staff": [("666382", R(0, 155))],
    "Scepter": [("572657", [29, 31, 32, 30, 36]), ("666382", R(100, 155))],
    "Sword": [("463078", R(0, 155))],
    "Greatsword": [("463078", list(range(155, -1, -1)))],
    "Dagger": [("409789", R(0, 95))],
    "Bow": [("996288", R(0, 39))],
    "Crossbow": [("996288", R(40, 77))],
    "Skull": [("637065", [1, 2, 5, 6, 7, 8, 10, 11, 25, 26, 27, 31, 33])],
    "Katana": [("523267", R(50, 56))],
    # No pack has a scabbard: katanas with the blade sheathed (tools/make_sheath_icons.py).
    "Sheath": [("derived", ["sheath-0.png", "sheath-1.png", "sheath-2.png"])],
    # Long guns that stand out on a dark slot (wood or olive, not the black ones).
    "Rifle": [("guns", ["Sniper-rifle-1.png", "Sniper-rifle-3.png", "Assaut-rifle-2.png", "Assaut-rifle-1.png", "Sniper-rifle-1-scoped.png", "Sniper-rifle-3-scoped.png"])],
    # Plain finger rings only (REV-056: not the zigzag band, the loaf-shaped bands or skull rings).
    # Plain finger rings only (REV-056: no zigzag, open coil, loaf-shaped or skull bands), then
    # gem rings recoloured.
    "Ring": [("539335", [0, 5, 9, 12, 15, 16, 20, 22, 24, 25, 26, 27, 29, 30, 33, 34, 35, 37]
                        + [(i, h) for h in (120, 240) for i in (20, 24, 25, 26, 27, 30, 33, 34, 22, 12, 16)])],
    "Pistol": [("159039", [33, 36, 44]), ("guns", ["Pistol-3.png", "Pistol-4.png"])],
    "Relic": [("572657", [33, 40, 15, 18, 45, 14, 35])],
    "Shield": [("528631", [27, 29, 24, 19] + R(0, 99))],
    "Grenade": [("159039", [40, 29])],
    # Real quivers (Mystic RPG icon pack, store licence), then arrows.
    "Quiver": [("mystic", ["Quiver_0.png", "Quiver_1.png", "Quiver_2.png", "Quiver_3.png", "Quiver_4.png", "Quiver_5.png"]), ("912769", [8, 24, 57, 36, 74, 11, 2, 51])],
    # Rounds, not shot piles: the pirate pack's balls read as gold coins (REV-051).
    "Speedloader": [("guns", ["AmoB1.png", "AmoB2.png", "Amo7.png", "Amo8.png", "Amo4.png"])],
    "Spellbook": [("872304", [50, 51, 52, 53, 55, 57, 58, 59] + R(50, 79)), ("198003", R(0, 95))],
    "Tome": [("872304", [65, 66, 67, 68, 69, 70, 71, 74, 75, 76])],
    # Throwing stars: the pack has one, so the rest are it recoloured (REV-056: not the thorns).
    "Shuriken": [("979843", [8, (8, "gold"), (8, "violet")])],
    "Lute": [("177937", [11, 12, 13, 14, 15, 56, 57, 58, 59, 60])],
    "Cloak": [("441387", R(50, 99))],
    "Helm": [("361566", [46, 15, 35, 23, 14, 39, 40, 45])],
    "Poison": [("652520", R(0, 95))],
    "Orb": [("572657", [0, 1, 5, 9, 11, 4, 6, 10])],
    "Prism": [("754441", [26, 25, 24, 1, 7, 32, 12, 18, 36, 42])],
    "Mace": [("368239", [52, 13, 36, 55, 22, 57])],
    "Charm": [("539335", R(40, 99))],
}
# Not Untiered items: the forge plan and the Potion of Recall were drawn in code (make_plan.py).
EXTRA = [("plan", [("675655", [27, 7, 26])]), ("recall", [("128598", [28, 27, 29])])]


def files(folder):
    fs = [p for p in Path(folder).rglob("*.png") if not ({"Background", "PSD", "__MACOSX"} & set(p.parts)) and "COUPON" not in p.name]
    key = lambda p: [int(x) if x.isdigit() else x for x in re.split(r"(\d+)", p.name)]
    return sorted(fs, key=key)


# Named recolours: each channel as a percentage of the pixel's brightness.
TINT = {"steel": (78, 86, 102), "gold": (110, 88, 40), "violet": (80, 55, 115)}


def load(path, hue=0):
    """A picture, its colours turned round the hue wheel by `hue` degrees (0: as drawn), or with
    hue "steel" made cool grey metal (the RPG armour pack draws its plate in beige)."""
    img = Image.open(path).convert("RGBA")
    if hue in TINT:
        a = img.getchannel("A")
        v = img.convert("RGB").convert("HSV").getchannel("V")
        img = Image.merge("RGB", tuple(v.point(lambda x, m=m: min(255, x * m // 100)) for m in TINT[hue]))
        img.putalpha(a)
    elif hue:
        a = img.getchannel("A")
        h, sat, v = img.convert("RGB").convert("HSV").split()
        h = h.point(lambda x: (x + hue * 256 // 360) % 256)
        img = Image.merge("HSV", (h, sat, v)).convert("RGB")
        img.putalpha(a)
    return img


def cellpic(img, cell):
    img = img.convert("RGBA")
    img = img.crop(img.getbbox())
    if img.width > cell or img.height > cell:
        img.thumbnail((cell, cell), Image.NEAREST)
    out = Image.new("RGBA", (cell, cell), (0, 0, 0, 0))
    out.paste(img, ((cell - img.width) // 2, (cell - img.height) // 2))
    return out


def same(a, b):
    """The same picture: under 10% of the pixels either one draws differ noticeably."""
    pa, pb = a.load(), b.load()
    drawn = differ = 0
    for y in range(a.height):
        for x in range(a.width):
            p, q = pa[x, y], pb[x, y]
            if p[3] < 30 and q[3] < 30:
                continue
            drawn += 1
            if (p[3] < 30) != (q[3] < 30) or max(abs(p[i] - q[i]) for i in range(3)) > 40:
                differ += 1
    return drawn > 0 and differ < drawn * 0.1


def main():
    index = json.load(open(ITEMS / "index.json"))
    cell, cols, icons = index["cell"], index["cols"], index["icons"]
    atlas = Image.open(ITEMS / "icons.png").convert("RGBA")
    picked = json.load(open(PICKED)) if PICKED.exists() else {}
    if "--icons" in sys.argv:
        base = Path(sys.argv[sys.argv.index("--icons") + 1])
        have = [atlas.crop(((i % cols) * cell, (i // cols) * cell, (i % cols + 1) * cell, (i // cols + 1) * cell)) for i in set(icons.values())]
        taken = set(picked.values())
        doc = json.load(open(ROOT / "content" / "items.json"))
        items = doc if isinstance(doc, list) else doc["items"]
        # --repick key,key: choose again for these (their atlas cell is reused).
        repick = set(sys.argv[sys.argv.index("--repick") + 1].split(",")) if "--repick" in sys.argv else set()
        for k in repick:
            picked.pop(k, None)
        wants = [("def/" + x["key"], FAMILY.get(x["family"], [])) for x in items
                 if isinstance(x, dict) and x.get("class") == "untiered" and not x.get("retired") and ("def/" + x["key"] not in icons or "def/" + x["key"] in repick)]
        wants += [(k, c) for k, c in EXTRA]
        lists = {}
        for key, cands in wants:
            if key in picked:
                continue
            for pack, idxs in cands:
                fs = lists.setdefault(pack, files(base / PACK[pack]))
                hit = None
                for i in idxs:
                    hue = 0
                    if isinstance(i, tuple):
                        i, hue = i
                    if isinstance(i, str):
                        i = next((n for n, f in enumerate(fs) if f.name == i), len(fs))
                    if i >= len(fs):
                        continue
                    rel = f"{PACK[pack]}/{fs[i].relative_to(base / PACK[pack]).as_posix()}"
                    if hue:
                        rel = f"{rel}@hue{hue}"
                    if rel in taken:
                        continue
                    pic = cellpic(load(fs[i], hue), cell)
                    if any(same(pic, h) for h in have):
                        continue
                    hit = (rel, fs[i], pic)
                    break
                if hit:
                    rel, path, pic = hit
                    plain = rel.split("@")[0]
                    (SRC / plain).parent.mkdir(parents=True, exist_ok=True)
                    shutil.copy(path, SRC / plain)
                    picked[key] = rel
                    taken.add(rel)
                    have.append(pic)
                    break
            else:
                print(f"  no unused picture for {key}")
        PICKED.parent.mkdir(parents=True, exist_ok=True)
        json.dump(picked, open(PICKED, "w"), indent=1, sort_keys=True)
    nxt = max(icons.values()) + 1
    for key in picked:
        if key not in icons:
            icons[key] = nxt
            nxt += 1
    rows = (max(icons.values()) + cols) // cols
    if rows * cell > atlas.height:
        grown = Image.new("RGBA", (atlas.width, rows * cell), (0, 0, 0, 0))
        grown.paste(atlas, (0, 0))
        atlas = grown
    for key, rel in picked.items():
        i = icons[key]
        plain, _, hue = rel.partition("@hue")
        atlas.paste(cellpic(load(SRC / plain, hue if hue in TINT else int(hue or 0)), cell), ((i % cols) * cell, (i // cols) * cell))
    atlas.save(ITEMS / "icons.png")
    json.dump(index, open(ITEMS / "index.json", "w"), indent=1)
    print(f"{len(picked)} pictures, atlas {atlas.width}x{atlas.height}")


if __name__ == "__main__":
    main()
