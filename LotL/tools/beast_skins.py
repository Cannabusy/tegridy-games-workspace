#!/usr/bin/env python3
"""Enemy skins drawn from the pet animal sheets already in the pack (`sprites/pets`).

Austin (2026-12-14): no stand-in art; use what the archives hold. The 2D Animals mega pack and
dinosaur pack sheets (eight frames a row, eight facings, clips idle/walk/run/attack) are used
by pets; these rigs point enemy skins at the same files, so nothing is copied.
Usage, from LotL/: python3 tools/beast_skins.py   (idempotent: skips ids already present)
"""
import json
from PIL import Image

# (skin id, pet sheet name, tiles tall wanted, tint, scale %)
PICKS = [
    ("grove-ancient-stag", "beast-stag", 2.4, "#FFFFFF", 125),
    ("grove-first-beast-bear", "beast-grizzly", 3.0, "#D8C8B8", 100),
    ("grove-thornbeast", "dino-stegosaurus", 1.8, "#FFFFFF", 100),
    ("grove-wild-guardian", "beast-mammoth", 2.6, "#FFFFFF", 100),
    # Rimefather's Hall (event dungeon, Register 3 M5)
    ("snowpelt-tiger", "beast-white-tiger", 1.7, "#F4FAFF", 100),
    ("hoarfang", "beast-polar-bear", 2.8, "#E8F4FF", 115),
    # The Last Noon (Solgarath's own, event dungeon): the dinosaur sheets, sun-warmed.
    ("noon-raptor", "dino-red-raptor", 1.2, "#FFE8C8", 100),
    ("sunstalker", "dino-velociraptor", 1.1, "#FFF0D0", 100),
    ("spitfang", "dino-dilophosaurus", 1.5, "#FFFFFF", 100),
    ("sunhorn", "dino-armored-triceratops", 2.0, "#FFE0B0", 100),
    ("ashjaw", "dino-armored-t-rex", 3.0, "#FFD8A8", 115),
]

def feet_and_height(path):
    im = Image.open(path).convert("RGBA")
    c = im.size[0] // 8
    a = im.getchannel("A").point(lambda v: 255 if v > 40 else 0)
    top, bot = 10**9, -1
    for row in range(8):
        bb = a.crop((0, row * c, c, row * c + c)).getbbox()
        if bb:
            top, bot = min(top, bb[1]), max(bot, bb[3])
    return c, bot, bot - top

def main():
    path = "content/skins.json"
    s = json.load(open(path))
    have = {r["id"] for r in s["rigs"]} | {k["id"] for k in s["skins"]}
    for sid, sheet, tall, tint, scale in PICKS:
        if sid in have:
            continue
        cell, bot, height = feet_and_height(f"content/sprites/pets/{sheet}-idle.png")
        fps = {"idle": 7, "walk": 10, "run": 14, "attack": 18}
        s["rigs"].append({
            "id": sid, "cell": [cell, cell], "anchor": [cell // 2, bot - 3], "dirs": 8,
            "first_faces_deg": 0, "clockwise": True, "tile_px": max(1, round(height / tall)), "smooth": True,
            # No hurt, cast or death clips in these packs: a hurt or casting beast keeps its
            # idle or attack; the corpse fades on its idle frame.
            "roles": {"idle": "Idle", "walk": "Walk", "run": "Run", "attack": "Attack", "cast": "Attack", "hurt": "Idle", "die": "Idle"},
            "clips": [{"name": n.title(), "file": f"{sheet}-{n}.png", "frames": 8, "fps": f, "loop": n != "attack"} for n, f in fps.items()],
        })
        s["skins"].append({"id": sid, "rig": sid, "scale": scale / 100, "layers": [{"folder": "pets", "tint": tint, "gain": 1}]})
        print(f"{sid}: {sheet}, {cell}px cells, feet at {bot - 3}, {height}px tall, {round(height / tall)}px a tile")
    open(path, "w").write(json.dumps(s, indent=2) + "\n")

main()
