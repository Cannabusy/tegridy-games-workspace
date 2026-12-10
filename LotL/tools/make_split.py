#!/usr/bin/env python3
"""Make a character's upper/lower body split, for attacking while running.

    python tools/make_split.py --skin class-knight
    python tools/make_split.py --skin class-archer
    python tools/make_split.py --skin class-soldier --layers D:/art/sprite-viewer/assets/Soldier \
        --prefix Soldier_Isometric_ --run-src Rifle_Run_Loop --attack-src Rifle_Shoot

Writes two sheets next to the skin's other clips, and adds them to content/skins.json:

    Legs.png   the run cycle from the waist down (role "legs")
    Torso.png  the attack from the waist up, weapon and arms included (role "torso")

and the rig's "torso_bob": for each facing and each Legs frame, how far the torso moves so it
rides the hips as they bob. In the game a character that moves while attacking draws Legs on
the run's clock and Torso on the attack's clock, like an engine layering an upper-body
animation over locomotion: the legs never stop and the attack always plays in full.

Two ways to find the waist:

  * Layers (best): a Herosmith export made with Layers on has the trousers, shirt, vest,
    head and weapon as separate images. The legs sheet is Shadow + Legs + Feet (and the body
    below the trousers' top, only over the legs), the torso is everything else. The halves
    are lined up on the shirt hem, as in sprite-viewer's sprite-core/src/split.rs.
  * Silhouette (any art): with only the finished frames, the waist is put at a share of the
    figure's height (--waist, from the top of the head; 0.52 by default). Below it, the legs
    keep only the columns the feet and shins use, so the run's swinging hands drop out; above
    it the attack is whole, plus anything of it that reaches out low to the sides (a sword's
    swing). The halves are lined up on the head and the torso's middle. It cannot know what
    the art hides, so look at it in the game and adjust --waist if the belt line jumps.

Needs Python 3.9+, Pillow and numpy.
"""

import argparse
import json
import os
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
SOLID = 96  # alpha at or above this counts as part of the figure


def cells(path, cell, frames, dirs):
    """A sheet as an array [dir][frame] of RGBA cells."""
    im = np.asarray(Image.open(path).convert("RGBA"))
    if im.shape[0] != cell * dirs or im.shape[1] < cell * frames:
        sys.exit(f"{path}: {im.shape[1]} x {im.shape[0]}, expected {cell * frames} x {cell * dirs}")
    return im[: cell * dirs, : cell * frames].reshape(dirs, cell, frames, cell, 4).transpose(0, 2, 1, 3, 4).copy()


def save_sheet(path, arr):
    dirs, frames, cell = arr.shape[0], arr.shape[1], arr.shape[2]
    sheet = arr.transpose(0, 2, 1, 3, 4).reshape(dirs * cell, frames * cell, 4)
    Image.fromarray(np.ascontiguousarray(sheet), "RGBA").save(path, optimize=True)


def over(dst, src):
    """Straight-alpha src over dst, in place on dst (uint8 RGBA arrays of one size)."""
    sa = src[..., 3:4].astype(np.float32) / 255.0
    da = dst[..., 3:4].astype(np.float32) / 255.0
    oa = sa + da * (1.0 - sa)
    rgb = (src[..., :3] * sa + dst[..., :3] * da * (1.0 - sa)) / np.maximum(oa, 1e-6)
    dst[..., :3] = np.clip(rgb + 0.5, 0, 255).astype(np.uint8)
    dst[..., 3:4] = np.clip(oa * 255.0 + 0.5, 0, 255).astype(np.uint8)


def shift(img, dx, dy):
    """Move an image by whole pixels, filling with transparency."""
    out = np.zeros_like(img)
    h, w = img.shape[:2]
    xs, xd = (0, dx) if dx >= 0 else (-dx, 0)
    ys, yd = (0, dy) if dy >= 0 else (-dy, 0)
    cw, ch = w - abs(dx), h - abs(dy)
    if cw > 0 and ch > 0:
        out[yd:yd + ch, xd:xd + cw] = img[ys:ys + ch, xs:xs + cw]
    return out


def rows_of(mask):
    r = np.where(mask.any(axis=1))[0]
    return (int(r[0]), int(r[-1])) if len(r) else None


def centroid(mask):
    ys, xs = np.nonzero(mask)
    return (float(xs.mean()), float(ys.mean())) if len(xs) else None


def leg_columns(mask, top, bottom, low_share=0.3, grow=3):
    """Columns the lowest part of the figure (feet and shins) uses, widened a little."""
    w = mask.shape[1]
    start = int(bottom - (bottom - top) * low_share)
    cols = mask[start:bottom + 1].any(axis=0)
    out = np.zeros(w, bool)
    for x in np.nonzero(cols)[0]:
        out[max(0, x - grow):min(w, x + grow + 1)] = True
    return out


def erode(mask):
    """3 x 3 erosion: a pixel stays if all eight neighbours are set."""
    out = mask.copy()
    p = np.pad(mask, 1)
    h, w = mask.shape
    for dy in (0, 1, 2):
        for dx in (0, 1, 2):
            out &= p[dy:dy + h, dx:dx + w]
    return out


def dilate(mask, n=1):
    out = mask
    h, w = mask.shape
    for _ in range(n):
        p = np.pad(out, 1)
        grown = out.copy()
        for dy in (0, 1, 2):
            for dx in (0, 1, 2):
                grown |= p[dy:dy + h, dx:dx + w]
        out = grown
    return out


def flood(mask, seeds, start):
    """Pixels of `mask` at or below row `start` joined (8-way) to `seeds`."""
    h, w = mask.shape
    seen = seeds & mask
    seen[:start] = False
    stack = list(zip(*np.nonzero(seen)))
    while stack:
        y, x = stack.pop()
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                ny, nx = y + dy, x + dx
                if start <= ny < h and 0 <= nx < w and mask[ny, nx] and not seen[ny, nx]:
                    seen[ny, nx] = True
                    stack.append((ny, nx))
    return seen


# Where each colour of a skin's palette sits: from the standing and walking frames, the share
# of its pixels below the waist. Leg colours (trousers, boots) are nearly all below; arm,
# head and chest colours nearly all above; a bow, a staff or armour worn all over is mixed.
LOW, HIGH = 0.7, 0.3
COLOURS = {}


def learn_colours(frames, waist_share):
    """`frames`: arrays of (h, w, 4) cells. Fills COLOURS: packed RGB to its share below."""
    below, total = {}, {}
    for c in frames:
        m = c[:, :, 3] >= SOLID
        tb = rows_of(m)
        if tb is None:
            continue
        waist = int(round(tb[0] + (tb[1] - tb[0]) * waist_share))
        key = pack_rgb(c)
        ys, xs = np.nonzero(m)
        k = key[ys, xs]
        low = ys >= waist
        for v, n in zip(*np.unique(k, return_counts=True)):
            total[v] = total.get(v, 0) + int(n)
        for v, n in zip(*np.unique(k[low], return_counts=True)):
            below[v] = below.get(v, 0) + int(n)
    COLOURS.clear()
    COLOURS.update({v: below.get(v, 0) / n for v, n in total.items()})


def pack_rgb(cell):
    c = cell.astype(np.int64)
    return (c[:, :, 0] << 16) | (c[:, :, 1] << 8) | c[:, :, 2]


def grown_from_feet(cell, start):
    """The legs of a figure: pixels from row `start` down that join (8-way, staying below
    `start`) to its feet. Leg-coloured pixels always count; colours worn all over (armour, a
    bow) count only where the shape is thick, so a thin bow, staff or blade touching a leg
    stays out; arm and chest colours never count."""
    mask = cell[:, :, 3] >= SOLID
    if not mask.any():
        return np.zeros_like(mask)
    key = pack_rgb(cell)
    share = np.vectorize(lambda v: COLOURS.get(v, 0.5), otypes=[float])(key) if COLOURS else np.full(mask.shape, 0.5)
    legish = mask & (share >= LOW)
    mixed = mask & (share > HIGH) & (share < LOW)
    thick = dilate(erode(mixed | legish)) & mixed
    ok = legish | thick
    rows = np.where(ok[start:].any(axis=1))[0]
    if not len(rows):
        return np.zeros_like(mask)
    bottom = start + int(rows[-1])
    # Seeds: anything leg-like in the lower half of the legs (a raised foot, a leg tucked
    # behind the other that only meets it under the tunic).
    seeds = np.zeros_like(mask)
    lo = max(start, bottom - max(4, (bottom - start) // 2))
    seeds[lo:bottom + 1] = ok[lo:bottom + 1]
    legs = flood(ok, seeds, start)
    # The outline and edge pixels the thickness test took off, but no arm or chest colour.
    legs = dilate(legs, 1) & mask & (share > HIGH) | legs
    legs[:start] = False
    return legs


def tidy_torso(keep, solid, start):
    """Fill holes the leg cut left inside the torso (the middle of a shield held low), and
    drop crumbs below the waist that no longer join anything (the tip of a boot)."""
    h, w = keep.shape
    # Holes: solid pixels cut away that the outside cannot reach without crossing the torso.
    outside = np.zeros_like(keep)
    outside[0, :] = outside[-1, :] = True
    outside[:, 0] = outside[:, -1] = True
    outside &= ~keep
    outside = flood(~keep, outside, 0)
    keep = keep | (solid & ~outside)
    # Crumbs: pieces wholly below the waist smaller than a hand.
    seen = np.zeros_like(keep)
    for y, x in zip(*np.nonzero(keep[start:])):
        y += start
        if seen[y, x]:
            continue
        one = np.zeros_like(keep)
        one[y, x] = True
        part = flood(keep, one, 0)
        seen |= part
        ys = np.nonzero(part)[0]
        if ys.min() >= start and part.sum() < 30:
            keep &= ~part
    return keep


# ---- Silhouette mode --------------------------------------------------------------------------

def split_silhouette(run, att, waist_share):
    dirs, rf, cell = run.shape[0], run.shape[1], run.shape[2]
    legs = np.zeros_like(run)
    torso = np.zeros_like(att)
    bob = []
    for d in range(dirs):
        # The run: where the head and the hips are in each frame, and the torso's middle.
        tops, waists, mids, info = [], [], [], []
        for f in range(rf):
            m = run[d, f, :, :, 3] >= SOLID
            tb = rows_of(m)
            if tb is None:
                info.append(None)
                continue
            top, bottom = tb
            waist = int(round(top + (bottom - top) * waist_share))
            c = centroid(m[top:waist]) or (cell / 2, 0)
            info.append((top, bottom, waist, c[0]))
            tops.append(top)
            waists.append(waist)
            mids.append(c[0])
        top_mean, mid_mean = float(np.mean(tops)), float(np.mean(mids))
        row = []
        for f in range(rf):
            if info[f] is None:
                row.append((0, 0))
                continue
            top, bottom, waist, mid = info[f]
            # Legs: everything below the waist that joins up with the feet (both legs meet at
            # the hips), so a raised foot is never cut off and a swinging hand drops out.
            # (The shadow, faint, goes with the legs; it is not what they grow from, since a
            # figure in mid-stride is not touching it.)
            a = run[d, f, :, :, 3]
            keep = grown_from_feet(run[d, f], waist - 2)
            keep[waist - 2:] |= (a[waist - 2:] > 0) & (a[waist - 2:] < SOLID)
            legs[d, f] = np.where(keep[..., None], run[d, f], 0)
            row.append((int(round(mid - mid_mean)), int(round(top - top_mean))))
        bob.append(row)

        # The attack: each frame cut at its own waist, and moved so that waist sits where the
        # run's waist is on average (and its torso's middle over the run's): the hips are the
        # pin, so a lunge or a crouch in the attack bends the torso, not the legs.
        waist_mean = float(np.mean(waists))
        frames = []
        for g in range(att.shape[1]):
            m = att[d, g, :, :, 3] >= SOLID
            tb = rows_of(m)
            if tb is None:
                frames.append(None)
                continue
            top, bottom = tb
            waist = int(round(top + (bottom - top) * waist_share))
            frames.append((m, top, bottom, waist, (centroid(m[top:waist]) or (cell / 2, 0))[0]))
        lean_mean = float(np.mean([fr[4] for fr in frames if fr])) if any(frames) else cell / 2
        for g, fr in enumerate(frames):
            if fr is None:
                continue
            m, top, bottom, waist, mid = fr
            # Half of the attack's own lean is kept, so a lunge still reads.
            dx = int(round(mid_mean + 0.5 * (mid - lean_mean) - mid))
            dy = int(round(waist_mean - waist))
            # Everything above the waist, and below it whatever does not join the feet (a
            # weapon or a hand held low). The attack's own legs are dropped: the run's show.
            a = att[d, g, :, :, 3]
            keep = ~grown_from_feet(att[d, g], waist - 2)
            keep[waist - 2:] &= a[waist - 2:] >= SOLID
            keep = tidy_torso(keep & (a > 0), a >= SOLID, waist - 2)
            torso[d, g] = shift(np.where(keep[..., None], att[d, g], 0), dx, dy)
    return legs, torso, bob


# ---- Layers mode --------------------------------------------------------------------------------

class Parts:
    """One clip of a Herosmith Layers export: each part as [dir][frame] cells."""

    def __init__(self, folder, prefix, clip, cell, dirs):
        meta_path = os.path.join(folder, f"{prefix}{clip}.json")
        with open(meta_path) as f:
            meta = json.load(f)
        layers = meta.get("meta", {}).get("layers") or []
        if not layers:
            sys.exit(f"{meta_path}: not a Layers export (turn on Layers in Herosmith's export)")
        frames = int(meta["clips"][clip]["frames"])
        self.frames = frames
        self.order = [l["name"] for l in layers]
        self.parts = {l["name"]: cells(os.path.join(folder, l["image"]), cell, frames, dirs) for l in layers}

    def alpha(self, name, d, f):
        p = self.parts.get(name)
        return p[d, f, :, :, 3] >= SOLID if p is not None else None

    def any(self, names, d, f):
        m = None
        for n in names:
            a = self.alpha(n, d, f)
            if a is not None:
                m = a if m is None else (m | a)
        return m

    def hem(self, d, f):
        """The shirt hem: lowest row with 3+ shirt pixels, and the shirt's middle just above."""
        top = self.alpha("Top", d, f)
        if top is None:
            return None
        counts = top.sum(axis=1)
        rows = np.where(counts >= 3)[0]
        if not len(rows):
            return None
        y = int(rows[-1])
        xs = np.nonzero(top[max(0, y - 4):y + 1])[1]
        return (y, float(xs.mean()) if len(xs) else 64.0)

    def trousers_top(self, d, f):
        legs = self.alpha("Legs", d, f)
        r = rows_of(legs) if legs is not None else None
        return r[0] if r else None


def split_layers(run, att, cell, dirs):
    legs = np.zeros((dirs, run.frames, cell, cell, 4), np.uint8)
    torso = np.zeros((dirs, att.frames, cell, cell, 4), np.uint8)
    bob = []
    upper_parts = ["Top", "Vest", "Head", "Back", "Front"]
    for d in range(dirs):
        # The run's torso middle per frame (for the bob) and the hems (for the base shift).
        torso_c, hems_r = [], []
        for f in range(run.frames):
            m = run.any(["Top", "Vest", "Back", "Head"], d, f)
            torso_c.append(centroid(m) if m is not None else None)
            h = run.hem(d, f)
            if h:
                hems_r.append(h)
        valid = [c for c in torso_c if c]
        mean = (float(np.mean([c[0] for c in valid])), float(np.mean([c[1] for c in valid]))) if valid else (0.0, 0.0)
        bob.append([(int(round(c[0] - mean[0])), int(round(c[1] - mean[1]))) if c else (0, 0) for c in torso_c])
        hems_a = [h for h in (att.hem(d, g) for g in range(att.frames)) if h]
        if hems_r and hems_a:
            dy = int(round(np.median([h[0] for h in hems_r]) - np.median([h[0] for h in hems_a])))
            dx = int(round(np.median([h[1] for h in hems_r]) - np.median([h[1] for h in hems_a])))
        else:
            dx = dy = 0

        for f in range(run.frames):
            out = np.zeros((cell, cell, 4), np.uint8)
            waist = run.trousers_top(d, f)
            waist = waist if waist is not None else int(cell * 0.55)
            lm = run.any(["Legs", "Feet"], d, f)
            cols = np.zeros(cell, bool)
            if lm is not None:
                for x in np.nonzero(lm.any(axis=0))[0]:
                    cols[max(0, x - 2):min(cell, x + 3)] = True
            below = np.zeros((cell, cell), bool)
            below[waist:, :] = cols[None, :]
            for name in ["Shadow", "Body", "Legs", "Feet", "Top", "Vest"]:
                p = run.parts.get(name)
                if p is None:
                    continue
                img = p[d, f]
                if name in ("Body", "Top", "Vest"):
                    img = np.where(below[..., None], img, 0).astype(np.uint8)
                over(out, img)
            legs[d, f] = out

        for g in range(att.frames):
            out = np.zeros((cell, cell, 4), np.uint8)
            waist = att.trousers_top(d, g)
            waist = waist if waist is not None else int(cell * 0.55)
            above = np.zeros((cell, cell), bool)
            above[:waist + 2, :] = True
            for name in ["Behind", "Body"] + upper_parts:
                p = att.parts.get(name)
                if p is None:
                    continue
                img = p[d, g]
                if name == "Body":
                    img = np.where(above[..., None], img, 0).astype(np.uint8)
                over(out, img)
            torso[d, g] = shift(out, dx, dy)
    return legs, torso, bob


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--skin", required=True, help="skin id in skins.json, e.g. class-knight")
    ap.add_argument("--content", default=os.path.join(HERE, "..", "content"))
    ap.add_argument("--run", default="Run", help="the rig's run clip (silhouette mode)")
    ap.add_argument("--attack", default="Attack", help="the rig's attack clip (silhouette mode)")
    ap.add_argument("--waist", type=float, default=0.52, help="silhouette mode: waist, as a share of the height from the head")
    ap.add_argument("--layers", help="a Herosmith Layers export folder: use its part images")
    ap.add_argument("--prefix", default="", help="layers: file prefix, e.g. Soldier_Isometric_")
    ap.add_argument("--run-src", default="Rifle_Run_Loop", help="layers: the run clip's name in the export")
    ap.add_argument("--attack-src", default="Rifle_Shoot", help="layers: the attack clip's name in the export")
    a = ap.parse_args()

    skins_path = os.path.join(a.content, "skins.json")
    with open(skins_path) as f:
        pack = json.load(f)
    skin = next((s for s in pack["skins"] if s["id"] == a.skin), None) or sys.exit(f"no skin {a.skin}")
    rig = next(r for r in pack["rigs"] if r["id"] == skin["rig"])
    folder = os.path.join(a.content, "sprites", skin["layers"][0]["folder"])
    cell, dirs = rig["cell"][0], rig["dirs"]
    clip = {c["name"]: c for c in rig["clips"]}

    if a.layers:
        run = Parts(a.layers, a.prefix, a.run_src, cell, dirs)
        att = Parts(a.layers, a.prefix, a.attack_src, cell, dirs)
        legs, torso, bob = split_layers(run, att, cell, dirs)
        run_clip, att_clip = clip.get(a.run, {}), clip.get(a.attack, {})
    else:
        run_clip, att_clip = clip[a.run], clip[a.attack]
        run = cells(os.path.join(folder, run_clip["file"]), cell, run_clip["frames"], dirs)
        att = cells(os.path.join(folder, att_clip["file"]), cell, att_clip["frames"], dirs)
        learned = []
        for name in ("Idle", "Walk"):
            if name in clip:
                sheet = cells(os.path.join(folder, clip[name]["file"]), cell, clip[name]["frames"], dirs)
                learned += [sheet[d, f] for d in range(sheet.shape[0]) for f in range(sheet.shape[1])]
        learn_colours(learned, a.waist)
        legs, torso, bob = split_silhouette(run, att, a.waist)

    save_sheet(os.path.join(folder, "Legs.png"), legs)
    save_sheet(os.path.join(folder, "Torso.png"), torso)
    rig["clips"] = [c for c in rig["clips"] if c["name"] not in ("Legs", "Torso")]
    rig["clips"].append({"name": "Legs", "file": "Legs.png", "frames": int(legs.shape[1]), "fps": run_clip.get("fps", 20), "loop": True})
    rig["clips"].append({"name": "Torso", "file": "Torso.png", "frames": int(torso.shape[1]), "fps": att_clip.get("fps", 22), "loop": False})
    rig.setdefault("roles", {})
    rig["roles"]["legs"] = "Legs"
    rig["roles"]["torso"] = "Torso"
    rig["torso_bob"] = [[v for xy in row for v in xy] for row in bob]
    with open(skins_path, "w") as f:
        json.dump(pack, f, indent=2)
        f.write("\n")
    print(f"{a.skin}: Legs {legs.shape[1]} frames, Torso {torso.shape[1]} frames, {'layers' if a.layers else 'silhouette'} split")


if __name__ == "__main__":
    main()
