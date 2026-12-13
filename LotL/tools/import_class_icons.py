#!/usr/bin/env python3
"""Placeholder icons for the gear families of 2026-12-13's ten classes (Wand, Tome, Helm, Poison,
Orb, Prism, Scepter, Mace, Charm), picked by Claude from Austin's 32 px packs until he sets his.
Sheath has none (it shows the painted fallback).

    python3 tools/import_class_icons.py <assets folder>
"""
import json, sys
from pathlib import Path
from PIL import Image

src = Path(sys.argv[1])
root = Path(__file__).resolve().parent.parent / "content" / "sprites" / "items"
wand = lambda n: f"magic/1 Wands/Icons_13_{n:02}.png"
ic = lambda d: (lambda n: f"{d}/Icon{n}.png")
ne = lambda n: f"mace/Icon{n}_no_effect.png"
mace = ic("mace")
# Family -> pictures for its tiers in order, then the Untiered one.
fam = {
    "Wand": [wand(n) for n in [1, 2, 3, 4, 6, 7, 8, 10, 11, 12, 16, 18]],
    "Tome": [ic("books")(n) for n in [1, 2, 3, 4, 6, 10, 19, 20, 21, 24]],
    "Helm": [ic("helmet")(n) for n in [2, 3, 4, 13, 14, 15, 16, 17, 18, 24]],
    "Poison": [ic("potions")(n) for n in [3, 4, 8, 9, 11, 13, 15, 19, 20, 21]],
    "Orb": [ic("magic_artifacts")(n) for n in [2, 5, 6, 3, 4, 10, 12, 9, 8, 1]],
    "Prism": [ic("magic_artifacts")(n) for n in [15, 13, 14, 17, 21, 22, 23, 24, 16, 16]],
    "Scepter": [ne(3), mace(3), ne(4), mace(4), ne(5), mace(5), ne(6), mace(6), ne(10), mace(10)],
    "Mace": [ne(1), mace(1), ne(2), mace(2), ne(7), mace(7), ne(8), mace(8), ne(11), mace(12)],
    "Charm": [ic("magic_artifacts")(n) for n in [19, 19, 19, 20, 20, 20, 18, 18, 18, 18]],
}
todo = {}
for kind, files in fam.items():
    for t, f in enumerate(files[:-1]):
        todo[f"{kind}/{t}"] = f
    todo[f"{kind}/UT"] = files[-1]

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
