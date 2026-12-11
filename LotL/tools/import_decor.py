#!/usr/bin/env python3
"""Scenery for the realm's regions: dead trees, graves, bones, flesh plants and the like,
drawn on the ground by the client (purely for looks: they never block anything).

    python tools/import_decor.py --packs "D:/art"     # folder holding the two pack zips

Reads "Free-Undead-Tileset-Top-Down-Pixel-Art.zip" and "Free-Cursed-Land-Top-Down-Pixel-Art-Tileset.zip"
(their Objects_separately folders) and writes content/sprites/decor/<name>.png, each trimmed
to its pixels, and content/sprites/decor/index.json: every prop's file, anchor (bottom middle)
and height in tiles, and which props each region (crates/shared/src/zones.rs) uses and how
thickly (one prop per `every` open tiles, on average).
"""

import argparse
import io
import json
import os
import zipfile

from PIL import Image

UNDEAD = ("Free-Undead-Tileset-Top-Down-Pixel-Art.zip", "PNG/Objects_separately/")
CURSED = ("Free-Cursed-Land-Top-Down-Pixel-Art-Tileset.zip", "PNG/Objects_separetely/")

# The packs draw 32 pixels to a tile; ours are a touch bigger, so props come out a little
# smaller than in the pack and sit with the characters' scale.
PX_PER_TILE = 40

U = lambda *names: [(UNDEAD, n) for n in names]
C = lambda *names: [(CURSED, n) for n in names]

TREES = U("Tree_shadow1_1", "Tree_shadow2_1", "Tree_shadow3_1", "Tree_shadow1_2", "Tree_shadow2_3", "Tree_shadow3_2")
BUSHES = U("Plant_shadow1_2", "Plant_shadow1_3", "Plant__shadow2_2", "Plant__shadow2_3", "Plant_shadow3_1", "Plant_shadow3_3")
ROCKS = U("Rock_shadow1_1", "Rock_shadow1_4", "Rock_shadow2_2", "Rock_shadow2_4", "Rock_shadow3_3", "Rock_shadow3_1")
BONES = U("Bones_shadow1_3", "Bones_shadow1_4", "Bones_shadow1_6", "Bones_shadow1_9", "Bones_shadow1_15", "Bones_shadow2_7")
SNAGS = U("Broken_tree_shadow1_4", "Broken_tree_shadow1_5", "Broken_tree_shadow1_2", "Broken_tree_shadow2_4", "Broken_tree_shadow1_3")
THORNS = U("Thorn_plant_shadow1_4", "Thorn_plant_shadow1_5", "Thorn_plant_shadow1_3", "Thorn_plant_shadow3_4")
RUINS = U("Ruin_shadow1_3", "Ruin_shadow1_4", "Ruin_shadow1_5", "Ruin_shadow2_3", "Ruin_shadow2_4", "Ruin_shadow3_5")
GRAVES = U(*[f"Grave_shadow1_{i}" for i in (1, 2, 3, 5, 7, 9, 11, 13, 15, 17)])
DEAD = U("Dead_tree_shadow1_1", "Dead_tree_shadow1_2", "Dead_tree_shadow1_3", "Dead_tree_shadow3_3", "Dead_arm_shadow1_1", "Dead_arm_shadow1_3", "Pile_sculls_shadow1", "Crystal_shadow1_2", "Crystal_shadow1_3")
FLESH = C("Eye_plant_shadow1_1", "Eye_plant_shadow1_2", "Meat_flower_shadow1_2", "Meat_flower_shadow1_3", "Tentacle_plant_shadow1_3",
          "Many_eyes_plant_shadow1_1", "Pustules_shadow1_1", "Pustules_shadow1_2", "Rock_eyes_shadow1_2", "Rock1_shadow1_2",
          "Rock2_shadow2_3", "Rock3_shadow1_3", "Tubular_plant_shadow1_1", "Bones_shadow1_2", "Bones_shadow1_5", "Jaws_plant_shadow1_1")
HELL_RUINS = C("Ruins_shadow1_3", "Ruins_shadow1_4", "Ruins_shadow2_3")

# Region: (props, one per this many open tiles).
THEMES = {
    "wilds": (TREES + BUSHES + ROCKS[:3], 22),
    "goblin-woods": (TREES * 2 + BUSHES + SNAGS[:2], 12),
    "orc-badlands": (ROCKS + BONES + SNAGS + THORNS[:2], 26),
    "renegade-wastes": (ROCKS + BONES[:4] + THORNS + SNAGS[:2], 30),
    "ruined-town": (RUINS + BUSHES + SNAGS[:3] + ROCKS[:2], 30),
    "cursed-land": (GRAVES * 2 + DEAD + BONES[:3], 14),
    "hellscape": (FLESH + HELL_RUINS, 16),
    "dead-city": (RUINS + BONES[:3] + ROCKS[:2], 40),
    "dune-sea": (BONES * 2 + ROCKS + SNAGS[:2] + RUINS[:2], 26),
    "frostlands": (ROCKS * 2 + DEAD + SNAGS[:3], 20),
    # Dungeons, by layout style (`dens.rs`): a bear's den strewn with remains, and so on.
    "dungeon-den": (BONES * 3 + DEAD[6:7] * 3 + ROCKS + SNAGS[:2], 7),
    "dungeon-warren": (BUSHES + THORNS + BONES[:3] + SNAGS, 8),
    "dungeon-fort": (BONES + ROCKS[:3] + RUINS[:3] + DEAD[6:7], 12),
    "dungeon-keep": (RUINS + ROCKS[:2] + BONES[:2], 14),
    "dungeon-pit": (FLESH + HELL_RUINS + DEAD[6:7] * 2, 9),
}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--packs", required=True)
    ap.add_argument("--out", default=os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "content", "sprites", "decor"))
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    zips = {}
    props, themes = {}, {}
    for theme, (wanted, every) in THEMES.items():
        names = []
        for (zname, folder), n in wanted:
            if zname not in zips:
                zips[zname] = zipfile.ZipFile(os.path.join(a.packs, zname))
            key = n.lower().replace("__", "_").replace(" ", "")
            if key not in props:
                im = Image.open(io.BytesIO(zips[zname].read(f"{folder}{n}.png"))).convert("RGBA")
                im = im.crop(im.getbbox())
                im.save(os.path.join(a.out, key + ".png"), optimize=True)
                props[key] = {"file": f"decor/{key}.png", "frames": 1, "anchor": [im.width // 2, im.height - 2], "tiles": round(im.height / PX_PER_TILE, 2)}
            names.append(key)
        themes[theme] = {"every": every, "props": names}
    with open(os.path.join(a.out, "index.json"), "w") as f:
        json.dump({"props": props, "themes": themes}, f, indent=1)
        f.write("\n")
    print(f"{len(props)} props for {len(themes)} regions")


if __name__ == "__main__":
    main()
