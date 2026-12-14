#!/usr/bin/env python3
"""Stand-in icon for forge plans (lw_shared::item::PLAN), key "plan", into
content/sprites/items/icons.png: a blue sheet with drawn lines and a rolled edge. A
placeholder until real art is picked (docs/asset-mapping.md).

    python3 tools/make_plan.py
"""
import json
from pathlib import Path
from PIL import Image, ImageDraw

root = Path(__file__).resolve().parent.parent / "content" / "sprites" / "items"
index = json.load(open(root / "index.json"))
cell, cols, icons = index["cell"], index["cols"], index["icons"]
atlas = Image.open(root / "icons.png").convert("RGBA")
if "plan" not in icons:
    icons["plan"] = max(icons.values()) + 1
j = icons["plan"]
rows = j // cols + 1
if rows * cell > atlas.height:
    grown = Image.new("RGBA", (atlas.width, rows * cell), (0, 0, 0, 0))
    grown.paste(atlas, (0, 0))
    atlas = grown
s = cell / 32
out = Image.new("RGBA", (cell, cell), (0, 0, 0, 0))
d = ImageDraw.Draw(out)
p = lambda *v: tuple(int(round(x * s)) for x in v)
ink, sheet, line, roll = (22, 30, 60, 255), (58, 104, 190, 255), (200, 226, 255, 255), (36, 70, 140, 255)
d.rectangle(p(6, 5, 26, 25), fill=sheet, outline=ink)
d.rectangle(p(4, 23, 28, 28), fill=roll, outline=ink)
d.rectangle(p(10, 9, 20, 17), outline=line)
d.line(p(10, 17, 20, 9), fill=line)
d.line(p(9, 20, 23, 20), fill=line)
d.line(p(23, 9, 23, 17), fill=line)
x, y = (j % cols) * cell, (j // cols) * cell
atlas.paste(Image.new("RGBA", (cell, cell), (0, 0, 0, 0)), (x, y))
atlas.paste(out, (x, y))
atlas.save(root / "icons.png")
json.dump(index, open(root / "index.json", "w"), indent=1)
print(f"plan icon written at cell {j}, atlas {atlas.width}x{atlas.height}")
