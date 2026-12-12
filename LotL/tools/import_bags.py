#!/usr/bin/env python3
"""Austin's loot bags and gold pouch (2026-12-12): shrinks his paintings in `art-src/bags/`
to the game's sizes.

* `content/sprites/props/bags.png`: one 32 x 32 frame per bag colour, in the order of
  `lw_shared::item::BAG_NAMES` (brown, pink, purple, egg, cyan, blue, gold, orange, red,
  white), all at one scale (the biggest 30 pixels tall), standing on the bottom of its cell. The game draws the
  sheet 0.85 tiles tall, as before. The "bags" entry of `props/index.json` is rewritten;
  every other entry is kept.
* The "pouch" cell of `content/sprites/items/icons.png` (the Gold Pouch item), fitted to
  the 44-pixel cell like the other item icons (about 34 pixels tall).

Run it after `tools/make_props.py`, which draws its own older bags:

    python3 tools/import_bags.py
"""

import json
import os

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, "..", "art-src", "bags")
SPRITES = os.path.join(HERE, "..", "content", "sprites")
NAMES = ["brown", "pink", "purple", "egg", "cyan", "blue", "gold", "orange", "red", "white"]
CELL = 32
BAG_H = 30


def fit(path, w, h, k=None):
    """The painting, cropped to what is drawn and shrunk to fit w x h (aspect kept), or by
    the scale `k` when given."""
    im = Image.open(path).convert("RGBA")
    im = im.crop(im.getbbox())
    if k is None:
        k = min(w / im.width, h / im.height)
    im = im.resize((max(1, round(im.width * k)), max(1, round(im.height * k))), Image.LANCZOS)
    # Shrinking leaves a faint fringe: drop the nearly clear pixels so edges stay crisp.
    a = im.getchannel("A").point(lambda v: 0 if v < 40 else min(255, int(v * 1.15)))
    im.putalpha(a)
    return im


def main():
    # One scale for every bag (they were painted at one size), so the biggest just fits.
    boxes = [Image.open(os.path.join(SRC, f"{n}.png")).convert("RGBA").getbbox() for n in NAMES]
    scale = min(min((CELL - 2) / (b[2] - b[0]), BAG_H / (b[3] - b[1])) for b in boxes)
    sheet = Image.new("RGBA", (CELL * len(NAMES), CELL), (0, 0, 0, 0))
    for k, name in enumerate(NAMES):
        bag = fit(os.path.join(SRC, f"{name}.png"), 0, 0, scale)
        sheet.alpha_composite(bag, (k * CELL + (CELL - bag.width) // 2, CELL - 1 - bag.height))
    sheet.save(os.path.join(SPRITES, "props", "bags.png"))
    index_path = os.path.join(SPRITES, "props", "index.json")
    with open(index_path) as f:
        index = json.load(f)
    index["bags"] = {"file": "props/bags.png", "frames": len(NAMES), "w": CELL, "h": CELL, "anchor": [CELL // 2, CELL - 2], "fps": 0, "names": NAMES}
    with open(index_path, "w") as f:
        json.dump(index, f, indent=1)

    items = os.path.join(SPRITES, "items")
    with open(os.path.join(items, "index.json")) as f:
        icons = json.load(f)
    cell, cols, at = icons["cell"], icons["cols"], icons["icons"]["pouch"]
    sheet = Image.open(os.path.join(items, "icons.png")).convert("RGBA")
    x, y = at % cols * cell, at // cols * cell
    sheet.paste((0, 0, 0, 0), (x, y, x + cell, y + cell))
    pouch = fit(os.path.join(SRC, "gold-pouch.png"), cell - 10, cell - 10)
    sheet.alpha_composite(pouch, (x + (cell - pouch.width) // 2, y + (cell - pouch.height) // 2))
    sheet.save(os.path.join(items, "icons.png"))


if __name__ == "__main__":
    main()
