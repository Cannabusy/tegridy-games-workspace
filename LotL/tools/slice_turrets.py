"""Austin's AI turret sheet (2026-12-16, art-src/turrets/austin-ai-turrets.png): 36 turret
types in a 6x6 grid of labelled panels, 8 views each. Cuts every view out (black ground made
see-through, labels trimmed) and writes the picked turrets as 8 facings each, from facing
right, clockwise (E SE S SW W NW N NE), bottom-centred in one cell, to art-src/turrets/<name>/.
The sheet's N/NE/... labels do not match what the views show, so PICKS names the view for each
facing by eye; "~n" is view n mirrored. tools/import_vfx.py OBJECTS turns them into dv- props.
Run: python3 tools/slice_turrets.py [--all DIR]  (--all: every view of all 36, for picking)."""
import sys
import sys, json
from PIL import Image, ImageDraw
from pathlib import Path
ROOT=Path(__file__).resolve().parent.parent
SRC=ROOT/'art-src/turrets/austin-ai-turrets.png'
NAMES="""mg heavy-cannon plasma laser rail missile
autocannon flak rocket gauss sniper artillery
gatling beam emp tesla minigun flame
mortar bomber repair shield scanner sentry
anti-air anti-vehicle spotlight jammer hack drone
burst cryo toxin acid nuke experimental""".split()
im=Image.open(SRC).convert('RGB'); W,H=im.size; px=im.load()
def panels():
    # panel bounds from the green frame lines
    xs=[0,256,512,768,1024,1280,1536]; ys=[0,172,343,514,685,855,1024]
    for r in range(6):
        for c in range(6):
            yield NAMES[r*6+c],(xs[c]+6,ys[r]+30,xs[c+1]-6,ys[r+1]-6)
def comps(box):
    x0,y0,x1,y1=box; w,h=x1-x0,y1-y0
    m=[[0]*w for _ in range(h)]
    for y in range(h):
        for x in range(w):
            r,g,b=px[x0+x,y0+y]
            green_line = g>60 and r<g*0.7 and b<g*0.8 and abs(r-b)<40 and g-r>30 and (x<4 or x>w-5 or y>h-5)
            if max(r,g,b)>28 and not green_line: m[y][x]=1
    seen=[[0]*w for _ in range(h)]; out=[]
    for y in range(h):
        for x in range(w):
            if m[y][x] and not seen[y][x]:
                st=[(x,y)]; seen[y][x]=1; pts=[]
                while st:
                    a,b=st.pop(); pts.append((a,b))
                    for dx in (-2,-1,0,1,2):
                        for dy in (-2,-1,0,1,2):
                            u,v=a+dx,b+dy
                            if 0<=u<w and 0<=v<h and m[v][u] and not seen[v][u]:
                                seen[v][u]=1; st.append((u,v))
                xs=[p[0] for p in pts]; ys=[p[1] for p in pts]
                out.append((min(xs)+x0,min(ys)+y0,max(xs)+x0+1,max(ys)+y0+1,len(pts)))
    return out
res={}
for name,box in panels():
    cs=[c for c in comps(box) if c[3]-c[1]>=20 and c[4]>150 and c[2]-c[0]<90]
    # merge overlapping boxes
    cs.sort(key=lambda c:c[4],reverse=True)
    cs=cs[:8]
    rows=sorted(cs,key=lambda c:c[1])
    top=sorted(rows[:4],key=lambda c:c[0]); bot=sorted(rows[4:],key=lambda c:c[0])
    def trim(c):
        x0,y0,x1,y1=c[:4]
        white=False
        for y in range(y0,min(y1,y0+16)):
            row=[px[x,y] for x in range(x0,x1)]
            if any(min(p)>120 for p in row): white=True
            if all(max(p)<=28 for p in row):
                return (x0,y+1,x1,y1) if white else (x0,y0,x1,y1)
        return (x0,y0,x1,y1)
    res[name]=[trim(c) for c in top+bot]

# Facings E SE S SW W NW N NE, as views of the sheet (index in panel order, ~ = mirrored).
PICKS = {
    "mg": [7, 4, 4, "~4", 0, 1, 2, 6],
    "autocannon": [1, 0, 4, 3, 6, 5, 4, 2],
    "laser": [2, 0, 4, 3, 6, 5, 4, 7],
    "plasma": [0, 1, 4, 3, 6, 5, 4, 2],
    "beam": ["~0", "~3", 4, 3, 0, 5, 7, 2],
    "flame": [2, 3, 4, 5, 6, 7, 0, 1],
    "missile": [2, 3, 4, 5, 6, 7, 0, 1],
}

def cut(b):
    c = im.crop(b).convert("RGBA"); p = c.load()
    for y in range(c.height):
        for x in range(c.width):
            if max(p[x, y][:3]) <= 22:
                p[x, y] = (0, 0, 0, 0)
    return c.crop(c.getbbox())

if __name__ == "__main__":
    if "--all" in sys.argv:
        d = Path(sys.argv[sys.argv.index("--all") + 1]); d.mkdir(parents=True, exist_ok=True)
        for n, bs in res.items():
            for j, b in enumerate(bs):
                cut(b).save(d / f"{n}-{j}.png")
    for n, views in PICKS.items():
        fr = []
        for v in views:
            c = cut(res[n][int(str(v).lstrip("~"))])
            fr.append(c.transpose(Image.FLIP_LEFT_RIGHT) if str(v).startswith("~") else c)
        w, h = max(f.width for f in fr), max(f.height for f in fr)
        out = ROOT / "art-src" / "turrets" / n; out.mkdir(parents=True, exist_ok=True)
        for i, f in enumerate(fr):
            cell = Image.new("RGBA", (w, h)); cell.paste(f, ((w - f.width) // 2, h - f.height))
            cell.save(out / f"f{i}.png")
        print(f"  turret {n}: {w}x{h}, 8 facings")
