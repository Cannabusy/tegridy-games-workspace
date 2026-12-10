"""Copy the pet art packs into content/sprites/pets as plain 8-bit RGBA PNGs.

    python tools/import_pets.py --packs "D:/art"

`--packs` is a folder holding the unzipped (or zipped) packs:
  Eggs by Onocentaur      -> eggs.png (Colorful: 32 designs x 13 frames, 16 px), incubator.png
  Birds by Onocentaur     -> birds.png (37 birds and an egg, 4 facings, 8 px)
  Pet Cats Pack           -> cat-N-idle/walk/run/sit/meow.png (50 px frames, facing right)
Needs Pillow.
"""
import argparse, io, os, sys, zipfile
from PIL import Image

OUT = os.path.join(os.path.dirname(__file__), "..", "content", "sprites", "pets")


def find(packs, *names):
    """Yield (path, opener) for every file in the folders or zips under `packs` whose path ends with one of `names`."""
    for root, _, files in os.walk(packs):
        for f in files:
            p = os.path.join(root, f)
            if f.lower().endswith(".zip"):
                with zipfile.ZipFile(p) as z:
                    for n in z.namelist():
                        if "__MACOSX" not in n and any(n.endswith(x) for x in names):
                            yield n, z.read(n)
            elif "__MACOSX" not in p and any(p.replace("\\", "/").endswith(x) for x in names):
                yield p, open(p, "rb").read()


def get(packs, name):
    for _, data in find(packs, name):
        return Image.open(io.BytesIO(data)).convert("RGBA")
    sys.exit(f"not found in the packs: {name}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--packs", required=True)
    a = ap.parse_args()
    os.makedirs(OUT, exist_ok=True)
    eggs = get(a.packs, "Eggs by Onocentaur/Colorful.png")
    eggs.crop((0, 0, 208, 32 * 16)).save(os.path.join(OUT, "eggs.png"))
    get(a.packs, "Eggs by Onocentaur/Incubator Color.png").crop((0, 0, 234, 26)).save(os.path.join(OUT, "incubator.png"))
    get(a.packs, "birds.png").save(os.path.join(OUT, "birds.png"))
    for n in range(1, 7):
        for clip, src in [("idle", "Idle"), ("walk", "Walk"), ("run", "Run"), ("sit", "Sitting"), ("meow", "Meow")]:
            get(a.packs, f"Cat-{n}/Cat-{n}-{src}.png").save(os.path.join(OUT, f"cat-{n}-{clip}.png"))
    print("pet art written to", os.path.normpath(OUT))


main()
