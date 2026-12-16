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

Physical objects (OBJECTS): a grenade, a decoy, a summoned spirit drawn as the thing itself
from an item icon, a character sheet or an effect, upright and never stretched.

    python3 tools/import_vfx.py [--from DIR]
    python3 tools/import_vfx.py --only frag-grenade,decoy   (just these; nothing else rewritten)
    python3 tools/import_vfx.py --only effects              (the bursts, status loops and "gone" keys)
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
    # S58 (2026-12-16, amendment P121-A section 8): effects that were plain beads. Set and unique
    # bursts are where a volley starts: a short flash at its middle, sized to the device.
    ("set-phantom-blades", "projectiles/shuriken-flight", False, 0.8),
    ("set-echo", "arcane/magic-circle", True, 1.0),
    ("set-war-cry", "status/power-up-aura", False, 1.2),
    ("set-retaliation", "holy/shield-bubble", False, 1.2),
    ("set-moon-slash", "melee/scythe-reap", True, 1.0),
    ("set-exile-cut", "melee/quickdraw-slash", True, 1.0),
    ("set-overkill", "explosions/cluster-bomb", True, 1.0),
    ("secondary-crescent", "melee/scythe-reap", True, 1.0),
    ("secondary-arc", "lightning/storm-field", True, 1.0),
    ("secondary-ricochet", "status/target-mark", True, 1.0),
    ("ut-architect-echo", "arcane/magic-circle", True, 1.0),
    ("ut-black-rot", "nature/poison-cloud", True, 1.0),
    ("ut-singularity", "arcane/gravity-well", True, 1.0),
    ("ut-dimensional-fracture", "shadow/void-rift", True, 1.0),
    ("ut-temporal-anomaly", "arcane/time-stop", True, 1.0),
    ("ut-creation-pulse", "holy/sanctuary", True, 1.0),
]

# One-shot effects (S58 part 3, 2026-12-16): (props index key, effect, tiles tall). The client
# plays them as bursts (`props::BURSTS`, same order at the end): a summon or trap vanishing, a
# machine wrecked, an aura running out, a step's start and end, a status taking hold, a shift.
BURST_FX = [
    # FX-006 (S58 review): the old Holy Nova / Dark Spell / Heaven's Fury sheets from
    # tools/make_props.py read as flat pale blobs in game; PVFX art replaces them (same keys,
    # so re-running make_props.py would undo this: run `import_vfx.py --only effects` after it).
    ("holy-nova", "holy/holy-nova", 2.6),
    ("dark-burst", "shadow/shadow-burst", 2.6),
    ("heavens-fury", "holy/divine-beam", 3.2),
    ("fx-poof", "impacts/death-poof", 0.9),
    ("fx-wreck", "explosions/small-explosion", 1.4),
    ("fx-dispel", "arcane/dispel", 1.6),
    ("fx-blink-out", "arcane/blink-out", 1.7),
    ("fx-blink-in", "arcane/teleport-in", 1.7),
    ("fx-dash", "smoke/dash-dust", 0.6),
    ("fx-dash-in", "movement/air-dash-burst", 1.0),
    ("fx-haste", "wind/air-burst", 1.2),
    ("fx-vanish", "smoke/smoke-bomb", 1.4),
    ("fx-power", "status/power-up-aura", 1.4),
    ("fx-berserk", "status/berserk", 1.5),
    ("fx-shift", "nature/nature-cast", 1.5),
    # Austin 2026-12-16: Invisible = you at 20% with dust kicked up behind you as you move.
    ("fx-dust", "smoke/dust-puff", 0.55),
    # FX-008: the warp beam and the potion/heal sparkle were drawn in code (make_props.py
    # make_warp, make_sparkle); now PVFX. Same keys, so make_props.py must run before this.
    ("warp", "scifi/teleport-beam", 2.9),
    ("sparkle", "holy/holy-heal", 2.0),
    # FX-010 (2026-12-16): holy and arcane hits started after their strongest frames and showed
    # as one faint flash; they now start just after the bolt lands, a little bigger.
    # S58 review (2026-12-16): no drawn sparks or rings. Where a shot strikes, by what it is
    # (`fxpick.rs`): a blade's spark, a bullet's, or a spell's own impact by its colour. The
    # projectile impacts start with the bolt flying in; only the burst after it is kept
    # (frames from the fraction given). Centred on where it struck.
    ("fx-hit-spark", "impacts/hit-spark", 0.8, 0.1),
    ("fx-hit-bullet", "scifi/bullet-impact", 0.7, 0.1),
    ("fx-hit-fire", "projectiles/fireball-impact", 0.9, 0.12),
    ("fx-hit-ice", "projectiles/ice-shard-impact", 0.9, 0.3),
    ("fx-hit-water", "projectiles/water-bolt-impact", 0.9, 0.3),
    ("fx-hit-nature", "projectiles/acid-glob-impact", 0.7, 0.2),
    ("fx-hit-lightning", "projectiles/lightning-bolt-impact", 0.9, 0.25),
    ("fx-hit-holy", "projectiles/holy-lance-impact", 1.1, 0.06),
    ("fx-hit-arcane", "projectiles/arcane-bolt-impact", 1.1, 0.06),
    ("fx-hit-shadow", "projectiles/shadow-bolt-impact", 0.9, 0.25),
    # A spell leaving its caster, by the spell's colour (at the feet).
    ("fx-cast-fire", "fire/fire-cast", 1.3),
    ("fx-cast-ice", "ice/ice-cast", 1.3),
    ("fx-cast-water", "water/water-cast", 1.3),
    ("fx-cast-nature", "nature/nature-cast", 1.3),
    ("fx-cast-lightning", "lightning/lightning-cast", 1.3),
    ("fx-cast-holy", "holy/holy-cast", 1.3),
    ("fx-cast-arcane", "arcane/arcane-cast", 1.3),
    ("fx-cast-shadow", "shadow/shadow-cast", 1.3),
]
# A gun's flash, turned to 16 facings (frames = facings, from facing right, clockwise): the
# brightest frame of scifi/muzzle-flash, its back end on the middle of the picture.
MUZZLE = ("fx-muzzle", "scifi/muzzle-flash", 0.45, 16)
# Effects that last while a status does (looped on the character): (key, effect, tiles tall).
STATUS_FX = [
    ("sf-stun", "status/stun-stars", 0.45),
    ("sf-haste", "status/haste", 0.8),
    ("sf-ward", "holy/shield-bubble", 1.9),
    ("sf-cloak", "scifi/cloak-shimmer", 1.7),
    # S58 review: your own Damaging, Berserk, Armored and Healing, which were colour rings.
    ("sf-power", "status/power-up-aura", 1.0),
    ("sf-berserk", "status/berserk", 1.3),
    ("sf-armor", "ice/frost-armor", 1.5),
    ("sf-regen", "holy/regen-aura", 1.3),
    # Protocol 122: statuses others see on monsters and players (lw_shared::status::SHOWN).
    ("sf-slowed", "status/slowed", 1.0),
    # REV-005: Cursed and Weak were both small purple marks; Cursed is now a sigil under the
    # feet, Weak amber chevrons (TINT) drawn over the head (client MARK_FX lift).
    ("sf-cursed", "shadow/hex-sigil", 1.1),
    ("sf-weak", "ui/debuff-arrow", 0.6),
    ("sf-exposed", "status/target-mark", 1.0),
    ("sf-broken", "ui/guard-break", 0.8),
    ("sf-bleeding", "status/bleeding", 1.3),
    ("sf-paralyzed", "status/electrified", 1.1),
    ("sf-poisoned", "status/poisoned", 1.2),
    ("sf-stasis", "status/frozen-chill", 0.9),
    ("sf-tslow", "arcane/time-stop", 0.9),
    ("sf-locked", "status/petrified", 1.0),
    ("sf-inspired", "status/blessed", 1.2),
]
# What a device leaves as it goes (expires or is destroyed): its "gone" burst. Devices that go
# off (a burst) show their explosion instead.
GONE = {
    "turret": "fx-wreck", **{f"turret-{n}": "fx-wreck" for n in ("mg", "autocannon", "flame", "laser", "plasma", "beam", "missile")}, "seeker": "fx-wreck", "mine": "fx-wreck", "snare-trap": "fx-poof",
    "decoy": "fx-poof", "wisp-minion": "fx-poof", "swarmling": "fx-poof", "leech-wisp": "fx-poof",
    "guardian": "fx-poof", "valor-aura": "fx-dispel", "warding-aura": "fx-dispel",
}

# Physical objects (S58, 2026-12-16, amendment P121-A section 8: "a thrown grenade lying on the
# ground is a plain circle"): the thing itself, upright and about a tile or less, never stretched.
# Its reach or blast stays a ring on the ground under it. Sources:
#   ("icon", key)                  the ability item's own icon (content/sprites/items, 44 px cells)
#   ("sheet", file, cell, row, n)  a character sheet's first n frames of one row (cell px square)
#   ("pvfx", effect)               a PVFX effect, as DEVICES
# (device id, source, tiles tall, recolour (tint, strength 0-1) or None, opacity 0-1, tumble)
# "tumble": four quarter turns, played while it flies; on the ground it lies still (frame 0).
OBJECTS = [
    # The Soldier's Grenade styles: the olive pineapple reads as a grenade from above.
    ("frag-grenade", ("icon", "Grenade/4"), 0.7, None, 1.0, True),
    ("cluster-bomb", ("icon", "Grenade/1"), 0.7, None, 1.0, True),
    ("bomblet", ("icon", "Grenade/1"), 0.45, None, 1.0, True),
    ("fire-bomb", ("icon", "Grenade/6"), 0.75, None, 1.0, True),
    # The Witch's Mirror Step (Austin, 2026-12-16): a small copy of the Hideout's training
    # dummy where she stood, as it is drawn there.
    ("decoy", ("sheet", "content/sprites/props/dummies/mannequin1-idle.png", 32, 0, 1), 0.95, None, 1.0, False),
    # The Soldier's Sentry (Austin, 2026-12-16: "a real turret sprite"): the mounted ballista
    # turret of SmallScaleInt's 2D Fantasy Dungeon pack (Animations/Traps/Turret1), eight frames
    # that are eight facings from facing right, clockwise; the client turns it to its target.
    ("turret", ("files", [f"art-src/small/turret/CB{i}.png" for i in range(1, 9)]), 1.4, None, 1.0, False),
    # The Sentry's other looks (Austin, 2026-12-16: "there cant just be 1 single sentry"): his AI
    # turret sheet, cut by tools/slice_turrets.py; world.json's "turret-*" rows say which
    # Grenade wears which. The ballista stays for the low tiers.
    ("turret-mg", ("files", [f"art-src/turrets/mg/f{i}.png" for i in range(8)]), 1.4, None, 1.0, False),
    ("turret-autocannon", ("files", [f"art-src/turrets/autocannon/f{i}.png" for i in range(8)]), 1.4, None, 1.0, False),
    ("turret-flame", ("files", [f"art-src/turrets/flame/f{i}.png" for i in range(8)]), 1.4, None, 1.0, False),
    ("turret-laser", ("files", [f"art-src/turrets/laser/f{i}.png" for i in range(8)]), 1.4, None, 1.0, False),
    ("turret-plasma", ("files", [f"art-src/turrets/plasma/f{i}.png" for i in range(8)]), 1.4, None, 1.0, False),
    ("turret-beam", ("files", [f"art-src/turrets/beam/f{i}.png" for i in range(8)]), 1.4, None, 1.0, False),
    ("turret-missile", ("files", [f"art-src/turrets/missile/f{i}.png" for i in range(8)]), 1.4, None, 1.0, False),
    # The Summoner's Mace styles: small violet spirits, a crimson hungry wisp, a spectral guardian
    # (a rock golem turned ally blue and see-through, so it never reads as an enemy golem).
    ("swarmling", ("pvfx", "shadow/ghost-wisp"), 0.6, ("#D0A0FF", 0.7), 1.0, False),
    ("leech-wisp", ("pvfx", "shadow/ghost-wisp"), 0.85, ("#E04080", 0.7), 1.0, False),
    ("guardian", ("sheet", "art-src/small/golems/Golem1_Idle_without_shadow.png", 128, 0, 4), 1.3, ("#80A0FF", 0.8), 0.8, False),
    # A boss hazard (the Watcher's eyes): a floating eye, gilded.
    ("sentinel-eye", ("sheet", "art-src/small/beholders/Beholder1_Idle_without_shadow.png", 64, 0, 6), 1.0, ("#E0E060", 0.45), 1.0, False),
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


def icon_frames(key):
    idx = json.load(open(ROOT / "content" / "sprites" / "items" / "index.json"))
    sheet = Image.open(ROOT / "content" / "sprites" / "items" / "icons.png").convert("RGBA")
    c, cols, n = idx["cell"], idx["cols"], idx["icons"][key]
    return [sheet.crop(((n % cols) * c, (n // cols) * c, (n % cols + 1) * c, (n // cols + 1) * c))]


def sheet_frames(file, cell, row, n):
    sheet = Image.open(ROOT / file).convert("RGBA")
    return [sheet.crop((i * cell, row * cell, (i + 1) * cell, (row + 1) * cell)) for i in range(n)]


def recolour(f, tint, strength, opacity):
    """Toward `tint` by its own lightness (strength 0: as drawn), and see-through by `opacity`."""
    tr, tg, tb = (int(tint[i:i + 2], 16) for i in (1, 3, 5)) if tint else (255, 255, 255)
    px = f.load()
    for y in range(f.height):
        for x in range(f.width):
            r, g, b, a = px[x, y]
            if a == 0:
                continue
            if tint:
                l = (r * 3 + g * 6 + b) / 2550 * 1.25
                r, g, b = (round(v * (1 - strength) + min(255, t * l) * strength) for v, t in ((r, tr), (g, tg), (b, tb)))
            px[x, y] = (r, g, b, round(a * opacity))
    return f


def objects(only):
    index = json.load(open(PROPS / "index.json"))
    for did, src, tiles, tint, opacity, tumble in OBJECTS:
        if only and did not in only:
            continue
        fps = 8
        if src[0] == "icon":
            frames = icon_frames(src[1])
        elif src[0] == "sheet":
            frames = sheet_frames(*src[1:])
        elif src[0] == "files":
            frames = [Image.open(ROOT / f).convert("RGBA") for f in src[1]]
        else:
            frames, _, ms = frames_of(src[1])
            fps = round(1000 / ms)
        frames, _ = trim(frames, (0, 0))
        if tumble:
            # A square cell so the quarter turns keep its size; lying still, it is frame 0.
            s = max(frames[0].size)
            sq = Image.new("RGBA", (s, s))
            sq.paste(frames[0], ((s - frames[0].width) // 2, s - frames[0].height))
            frames, fps = [sq.rotate(-90 * k) for k in range(4)], 12
        frames = [recolour(f.copy(), tint[0] if tint else None, tint[1] if tint else 0, opacity) for f in frames]
        w, h = frames[0].size
        # Pixel art: scaled up by whole pixels so it stays crisp when drawn.
        k = max(1, 48 // h)
        frames = [f.resize((w * k, h * k), Image.NEAREST) for f in frames]
        strip(frames).save(PROPS / f"dv-{did}.png", optimize=True)
        # It stands on its bottom middle, as the shadow under it.
        index[f"dv-{did}"] = {"file": f"props/dv-{did}.png", "frames": len(frames), "w": w * k, "h": h * k,
                              "anchor": [w * k // 2, h * k - k], "fps": fps, "tiles": tiles, "fit": False}
        if tumble:
            index[f"dv-{did}"]["tumble"] = True
        if did in GONE:
            index[f"dv-{did}"]["gone"] = GONE[did]
        if src[0] == "files":
            # One frame per facing (from facing right, clockwise); not an animation.
            index[f"dv-{did}"]["facings"] = len(frames)
            index[f"dv-{did}"]["fps"] = 0
        print(f"  object {did}: {src[0]} {src[1]} ({len(frames)} frames)")
    json.dump(index, open(PROPS / "index.json", "w"), indent=1)


def main():
    # --only id,id: write just these devices and objects (no shots), leaving every other file as it is.
    only = set(sys.argv[sys.argv.index("--only") + 1].split(",")) if "--only" in sys.argv else set()
    if only:
        index = json.load(open(PROPS / "index.json"))
        for did, effect, fit, tiles in DEVICES:
            if did in only:
                write_device(index, did, effect, fit, tiles)
        json.dump(index, open(PROPS / "index.json", "w"), indent=1)
        objects(only)
        if "effects" in only:
            effects()
        if "rounds" in only:
            rounds()
        if "uniques" in only:
            uniques(sys.argv[sys.argv.index("--from") + 1] if "--from" in sys.argv else None)
        return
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
        write_device(index, did, effect, fit, tiles)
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
    objects(set())
    effects()


# Loops recoloured on import: key -> (tint, strength).
TINT = {"sf-weak": ("#F0A030", 0.85),
        # FX-010 (2026-12-16): the drops read as dark specks on enemies; bright blood red.
        "sf-bleeding": ("#FF2030", 0.6),
        # Drawn tinted by the client (a potion's colour, the warp colour): made white first.
        "warp": ("#FFFFFF", 1.0), "sparkle": ("#FFFFFF", 1.0)}


# FX-008 (2026-12-16): the gun rounds, the frag shard and the musket ball were strips drawn in code
# (tools/make_props.py make_tracer etc.). They are now PVFX scifi/bullet-tracer (CC0), tinted to
# each weapon's old colour (None: as drawn), written over the same fx/<name>.png; every shot using
# that file keeps its own drawn length. `--only rounds`. make_props.py no longer writes them.
ROUNDS = {
    "RifleRound": None,
    "FragShard": ("#C8B8A0", 0.7),
    "BrassRound": ("#C8A040", 0.6),
    "GreenTracer": ("#4AE06A", 0.8),
    "HeavyRound": ("#FF6A3A", 0.5),
    "FullAutoRound": ("#FFC020", 0.6),
    "FrostRound": ("#7AE0FF", 0.85),
    "HexRound": ("#B070FF", 0.85),
    "RendRound": ("#E03A3A", 0.8),
    "MagnumRound": ("#FFA040", 0.5),
    "DeadEyeRound": ("#FF3A5A", 0.8),
    "BallRound": ("#B8B4AC", 0.85),
    "KarRound": ("#D8C8A8", 0.7),
    "FamasRound": ("#4A8AFF", 0.85),
    "ScarRound": ("#E0C060", 0.6),
    "HkRound": ("#E8E8E8", 0.8),
    "AwpRound": ("#5AE0E0", 0.85),
    "FlareRound": ("#FF5A2A", 0.6),
    "Ap9Round": ("#3AE0C0", 0.85),
    "GoldRound": ("#FFD040", 0.7),
}


# FX-009 (2026-12-16): each special unique (untiered weapon) gets a look of its own. A unique
# with a pattern shot of its own (ut-*) has that shot's sprite set; one that fires its family's
# shot gets a copy of that shot (same flight, so no balance change) under a new id, with its own
# sprite and colour, and a world.json weapon_fx rule naming the item. `--only uniques`.
# (item key, shot it fires now, new shot id or None to restyle that shot, effect, tint,
#  "pivot" for a projectile or "center" for a swing, drawn length in tiles, colour)
UNIQUES = [
    ("sword-crownbreaker", "ut-crown-wave", None, "melee/spin-slash", ("#FFD040", 0.7), "center", 1.6, "#FFD040"),
    ("rifle-worldsplitter", "ut-split-round", None, "projectiles/fireball-flight", None, "pivot", 1.8, "#FF9A3A"),
    ("pistol-paradox", "ut-paradox-round", None, "scifi/plasma-bolt-flight", ("#B070FF", 0.8), "pivot", 1.1, "#B070FF"),
    ("greatsword-riftreaver", "ut-rift-cleave", None, "melee/greatsword-sweep", ("#9A50E0", 0.75), "center", 1.8, "#9A50E0"),
    ("staff-staff-of-the-shattered-veil", "ut-veil-wave", None, "projectiles/arcane-bolt-flight", ("#FF80E0", 0.8), "pivot", 1.3, "#C080FF"),
    ("dagger-riftfang", "ut-fang", None, "melee/shadow-claw", ("#8A60E0", 0.7), "center", 1.3, "#8A60E0"),
    ("wand-wand-of-the-last-word", "ut-last-word", None, "projectiles/holy-lance-flight", None, "pivot", 1.4, "#FFE890"),
    ("bow-shattered-sky", "arrow", "ut-shattered-sky", "projectiles/ice-shard-flight", None, "pivot", 1.1, "#9AE0FF"),
    ("sword-legionbreaker", "sword-slash", "ut-legionbreaker", "melee/spin-slash", ("#E05040", 0.6), "center", 1.6, "#E05040"),
    ("rifle-final-directive", "rifle-round", "ut-final-directive-round", "scifi/plasma-bolt-flight", None, "pivot", 1.1, "#5AE0FF"),
    ("bow-final-verse", "arrow", "ut-final-verse", "projectiles/arrow-flight", ("#C8A8FF", 0.7), "pivot", 2.2, "#C8A8FF"),
    ("pistol-frontier-justice", "pistol-round", "ut-frontier-justice-round", "scifi/bullet-tracer", ("#FFF4D0", 0.9), "pivot", 1.3, "#FFF4D0"),
    ("greatsword-kingsbane", "great-cleave", "ut-kingsbane", "melee/greatsword-sweep", ("#E03A3A", 0.75), "center", 1.8, "#E03A3A"),
    ("staff-dead-star", "staff-wave", "ut-dead-star", "projectiles/acid-glob-flight", ("#A060F0", 0.75), "pivot", 1.9, "#A060F0"),
    ("katana-moonless-blade", "katana-slash", "ut-moonless", "melee/quickdraw-slash", ("#4A5AA0", 0.85), "center", 1.6, "#4A5AA0"),
    ("dagger-silence", "dagger-stab", "ut-silence", "melee/dagger-slash", ("#E8ECF4", 0.9), "center", 1.0, "#E8ECF4"),
    ("wand-benediction", "wand-bolt", "ut-benediction", "projectiles/arcane-bolt-flight", ("#FFE070", 0.8), "pivot", 1.3, "#FFE070"),
    ("sword-oathkeeper", "sword-slash", "ut-oathkeeper", "melee/greatsword-sweep", ("#5AA8FF", 0.75), "center", 1.6, "#5AA8FF"),
    ("bow-huntsman-s-oath", "arrow", "ut-huntsmans-oath", "projectiles/arrow-flight", None, "pivot", 1.1, "#C8A070"),
    ("greatsword-realitybreaker", "great-cleave", "ut-realitybreaker", "wind/wind-slash-wave", ("#C060FF", 0.8), "center", 1.8, "#C060FF"),
    ("staff-shepherd-s-crook", "staff-wave", "ut-shepherds-crook", "projectiles/acid-glob-flight", ("#C8E080", 0.7), "pivot", 1.2, "#C8E080"),
    ("katana-dishonor", "katana-slash", "ut-dishonor", "melee/quickdraw-slash", ("#E02A3A", 0.85), "center", 1.6, "#E02A3A"),
    ("dagger-patient-zero", "dagger-stab", "ut-patient-zero", "melee/dagger-slash", ("#7AE03A", 0.85), "center", 1.0, "#7AE03A"),
    ("wand-thunderstrike", "wand-bolt", "ut-thunderstrike", "projectiles/lightning-bolt-flight", ("#FFF080", 0.6), "pivot", 1.4, "#FFF080"),
    ("sword-sacred-flame", "sword-slash", "ut-sacred-flame", "melee/axe-smear", ("#FF7A2A", 0.75), "center", 1.6, "#FF7A2A"),
    ("staff-yesterday", "staff-wave", "ut-yesterday", "projectiles/bone-spear-flight", ("#A8C8FF", 0.85), "pivot", 1.3, "#A8C8FF"),
    ("dagger-witching-hour", "dagger-stab", "ut-witching-hour", "melee/uppercut", ("#A040E0", 0.8), "center", 1.1, "#A040E0"),
    ("wand-covenant", "wand-bolt", "ut-covenant", "projectiles/fireball-flight", ("#FFF0A0", 0.6), "pivot", 1.9, "#FFD060"),
    ("wand-ancient-root", "wand-bolt", "ut-ancient-root", "projectiles/thorn-shot-flight", ("#A08A40", 0.6), "pivot", 1.2, "#8AA040"),
]


def uniques(src=None):
    """Retired items (a retired family, e.g. Baton) are left out: they no longer drop."""
    shots_text = open(ROOT / "content" / "shots.json").read()
    shots = {x["id"]: x for x in json.loads(shots_text)}
    world_text = open(ROOT / "content" / "world.json").read()
    doc = json.load(open(ROOT / "content" / "items.json"))
    items = {x["key"]: x for x in (doc if isinstance(doc, list) else doc["items"]) if isinstance(x, dict) and "key" in x}
    rules = []
    for key, base, new, effect, tint, anchor, length, colour in UNIQUES:
        if not (SRC / effect / "manifest.json").exists():
            (SRC / effect).mkdir(parents=True, exist_ok=True)
            for f in ("sprite-sheet.png", "manifest.json"):
                shutil.copy(Path(src) / effect / "lit" / "grid" / f, SRC / effect / f)
        frames, pivot, ms = frames_of(effect)
        if tint:
            frames = [recolour(f.copy(), tint[0], tint[1], 1.0) for f in frames]
        while len(frames) > 1 and frames[-1].getchannel("A").getextrema()[1] < 20:
            frames.pop()
        if anchor == "center":
            # A swing: only its strong frames (the build-up and fade read as nothing at speed).
            mass = [sum(i * n for i, n in enumerate(f.getchannel("A").histogram())) for f in frames]
            keep = [i for i, m in enumerate(mass) if m >= 0.35 * max(mass)]
            frames = frames[keep[0]:keep[-1] + 1]
        frames, pivot = trim(frames, pivot)
        w, h = frames[0].size
        k = max(1, FX_PX // max(w, h))
        frames = [f.resize((w * k, h * k), Image.NEAREST) for f in frames]
        sid = new or base
        name = "Ut" + "".join(p.capitalize() for p in sid.split("-")[1:])
        strip(frames).save(FX / f"{name}.png", optimize=True)
        ax, ay = (pivot[0] * k, pivot[1] * k) if anchor == "pivot" else (w * k // 2, h * k // 2)
        sp = {"file": f"fx/{name}.png", "frames": len(frames), "anchor": [round(ax), round(ay)], "length": length,
              "fps": round(1000 / ms)}
        if new:
            if new not in shots:
                row = dict(shots[base])
                row.update({"id": new, "name": items[key]["name"], "color": colour, "sprite": sp})
                line = "  " + json.dumps(row, ensure_ascii=False)
                shots_text = shots_text.rstrip().rstrip("]").rstrip() + ",\n" + line + "\n]\n"
                shots[new] = row
            else:
                shots_text = set_shot_sprite(shots_text, new, sp)
            rules.append(f'    {{ "weapon": "{items[key]["family"]}", "item": "{key}", "shot": "{new}" }},')
        else:
            shots_text = set_shot_sprite(shots_text, base, sp)
        print(f"  unique {key}: {sid} <- {effect}" + (f" tinted {tint[0]}" if tint else ""))
    json.loads(shots_text)
    open(ROOT / "content" / "shots.json", "w").write(shots_text)
    # The item rules go first (the first rule that matches wins), replacing any earlier set.
    head = '  "weapon_fx": [\n'
    at = world_text.index(head) + len(head)
    body = world_text[at:]
    body = "".join(l + "\n" for l in body.split("\n")[:-1] if '"item": "' not in l or '"weapon"' not in l) + body.split("\n")[-1]
    world_text = world_text[:at] + "\n".join(rules) + "\n" + body
    json.loads(world_text)
    open(ROOT / "content" / "world.json", "w").write(world_text)


def grown(sp):
    """The tracer's bright core is a smaller share of its frame than the old strips': drawn 1.4
    times as long so it reads as well (once: a shot already on the tracer keeps its length)."""
    return sp["length"] if sp["frames"] == 8 and sp["anchor"][0] > 60 else round(sp["length"] * 1.4, 2)


def rounds():
    shots = json.loads(open(ROOT / "content" / "shots.json").read())
    text = open(ROOT / "content" / "shots.json").read()
    for name, tint in ROUNDS.items():
        frames, pivot, ms = frames_of("scifi/bullet-tracer")
        if tint:
            frames = [recolour(f.copy(), tint[0], tint[1], 1.0) for f in frames]
        frames, pivot = trim(frames, pivot)
        w, h = frames[0].size
        k = max(1, FX_PX // max(w, h))
        frames = [f.resize((w * k, h * k), Image.NEAREST) for f in frames]
        strip(frames).save(FX / f"{name}.png", optimize=True)
        users = [x for x in shots if x.get("sprite", {}).get("file") == f"fx/{name}.png"]
        for x in users:
            sp = {"file": f"fx/{name}.png", "frames": len(frames), "anchor": [round(pivot[0] * k), round(pivot[1] * k)],
                  "length": grown(x["sprite"]), "fps": round(1000 / ms)}
            text = set_shot_sprite(text, x["id"], sp)
        print(f"  round {name}: scifi/bullet-tracer" + (f" tinted {tint[0]}" if tint else "") + f", {len(users)} shots")
    json.loads(text)
    open(ROOT / "content" / "shots.json", "w").write(text)


def effects():
    """The one-shot bursts and status loops, and each device's "gone" burst."""
    index = json.load(open(PROPS / "index.json"))
    for key, effect, tiles, *cut in BURST_FX + STATUS_FX:
        frames, pivot, ms = frames_of(effect)
        if cut:
            # Only the burst: from that fraction on, centred where it struck.
            frames = frames[int(len(frames) * cut[0]):]
        # FX-006: the packs end on faded-out frames; drop the (near) blank tail so a loop never
        # blinks off and a burst spends its time on something visible.
        while len(frames) > 1 and max(frames[-1].getchannel("A").getextrema()[1], 0) < 20:
            frames.pop()
        if key in TINT:
            frames = [recolour(f.copy(), TINT[key][0], TINT[key][1], 1.0) for f in frames]
        frames, pivot = trim(frames, pivot)
        if cut:
            pivot = (frames[0].width / 2, frames[0].height / 2)
        w, h = frames[0].size
        strip(frames).save(PROPS / f"{key}.png", optimize=True)
        index[key] = {"file": f"props/{key}.png", "frames": len(frames), "w": w, "h": h,
                      "anchor": [round(pivot[0]), round(pivot[1])], "fps": round(1000 / ms), "tiles": tiles,
                      "secs": round(len(frames) * ms / 1000, 2)}
        print(f"  effect {key}: {effect} ({len(frames)} frames, {len(frames) * ms / 1000:.2f} s)")
    # The muzzle flash: its brightest frame, turned to each facing about its back end.
    key, effect, tiles, n = MUZZLE
    frames, pivot, ms = frames_of(effect)
    best = max(frames, key=lambda f: sum(p[3] for p in f.getdata()))
    box = best.getbbox()
    best = best.crop(box)
    side = 2 * best.width + 2
    turned = []
    for i in range(n):
        sq = Image.new("RGBA", (side, side))
        sq.paste(best, (side // 2, side // 2 - best.height // 2))
        turned.append(sq.rotate(-360 * i / n, resample=Image.NEAREST, center=(side / 2, side / 2)))
    strip(turned).save(PROPS / f"{key}.png", optimize=True)
    index[key] = {"file": f"props/{key}.png", "frames": n, "w": side, "h": side, "anchor": [side // 2, side // 2],
                  "fps": 0, "tiles": tiles, "facings": n}
    print(f"  effect {key}: {effect} ({n} facings)")
    for did, key in GONE.items():
        if f"dv-{did}" in index:
            index[f"dv-{did}"]["gone"] = key
    json.dump(index, open(PROPS / "index.json", "w"), indent=1)


def write_device(index, did, effect, fit, tiles):
    frames, pivot, ms = frames_of(effect)
    frames, pivot = trim(frames, pivot)
    w, h = frames[0].size
    strip(frames).save(PROPS / f"dv-{did}.png", optimize=True)
    # A fitted picture sits centred on the device; an upright one stands on its pivot.
    anchor = [w // 2, h // 2] if fit else [round(pivot[0]), round(pivot[1])]
    index[f"dv-{did}"] = {"file": f"props/dv-{did}.png", "frames": len(frames), "w": w, "h": h, "anchor": anchor,
                          "fps": round(1000 / ms), "tiles": tiles, "fit": fit}
    if did in GONE:
        index[f"dv-{did}"]["gone"] = GONE[did]
    print(f"  device {did}: {effect} ({len(frames)} frames)")


if __name__ == "__main__":
    main()
