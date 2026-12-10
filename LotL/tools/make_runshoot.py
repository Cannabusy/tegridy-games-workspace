#!/usr/bin/env python3
"""Bake a character's shoot-while-running clip: the run's legs with the attack's upper body.

    python tools/make_runshoot.py --skin class-archer
    python tools/make_runshoot.py --all

Writes AttackRun.png next to the skin's other clips and makes it the rig's "attack_run"
clip, looping, with the run's frame count and speed. In the game a character that moves while
attacking plays it on the run's own clock (backwards when moving away from the aim), so the
legs never stop, and the upper body cannot drift from them: each frame is one picture.

Every frame k is built from run frame k:

  * legs: the run frame below its waist, grown up from the feet (make_split.grown_from_feet),
    so the run's swinging hands drop out;
  * upper body: an attack frame (the attack's frames are spread over the run cycle, so the
    top half animates in step with the legs) without its own legs (make_split's torso cut),
    moved so its head and chest sit exactly where run frame k has them. The top follows the
    bottom: as the run bobs and sways, so does the upper body, pixel for pixel.

This replaces the separate Legs/Torso sheets (two clips on two clocks lined up by a bob
table), which drifted apart on flat art. The Soldier keeps its layered Legs/Torso split.

Needs Python 3.9+, Pillow and numpy.
"""

import argparse
import json
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import make_split as ms  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
CLASSES = ["class-knight", "class-archer", "class-paladin", "class-gunslinger", "class-deathknight", "class-arbalest", "class-riot"]


def measure(cell, hip):
    """Head top, waist row and the chest's middle (x) of a figure, or None. The waist is `hip`
    rows under the top of the head: measured on the standing figure, since a runner's lean
    or a lunge changes the figure's height but not where the belt is under the head."""
    m = cell[:, :, 3] >= ms.SOLID
    tb = ms.rows_of(m)
    if tb is None:
        return None
    top = tb[0]
    waist = top + hip
    c = ms.centroid(m[top:waist])
    return top, waist, (c[0] if c else cell.shape[1] / 2)


def legs_of(cell, start):
    """The run frame's legs: what is below row `start` and not arm, hand or chest coloured
    (make_split's palette sides), and not a thin piece of a colour worn all over (a weapon
    carried low). Unlike grown_from_feet it does not need to reach the feet, so trousers the
    colour of the shirt, or a boot only joined through the outline, are kept."""
    mask = cell[:, :, 3] >= ms.SOLID
    key = ms.pack_rgb(cell)
    share = np.vectorize(lambda v: ms.COLOURS.get(v, 0.5), otypes=[float])(key) if ms.COLOURS else np.full(mask.shape, 0.5)
    legish = mask & (share >= ms.LOW)
    mixed = mask & (share > ms.HIGH) & (share < ms.LOW)
    thick = ms.dilate(ms.erode(mixed | legish)) & mixed
    # A colour worn all over (armour, a shield, a cape) counts only over the columns the shins
    # and feet use, so a shield or cape carried low beside the legs stays out: the attack's
    # upper body brings its own.
    tb = ms.rows_of(mask)
    if tb is not None:
        cols = ms.leg_columns(mask, tb[0], tb[1], low_share=0.25, grow=2)
        thick &= cols[None, :]
    ok = legish | thick
    ok = ms.dilate(ok, 1) & mask & (share > ms.HIGH) | ok
    # The faint shadow and soft edges under the figure go with the legs.
    low = np.zeros_like(mask)
    low[start:] = True
    ok &= low
    ok |= low & (cell[:, :, 3] > 0) & (cell[:, :, 3] < ms.SOLID)
    # If the palette kept too little (trousers the shirt's colour), take everything below the
    # cut but bare skin (a swinging hand).
    below = mask & low
    if below.sum() and (ok & mask).sum() < 0.6 * below.sum():
        ok = (below & (share > 0.12)) | (low & (cell[:, :, 3] > 0) & (cell[:, :, 3] < ms.SOLID))
    # Crumbs: pieces smaller than a few pixels.
    seen = np.zeros_like(ok)
    for y, x in zip(*np.nonzero(ok & mask)):
        if seen[y, x]:
            continue
        one = np.zeros_like(ok)
        one[y, x] = True
        part = ms.flood(ok & mask, one, 0)
        seen |= part
        if part.sum() < 6:
            ok &= ~part
    return ok


def head(mask):
    """The top of the head and its middle (x): the first row at least 5 pixels wide (so a
    blade or barrel held up over the head is not taken for it), and the median x of the eight
    rows from there. The head rides the body exactly, frame by frame."""
    w = mask.sum(axis=1)
    rows = np.where(w >= 5)[0]
    if not len(rows):
        return None
    t = int(rows[0])
    xs = np.nonzero(mask[t:t + 8])[1]
    return t, float(np.median(xs))


def hips(mask, waist):
    """The middle (x) of a figure's hips: its pixels from the belt to a little below it."""
    xs = np.nonzero(mask[max(0, waist - 2):waist + 7])[1]
    return float(np.median(xs)) if len(xs) else None


def torso_of(att, waist, hip):
    """The attack frame above its waist, plus whatever below it does not join the feet (a
    weapon or hand held low); its own legs dropped."""
    a = att[:, :, 3]
    solid = a >= ms.SOLID
    keep = ~ms.grown_from_feet(att, waist - 2)
    keep[waist - 2:] &= solid[waist - 2:]
    keep = ms.tidy_torso(keep & (a > 0), solid, waist - 2)
    # If most of what is below the waist was kept, the palette could not tell the legs from
    # the rest (trousers the shirt's colour): cut at the waist instead, legs and all.
    low = solid[waist + 2:].sum()
    if low and keep[waist + 2:].sum() > 0.5 * low:
        keep = (a > 0).copy()
        keep[waist + 1:] = False
    # Nothing of the upper body reaches below the knees: what does is a foot the cut missed.
    keep[waist + hip // 2:] = False
    return np.where(keep[..., None], att, 0).astype(np.uint8)


def whole(mask):
    """Drop small loose bits (a swinging hand or gun cut off below the belt): keep the pieces
    at least a quarter the size of the biggest, which are the legs."""
    left = mask.copy()
    parts = []
    while left.any():
        seed = np.zeros_like(mask)
        y, x = np.argwhere(left)[0]
        seed[y, x] = True
        part = ms.flood(left, seed, 0)
        parts.append(part)
        left &= ~part
    if not parts:
        return mask
    big = max(p.sum() for p in parts)
    keep = np.zeros_like(mask)
    for p in parts:
        if p.sum() * 4 >= big:
            keep |= p
    return keep


def bake(run, att, idle, waist_share):
    dirs, rf, cell = run.shape[0], run.shape[1], run.shape[2]
    na = att.shape[1]
    out = np.zeros_like(run)
    pick = [(k * na) // rf for k in range(rf)]
    for d in range(dirs):
        tb = ms.rows_of(idle[d, 0, :, :, 3] >= ms.SOLID)
        hip = int(round((tb[1] - tb[0]) * waist_share)) if tb else int(cell * 0.3)
        # Where each head is (run frames and attack frames), and each attack frame's upper body.
        rh = [head(run[d, k, :, :, 3] >= ms.SOLID) for k in range(rf)]
        ah = [head(att[d, g, :, :, 3] >= ms.SOLID) for g in range(na)]
        tops = [torso_of(att[d, g], ah[g][0] + hip, hip) if ah[g] else None for g in range(na)]
        legs_k = []
        for k in range(rf):
            if rh[k] is None:
                legs_k.append(None)
                continue
            waist = rh[k][0] + hip
            # Legs: from a little above the waist, so the seam is covered by the shirt.
            legs = legs_of(run[d, k], waist - 4)
            # A leg kicked up behind reaches above the belt: grow the legs up into the rows
            # above the cut through the run's own pixels joined to them, so no thigh is left
            # floating. The attack's upper body is drawn over whatever of the run's waist this
            # brings along.
            solid = run[d, k, :, :, 3] >= ms.SOLID
            key = ms.pack_rgb(run[d, k])
            share = np.vectorize(lambda v: ms.COLOURS.get(v, 0.5), otypes=[float])(key)
            # Where the palette tells legs apart, only leg colours climb (not a shield or a
            # cape); where it cannot (trousers the shirt's colour), anything but bare skin.
            low = solid.copy()
            low[:waist] = False
            told = (low & (share >= ms.LOW)).sum() >= 0.6 * max(1, low.sum())
            band = solid & ((share >= ms.LOW) if told else (share > 0.12))
            band[: max(0, waist - 18)] = False
            legs_k.append(whole(legs | ms.flood(band, legs & solid, max(0, waist - 18))))
        # The top follows the bottom: the attack's belt goes exactly on this run frame's belt
        # (the top rows of its legs, above where the thighs part, so a leg reaching back does
        # not drag it), and its head rises and falls with the run's head.
        def belt(mask, waist):
            xs = np.nonzero(mask[max(0, waist - 4):waist + 1])[1]
            return float(np.median(xs)) if len(xs) else None
        rb = [belt(legs_k[k], rh[k][0] + hip) if rh[k] and legs_k[k] is not None else None for k in range(rf)]
        ab = [belt(tops[g][:, :, 3] >= ms.SOLID, ah[g][0] + hip) if ah[g] and tops[g] is not None else None for g in range(na)]
        for k in range(rf):
            g = pick[k]
            if rh[k] is None or ah[g] is None or tops[g] is None:
                out[d, k] = run[d, k]
                continue
            frame = np.where(legs_k[k][..., None], run[d, k], 0).astype(np.uint8)
            if rb[k] is None or ab[g] is None:
                out[d, k] = run[d, k]
                continue
            dx = int(round(rb[k] - ab[g]))
            dy = rh[k][0] - ah[g][0]
            ms.over(frame, ms.shift(tops[g], dx, dy))
            out[d, k] = frame
    return out


def one(content, skin_id, waist_share):
    skins_path = os.path.join(content, "skins.json")
    with open(skins_path) as f:
        pack = json.load(f)
    skin = next((s for s in pack["skins"] if s["id"] == skin_id), None) or sys.exit(f"no skin {skin_id}")
    rig = next(r for r in pack["rigs"] if r["id"] == skin["rig"])
    folder = os.path.join(content, "sprites", skin["layers"][0]["folder"])
    cell, dirs = rig["cell"][0], rig["dirs"]
    clip = {c["name"]: c for c in rig["clips"]}
    run_clip, att_clip = clip["Run"], clip["Attack"]
    run = ms.cells(os.path.join(folder, run_clip["file"]), cell, run_clip["frames"], dirs)
    att = ms.cells(os.path.join(folder, att_clip["file"]), cell, att_clip["frames"], dirs)
    learned = []
    for name in ("Idle", "Walk"):
        if name in clip:
            sheet = ms.cells(os.path.join(folder, clip[name]["file"]), cell, clip[name]["frames"], dirs)
            learned += [sheet[d, f] for d in range(sheet.shape[0]) for f in range(sheet.shape[1])]
    ms.learn_colours(learned, waist_share)
    idle_clip = clip.get("Idle", run_clip)
    idle = ms.cells(os.path.join(folder, idle_clip["file"]), cell, idle_clip["frames"], dirs)
    baked = bake(run, att, idle, waist_share)
    ms.save_sheet(os.path.join(folder, "AttackRun.png"), baked)
    # The old two-clock split goes: its sheets, roles and bob table.
    for name in ("Legs.png", "Torso.png"):
        p = os.path.join(folder, name)
        if os.path.exists(p):
            os.remove(p)
    rig["clips"] = [c for c in rig["clips"] if c["name"] not in ("Legs", "Torso", "AttackRun")]
    rig["clips"].append({"name": "AttackRun", "file": "AttackRun.png", "frames": int(baked.shape[1]), "fps": run_clip.get("fps", 20), "loop": True})
    roles = rig.setdefault("roles", {})
    roles.pop("legs", None)
    roles.pop("torso", None)
    roles["attack_run"] = "AttackRun"
    rig.pop("torso_bob", None)
    with open(skins_path, "w") as f:
        json.dump(pack, f, indent=2)
        f.write("\n")
    print(f"{skin_id}: AttackRun {baked.shape[1]} frames from Run x Attack ({att.shape[1]} frames)")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--skin", action="append", default=[])
    ap.add_argument("--all", action="store_true", help="every class but the Soldier")
    ap.add_argument("--content", default=os.path.join(HERE, "..", "content"))
    ap.add_argument("--waist", type=float, default=0.52, help="waist, as a share of the height from the head")
    a = ap.parse_args()
    for s in (CLASSES if a.all else a.skin):
        one(a.content, s, a.waist)


if __name__ == "__main__":
    main()
