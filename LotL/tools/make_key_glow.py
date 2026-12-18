#!/usr/bin/env python3
"""The endgame key icon (Austin 2026-12-18): keys go copper for low danger dungeons, silver
for the middle and gold for the high ones (`Key/0..2`), and the special endgame dungeons get
the gold key with a glowing outline (`Key/3`), made here from `Key/2` since the art has no
fourth key. Run again after `Key/2` changes.

    python3 tools/make_key_glow.py
"""
import json
from pathlib import Path

from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parent.parent / "content" / "sprites" / "items"
GLOW = (200, 140, 255)  # violet, the endgame colour of the minimap borders


def main():
    index = json.load(open(ROOT / "index.json"))
    cell, cols, icons = index["cell"], index["cols"], index["icons"]
    atlas = Image.open(ROOT / "icons.png").convert("RGBA")
    src = icons["Key/2"]
    key = atlas.crop(((src % cols) * cell, (src // cols) * cell, (src % cols + 1) * cell, (src // cols + 1) * cell))
    # Shrink the key a little so the glow fits the cell, then grow its outline into a halo.
    k = key.resize((cell - 8, cell - 8), Image.NEAREST)
    base = Image.new("RGBA", (cell, cell), (0, 0, 0, 0))
    base.paste(k, (4, 4), k)
    alpha = base.split()[3].point(lambda a: 255 if a > 40 else 0)
    ring = alpha.filter(ImageFilter.MaxFilter(5))
    soft = ring.filter(ImageFilter.GaussianBlur(1.2))
    halo = Image.new("RGBA", (cell, cell), GLOW + (0,))
    halo.putalpha(soft.point(lambda a: int(a * 0.85)))
    out = Image.alpha_composite(halo, base)
    i = icons.get("Key/3")
    if i is None:
        i = max(icons.values()) + 1
        icons["Key/3"] = i
    rows = (i // cols) + 1
    if rows * cell > atlas.height:
        grown = Image.new("RGBA", (atlas.width, rows * cell), (0, 0, 0, 0))
        grown.paste(atlas, (0, 0))
        atlas = grown
    x, y = (i % cols) * cell, (i // cols) * cell
    atlas.paste(Image.new("RGBA", (cell, cell), (0, 0, 0, 0)), (x, y))
    atlas.paste(out, (x, y))
    atlas.save(ROOT / "icons.png")
    json.dump(index, open(ROOT / "index.json", "w"), indent=1)
    print(f"Key/3 at cell {i}, atlas {atlas.width}x{atlas.height}")


if __name__ == "__main__":
    main()
