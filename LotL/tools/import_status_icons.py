#!/usr/bin/env python3
"""Status icons for the HUD buff row: one 32 x 32 cell per lw_shared::status id, in id order,
in content/sprites/ui/status.png, with content/sprites/ui/status.json ({"cell", "ids"}).

Each icon is the fullest frame of a PVFX Foundry effect (CC0, 2d-art effects.zip), cropped to
what it draws and fitted into the cell; a few are tinted so look-alikes differ. Sources are
copied to art-src/vfx/pvfx/<family>/<effect>/ (sprite-sheet.png + manifest.json, lit/grid).

    python3 tools/import_status_icons.py [--src <extracted effects dir>]
"""
import json, shutil, sys
from pathlib import Path
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "art-src" / "vfx" / "pvfx"
CELL = 32

# In lw_shared::status::IDS order: (status id, effect, tint or None).
ICONS = [
    ("armored", "ice/frost-armor", None),
    ("berserk", "status/berserk", None),
    ("damaging", "status/power-up-aura", None),
    ("energized", "lightning/static-burst", None),
    ("healing", "ui/heal-plus", None),
    ("speedy", "status/haste", None),
    ("inspired", "status/blessed", None),
    ("invincible", "holy/halo-crown", None),
    ("armor-broken", "ui/guard-break", None),
    ("bleeding", "impacts/blood-splat", None),
    ("cursed", "shadow/hex-sigil", None),
    ("dazed", "emotes/shock-lines", None),
    ("exposed", "status/target-mark", None),
    ("quiet", "ui/mana-pickup", None),
    ("sick", "ui/heal-plus", "#80C040"),
    ("silenced", "status/silenced", None),
    ("slowed", "status/slowed", None),
    ("stunned", "status/stun-stars", None),
    ("weak", "ui/debuff-arrow", "#F0A030"),
    ("paralyzed", "status/electrified", None),
    ("invisible", "scifi/cloak-shimmer", None),
    ("stasis", "ice/freeze-encase", None),
    ("invulnerable", "holy/barrier-block", None),
    ("petrified", "status/petrified", None),
    ("unstable", "arcane/shield-shatter", None),
    ("darkness", "shadow/void-implosion", None),
    ("confused", "emotes/question-mark", None),
    ("blind", "emotes/gloom-cloud", None),
    ("drunk", "emotes/music-notes", "#C8A040"),
    ("hallucinating", "arcane/polymorph-poof", None),
    ("time-locked", "arcane/time-stop", None),
    ("temporal-slow", "arcane/magic-circle", "#7890C8"),
    ("banished", "arcane/portal-summon", None),
    ("hexed", "shadow/curse", None),
    ("poisoned", "status/poisoned", None),
    ("warded", "holy/shield-bubble", None),
]


def fullest(effect):
    d = SRC / effect
    m = json.load(open(d / "manifest.json"))
    sheet = Image.open(d / "sprite-sheet.png").convert("RGBA")
    frames = [sheet.crop((f["sheet"]["x"], f["sheet"]["y"], f["sheet"]["x"] + f["sheet"]["width"], f["sheet"]["y"] + f["sheet"]["height"])) for f in m["frames"]]
    return max(frames, key=lambda f: sum(f.getchannel("A").histogram()[i] * i for i in range(256)))


def tint(img, hexcol):
    tr, tg, tb = (int(hexcol[i:i + 2], 16) for i in (1, 3, 5))
    px = img.load()
    for y in range(img.height):
        for x in range(img.width):
            r, g, b, a = px[x, y]
            if a:
                l = (r * 3 + g * 6 + b) / 2550
                px[x, y] = (round(tr * (0.35 + 0.9 * l)) if tr * (0.35 + 0.9 * l) < 255 else 255,
                            min(255, round(tg * (0.35 + 0.9 * l))), min(255, round(tb * (0.35 + 0.9 * l))), a)
    return img


def main():
    src = None
    if "--src" in sys.argv:
        src = Path(sys.argv[sys.argv.index("--src") + 1])
    out = Image.new("RGBA", (CELL * len(ICONS), CELL))
    for i, (sid, effect, col) in enumerate(ICONS):
        if src and not (SRC / effect / "manifest.json").exists():
            (SRC / effect).mkdir(parents=True, exist_ok=True)
            for f in ("sprite-sheet.png", "manifest.json"):
                shutil.copy(src / effect / "lit" / "grid" / f, SRC / effect / f)
        f = fullest(effect)
        # Cropped to what it clearly draws: faint stray specks would shrink the icon.
        f = f.crop(f.getchannel("A").point(lambda a: 255 if a > 90 else 0).getbbox() or f.getbbox())
        if col:
            f = tint(f, col)
        k = (CELL - 2) / max(f.width, f.height)
        f = f.resize((max(1, round(f.width * k)), max(1, round(f.height * k))), Image.LANCZOS)
        out.alpha_composite(f, (i * CELL + (CELL - f.width) // 2, (CELL - f.height) // 2))
        print(f"  {i:2} {sid}: {effect}" + (f" tinted {col}" if col else ""))
    dst = ROOT / "content" / "sprites" / "ui"
    dst.mkdir(parents=True, exist_ok=True)
    out.save(dst / "status.png", optimize=True)
    json.dump({"cell": CELL, "ids": [s for s, _, _ in ICONS]}, open(dst / "status.json", "w"), indent=1)


if __name__ == "__main__":
    main()
