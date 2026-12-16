#!/usr/bin/env python3
"""Small pixel-art sprites (4 facings, or one): enemy skins and device pictures that are not
from the big 8-facing packs (Austin, 2026-12-14: 4-way enemy art is fine, as long as player
classes keep 8 directions).

Sources, copied in from the packs Austin sent (only what the game uses):
  art-src/small/hunt-animals/  craftpix "Free top-down hunt animals" (Tiled sheets, 32 px cells,
                               rows facing front, back, left, right)
  art-src/small/traps/         craftpix "Animated traps" (48 px cells, one row)
  art-src/small/drones/        Austin's drone sheets (16 x 32 px cells, one row)
  art-src/small/plants/        2d-art Plant1 pack: three biting plants (64 px cells, rows front,
                               back, left, right, as the hunt animals)
  art-src/small/golems/        2d-art Golem2 pack: its three rock golems (128 px cells, same rows)
  art-src/small/beholders/     2d-art Beholder1 pack: two of its three floating eyes (64 px cells,
                               same rows)

Writes content/sprites/chars/<skin>/<Clip>.png (rows in the rig's order: facing right first,
clockwise) with a rig and skin in content/skins.json (replaced if there), and
content/sprites/props/dv-<device>.png with its props index entry. Pixel art: drawn unsmoothed;
device pictures are scaled up by whole pixels.

    python3 tools/import_small.py
"""
import json
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "art-src" / "small"
CHARS = ROOT / "content" / "sprites" / "chars"
PROPS = ROOT / "content" / "sprites" / "props"

# Hunt-animal rows: front (south), back (north), left (west), right (east). Rigs want east,
# south, west, north.
HUNT_ROWS = [3, 0, 2, 1]

# (skin, tiles tall, tint, [(clip, source file, cell, rows, fps, loop)], roles)
SKINS = [
    # Sky Predator (Primordial Grove): a black grouse on the wing. No bird of prey exists in
    # any pack; this is the one bird with a flight cycle.
    ("sky-predator", 1.1, "#FFFFFF",
     [("Flight", "hunt-animals/Black_grouse_Flight.png", 32, HUNT_ROWS, 14, True),
      ("Hurt", "hunt-animals/Black_grouse_Hurt.png", 32, HUNT_ROWS, 14, False),
      ("Die", "hunt-animals/Black_grouse_Death.png", 32, HUNT_ROWS, 10, False)],
     {"idle": "Flight", "walk": "Flight", "run": "Flight", "attack": "Flight", "cast": "Flight", "hurt": "Hurt", "die": "Die"}),
    # The Everspring (the Thornmother's own dungeon, 2026-12-14): Austin's Plant1 and Golem2.
]


def small_set(sid, tall, folder, stem, cell, frames_fps):
    """A Plant1/Golem2-style set: one sheet per clip, rows front, back, left, right."""
    clips = [(clip, f"{folder}/{stem}_{src}_without_shadow.png", cell, HUNT_ROWS, fps, clip in ("Idle", "Walk", "Run"))
             for clip, src, fps in frames_fps]
    roles = {"idle": "Idle", "walk": "Walk", "run": "Run", "attack": "Attack", "cast": "Attack", "hurt": "Hurt", "die": "Die"}
    return (sid, tall, "#FFFFFF", clips, roles)


SMALL_CLIPS = [("Idle", "Idle", 8), ("Walk", "Walk", 10), ("Run", "Run", 12), ("Attack", "Attack", 14),
               ("Hurt", "Hurt", 12), ("Die", "Death", 10)]
SKINS += [
    small_set("snapjaw-bloom", 1.0, "plants", "Plant1", 64, SMALL_CLIPS),
    small_set("bulbspitter", 1.0, "plants", "Plant2", 64, SMALL_CLIPS),
    small_set("thornmaw", 1.3, "plants", "Plant3", 64, SMALL_CLIPS),
    small_set("rootbound-golem", 1.7, "golems", "Golem1", 128, SMALL_CLIPS),
    small_set("bramblewarden", 2.7, "golems", "Golem2", 128, SMALL_CLIPS),
]

# Blacksite (danger 15, 2026-12-15): the Assault Drone, Austin's electric drone (one facing;
# its idle hover, its crackling attack, its burst when it dies). The sheets mix 16 x 32 and
# 32 x 32 cells, so each is read into one row of 32 px cells (`drone_row`).
ONE = [0, 0, 0, 0]
SKINS += [
    ("assault-drone", 0.9, "#FFFFFF",
     [("Idle", ("elec_drone_idle.png", 16, 32), 32, ONE, 8, True),
      ("Attack", ("elec_drone_attack.png", 32, 32), 32, ONE, 14, False),
      ("Die", ("elec_drone_death.png", 32, 32), 32, ONE, 6, False)],
     {"idle": "Idle", "walk": "Idle", "run": "Idle", "attack": "Attack", "cast": "Attack", "hurt": "Idle", "die": "Die"}),
]
# Broken Hour (danger 16, 2026-12-15): Austin's third Golem2 golem as the Clockwork Guard, and
# two Beholder1 eyes: the pale one (a clock face ringed by its hours) as the Time Fragment, the
# dark violet one as the Paradox Wraith.
SKINS += [
    small_set("clockwork-guard", 2.1, "golems", "Golem3", 128, SMALL_CLIPS),
    small_set("time-fragment", 1.0, "beholders", "Beholder1", 64, SMALL_CLIPS),
    small_set("paradox-wraith", 1.4, "beholders", "Beholder3", 64, SMALL_CLIPS),
]
# Bunker 17 (danger 7, 2026-12-15): the Combat Drone, Austin's mine drone (one facing, its idle
# hover for every clip; the sheet has no attack or death), in an olive tint.
SKINS += [
    ("combat-drone", 0.8, "#D0C8A0",
     [("Idle", ("mine_drone_idle.png", 16, 32), 32, ONE, 8, True),
      ("Die", ("mine_drone_idle.png", 16, 32), 32, ONE, 14, False)],
     {"idle": "Idle", "walk": "Idle", "run": "Idle", "attack": "Idle", "cast": "Idle", "hurt": "Idle", "die": "Die"}),
]
# (device, source file, cell (w, h), frames to use, fps, scale, tiles tall)
DEVICES = [
    # The open jaws are a flat strip: 0.3 tiles tall is about 1.2 wide (S58, 2026-12-16; 0.8 drew a
    # 3.3-tile fence).
    ("snare-trap", "traps/large-trap.png", (48, 48), [0], 1, 2, 0.3),
    # turret: since 2026-12-16 the ballista turret in tools/import_vfx.py OBJECTS (Austin wanted a real turret).
    ("mine", "drones/mine_drone_idle.png", (16, 32), None, 6, 3, 0.7),
    ("seeker", "drones/elec_drone_charging.png", (16, 32), None, 12, 3, 0.7),
]


def drone_row(name, w, h):
    """One of Austin's electric drone sheets as a single row of 32 px square cells: frames are
    read left to right, top to bottom, and the 16 px wide ones are centred in a 32 px cell."""
    grid = cells(Image.open(SRC / "drones" / name).convert("RGBA"), w, h)
    frames = [f for row in grid for f in row if f.getbbox()]
    out = Image.new("RGBA", (32 * len(frames), 32))
    for i, f in enumerate(frames):
        out.paste(f, (i * 32 + (32 - w) // 2, 32 - h))
    return out


def load(src):
    return drone_row(*src) if isinstance(src, tuple) else Image.open(SRC / src).convert("RGBA")


def cells(sheet, w, h):
    return [[sheet.crop((x * w, y * h, (x + 1) * w, (y + 1) * h)) for x in range(sheet.width // w)] for y in range(sheet.height // h)]


def bbox_all(images):
    boxes = [i.getbbox() for i in images if i.getbbox()]
    return (min(b[0] for b in boxes), min(b[1] for b in boxes), max(b[2] for b in boxes), max(b[3] for b in boxes))


def main():
    s = json.load(open(ROOT / "content" / "skins.json"))
    for sid, tall, tint, clips, roles in SKINS:
        out = CHARS / sid
        out.mkdir(parents=True, exist_ok=True)
        rig_clips, cell, every = [], 32, []
        for name, src, cell, rows, fps, loop in clips:
            grid = cells(load(src), cell, cell)
            n = min(len(r) for r in grid)
            sheet = Image.new("RGBA", (cell * n, cell * len(rows)))
            for d, r in enumerate(rows):
                for f in range(n):
                    sheet.paste(grid[r][f], (f * cell, d * cell))
                    every.append(grid[r][f])
            sheet.save(out / f"{name}.png", optimize=True)
            rig_clips.append({"name": name, "file": f"{name}.png", "frames": n, "fps": fps, "loop": loop})
        x0, y0, x1, y1 = bbox_all(every)
        rig = {"id": sid, "cell": [cell, cell], "anchor": [cell // 2, y1 - 2], "dirs": 4, "first_faces_deg": 0,
               "clockwise": True, "tile_px": max(1, round((y1 - y0) / tall)), "smooth": False, "roles": roles, "clips": rig_clips}
        skin = {"id": sid, "rig": sid, "scale": 1, "layers": [{"folder": f"chars/{sid}", "tint": tint, "gain": 1}]}
        # Replaced where it stands (the pack's order is kept), or added at the end.
        for key, row in (("rigs", rig), ("skins", skin)):
            at = [i for i, r in enumerate(s[key]) if r["id"] == sid]
            if at:
                s[key][at[0]] = row
            else:
                s[key].append(row)
        print(f"  skin {sid}: {len(rig_clips)} clips, {cell} px cells, {rig['tile_px']} px a tile")
    open(ROOT / "content" / "skins.json", "w").write(json.dumps(s, indent=2) + "\n")

    index = json.load(open(PROPS / "index.json"))
    for did, src, (w, h), use, fps, k, tiles in DEVICES:
        row = cells(Image.open(SRC / src).convert("RGBA"), w, h)[0]
        frames = [row[i] for i in use] if use else [f for f in row if f.getbbox()]
        box = bbox_all(frames)
        frames = [f.crop(box) for f in frames]
        fw, fh = frames[0].size
        strip = Image.new("RGBA", (fw * k * len(frames), fh * k))
        for i, f in enumerate(frames):
            strip.paste(f.resize((fw * k, fh * k), Image.NEAREST), (i * fw * k, 0))
        strip.save(PROPS / f"dv-{did}.png", optimize=True)
        # Standing things stand on their feet: the anchor is the bottom middle.
        gone = index.get(f"dv-{did}", {}).get("gone")  # set by tools/import_vfx.py (GONE); kept
        index[f"dv-{did}"] = {"file": f"props/dv-{did}.png", "frames": len(frames), "w": fw * k, "h": fh * k,
                              "anchor": [fw * k // 2, fh * k - k], "fps": fps, "tiles": tiles, "fit": False}
        if gone:
            index[f"dv-{did}"]["gone"] = gone
        print(f"  device {did}: {src} ({len(frames)} frames)")
    json.dump(index, open(PROPS / "index.json", "w"), indent=1)


if __name__ == "__main__":
    main()
