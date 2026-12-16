#!/usr/bin/env python3
"""Put the Divine Catalyst icon (res/28, lw_shared::item::RES_CATALYST) into
content/sprites/items/icons.png from Austin's craftpix magic gems pack (2d-art,
craftpix-754441-magic-gems-pixel-art-icons.zip, Craftpix licence): PNG/Transperent/Icon27.png,
a faceted amber crystal (REV-014: the shards read as a weapon).

    python3 tools/import_catalyst_icon.py <path to craftpix-754441-magic-gems-pixel-art-icons.zip>
"""
import io, json, sys, zipfile
from pathlib import Path
from PIL import Image

KEY, MEMBER = "res/28", "PNG/Transperent/Icon27.png"
root = Path(__file__).resolve().parent.parent / "content" / "sprites" / "items"
img = Image.open(io.BytesIO(zipfile.ZipFile(sys.argv[1]).read(MEMBER))).convert("RGBA")
index = json.load(open(root / "index.json"))
cell, cols, icons = index["cell"], index["cols"], index["icons"]
atlas = Image.open(root / "icons.png").convert("RGBA")
if KEY not in icons:
    icons[KEY] = max(icons.values()) + 1
i = icons[KEY]
rows = i // cols + 1
if rows * cell > atlas.height:
    grown = Image.new("RGBA", (atlas.width, rows * cell), (0, 0, 0, 0))
    grown.paste(atlas, (0, 0))
    atlas = grown
if img.width > cell or img.height > cell:
    img.thumbnail((cell, cell), Image.NEAREST)
x, y = (i % cols) * cell, (i // cols) * cell
atlas.paste(Image.new("RGBA", (cell, cell), (0, 0, 0, 0)), (x, y))
atlas.paste(img, (x + (cell - img.width) // 2, y + (cell - img.height) // 2))
atlas.save(root / "icons.png")
json.dump(index, open(root / "index.json", "w"), indent=1)
print(f"{KEY} at cell {i}, atlas {atlas.width}x{atlas.height}")
