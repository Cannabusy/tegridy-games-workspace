#!/usr/bin/env python3
"""Icons for the Rogue's Cloak family (T0-T8, then Untiered), from craftpix's free "Cloak and
Belt" 32 px icon pack in Austin's 2026-12-14 asset archive
(Candidate/Icons/Armor/32x32/craftpix-net-441387-cloak-and-belt-pixel-art-32x32-icon-pack).
The ten picked pictures are kept, under their pack names, in `art-src/icons/cloak/`.

The order (plain to ornate) is Claude's proposal until Austin sets his own: the pictures say
nothing about tier. Change `CLOAK` and run again.

    python3 tools/import_cloak_icons.py
"""
import json
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
SRC = HERE.parent / "art-src" / "icons" / "cloak"
ROOT = HERE.parent / "content" / "sprites" / "items"

# Tiers 0..8, then UT: the pack's file numbers (icons_25_NN.png).
CLOAK = [62, 76, 75, 52, 58, 56, 74, 85, 96, 69]


def main():
    todo = {f"Cloak/{t}": n for t, n in enumerate(CLOAK[:-1])}
    todo["Cloak/UT"] = CLOAK[-1]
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
        img = Image.open(SRC / f"icons_25_{n:02}.png").convert("RGBA")
        i = icons[key]
        x, y = (i % cols) * cell, (i // cols) * cell
        atlas.paste(Image.new("RGBA", (cell, cell), (0, 0, 0, 0)), (x, y))
        atlas.paste(img, (x + (cell - img.width) // 2, y + (cell - img.height) // 2))
    atlas.save(ROOT / "icons.png")
    json.dump(index, open(ROOT / "index.json", "w"), indent=1)
    print(f"{len(todo)} cloak pictures, atlas {atlas.width}x{atlas.height}, {nxt} cells")


if __name__ == "__main__":
    main()
