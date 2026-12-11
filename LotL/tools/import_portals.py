#!/usr/bin/env python3
"""Austin's portal packs (2026-12-11) into prop strips in `content/sprites/props/portals/`,
listed in `content/sprites/props/index.json` as "pt-" entries (other entries there are kept;
run this again after `make_props.py`, which rewrites the index).

Two packs, unpacked anywhere:

* Free Pixel Portals & Runes v1.1 (Mira Forge): `--runes` is its
  `Free_Pixel_Portals_and_Runes` folder. Used: the Starlit rift (the realm's gate) and the
  Solar rift (the way out of a dungeon), the Verdant, Tide, Ember and Arcane portals (dungeons,
  by `world.json` dungeon `portal`), each with its open, idle and close animations, and the Tide
  teleport flash (the beam when someone warps).
* Overgrown Portal Evolution, 3 stages (ThePixelGame): `--overgrown` is the folder holding the
  six "48x48 Side Scroller TD Overgrown ..." sheets. Each stage has an idle loop and a
  "Destroyed" collapse: overgrown, torn, torn and crackling.

Every strip of one portal shares an anchor (the middle of the cell, at the foot of what is
drawn in any of its frames, or the pack's own feet pivot for the rifts), so going from opening
to idle to closing never jumps.

    python3 tools/import_portals.py --runes /tmp/packs/Free_Pixel_Portals_and_Runes \\
        --overgrown "/tmp/packs/Overgrown Portal Evolution - 3 Stages (Torn & Electric)"
"""

import argparse
import json
import os

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
PROPS = os.path.join(HERE, "..", "content", "sprites", "props")
OUT = os.path.join(PROPS, "portals")

# (prop name, effect folder, size, fps). Names are what `props.rs` asks for.
RUNES = [
    ("rift", "17_starlit_rift", 64),
    ("exit", "20_solar_rift", 64),
    ("verdant", "02_verdant_portal", 128),
    ("tide", "04_tide_portal", 128),
    ("ember", "03_ember_portal", 128),
    ("arcane", "01_arcane_portal", 128),
]
OVERGROWN = ["Overgrown Portal", "Overgrown Torn Portal", "Overgrown Electric Torn Portal"]


def frames_of(strip, cw):
    return [strip.crop((x, 0, x + cw, strip.height)) for x in range(0, strip.width - cw + 1, cw)]


def foot(frames):
    return max(f.getbbox()[3] for f in frames if f.getbbox())


def save(index, name, frames, anchor, fps):
    w, h = frames[0].size
    out = Image.new("RGBA", (w * len(frames), h))
    for k, f in enumerate(frames):
        out.paste(f, (k * w, 0))
    out.save(os.path.join(OUT, f"{name}.png"), optimize=True)
    index[f"pt-{name}"] = {"file": f"props/portals/{name}.png", "frames": len(frames), "w": w, "h": h, "anchor": list(anchor), "fps": fps}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--runes", required=True)
    ap.add_argument("--overgrown", required=True)
    a = ap.parse_args()
    os.makedirs(OUT, exist_ok=True)
    index_path = os.path.join(PROPS, "index.json")
    with open(index_path) as f:
        index = json.load(f)
    index = {k: v for k, v in index.items() if not k.startswith("pt-")}

    pack = {}
    with open(os.path.join(a.runes, "pack_upgrade.json")) as f:
        for e in json.load(f)["effects"]:
            pack[e["slug"]] = e
    for name, folder, size in RUNES:
        slug = folder.split("_", 1)[1]
        base = os.path.join(a.runes, "effects", folder, f"{size}x{size}")
        anims = {k: frames_of(Image.open(os.path.join(base, f"{slug}_{size}x{size}_{k}_strip.png")).convert("RGBA"), size) for k in ("open", "idle", "close")}
        # Drop empty cells at the ends of a strip, but keep the rift's empty last close frame
        # out too: the caller stops drawing when the close ends.
        for k in anims:
            anims[k] = [f for f in anims[k] if f.getbbox()]
        piv = next((s["pivot"] for s in pack.get(slug, {}).get("sizes", []) if s["w"] == size), None)
        anchor = (piv["x"], piv["y"]) if piv else (size // 2, foot(anims["idle"] + anims["open"]))
        for k, fr in anims.items():
            save(index, f"{name}-{k}", fr, anchor, 12)

    # Teleport flash: a ring on the ground, a beam up and sparks. Its foot is the ring.
    tp = Image.open(os.path.join(a.runes, "effects", "12_tide_teleport", "64x64", "tide_teleport_64x64_sheet.png")).convert("RGBA")
    tpf = frames_of(tp, 64)
    tpf = [f for f in tpf if f.getbbox()]
    save(index, "teleport", tpf, (32, 59), 15)

    for k, stem in enumerate(OVERGROWN):
        idle = frames_of(Image.open(os.path.join(a.overgrown, f"48x48 Side Scroller TD {stem}.png")).convert("RGBA"), 48)
        gone = frames_of(Image.open(os.path.join(a.overgrown, f"48x48 Side Scroller TD {stem} Destroyed.png")).convert("RGBA"), 48)
        anchor = (24, foot(idle))
        save(index, f"overgrown{k + 1}-idle", idle, anchor, 6)
        save(index, f"overgrown{k + 1}-break", [f for f in gone if f.getbbox()], anchor, 10)

    with open(index_path, "w") as f:
        json.dump(index, f, indent=1)
    print(f"{sum(1 for k in index if k.startswith('pt-'))} portal strips")


if __name__ == "__main__":
    main()
