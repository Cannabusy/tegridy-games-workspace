"""FX-010 (REV-042, 2026-12-16): PVFX status/bleeding is a few drops at the feet that nobody
notices on a moving enemy. This composes a louder loop from two CC0 PVFX Foundry effects
already in art-src: the drips, 1.5x, plus a big spurt of impacts/blood-splat at the
chest twice a loop (a spurt every 0.8 s, so some blood shows nearly all the time). Writes
art-src/vfx/pvfx/status/bleeding-pulse/ (same manifest form as PVFX), which
tools/import_vfx.py STATUS_FX uses for sf-bleeding.
Run: python3 tools/compose_bleeding.py"""
import json
from pathlib import Path
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "art-src" / "vfx" / "pvfx"


def frames(effect):
    d = SRC / effect
    m = json.load(open(d / "manifest.json"))
    sh = Image.open(d / "sprite-sheet.png").convert("RGBA")
    return [sh.crop((f["sheet"]["x"], f["sheet"]["y"], f["sheet"]["x"] + f["sheet"]["width"], f["sheet"]["y"] + f["sheet"]["height"])) for f in m["frames"]], m


drips, m = frames("status/bleeding")
splat, _ = frames("impacts/blood-splat")
W, H = 84, 96
out = []
for i, d in enumerate(drips):
    c = Image.new("RGBA", (W, H))
    d2 = d.resize((d.width * 3 // 2, d.height * 3 // 2), Image.NEAREST)
    c.alpha_composite(d2, ((W - d2.width) // 2, H - d2.height))
    if i % 10 < 9:
        s = splat[i % 10 + 1]
        s = s.resize((s.width * 3 // 5, s.height * 3 // 5), Image.NEAREST)
        c.alpha_composite(s, ((W - s.width) // 2, 10))
    out.append(c)
to = SRC / "status" / "bleeding-pulse"
to.mkdir(parents=True, exist_ok=True)
sheet = Image.new("RGBA", (W * len(out), H))
for i, f in enumerate(out):
    sheet.paste(f, (i * W, 0))
sheet.save(to / "sprite-sheet.png", optimize=True)
man = {"schema": m["schema"], "program": "status/bleeding-pulse (composed by tools/compose_bleeding.py)", "loop_mode": "loop",
       "source_size": [W, H], "pivot": [W // 2, H - 5],
       "frames": [{"frame": i, "duration": f["duration"], "sheet": {"image": "sprite-sheet.png", "x": i * W, "y": 0, "width": W, "height": H, "scale": 1}} for i, f in enumerate(m["frames"])]}
json.dump(man, open(to / "manifest.json", "w"), indent=1)
print(f"  bleeding-pulse: {len(out)} frames {W}x{H}")
