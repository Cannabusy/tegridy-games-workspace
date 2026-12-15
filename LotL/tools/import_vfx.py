#!/usr/bin/env python3
"""Real effect art for shots and devices that were drawn as coloured shapes, from PVFX Foundry
(CC0, in Austin's LotL_Review_Effects.zip). Claude's picks; Austin swaps any he dislikes.

Sources: art-src/vfx/pvfx/<family>/<effect>/{sprite-sheet.png,manifest.json} (the "lit" tier,
grid layout). Copy them there with --from <pvfx-foundry-thirteen-spritesheets/effects>.

Shots: writes content/sprites/fx/Pv<Name>.png (frames side by side, scaled up by whole pixels)
and sets the row's "sprite" in content/shots.json (only that key; rows are matched by id).
Devices: writes content/sprites/props/dv-<device id>.png and a "dv-<device id>" entry in the
props index; the client draws it in place of the plain marker. "fit": the picture is stretched
to the device's reach (pulse, else trigger, else body radius); otherwise "tiles" tall.

    python3 tools/import_vfx.py [--from DIR]
"""
import json
import re
import shutil
import sys
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
SRC = ROOT / "art-src" / "vfx" / "pvfx"
FX = ROOT / "content" / "sprites" / "fx"
PROPS = ROOT / "content" / "sprites" / "props"
FX_PX = 120  # a shot frame's longest side after whole-pixel scaling, about the old strips' size

# (shot id, effect, first frame, last frame or None, anchor "pivot"|"center", length in tiles, fps or None = 1000/ms)
SHOTS = [
    ("staff-wave", "projectiles/water-bolt-flight", 0, None, "pivot", 1.2, None),
    ("katana-slash", "melee/quickdraw-slash", 3, 8, "center", 1.6, 24),
    ("dagger-stab", "melee/dagger-slash", 1, 5, "center", 1.0, 20),
    ("shuriken", "projectiles/shuriken-flight", 0, None, "center", 0.8, None),
    ("lute-note", "emotes/music-notes", 0, None, "center", 0.9, None),
    ("chain-bolt", "projectiles/lightning-bolt-flight", 0, None, "pivot", 1.4, None),
    ("ut-veil-wave", "projectiles/arcane-bolt-flight", 0, None, "pivot", 1.4, None),
    ("ut-cut", "melee/rapier-flurry", 0, 10, "center", 1.4, 30),
    ("ut-fang", "melee/spear-thrust", 1, 6, "center", 1.5, 20),
    ("ut-event-horizon", "arcane/gravity-well", 0, None, "center", 1.6, None),
    ("ut-void-bolt", "projectiles/shadow-bolt-flight", 0, None, "pivot", 1.5, None),
    ("axe-cleave", "melee/axe-smear", 1, 4, "center", 1.6, 14),
    ("scythe-sweep", "melee/scythe-reap", 1, 5, "center", 1.3, 16),
    # Primordial Grove (2026-12-14, from Austin's 2d-art repo, effects.zip: the same PVFX pack).
    ("thorn", "projectiles/thorn-shot-flight", 0, None, "pivot", 1.0, None),
    ("feather", "wind/wind-blade", 0, None, "pivot", 1.1, None),  # a wing's cut of air (fit)
]

# World props that are not devices: (props index key, effect, tiles tall).
PROPS_FX = [
    # Waystones (Austin, 2026-12-14): a glowing crystal on each plaza.
    ("waystone", "ambient/crystal-glow", 2.2),
]
# (device id, effect, fit to reach, tiles tall when not fitted)
DEVICES = [
    ("mending-totem", "holy/regen-aura", False, 1.4),
    ("mending-shrine", "holy/regen-aura", False, 1.6),
    ("war-banner", "status/power-up-aura", False, 1.4),
    ("cleansing-beacon", "ui/waypoint-beacon", False, 1.8),
    ("scorch", "fire/ground-flames", True, 1.0),
    ("fire-pool", "fire/ground-flames", True, 1.0),
    ("wisp-minion", "shadow/ghost-wisp", False, 0.9),
    ("valor-aura", "holy/sanctuary", True, 1.0),
    ("set-sanctuary", "holy/sanctuary", True, 1.0),
    ("warding-aura", "arcane/mana-shield", False, 1.8),  # an upright dome: small over its bearer, not stretched to the reach (Austin, 2026-12-15)
    ("void-mine", "shadow/doom-mark", False, 1.0),
    ("rift-tear", "shadow/void-rift", False, 1.6),
    ("infection-pool", "nature/poison-cloud", True, 1.0),
    ("set-contamination", "nature/poison-cloud", True, 1.0),
    ("set-discharge", "lightning/storm-field", True, 1.0),
    ("set-refrain", "emotes/music-notes", False, 1.0),
    ("set-ashen-ground", "smoke/ash-drift", True, 1.0),
    ("set-pale-flock", "holy/angel-feathers", False, 1.2),
    ("set-hex-circle", "shadow/hex-sigil", True, 1.0),
    ("set-gatekeeper", "arcane/portal-summon", False, 1.8),
    ("set-wild-heart", "nature/bloom-heal", False, 1.2),
    ("set-spectral-king", "shadow/necro-summon-circle", True, 1.0),
    ("set-marshal", "status/target-mark", True, 1.0),
    ("ring-slipstream", "wind/whirlwind", False, 1.3),
    # Dungeon objectives and hazards that were plain markers (main chat, 2026-12-14, Register 3 M2)
    ("elder-root", "nature/bloom-heal", False, 1.4),
    ("bramble-thicket", "nature/poison-cloud", True, 1.0),
    ("royal-banner", "status/power-up-aura", False, 1.4),
    ("grave-mist", "shadow/necro-summon-circle", True, 1.0),
    ("observatory-instrument", "arcane/mana-shield", False, 1.3),
    ("containment-control", "ui/waypoint-beacon", False, 1.6),
    # World event bosses' own dungeons (Register 3 M5)
    ("breach-anchor", "arcane/portal-summon", False, 1.6),
    ("sovereign-seal", "shadow/hex-sigil", False, 1.4),
    ("forge-core", "lightning/storm-field", False, 1.4),
    ("frozen-hearth", "fire/ground-flames", False, 1.2),
    ("black-ice", "smoke/ash-drift", True, 1.0),
    # The Broken Vow (Vaela the Heartrender): the candles of a wedding never finished.
    ("vow-candle", "ambient/candle-flame", False, 1.2),
    # The Everspring (the Thornmother): blooms that will not wilt, and her pollen.
    ("unwilting-bloom", "nature/sprout-burst", False, 1.2),
    ("pollen-haze", "nature/pollen-drift", True, 1.0),
    # The Last Noon (Solgarath): sundials stilled under a sun that would not set.
    ("stilled-sundial", "holy/divine-beam", False, 1.6),
    # The Hollow Fields (the Hollow Harvester): the lanterns that keep the harvest going.
    ("harvest-lantern", "ambient/lantern-glow", False, 1.3),
    # Deadman's Crossing (danger 14): the bells that ring noon again and again, and the dust.
    ("noon-bell", "ui/checkpoint-lit", False, 1.4),
    ("dust-devil", "ambient/sandstorm", True, 1.0),
    # Blacksite (danger 15): the terminals that keep the machine running, and its shelling.
    ("override-terminal", "scifi/hologram-glitch", False, 1.4),
    ("artillery-mark", "telegraphs/meteor-shadow", True, 1.0),
    # Broken Hour (danger 16): the seals that hold the hour still, and the moments that stop.
    ("hour-seal", "arcane/magic-circle", False, 1.4),
    ("stilled-moment", "arcane/time-stop", True, 1.0),
    # Hollow Prison (danger 17): the seals that keep it shut, and the sigils that bind.
    ("prison-seal", "ui/lock-unlock", False, 1.4),
    ("binding-sigil", "arcane/rune-trap", True, 1.0),
    # Reflection (danger 18): the mirrors that show what is true, and the glass that breaks.
    ("true-mirror", "holy/shield-bubble", False, 1.4),
    ("glass-storm", "ice/ice-shatter", True, 1.0),
    ("reality-anchor", "arcane/gravity-well", False, 1.4),
    ("unmade-ground", "shadow/void-rift", True, 1.2),
    # Forgotten Hamlet (danger 1): the hearths gone cold, and the Bailiff's writs.
    ("cold-hearth", "fire/campfire", False, 1.3),
    ("bailiff-writ", "shadow/doom-mark", True, 1.0),
    # Witchmire (danger 6): the hags' totems, and the hex circles Mother Malice draws.
    ("hag-totem", "shadow/ghost-wisp", False, 1.3),
    ("hex-circle", "shadow/curse", True, 1.0),
    # Bunker 17 (danger 7): the relays that call the reinforcements, and the grenades.
    ("signal-relay", "scifi/scanner-sweep", False, 1.4),
    ("frag-mark", "explosions/cluster-bomb", True, 1.0),
    # Crimson Monastery (danger 8): incense altars, and the blood petals Akatsume scatters.
    ("incense-altar", "smoke/chimney-smoke", False, 1.3),
    ("crimson-petals", "shadow/crimson-mist", True, 1.0),
]


def frames_of(effect):
    d = SRC / effect
    m = json.load(open(d / "manifest.json"))
    sheet = Image.open(d / "sprite-sheet.png").convert("RGBA")
    out = []
    for f in m["frames"]:
        s = f["sheet"]
        out.append(sheet.crop((s["x"], s["y"], s["x"] + s["width"], s["y"] + s["height"])))
    ms = m["frames"][0]["duration"]["numerator_ms"] / m["frames"][0]["duration"]["denominator"]
    return out, tuple(m["pivot"]), ms


def trim(frames, pivot):
    """Crop every frame to the box all of them fill; the pivot moves with it."""
    boxes = [f.getbbox() for f in frames if f.getbbox()]
    x0, y0 = min(b[0] for b in boxes), min(b[1] for b in boxes)
    x1, y1 = max(b[2] for b in boxes), max(b[3] for b in boxes)
    return [f.crop((x0, y0, x1, y1)) for f in frames], (pivot[0] - x0, pivot[1] - y0)


def strip(frames):
    w, h = frames[0].size
    out = Image.new("RGBA", (w * len(frames), h))
    for i, f in enumerate(frames):
        out.paste(f, (i * w, 0))
    return out


def shot_sprite_line(indent, sp):
    a = sp["anchor"]
    return (f'{indent}"sprite": {{ "file": "{sp["file"]}", "frames": {sp["frames"]}, "anchor": [{a[0]}, {a[1]}], '
            f'"length": {sp["length"]}, "fps": {sp["fps"]} }}')


def set_shot_sprite(text, sid, sp):
    start = text.index(f'"id": "{sid}"')
    line_start = text.rindex("\n", 0, start) + 1
    if text[line_start:start].strip() == "{":
        # A row on one line: swap its "sprite" or add one before its closing brace.
        end = text.index("\n", start)
        row = text[line_start:end]
        one = shot_sprite_line("", sp).replace("{ ", "{").replace(" }", "}")
        if '"sprite": {' in row:
            row = re.sub(r'"sprite": \{[^{}]*\}', one, row)
        else:
            close = row.rstrip(",").rstrip()
            assert close.endswith("}")
            row = close[:-1] + ", " + one + "}" + row[len(close):]
        return text[:line_start] + row + text[end:]
    end = text.index("\n  }", start)
    row = text[start:end]
    m = re.search(r'\n(\s*)"sprite": \{[^\n]*\}', row)
    if m:
        row = row[:m.start()] + "\n" + shot_sprite_line(m.group(1), sp) + row[m.end():]
    else:
        last = row.rstrip()
        indent = re.search(r'\n(\s*)"', row).group(1)
        row = last + ",\n" + shot_sprite_line(indent, sp) + row[len(last):]
    return text[:start] + row + text[end:]


def main():
    if "--from" in sys.argv:
        src = Path(sys.argv[sys.argv.index("--from") + 1])
        for effect in sorted({e for _, e, *_ in SHOTS} | {e for _, e, *_ in DEVICES} | {e for _, e, _ in PROPS_FX}):
            to = SRC / effect
            to.mkdir(parents=True, exist_ok=True)
            for f in ("sprite-sheet.png", "manifest.json"):
                shutil.copy(src / effect / "lit" / "grid" / f, to / f)
    shots_text = open(ROOT / "content" / "shots.json").read()
    for sid, effect, first, last, anchor, length, fps in SHOTS:
        frames, pivot, ms = frames_of(effect)
        frames = frames[first:None if last is None else last + 1]
        frames, pivot = trim(frames, pivot)
        w, h = frames[0].size
        k = max(1, FX_PX // max(w, h))
        frames = [f.resize((w * k, h * k), Image.NEAREST) for f in frames]
        name = "Pv" + "".join(p.capitalize() for p in re.split(r"[-/]", effect.split("/")[1]))
        strip(frames).save(FX / f"{name}.png", optimize=True)
        ax, ay = (pivot[0] * k, pivot[1] * k) if anchor == "pivot" else (w * k // 2, h * k // 2)
        sp = {"file": f"fx/{name}.png", "frames": len(frames), "anchor": [round(ax), round(ay)], "length": length,
              "fps": fps or round(1000 / ms)}
        shots_text = set_shot_sprite(shots_text, sid, sp)
        print(f"  shot {sid}: {effect} -> {sp['file']} ({len(frames)} frames)")
    open(ROOT / "content" / "shots.json", "w").write(shots_text)
    json.loads(shots_text)

    index = json.load(open(PROPS / "index.json"))
    for did, effect, fit, tiles in DEVICES:
        frames, pivot, ms = frames_of(effect)
        frames, pivot = trim(frames, pivot)
        w, h = frames[0].size
        strip(frames).save(PROPS / f"dv-{did}.png", optimize=True)
        # A fitted picture sits centred on the device; an upright one stands on its pivot.
        anchor = [w // 2, h // 2] if fit else [round(pivot[0]), round(pivot[1])]
        index[f"dv-{did}"] = {"file": f"props/dv-{did}.png", "frames": len(frames), "w": w, "h": h, "anchor": anchor,
                              "fps": round(1000 / ms), "tiles": tiles, "fit": fit}
        print(f"  device {did}: {effect} ({len(frames)} frames)")
    for key, effect, tiles in PROPS_FX:
        frames, pivot, ms = frames_of(effect)
        frames, pivot = trim(frames, pivot)
        w, h = frames[0].size
        strip(frames).save(PROPS / f"{key}.png", optimize=True)
        # Stands on the bottom middle of its picture.
        index[key] = {"file": f"props/{key}.png", "frames": len(frames), "w": w, "h": h, "anchor": [w // 2, h - 1],
                      "fps": round(1000 / ms), "tiles": tiles, "fit": False}
        print(f"  prop {key}: {effect} ({len(frames)} frames)")
    json.dump(index, open(PROPS / "index.json", "w"), indent=1)


if __name__ == "__main__":
    main()
