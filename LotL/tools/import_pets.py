"""Copy the pet art packs into content/sprites/pets as plain 8-bit RGBA PNGs.

    python tools/import_pets.py --packs "D:/art"

`--packs` is a folder holding the unzipped (or zipped) packs:
  Eggs by Onocentaur      -> eggs.png (Colorful: 32 designs x 13 frames, 16 px), incubator.png
  Pet Cats Pack           -> cat-N-idle/walk/run/sit/meow.png (50 px frames, facing right)
  2D Dinosaurs Pack 1     -> dino-<name>-idle/walk/run/attack.png (64-128 px frames, 8 facings
                             as rows E, SE, S, SW, W, NW, N, NE; every other frame: 8 a row)
Needs Pillow. The dinosaur pack is a .rar: unpack it into --packs first, or have bsdtar,
unrar or 7z on the path.
"""
import argparse, io, os, shutil, subprocess, sys, tempfile, zipfile
from PIL import Image

OUT = os.path.join(os.path.dirname(__file__), "..", "content", "sprites", "pets")


def find(packs, *names):
    """Yield (path, opener) for every file in the folders or zips under `packs` whose path ends with one of `names`."""
    for root, _, files in os.walk(packs, followlinks=True):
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
    for old in os.listdir(OUT):
        if old == "birds.png":
            os.remove(os.path.join(OUT, old))
    dinos(a.packs)
    for n in range(1, 7):
        for clip, src in [("idle", "Idle"), ("walk", "Walk"), ("run", "Run"), ("sit", "Sitting"), ("meow", "Meow")]:
            get(a.packs, f"Cat-{n}/Cat-{n}-{src}.png").save(os.path.join(OUT, f"cat-{n}-{clip}.png"))
    print("pet art written to", os.path.normpath(OUT))


# The dinosaurs, by the file name the game reads (`lw_shared::pet::DINOS`), and their folder.
DINOS = [
    ("gallimimus", "Gallimimus", ""), ("green-raptor", "Green Raptor", "Raptor "), ("velociraptor", "Velociraptor", "Raptor "),
    ("crocodile", "Crocodile", ""), ("parasaurolophus", "Parasaurolophus", ""), ("blue-raptor", "Blue Raptor", "Raptor "),
    ("dilophosaurus", "Dilophosaurus", ""), ("stegosaurus", "Stegosaurus", ""), ("red-raptor", "Red Raptor", "Raptor "),
    ("triceratops", "Triceratops", ""), ("brachiosaurus", "ELITE Brachiosaurus", ""), ("t-rex", "T-Rex", ""),
    ("armored-t-rex", "ELITE Armored T-Rex", ""), ("armored-triceratops", "ELITE Armored Triceratops", ""),
]


def dinos(packs):
    root = None
    for dirpath, dirs, _ in os.walk(packs, followlinks=True):
        if os.path.basename(dirpath) == "Shadowless" and "Spritesheets" in dirpath:
            root = dirpath
            break
    tmp = None
    if root is None:
        rar = next((os.path.join(d, f) for d, _, fs in os.walk(packs, followlinks=True) for f in fs if f.startswith("2D Dinosaurs") and f.endswith(".rar")), None)
        if rar is None:
            sys.exit("the 2D Dinosaurs Pack is not in the packs folder")
        tmp = tempfile.mkdtemp()
        for tool in (["bsdtar", "-xf", rar, "-C", tmp], ["7z", "x", rar, "-o" + tmp], ["unrar", "x", rar, tmp]):
            if shutil.which(tool[0]):
                subprocess.run(tool, check=True, stdout=subprocess.DEVNULL)
                break
        else:
            sys.exit("unpack the 2D Dinosaurs Pack .rar into the packs folder first (no bsdtar, 7z or unrar found)")
        return_root = [d for d, _, _ in os.walk(tmp) if os.path.basename(d) == "Shadowless"]
        root = return_root[0]
    for slug, folder, prefix in DINOS:
        for clip, src in [("idle", "Idle"), ("walk", "Walk"), ("run", "run" if prefix else "Run"), ("attack", "Attack1")]:
            name = f"{prefix}{src}_Shadowless.png"
            path = os.path.join(root, folder, name)
            if not os.path.exists(path):
                # Brachiosaurus has no run: it walks faster.
                path = os.path.join(root, folder, f"{prefix}Walk_Shadowless.png")
            sheet = Image.open(path).convert("RGBA")
            c = sheet.width // 15  # 64 px, 96 for the ELITE ones, 128 for the Brachiosaurus
            out = Image.new("RGBA", (8 * c, 8 * c))
            for row in range(8):
                for k in range(8):
                    out.paste(sheet.crop((2 * k * c, row * c, 2 * k * c + c, row * c + c)), (k * c, row * c))
            out.save(os.path.join(OUT, f"dino-{slug}-{clip}.png"))
    if tmp:
        shutil.rmtree(tmp, ignore_errors=True)


main()
