"""Builds the Windows icon from assets/icon/lotl.png (square, ideally 512x512 pixel art):

    python tools/make_icon.py [--src assets/icon/lotl.png]

Writes assets/icon/lotl.ico (16-256 px) and assets/icon/lotl.res (the icon as Windows resource
id 1). crates/client/build.rs and crates/editor/build.rs link lotl.res into LotL.exe and
LotL-editor.exe, which gives them their Explorer and taskbar icon; the window loads the same
resource at run time for its title bar.
"""
import argparse
import io
import struct
from pathlib import Path

from PIL import Image

SIZES = [256, 128, 64, 48, 32, 24, 16]


def scaled(img, size):
    # Pixel art: whole-number steps stay crisp with nearest; the in-between sizes are smoothed.
    w = img.width
    method = Image.NEAREST if w % size == 0 or size % 32 == 0 else Image.LANCZOS
    return img.resize((size, size), method)


def png_bytes(img):
    out = io.BytesIO()
    img.save(out, "PNG", optimize=True)
    return out.getvalue()


def entry(size, length):
    s = 0 if size >= 256 else size
    return struct.pack("<BBBBHHI", s, s, 0, 0, 1, 32, length)


def res_record(rtype, rid, data, flags):
    header = struct.pack("<HHHH", 0xFFFF, rtype, 0xFFFF, rid)
    header += struct.pack("<IHHII", 0, flags, 0x0409, 0, 0)
    out = struct.pack("<II", len(data), 8 + len(header)) + header + data
    return out + b"\0" * (-len(out) % 4)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--src", default="assets/icon/lotl.png")
    a = ap.parse_args()
    src = Image.open(a.src).convert("RGBA")
    images = [png_bytes(scaled(src, s)) for s in SIZES]
    out = Path(a.src).with_suffix("")

    # .ico: header, directory, then the PNG images.
    ico = struct.pack("<HHH", 0, 1, len(SIZES))
    offset = 6 + 16 * len(SIZES)
    for s, data in zip(SIZES, images):
        ico += entry(s, len(data)) + struct.pack("<I", offset)
        offset += len(data)
    ico += b"".join(images)
    out.with_suffix(".ico").write_bytes(ico)

    # .res: the empty first record, one RT_ICON (3) per size, then RT_GROUP_ICON (14) id 1.
    res = struct.pack("<II", 0, 32) + struct.pack("<HHHHIHHII", 0xFFFF, 0, 0xFFFF, 0, 0, 0, 0, 0, 0)
    group = struct.pack("<HHH", 0, 1, len(SIZES))
    for i, (s, data) in enumerate(zip(SIZES, images), start=1):
        res += res_record(3, i, data, 0x1010)
        group += entry(s, len(data)) + struct.pack("<H", i)
    res += res_record(14, 1, group, 0x1030)
    out.with_suffix(".res").write_bytes(res)
    print(f"wrote {out.with_suffix('.ico')} and {out.with_suffix('.res')}")


if __name__ == "__main__":
    main()
