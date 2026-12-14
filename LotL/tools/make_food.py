#!/usr/bin/env python3
"""Stand-in icons for the six foods (lw_shared::item::FOODS), keys food/<kind>, into
content/sprites/items/icons.png. Each is the icon of the fish it is cooked from, browned,
on a plate. Placeholders until real food art is imported (docs/asset-mapping.md).

    python3 tools/make_food.py
"""
import json
from pathlib import Path
from PIL import Image, ImageDraw

root = Path(__file__).resolve().parent.parent / "content" / "sprites" / "items"
index = json.load(open(root / "index.json"))
cell, cols, icons = index["cell"], index["cols"], index["icons"]
atlas = Image.open(root / "icons.png").convert("RGBA")
# food kind: (fish resource kind, tint, plate colour)
FOODS = [(14, (200, 150, 90), (210, 210, 215)), (16, (150, 95, 60), (170, 140, 110)), (15, (190, 120, 70), (120, 90, 70)),
         (18, (230, 120, 60), (210, 210, 215)), (21, (120, 90, 200), (60, 60, 90)), (20, (220, 170, 80), (230, 200, 120))]
nxt = max(icons.values()) + 1
for k in range(len(FOODS)):
    if f"food/{k}" not in icons:
        icons[f"food/{k}"] = nxt
        nxt += 1
rows = (nxt + cols - 1) // cols
if rows * cell > atlas.height:
    grown = Image.new("RGBA", (atlas.width, rows * cell), (0, 0, 0, 0))
    grown.paste(atlas, (0, 0))
    atlas = grown
for k, (fish, tint, plate) in enumerate(FOODS):
    i = icons[f"res/{fish}"]
    src = atlas.crop(((i % cols) * cell, (i // cols) * cell, (i % cols + 1) * cell, (i // cols + 1) * cell))
    box = src.getbbox() or (0, 0, cell, cell)
    src = src.crop(box)
    out = Image.new("RGBA", (cell, cell), (0, 0, 0, 0))
    d = ImageDraw.Draw(out)
    m = cell // 10
    d.ellipse((m, cell // 2 - m, cell - m - 1, cell - m - 1), fill=plate + (255,), outline=(30, 30, 36, 255))
    d.ellipse((m * 2, cell // 2, cell - m * 2 - 1, cell - m * 2 - 1), outline=tuple(max(0, c - 50) for c in plate) + (255,))
    px = src.load()
    for y in range(src.height):
        for x in range(src.width):
            r, g, b, a = px[x, y]
            if a:
                l = (r * 3 + g * 6 + b) / 10 / 255
                px[x, y] = (int(tint[0] * (0.35 + 0.75 * l)), int(tint[1] * (0.35 + 0.75 * l)), int(tint[2] * (0.35 + 0.75 * l)), a)
    out.alpha_composite(src, ((cell - src.width) // 2, max(0, (cell - src.height) // 2 - m)))
    j = icons[f"food/{k}"]
    x, y = (j % cols) * cell, (j // cols) * cell
    atlas.paste(Image.new("RGBA", (cell, cell), (0, 0, 0, 0)), (x, y))
    atlas.paste(out, (x, y))
atlas.save(root / "icons.png")
json.dump(index, open(root / "index.json", "w"), indent=1)
print(f"{len(FOODS)} food icons written, atlas {atlas.width}x{atlas.height}, {nxt} cells")
