#!/usr/bin/env python3
"""Put the gathering icons (ores, coal, ingots, fish, pickaxes, rods, and the veins and fishing
spot drawn in the world) into content/sprites/items/icons.png from Austin's 32 px icon packs.

    python3 tools/import_gather_icons.py <assets folder with rsc/, weapons3/, fish/>

Keys: res/<kind> (lw_shared::item::RESOURCE_NAMES order), pick/<tier>, rod/<tier>,
node/<kind> (lw_shared::gather: metal veins 0-6, coal seam 7, fishing spot 8).
"""
import json, sys
from pathlib import Path
from PIL import Image

src = Path(sys.argv[1])
root = Path(__file__).resolve().parent.parent / "content" / "sprites" / "items"
rsc = lambda n: f"rsc/Icons_27_{n}.png"
w3 = lambda n: f"weapons3/icon_3_{n}.png"
fish = lambda n: f"fish/Icon_38_{n:02}.png"
todo = {}
# Ores (no iron: it is the old "ore" material), coal, ingots, fish.
for k, n in enumerate([57, 67, 52, 47, 62, 96, 12, 59, 44, 69, 54, 49, 64, 100]):
    todo[f"res/{k}"] = rsc(n)
for k, n in enumerate([31, 32, 39, 40, 45, 53, 51, 58]):
    todo[f"res/{14 + k}"] = fish(n)
for t, n in enumerate([11, 12, 13, 15, 18, 16, 20]):
    todo[f"pick/{t}"] = w3(n)
for t, n in enumerate([1, 2, 3, 4, 7, 5, 10]):
    todo[f"rod/{t}"] = fish(n)
for k, n in enumerate([58, 41, 68, 53, 48, 63, 98, 13]):
    todo[f"node/{k}"] = rsc(n)
todo["node/8"] = fish(78)

index = json.load(open(root / "index.json"))
cell, cols, icons = index["cell"], index["cols"], index["icons"]
atlas = Image.open(root / "icons.png").convert("RGBA")
nxt = max(icons.values()) + 1
for key in todo:
    if key not in icons:
        icons[key] = nxt
        nxt += 1
rows = (nxt + cols - 1) // cols
if rows * cell > atlas.height:
    grown = Image.new("RGBA", (atlas.width, rows * cell), (0, 0, 0, 0))
    grown.paste(atlas, (0, 0))
    atlas = grown
for key, rel in todo.items():
    img = Image.open(src / rel).convert("RGBA")
    if img.width > cell or img.height > cell:
        img.thumbnail((cell, cell), Image.NEAREST)
    i = icons[key]
    x, y = (i % cols) * cell, (i // cols) * cell
    atlas.paste(Image.new("RGBA", (cell, cell), (0, 0, 0, 0)), (x, y))
    atlas.paste(img, (x + (cell - img.width) // 2, y + (cell - img.height) // 2))
atlas.save(root / "icons.png")
json.dump(index, open(root / "index.json", "w"), indent=1)
print(f"{len(todo)} pictures written, atlas {atlas.width}x{atlas.height}, {nxt} cells")
