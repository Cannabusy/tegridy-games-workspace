#!/usr/bin/env python3
"""Builds the interface frames in content/sprites/ui (UI-007 surface hierarchy).

Every frame is a small nine-slice square: rounded corners, a crisp dark outline, and a face whose
top and bottom rows carry the depth (skin.rs stretches the middle colour and repeats each edge
row). Surfaces, from back to front:

  slot / slot-hot / slot-loot  recessed wells: shadow under the top edge, a faint lip at the bottom
  panel                        a window: raised, lit top edge, darker base
  box                          tooltips and prompts: one step brighter than a window, so they
                               read on top of one
  button / button-hot          raised controls: lit top, darker base lip
  button-off                   flat and sunk: no light, so it never reads as pressable
  button-primary(-hot)         a window's main action: the same shape in the accent's deep tone

Run from LotL/: python3 tools/make_ui_skin.py  (rewrites the PNGs and index.json entries).
"""
import json
import os
from PIL import Image

OUT = os.path.join("content", "sprites", "ui")


def hexc(v):
    return ((v >> 16) & 255, (v >> 8) & 255, v & 255)


def inside(n, r, x, y):
    """Distance class of pixel (x, y) in an n x n rounded square of radius r: -1 outside,
    0 on the outline, 1.. inside (rings counted from the edge)."""
    cx = min(max(x, r), n - 1 - r)
    cy = min(max(y, r), n - 1 - r)
    dx, dy = x - cx, y - cy
    d2 = dx * dx + dy * dy
    if (dx or dy) and d2 > (r + 0.35) ** 2:
        return -1
    if (dx or dy) and d2 > (r - 0.75) ** 2:
        return 0
    return 1 + min(x, y, n - 1 - x, n - 1 - y)


def frame(n, r, outline, face, top=(), bottom=(), side=None):
    """`top`/`bottom`: colours of the face's rows from the outline inwards; `side`: the first
    column's colour inside the outline (a rim), else the face."""
    im = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    for y in range(n):
        for x in range(n):
            k = inside(n, r, x, y)
            if k < 0:
                continue
            if k == 0:
                col = outline
            else:
                ty, by = y - 1, n - 2 - y
                col = face
                if side is not None and (x == 1 or x == n - 2):
                    col = side
                if ty < len(top):
                    col = top[ty]
                elif by < len(bottom):
                    col = bottom[by]
            im.putpixel((x, y), hexc(col) + (255,))
    return im


FRAMES = {
    # name: (size, corner, radius, outline, face, top rows, bottom rows, side rim)
    "panel": (32, 10, 6, 0x020304, 0x1A212A, [0x56667A, 0x313C4A, 0x262F3A, 0x1F2730], [0x0A0D11, 0x11161C], 0x252E39),
    "box": (16, 5, 3, 0x46586B, 0x131921, [0x2A3542, 0x1A212A], [0x0E1217], None),
    "slot": (20, 5, 3, 0x26313D, 0x070B0F, [0x010203, 0x040609], [0x202A35], None),
    "slot-hot": (20, 5, 3, 0x5FA9CF, 0x102231, [0x06121A, 0x0B1923], [0x1F3A4C], None),
    "slot-loot": (20, 5, 3, 0x6A5622, 0x17130A, [0x0A0805, 0x100D07], [0x2A2410], None),
    "button": (20, 7, 3, 0x05070A, 0x222B35, [0x4A5868, 0x34404D, 0x2A3440], [0x121820, 0x1A2129], None),
    "button-hot": (20, 7, 3, 0x05070A, 0x2B3846, [0x6A8094, 0x465668, 0x364556], [0x17202A, 0x212B36], None),
    "button-off": (20, 7, 3, 0x0C1014, 0x141A20, [0x10151A], [0x171D24], None),
    "button-primary": (20, 7, 3, 0x05070A, 0x1D4C66, [0x58A6CC, 0x3A7A9C, 0x2A6283], [0x0F2C3D, 0x163B51], None),
    "button-primary-hot": (20, 7, 3, 0x05070A, 0x24607F, [0x7CC8EE, 0x4E95B8, 0x377799], [0x13374C, 0x1B4963], None),
}


def main():
    idx_path = os.path.join(OUT, "index.json")
    index = json.load(open(idx_path))
    for name, (n, corner, r, outline, face, top, bottom, side) in FRAMES.items():
        frame(n, r, outline, face, top, bottom, side).save(os.path.join(OUT, name + ".png"))
        index[name] = {"file": "ui/%s.png" % name, "corner": corner}
    with open(idx_path, "w") as f:
        json.dump(index, f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main()
