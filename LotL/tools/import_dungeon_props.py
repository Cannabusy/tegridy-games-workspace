#!/usr/bin/env python3
"""Props for the older dungeons (DUNG-007, 2026-12-17).

Objectives: the thing a party sets right before the boss can be hurt (world.json `devices[]`
with `objective_secs`, dungeon `objective`), written as content/sprites/props/dv-<device>.png.

Scenery: pictures the client scatters over a dungeon style (`decor/index.json` themes
`dungeon-<style>`), written as content/sprites/decor/<name>.png. The two new styles
(`stronghold`, `bastion`) start from the props of the styles they replace and add their own.

Each is one still picture cut from a pack in Austin's art repo (github.com/Cannabusy/2d-art,
Git LFS zips: `git lfs pull -I "<zip>"` first), trimmed to its pixels, kept at native size,
and written as content/sprites/props/dv-<device>.png with its props index entry (one frame;
`tiles` is how tall it stands). Only what the game uses is copied out of the packs.

    python3 tools/import_dungeon_props.py --art ~/2d-art
"""
import argparse
import io
import json
import zipfile
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
PROPS = ROOT / "content" / "sprites" / "props"
DECOR = ROOT / "content" / "sprites" / "decor"

CAVE = "Free-Top-Down-Pixel-Art-Cave-Objects.zip"
SWAMP = "craftpix-net-646446-swamp-objects-top-down-pixel-art.zip"
ARENA = "craftpix-net-626036-pixel-art-training-arena-tileset-for-rpg-games.zip"

# (device, zip, member, crop box in the member or None for the whole picture, tiles tall)
PICKS = [
    # Wolf Den: a horned skull on a heap of skulls, what the pack drags home.
    ("skull-cairn", SWAMP, "PNG/Assets_no_shadow/Witch_totem3.png", None, 1.7),
    # Goblin Warren: the goblins' pot of swamp stew over its fire.
    ("goblin-stewpot", SWAMP, "PNG/Assets_no_shadow/Cauldron_element2.png", None, 1.5),
    # Orc Stronghold: a skull on crossed poles, the warband's mark.
    ("warband-totem", SWAMP, "PNG/Assets_no_shadow/Witch_totem1.png", None, 1.8),
    # Renegade Keep: a rack of axes and a sword (the arena sheet, third row).
    ("arms-rack", ARENA, "Tiled_files/Objects.png", (63, 148, 113, 186), 1.3),
    # Demon Pit: a horned idol with a burning rune.
    ("hellfire-idol", CAVE, "PNG/Objects_separately/128/Dark_totem_dark_shadow2.png", None, 2.0),
    # The Overgrown Crypt (part 2): a moss-grown grave shrine.
    ("grave-shrine", SWAMP, "PNG/Assets_no_shadow/Statue2.png", None, 1.6),
    # Riftbloom Hollow (part 2): the hungry bloom the hollow is named for.
    ("rift-bloom", SWAMP, "PNG/Assets_no_shadow/Predator_plant2-1.png", None, 1.4),
]


# Scenery cut from the training-arena sheet: (name, box, tiles tall).
SHEET = (ARENA, "Tiled_files/Objects.png")
SCENERY = [
    ("arena_banner_red", (8, 8, 42, 84), 2.0),
    ("arena_banner_small1", (0, 96, 16, 138), 1.4),
    ("arena_banner_small2", (16, 96, 32, 138), 1.4),
    ("arena_rack_swords", (0, 150, 48, 186), 1.1),
    ("arena_rack_spear", (128, 150, 176, 186), 1.1),
    ("arena_rack_empty", (192, 150, 240, 186), 0.9),
    ("arena_rack_shields1", (0, 192, 48, 224), 0.9),
    ("arena_rack_shields2", (53, 192, 92, 224), 0.9),
    ("arena_crates", (58, 85, 95, 138), 1.4),
    ("arena_crates_sacks", (145, 92, 200, 138), 1.3),
    ("arena_bench", (245, 232, 283, 252), 0.6),
]
# The themes: the old style's props plus these.
THEMES = {
    "dungeon-stronghold": ("dungeon-fort", 10, ["arena_banner_red", "arena_banner_small1", "arena_banner_small2", "arena_rack_swords", "arena_rack_spear", "arena_rack_shields1", "arena_rack_shields2", "arena_crates"]),
    "dungeon-bastion": ("dungeon-keep", 12, ["arena_crates", "arena_crates_sacks", "arena_rack_empty", "arena_rack_swords", "arena_bench", "arena_rack_shields2"]),
}


def member(z: zipfile.ZipFile, name: str) -> bytes:
    for n in z.namelist():
        if n.endswith(name) and "__MACOSX" not in n:
            return z.read(n)
    raise SystemExit(f"{name} not found in {z.filename}")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--art", required=True, help="the 2d-art clone (with these zips pulled from LFS)")
    a = ap.parse_args()
    art = Path(a.art).expanduser()
    index_path = PROPS / "index.json"
    index = json.loads(index_path.read_text())
    for did, zname, name, box, tiles in PICKS:
        with zipfile.ZipFile(art / zname) as z:
            img = Image.open(io.BytesIO(member(z, name))).convert("RGBA")
        if box:
            img = img.crop(box)
        img = img.crop(img.getbbox())
        out = PROPS / f"dv-{did}.png"
        img.save(out, optimize=True)
        w, h = img.size
        index[f"dv-{did}"] = {"file": f"props/dv-{did}.png", "frames": 1, "w": w, "h": h, "anchor": [w // 2, h - 3], "fps": 1, "tiles": tiles, "fit": False}
        print(f"dv-{did}: {w}x{h} from {zname} {name}")
    index_path.write_text(json.dumps(index, indent=1) + "\n")

    decor_path = DECOR / "index.json"
    decor = json.loads(decor_path.read_text())
    with zipfile.ZipFile(art / SHEET[0]) as z:
        sheet = Image.open(io.BytesIO(member(z, SHEET[1]))).convert("RGBA")
    for name, box, tiles in SCENERY:
        img = sheet.crop(box)
        img = img.crop(img.getbbox())
        img.save(DECOR / f"{name}.png", optimize=True)
        w, h = img.size
        decor["props"][name] = {"file": f"decor/{name}.png", "frames": 1, "anchor": [w // 2, h - 2], "tiles": tiles}
        print(f"{name}: {w}x{h}")
    for theme, (base, every, extra) in THEMES.items():
        old = decor["themes"][base]["props"]
        decor["themes"][theme] = {"every": every, "props": old + extra}
    decor_path.write_text(json.dumps(decor, indent=1) + "\n")


if __name__ == "__main__":
    main()
