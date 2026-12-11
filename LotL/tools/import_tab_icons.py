#!/usr/bin/env python3
"""Side-panel tab icons from Austin's picture (2026-12-11): four icons side by side on
transparent (backpack, chestplate, stats, friends). Each is cropped to its drawn pixels,
fitted into a 28 px cell (centred), and written in order to content/sprites/ui/tabs.png,
which `assets::read_strip` cuts back into 28 px cells. Replaces tools/make_tab_icons.py.

    python3 tools/import_tab_icons.py <picture.png>
"""
import os
import sys

import numpy as np
from PIL import Image

N = 28
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "content", "sprites", "ui", "tabs.png")
im = Image.open(sys.argv[1]).convert("RGBA")
a = np.array(im)
cols = (a[:, :, 3] > 10).any(axis=0)
# Runs of drawn columns, split by empty gaps; keep the four widest.
runs, start = [], None
for x, on in enumerate(list(cols) + [False]):
    if on and start is None:
        start = x
    elif not on and start is not None:
        runs.append((start, x))
        start = None
runs = sorted(sorted(runs, key=lambda r: r[1] - r[0])[-4:])
assert len(runs) == 4, runs
strip = Image.new("RGBA", (N * 4, N))
for k, (x0, x1) in enumerate(runs):
    part = im.crop((x0, 0, x1, im.height))
    ys = np.nonzero(np.array(part)[:, :, 3] > 10)[0]
    part = part.crop((0, ys.min(), part.width, ys.max() + 1))
    s = (N - 1) / max(part.width, part.height)
    w, h = max(1, round(part.width * s)), max(1, round(part.height * s))
    part = part.resize((w, h), Image.LANCZOS)
    p = np.array(part)
    p[:, :, 3] = np.where(p[:, :, 3] > 100, 255, 0)
    strip.paste(Image.fromarray(p, "RGBA"), (k * N + (N - w) // 2, (N - h) // 2))
strip.save(OUT)
print(f"tabs.png: 4 icons, {N} px, from columns {runs}")
