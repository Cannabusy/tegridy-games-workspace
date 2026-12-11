#!/usr/bin/env python3
"""Pocket Dim set pieces, painted in code (2026-12-11, after Austin's reference shots):

* `props/gate-green.png`, `props/gate-purple.png`: a mossy stone arch on steps with a swirling
  vortex inside, glowing crystals on its pillars, 12 frames. The realm gate and the hideout gate.
* `props/stall-market.png`, `props/stall-shop.png`: market stalls, two frames each like before
  (0: the back, posts and awning; 1: the front, counter and goods), with crates, a hanging
  lantern and a sign.

    python3 tools/make_gates.py            (writes into content/sprites/props, updates index.json)
"""

import json
import math
import os

import numpy as np
from PIL import Image

OUT = os.path.join(os.path.dirname(__file__), "..", "content", "sprites", "props")


def rgb(c):
    return ((c >> 16) & 255, (c >> 8) & 255, c & 255)


def mix(a, b, t):
    a, b = rgb(a), rgb(b)
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))


class Pic:
    def __init__(self, w, h):
        self.a = np.zeros((h, w, 4), np.uint8)
        self.w, self.h = w, h

    def put(self, x, y, col, alpha=255):
        x, y = int(x), int(y)
        if 0 <= x < self.w and 0 <= y < self.h:
            c = rgb(col) if isinstance(col, int) else col
            if alpha >= 255 or self.a[y, x, 3] == 0:
                self.a[y, x] = (*c, alpha)
            else:
                k = alpha / 255
                old = self.a[y, x, :3].astype(float)
                self.a[y, x, :3] = (old * (1 - k) + np.array(c) * k).astype(np.uint8)
                self.a[y, x, 3] = max(self.a[y, x, 3], alpha)

    def rect(self, x0, y0, x1, y1, col, alpha=255):
        for y in range(int(y0), int(y1)):
            for x in range(int(x0), int(x1)):
                self.put(x, y, col, alpha)

    def outline(self, col=0x0A0D12):
        """A one-pixel dark edge round everything solid."""
        solid = self.a[:, :, 3] > 128
        edge = np.zeros_like(solid)
        for dy, dx in [(-1, 0), (1, 0), (0, -1), (0, 1)]:
            edge |= np.roll(np.roll(solid, dy, 0), dx, 1)
        edge &= ~solid
        self.a[edge] = (*rgb(col), 255)

    def image(self):
        return Image.fromarray(self.a, "RGBA")


# ---- The gate ------------------------------------------------------------------------------

STONE = [0x2A2F38, 0x3C434F, 0x515A68, 0x6A7484, 0x8892A2]
MOSS = [0x2E4A1E, 0x41662A, 0x5A8A36]


def stone_px(p, x, y, block_seed, shade):
    """A stone pixel: the block's own tone, lit from the top left, with a few speckles."""
    r = (block_seed * 2654435761 + x * 97 + y * 131) & 255
    k = max(0, min(len(STONE) - 1, shade + (1 if r < 30 else 0) - (1 if r > 235 else 0)))
    p.put(x, y, STONE[k])


def gate(colors, frame, frames, seed=7):
    W, H = 96, 96
    p = Pic(W, H)
    glow, mid, dark, core = colors
    cx = 48
    # Steps: three slabs, widest at the bottom.
    for i, (w, y0) in enumerate([(78, 84), (68, 79), (58, 74)]):
        x0 = cx - w // 2
        for y in range(y0, y0 + 5):
            for x in range(x0, x0 + w):
                shade = 3 if y == y0 else 2 if y < y0 + 3 else 1
                stone_px(p, x, y, i * 31 + (x - x0) // 10, shade)
            p.put(x0, y, STONE[0])
            p.put(x0 + w - 1, y, STONE[0])
        for x in range(x0, x0 + w, 10):
            for y in range(y0 + 1, y0 + 5):
                p.put(x, y, STONE[0])
    # Pillars: stone blocks with mortar, moss at the foot.
    for px0 in (12, 72):
        for y in range(24, 74):
            row = (y - 24) // 8
            for x in range(px0, px0 + 12):
                off = 6 if row % 2 else 0
                block = row * 3 + (x - px0 + off) // 6
                shade = 3 if x < px0 + 3 else 2 if x < px0 + 9 else 1
                if (y - 24) % 8 == 0 or (x - px0 + off) % 6 == 0:
                    p.put(x, y, STONE[0])
                else:
                    stone_px(p, x, y, block + px0, shade)
        # Moss creeping up.
        for x in range(px0, px0 + 12):
            top = 66 + int(3 * math.sin(x * 1.7 + px0)) - (2 if (x * 7 + px0) % 5 == 0 else 0)
            for y in range(top, 74):
                p.put(x, y, MOSS[(x + y) % 3])
        # A capital and a crystal on top, pulsing.
        for y in range(20, 24):
            for x in range(px0 - 2, px0 + 14):
                stone_px(p, x, y, px0 * 3, 3 if y == 20 else 2)
        pulse = 0.5 + 0.5 * math.sin(2 * math.pi * frame / frames + px0)
        for y in range(9, 20):
            half = (y - 9) // 2 if y < 15 else (19 - y)
            for x in range(px0 + 6 - half, px0 + 6 + half + 1):
                t = (x - (px0 + 6 - half)) / max(1, 2 * half)
                col = mix(core, glow, t) if y < 14 else mix(glow, mid, t)
                p.put(x, y, col)
        for r in range(1, 7):
            for a in range(0, 360, 12):
                x = px0 + 6 + r * math.cos(math.radians(a)) * 1.3
                y = 14 + r * math.sin(math.radians(a)) * 1.3
                if p.a[int(y) % H, int(x) % W, 3] == 0:
                    p.put(x, y, rgb(glow), int(70 * pulse / r))
    # The arch: a ring of wedge stones from pillar to pillar, a keystone with a glowing mark.
    acx, acy, ro, ri = cx, 40, 37, 27
    for y in range(0, 44):
        for x in range(4, 92):
            d = math.hypot(x - acx, (y - acy) * 1.0)
            if ri <= d < ro and y <= acy + 2:
                ang = math.degrees(math.atan2(acy - y, x - acx))
                wedge = int(ang // 15)
                edge = abs((ang % 15)) < 1.4 or d < ri + 1 or d >= ro - 1
                if edge:
                    p.put(x, y, STONE[0])
                else:
                    shade = 3 if d > ro - 4 else 2 if ang > 90 else 1
                    stone_px(p, x, y, wedge * 17 + 5, shade + (1 if y < 14 else 0))
    for y in range(1, 13):
        for x in range(cx - 6, cx + 7):
            if y in (1, 12) or x in (cx - 6, cx + 6):
                p.put(x, y, STONE[0])
            else:
                stone_px(p, x, y, 999, 3)
    for (dx, dy) in [(0, -3), (-1, -2), (1, -2), (-2, -1), (2, -1), (-2, 0), (2, 0), (-1, 1), (1, 1), (0, 2), (0, -1), (0, 0), (0, 1)]:
        p.put(cx + dx, 7 + dy, glow if (dx, dy) not in [(0, -1), (0, 0), (0, 1)] else core)
    # Moss trailing along the arch.
    for x in range(14, 82):
        if (x * 13) % 7 < 3:
            d = math.sqrt(max(0, ro * ro - (x - acx) ** 2))
            y = int(acy - d) + 1
            for k in range((x * 5) % 4 + 1):
                p.put(x, y + k, MOSS[(x + k) % 3])
    # The vortex: a spiral turning inward, bright at its heart, filling the opening.
    t = frame / frames
    for y in range(14, 75):
        for x in range(24, 73):
            ex, ey = (x - cx) / 23.0, (y - 46) / 30.0
            rr = ex * ex + ey * ey
            inside_arch = (y >= acy and 24 <= x < 72) or math.hypot(x - acx, y - acy) < ri
            if not inside_arch or y >= 74:
                continue
            r = math.sqrt(rr)
            a = math.atan2(ey, ex)
            v = math.sin(4 * a + 13 * r - t * 2 * math.pi)
            v2 = math.sin(7 * a - 5 * r + t * 4 * math.pi)
            lum = 0.48 + 0.38 * v + 0.12 * v2
            lum = lum * (1.0 - 0.35 * min(1, r)) + max(0, 0.45 - r) * 1.2
            if lum > 0.92:
                col = rgb(core)
            elif lum > 0.7:
                col = rgb(glow)
            elif lum > 0.45:
                col = rgb(mid)
            else:
                col = rgb(dark)
            p.put(x, y, col)
    p.outline()
    # Motes drifting up out of the vortex, and light spilling on the steps.
    rng = np.random.default_rng(seed)
    for k in range(14):
        x0 = rng.uniform(26, 70)
        speed = rng.uniform(0.6, 1.0)
        y = 74 - ((t * speed + k / 14) % 1.0) * 66
        x = x0 + 2 * math.sin(k + t * 6.28)
        p.put(x, y, core if k % 3 == 0 else glow, 230)
    for y in range(74, 90):
        for x in range(18, 78):
            k = 1 - abs(x - cx) / 30 - (y - 74) / 22
            if k > 0 and p.a[y, x, 3] > 0:
                p.put(x, y, rgb(glow), int(60 * k))
    return p.image()


# ---- Stalls --------------------------------------------------------------------------------

WOOD = [0x3A2414, 0x5A3820, 0x7A4E2C, 0x9A6A3C]


def stall(stripe, cloth, goods, sign, front):
    W, H = 64, 64
    p = Pic(W, H)
    if not front:
        # Posts, a crossbeam, an awning with scalloped edge and stripes, a lantern, a sign.
        for x0 in (6, 55):
            for y in range(14, 62):
                for x in range(x0, x0 + 3):
                    p.put(x, y, WOOD[1 if x == x0 + 2 else 2])
        for y in range(9, 26):
            # The awning slopes out towards the viewer: wider at the bottom.
            spread = (y - 9) // 3
            for x in range(8 - spread, 56 + spread):
                band = ((x + 64) // 6) % 2
                col = stripe[0] if band else stripe[1]
                if y < 11:
                    col = mix(col, 0xFFFFFF, 0.25)
                elif y > 21:
                    col = mix(col, 0x000000, 0.25)
                p.put(x, y, col)
        for x in range(3, 62):
            # Scallops.
            k = (x - 3) % 6
            depth = 3 if 1 <= k <= 4 else 2 if k in (0, 5) else 1
            band = ((x + 64) // 6) % 2
            for y in range(26, 26 + depth):
                p.put(x, y, mix(stripe[0] if band else stripe[1], 0x000000, 0.35))
        for x in range(10, 54):
            p.put(x, 8, WOOD[0])
        # The sign on the crossbeam.
        for y in range(1, 9):
            for x in range(24, 41):
                p.put(x, y, WOOD[3] if y == 1 else WOOD[2])
        for (dx, dy) in sign:
            p.put(32 + dx, 5 + dy, 0xFFD24A)
        # A lantern hanging from the left post.
        for y in range(29, 31):
            p.put(10, y, WOOD[0])
        for y in range(31, 36):
            for x in range(8, 13):
                p.put(x, y, 0xFFC24A if 9 <= x <= 11 and 32 <= y <= 34 else 0x3A2A1A)
        for r in range(1, 6):
            for a in range(0, 360, 20):
                p.put(10 + r * math.cos(math.radians(a)), 33 + r * math.sin(math.radians(a)), (255, 210, 120), int(60 / r))
        p.outline()
    else:
        # The counter: planks over a cloth front, goods on top, a crate and a barrel beside it.
        for y in range(40, 44):
            for x in range(10, 54):
                p.put(x, y, WOOD[3] if y == 40 else WOOD[2])
        for x in range(10, 54, 9):
            for y in range(40, 44):
                p.put(x, y, WOOD[0])
        for y in range(44, 58):
            for x in range(12, 52):
                fold = (x // 4) % 2
                p.put(x, y, mix(cloth, 0x000000, 0.18) if fold else cloth)
            p.put(12, y, WOOD[1])
            p.put(51, y, WOOD[1])
        for x in range(12, 52):
            p.put(x, 57, mix(cloth, 0xFFFFFF, 0.3) if x % 3 else cloth)
        for (x, col) in goods:
            for dy in range(3):
                for dx in range(3):
                    p.put(x + dx, 37 + dy, mix(col, 0xFFFFFF, 0.35) if (dx, dy) == (0, 0) else col)
        # A crate on the left, a barrel on the right.
        for y in range(48, 60):
            for x in range(1, 11):
                edge = y in (48, 59) or x in (1, 10) or x - 1 == y - 48 + 0
                p.put(x, y, WOOD[1] if edge else WOOD[2])
        for y in range(46, 60):
            w = 5 - (1 if y in (46, 59) else 0)
            for x in range(58 - w, 58 + w):
                band = y in (49, 56)
                p.put(x, y, 0x5A5A60 if band else WOOD[2 if x < 58 else 1])
        p.outline()
    return p.image()


def main():
    index_path = os.path.join(OUT, "index.json")
    with open(index_path) as f:
        index = json.load(f)
    frames = 12
    gates = {
        "gate-green": (0x7CFF6A, 0x2FC43A, 0x0E5A1E, 0xEAFFD8),
        "gate-purple": (0xC89AFF, 0x8A4AE0, 0x2E1050, 0xF4E8FF),
    }
    for name, colors in gates.items():
        strip = Image.new("RGBA", (96 * frames, 96))
        for k in range(frames):
            strip.paste(gate(colors, k, frames), (96 * k, 0))
        strip.save(os.path.join(OUT, f"{name}.png"))
        index[name] = {"file": f"props/{name}.png", "frames": frames, "w": 96, "h": 96, "anchor": [48, 88], "fps": 10}
    coin = [(dx, dy) for dx in range(-2, 3) for dy in range(-2, 3) if dx * dx + dy * dy <= 5]
    bottle = [(0, -3), (0, -2), (-1, -1), (0, -1), (1, -1), (-1, 0), (0, 0), (1, 0), (-1, 1), (0, 1), (1, 1), (-1, 2), (0, 2), (1, 2)]
    stalls = {
        "stall-market": ((0xC8382E, 0xEDE2C8), 0x2E6A70, [(14, 0xE04A3A), (19, 0xF2C84A), (34, 0x6FCF4A), (40, 0xE04A3A), (46, 0xF2C84A)], coin),
        "stall-shop": ((0x2E7A44, 0xE2EDD0), 0x7A3A7A, [(14, 0xE04A5A), (19, 0x4A9BFF), (34, 0x6FCF4A), (40, 0xF2C84A), (46, 0xC89AFF)], bottle),
    }
    for name, (stripe, cloth, goods, sign) in stalls.items():
        strip = Image.new("RGBA", (128, 64))
        strip.paste(stall(stripe, cloth, goods, sign, False), (0, 0))
        strip.paste(stall(stripe, cloth, goods, sign, True), (64, 0))
        strip.save(os.path.join(OUT, f"{name}.png"))
    with open(index_path, "w") as f:
        json.dump(index, f, indent=1)


if __name__ == "__main__":
    main()
