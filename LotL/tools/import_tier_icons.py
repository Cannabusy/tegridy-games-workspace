#!/usr/bin/env python3
"""Pictures for the top tiers (T7-T10, UT) of the families that still showed their T6 picture
tinted (`assets.rs` HIGH_TINT): Claude's picks from Austin's 2026-12-14 asset archive, made on
his say-so ("Claude proposes, you swap later"). The pictures say nothing about tier: change a
line of PICKS (and drop the file in art-src/icons/tiers/<pack>/) and run again.

    python3 tools/import_tier_icons.py

Sources: `art-src/icons/tiers/<pack>/<file>`, copies of the archive's files under their pack
names; the full archive path of each is in docs/asset-mapping.md.
"""
import json
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
SRC = HERE.parent / "art-src" / "icons" / "tiers"
ROOT = HERE.parent / "content" / "sprites" / "items"

PICKS = [
    ("Sword/7", "craftpix-net-463078-sword-rpg-icons-pixel-art/Icon40.png"),
    ("Sword/8", "craftpix-net-463078-sword-rpg-icons-pixel-art/Icon42.png"),
    ("Sword/9", "craftpix-net-463078-sword-rpg-icons-pixel-art/Icon43.png"),
    ("Sword/10", "craftpix-net-463078-sword-rpg-icons-pixel-art/Icon48.png"),
    ("Sword/UT", "craftpix-net-463078-sword-rpg-icons-pixel-art/Icon46.png"),
    ("Blade/7", "craftpix-net-463078-sword-rpg-icons-pixel-art/Icon18.png"),
    ("Blade/8", "craftpix-net-463078-sword-rpg-icons-pixel-art/Icon35.png"),
    ("Blade/9", "craftpix-net-463078-sword-rpg-icons-pixel-art/Icon14.png"),
    ("Blade/10", "craftpix-net-463078-sword-rpg-icons-pixel-art/Icon23.png"),
    ("Blade/UT", "craftpix-net-463078-sword-rpg-icons-pixel-art/Icon31.png"),
    ("Greatsword/7", "craftpix-net-463078-sword-rpg-icons-pixel-art/Icon38.png"),
    ("Greatsword/8", "craftpix-net-463078-sword-rpg-icons-pixel-art/Icon47.png"),
    ("Greatsword/9", "craftpix-net-463078-sword-rpg-icons-pixel-art/Icon27.png"),
    ("Greatsword/10", "craftpix-net-463078-sword-rpg-icons-pixel-art/Icon2.png"),
    ("Greatsword/UT", "craftpix-net-463078-sword-rpg-icons-pixel-art/Icon34.png"),
    ("Bow/7", "craftpix-net-996288-free-bow-and-crossbow-pixel-art-icons/Icon1.png"),
    ("Bow/8", "craftpix-net-996288-free-bow-and-crossbow-pixel-art-icons/Icon19.png"),
    ("Bow/9", "craftpix-net-996288-free-bow-and-crossbow-pixel-art-icons/Icon15.png"),
    ("Bow/10", "craftpix-net-996288-free-bow-and-crossbow-pixel-art-icons/Icon12.png"),
    ("Bow/UT", "craftpix-net-996288-free-bow-and-crossbow-pixel-art-icons/Icon13.png"),
    ("Katana/10", "craftpix-net-977974-100-pixel-art-weapon-icon-pack-4/Icon_4_10.png"),
    ("Katana/UT", "craftpix-net-547388-32x32-pixel-art-weapons-free-collection/icon_32_2_30.png"),
    ("Pistol/8", "free-guns-pixel-art/Pistol-2.png"),
    ("Pistol/9", "free-guns-pixel-art/Pistol-1.png"),
    ("Pistol/10", "free-guns-pixel-art/Pistol-5.png"),
    ("Pistol/UT", "free-guns-pixel-art/SMG-1.png"),
    ("Rifle/8", "Deymoon_s_Pixel_Guns_Pack_Pixel_Art_Gun_Assets/M4A1.png"),
    ("Rifle/9", "Deymoon_s_Pixel_Guns_Pack_Pixel_Art_Gun_Assets/M82_Barrett.png"),
    ("Rifle/10", "Deymoon_s_Pixel_Guns_Pack_Pixel_Art_Gun_Assets/AWP.png"),
    ("Rifle/UT", "Deymoon_s_Pixel_Guns_Pack_Pixel_Art_Gun_Assets/Gauss_Gun.png"),
    ("Relic/7", "craftpix-net-572657-magic-artifacts-pixel-art-icons/Icon25.png"),
    ("Relic/8", "craftpix-net-572657-magic-artifacts-pixel-art-icons/Icon28.png"),
    ("Relic/UT", "craftpix-net-572657-magic-artifacts-pixel-art-icons/Icon47.png"),
    ("Speedloader/7", "free-guns-pixel-art/Amo5.png"),
    ("Speedloader/8", "free-guns-pixel-art/Amo6.png"),
    ("Speedloader/UT", "free-guns-pixel-art/Amo3.png"),
    ("Grenade/7", "craftpix-net-196353-100-pixel-art-weapon-icons-pack-5/Icon_5_66.png"),
    ("Grenade/8", "craftpix-net-196353-100-pixel-art-weapon-icons-pack-5/Icon_5_67.png"),
    ("Grenade/UT", "craftpix-net-196353-100-pixel-art-weapon-icons-pack-5/Icon_5_69.png"),
    ("Robe/UT", "craftpix-net-316145-cuirass-rpg-pixel-art-icons/Icon43.png"),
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
        # Long guns are wider than a cell: shrink by whole steps of the picture, never blur.
        if img.width > cell or img.height > cell:
            img.thumbnail((cell, cell), Image.NEAREST)
        i = icons[key]
        x, y = (i % cols) * cell, (i // cols) * cell
        atlas.paste(Image.new("RGBA", (cell, cell), (0, 0, 0, 0)), (x, y))
        atlas.paste(img, (x + (cell - img.width) // 2, y + (cell - img.height) // 2))
    atlas.save(ROOT / "icons.png")
    json.dump(index, open(ROOT / "index.json", "w"), indent=1)
    print(f"{len(PICKS)} tier pictures, atlas {atlas.width}x{atlas.height}, {nxt} cells")


if __name__ == "__main__":
    main()
