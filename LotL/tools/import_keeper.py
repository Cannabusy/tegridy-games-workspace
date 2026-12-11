"""Import a Pocket Dim keeper sprite (a stall with its keeper, Austin's art) as a prop.

    python3 tools/import_keeper.py <picture.png> <market|shop|hideout>

Crops it to its drawn pixels, shrinks it to 144 px tall (box filter: the source is
upscaled pixel art) and writes content/sprites/props/keeper-<name>.png plus its index
entry (anchored at the middle of its bottom edge). `trade::stall` draws it in place of the
placeholder keeper. `hideout` writes props/hideout-bunker.png, the way into your hideout
(drawn by `trade::draw_world` in place of the cave)."""
import json
import os
import sys

import numpy as np
from PIL import Image

H = 144
src, name = sys.argv[1], sys.argv[2]
name = "hideout-bunker" if name == "hideout" else f"keeper-{name}"
im = Image.open(src).convert("RGBA")
a = np.array(im)
ys, xs = np.nonzero(a[:, :, 3] > 10)
im = im.crop((xs.min(), ys.min(), xs.max() + 1, ys.max() + 1))
w = round(im.width * H / im.height)
im = im.resize((w, H), Image.BOX)
# Snap alpha so edges stay crisp over the ground.
a = np.array(im)
a[:, :, 3] = np.where(a[:, :, 3] > 110, 255, 0)
out = "content/sprites/props"
Image.fromarray(a, "RGBA").save(os.path.join(out, f"{name}.png"))
path = os.path.join(out, "index.json")
index = json.load(open(path))
index[f"{name}"] = {"file": f"props/{name}.png", "frames": 1, "w": w, "h": H, "anchor": [w // 2, H - 2], "fps": 0}
json.dump(index, open(path, "w"), indent=1)
print(f"{name}: {w}x{H}")
