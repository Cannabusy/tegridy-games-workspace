#!/usr/bin/env python3
"""Ring icons by stat (UX-130, Austin 2026-12-18): every tiered ring of one stat shares one
picture across all its tiers, and each stat has its own, so a Ring of HP never looks like a
Ring of DEF. From craftpix's "Ring and Jewellery" 32 px icons in Austin's art repo
(2d-art: craftpix-net-686386-ring-and-jewellery-pixel-art-icons.zip, PNG/Transperent).
The eight picked pictures are kept under their pack names in `art-src/icons/rings/`.

The pick follows the stat's colour in the game (Stats tab gems): HP red, MP blue, ATT a
hard red star, DEF heavy silver, SPD green, DEX gold, VIT pink, WIS pale cyan. Claude's
choice until Austin sets his own: change `RINGS` and run again. Untiered rings keep their
own art (`Ring/11`, `def/...`).

    python3 tools/import_ring_icons.py
"""
import json
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
SRC = HERE.parent / "art-src" / "icons" / "rings"
ROOT = HERE.parent / "content" / "sprites" / "items"

# Stat order as `class::STAT_NAMES`: the pack's file number (IconN.png) for each.
RINGS = [("HP", 15), ("MP", 1), ("ATT", 6), ("DEF", 8), ("SPD", 4), ("DEX", 10), ("VIT", 12), ("WIS", 26)]


def main():
    todo = {f"Ring/{stat}": n for stat, n in RINGS}
    index = json.load(open(ROOT / "index.json"))
    cell, cols, icons = index["cell"], index["cols"], index["icons"]
    atlas = Image.open(ROOT / "icons.png").convert("RGBA")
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
    for key, n in todo.items():
        img = Image.open(SRC / f"Icon{n}.png").convert("RGBA")
        i = icons[key]
        x, y = (i % cols) * cell, (i // cols) * cell
        atlas.paste(Image.new("RGBA", (cell, cell), (0, 0, 0, 0)), (x, y))
        atlas.paste(img, (x + (cell - img.width) // 2, y + (cell - img.height) // 2))
    atlas.save(ROOT / "icons.png")
    json.dump(index, open(ROOT / "index.json", "w"), indent=1)
    print(f"{len(todo)} ring pictures, atlas {atlas.width}x{atlas.height}, {nxt} cells")


if __name__ == "__main__":
    main()
