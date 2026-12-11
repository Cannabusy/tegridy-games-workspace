#!/usr/bin/env python3
"""Austin's hideout crafting stations (2026-12-11): slices his sprite sheets in
`art-src/stations/` into prop strips in `content/sprites/props/stations/` and lists them in
`content/sprites/props/index.json` (other entries there are kept).

Sheets, each row one animation, frames left to right (an empty cell ends a row):

* `forge.png`, 64 x 64: tier 1 idle, tier 1 working, tier 2 idle, tier 2 working, tier 3
  idle, tier 3 working, the anvil alone, the anvil with its hammer working.
* `enchantment-tables.png`, 64 x 64: idle and working rows for tiers 1, 2, 3.
* `alchemy-table-tier-1.png`, 32 x 64: one long "prepare potion" (three rows, read as one).
* `alchemy-table-tier-2.png` / `-tier-3.png`, 64 x 64: idle (off), idle (on), preparing.
* `crafting-tables.png`: three static tables, 32, 64 and 64 pixels wide, 64 tall.
* `hammer-and-saw.png` and `dust.png`, 32 x 32: the workbench's working animation as two
  layers (three rows, read as one), so a crafted item can appear behind the dust.

Every strip of one station shares an anchor (the middle of the cell, at the foot of what is
drawn in any of its frames), so switching from idle to working never jumps.

    python3 tools/import_stations.py
"""

import json
import os

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, "..", "art-src", "stations")
PROPS = os.path.join(HERE, "..", "content", "sprites", "props")
OUT = os.path.join(PROPS, "stations")


def cells(img, cw, ch, row, keep_empty=False):
    """The cells of one row, left to right, stopping at the first empty one (unless
    `keep_empty`: a layer may be blank for a few frames)."""
    out = []
    for x in range(0, img.width - cw + 1, cw):
        c = img.crop((x, row * ch, x + cw, row * ch + ch))
        if c.getbbox() is None and not keep_empty:
            break
        out.append(c)
    return out


def rows(img, cw, ch, which, keep_empty=False):
    """Cells of several rows, as one animation."""
    out = []
    for r in which:
        out += cells(img, cw, ch, r, keep_empty)
    return out


def foot(frames):
    """The lowest drawn pixel row over all frames (+1)."""
    return max(f.getbbox()[3] for f in frames if f.getbbox())


def main():
    os.makedirs(OUT, exist_ok=True)
    index_path = os.path.join(PROPS, "index.json")
    with open(index_path) as f:
        index = json.load(f)
    # Drop old station entries, so a renamed strip leaves nothing behind.
    index = {k: v for k, v in index.items() if not k.startswith("st-")}
    for name in os.listdir(OUT):
        os.remove(os.path.join(OUT, name))

    def load(name):
        return Image.open(os.path.join(SRC, name)).convert("RGBA")

    groups = {}  # station group -> list of (name, frames, fps)

    forge = load("forge.png")
    for t in range(3):
        groups.setdefault(f"forge{t + 1}", []).extend([
            (f"st-forge{t + 1}-idle", cells(forge, 64, 64, 2 * t), 0),
            (f"st-forge{t + 1}-work", cells(forge, 64, 64, 2 * t + 1), 8),
        ])
    groups["anvil"] = [("st-anvil-idle", cells(forge, 64, 64, 6), 0), ("st-anvil-work", cells(forge, 64, 64, 7), 10)]

    ench = load("enchantment-tables.png")
    for t in range(3):
        groups[f"enchant{t + 1}"] = [
            (f"st-enchant{t + 1}-idle", cells(ench, 64, 64, 2 * t), 6),
            (f"st-enchant{t + 1}-work", cells(ench, 64, 64, 2 * t + 1), 10),
        ]

    a1 = load("alchemy-table-tier-1.png")
    work = rows(a1, 32, 64, range(3))
    groups["alchemy1"] = [("st-alchemy1-idle", work[:1], 0), ("st-alchemy1-work", work, 12)]
    for t in (2, 3):
        a = load(f"alchemy-table-tier-{t}.png")
        groups[f"alchemy{t}"] = [
            (f"st-alchemy{t}-off", cells(a, 64, 64, 0), 0),
            (f"st-alchemy{t}-idle", cells(a, 64, 64, 1), 5),
            (f"st-alchemy{t}-work", cells(a, 64, 64, 2), 9),
        ]

    tables = load("crafting-tables.png")
    for t, (x0, x1) in enumerate([(0, 32), (32, 96), (96, 160)]):
        groups[f"bench{t + 1}"] = [(f"st-bench{t + 1}", [tables.crop((x0, 0, x1, 64))], 0)]
    # The two layers run in step: as many frames as the hammer and saw have.
    tools = rows(load("hammer-and-saw.png"), 32, 32, range(3))
    dust = rows(load("dust.png"), 32, 32, range(3), keep_empty=True)[: len(tools)]
    groups["tools"] = [("st-bench-tools", tools, 12)]
    groups["dust"] = [("st-bench-dust", dust, 12)]

    for group, strips in groups.items():
        # The tools and dust share the cell's own bottom, so they line up with each other.
        ay = strips[0][1][0].height - 1 if group in ("tools", "dust") else foot([f for _, fr, _ in strips for f in fr]) - 1
        for name, frames, fps in strips:
            w, h = frames[0].size
            strip = Image.new("RGBA", (w * len(frames), h))
            for i, f in enumerate(frames):
                strip.paste(f, (i * w, 0))
            strip.save(os.path.join(OUT, name[3:] + ".png"), optimize=True)
            index[name] = {"file": f"props/stations/{name[3:]}.png", "frames": len(frames), "w": w, "h": h, "anchor": [w // 2, ay], "fps": fps}
            print(f"{name}: {len(frames)} frames of {w}x{h}, anchor {w // 2},{ay}")

    with open(index_path, "w") as f:
        json.dump(index, f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main()
