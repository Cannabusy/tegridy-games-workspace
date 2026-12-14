#!/usr/bin/env python3
"""Pictures for the items the 2026-12-14 economy audit found with no atlas cell (P2 "59 missing
item icons: fix using appropriate existing art"). Everything here is made from art we already
have; nothing is drawn from scratch. Claude's picks; Austin swaps any he dislikes. Keys are only
ever added, and a re-run repaints the same cells.

    python3 tools/import_derived_icons.py

RINGS: the 40 Untiered rings, `def/<items key>`, each one of Austin's "rpg aresenal" ring and
  necklace icons (his 2d-art repo, rpg aresenal.zip, rings_and_necklaces/rpg_iconsN.png; copies in
  art-src/icons/unique/rpg-arsenal-rings) with its gem or band recoloured so no two match.
  `Ring/11` (the Untiered ring family picture the client falls back to) is rpg_icons13.
SHEATHS: Sheath/0-8 and Sheath/UT, the Samurai's ability item, which had no art at all. Each is
  the Katana picture of the same tier already in the atlas with its blade cased in a lacquered
  scabbard (a tier colour, a trim colour at the collar and tip). Empty Sheath is the Katana/UT
  scabbard with no sword in it.
SHOTGUNS: Shotgun/9 (Pulse Scattergun) and Shotgun/10 (Rift Breaker), which fell back to a tinted
  T6. Recolours of two shotgun pictures in art-src/icons/families (energy blue, rift violet).
Eggs need nothing: the client draws them from pets/eggs.png.
"""
import colorsys
import json
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
LOTL = HERE.parent
ROOT = LOTL / "content" / "sprites" / "items"
RINGS_SRC = LOTL / "art-src" / "icons" / "unique" / "rpg-arsenal-rings"
FAMILIES = LOTL / "art-src" / "icons" / "families"
DEYMOON = "Deymoon_s_Pixel_Guns_Pack_Pixel_Art_Gun_Assets"

# (items key, rpg_iconsN, recolour)
RINGS = [
    ("ring-the-missing-finger", 6, {"dark": 0.75}),
    ("ring-orbit-of-eternity", 2, {}),
    ("ring-halo-of-mercy", 5, {"metal": (255, 225, 150)}),
    ("ring-signet-of-conquest", 13, {"gem": 0}),
    ("ring-carrier-s-seal", 8, {}),
    ("ring-soulkeeper-s-band", 3, {}),
    ("ring-tomorrow", 10, {"gem": 40}),
    ("ring-binding-circle", 7, {"dark": 0.6}),
    ("ring-charged-halo", 5, {"metal": (150, 230, 255)}),
    ("ring-eclipse-band", 7, {"metal": (70, 60, 90)}),
    ("ring-ring-of-harmony", 9, {}),
    ("ring-otherworld-seal", 22, {"gem": 170}),
    ("ring-broken-crest", 8, {"metal": (140, 120, 100), "dark": 0.8}),
    ("ring-circle-of-life", 13, {}),
    ("ring-hunter-s-mark", 1, {"gem": 100}),
    ("ring-guardian-s-signet", 10, {}),
    ("ring-ring-of-faith", 17, {}),
    ("ring-crownless-signet", 8, {"metal": (255, 200, 90)}),
    ("ring-outlaw-s-end", 6, {"metal": (200, 110, 70)}),
    ("ring-command-insignia", 18, {}),
    ("ring-heart-of-the-mountain", 11, {"gem": 25, "gemdark": 0.7}),
    ("ring-band-of-the-berserker", 5, {"metal": (230, 90, 80)}),
    ("ring-glass-halo", 7, {"metal": (210, 250, 255)}),
    ("ring-endless-circuit", 7, {"metal": (90, 220, 200)}),
    ("ring-ring-of-the-wanderer", 1, {}),
    ("ring-bloodstone", 15, {"gem": 355, "gemdark": 0.7}),
    ("ring-soulstone", 9, {"gem": 270}),
    ("ring-last-breath", 21, {}),
    ("ring-broken-compass", 6, {"metal": (220, 170, 90)}),
    ("ring-crown-of-thorns", 14, {"gem": 350, "gemdark": 0.8}),
    ("ring-riftwalker", 2, {"gem": 300}),
    ("ring-ring-of-the-colossus", 5, {"metal": (160, 140, 120)}),
    ("ring-ring-of-the-familiar", 1, {"gem": 30}),
    ("ring-twin-soul", 22, {}),
    ("ring-ring-of-the-hunt", 13, {"gem": 90}),
    ("ring-nullstone", 10, {"gemgrey": True}),
    ("ring-black-sun", 14, {"gemdark": 0.35, "gemgrey": True}),
    ("ring-echo-chamber", 19, {}),
    ("ring-unbroken-promise", 14, {}),
    ("ring-ring-of-equilibrium", 11, {}),
]
RING_FAMILY = ("Ring/11", 13)

# (key, Katana picture it starts from, lacquer, trim); a key ending in "!" keeps no hilt.
SHEATHS = [
    ("Sheath/0", "Katana/0", (70, 50, 40), (150, 110, 60)),  # Worn
    ("Sheath/1", "Katana/1", (150, 30, 30), (220, 180, 80)),  # Lacquered
    ("Sheath/2", "Katana/2", (80, 85, 95), (200, 200, 210)),  # Iron
    ("Sheath/3", "Katana/3", (40, 40, 60), (220, 180, 80)),  # Dueling
    ("Sheath/4", "Katana/4", (60, 120, 120), (230, 240, 240)),  # of Wind
    ("Sheath/5", "Katana/5", (30, 40, 90), (220, 220, 255)),  # of the Moon
    ("Sheath/6", "Katana/6", (70, 40, 110), (120, 200, 255)),  # of Storms
    ("Sheath/7", "Katana/7", (130, 20, 20), (240, 190, 60)),  # of the Dragon
    ("Sheath/8", "Katana/8", (20, 20, 24), (230, 60, 60)),  # of the Last Cut
    ("Sheath/UT", "Katana/10", (10, 10, 10), (250, 250, 250)),  # Sheath of the Empty Hand
    ("def/sheath-empty-sheath!", "Katana/UT", (200, 200, 210), (240, 200, 90)),
]

# (key, source under art-src/icons/families, tint, tint only pixels lighter than)
SHOTGUNS = [
    ("Shotgun/9", "free-guns-pixel-art/Shotgun-2.png", (90, 200, 255), 0.3),  # Pulse Scattergun
    ("Shotgun/10", f"{DEYMOON}/AA-12.png", (170, 110, 255), 0.12),  # Rift Breaker
]


def _is_gem(r, g, b):
    h, l, s = colorsys.rgb_to_hls(r / 255, g / 255, b / 255)
    return s > 0.3 and 0.07 < l < 0.95 and not (h < 65 / 360 or h > 345 / 360)


def recolor(img, gem=None, metal=None, dark=None, gemdark=None, gemgrey=False, metal_above=0.12):
    """Gem pixels (saturated, not gold or copper) take a new hue; the rest (band, body) can take a
    tint or be darkened. Outlines stay."""
    im = img.convert("RGBA").copy()
    px = im.load()
    for y in range(im.height):
        for x in range(im.width):
            r, g, b, a = px[x, y]
            if a == 0:
                continue
            h, l, s = colorsys.rgb_to_hls(r / 255, g / 255, b / 255)
            if _is_gem(r, g, b):
                if gem is not None:
                    h = gem / 360
                if gemgrey:
                    s = 0.05
                if gemdark:
                    l *= gemdark
                r2, g2, b2 = colorsys.hls_to_rgb(h, l, s)
                px[x, y] = (int(r2 * 255), int(g2 * 255), int(b2 * 255), a)
                continue
            if l < metal_above:
                continue
            if metal is not None:
                k = 0.35 + l
                r, g, b = (min(255, int(c * k)) for c in metal)
            if dark:
                r, g, b = int(r * dark), int(g * dark), int(b * dark)
            px[x, y] = (r, g, b, a)
    return im


def sheath(src, lacquer, trim, hilt=True, cut=0.42):
    """The blade (the part of a bottom-left-to-top-right sword past `cut` of its length), one
    pixel thicker, painted as a scabbard shaded by the blade's own light, outlined, with trim at
    the collar and the tip."""
    px = src.load()
    w, h = src.size
    pts = [(x, y) for y in range(h) for x in range(w) if px[x, y][3] > 0]
    along = {p: p[0] + (h - 1 - p[1]) for p in pts}
    lo, hi = min(along.values()), max(along.values())
    thr = lo + (hi - lo) * cut
    blade = {p for p in pts if along[p] > thr}
    case = set(blade)
    for x, y in blade:
        for dx, dy in ((1, 0), (0, 1), (1, 1), (-1, 0), (0, -1)):
            q = (x + dx, y + dy)
            if 0 <= q[0] < w and 0 <= q[1] < h and q[0] + (h - 1 - q[1]) > thr:
                case.add(q)
    out = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    op = out.load()
    if hilt:
        for p in pts:
            if p not in case:
                op[p] = px[p]
    edge = (24, 16, 18, 255)
    for x, y in case:
        r, g, b, a = px[x, y] if px[x, y][3] else (90, 90, 90, 255)
        k = 0.55 + 0.6 * (0.3 * r + 0.59 * g + 0.11 * b) / 255
        op[x, y] = tuple(min(255, int(c * k)) for c in lacquer) + (255,)
    for x, y in case:
        for q in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
            outside = not (0 <= q[0] < w and 0 <= q[1] < h)
            if outside or (q not in case and (not hilt or px[q][3] == 0)):
                op[x, y] = edge
                break
    ordered = sorted(case, key=lambda p: p[0] + (h - 1 - p[1]))
    for p in ordered[:6] + ordered[-5:]:
        if op[p] != edge:
            op[p] = trim + (255,)
    return out


def main():
    index = json.load(open(ROOT / "index.json"))
    cell, cols, icons = index["cell"], index["cols"], index["icons"]
    atlas = Image.open(ROOT / "icons.png").convert("RGBA")

    def cell_of(key):
        i = icons[key]
        x, y = (i % cols) * cell, (i // cols) * cell
        return atlas.crop((x, y, x + cell, y + cell))

    made = []
    for key, n, op in RINGS:
        made.append((f"def/{key}", recolor(Image.open(RINGS_SRC / f"rpg_icons{n}.png"), **op)))
    made.append((RING_FAMILY[0], Image.open(RINGS_SRC / f"rpg_icons{RING_FAMILY[1]}.png").convert("RGBA")))
    for key, katana, lacquer, trim in SHEATHS:
        hilt = not key.endswith("!")
        made.append((key.rstrip("!"), sheath(cell_of(katana), lacquer, trim, hilt)))
    for key, rel, tint, above in SHOTGUNS:
        made.append((key, recolor(Image.open(FAMILIES / rel), metal=tint, metal_above=above)))

    nxt = max(icons.values()) + 1
    for key, _ in made:
        if key not in icons:
            icons[key] = nxt
            nxt += 1
    rows = (nxt + cols - 1) // cols
    if rows * cell > atlas.height:
        grown = Image.new("RGBA", (atlas.width, rows * cell), (0, 0, 0, 0))
        grown.paste(atlas, (0, 0))
        atlas = grown
    for key, img in made:
        img = img.crop(img.getbbox())
        if img.width > cell or img.height > cell:
            img.thumbnail((cell, cell), Image.NEAREST)
        i = icons[key]
        x, y = (i % cols) * cell, (i // cols) * cell
        atlas.paste(Image.new("RGBA", (cell, cell), (0, 0, 0, 0)), (x, y))
        atlas.paste(img, (x + (cell - img.width) // 2, y + (cell - img.height) // 2))
    atlas.save(ROOT / "icons.png")
    json.dump(index, open(ROOT / "index.json", "w"), indent=1)
    print(f"{len(made)} derived pictures, atlas {atlas.width}x{atlas.height}, {nxt} cells")


if __name__ == "__main__":
    main()
