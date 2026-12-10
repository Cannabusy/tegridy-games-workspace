"""Copy the pet art packs into content/sprites/pets as plain 8-bit RGBA PNGs.

    python tools/import_pets.py --packs "D:/art"

`--packs` is a folder holding the unzipped (or zipped) packs:
  Eggs by Onocentaur      -> eggs.png (Colorful: 32 designs x 13 frames, 16 px), incubator.png
  Pet Cats Pack           -> cat-N-idle/walk/run/sit/meow.png (50 px frames, facing right)
  2D Animals mega Pack 1  -> beast-<name>-idle/walk/run/attack.png (same layout as the dinosaurs;
                             read straight from the zip, which is too big to unpack)
  AllBunniesFree          -> side-<name>-idle/run.png (32 px frames, facing right)
  otter_sprite_pack       -> side-otter-idle/run/sleep.png (halved to 100 px frames)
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
    beasts(a.packs)
    sides(a.packs)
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
            # 64 px frames, 96 for the ELITE ones, 128 for the Brachiosaurus.
            eight_way(Image.open(path), os.path.join(OUT, f"dino-{slug}-{clip}.png"))
    if tmp:
        shutil.rmtree(tmp, ignore_errors=True)


# The animals of the mega pack, by the name the game reads (`lw_shared::pet::BEASTS`), and their folder.
BEASTS = [
    ("pig", "Pig"), ("sheep", "Sheep"), ("penguin", "Pinguin"), ("turtle", "Turtle"), ("monkey", "Monkey"),
    ("husky", "Husky"), ("golden-retriever", "Golden Retriever"), ("shepherd-dog", "Shepherd Dog"), ("boar", "Boar"), ("deer", "Deer"),
    ("alpaca", "Alpacha"), ("ram", "Ram"), ("ostrich", "Ostrich"), ("grey-wolf", "Grey Wolf"), ("brown-bear", "Brown Bear"),
    ("chimp", "Chimp"), ("stag", "Stag"), ("lioness", "Lioness"), ("jaguar", "Jaguar"), ("zebra", "Zebra"), ("tiger", "Tiger"),
    ("lion", "Lion"), ("polar-bear", "Polar Bear"), ("grizzly", "Grizzly"), ("rhino", "Rhino"), ("arabian-horse", "Arabian horse"),
    ("white-tiger", "White Tiger"), ("dire-wolf", "ELITE Wolf"), ("mammoth", "Mammoth"), ("elephant", "Elephant"),
]


def eight_way(sheet, path):
    """Every other frame of a 15-frame, 8-facing sheet: 8 frames a row."""
    sheet = sheet.convert("RGBA")
    c = sheet.width // 15
    out = Image.new("RGBA", (8 * c, 8 * c))
    for row in range(8):
        for k in range(8):
            out.paste(sheet.crop((2 * k * c, row * c, 2 * k * c + c, row * c + c)), (k * c, row * c))
    out.save(path)


def beasts(packs):
    # One pass over the packs builds an index, so the big zip is listed once.
    mark = "2D Animals mega Pack 1/Spritesheets/Shadowless/"
    index = {}
    for root, _, files in os.walk(packs, followlinks=True):
        for f in files:
            p = os.path.join(root, f)
            if f.lower().endswith(".zip"):
                z = zipfile.ZipFile(p)
                for n in z.namelist():
                    if mark in n:
                        index[n.split(mark, 1)[1]] = (z, n)
            elif mark in p.replace("\\", "/"):
                index[p.replace("\\", "/").split(mark, 1)[1]] = (None, p)
    if not index:
        sys.exit("the 2D Animals mega Pack 1 is not in the packs folder")

    def sheet(folder, clip):
        z, n = index[f"{folder}/{clip}_Shadowless.png"]
        return Image.open(io.BytesIO(z.read(n) if z else open(n, "rb").read()))

    for slug, folder in BEASTS:
        for clip, srcs in [("idle", ["Idle"]), ("walk", ["Walk", "Run"]), ("run", ["Run"]), ("attack", ["Attack1"])]:
            src = next(x for x in srcs if f"{folder}/{x}_Shadowless.png" in index)
            eight_way(sheet(folder, src), os.path.join(OUT, f"beast-{slug}-{clip}.png"))


# Side-on animals: bunnies (32 px frames) and the otter (single 200 px frames, drawn at 2x).
BUNNIES = [("brown-bunny", "BunnyBrown"), ("grey-bunny", "GreyBunny"), ("white-bunny", "WhiteBunny"), ("black-bunny", "BunnyBlack"),
           ("patchy-bunny", "BrownWhite"), ("fae-bunny", "FantasyBunny"), ("demon-bunny", "DemonicBunny")]


def sides(packs):
    for slug, folder in BUNNIES:
        get(packs, f"AllBunniesFree/{folder}/Idle.png").save(os.path.join(OUT, f"side-{slug}-idle.png"))
        get(packs, f"AllBunniesFree/{folder}/Running.png").save(os.path.join(OUT, f"side-{slug}-run.png"))
    for clip, src, n in [("idle", "otter_idle_alt", 12), ("run", "otter_run", 3), ("sleep", "otter_sleep", 6)]:
        out = Image.new("RGBA", (100 * n, 100))
        for k in range(n):
            frame = get(packs, f"{src}_{k + 1}.png").resize((100, 100), Image.NEAREST)
            out.paste(frame, (100 * k, 0))
        out.save(os.path.join(OUT, f"side-otter-{clip}.png"))


main()
