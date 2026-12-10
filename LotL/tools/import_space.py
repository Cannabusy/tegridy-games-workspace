"""Import the space backdrop art for the sign-in screens into content/sprites/space/.

    python tools/import_space.py --bg <unpacked space_background_pack> --planets <unpacked Planets>

Every file is written as 8-bit RGBA PNG (the only kind the game's decoder reads). Needs Pillow.
"""
import argparse, os
from PIL import Image

ap = argparse.ArgumentParser()
ap.add_argument("--bg", required=True)
ap.add_argument("--planets", required=True)
ap.add_argument("--out", default=os.path.join(os.path.dirname(__file__), "..", "content", "sprites", "space"))
a = ap.parse_args()
assets = os.path.join(a.bg, "space_background_pack", "Assets")
blue, red = os.path.join(assets, "Blue Version", "layered"), os.path.join(assets, "Old Version", "layers")
files = {
    "blue-back": os.path.join(blue, "blue-back.png"),
    "blue-stars": os.path.join(blue, "blue-stars.png"),
    "red-back": os.path.join(red, "parallax-space-backgound.png"),
    "red-stars": os.path.join(red, "parallax-space-stars.png"),
    "red-far": os.path.join(red, "parallax-space-far-planets.png"),
    "planet-blue-big": os.path.join(blue, "prop-planet-big.png"),
    "planet-blue-small": os.path.join(blue, "prop-planet-small.png"),
    "planet-red-big": os.path.join(red, "parallax-space-big-planet.png"),
    "planet-ringed": os.path.join(red, "parallax-space-ring-planet.png"),
    "asteroid-1": os.path.join(blue, "asteroid-1.png"),
    "asteroid-2": os.path.join(blue, "asteroid-2.png"),
    "planet-terran": os.path.join(a.planets, "Terran.png"),
    "planet-ice": os.path.join(a.planets, "Ice.png"),
    "planet-lava": os.path.join(a.planets, "Lava.png"),
    "planet-barren": os.path.join(a.planets, "Baren.png"),
    "black-hole": os.path.join(a.planets, "Black_hole.png"),
}
os.makedirs(a.out, exist_ok=True)
for name, src in files.items():
    Image.open(src).convert("RGBA").save(os.path.join(a.out, name + ".png"), optimize=True)
    print("wrote", name)
