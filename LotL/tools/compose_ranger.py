#!/usr/bin/env python3
"""Build flat Herosmith-style sheets from the layered Herosmith Ranger pack.

    python tools/compose_ranger.py --src "<ranger pack>/64px/iso" --out art-build/hs-ranger

The Ranger pack ships a body per look (hood-up, hood-down, no-cloak) and per weapon grip
(bow, one-handed, two-handed), and each weapon as Shadow/Behind/Front layers. This stacks
Shadow, Behind, body, Front into one sheet per clip, cropped from the pack's 224 px cells to
the 128 px cells the other Herosmith packs use (same pixel density: the figure is ~70 px tall
in both), and writes them the way `tools/import_art.py` reads a "hero" pack:

    <out>/<name>/<name>_iso_<Clip>.png + .json

`import_art.py` then reads `<out>` as the zip "hs_ranger" (see its ZIPS table).
Needs Python 3.9+, Pillow and numpy.
"""

import argparse
import json
import os

import numpy as np
from PIL import Image

# name: (look, grip folder, weapon or None[, cell]). A recipe with no weapon is an unarmed
# figure (its "bow" body without the bow), for the casters. A long weapon needs a bigger cell.
RECIPES = {
    "ranger-rogue": ("no-cloak", "one-handed", "paired-knives"),
    "ranger-assassin": ("hood-up", "one-handed", "long-knife"),
    "ranger-necromancer": ("hood-up", "two-handed", "hunting-spear", 192),
    "ranger-druid": ("hood-down", "bow", None),
}

SRC_CELL = 224


def crop_cells(im, frames, CELL):
    # Pivot (0.5, 0.75) in both: keep it at the same place in the smaller cell.
    X0 = SRC_CELL // 2 - CELL // 2
    Y0 = SRC_CELL * 3 // 4 - CELL * 3 // 4
    out = Image.new("RGBA", (CELL * frames, CELL * 8))
    lost = 0
    a = np.asarray(im)[:, :, 3]
    for d in range(8):
        for f in range(frames):
            x, y = f * SRC_CELL, d * SRC_CELL
            cell = a[y:y + SRC_CELL, x:x + SRC_CELL]
            lost += int((cell >= 160).sum() - (cell[Y0:Y0 + CELL, X0:X0 + CELL] >= 160).sum())
            out.paste(im.crop((x + X0, y + Y0, x + X0 + CELL, y + Y0 + CELL)), (f * CELL, d * CELL))
    return out, lost


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--src", required=True, help="the Ranger pack's 64px/iso folder")
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    for name, (look, grip, weapon, *rest) in RECIPES.items():
        cell = rest[0] if rest else 128
        body_dir = os.path.join(a.src, "looks", look, grip)
        dst = os.path.join(a.out, name)
        os.makedirs(dst, exist_ok=True)
        clips = sorted(f[:-4] for f in os.listdir(body_dir) if f.endswith(".png"))
        for clip in clips:
            body = Image.open(os.path.join(body_dir, clip + ".png")).convert("RGBA")
            with open(os.path.join(body_dir, clip + ".json")) as f:
                meta = json.load(f)
            layers = []
            if weapon:
                wdir = os.path.join(a.src, "weapons", weapon)
                for part in ("Shadow", "Behind"):
                    p = os.path.join(wdir, f"{clip}_{part}.png")
                    if os.path.exists(p):
                        layers.append(Image.open(p).convert("RGBA"))
            layers.append(body)
            if weapon:
                p = os.path.join(a.src, "weapons", weapon, f"{clip}_Front.png")
                if os.path.exists(p):
                    layers.append(Image.open(p).convert("RGBA"))
            sheet = Image.new("RGBA", body.size)
            for layer in layers:
                sheet.alpha_composite(layer)
            frames = int(meta["clips"][clip]["frames"]) if clip in meta.get("clips", {}) else body.width // SRC_CELL
            small, lost = crop_cells(sheet, frames, cell)
            if lost > 40:
                print(f"  {name} {clip}: {lost} solid pixels fall outside the {cell} px cell")
            small.save(os.path.join(dst, f"{name}_iso_{clip}.png"), optimize=True)
            meta.setdefault("meta", {})["size"] = {"w": small.width, "h": small.height}
            with open(os.path.join(dst, f"{name}_iso_{clip}.json"), "w") as f:
                json.dump({"clips": meta.get("clips", {}), "meta": meta["meta"]}, f)
        print(f"  {name}: {len(clips)} clips ({look}, {grip}, {weapon or 'unarmed'})")


if __name__ == "__main__":
    main()
