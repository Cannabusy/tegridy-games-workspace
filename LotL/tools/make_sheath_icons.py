#!/usr/bin/env python3
"""Sheath icons (CD-07): no icon pack has a scabbard, so each Sheath picture is a katana from the
medieval-weapons pack (craftpix 523267, Craftpix licence) with its blade covered by a lacquered
scabbard: the blade's pixels are recoloured and a gold collar, a band and an end cap are drawn on it.
Writes art-src/icons/ut/derived/sheath-<n>.png, which tools/import_ut_icons.py lists for Sheath.

    python3 tools/make_sheath_icons.py DIR   (DIR: the craftpix zips unpacked, as for import_ut_icons)
"""
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "art-src" / "icons" / "ut" / "derived"
PACK = "craftpix-net-523267-medieval-weapons-pixel-art-32x32-icon-pack/Icons"
# (katana file, lacquer dark, lacquer light)
LOOKS = [("weapon_2_51.png", (24, 20, 26), (70, 58, 74)),
         ("weapon_2_52.png", (74, 14, 18), (150, 34, 36)),
         ("weapon_2_53.png", (16, 30, 60), (44, 74, 130))]
GOLD = (214, 168, 70)


def sheathe(img, dark, light):
    img = img.convert("RGBA")
    px = img.load()
    w, h = img.size
    drawn = [(x, y) for y in range(h) for x in range(w) if px[x, y][3] >= 30]
    # The blade runs to the top right; along the diagonal t = x - y the guard is the widest slice.
    spread = {}
    for x, y in drawn:
        spread.setdefault(x - y, []).append(x + y)
    guard = max((t for t in spread if t < 8), key=lambda t: max(spread[t]) - min(spread[t]))
    tip = max(spread)
    band = (guard + tip) // 2
    for x, y in drawn:
        t = x - y
        if t >= tip - 3 or t == band:
            px[x, y] = (*GOLD, px[x, y][3])  # the chape at the end and a band halfway
        elif t > guard + 2:
            r, g, b, a = px[x, y]
            px[x, y] = (*(light if r + g + b > 450 else dark), a)
        elif t in (guard + 1, guard + 2):
            px[x, y] = (*GOLD, px[x, y][3])
    return img


def main():
    base = Path(sys.argv[1]) / PACK
    OUT.mkdir(parents=True, exist_ok=True)
    for n, (name, dark, light) in enumerate(LOOKS):
        sheathe(Image.open(base / name), dark, light).save(OUT / f"sheath-{n}.png")
        print(OUT / f"sheath-{n}.png")


if __name__ == "__main__":
    main()
