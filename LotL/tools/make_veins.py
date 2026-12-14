#!/usr/bin/env python3
"""World art for the ore veins and the coal seam: a rock with the vein's ore set into it.

    python tools/make_veins.py

Before this, a vein stood in the world as its inventory icon (a pile of ore). Now each is a
mossy boulder (`art-src/veins/rock.png`: "Rock4_1" of craftpix's free Rocks and Stones
top-down pack, from Austin's 2026-12-14 asset archive) with the ore the vein gives, taken from
the game's own ore icons in `content/sprites/items` (so a vein shows exactly what you mine),
pressed into its top.

Writes content/sprites/props/veins.png (one 64 px frame per node kind: metals 0-6, coal
seam 7; see lw_shared::gather) and its "veins" entry in props/index.json. The fishing spot
keeps its icon. Needs Python 3.9+, Pillow and numpy.
"""

import json
import os

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.join(HERE, "..")
ROCK = os.path.join(ROOT, "art-src", "veins", "rock.png")
ITEMS = os.path.join(ROOT, "content", "sprites", "items")
PROPS = os.path.join(ROOT, "content", "sprites", "props")

# Node kind -> the icon of what it gives: Copper, Iron (the old "ore" material), Silver, Gold,
# Cobalt, Crimsonite, Riftstone, then coal (item::RESOURCE_NAMES order).
ORES = ["res/0", "ore", "res/1", "res/2", "res/3", "res/4", "res/5", "res/6"]
NAMES = ["copper", "iron", "silver", "gold", "cobalt", "crimsonite", "riftstone", "coal"]
CELL = 64
# How big the ore sits on the rock, against its icon size.
ORE_SCALE = 0.7


def icon(sheet, index, key):
    cell, cols = index["cell"], index["cols"]
    i = index["icons"][key]
    im = sheet.crop(((i % cols) * cell, (i // cols) * cell, (i % cols + 1) * cell, (i // cols + 1) * cell))
    return im.crop(im.getbbox())


def main():
    with open(os.path.join(ITEMS, "index.json")) as f:
        index = json.load(f)
    sheet = Image.open(os.path.join(ITEMS, "icons.png")).convert("RGBA")
    rock = Image.open(ROCK).convert("RGBA")
    assert rock.size == (CELL, CELL), rock.size
    strip = Image.new("RGBA", (CELL * len(ORES), CELL))
    bb = rock.getbbox()
    cx, cy = (bb[0] + bb[2]) // 2, (bb[1] + bb[3]) // 2
    for k, key in enumerate(ORES):
        frame = rock.copy()
        ore = icon(sheet, index, key)
        ore = ore.resize((round(ore.width * ORE_SCALE), round(ore.height * ORE_SCALE)), Image.NEAREST)
        frame.alpha_composite(ore, (cx - ore.width // 2, cy - ore.height // 2 - 4))
        strip.paste(frame, (k * CELL, 0))
    strip.save(os.path.join(PROPS, "veins.png"), optimize=True)
    path = os.path.join(PROPS, "index.json")
    with open(path) as f:
        props = json.load(f)
    # Anchor at the boulder's foot, a little above the shadow's edge.
    props["veins"] = {"file": "props/veins.png", "frames": len(ORES), "w": CELL, "h": CELL, "anchor": [CELL // 2, bb[3] - 6], "fps": 0, "names": NAMES}
    with open(path, "w") as f:
        json.dump(props, f, indent=1)
        f.write("\n")
    print(f"veins: {len(ORES)} frames, rock bbox {bb}")


if __name__ == "__main__":
    main()
