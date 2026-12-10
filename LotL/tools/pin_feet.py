#!/usr/bin/env python3
"""Keep a standing clip's feet planted.

Some Herosmith idles sway the whole figure a pixel or two from side to side, feet included,
and their sword swings slide the planted foot as the other steps, so a character standing
still seems to rock and slide. This moves each frame sideways (whole pixels) so the foot
that should stay put does: the side of the feet that moves least over the clip.

    python tools/pin_feet.py --skin class-paladin            # the Idle clip
    python tools/pin_feet.py --skin class-riot --clip Attack

Run it again after re-importing a skin's art (tools/import_art.py). It only changes the PNG.
"""

import argparse
import json
import os

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
SOLID = 200


def feet(cell):
    """The feet's left edge, middle and right edge (the lowest solid rows), or None."""
    a = cell[:, :, 3] >= SOLID
    rows = np.where(a.any(axis=1))[0]
    if not len(rows):
        return None
    b = int(rows[-1])
    xs = np.nonzero(a[max(0, b - 10):b + 1])[1]
    return float(xs.min()), float(xs.mean()), float(xs.max())


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--skin", required=True)
    ap.add_argument("--clip", default="Idle")
    ap.add_argument("--to", help="pin to where this clip's feet stand (e.g. Idle), so starting the clip from it does not jump")
    ap.add_argument("--content", default=os.path.join(HERE, "..", "content"))
    a = ap.parse_args()
    pack = json.load(open(os.path.join(a.content, "skins.json")))
    skin = next(s for s in pack["skins"] if s["id"] == a.skin)
    rig = next(r for r in pack["rigs"] if r["id"] == skin["rig"])
    clip = next(c for c in rig["clips"] if c["name"] == a.clip)
    path = os.path.join(a.content, "sprites", skin["layers"][0]["folder"], clip["file"])
    cw, ch = rig["cell"]
    im = np.array(Image.open(path).convert("RGBA"))
    ref = None
    if a.to:
        rc = next(c for c in rig["clips"] if c["name"] == a.to)
        ref = np.array(Image.open(os.path.join(a.content, "sprites", skin["layers"][0]["folder"], rc["file"])).convert("RGBA"))
    worst = 0
    for d in range(rig["dirs"]):
        cells = [im[d * ch:(d + 1) * ch, f * cw:(f + 1) * cw].copy() for f in range(clip["frames"])]
        fs = [feet(c) for c in cells]
        known = [f for f in fs if f is not None]
        if not known:
            continue
        # A swing that steps forward moves one foot and plants the other: pin the side of
        # the feet that moves least (the planted foot), or their middle if neither stands out.
        spread = [max(f[k] for f in known) - min(f[k] for f in known) for k in range(3)]
        k = 0 if spread[0] < spread[2] else 2
        if min(spread[0], spread[2]) > spread[1]:
            k = 1
        xs = [None if f is None else f[k] for f in fs]
        mid = float(np.median([x for x in xs if x is not None]))
        if ref is not None:
            rf = [feet(ref[d * ch:(d + 1) * ch, f * cw:(f + 1) * cw]) for f in range(rc["frames"])]
            rx = [f[k] for f in rf if f is not None]
            if rx:
                mid = float(np.median(rx))
        for f, (c, x) in enumerate(zip(cells, xs)):
            dx = 0 if x is None else int(round(mid - x))
            worst = max(worst, abs(dx))
            if dx:
                out = np.zeros_like(c)
                if dx > 0:
                    out[:, dx:] = c[:, :-dx]
                else:
                    out[:, :dx] = c[:, -dx:]
                im[d * ch:(d + 1) * ch, f * cw:(f + 1) * cw] = out
    Image.fromarray(im).save(path)
    print(f"{a.skin} {a.clip}: feet pinned (moved frames up to {worst} px)")


if __name__ == "__main__":
    main()
