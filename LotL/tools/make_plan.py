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

# The Potion of Recall (item::RECALL), key "recall": a round flask of swirling teal with a
# white return arrow. Also a stand-in.
if "recall" not in icons:
    icons["recall"] = max(icons.values()) + 1
j2 = icons["recall"]
if (j2 // cols + 1) * cell > atlas.height:
    grown = Image.new("RGBA", (atlas.width, (j2 // cols + 1) * cell), (0, 0, 0, 0))
    grown.paste(atlas, (0, 0))
    atlas = grown
out = Image.new("RGBA", (cell, cell), (0, 0, 0, 0))
d = ImageDraw.Draw(out)
glass, teal, deep, cork, white = (22, 30, 60, 255), (60, 200, 190, 255), (30, 130, 150, 255), (150, 110, 70, 255), (240, 250, 255, 255)
d.rectangle(p(13, 4, 19, 7), fill=cork, outline=glass)
d.rectangle(p(14, 7, 18, 12), fill=teal, outline=glass)
d.ellipse(p(7, 10, 25, 28), fill=teal, outline=glass)
d.pieslice(p(8, 11, 24, 27), 20, 200, fill=deep)
d.arc(p(11, 14, 21, 24), 200, 110, fill=white, width=max(1, int(round(1.5 * s))))
d.polygon([p(19, 21)[0:2], p(23, 22)[0:2], p(20, 25)[0:2]], fill=white)
x, y = (j2 % cols) * cell, (j2 // cols) * cell
atlas.paste(Image.new("RGBA", (cell, cell), (0, 0, 0, 0)), (x, y))
atlas.paste(out, (x, y))
atlas.save(root / "icons.png")
json.dump(index, open(root / "index.json", "w"), indent=1)
print(f"plan icon written at cell {j}, atlas {atlas.width}x{atlas.height}")
