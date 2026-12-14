#!/usr/bin/env python3
"""Real pictures for the six foods (keys food/0..5), replacing the stand-ins that
tools/make_food.py painted from the fish icons. Claude's picks from Austin's 2026-12-14 asset
archive: the medieval fishing pack (the one the fish and rods already come from) for the fish
cuts, and craftpix's food pack for the dishes. Keys are kept; run after make_food.py.

    python3 tools/import_food_icons.py
"""
import json
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
SRC = HERE.parent / "art-src" / "icons" / "food"
ROOT = HERE.parent / "content" / "sprites" / "items"
FISHING = "craftpix-net-912940-pixel-art-medieval-fishing-32x32-icon-pack"
FOOD = "craftpix-net-272220-food-icons-pixel-art-pack"

PICKS = [
    ("food/0", f"{FOOD}/Icon13.png"),  # Grilled Perch: a grilled fish cut
    ("food/1", f"{FISHING}/Icon_38_82.png"),  # Smoked Trout: a dark smoked side
    ("food/2", f"{FOOD}/Icon43.png"),  # Fisherman's Stew: a bowl of stew
    ("food/3", f"{FISHING}/Icon_38_83.png"),  # Spiced Salmon: a salmon steak
    ("food/4", f"{FISHING}/Icon_38_81.png"),  # Abyssal Fish Fillet: a fillet
    ("food/5", f"{FOOD}/Icon46.png"),  # Hunter's Feast: a roast on a platter
]


def main():
    index = json.load(open(ROOT / "index.json"))
    cell, cols, icons = index["cell"], index["cols"], index["icons"]
    atlas = Image.open(ROOT / "icons.png").convert("RGBA")
    for key, rel in PICKS:
        if key not in icons:
            raise SystemExit(f"{key} is not in the atlas: run tools/make_food.py first")
        img = Image.open(SRC / rel).convert("RGBA")
        img = img.crop(img.getbbox())
        i = icons[key]
        x, y = (i % cols) * cell, (i // cols) * cell
        atlas.paste(Image.new("RGBA", (cell, cell), (0, 0, 0, 0)), (x, y))
        atlas.paste(img, (x + (cell - img.width) // 2, y + (cell - img.height) // 2))
    atlas.save(ROOT / "icons.png")
    print(f"{len(PICKS)} food pictures")


if __name__ == "__main__":
    main()
