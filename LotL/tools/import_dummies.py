#!/usr/bin/env python3
"""The hideout's training dummies (Austin, 2026-12-13, from the craftpix training arena pack):
slices `art-src/dummies/` into prop strips in `content/sprites/props/dummies/` and lists them
in `content/sprites/props/index.json` as "dm-..." entries (other entries there are kept).

* `Attacked_ManequinN_with_shadow.png` (N = 1-5), 32 x 32 cells, four rows of four frames:
  the mannequin hit from the south (row 0, it rocks back), from the west (row 1), from the
  east (row 2, drawn 7 pixels left in the sheet: re-centred here) and from the north (row 3).
  Becomes `dm-mannequinN-idle` (the first frame) and `dm-mannequinN-hit-s|w|e|n`.
* `arena-objects.png`: the two archery targets under the striped awning, one clean and one
  with an arrow in it. Become `dm-target` and `dm-target-arrow`.

Every strip shares its anchor (the middle of the cell, at the foot), so idle and hit line up.

    python3 tools/import_dummies.py
"""

import json
import os

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, "..", "art-src", "dummies")
PROPS = os.path.join(HERE, "..", "content", "sprites", "props")
OUT = os.path.join(PROPS, "dummies")

CELL = 32
# Rows of the mannequin sheets, by where the hit came from.
ROWS = [("s", 0), ("w", 1), ("e", 2), ("n", 3)]
# The targets in `arena-objects.png`: (name, box).
TARGETS = [("target", (229, 50, 253, 77)), ("target-arrow", (192, 50, 222, 77))]


def strip(frames):
    w, h = frames[0].size
    out = Image.new("RGBA", (w * len(frames), h))
    for i, f in enumerate(frames):
        out.paste(f, (i * w, 0))
    return out


def main():
    os.makedirs(OUT, exist_ok=True)
    index_path = os.path.join(PROPS, "index.json")
    with open(index_path) as f:
        index = json.load(f)
    index = {k: v for k, v in index.items() if not k.startswith("dm-")}

    def save(name, frames, fps):
        img = strip(frames)
        img.save(os.path.join(OUT, f"{name}.png"), optimize=True)
        w, h = frames[0].size
        foot = max(f.getbbox()[3] for f in frames if f.getbbox())
        index[f"dm-{name}"] = {"file": f"props/dummies/{name}.png", "frames": len(frames), "w": w, "h": h, "anchor": [w // 2, foot - 1], "fps": fps}

    for n in range(1, 6):
        sheet = Image.open(os.path.join(SRC, f"Attacked_Manequin{n}_with_shadow.png")).convert("RGBA")
        centre = None
        for side, row in ROWS:
            cells = [sheet.crop((c * CELL, row * CELL, c * CELL + CELL, row * CELL + CELL)) for c in range(4)]
            box = cells[0].getbbox()
            mid = (box[0] + box[2]) // 2
            if centre is None:
                centre = mid
            if mid != centre:
                shifted = []
                for c in cells:
                    s = Image.new("RGBA", c.size)
                    s.paste(c, (centre - mid, 0))
                    shifted.append(s)
                cells = shifted
            if side == "s":
                save(f"mannequin{n}-idle", cells[:1], 0)
            save(f"mannequin{n}-hit-{side}", cells, 14)

    objects = Image.open(os.path.join(SRC, "arena-objects.png")).convert("RGBA")
    for name, box in TARGETS:
        img = objects.crop(box)
        # Into a 32-wide cell, centred on the stand, like the mannequins.
        cell = Image.new("RGBA", (CELL, img.height))
        stand = img.crop((img.width - 24, 0, img.width, img.height)) if name == "target-arrow" else img
        cell.paste(img, ((CELL - stand.width) // 2 - (img.width - stand.width), 0))
        save(name, [cell], 0)

    with open(index_path, "w") as f:
        json.dump(index, f, indent=1)
    print("dummies:", sorted(k for k in index if k.startswith("dm-")))


if __name__ == "__main__":
    main()
