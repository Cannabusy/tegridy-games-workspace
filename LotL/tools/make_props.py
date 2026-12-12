#!/usr/bin/env python3
"""Make the game's item icons, loot bags, portals, chests and effects.

    python tools/make_props.py --src D:/art/unpacked

`--src` is a folder holding the unpacked icon packs (each in a folder of its own name, as
listed in SRC below). Writes:

    content/sprites/items/icons.png    32 x 32 item icons in a grid, 16 to a row
    content/sprites/items/index.json   {"Sword/3": 12, "potion-hp": 40, ...}: key -> cell
    content/sprites/props/*.png        loot bags, chest, portals, warp beam,
                                       sparkles, coin pile: pixel art drawn by this script
    content/sprites/props/index.json   frame counts and anchors
    content/sprites/fx/RifleRound.png, FragShard.png   projectile strips (see shots.json)

The client (crates/client/src/assets.rs and props.rs) reads these; anything missing falls back
to the old painted shapes, so a half-made pack never breaks the game.

Item icon keys: "<Kind>/<tier>" for weapons, abilities and armour (Kind is the item's kind
name, as in crates/shared/src/item.rs), "Ring/<tier>", "Key", and named extras
("potion-hp", "potion-mp", "coin", ...). To swap an icon, change ICONS and run again.
Then run tools/import_bags.py (Austin's loot bags and gold pouch replace the drawn ones) and
tools/import_stations.py.
Needs Python 3.9+, Pillow and numpy.
"""

import argparse
import json
import math
import os
import sys

import numpy as np
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "content", "sprites")

# Where the source art is, inside --src.
SRC = {
    "swords": "swords",            # Hedgy's Swordtember sheets: 192 x 160, 32 px icons, 6 x 5
    "staffs": "Staffs",            # 1.png .. 25.png, 32 px
    "bows": "Free_Bow_and_Crossbow_Icons/PNG/Transperent",   # Icon1.png .., 32 px
    "shields": "free-shield-and-amulet-rpg-icons/PNG/Transperent",
    "icons": "Icons",              # icon1.png .. icon32.png: potions, keys, rings, coin
    "potions": "All_Potions",      # <Colour> potions/*.png, 48 x 48 sheets of 16 px frames
    "coins": "Coins6mat/Coins6mat",  # coinN.png, 256 px canvas, art drawn 4x
    # Second round of uploads (unpacked into the same --src folder).
    "guns": "Deymoons_Pixel_Guns_Pack_-_Pixel_Art__Gun_Assets/Guns",  # <Group>/Png/<Name>.png, side views
    "mags": "RezokPixelGuns/RezokPixelGuns",  # <Gun>/<Gun>Mag.png
    "armor": "20set",
    # Third round: effect packs.
    "fires": "Fires",                    # <Kind>ball_<w>x9.png: 10 x 6 frames of w x 9, head on the left
    "fires-black": "Fires-Black",
    "holy": "PixelHolyEffectsPack01_v1_1",   # <Effect>/Spritesheet/<Effect>_spritesheet.png
    # Fourth round: Austin's portal sheets, 8 x 3 cells of 64 px (idle loop, opening, closing).
    "portals": "Portals",
    "craft": "Crafting-Resources-Icons-48px-FREE-Sample/sprites/1x",  # 01_iron_ore.png .., 48 px
    # Fifth round: more guns (weapon variants, item::WEAPON_VARIANTS) and grenades.
    "gunpack3": "Gun pack 3/Single Images",      # Karabiner 98k big.png, SCAR-L.png, ...
    "gunpack4": "Single Images",                 # AP-9.png, FMG-9.png, ...
    "sixguns": "6PixelGuns",                     # <Gun>/<Gun>_00.png animation frames
    "pixelguns2": "PixelGuns2/Spritesheets",     # Flare Gun.png: frames stacked, 60 x 40
    "freeguns": "free-guns-pixel-art",           # Grenade-1.png .. 3, 32 px
    "grenade": "grenade-v1",                     # grenade-v1-ad77e6ad.png: 10 x 13 frames of 300 x 200
    "dark": "DarkSpells/DarkSpells",     # DarkSpell_01/DarkSpell_01_spritesheet.png              # 1024 x 1344 sheets of 64 px icons; column 2 is chest armour
}

# The chest-armour column of the three 20set sheets, in this order: index = sheet * 21 + row.
ARMOR_SHEETS = [("20setHermit", "20setHermit.png"), ("20set", "20set.png"), ("20setsSpearmen", "20setsSpearmen.png")]

# Swords: the sheets in order, each cut into 30 icons; a sword is "sheet:index".
SWORD_SHEETS = ["File.png", "File (1).png", "File (2).png", "Hedgys_Swordtember_2026_File.png", "File_2023.png", "File_2024.png", "File_2025.png"]

# Icon cells: 44 px, room for a rifle drawn at 1x; the 32 px icons sit in the middle.
ICON_CELL = 44

# Every icon: key -> (source, which). Tiers run Worn, Iron, Steel, Runed, Gilded, Storm, Ancient.
ICONS = {}
for t, n in enumerate([41, 37, 131, 145, 153, 12, 192]):
    ICONS[f"Sword/{t}"] = ("sword", n)
for t, n in enumerate([3, 15, 22, 14, 21, 10, 17]):
    ICONS[f"Wand/{t}"] = ("staff", n)
for t, n in enumerate([23, 6, 8, 9, 17, 16, 13]):
    ICONS[f"Bow/{t}"] = ("bow", n)
for t, n in enumerate([8, 2, 10, 16, 17, 18, 11]):
    ICONS[f"Shield/{t}"] = ("shield", n)
for t, n in enumerate([23, 27, 25, 26]):
    ICONS[f"Ring/{t}"] = ("icon", n)
# The classes from slot 4 on, and the Paladin's (slot 0) weapon and relic.
for t, n in enumerate([133, 108, 98, 132, 116, 200, 4]):
    ICONS[f"Blade/{t}"] = ("sword", n)
for t, n in enumerate([143, 18, 172, 115, 197, 155, 178]):
    ICONS[f"Greatsword/{t}"] = ("sword", n)
for t, n in enumerate([30, 41, 33, 40, 31, 37, 39]):
    ICONS[f"Crossbow/{t}"] = ("bow", n)
for t, n in enumerate([36, 37, 43, 41, 45, 42, 39]):
    ICONS[f"Relic/{t}"] = ("shield", n)
for t, n in enumerate([24, 29, 22, 15, 28, 27, 26]):
    ICONS[f"Riot Shield/{t}"] = ("shield", n)
for t, n in enumerate([21, 23, 34, 35, 30, 32, 31]):
    ICONS[f"Skull/{t}"] = ("shield", n)
# Guns (side views drawn at 1x, so the cells are 44 px; pistols are doubled).
# Each tier's picture is the gun its name says (item::WEAPON_NAMES): rifles from a single-shot
# Martini-Henry up to a Gauss rifle, handguns from a flintlock to the Desert Eagle.
for t, n in enumerate(["Sniper Rifles/Martini Henry", "Rifles/Winchester", "Rifles/AK47", "Rifles/IMI Galil", "Rifles/M4A1", "Rifles/F2000", "Sniper Rifles/M82 Barrett", "Others/Gauss Gun"]):
    ICONS[f"Rifle/{t}"] = ("gun", n)
for t, n in enumerate(["Pistols/Flintlock", "Pistols/SmithWesson", "Pistols/C96", "Pistols/Luger", "rezok:M1911A1", "Pistols/Magnum", "Pistols/DesertEagle", "rezok:G17"]):
    ICONS[f"Pistol/{t}"] = ("rezok", n[6:]) if n.startswith("rezok:") else ("pistol", n)
for t, n in enumerate(["M1911A1/M1911A1", "G17/G17", "SCAR-H/SCARH", "M16A1/M16A1", "FAL/FAL", "M4A1/M4A1", "MP5/MP5"]):
    ICONS[f"Speedloader/{t}"] = ("mag", n)
# Body armour, from the chest column of the 20set sheets (0-20 robes, 21-41 samurai, 42-62 spearmen).
for t, n in enumerate([1, 3, 6, 9, 13, 16, 19]):
    ICONS[f"Robe/{t}"] = ("armor", n)
for t, n in enumerate([25, 34, 45, 36, 40, 33, 59]):
    ICONS[f"Plate/{t}"] = ("armor", n)
for t, n in enumerate([42, 11, 21, 14, 8, 31, 41]):
    ICONS[f"Leather/{t}"] = ("armor", n)
# Weapon variants (item::WEAPON_VARIANTS): "<pack>:<file>[:<crop x,y,w,h>]".
ICONS["Rifle/v1"] = ("fit", "gunpack3:Karabiner 98k big.png")
ICONS["Rifle/v2"] = ("fit", "sixguns:FAMAS/FAMAS_00.png")
ICONS["Rifle/v3"] = ("fit", "gunpack3:SCAR-L.png")
ICONS["Rifle/v4"] = ("fit", "sixguns:417/417_00.png")
ICONS["Rifle/v5"] = ("fit", "sixguns:AWP/AWP_00.png")
ICONS["Pistol/v1"] = ("fit", "pixelguns2:Flare Gun.png:0,0,60,40")
ICONS["Pistol/v2"] = ("fit", "gunpack4:AP-9.png")
ICONS["Pistol/v3"] = ("fit", "sixguns:Desert Eagle/DEagle_0.png")
# Grenades: the Mills bomb and pineapple are the segmented one, the concussion grenade the
# banded cylinder, the thermite grenade the olive one (tiers 0-2 keep painted icons).
ICONS["Grenade/0"] = ("grenade", "clay")
ICONS["Grenade/1"] = ("grenade", "powder")
ICONS["Grenade/2"] = ("grenade", "stick")
ICONS["Grenade/3"] = ("fit", "freeguns:Grenade-2.png:dark")
ICONS["Grenade/4"] = ("fit", "freeguns:Grenade-2.png")
ICONS["Grenade/5"] = ("fit", "freeguns:Grenade-3.png")
ICONS["Grenade/6"] = ("fit", "freeguns:Grenade-1.png")
ICONS["Key"] = ("icon", 19)
ICONS["potion-hp"] = ("potion", "Red")
ICONS["potion-mp"] = ("potion", "Blue")
ICONS["potion-green"] = ("potion", "Green")
ICONS["potion-purple"] = ("potion", "Purple")
ICONS["potion-yellow"] = ("potion", "Yellow")
# Gold coins (Austin's art, art-src/coins): one coin (the HUD counter, and a stack under 100),
# then bigger piles for bigger stacks (`coins/1`..`coins/4`; the client picks by amount).
ICONS["coin"] = ("coins", "coin")
ICONS["scroll"] = ("icon", 24)
ICONS["gem"] = ("icon", 6)
# Crafting materials: herb (the green leaf), ore (iron ore, shrunk from 48 px); essence is "gem".
ICONS["herb"] = ("icon", 21)
ICONS["ore"] = ("craft", "01_iron_ore")
# Spare swords and staffs, for unique items and the item thread's rarer drops.
for k, n in enumerate([0, 1, 4, 6, 21, 49, 97, 109, 114, 116, 121, 138, 157, 180, 200]):
    ICONS[f"sword-extra/{k}"] = ("sword", n)
for k, n in enumerate([2, 5, 8, 10, 11, 12, 13, 14, 16, 20, 21, 23, 24]):
    ICONS[f"staff-extra/{k}"] = ("staff", n)
for k, n in enumerate([1, 4, 6, 8, 9, 13, 15, 16, 19, 20, 21, 22, 23]):
    ICONS[f"bow-extra/{k}"] = ("bow", n)
for k, n in enumerate(range(24, 48)):
    ICONS[f"crossbow/{k}"] = ("bow", n)
for k, n in enumerate(range(36, 48)):
    ICONS[f"amulet/{k}"] = ("shield", n)
# Dungeon keys by difficulty: rusty iron for the easy dungeons, silver, then jewelled gold.
ICONS["Key/0"] = ("icon", 17)
ICONS["Key/1"] = ("icon", 18)
ICONS["Key/2"] = ("icon", 19)
# The Gold Pouch: the gold loot bag at twice its size.
ICONS["pouch"] = ("bag", "gold")
for k in range(1, 5):
    ICONS[f"coins/{k}"] = ("coins", f"coins-{k}")


def rgba(c, a=255):
    return ((c >> 16) & 255, (c >> 8) & 255, c & 255, a)


class Src:
    def __init__(self, folder):
        self.folder = folder
        self.sword_cells = None

    def path(self, key, name):
        p = os.path.join(self.folder, SRC[key], name)
        if not os.path.exists(p):
            sys.exit(f"missing: {p}")
        return p

    def swords(self):
        if self.sword_cells is None:
            cells = []
            for f in SWORD_SHEETS:
                p = os.path.join(self.folder, SRC["swords"], f)
                if not os.path.exists(p):
                    sys.exit(f"missing sword sheet: {p}")
                im = Image.open(p).convert("RGBA")
                for r in range(5):
                    for c in range(6):
                        cells.append(im.crop((c * 32, r * 32, c * 32 + 32, r * 32 + 32)))
            self.sword_cells = cells
        return self.sword_cells

    def icon(self, kind, which):
        if kind == "sword":
            return self.swords()[which]
        if kind == "staff":
            return Image.open(self.path("staffs", f"{which + 1}.png")).convert("RGBA")
        if kind == "bow":
            return Image.open(self.path("bows", f"Icon{which + 1}.png")).convert("RGBA")
        if kind == "shield":
            return Image.open(self.path("shields", f"Icon{which + 1}.png")).convert("RGBA")
        if kind == "bag":
            _, c, g = next(b for b in BAGS if b[0] == which)
            im = make_bag(c, gem=g)
            return im.resize((im.width * 2, im.height * 2), Image.NEAREST)
        if kind == "coins":
            return coin_icon(which)
        if kind == "craft":
            im = Image.open(self.path("craft", f"{which}.png")).convert("RGBA")
            return im.resize((32, 32), Image.BOX)
        if kind == "icon":
            return Image.open(self.path("icons", f"icon{which}.png")).convert("RGBA")
        if kind == "potion":
            d = os.path.join(self.folder, SRC["potions"], f"{which} potions")
            full = [f for f in os.listdir(d) if f != "empty.png" and "vazia" not in f]
            sheet = Image.open(os.path.join(d, full[0])).convert("RGBA")
            frame = sheet.crop((0, 0, 16, 16))
            return frame.resize((32, 32), Image.NEAREST)
        if kind == "gun":
            g, name = which.split("/")
            im = Image.open(self.path("guns", f"{g}/Png/{name}.png")).convert("RGBA")
            # Long guns wider than a cell are shrunk to fit (box filter, crisp alpha).
            if im.width > ICON_CELL - 4:
                k = (ICON_CELL - 4) / im.width
                im = snap_alpha(im.resize((ICON_CELL - 4, max(1, round(im.height * k))), Image.BOX))
            return pop(im)
        if kind == "grenade":
            return make_grenade(which)
        if kind == "fit":
            # Any picture from the fifth round of packs, cropped, trimmed and shrunk to fit a
            # cell. ":dark" darkens it (a second look from the same picture).
            key, name, *crop = which.split(":")
            im = Image.open(self.path(key, name)).convert("RGBA")
            if crop and crop[-1] == "dark":
                crop.pop()
                im = Image.merge("RGBA", [*(c.point(lambda v: v * 11 // 20) for c in im.split()[:3]), im.split()[3]])
            if crop:
                x, y, w, h = (int(v) for v in crop[0].split(","))
                im = im.crop((x, y, x + w, y + h))
            im = im.crop(im.getbbox())
            k = min(1.0, (ICON_CELL - 6) / im.width, (ICON_CELL - 6) / im.height)
            if im.width * 2 <= ICON_CELL - 4 and im.height * 2 <= ICON_CELL - 4:
                im = im.resize((im.width * 2, im.height * 2), Image.NEAREST)  # tiny art: double it
            elif k < 1.0:
                im = snap_alpha(im.resize((max(1, round(im.width * k)), max(1, round(im.height * k))), Image.BOX))
            return im
        if kind == "rezok":
            # Rezok's guns are drawn at twice the scale of Deymoons' doubled pistols: halve them.
            return half(Image.open(self.path("mags", f"{which}/{which}FullRightFace.png")).convert("RGBA"))
        if kind == "pistol":
            g, name = which.split("/")
            im = Image.open(self.path("guns", f"{g}/Png/{name}.png")).convert("RGBA")
            return pop(im.resize((im.width * 2, im.height * 2), Image.NEAREST))
        if kind == "mag":
            return pop(Image.open(self.path("mags", f"{which}Mag.png")).convert("RGBA"), lift=0.3)
        if kind == "armor":
            folder, name = ARMOR_SHEETS[which // 21]
            sheet = Image.open(os.path.join(self.folder, folder, name)).convert("RGBA")
            r = which % 21
            return half(sheet.crop((128, r * 64, 192, r * 64 + 64)))
        sys.exit(f"unknown icon source {kind}")


def pop(im, lift=0.55):
    """Gun art is dark gunmetal with no outline, which vanishes on a dark slot: lift the darks
    (keeping the hue) and add the dark outline the other icons have."""
    a = np.asarray(im, dtype=np.float32) / 255.0
    rgb = a[..., :3]
    rgb = 1.0 - (1.0 - rgb) ** (1.0 + lift * 1.6)
    out = np.zeros((a.shape[0] + 2, a.shape[1] + 2, 4), dtype=np.uint8)
    out[1:-1, 1:-1, :3] = np.clip(rgb * 255 + 0.5, 0, 255).astype(np.uint8)
    out[1:-1, 1:-1, 3] = np.where(a[..., 3] > 0.3, 255, 0)
    return outline(Image.fromarray(out, "RGBA"), 0x0C0A12)


def coin_icon(name):
    """Austin's gold coin art (art-src/coins, 160 px), shrunk to fit a cell."""
    im = Image.open(os.path.join(ROOT, "art-src", "coins", f"{name}.png")).convert("RGBA")
    k = (ICON_CELL - 4) / max(im.size)
    return snap_alpha(im.resize((max(1, round(im.width * k)), max(1, round(im.height * k))), Image.LANCZOS))


def patch_coins():
    """Put the coin icons into the existing item sheet (no icon packs needed): `coin` keeps
    its cell, the `coins/N` piles take free cells at the end."""
    path = os.path.join(OUT, "items", "index.json")
    with open(path) as f:
        index = json.load(f)
    cell, cols, icons = index["cell"], index["cols"], index["icons"]
    sheet = Image.open(os.path.join(OUT, "items", "icons.png")).convert("RGBA")
    for k in [k for k in ICONS if ICONS[k][0] == "coins"]:
        if k not in icons:
            icons[k] = max(icons.values()) + 1
        i = icons[k]
        rows = i // cols + 1
        if sheet.height < rows * cell:
            grown = Image.new("RGBA", (sheet.width, rows * cell))
            grown.paste(sheet, (0, 0))
            sheet = grown
        x, y = (i % cols) * cell, (i // cols) * cell
        sheet.paste(Image.new("RGBA", (cell, cell)), (x, y))
        im = coin_icon(ICONS[k][1])
        sheet.paste(im, (x + (cell - im.width) // 2, y + (cell - im.height) // 2))
    save(sheet, "items", "icons.png")
    with open(path, "w") as f:
        json.dump(index, f, indent=1)


def snap_alpha(im):
    a = np.array(im.convert("RGBA"))
    a[..., 3] = np.where(a[..., 3] >= 100, 255, 0)
    return Image.fromarray(a, "RGBA")


def half(im):
    """64 px pixel art to 32 px: average each 2 x 2 block, then snap alpha so edges stay crisp."""
    a = np.asarray(im, dtype=np.float32) / 255.0
    h, w = a.shape[0] // 2, a.shape[1] // 2
    blocks = a[: h * 2, : w * 2].reshape(h, 2, w, 2, 4)
    alpha = blocks[..., 3].mean(axis=(1, 3))
    weight = blocks[..., 3:4]
    rgb = (blocks[..., :3] * weight).sum(axis=(1, 3)) / np.maximum(weight.sum(axis=(1, 3)), 1e-6)
    out = np.zeros((h, w, 4), dtype=np.uint8)
    out[..., :3] = np.clip(rgb * 255 + 0.5, 0, 255).astype(np.uint8)
    out[..., 3] = np.where(alpha >= 0.4, 255, 0)
    return Image.fromarray(out, "RGBA")


# ---- Pixel art drawn here ---------------------------------------------------------------------

def ramp(base, n=5):
    """Dark to light shades of a colour, with a slight hue shift (shadows cooler, lights warmer)."""
    r, g, b = (base >> 16) & 255, (base >> 8) & 255, base & 255
    out = []
    for k in range(n):
        t = k / (n - 1)
        f = 0.35 + 0.95 * t
        rr = min(255, int(r * f + (255 - r) * max(0, t - 0.75) * 1.2 + (12 if t > 0.5 else -6)))
        gg = min(255, int(g * f + (255 - g) * max(0, t - 0.75) * 1.2))
        bb = min(255, int(b * f + (255 - b) * max(0, t - 0.75) * 1.2 + (14 if t < 0.5 else -4)))
        out.append((max(0, rr) << 16) | (max(0, gg) << 8) | max(0, bb))
    return out


def outline(img, color=0x1A1220):
    """Add a 1 px dark outline around every opaque pixel (4-neighbour)."""
    a = np.array(img)
    solid = a[:, :, 3] > 0
    grow = np.zeros_like(solid)
    grow[1:, :] |= solid[:-1, :]
    grow[:-1, :] |= solid[1:, :]
    grow[:, 1:] |= solid[:, :-1]
    grow[:, :-1] |= solid[:, 1:]
    edge = grow & ~solid
    a[edge] = rgba(color)
    return Image.fromarray(a)


def shade_shape(w, h, inside, normal, colors, light=(-0.55, -0.7, 0.45)):
    """Fill a shape with a lit ramp: `inside(x, y)` in pixel centres, `normal(x, y)` its
    surface normal. Quantised to the ramp so it stays pixel art."""
    img = Image.new("RGBA", (w, h))
    px = img.load()
    lx, ly, lz = light
    ln = math.sqrt(lx * lx + ly * ly + lz * lz)
    for y in range(h):
        for x in range(w):
            cx, cy = x + 0.5, y + 0.5
            if not inside(cx, cy):
                continue
            nx, ny, nz = normal(cx, cy)
            d = max(0.0, (nx * lx + ny * ly + nz * lz) / ln)
            # Ordered dither between neighbouring shades keeps gradients crisp.
            bayer = [[0, 2], [3, 1]][y % 2][x % 2] / 4.0 - 0.375
            k = int(max(0, min(len(colors) - 1, d * (len(colors) - 0.01) + bayer * 0.5)))
            px[x, y] = rgba(colors[k])
    return img


def make_grenade(which):
    """The early grenades, 26 x 30: "clay" (a fired clay pot with a cloth fuse), "powder" (a
    black iron ball with a lit fuse), "stick" (a tin head on a wooden handle)."""
    w, h = 26, 30
    def ball(cx, cy, r, colors):
        return shade_shape(w, h, lambda x, y: (x - cx) ** 2 + (y - cy) ** 2 < r * r,
                           lambda x, y: ((x - cx) / r, (y - cy) / r, math.sqrt(max(0.0, 1 - ((x - cx) / r) ** 2 - ((y - cy) / r) ** 2))), colors)
    if which == "clay":
        img = ball(13, 18, 9.5, ramp(0xA8603A))
        neck = shade_shape(w, h, lambda x, y: abs(x - 13) < 3.2 and 6.5 < y < 11, lambda x, y: ((x - 13) / 3.2, 0, 0.8), ramp(0x8A4A2A))
        img.alpha_composite(neck)
        px = img.load()
        for x in range(9, 18):
            px[x, 13] = rgba(0x6A3A20)
        for x, y in [(13, 6), (13, 5), (14, 4), (15, 3), (14, 2)]:
            px[x, y] = rgba(0xE8DCC0)
        px[15, 2] = rgba(0xFFB040)
    elif which == "powder":
        img = ball(12, 18, 9.5, ramp(0x3A3A44))
        cap = shade_shape(w, h, lambda x, y: abs(x - 14) < 2.6 and 7 < y < 10.5, lambda x, y: (0, -0.6, 0.8), ramp(0x8A7A5A))
        img.alpha_composite(cap)
        px = img.load()
        for x, y in [(15, 6), (16, 5), (17, 4), (18, 3)]:
            px[x, y] = rgba(0xC8B890)
        for x, y, c in [(19, 2, 0xFFE070), (20, 1, 0xFF8A2A), (18, 1, 0xFFB040), (20, 3, 0xFF6A1A), (21, 2, 0xFFF0A0)]:
            px[x, y] = rgba(c)
    else:
        img = Image.new("RGBA", (w, h))
        handle = shade_shape(w, h, lambda x, y: abs(x - 13) < 2.2 and 13 < y < 29, lambda x, y: ((x - 13) / 2.2, 0, 0.8), ramp(0x9A6A3A))
        head = shade_shape(w, h, lambda x, y: abs(x - 13) < 5.5 and 2 < y < 14, lambda x, y: ((x - 13) / 5.5, 0, 0.8), ramp(0x5A6A4A))
        img.alpha_composite(handle)
        img.alpha_composite(head)
        px = img.load()
        for x in range(8, 19):
            px[x, 12] = rgba(0x3A4430)
        px[13, 28] = rgba(0xD8D0B8)
    return outline(img)


def make_bag(base, tie=0x6A4A2A, gem=None):
    """A tied loot sack, 18 x 18, lit from the top left."""
    w = h = 18
    cx, cy, rx, ry = 9.0, 11.6, 6.6, 5.6
    colors = ramp(base)

    def inside(x, y):
        body = ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 < 1.0
        neck = abs(x - 9.0) < 2.2 + max(0, 6.5 - y) * 0.55 and 2.2 < y < 7.5
        return body or neck

    def normal(x, y):
        if y < 6.8:
            nx = (x - 9.0) / 3.5
            return nx, -0.3, max(0.1, 1 - abs(nx))
        nx, ny = (x - cx) / rx, (y - cy) / ry
        nz = math.sqrt(max(0.0, 1 - nx * nx - ny * ny))
        return nx, ny, nz

    img = shade_shape(w, h, inside, normal, colors)
    px = img.load()
    # The cord round the neck.
    for x in range(6, 13):
        px[x, 6] = rgba(tie)
    px[12, 7] = rgba(tie)
    px[13, 8] = rgba(tie)
    # A stitched seam and a glint.
    for y in range(9, 15, 2):
        px[6, y] = rgba(colors[0])
    px[7, 9] = rgba(colors[-1])
    if gem:
        px[9, 11] = rgba(gem)
        px[9, 12] = rgba(ramp(gem)[1])
        px[8, 11] = rgba(ramp(gem)[4])
    return outline(img)


# RotMG-style: the bag's colour tells the best thing inside.
BAGS = [
    ("brown", 0x8A5A32, None),
    ("pink", 0xD86A9A, None),
    ("purple", 0x8A4AD0, None),
    ("cyan", 0x3AB8D0, 0xE8FFFF),
    ("blue", 0x3A5AE0, 0xFFE066),
    ("white", 0xE8E8F0, 0xFF6A4A),
    ("gold", 0xE0A830, 0xFFFFFF),
]


def make_stall(stripe, cloth, goods):
    """A market stall, as two frames drawn around the keeper: the back (posts and a striped
    awning) before them, the front (counter, cloth, wares) after. 64 x 64, feet at (32, 60)."""
    W, H = 64, 64
    back = np.zeros((H, W, 4), np.uint8)
    front = np.zeros((H, W, 4), np.uint8)
    wood = [rgba(c) for c in (0x3A2414, 0x5A3820, 0x7A4E2C, 0x9C6A3C, 0xC08A52)]

    def post(a, x0, y0, y1):
        a[y0:y1, x0:x0 + 3] = wood[1]
        a[y0:y1, x0] = wood[2]
        a[y0:y1, x0 + 2] = wood[0]

    # Back: two tall posts and the awning across their tops, sloping down to the front.
    post(back, 7, 12, 60)
    post(back, 54, 12, 60)
    red, cream = ramp(stripe[0], 3), ramp(stripe[1], 3)
    for y in range(4, 22):
        lean = (21 - y) // 3               # the roof leans back as it rises
        x0, x1 = 3 + lean, 61 - lean
        for x in range(x0, x1):
            band = (((x + (21 - y) // 2) if y < 18 else x) // 6) % 2   # a straight valance below
            shade = 2 if y < 10 else 1
            back[y, x] = rgba((red if band == 0 else cream)[shade])
    # The scalloped edge: one tongue a stripe.
    for x in range(3, 61):
        band = ((x) // 6) % 2
        depth = int(3 - abs((x % 6) - 2.5) // 1.4)
        for y in range(22, 22 + depth):
            back[y, x] = rgba((red if band == 0 else cream)[0 if y == 21 + depth else 1])
    back[17, 4:60] = rgba(red[0])             # the fold between roof and valance
    back[3, 10:54] = wood[0]                  # ridge beam
    # Front: counter on two legs, a cloth hanging from it, wares on top.
    post(front, 9, 36, 60)
    post(front, 52, 36, 60)
    front[33:36, 6:58] = wood[4]              # top board, lit
    front[36:38, 6:58] = wood[2]              # its front edge
    front[38, 6:58] = wood[0]
    for x in range(6, 58, 9):                 # plank joints
        front[33:36, x] = wood[3]
    cl = ramp(cloth, 4)
    for y in range(39, 54):
        for x in range(12, 52):
            fold = (x - 12) % 8
            front[y, x] = rgba(cl[1] if fold in (0, 7) else (cl[3] if fold == 3 else cl[2]))
    for x in range(12, 52, 4):                # a stitched hem
        front[52, x:x + 2] = rgba(cl[0])
    rng = np.random.default_rng(7)
    for i, (gx, gc) in enumerate(goods):      # round wares: fruit, bread, potions
        g = ramp(gc, 3)
        for dy in range(-2, 2):
            for dx in range(-2, 3):
                if dx * dx + dy * dy <= 5:
                    front[32 + dy, gx + dx] = rgba(g[2] if (dx < 0 and dy < 0) else g[1])
        front[33, gx - 1:gx + 2] = rgba(g[0])
    return outline(Image.fromarray(back, "RGBA"), 0x1A0F0A), outline(Image.fromarray(front, "RGBA"), 0x1A0F0A)


def make_chest(open_):
    """A banded wooden chest, 22 x 20, closed or open."""
    w, h = 22, 20
    img = Image.new("RGBA", (w, h))
    px = img.load()
    wood = ramp(0x8A5430)
    iron = ramp(0x8C8C9A)
    gold = ramp(0xE0B040)
    top = 6
    # Body.
    for y in range(9, 19):
        for x in range(2, 20):
            k = 2 if y < 12 else 1 if y < 17 else 0
            if x in (2, 19):
                k = 0
            if y in (11, 15):
                k = max(0, k - 1)
            px[x, y] = rgba(wood[k])
    # Iron bands.
    for y in range(9, 19):
        for x in (5, 16):
            px[x, y] = rgba(iron[2 if y < 13 else 1])
        px[6, y] = rgba(iron[0])
        px[17, y] = rgba(iron[0])
    if not open_:
        # Domed lid.
        for y in range(3, 9):
            span = 9 - (3 if y == 3 else 1 if y == 4 else 0)
            for x in range(11 - span, 11 + span):
                k = 4 if y == 3 else 3 if y < 6 else 2
                if x <= 11 - span or x >= 10 + span:
                    k = 1
                px[x, y] = rgba(wood[k])
            for x in (5, 16):
                px[x, y] = rgba(iron[3 if y < 6 else 2])
        for x in range(2, 20):
            px[x, 8] = rgba(wood[0])
        # Lock.
        for y in range(7, 11):
            for x in range(10, 12):
                px[x, y] = rgba(gold[3 if y < 9 else 2])
        px[10, 9] = rgba(0x2A1A10)
    else:
        # Lid thrown back, the inside dark with a glow of gold.
        for y in range(1, 5):
            for x in range(3, 19):
                px[x, y] = rgba(wood[1 if y < 3 else 0])
            for x in (5, 16):
                px[x, y] = rgba(iron[1])
        for y in range(5, 9):
            for x in range(2, 20):
                px[x, y] = rgba(0x2A1810)
        for x in range(4, 18):
            px[x, 8] = rgba(gold[3] if x % 3 else gold[4])
            px[x, 7] = rgba(gold[2] if x % 2 else 0x2A1810)
        px[9, 6] = rgba(gold[4])
        px[13, 6] = rgba(gold[3])
    return outline(img)


def make_warp(frames=12):
    """A beam of light with motes rising: 24 x 56 frames, white (tinted at runtime). The
    client plays it forwards for warping up (leaving) and backwards for warping in."""
    w, h = 24, 56
    out = []
    rnd = np.random.RandomState(7)
    motes = [(rnd.uniform(3, 21), rnd.uniform(0, 1), rnd.uniform(0.6, 1.3)) for _ in range(14)]
    for f in range(frames):
        t = f / (frames - 1)
        img = Image.new("RGBA", (w, h))
        px = img.load()
        # The beam: wide and bright at first, then a thin line that fades up.
        width = 8.5 * (1 - t) ** 0.6 + 1.0
        bottom = h - 4
        top = int((1 - min(1, t * 2.5)) * (h - 8))
        for y in range(top, bottom):
            for x in range(w):
                dx = abs(x + 0.5 - w / 2)
                if dx > width:
                    continue
                core = 1 - dx / width
                v = core * (1 - t * 0.85) * (0.7 + 0.3 * (y - top) / max(1, bottom - top))
                k = int(min(3, v * 5.5 + 0.4))
                if k <= 0:
                    continue
                px[x, y] = rgba([0, 0x7A7A90, 0xBEBED2, 0xFFFFFF][k], [0, 150, 215, 255][k])
        # Ground ring at the feet.
        r = 4 + t * 7
        for a in range(48):
            x = int(w / 2 + math.cos(a / 48 * math.tau) * r)
            y = int(bottom + math.sin(a / 48 * math.tau) * r * 0.4)
            if 0 <= x < w and 0 <= y < h and t < 0.85:
                px[x, y] = rgba(0xFFFFFF, int(250 * (1 - t)))
        # Motes rising.
        for mx, off, speed in motes:
            y = bottom - ((t * speed + off) % 1.0) * (h - 6)
            if t < 0.95 and 0 <= int(y) < h:
                px[int(mx), int(y)] = rgba(0xFFFFFF)
                if int(y) + 1 < h:
                    px[int(mx), int(y) + 1] = rgba(0xBEBED2, 200)
        out.append(img)
    return out


def make_sparkle(frames=10):
    """A burst of sparkles and a rising ring, for drinking a potion: 32 x 40, white."""
    w, h = 32, 40
    out = []
    rnd = np.random.RandomState(3)
    pts = [(rnd.uniform(4, 28), rnd.uniform(14, 36), rnd.uniform(0.0, 0.5)) for _ in range(12)]
    for f in range(frames):
        t = f / (frames - 1)
        img = Image.new("RGBA", (w, h))
        px = img.load()
        # A ring that rises up the body.
        cy = 34 - t * 26
        r = 9 - t * 3
        for a in range(64):
            x = int(16 + math.cos(a / 64 * math.tau) * r)
            y = int(cy + math.sin(a / 64 * math.tau) * r * 0.35)
            if 0 <= x < w and 0 <= y < h:
                px[x, y] = rgba(0xFFFFFF if a % 8 < 5 else 0xBEBED2, int(240 * (1 - t * 0.7)))
        # Plus-shaped twinkles.
        for x0, y0, start in pts:
            life = (t - start) / 0.5
            if 0 <= life <= 1:
                y = int(y0 - life * 10)
                x = int(x0)
                size = 1 if life < 0.3 or life > 0.75 else 2
                for dx, dy in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)][: 5 if size > 1 else 1]:
                    if 0 <= x + dx < w and 0 <= y + dy < h:
                        px[x + dx, y + dy] = rgba(0xFFFFFF)
        out.append(img)
    return out


def make_rifle_round(frames=2):
    """A bright tracer, 20 x 5, pointing right."""
    out = []
    for f in range(frames):
        img = Image.new("RGBA", (20, 5))
        px = img.load()
        for x in range(20):
            t = x / 19
            k = int(t * 4.0)
            col = [0x7A3A10, 0xC86A20, 0xFFB040, 0xFFE8A0, 0xFFFFFF][min(4, k)]
            a = int(60 + 195 * t)
            px[x, 2] = rgba(col, a)
            if t > 0.55 + 0.05 * f:
                px[x, 1] = rgba(0xFFB040, a // 2)
                px[x, 3] = rgba(0xFFB040, a // 2)
        px[19, 2] = rgba(0xFFFFFF)
        px[18, 1] = rgba(0xFFE8A0)
        px[18, 3] = rgba(0xFFE8A0)
        out.append(img)
    return out


def make_tracer(tail, mid, head, length=20, thick=1, frames=2, crackle=None, seed=1):
    """A tracer pointing right: a tail fading in from `tail` through `mid` to a white-hot
    `head`. `thick` widens the core (1, 2 or 3 rows each side lit); `crackle`, a colour, adds
    flickering sparks around it (electric or burning rounds). Height 9 so wide ones fit."""
    import random
    out = []
    for f in range(frames):
        rnd = random.Random(seed * 100 + f)
        img = Image.new("RGBA", (length, 9))
        px = img.load()
        for x in range(length):
            t = x / (length - 1)
            col = tail if t < 0.35 else mid if t < 0.8 else head
            a = int(50 + 205 * t)
            px[x, 4] = rgba(col, a)
            for k in range(1, thick + 1):
                if t > 0.25 + 0.18 * k + 0.04 * f:
                    px[x, 4 - k] = rgba(mid, a * (thick + 1 - k) // (thick + 1))
                    px[x, 4 + k] = rgba(mid, a * (thick + 1 - k) // (thick + 1))
        px[length - 1, 4] = rgba(0xFFFFFF)
        for k in range(1, thick + 1):
            px[length - 1 - k, 4 - 1] = rgba(head)
            px[length - 1 - k, 4 + 1] = rgba(head)
        if crackle is not None:
            for _ in range(5):
                x, y = rnd.randrange(length // 3, length), rnd.choice([1, 2, 6, 7])
                px[x, y] = rgba(crackle, 220)
        out.append(img)
    return out


def make_ball_round(frames=2):
    """A lead ball from a flintlock: a grey ball with a puff of smoke behind it, 16 x 9."""
    out = []
    for f in range(frames):
        img = Image.new("RGBA", (16, 9))
        px = img.load()
        for x in range(11):
            a = int(25 + 70 * x / 10) - 10 * f
            for y in (3, 4, 5) if x > 3 else (4,):
                px[x, y + (1 if (x + f) % 4 == 0 else 0) - (1 if (x + f) % 4 == 2 else 0)] = rgba(0xB8B4AC, max(0, a))
        for (x, y), c in {(12, 3): 0x8C8C90, (13, 3): 0xA8A8AE, (11, 4): 0x6E6E74, (12, 4): 0xC8C8D0, (13, 4): 0xE8E8F0, (14, 4): 0xA8A8AE, (12, 5): 0x6E6E74, (13, 5): 0x8C8C90}.items():
            px[x, y] = rgba(c)
        out.append(img)
    return out


# Weapon projectile looks (world.json `weapon_fx`): file name -> frames.
def weapon_fx_art():
    return {
        "BrassRound": make_tracer(0x6A4A1A, 0xC8A040, 0xFFE6A0, length=14),
        "GreenTracer": make_tracer(0x1A5A2A, 0x4AE06A, 0xD8FFD0, length=22),
        "HeavyRound": make_tracer(0x7A1A10, 0xFF6A3A, 0xFFF0D0, length=28, thick=2),
        "FullAutoRound": make_tracer(0x7A4A00, 0xFFC020, 0xFFFFE0, length=24, thick=2, frames=3, crackle=0xFFE070, seed=3),
        "FrostRound": make_tracer(0x1A4A6A, 0x7AE0FF, 0xF0FFFF, length=20, frames=3, crackle=0xD0F8FF, seed=5),
        "HexRound": make_tracer(0x3A1A5A, 0xB070FF, 0xF0E0FF, length=20, frames=3, crackle=0xD8A8FF, seed=9),
        "RendRound": make_tracer(0x5A0A0A, 0xE03A3A, 0xFFD0D0, length=20, frames=2, crackle=0xFF7070, seed=11),
        "MagnumRound": make_tracer(0x7A3A10, 0xFFA040, 0xFFF8E0, length=18, thick=2),
        "DeadEyeRound": make_tracer(0x5A0A1A, 0xFF3A5A, 0xFFE0E8, length=22, thick=2, frames=3, crackle=0xFF8AA0, seed=13),
        "BallRound": make_ball_round(),
        # Weapon variants (item::WEAPON_VARIANTS), each with a look of its own.
        "KarRound": make_tracer(0x4A3A2A, 0xB8B0A0, 0xFFFFF0, length=16),
        "FamasRound": make_tracer(0x10306A, 0x4A8AFF, 0xE0F0FF, length=20),
        "ScarRound": make_tracer(0x5A4A20, 0xE0C060, 0xFFFFE0, length=22, thick=2),
        "HkRound": make_tracer(0x5A5A5A, 0xE8E8E8, 0xFFFFFF, length=24, thick=2, frames=3, crackle=0xFFFFFF, seed=17),
        "AwpRound": make_tracer(0x0A2A3A, 0x5AE0E0, 0xFFFFFF, length=32, thick=2, frames=3, crackle=0xA0FFFF, seed=19),
        "FlareRound": make_flare_round(),
        "Ap9Round": make_tracer(0x0A3A3A, 0x3AE0C0, 0xE0FFF8, length=12, frames=3, crackle=0x8AFFE0, seed=23),
        "GoldRound": make_tracer(0x6A4A00, 0xFFD040, 0xFFFFE0, length=20, thick=2, frames=3, crackle=0xFFE890, seed=29),
    }


def make_flare_round(frames=3):
    """A burning flare: a hot red-orange ball with a smoky, sparking trail, 20 x 9."""
    import random
    out = []
    for f in range(frames):
        rnd = random.Random(31 + f)
        img = Image.new("RGBA", (20, 9))
        px = img.load()
        for x in range(14):
            a = int(30 + 120 * x / 13)
            px[x, 4 + rnd.choice([-1, 0, 0, 1])] = rgba(0xFF5A2A if x > 8 else 0x8A3A2A, a)
        for _ in range(4):
            px[rnd.randrange(2, 14), rnd.choice([2, 3, 5, 6])] = rgba(0xFFC060, 200)
        for dx in range(-2, 3):
            for dy in range(-2, 3):
                d = dx * dx + dy * dy
                if d <= 5:
                    px[16 + dx, 4 + dy] = rgba(0xFFFFE0 if d == 0 else 0xFFB040 if d <= 2 else 0xFF4A1A, 255 if d <= 2 else 200 - 40 * f)
        out.append(img)
    return out


def make_frag_shard(frames=4):
    """A spinning hot metal shard, 9 x 9."""
    out = []
    for f in range(frames):
        img = Image.new("RGBA", (9, 9))
        px = img.load()
        a = f / frames * math.pi
        for k in range(-3, 4):
            x, y = int(round(4 + math.cos(a) * k)), int(round(4 + math.sin(a) * k * 0.6))
            px[x, y] = rgba(0x9A9AA8 if abs(k) > 1 else 0xE0E0EA)
        px[4, 4] = rgba(0xFFB040)
        out.append(outline(img, 0x3A1A0A))
    return out


# ---- Interface frames ---------------------------------------------------------------------------
# Nine-slice frames: a corner of `c` pixels at each corner, edges that repeat along their length,
# and a middle of one colour. The client (crates/client/src/skin.rs) reads them.

def frame9(size, c, layers, fill, stud=None, sides=None):
    """`layers`: colours from the outside in, one per pixel of border. `sides` overrides the
    colour of a layer on a side: {(layer, "top"|"left"|"bottom"|"right"): colour}."""
    img = Image.new("RGBA", (size, size))
    px = img.load()
    n = len(layers)
    sides = sides or {}
    for y in range(size):
        for x in range(size):
            d = min(x, y, size - 1 - x, size - 1 - y)
            if d >= n:
                px[x, y] = rgba(fill[0], fill[1])
                continue
            side = "top" if d == y else "left" if d == x else "bottom" if d == size - 1 - y else "right"
            col = sides.get((d, side), layers[d])
            if col is None:
                continue
            px[x, y] = rgba(col)
    # Round the outermost corner pixel off.
    for (x, y) in [(0, 0), (size - 1, 0), (0, size - 1), (size - 1, size - 1)]:
        px[x, y] = (0, 0, 0, 0)
    if stud:
        hi, mid, lo = stud
        for (cx, cy) in [(c // 2, c // 2), (size - 1 - c // 2, c // 2), (c // 2, size - 1 - c // 2), (size - 1 - c // 2, size - 1 - c // 2)]:
            for dx, dy, col in [(0, -1, hi), (-1, 0, hi), (0, 0, mid), (1, 0, lo), (0, 1, lo)]:
                px[cx + dx, cy + dy] = rgba(col)
            px[cx - 1, cy - 1] = rgba(0x05080C)
            px[cx + 1, cy + 1] = rgba(0x05080C)
            px[cx + 1, cy - 1] = rgba(0x05080C)
            px[cx - 1, cy + 1] = rgba(0x05080C)
    return img


GOLD = (0xF2D48A, 0xC89A4A, 0x6A4A22)


def rounded(size, c, radius, rings, fill, top_light=None, bottom_dark=None):
    """A rounded nine-slice frame: `rings` colours from the outside in (one pixel each),
    corners rounded by `radius`, `fill` (colour, alpha) inside. `top_light`/`bottom_dark`
    tint the innermost ring's top and bottom rows (a bevel)."""
    img = Image.new("RGBA", (size, size))
    px = img.load()
    n = len(rings)
    r = radius
    for y in range(size):
        for x in range(size):
            # Distance in from the rounded edge.
            cx = min(x, size - 1 - x)
            cy = min(y, size - 1 - y)
            if cx < r and cy < r:
                dx, dy = r - cx - 0.5, r - cy - 0.5
                d = r - (dx * dx + dy * dy) ** 0.5
            else:
                d = min(cx, cy)
            if d < -0.2:
                continue
            k = int(max(d, 0))
            if k < n:
                col = rings[k]
                if k == n - 1 and top_light is not None and y == min(y, size - 1 - y) and cy == k:
                    col = top_light
                if k == n - 1 and bottom_dark is not None and y > size // 2 and cy == k:
                    col = bottom_dark
                a = 255 if d >= 0.5 else int(255 * (d + 0.7) / 1.2)
                px[x, y] = rgba(col, max(0, min(255, a)))
            else:
                px[x, y] = rgba(fill[0], fill[1])
    return img


GOLD = (0xF2D48A, 0xC89A4A, 0x6A4A22)


def make_ui():
    """The interface frames (2026-12-11, second pass): modern dark slate. Austin did not want
    gold rings round everything: flat slate panels with a one-pixel cool edge, slots as
    darker wells, the hovered slot and buttons lit in a soft blue-grey."""
    out = {}
    INK = 0x07090C
    SLATE, SLATE_2, EDGE, EDGE_HI = 0x161B22, 0x1C222B, 0x2C3440, 0x4A5666
    out["panel"] = (rounded(32, 10, 6, [INK, EDGE, SLATE_2], (SLATE, 246), top_light=0x232A34), 10)
    out["box"] = (rounded(16, 5, 4, [INK, EDGE, SLATE_2], (0x14181F, 244)), 5)
    out["slot"] = (rounded(20, 5, 4, [INK, 0x232A34, 0x0C0F14], (0x0F1318, 255), top_light=0x0A0D11, bottom_dark=0x1A2029), 5)
    out["slot-hot"] = (rounded(20, 5, 4, [INK, 0x6A7A8E, 0x0E1218], (0x1A212A, 255), top_light=0x10141A, bottom_dark=0x262E3A), 5)
    out["slot-loot"] = (rounded(20, 5, 4, [INK, 0x3A3428, 0x0E0D0A], (0x15140F, 255), bottom_dark=0x221F17), 5)
    out["button"] = (rounded(20, 5, 4, [INK, EDGE, 0x222933], (0x1B2129, 255), top_light=0x29313C, bottom_dark=0x12161C), 5)
    out["button-hot"] = (rounded(20, 5, 4, [INK, EDGE_HI, 0x2E3743], (0x252D38, 255), top_light=0x3A4552, bottom_dark=0x181D24), 5)
    out["button-off"] = (rounded(20, 5, 4, [INK, 0x20252D, 0x161A20], (0x12151A, 255)), 5)
    out["bar"] = (rounded(12, 3, 3, [INK, 0x252C36, 0x05070A], (0x07090C, 255)), 3)
    return out


def make_cursors():
    """Mouse cursors, 17 x 17 px (drawn at 2x): name, image, hot spot. Bright cores with a
    black rim so they show on grass, stone, water and the dark panels alike."""
    N = 17
    out = []

    def canvas():
        return np.zeros((N, N, 4), np.uint8)

    def put(a, pts, col):
        for x, y in pts:
            if 0 <= x < N and 0 <= y < N:
                a[y, x] = rgba(col)

    def rim(a):
        return outline(Image.fromarray(a, "RGBA"), 0x000000)

    c = 8
    # A plus with a gap in the middle and a centre dot.
    for name, col, dot in [("White cross", 0xFFFFFF, 0xFFFFFF), ("Gold cross", 0xFFD24A, 0xFF5A3A), ("Green cross", 0x7CFF6A, 0xFFFFFF)]:
        a = canvas()
        arms = [(c, y) for y in list(range(2, 6)) + list(range(11, 15))] + [(x, c) for x in list(range(2, 6)) + list(range(11, 15))]
        put(a, arms, col)
        put(a, [(c, c)], dot)
        out.append((name, rim(a), (c, c)))
    # A ring reticle with ticks.
    a = canvas()
    ring = set()
    for t in range(64):
        ang = t / 64 * 2 * math.pi
        ring.add((round(c + 5.4 * math.cos(ang)), round(c + 5.4 * math.sin(ang))))
    put(a, ring, 0x7FE4FF)
    put(a, [(c, 1), (c, 15), (1, c), (15, c)], 0x7FE4FF)
    put(a, [(c, c)], 0xFFFFFF)
    out.append(("Blue ring", rim(a), (c, c)))
    # Corner brackets round a red dot.
    a = canvas()
    for sx in (-1, 1):
        for sy in (-1, 1):
            cx, cy = c + sx * 5, c + sy * 5
            put(a, [(cx, cy), (cx - sx, cy), (cx - 2 * sx, cy), (cx, cy - sy), (cx, cy - 2 * sy)], 0xFFFFFF)
    put(a, [(c, c), (c - 1, c), (c + 1, c), (c, c - 1), (c, c + 1)], 0xFF3A3A)
    out.append(("Red dot", rim(a), (c, c)))
    # An arrow pointer, gold with a light edge.
    rows = ["X", "XX", "XOX", "XOOX", "XOOOX", "XOOOOX", "XOOOOOX", "XOOOOOOX", "XOOOOOOOX", "XOOOOXXXX", "XOOXOX", "XOX XOX", "XX  XOX", "X    XOX", "     XX"]
    a = canvas()
    for y, row in enumerate(rows):
        for x, ch in enumerate(row):
            if ch == "X":
                put(a, [(x + 1, y + 1)], 0xFFF2C0)
            elif ch == "O":
                put(a, [(x + 1, y + 1)], 0xE8A630 if y > 5 else 0xFFD24A)
    out.append(("Arrow", rim(a), (1, 1)))
    return out


TAB_ICON = 26


def make_tab_icons(src):
    """Side-panel tab icons, TAB_ICON px, drawn at 1x: inventory (a backpack), equipment (the
    iron helm from the 96 px armour pack), stats (rising bars), social (two people). Each is
    painted at 4x and scaled down, so it reads as smooth as the item art."""
    from PIL import ImageDraw
    B = TAB_ICON * 4

    def finish(big):
        im = big.resize((TAB_ICON, TAB_ICON), Image.LANCZOS)
        a = np.array(im)
        a[a[:, :, 3] < 40] = 0
        a[:, :, 3] = np.where(a[:, :, 3] > 0, np.maximum(a[:, :, 3], 200), 0)
        return outline(Image.fromarray(a), 0x05080C)

    def canvas():
        im = Image.new("RGBA", (B, B))
        return im, ImageDraw.Draw(im)

    out = []
    # A backpack: body, flap, pocket, buckle and straps.
    im, d = canvas()
    d.rounded_rectangle((18, 26, 86, 98), 16, fill=(122, 78, 44, 255), outline=(62, 36, 20, 255), width=4)
    d.rounded_rectangle((24, 30, 50, 94), 10, fill=(146, 96, 56, 255))
    d.rounded_rectangle((30, 62, 74, 92), 8, fill=(104, 64, 34, 255), outline=(62, 36, 20, 255), width=3)
    d.pieslice((16, 10, 88, 66), 180, 360, fill=(150, 98, 54, 255), outline=(62, 36, 20, 255), width=4)
    d.rectangle((18, 36, 86, 44), fill=(150, 98, 54, 255))
    d.line((18, 42, 86, 42), fill=(62, 36, 20, 255), width=4)
    d.rounded_rectangle((44, 34, 60, 52), 4, fill=(232, 190, 80, 255), outline=(120, 84, 24, 255), width=3)
    d.arc((34, 2, 70, 30), 180, 360, fill=(84, 52, 28, 255), width=6)
    out.append(("inventory", finish(im)))

    # Equipment: Austin's iron helm.
    helm = Image.open(os.path.join(src.folder, "RPG-Armor-Shields-Icons-96px-FREE-Sample/RPG-Armor-Shields-Icons-96px-FREE-Sample/sprites/1x/02_iron_helm.png")).convert("RGBA")
    helm = helm.crop(helm.getbbox())
    k = (B - 6) / max(helm.size)
    helm = helm.resize((round(helm.width * k), round(helm.height * k)), Image.LANCZOS)
    im = Image.new("RGBA", (B, B))
    im.alpha_composite(helm, ((B - helm.width) // 2, (B - helm.height) // 2))
    out.append(("equipment", finish(im)))

    # Stats: three rising bars over a base line.
    im, d = canvas()
    for i, (h, c, dark) in enumerate([(34, (210, 70, 60), (120, 30, 26)), (58, (70, 140, 230), (30, 70, 130)), (82, (110, 210, 90), (50, 110, 40))]):
        x = 12 + i * 28
        d.rounded_rectangle((x, 94 - h, x + 22, 94), 4, fill=c + (255,), outline=dark + (255,), width=4)
        d.rectangle((x + 5, 98 - h, x + 9, 90), fill=tuple(min(255, v + 70) for v in c) + (255,))
    d.rectangle((6, 94, 98, 100), fill=(220, 200, 150, 255))
    out.append(("stats", finish(im)))

    # Social: two people, one behind the other.
    im, d = canvas()
    for (cx, cy, body, skin, dark) in [(64, 30, (60, 110, 200), (236, 196, 160), (24, 50, 100)), (40, 40, (210, 150, 50), (244, 206, 170), (110, 70, 20))]:
        d.pieslice((cx - 26, cy + 28, cx + 26, cy + 92), 180, 360, fill=body + (255,), outline=dark + (255,), width=4)
        d.rectangle((cx - 26, cy + 58, cx + 26, cy + 66), fill=body + (255,))
        d.ellipse((cx - 15, cy - 6, cx + 15, cy + 26), fill=skin + (255,), outline=dark + (255,), width=4)
    out.append(("social", finish(im)))
    return out

def coin_pile(src, n):
    """The coin pack draws at 4x on a 256 px canvas: take it back to its own pixels."""
    p = os.path.join(src.folder, SRC["coins"], f"coin{n}.png")
    if not os.path.exists(p):
        sys.exit(f"missing: {p}")
    im = Image.open(p).convert("RGBA")
    im = im.crop(im.getbbox())
    return im.resize((im.width // 4, im.height // 4), Image.NEAREST)


def strip(frames):
    w, h = frames[0].size
    s = Image.new("RGBA", (w * len(frames), h))
    for i, f in enumerate(frames):
        s.paste(f, (i * w, 0))
    return s


def save(img, *path):
    p = os.path.join(OUT, *path)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    img.save(p, optimize=True)


def save_ui():
    """Interface frames, and their index."""
    ui = {}
    for name, (img, corner) in make_ui().items():
        save(img, "ui", f"{name}.png")
        ui[name] = {"file": f"ui/{name}.png", "corner": corner}
    with open(os.path.join(OUT, "ui", "index.json"), "w") as f:
        json.dump(ui, f, indent=1)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--src", help="folder holding the unpacked icon packs")
    ap.add_argument("--ui-only", action="store_true", help="only remake the interface frames")
    ap.add_argument("--coins-only", action="store_true", help="only put the gold coin icons into the item sheet")
    args = ap.parse_args()
    if args.coins_only:
        patch_coins()
        return
    if args.ui_only:
        save_ui()
        return
    if not args.src:
        sys.exit("--src is needed (or --ui-only)")
    src = Src(args.src)

    # Item icons.
    keys = list(ICONS)
    cols = 16
    rows = (len(keys) + cols - 1) // cols
    cell = ICON_CELL
    sheet = Image.new("RGBA", (cols * cell, rows * cell))
    index = {}
    for i, k in enumerate(keys):
        kind, which = ICONS[k]
        im = src.icon(kind, which)
        if im.width > cell or im.height > cell:
            sys.exit(f"{k}: {im.size} does not fit a {cell} px cell")
        # Centred: the game draws every icon about its cell's middle.
        sheet.paste(im, ((i % cols) * cell + (cell - im.width) // 2, (i // cols) * cell + (cell - im.height) // 2))
        index[k] = i
    save(sheet, "items", "icons.png")
    with open(os.path.join(OUT, "items", "index.json"), "w") as f:
        json.dump({"cell": cell, "cols": cols, "icons": index}, f, indent=1)

    # Props.
    props = {}

    def prop(name, frames, anchor, fps=0, **extra):
        save(strip(frames), "props", f"{name}.png")
        w, h = frames[0].size
        props[name] = {"file": f"props/{name}.png", "frames": len(frames), "w": w, "h": h, "anchor": anchor, "fps": fps, **extra}

    bags = [make_bag(c, gem=g) for _, c, g in BAGS]
    prop("bags", bags, [9, 16], names=[n for n, _, _ in BAGS])
    prop("chest", [make_chest(False), make_chest(True)], [11, 18])
    prop("stall-market", list(make_stall((0xC8464A, 0xF2E2C0), 0x2F6E6A, [(18, 0xD84A3A), (24, 0xE0A84A), (40, 0x7AC85A), (46, 0xD84A3A)])), [32, 60])
    prop("stall-shop", list(make_stall((0x3E7A4E, 0xF2E2C0), 0x6A3A6A, [(17, 0xE04A5A), (22, 0x4A8AE0), (42, 0x8AD86A), (47, 0xE0C04A)])), [32, 60])
    # Portals: the idle loop of Austin's green (realm) and purple (hideout) sheets, and a
    # white copy of the purple one that the client tints for each dungeon.
    for name, sheet in [("portal-green", "Green_Portal_Sprite_Sheet.png"), ("portal-purple", "Purple_Portal_Sprite_Sheet.png")]:
        im = Image.open(os.path.join(src.folder, SRC["portals"], sheet)).convert("RGBA")
        idle = [im.crop((k * 64, 0, k * 64 + 64, 64)) for k in range(8)]
        prop(name, idle, [32, 54], fps=10)
        if name == "portal-purple":
            white = []
            for f in idle:
                r, g, b, a = f.split()
                lum = Image.merge("RGB", (r, g, b)).convert("L").point(lambda v: min(255, int(v * 1.9 + 40)))
                white.append(Image.merge("RGBA", (lum, lum, lum, a)))
            prop("portal-white", white, [32, 54], fps=10)
    prop("warp", make_warp(), [12, 52], fps=20)
    prop("sparkle", make_sparkle(), [16, 30], fps=18)
    coins = [coin_pile(src, n) for n in (24, 38, 52, 66, 80)]
    cw, ch = max(c.width for c in coins), max(c.height for c in coins)
    padded = []
    for c in coins:
        im = Image.new("RGBA", (cw, ch))
        im.paste(c, ((cw - c.width) // 2, ch - c.height))
        padded.append(im)
    prop("coins", padded, [cw // 2, ch - 2])
    with open(os.path.join(OUT, "props", "index.json"), "w") as f:
        json.dump(props, f, indent=1)

    save_ui()

    # Mouse cursors: one strip, and their names and hot spots.
    cursors = make_cursors()
    save(strip([im for _, im, _ in cursors]), "ui", "cursors.png")
    with open(os.path.join(OUT, "ui", "cursors.json"), "w") as f:
        json.dump({"cell": cursors[0][1].width, "cursors": [{"name": n, "hot": list(h)} for n, _, h in cursors]}, f, indent=1)

    # Effect bursts from the holy and dark packs: (name, source, frame width, anchor, fps).
    # Their order is `props::BURSTS`.
    for name, key, path, fw, anchor, fps in [
        ("holy-nova", "holy", "HolyNova/Spritesheet/HolyNova_spritesheet.png", 128, [64, 34], 18),
        ("heal", "holy", "Heal/Spritesheet/Heal_spritesheet.png", 64, [32, 48], 18),
        ("smite", "holy", "Smite/Spritesheet/Smite_spritesheet.png", 64, [32, 34], 22),
        ("holy-shield", "holy", "HolyShield/Spritesheet/HolyShield_spritesheet.png", 64, [32, 40], 18),
        ("dark-burst", "dark", "DarkSpell_01/DarkSpell_01_spritesheet.png", 128, [64, 70], 16),
        ("heavens-fury", "holy", "HeavensFury/Spritesheet/HeavensFury_spritesheet.png", 128, [64, 120], 16),
    ]:
        sheet = Image.open(os.path.join(src.folder, SRC[key], path)).convert("RGBA")
        frames = [sheet.crop((k * fw, 0, k * fw + fw, sheet.height)) for k in range(sheet.width // fw)]
        prop(name, frames, anchor, fps=fps)
    # The grenade blast (props::GRENADE_BLAST): the explosion half of the pack's throw (frames
    # 49-118 of 127, every second one), cropped round where the grenade lands.
    sheet = Image.open(os.path.join(src.folder, SRC["grenade"], "grenade-v1-ad77e6ad.png")).convert("RGBA")
    blast = [sheet.crop(((k % 10) * 300 + 60, (k // 10) * 200 + 40, (k % 10) * 300 + 300, (k // 10) * 200 + 200)) for k in range(49, 119, 2)]
    prop("grenade-blast", blast, [118, 128], fps=30)
    with open(os.path.join(OUT, "props", "index.json"), "w") as f:
        json.dump(props, f, indent=1)

    # Fire, ice, poison and shadow balls for enemy shots: the first row of each sheet, turned
    # to point right (the way shots fly), as fx strips.
    for out_name, key, fname, fw in [("IceBall", "fires", "Iceball_84x9.png", 84), ("PoisonBall", "fires", "Poisonball_65x9.png", 65), ("FireBall2", "fires", "Fireball_68x9.png", 68), ("ShadowBall", "fires-black", "Blackball_68x9.png", 68)]:
        sheet = Image.open(os.path.join(src.folder, SRC[key], fname)).convert("RGBA")
        frames = [sheet.crop((k * fw, 0, k * fw + fw, 9)).transpose(Image.FLIP_LEFT_RIGHT) for k in range(sheet.width // fw)]
        save(strip(frames), "fx", f"{out_name}.png")

    # Side-panel tab icons are Austin's own now: tools/import_tab_icons.py writes ui/tabs.png.

    # Projectiles for the Soldier.
    save(strip(make_rifle_round()), "fx", "RifleRound.png")
    save(strip(make_frag_shard()), "fx", "FragShard.png")
    for name, frames in weapon_fx_art().items():
        save(strip(frames), "fx", f"{name}.png")
    print(f"{len(keys)} icons, {len(props)} props")


if __name__ == "__main__":
    main()
