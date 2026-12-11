#!/usr/bin/env python3
"""Side-panel tab icons (2026-12-11 restyle, after Austin's references): gold, metal-lit
glyphs on transparent, 26 px: inventory (a backpack), gear (a chestplate), stats (rising
bars), social (two people). Painted at 4x with a vertical gold ramp, then scaled down and
outlined. Writes content/sprites/ui/tabs.png.

    python3 tools/make_tab_icons.py
"""

import os

import numpy as np
from PIL import Image, ImageDraw

N = 26
B = N * 4
OUT = os.path.join(os.path.dirname(__file__), "..", "content", "sprites", "ui", "tabs.png")
LIGHT, MID, DARK = (255, 232, 160), (222, 172, 82), (140, 92, 34)


def ramp(mask):
    """Gold over `mask`, light at the top and dark at the bottom, with darker detail lines."""
    h = mask.shape[0]
    out = np.zeros((h, h, 4), np.uint8)
    for y in range(h):
        t = y / h
        c = [int(LIGHT[i] + (DARK[i] - LIGHT[i]) * t) for i in range(3)]
        out[y, mask[y] > 0, :3] = c
        out[y, mask[y] > 0, 3] = 255
    return out


def finish(shape, detail):
    m = np.array(shape)
    a = ramp(m)
    d = np.array(detail) > 0
    a[d, :3] = (96, 60, 20)
    im = Image.fromarray(a, "RGBA").resize((N, N), Image.LANCZOS)
    a = np.array(im)
    a[a[:, :, 3] < 70] = 0
    a[:, :, 3] = np.where(a[:, :, 3] > 0, 255, 0)
    solid = a[:, :, 3] > 0
    pad = np.pad(solid, 1)
    edge = (pad[:-2, 1:-1] | pad[2:, 1:-1] | pad[1:-1, :-2] | pad[1:-1, 2:]) & ~solid
    a[edge] = (20, 12, 6, 255)
    return a


def canvases():
    s, d = Image.new("L", (B, B)), Image.new("L", (B, B))
    return s, ImageDraw.Draw(s), d, ImageDraw.Draw(d)


def backpack():
    s, S, d, D = canvases()
    S.rounded_rectangle((20, 28, 84, 98), 16, fill=255)
    S.pieslice((18, 12, 86, 70), 180, 360, fill=255)
    D.line((22, 46, 82, 46), fill=255, width=4)
    D.rounded_rectangle((32, 62, 72, 90), 8, outline=255, width=4)
    D.rectangle((46, 38, 58, 54), outline=255, width=3)
    return finish(s, d)


def chestplate():
    s, S, d, D = canvases()
    S.polygon([(30, 10), (44, 18), (60, 18), (74, 10), (96, 22), (88, 50), (80, 46), (80, 96), (24, 96), (24, 46), (16, 50), (8, 22)], fill=255)
    D.line((52, 22, 52, 92), fill=255, width=4)
    D.arc((30, 30, 74, 70), 20, 160, fill=255, width=4)
    D.line((28, 80, 76, 80), fill=255, width=3)
    return finish(s, d)


def bars():
    s, S, d, D = canvases()
    for i, h in enumerate([34, 58, 84]):
        x = 10 + i * 30
        S.rounded_rectangle((x, 94 - h, x + 24, 94), 4, fill=255)
    S.rectangle((4, 94, 100, 101), fill=255)
    for i, h in enumerate([34, 58, 84]):
        x = 10 + i * 30
        D.line((x + 16, 100 - h, x + 16, 88), fill=255, width=3)
    return finish(s, d)


def people():
    s, S, d, D = canvases()
    for (cx, cy) in [(64, 26), (38, 38)]:
        S.pieslice((cx - 28, cy + 30, cx + 28, cy + 96), 180, 360, fill=255)
        S.rectangle((cx - 28, cy + 62, cx + 28, cy + 66), fill=255)
        S.ellipse((cx - 16, cy - 6, cx + 16, cy + 26), fill=255)
    D.arc((38 - 28, 38 + 30, 38 + 28, 38 + 96), 200, 340, fill=255, width=4)
    D.ellipse((38 - 16, 38 - 6, 38 + 16, 38 + 26), outline=255, width=4)
    return finish(s, d)


def main():
    icons = [backpack(), chestplate(), bars(), people()]
    strip = np.concatenate(icons, axis=1)
    Image.fromarray(strip, "RGBA").save(OUT)


if __name__ == "__main__":
    main()
