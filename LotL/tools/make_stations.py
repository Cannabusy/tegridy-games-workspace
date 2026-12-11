#!/usr/bin/env python3
"""Pocket Dim stations as small isometric voxel models, rendered to 64 x 64 pixel art
(2026-12-11, after Austin's reference shots):

* `props/stall-market.png`, `props/stall-shop.png`: market stalls seen from above at a
  corner: posts, a striped awning, a counter with goods, crates and a barrel, a sign. Two
  frames (the whole stall, then an empty frame) so `trade::stall` can keep drawing both.
* `props/anvil.png`: the Smith's corner: an anvil on a stump, a stone forge with a fire
  (4 frames, flickering), a rack of tools.
* `props/cave-hideout.png`: the way to your hideout, a rocky cave mouth with a violet glow
  breathing inside (8 frames).
* `props/portal-green.png`: the realm portal, the old upright oval kept but with a real
  turning spiral, a bright rim, a halo and motes drawn into it (12 frames).

    python3 tools/make_stations.py
"""

import json
import math
import os

import numpy as np
from PIL import Image

OUT = os.path.join(os.path.dirname(__file__), "..", "content", "sprites", "props")


def rgb(c):
    return np.array([(c >> 16) & 255, (c >> 8) & 255, c & 255], np.float32)


def shade(c, k):
    """`c` (0xRRGGBB) times k, clipped."""
    v = np.clip(rgb(c) * k, 0, 255)
    return int(v[0]) << 16 | int(v[1]) << 8 | int(v[2])


class Vox:
    """A voxel model: (x, y, z) -> colour. x runs right-down, y left-down, z up. The faces the
    viewer sees are the top, +y (left, front) and +x (right)."""

    def __init__(self):
        self.v = {}

    def box(self, x0, y0, z0, w, d, h, col):
        for x in range(x0, x0 + w):
            for y in range(y0, y0 + d):
                for z in range(z0, z0 + h):
                    self.v[(x, y, z)] = col(x, y, z) if callable(col) else col

    def put(self, x, y, z, col):
        self.v[(x, y, z)] = col

    def render(self, size=64, ox=32, oy=44, light=True):
        """Each voxel is a 4 x 4 block: two rows of top, two of side (left half the +y face,
        right half the +x face). Back to front, bottom to top; then a dark outline."""
        img = np.zeros((size, size, 4), np.uint8)
        for (x, y, z) in sorted(self.v, key=lambda p: (p[0] + p[1], p[2], p[0])):
            col = self.v[(x, y, z)]
            sx = (x - y) * 2 + ox
            sy = (x + y) * 1 - z * 2 + oy
            top = shade(col, 1.12) if light else col
            left = shade(col, 0.86)
            right = shade(col, 0.66)
            # Faces hidden by a neighbour get the top colour (no seams inside solid blocks).
            if (x, y + 1, z) in self.v:
                left = col
            if (x + 1, y, z) in self.v:
                right = shade(col, 0.9)
            if (x, y, z + 1) in self.v:
                top = col
            rows = [[top] * 4, [top] * 4, [left, left, right, right], [left, left, right, right]]
            for r, line in enumerate(rows):
                for c, cc in enumerate(line):
                    X, Y = sx - 2 + c, sy - 2 + r
                    if 0 <= X < size and 0 <= Y < size:
                        img[Y, X, :3] = rgb(cc)
                        img[Y, X, 3] = 255
        return outline(img)


def outline(img, col=0x0A0C10):
    solid = img[:, :, 3] > 128
    pad = np.pad(solid, 1)
    edge = pad[:-2, 1:-1] | pad[2:, 1:-1] | pad[1:-1, :-2] | pad[1:-1, 2:]
    edge &= ~solid
    img[edge] = (*rgb(col).astype(np.uint8), 255)
    return img


def glow(img, cx, cy, r, col, strength):
    """Add light round (cx, cy) on top of what is drawn (and faintly on empty pixels)."""
    c = rgb(col)
    for y in range(max(0, int(cy - r)), min(img.shape[0], int(cy + r) + 1)):
        for x in range(max(0, int(cx - r)), min(img.shape[1], int(cx + r) + 1)):
            d = math.hypot(x - cx, y - cy) / r
            if d >= 1:
                continue
            k = strength * (1 - d) ** 2
            if img[y, x, 3] == 0:
                img[y, x, :3] = c
                img[y, x, 3] = int(255 * k * 0.6)
            else:
                img[y, x, :3] = np.clip(img[y, x, :3] * (1 - k) + c * k + img[y, x, :3] * k * 0.3, 0, 255)


WOOD, WOOD_D, WOOD_L = 0x7A4E2C, 0x4E301A, 0x9A6A3C
STONE, STONE_D = 0x6A7080, 0x4A505C


def stall_model(stripe, cloth, goods, sign_col):
    m = Vox()
    # The counter, front cloth, goods on top.
    m.box(0, 4, 0, 12, 4, 5, lambda x, y, z: cloth if y == 7 and z < 4 else WOOD)
    m.box(0, 4, 5, 12, 4, 1, WOOD_L)
    for i, col in enumerate(goods):
        gx = 1 + i * 2
        m.put(gx, 5, 6, col)
        if i % 2 == 0:
            m.put(gx, 5, 7, shade(col, 1.15))
    # Posts at the corners.
    for (px, py) in [(0, 0), (11, 0), (0, 7), (11, 7)]:
        m.box(px, py, 0, 1, 1, 12, WOOD_D)
    # The awning, sloping down to the front, striped along x.
    for y in range(-1, 10):
        z = 13 - max(0, y) // 2
        for x in range(-1, 13):
            col = stripe[0] if (x + 1) // 2 % 2 == 0 else stripe[1]
            m.put(x, y, z, col)
    # A scalloped valance along the front.
    for x in range(-1, 13):
        if x % 2 == 0:
            m.put(x, 9, 7, stripe[0] if (x + 1) // 2 % 2 == 0 else stripe[1])
    # A sign above the awning.
    m.box(4, 1, 14, 4, 1, 3, WOOD)
    m.put(5, 2, 15, sign_col)
    m.put(6, 2, 15, sign_col)
    # A crate and a barrel beside it.
    m.box(13, 5, 0, 3, 3, 3, lambda x, y, z: WOOD_D if (x + z) % 3 == 0 else WOOD)
    for z in range(5):
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)]:
            m.put(-3 + dx, 6 + dy, z, 0x5A5A62 if z in (1, 3) else WOOD)
    return m


def make_stall(stripe, cloth, goods, sign_col):
    img = stall_model(stripe, cloth, goods, sign_col).render(64, 30, 38)
    strip = np.zeros((64, 128, 4), np.uint8)
    strip[:, :64] = img
    return Image.fromarray(strip, "RGBA")


def make_anvil(frames=4):
    out = []
    IRON, IRON_D, IRON_L = 0x4A505A, 0x2A2E36, 0x9AA4B2
    for f in range(frames):
        m = Vox()
        # Floor stones.
        m.box(-1, -1, 0, 13, 10, 1, lambda x, y, z: STONE if (x * 2 + y) % 5 else STONE_D)
        # A low stone forge at the back left, coals glowing in its open top.
        BRICK, BRICK_D = 0x8A4A32, 0x5E2E1E
        m.box(-1, -1, 1, 5, 4, 5, lambda x, y, z: BRICK_D if (x + z) % 2 else BRICK)
        for x in range(0, 3):
            for y in range(0, 2):
                m.put(x, y, 6, [0xFF7A2A, 0xFFB347, 0xFF4A1A, 0xFFD27A][(x + y + f) % 4])
        for x in range(0, 3):
            m.put(x, 2, 2, 0x1A0E08)
            m.put(x, 2, 3, [0xFF4A1A, 0xFF7A2A, 0xFFB347][(x + f) % 3])
        # The stump and a big anvil on it: foot, waist, body, horn, a bright face.
        m.box(4, 3, 1, 5, 4, 3, lambda x, y, z: WOOD_L if z == 3 else (WOOD_D if (x + y) % 3 == 0 else WOOD))
        m.box(4, 4, 4, 5, 2, 1, IRON_D)
        m.box(5, 4, 5, 3, 2, 1, IRON)
        m.box(3, 4, 6, 7, 2, 2, IRON)
        m.box(10, 4, 7, 2, 2, 1, IRON)
        m.put(12, 4, 7, IRON)
        m.box(3, 4, 8, 7, 2, 1, IRON_L)
        m.put(6, 5, 9, [0xFFB347, 0xFF6A2A, 0xFFB347, 0xFFD27A][f])  # a hot ingot
        m.put(7, 5, 9, [0xFF6A2A, 0xFFB347, 0xFFD27A, 0xFFB347][f])
        # A hammer leaning on the stump, a water bucket.
        m.box(9, 7, 1, 1, 1, 4, WOOD_D)
        m.box(9, 6, 5, 1, 3, 1, IRON)
        m.box(1, 6, 1, 2, 2, 2, lambda x, y, z: 0x2E6A9A if z == 2 else WOOD)
        img = m.render(64, 30, 40)
        glow(img, 30 + (1 - 0) * 2, 40 + 1 - 12, 9, 0xFF8A3A, 0.35 + 0.12 * (f % 2))
        glow(img, 30 + (6 - 5) * 2, 40 + 11 - 18, 4, 0xFFB347, 0.4)
        out.append(img)
    return strip_of(out)


def make_cave(frames=8):
    out = []
    rng = np.random.default_rng(3)
    # A rocky mound, its mouth on the front (+y) face.
    heights = {}
    for x in range(-2, 15):
        for y in range(-2, 10):
            d = math.hypot((x - 6) / 8.5, (y - 3) / 6.5)
            if d < 1:
                heights[(x, y)] = int(13 * (1 - d * d) ** 0.6 + rng.integers(0, 2))
    for f in range(frames):
        m = Vox()
        for (x, y), hgt in heights.items():
            for z in range(hgt):
                col = [0x5A5450, 0x6E6862, 0x4A4440][(x * 3 + y + z) % 3]
                if z == hgt - 1 and (x + y) % 4 == 0:
                    col = 0x4A6A2A  # moss on top
                m.put(x, y, z, col)
        # The mouth: carve an arch into the front.
        for x in range(1, 12):
            for z in range(0, 10):
                if ((x - 6) / 4.6) ** 2 + (z / 9.5) ** 2 < 1:
                    for y in range(1, 12):
                        m.v.pop((x, y, z), None)
                    m.put(x, 1, z, 0x0A0612)
        for x in range(1, 12):
            for y in range(1, 9):
                if ((x - 6) / 4.6) ** 2 < 1:
                    m.put(x, y, 0, 0x1A1028)
        # Crystals by the mouth.
        for (x, y, hgt) in [(2, 8, 3), (11, 8, 4), (10, 9, 2)]:
            for z in range(hgt):
                m.put(x, y, z, 0xB57CFF if z < hgt - 1 else 0xE8D4FF)
        img = m.render(64, 30, 44)
        k = 0.5 + 0.5 * math.sin(2 * math.pi * f / frames)
        # The violet light inside the mouth, breathing.
        mx, my = 30 + (6 - 6) * 2, 44 + 12 - 6
        glow(img, mx, my, 11, 0xB57CFF, 0.6 + 0.3 * k)
        glow(img, mx, my + 2, 5, 0xF4E8FF, 0.45 + 0.3 * k)
        out.append(img)
    return strip_of(out)


def make_portal(frames=12, col=(0x7CFF6A, 0x2FC43A, 0x0E5A1E, 0xEAFFD8)):
    bright, mid, dark, core = col
    out = []
    cx, cy, rx, ry = 32, 31, 12, 22
    for f in range(frames):
        t = f / frames
        img = np.zeros((64, 64, 4), np.uint8)
        # A soft halo behind.
        glow(img, cx, cy, 26, mid, 0.35)
        for y in range(64):
            for x in range(64):
                ex, ey = (x - cx) / rx, (y - cy) / ry
                r = math.hypot(ex, ey)
                if r > 1.0:
                    continue
                a = math.atan2(ey, ex)
                v = math.sin(3 * a + 10 * r - t * 2 * math.pi)
                v2 = math.sin(5 * a - 4 * r + t * 4 * math.pi)
                lum = 0.5 + 0.35 * v + 0.12 * v2
                lum = lum * (1 - 0.3 * r) + max(0, 0.35 - r) * 1.6
                if r > 0.86:
                    c = bright if r < 0.94 else mid  # the rim
                elif lum > 0.9:
                    c = core
                elif lum > 0.66:
                    c = bright
                elif lum > 0.42:
                    c = mid
                else:
                    c = dark
                img[y, x, :3] = rgb(c)
                img[y, x, 3] = 255
        img = outline(img, 0x06200C)
        # Motes spiralling in.
        rng = np.random.default_rng(5)
        for k in range(10):
            a0 = rng.uniform(0, 2 * math.pi)
            ph = (t + k / 10) % 1.0
            rr = 1.5 - ph * 1.1
            a = a0 + ph * 4
            x, y = cx + math.cos(a) * rx * rr, cy + math.sin(a) * ry * rr
            if 0 <= x < 64 and 0 <= y < 64:
                img[int(y), int(x)] = (*rgb(core if k % 2 else bright).astype(np.uint8), 255)
        out.append(img)
    return strip_of(out)


def strip_of(frames):
    h, w = frames[0].shape[:2]
    s = np.zeros((h, w * len(frames), 4), np.uint8)
    for i, f in enumerate(frames):
        s[:, i * w:(i + 1) * w] = f
    return Image.fromarray(s, "RGBA")


def main():
    path = os.path.join(OUT, "index.json")
    with open(path) as f:
        index = json.load(f)
    make_stall((0xC8382E, 0xEDE2C8), 0x2E6A70, [0xE04A3A, 0xF2C84A, 0x6FCF4A, 0xE04A3A, 0xF2C84A], 0xFFD24A).save(os.path.join(OUT, "stall-market.png"))
    make_stall((0x2E7A44, 0xE2EDD0), 0x7A3A7A, [0xE04A5A, 0x4A9BFF, 0x6FCF4A, 0xF2C84A, 0xC89AFF], 0x6FCF4A).save(os.path.join(OUT, "stall-shop.png"))
    for name in ("stall-market", "stall-shop"):
        index[name] = {"file": f"props/{name}.png", "frames": 2, "w": 64, "h": 64, "anchor": [32, 52], "fps": 0}
    make_anvil().save(os.path.join(OUT, "anvil.png"))
    index["anvil"] = {"file": "props/anvil.png", "frames": 4, "w": 64, "h": 64, "anchor": [32, 50], "fps": 6}
    make_cave().save(os.path.join(OUT, "cave-hideout.png"))
    index["cave-hideout"] = {"file": "props/cave-hideout.png", "frames": 8, "w": 64, "h": 64, "anchor": [32, 54], "fps": 6}
    make_portal().save(os.path.join(OUT, "portal-green.png"))
    index["portal-green"] = {"file": "props/portal-green.png", "frames": 12, "w": 64, "h": 64, "anchor": [32, 54], "fps": 12}
    for k in ("gate-green", "gate-purple"):
        index.pop(k, None)
    with open(path, "w") as f:
        json.dump(index, f, indent=1)


if __name__ == "__main__":
    main()
