#!/usr/bin/env python3
"""Bake a TrueType font into the client's bitmap font format.

    python3 tools/bake_font.py <font.ttf> <pixel size> <out.bin> [--mono]

--mono bakes hard pixels with no smoothing (the world-label font: DejaVuSans-Bold.ttf at 10).

File layout, little-endian: line height (u8), ascent (u8), then for each of the 95
characters 32..126: advance (u8), width (u8), height (u8), x offset (i8), y offset from the
top of the line (i8), offset of its coverage bytes (u32). Then the coverage: one byte a pixel.
"""
import struct, sys
from PIL import ImageFont

path, size, out = sys.argv[1], int(sys.argv[2]), sys.argv[3]
mono = "--mono" in sys.argv[4:]
font = ImageFont.truetype(path, size)
ascent, descent = font.getmetrics()
table, cover = b"", b""
for code in range(32, 127):
    ch = chr(code)
    adv = round(font.getlength(ch))
    mask = font.getmask(ch, mode="1" if mono else "L")
    w, h = mask.size
    box = font.getbbox(ch)
    xoff, yoff = (box[0], box[1]) if w and h else (0, 0)
    table += struct.pack("<BBBbbI", adv, w, h, xoff, yoff, len(cover))
    cover += bytes(255 if v else 0 for v in mask) if mono else bytes(mask)
open(out, "wb").write(struct.pack("<BB", ascent + descent, ascent) + table + cover)
print(out, "line", ascent + descent, "bytes", 2 + len(table) + len(cover))
