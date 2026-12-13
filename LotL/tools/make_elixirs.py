#!/usr/bin/env python3
"""Make the elixir icons (permanent stat potions) from the Healing Draught's flask.

    python tools/make_elixirs.py

Reads the "potion-hp" cell of content/sprites/items/icons.png and writes
content/sprites/items/elixirs.png: one 44 px cell per stat (HP, MP, ATT, DEF, SPD, DEX, VIT,
WIS) and one for the Elixir of Fortune (emerald, gold star), the liquid recoloured to the stat's colour (the Stats tab's gems), a gold cap for the
cork and a small star, so an elixir never reads as a draught. The client keys them
"elixir/<kind>" (crates/client/src/assets.rs). Needs Pillow and numpy.
"""

import json
import os

import numpy as np
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ITEMS = os.path.join(ROOT, "content", "sprites", "items")
# HP, MP, ATT, DEF, SPD, DEX, VIT, WIS, then the Elixir of Fortune (more loot for 30 min).
COLORS = [0xE0283C, 0x3A62F0, 0xFF6A2A, 0x9FB8D0, 0x5FE04A, 0xFFD02A, 0xFF5A9A, 0x6AD8FF, 0x22C08A]
FORTUNE = 8


def rgb(c):
    return np.array([(c >> 16) & 255, (c >> 8) & 255, c & 255], dtype=np.float32)


def main():
    index = json.load(open(os.path.join(ITEMS, "index.json")))
    cell, cols = index["cell"], index["cols"]
    at = index["icons"]["potion-hp"]
    sheet = Image.open(os.path.join(ITEMS, "icons.png")).convert("RGBA")
    x, y = (at % cols) * cell, (at // cols) * cell
    flask = np.array(sheet.crop((x, y, x + cell, y + cell))).astype(np.float32)
    r, g, b, a = flask[..., 0], flask[..., 1], flask[..., 2], flask[..., 3]
    liquid = (a > 0) & (r > g + 40) & (r > b + 40)
    # The cork: brownish pixels above the liquid's top.
    rows = np.where(liquid.any(axis=1))[0]
    top = rows.min() if len(rows) else cell // 2
    cork = (a > 0) & (np.arange(cell)[:, None] < top - 4) & (r > b + 10) & (r >= g)
    lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0
    lo, hi = lum[liquid].min(), lum[liquid].max()
    out = np.zeros((cell, cell * len(COLORS), 4), dtype=np.uint8)
    gold_dark, gold_light = rgb(0x9A6A10), rgb(0xFFE070)
    for k, c in enumerate(COLORS):
        im = flask.copy()
        t = ((lum - lo) / max(hi - lo, 1e-3)).clip(0, 1)[..., None]
        base = rgb(c)
        shade = base * (0.45 + 0.75 * t)
        shade = shade + (255 - shade) * np.clip(t - 0.8, 0, 1) * 2.5
        im[..., :3] = np.where(liquid[..., None], shade.clip(0, 255), im[..., :3])
        ct = ((lum - lum[cork].min()) / max(np.ptp(lum[cork]), 1e-3)).clip(0, 1)[..., None] if cork.any() else 0
        im[..., :3] = np.where(cork[..., None], gold_dark + (gold_light - gold_dark) * ct, im[..., :3])
        # A small white star on the glass, top right of the liquid.
        ys, xs = np.where(liquid)
        if len(xs):
            sx, sy = int(xs.max()) - 5, int(ys.min()) + 4
            star = rgb(0xFFD84A) if k == FORTUNE else rgb(0xFFFFFF)
            for dx, dy in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)]:
                im[sy + dy, sx + dx, :3] = star
                im[sy + dy, sx + dx, 3] = 255
        out[:, k * cell:(k + 1) * cell] = im.clip(0, 255).astype(np.uint8)
    Image.fromarray(out, "RGBA").save(os.path.join(ITEMS, "elixirs.png"))
    print("wrote", os.path.join(ITEMS, "elixirs.png"))


if __name__ == "__main__":
    main()
