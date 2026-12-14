#!/usr/bin/env python3
"""Own pictures for the Untiered rewards that would otherwise show their family's UT picture.
Keys are `def/<definition key>` (the items.json key, e.g. def/staff-event-horizon); the client
looks one up for an Untiered item before falling back to `<Family>/UT`. Claude's picks from
Austin's 2026-12-14 asset archive (all craftpix packs, licence in the archive's Source/Licenses);
Austin swaps any he dislikes. Append keys, never rename them.

    python3 tools/import_unique_icons.py
"""
import json
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
SRC = HERE.parent / "art-src" / "icons" / "unique"
ROOT = HERE.parent / "content" / "sprites" / "items"
POTION = "craftpix-net-665232-100-potion-pixel-art-icons"
STAFF = "craftpix-net-666382-staff-pixel-art-rpg-icons"
SWORD = "craftpix-net-463078-sword-rpg-icons-pixel-art"
MAGIC = "craftpix-net-572657-magic-artifacts-pixel-art-icons"
CUIRASS = "craftpix-net-316145-cuirass-rpg-pixel-art-icons"
RING = "craftpix-net-686386-ring-and-jewellery-pixel-art-icons"

PICKS = [
    ("def/poison-vial-of-black-rot", f"{POTION}/Icons_12_9_12.png"),  # a slim dark-green vial
    ("def/staff-event-horizon", f"{STAFF}/Icon28.png"),  # a black staff trailing dark smoke
    ("def/greatsword-realitybreaker", f"{SWORD}/Icon22.png"),  # a broad black blade
    ("def/orb-the-origin", f"{MAGIC}/Icon7.png"),  # a green orb in a gold cradle
    ("def/robe-mantle-of-creation", f"{CUIRASS}/Icon46.png"),  # a white and gold robe
    ("def/ring-architect-s-seal", f"{RING}/Icon11.png"),  # a silver ring with a square seal
]


def main():
    index = json.load(open(ROOT / "index.json"))
    cell, cols, icons = index["cell"], index["cols"], index["icons"]
    atlas = Image.open(ROOT / "icons.png").convert("RGBA")
    nxt = max(icons.values()) + 1
    for key, _ in PICKS:
        if key not in icons:
            icons[key] = nxt
            nxt += 1
    rows = (nxt + cols - 1) // cols
    if rows * cell > atlas.height:
        grown = Image.new("RGBA", (atlas.width, rows * cell), (0, 0, 0, 0))
        grown.paste(atlas, (0, 0))
        atlas = grown
    for key, rel in PICKS:
        img = Image.open(SRC / rel).convert("RGBA")
        img = img.crop(img.getbbox())
        if img.width > cell or img.height > cell:
            img.thumbnail((cell, cell), Image.NEAREST)
        i = icons[key]
        x, y = (i % cols) * cell, (i // cols) * cell
        atlas.paste(Image.new("RGBA", (cell, cell), (0, 0, 0, 0)), (x, y))
        atlas.paste(img, (x + (cell - img.width) // 2, y + (cell - img.height) // 2))
    atlas.save(ROOT / "icons.png")
    json.dump(index, open(ROOT / "index.json", "w"), indent=1)
    print(f"{len(PICKS)} unique pictures, atlas {atlas.width}x{atlas.height}, {nxt} cells")


if __name__ == "__main__":
    main()
