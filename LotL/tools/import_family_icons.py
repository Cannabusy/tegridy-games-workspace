#!/usr/bin/env python3
"""Icons for the weapon families of the 2026-12-14 equipment overhaul (Axe, Hammer, Scythe,
Shotgun: item::WEAPON_KINDS 12-15) and the revived Crossbow's top tiers. Claude's picks from
Austin's asset archive ("Claude proposes, you swap later"): the pictures say nothing about
tier, so change a line and run again.

    python3 tools/import_family_icons.py

PICKS: key -> `art-src/icons/families/<pack>/<file>` (copies of the archive's files under
their pack names; full archive paths in docs/asset-mapping.md).
ALIASES: new keys that point at a picture already in the atlas (the Hunter's old spare
crossbows, `crossbow/<n>`), so no pixels are copied twice. Keys are only ever added.
"""
import json
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
SRC = HERE.parent / "art-src" / "icons" / "families"
ROOT = HERE.parent / "content" / "sprites" / "items"

PICKS = [
    ("Axe/0", "craftpix-net-761889-axe-rpg-icons-pixel-art/Icon6.png"),
    ("Axe/1", "craftpix-net-761889-axe-rpg-icons-pixel-art/Icon7.png"),
    ("Axe/2", "craftpix-net-761889-axe-rpg-icons-pixel-art/Icon25.png"),
    ("Axe/3", "craftpix-net-761889-axe-rpg-icons-pixel-art/Icon20.png"),
    ("Axe/4", "craftpix-net-761889-axe-rpg-icons-pixel-art/Icon17.png"),
    ("Axe/5", "craftpix-net-761889-axe-rpg-icons-pixel-art/Icon13.png"),
    ("Axe/6", "craftpix-net-761889-axe-rpg-icons-pixel-art/Icon14.png"),
    ("Axe/7", "craftpix-net-761889-axe-rpg-icons-pixel-art/Icon9.png"),
    ("Axe/8", "craftpix-net-761889-axe-rpg-icons-pixel-art/Icon43.png"),
    ("Axe/9", "craftpix-net-761889-axe-rpg-icons-pixel-art/Icon40.png"),
    ("Axe/10", "craftpix-net-761889-axe-rpg-icons-pixel-art/Icon24.png"),
    ("Axe/UT", "craftpix-net-761889-axe-rpg-icons-pixel-art/Icon46.png"),
    ("Hammer/0", "craftpix-net-204068-100-pixel-art-weapon-icons/icon_51.png"),
    ("Hammer/1", "craftpix-net-204068-100-pixel-art-weapon-icons/icon_52.png"),
    ("Hammer/2", "craftpix-net-204068-100-pixel-art-weapon-icons/icon_53.png"),
    ("Hammer/3", "craftpix-net-204068-100-pixel-art-weapon-icons/icon_54.png"),
    ("Hammer/4", "craftpix-net-204068-100-pixel-art-weapon-icons/icon_55.png"),
    ("Hammer/5", "craftpix-net-204068-100-pixel-art-weapon-icons/icon_56.png"),
    ("Hammer/6", "craftpix-net-368239-mace-pixel-art-game-icons/Icon33.png"),
    ("Hammer/7", "craftpix-net-368239-mace-pixel-art-game-icons/Icon34.png"),
    ("Hammer/8", "craftpix-net-368239-mace-pixel-art-game-icons/Icon35.png"),
    ("Hammer/9", "craftpix-net-368239-mace-pixel-art-game-icons/Icon46.png"),
    ("Hammer/10", "craftpix-net-368239-mace-pixel-art-game-icons/Icon41.png"),
    ("Hammer/UT", "craftpix-net-368239-mace-pixel-art-game-icons/Icon36.png"),
    ("Scythe/0", "craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/icon_3_51.png"),
    ("Scythe/1", "craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/icon_3_52.png"),
    ("Scythe/2", "craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/icon_3_53.png"),
    ("Scythe/3", "craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/icon_3_54.png"),
    ("Scythe/4", "craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/icon_3_55.png"),
    ("Scythe/5", "craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/icon_3_56.png"),
    ("Scythe/6", "craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/icon_3_57.png"),
    ("Scythe/7", "craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/icon_3_58.png"),
    ("Scythe/8", "craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/icon_3_59.png"),
    ("Scythe/9", "craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/icon_3_60.png"),
    ("Scythe/10", "craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/icon_3_48.png"),
    ("Scythe/UT", "craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/icon_3_50.png"),
    ("Shotgun/0", "Deymoon_s_Pixel_Guns_Pack_Pixel_Art_Gun_Assets/Sawed_off_Shotgun.png"),
    ("Shotgun/1", "Deymoon_s_Pixel_Guns_Pack_Pixel_Art_Gun_Assets/Combat_Shotgun.png"),
    ("Shotgun/2", "free-guns-pixel-art/Shotgun-4.png"),
    ("Shotgun/3", "free-guns-pixel-art/Shotgun-1.png"),
    ("Shotgun/4", "Deymoon_s_Pixel_Guns_Pack_Pixel_Art_Gun_Assets/SPAS_12.png"),
    ("Shotgun/5", "free-guns-pixel-art/Shotgun-3.png"),
    ("Shotgun/6", "Deymoon_s_Pixel_Guns_Pack_Pixel_Art_Gun_Assets/Benelli_M4_Super_90.png"),
    ("Shotgun/7", "free-guns-pixel-art/Shotgun-2.png"),
    ("Shotgun/8", "Deymoon_s_Pixel_Guns_Pack_Pixel_Art_Gun_Assets/AA-12.png"),
    # The Hunter's Bolt Case (S58 review, 2026-12-16): craftpix "arrow and bolt icons" (in the
    # audit archive's Candidate/Icons/Weapons; licence in Source/Licenses), a bolt per tier,
    # plain to gilded. Claude's picks; Austin swaps any he dislikes.
    ("Bolt Case/0", "craftpix-net-912769-arrow-and-bolt-icons-pixel-art/Icon26.png"),
    ("Bolt Case/1", "craftpix-net-912769-arrow-and-bolt-icons-pixel-art/Icon28.png"),
    ("Bolt Case/2", "craftpix-net-912769-arrow-and-bolt-icons-pixel-art/Icon30.png"),
    ("Bolt Case/3", "craftpix-net-912769-arrow-and-bolt-icons-pixel-art/Icon35.png"),
    ("Bolt Case/4", "craftpix-net-912769-arrow-and-bolt-icons-pixel-art/Icon37.png"),
    ("Bolt Case/5", "craftpix-net-912769-arrow-and-bolt-icons-pixel-art/Icon39.png"),
    ("Bolt Case/6", "craftpix-net-912769-arrow-and-bolt-icons-pixel-art/Icon42.png"),
]

# Shotgun T9, T10 and UT have no picture yet (the archive's other shotguns are drawn at a
# much finer scale); they fall back to the T6 picture tinted (assets.rs HIGH_TINT).
ALIASES = [
    ("Crossbow/7", "crossbow/0"),
    ("Crossbow/8", "crossbow/21"),
    ("Crossbow/9", "crossbow/1"),
    ("Crossbow/10", "crossbow/20"),
    ("Crossbow/UT", "crossbow/18"),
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
    for key, to in ALIASES:
        icons[key] = icons[to]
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
    print(f"{len(PICKS)} pictures, {len(ALIASES)} aliases, atlas {atlas.width}x{atlas.height}, {nxt} cells")


if __name__ == "__main__":
    main()
