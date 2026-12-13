#!/usr/bin/env python3
"""Put the icons from an item-viewer review export into the item icon atlas.

    python3 tools/apply_item_review.py <review.json> [--copy FROM=TO ...]

Each reviewed entry that carries a new picture (`proposed.iconData`, a PNG data URI) replaces
the atlas picture its `current.icon` key names ("Skull/3", "potion-hp", "elixir/2"), or is
added under that key when the atlas has none (the tinted T7+ and UT placeholders). Pictures
are centred in the atlas cell, never scaled. `--copy "Riot Shield=Shield"` also writes one
family's pictures under another family's keys. Names, prices and stats are not read here:
they live in `crates/shared/src/item.rs` and `town.rs`.
"""
import base64, io, json, sys
from pathlib import Path
from PIL import Image

root = Path(__file__).resolve().parent.parent / "content" / "sprites" / "items"
args = sys.argv[1:]
copies = dict(a.split("=", 1) for a in args[1:] if a != "--copy")
review = json.load(open(args[0]))
index = json.load(open(root / "index.json"))
cell, cols, icons = index["cell"], index["cols"], index["icons"]
atlas = Image.open(root / "icons.png").convert("RGBA")
todo = {}
for e in review["reviewed"]:
    data = (e.get("proposed") or {}).get("iconData")
    key = (e.get("current") or {}).get("icon")
    if not data or not key:
        continue
    img = Image.open(io.BytesIO(base64.b64decode(data.split(",", 1)[1]))).convert("RGBA")
    todo[key] = img
    fam, _, tier = key.partition("/")
    if fam in copies:
        todo[f"{copies[fam]}/{tier}"] = img
nxt = max(icons.values()) + 1
for key, img in sorted(todo.items()):
    if key not in icons:
        icons[key] = nxt
        nxt += 1
rows = (nxt + cols - 1) // cols
if rows * cell > atlas.height:
    grown = Image.new("RGBA", (atlas.width, rows * cell), (0, 0, 0, 0))
    grown.paste(atlas, (0, 0))
    atlas = grown
for key, img in todo.items():
    if img.width > cell or img.height > cell:
        img.thumbnail((cell, cell), Image.NEAREST)
    i = icons[key]
    x, y = (i % cols) * cell, (i // cols) * cell
    atlas.paste(Image.new("RGBA", (cell, cell), (0, 0, 0, 0)), (x, y))
    atlas.paste(img, (x + (cell - img.width) // 2, y + (cell - img.height) // 2))
atlas.save(root / "icons.png")
json.dump(index, open(root / "index.json", "w"), indent=1)
print(f"{len(todo)} pictures written, atlas {atlas.width}x{atlas.height}, {nxt} cells")
