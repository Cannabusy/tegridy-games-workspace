//! The map: a lobby, and a realm generated from a seed.
//!
//! The server picks a new seed every time it starts and sends the seed, not the map: the
//! client generates the same realm with this same code. Generation uses only integers, so
//! the two always agree, and so does movement over it.
//!
//! The realm is an island. In the middle is the landing glade where the portal drops you;
//! difficulty rises toward the coast; biomes, ponds and the coastline come from noise.
//! The lobby is a marble platform out at sea, reachable only by portal and by recalling.

use crate::dungeon::{abyss_h, ABYSS_W, DEN_AT, DEN_SIDE, ISOLATION, MINIONS, POCKET, POCKET_PITCH};
use crate::fx::*;
use crate::rng::mix;

pub const OCEAN: u8 = 0;
pub const SHALLOW: u8 = 1;
pub const SAND: u8 = 2;
pub const GRASS: u8 = 3;
pub const FOREST: u8 = 4;
pub const SWAMP: u8 = 5;
pub const SNOW: u8 = 6;
pub const ROCK: u8 = 7;
pub const MARBLE: u8 = 8;
pub const GLADE: u8 = 9;
/// Dungeon rock: cannot be walked through, and stops bullets.
pub const WALL: u8 = 10;
pub const FLOOR: u8 = 11;
/// Asphalt: the roads that join the middle to the points of interest.
pub const ROAD: u8 = 12;
/// Red earth: once the Wilderness Ditch. No longer laid since there is no Wilderness (Austin,
/// 2026-12-14: no PvP); the id stays (tile ids are never renumbered).
pub const DITCH: u8 = 13;
pub const CONCRETE: u8 = 14;
/// Bare earth: the scorched ground of the outer rings, and the yards of ruins.
pub const DIRT: u8 = 15;
/// Grey ash: the ground of hellscapes.
pub const ASH: u8 = 16;
/// Molten rock: cannot be walked on (bullets fly over it).
pub const LAVA: u8 = 17;
/// Blighted purple earth: cursed land.
pub const CURSED: u8 = 18;
/// Broken floor and debris: the insides of ruined buildings, dead cities.
pub const RUBBLE: u8 = 19;
pub const TILE_KINDS: usize = 20;
pub const TILE_NAMES: [&str; TILE_KINDS] = ["Ocean", "Shallows", "Sand", "Grassland", "Forest", "Swamp", "Snowfield", "Stone", "Pocket Dim", "Safe zone", "Wall", "Dungeon floor", "Road", "Wilderness Ditch", "Concrete", "Dirt", "Ash", "Lava", "Cursed earth", "Rubble"];

/// Pocket Dim's radius (it stands in the middle of its own square: `lobby_origin`).
pub const LOBBY_RADIUS: Fx = tiles(14);
/// The portal stands this far north of the lobby's centre.
const PORTAL_NORTH: Fx = tiles(9);
pub const PORTAL_RADIUS: Fx = ONE * 3 / 2;
/// Nothing spawns this close to the middle of the realm.
pub const GLADE_RADIUS: Fx = tiles(22);
/// Camps reach this far from the middle; the coast is beyond it.
pub const fn camp_reach(side_tiles: i32) -> Fx {
    tiles(side_tiles / 2 - 24)
}

/// Danger comes in twenty rings around the middle, from just outside the landing glade out to
/// where camps stop. Ring `t` (1..=20) starts at `ring_start(island, t)`. Was ten; Austin
/// (2026-12-14): the open world goes to danger 20. Each ring is as wide as the ten were: the
/// island doubled (`config::TILES_PER_ROOT_SEAT`).
pub const RINGS: i32 = 20;
/// From this ring out the land is scorched and the Overgrown dungeons stand (the minimap's red
/// line at 9, purple at 15). Until 2026-12-14 the Wilderness started here: there is none now
/// (no PvP, and teleports work the same everywhere).
pub const OUTER_RING: i32 = 9;
pub const RING_INNER: Fx = GLADE_RADIUS + tiles(6);
/// Where the minimap draws a line round the realm, and its colour: the ring each line starts
/// (Austin, 2026-12-13: green, yellow and orange for harder ground, red at the outer rings
/// (where the Wilderness was), purple at 15 once danger goes past 10).
pub const DANGER_EDGES: [(u8, u32); 5] = [(3, 0x5FD46A), (5, 0xFFE04A), (7, 0xFF9A3A), (OUTER_RING as u8, 0xFF3B30), (15, 0xB45CFF)];

/// The colour of the danger band a ring is in (the last edge at or inside it), if any.
pub fn danger_band(ring: u8) -> Option<(u8, u32)> {
    DANGER_EDGES.iter().rev().find(|e| ring >= e.0).copied()
}
pub const fn ring_band(island: i32) -> Fx {
    let b = (camp_reach(island) - RING_INNER) / RINGS;
    if b > tiles(4) { b } else { tiles(4) }
}
pub const fn ring_start(island: i32, ring: i32) -> Fx {
    RING_INNER + ring_band(island) * (ring - 1)
}
/// Where `OUTER_RING` starts: beyond it the land is scorched.
pub const fn scorch_radius(island: i32) -> Fx {
    ring_start(island, OUTER_RING)
}

/// A boss lair out in the realm: a walled arena with a few doorways and pillars for cover.
/// Its boss only notices players who come inside (see `Lair::inside`), so it cannot be pulled
/// out through the walls.
/// 29 tiles across (was 15): room to dodge and move before the boss gives up on you (Austin,
/// 2026-12-11).
pub const LAIR_SIDE: i32 = 29;
/// How far from a lair's centre (on either axis) still counts as inside it.
pub const LAIR_HALF: Fx = tiles(LAIR_SIDE / 2) - ONE / 2;

#[derive(Clone, Copy, Debug)]
pub struct Lair {
    /// Its top-left tile.
    pub corner: (i32, i32),
    pub ring: u8,
    pub realm: u8,
}

impl Lair {
    pub fn center(&self) -> V2 {
        V2::new(tiles(self.corner.0 + LAIR_SIDE / 2) + ONE / 2, tiles(self.corner.1 + LAIR_SIDE / 2) + ONE / 2)
    }
}

/// A waystone out in a realm (Austin, 2026-12-14): a glowing crystal on a little road plaza,
/// shown on the minimap. Once a character has walked up to it (`WAYSTONE_REACH`) it can teleport
/// there from anywhere in the same realm, until the realm closes. Placed by the generator, a
/// few in every ring from the second out, so client and server know them without telling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Waystone {
    /// Its tile (the crystal stands in the middle of it).
    pub at: (i32, i32),
    pub ring: u8,
    pub realm: u8,
    /// Index into `WAYSTONE_NAMES`; no two in one realm share a name.
    pub name: u8,
}

impl Waystone {
    pub fn center(&self) -> V2 {
        V2::new(tiles(self.at.0) + ONE / 2, tiles(self.at.1) + ONE / 2)
    }
    /// Where a teleport to it lands: just south of the crystal, on the plaza.
    pub fn landing(&self) -> V2 {
        V2::new(tiles(self.at.0) + ONE / 2, tiles(self.at.1 + 2) + ONE / 2)
    }
    pub fn name(&self) -> &'static str {
        WAYSTONE_NAMES[self.name as usize % WAYSTONE_NAMES.len()]
    }
}

/// How near a character must come to a waystone for it to work for them in this realm.
pub const WAYSTONE_REACH: Fx = tiles(4);
/// At most this many in one realm (each character keeps one bit a waystone).
pub const MAX_WAYSTONES: usize = 64;
/// The plaza round a waystone: road, `PLAZA` tiles each way from the crystal.
const PLAZA: i32 = 2;

/// Waystone names. Lore notes (not shown in the game): the Architect drew these worlds and
/// stopped them mid-stroke, so the stones carry a draughtsman's words (seams, hinges, margins,
/// drafts) next to plain travellers' names.
pub const WAYSTONE_NAMES: [&str; 72] = [
    "Hollow Stair", "Cinder Mile", "Glasswater Cross", "The Quiet Nail", "Architect's Seam", "Thawing Gate",
    "Lantern Rest", "Saltwind Post", "Ninth Hinge", "Stopped Clock", "Ember Ford", "Pale Lantern",
    "Hushmoor", "Ashen Sill", "Drowned Bell", "Mirror Ford", "Lastlight", "Stillwater Post",
    "Rook's Rest", "Wanderer's Knot", "Cracked Lens", "Seventh Seam", "Splintered Arch", "Old Tether",
    "Riftwatch", "Sunken Hinge", "The Long Pause", "Brightmarrow", "Thornstep", "Moth Lantern",
    "Coldforge Cross", "Gloam Rest", "Starfall Post", "Unfinished Arch", "The Patient Stone", "Whisper Ford",
    "Duskward", "Hearthless Post", "Copper Seam", "Quietus Cross", "Fenlight", "Bonewind",
    "Echo Rest", "Shard Hollow", "Keystone Rise", "Grey Vigil", "Last Ember", "Halfway Hinge",
    "Iron Hush", "Frozen Hourglass", "Driftmark", "Vesper Post", "Woven Gate", "Shiver Ford",
    "Broken Compass", "Tidelock", "Mournstep", "Cairn of Names", "Blind Lantern", "Pilgrim's Thread",
    "Seamstone", "Watcher's Nail", "Undertow Rest", "Highmarrow", "Glimmerdeep", "Kindling Cross",
    "The First Draft", "Erased Mile", "Margin's Edge", "Redline Post", "Ink Hollow", "Plumbline Rest",
];

/// Is `p` inside the square room of half-width `half` around `c`? Boss rooms are squares.
#[inline]
pub fn in_room(c: V2, half: Fx, p: V2) -> bool {
    (p.x - c.x).abs() <= half && (p.y - c.y).abs() <= half
}

/// A prefab point of interest, made in the editor: a little grid of tiles stamped onto the
/// realm by the generator, which joins each one to the middle by road.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PoiDef {
    pub id: String,
    pub name: String,
    pub w: u8,
    pub h: u8,
    /// `w * h` tiles, row by row: a tile kind, or `POI_KEEP` to leave the ground as it is.
    pub cells: Vec<u8>,
    /// Monster camps inside it, in tiles from its corner.
    pub camps: Vec<(u8, u8)>,
    /// The danger rings (1..=20) it may stand in, and how many the generator tries to place.
    pub rings: (u8, u8),
    pub count: u8,
    /// The enemies that live in its camps (content enemy indices). Empty: whatever lives in
    /// the ring it stands in.
    pub kinds: Vec<u16>,
    /// Props placed by hand (EDIT-010): drawn on the tile; a solid one stands like rock (the
    /// tile is laid as `WALL`, drawn as its ground with the prop over it).
    pub props: Vec<PlaceProp>,
    /// Areas (x, y, w, h) where the realm's own scattered scenery is not drawn.
    pub bare: Vec<(u8, u8, u8, u8)>,
}

/// A prop placed in a realm place, in tiles from its corner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceProp {
    pub x: u8,
    pub y: u8,
    pub sprite: String,
    pub block: bool,
}

/// Most props and bare areas a place may hold.
pub const PLACE_MAX_PROPS: usize = 255;
pub const PLACE_MAX_BARE: usize = 64;

/// What realm places add to the drawing of a realm (EDIT-010), in map tiles: hand-placed
/// props sorted by (y, x), areas left bare of scattered scenery, and the ground under each
/// solid prop (the map holds `WALL` there).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlaceDecor {
    pub props: Vec<(i32, i32, String)>,
    pub bare: Vec<(i32, i32, i32, i32)>,
    pub solid: Vec<(i32, i32, u8)>,
}

impl PlaceDecor {
    pub fn prop(&self, x: i32, y: i32) -> Option<&str> {
        self.props.binary_search_by_key(&(y, x), |(px, py, _)| (*py, *px)).ok().map(|i| self.props[i].2.as_str())
    }

    pub fn is_bare(&self, x: i32, y: i32) -> bool {
        self.bare.iter().any(|&(x0, y0, x1, y1)| x >= x0 && x <= x1 && y >= y0 && y <= y1)
    }
}

pub const POI_KEEP: u8 = 255;

/// A prop's sprite name as edits carry it: 1 to 48 letters, digits, `_` and `-` (the same rule
/// as dungeon layouts).
pub fn sprite_ok(name: &str) -> bool {
    (1..=48).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
pub const POI_MAX_SIDE: u8 = 40;
/// How a prefab's rows are written: one character a tile. `M` is a camp on dirt.
pub const POI_LEGEND: [(char, u8); 18] = [
    ('.', POI_KEEP),
    ('#', WALL),
    ('=', ROAD),
    ('c', CONCRETE),
    ('d', DIRT),
    ('g', GRASS),
    ('f', FOREST),
    ('s', SAND),
    ('w', SHALLOW),
    ('r', ROCK),
    ('M', DIRT),
    // Added for live place editing (EDIT-009): every ground the dungeon palette has.
    ('o', FLOOR),
    ('p', SWAMP),
    ('n', SNOW),
    ('a', ASH),
    ('l', LAVA),
    ('x', CURSED),
    ('u', RUBBLE),
];

impl PoiDef {
    pub fn new(id: &str) -> PoiDef {
        PoiDef { id: id.into(), name: id.into(), w: 9, h: 7, cells: vec![POI_KEEP; 63], camps: Vec::new(), rings: (1, 5), count: 2, kinds: Vec::new(), props: Vec::new(), bare: Vec::new() }
    }

    /// The solid prop on cell (x, y), if any.
    pub fn solid_at(&self, x: i32, y: i32) -> bool {
        self.props.iter().any(|p| p.block && (p.x as i32, p.y as i32) == (x, y))
    }

    /// The ground cell (x, y) shows: its kind, or the realm's ground `under` it.
    pub fn ground(&self, x: i32, y: i32, under: u8) -> u8 {
        match self.cell(x, y) {
            POI_KEEP => under,
            t => t,
        }
    }

    /// The tile laid at cell (x, y) over `under`: rock under a solid prop, else its ground.
    pub fn laid(&self, x: i32, y: i32, under: u8) -> u8 {
        if self.solid_at(x, y) { WALL } else { self.ground(x, y, under) }
    }

    /// Its props and bare areas as lines (`prop <sprite> x y [block]`, `bare x y w h`), the
    /// form they take in files and on the wire.
    pub fn extra_lines(&self) -> Vec<String> {
        let props = self.props.iter().map(|p| format!("prop {} {} {}{}", p.sprite, p.x, p.y, if p.block { " block" } else { "" }));
        props.chain(self.bare.iter().map(|&(x, y, w, h)| format!("bare {x} {y} {w} {h}"))).collect()
    }

    /// Read one of `extra_lines` back into the place. Off the place or malformed: refused.
    pub fn read_extra(&mut self, line: &str) -> Result<(), String> {
        let w: Vec<&str> = line.split_whitespace().collect();
        let num = |i: usize, max: u8| w.get(i).and_then(|v| v.parse::<u8>().ok()).filter(|&v| v < max).ok_or_else(|| format!("\"{line}\": a number on the place is missing"));
        match w.first().copied() {
            Some("prop") if (4..=5).contains(&w.len()) && (w.len() == 4 || w[4] == "block") && sprite_ok(w[1]) && self.props.len() < PLACE_MAX_PROPS => {
                self.props.push(PlaceProp { sprite: w[1].to_string(), x: num(2, self.w)?, y: num(3, self.h)?, block: w.len() == 5 });
                Ok(())
            }
            Some("bare") if w.len() == 5 && self.bare.len() < PLACE_MAX_BARE => {
                let (x, y) = (num(1, self.w)?, num(2, self.h)?);
                let (bw, bh) = (num(3, self.w + 1)?.max(1), num(4, self.h + 1)?.max(1));
                self.bare.push((x, y, bw.min(self.w - x), bh.min(self.h - y)));
                Ok(())
            }
            _ => Err(format!("\"{line}\" is not a prop or bare line")),
        }
    }

    pub fn cell(&self, x: i32, y: i32) -> u8 {
        self.cells[(y * self.w as i32 + x) as usize]
    }

    /// The prefab as rows of legend characters, camps marked `M`.
    pub fn rows(&self) -> Vec<String> {
        (0..self.h as i32)
            .map(|y| {
                (0..self.w as i32)
                    .map(|x| {
                        if self.camps.contains(&(x as u8, y as u8)) {
                            return 'M';
                        }
                        let t = self.cell(x, y);
                        POI_LEGEND.iter().find(|l| l.1 == t && l.0 != 'M').map_or('.', |l| l.0)
                    })
                    .collect()
            })
            .collect()
    }

    /// Read rows of legend characters. Unknown characters are refused.
    pub fn set_rows(&mut self, rows: &[&str]) -> Result<(), String> {
        let h = rows.len();
        let w = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0);
        if w == 0 || h == 0 || w > POI_MAX_SIDE as usize || h > POI_MAX_SIDE as usize {
            return Err(format!("a point of interest is 1 to {POI_MAX_SIDE} tiles on a side"));
        }
        let (mut cells, mut camps) = (vec![POI_KEEP; w * h], Vec::new());
        for (y, row) in rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                let t = POI_LEGEND.iter().find(|l| l.0 == ch).ok_or_else(|| format!("row {}: '{ch}' is not a tile (use {})", y + 1, POI_LEGEND.iter().map(|l| l.0).collect::<String>()))?.1;
                cells[y * w + x] = t;
                if ch == 'M' {
                    camps.push((x as u8, y as u8));
                }
            }
        }
        (self.w, self.h, self.cells, self.camps) = (w as u8, h as u8, cells, camps);
        Ok(())
    }
}

/// Where the generator put a point of interest.
#[derive(Clone, Copy, Debug)]
pub struct PoiSite {
    pub def: u8,
    /// Its top-left tile.
    pub corner: (i32, i32),
    pub ring: u8,
    pub realm: u8,
}

impl PoiSite {
    pub fn center(&self, defs: &[PoiDef]) -> V2 {
        let d = &defs[self.def as usize];
        V2::new(tiles(self.corner.0) + tiles(d.w as i32) / 2, tiles(self.corner.1) + tiles(d.h as i32) / 2)
    }
}

/// One dungeon instance's place on the map: where you arrive, where things live.
#[derive(Clone)]
pub struct Pocket {
    pub entrance: V2,
    pub boss: V2,
    pub homes: Vec<V2>,
    /// Its rectangle on the map, in tiles: (x, y) of the corner, and its width and height.
    pub corner: (i32, i32),
    pub size: (i32, i32),
    /// The minion places of each stage, as ranges into `homes`. A plain dungeon has one
    /// stage. In the Abyss every stage but the last ends in a stage boss, whose place is
    /// `homes[end]`; the last stage's boss is `boss`.
    pub stages: Vec<(usize, usize)>,
    /// The way through, entrance to boss, as points joined by straight corridors: how a
    /// resident (or the headless client) walks it.
    pub path: Vec<V2>,
    /// Homes of elite guards (the Abyss's): each gets one of its stage's `elites`.
    pub elites: Vec<usize>,
    /// Gates (map tiles x0, y0, x1, y1, inclusive): gate `g` is wall until stage `g`'s boss
    /// falls (`Terrain::set_gate`).
    pub gates: Vec<(i32, i32, i32, i32)>,
    /// How it was laid out (`dens::DEN`, ...): which scenery the client scatters in it.
    pub style: u8,
    /// From its dungeon's layout overlay (`layout.rs`), in map tiles: props placed by hand
    /// (x, y, name in the decor index), sorted by (y, x), and rectangles (x0, y0, x1, y1,
    /// inclusive) where no scenery is scattered. Looks only.
    pub props: Vec<(i32, i32, String)>,
    pub bare: Vec<(i32, i32, i32, i32)>,
    /// Tiles under blocking props (x, y, the ground drawn there; map tiles), sorted by (y, x):
    /// `WALL` in the map, so nothing walks or shoots through, drawn as that ground under the
    /// prop by the client.
    pub solid: Vec<(i32, i32, u8)>,
}

impl Pocket {
    fn empty() -> Pocket {
        Pocket { entrance: V2::new(0, 0), boss: V2::new(0, 0), homes: Vec::new(), corner: (0, 0), size: (POCKET, POCKET), stages: Vec::new(), path: Vec::new(), elites: Vec::new(), gates: Vec::new(), style: 0, props: Vec::new(), bare: Vec::new(), solid: Vec::new() }
    }

    pub fn contains_tile(&self, x: i32, y: i32) -> bool {
        x >= self.corner.0 && y >= self.corner.1 && x < self.corner.0 + self.size.0 && y < self.corner.1 + self.size.1
    }

    /// Where to walk next from `p` on the way to the boss: the far end of the stretch of the
    /// path nearest to `p` (a later stretch wins a tie, so a corner hands on to the next).
    pub fn onward(&self, p: V2) -> Option<V2> {
        let seg = |a: V2, b: V2| -> i64 {
            let (dx, dy) = ((b.x - a.x) as i64, (b.y - a.y) as i64);
            let len = dx * dx + dy * dy;
            let t = if len == 0 { 0 } else { (((p.x - a.x) as i64 * dx + (p.y - a.y) as i64 * dy) * 1024 / len).clamp(0, 1024) };
            let (qx, qy) = (a.x as i64 + dx * t / 1024, a.y as i64 + dy * t / 1024);
            (qx - p.x as i64).pow(2) + (qy - p.y as i64).pow(2)
        };
        let mut best = (i64::MAX, None);
        for w in self.path.windows(2) {
            let d = seg(w[0], w[1]);
            if d <= best.0.saturating_add(sq(ONE / 2) as i64) {
                best = (d.min(best.0), Some(w[1]));
            }
        }
        best.1
    }
}

/// One place's own tiles: a rectangle of the map, row by row from its top-left tile.
#[derive(Clone, Debug)]
pub struct Grid {
    pub x0: i32,
    pub y0: i32,
    pub w: i32,
    pub h: i32,
    pub tiles: Vec<u8>,
}

impl Grid {
    pub fn new(x0: i32, y0: i32, w: i32, h: i32, fill: u8) -> Grid {
        Grid { x0, y0, w, h, tiles: vec![fill; (w.max(0) * h.max(0)) as usize] }
    }

    /// The tile at map tile (x, y), if the grid covers it.
    #[inline]
    pub fn get(&self, x: i32, y: i32) -> Option<u8> {
        let (dx, dy) = (x - self.x0, y - self.y0);
        ((dx as u32) < self.w as u32 && (dy as u32) < self.h as u32).then(|| self.tiles[(dy * self.w + dx) as usize])
    }

    #[inline]
    pub fn get_mut(&mut self, x: i32, y: i32) -> Option<&mut u8> {
        let (dx, dy) = (x - self.x0, y - self.y0);
        ((dx as u32) < self.w as u32 && (dy as u32) < self.h as u32).then(|| &mut self.tiles[(dy * self.w + dx) as usize])
    }
}

#[derive(Clone)]
pub struct Terrain {
    pub seed: u64,
    /// The whole map's side in tiles: the island's square plus the strip of dungeon pockets.
    pub side: i32,
    /// The island's square.
    pub island: i32,
    /// Each place's own tiles (ARCHITECTURE-SPEC.md 4b, stage C1): every realm's island, Pocket
    /// Dim's platform and every dungeon slot is a grid of its own, and nothing is stored for the
    /// sea between them. Read through `tile`, written through `set_tile`.
    pub realm_grids: Vec<Grid>,
    pub lobby_grid: Grid,
    pub pocket_grids: Vec<Grid>,
    pub pockets: Vec<Pocket>,
    pub pois: Vec<PoiSite>,
    /// The ground under each of `pois` before its prefab was laid (`Island::under`).
    pub poi_under: Vec<Vec<u8>>,
    /// Boss lairs out in the realm.
    pub lairs: Vec<Lair>,
    /// Waystones, each realm's in the order its generator placed them (that order is the
    /// index a character's reached bits and `Command::Waystone` use).
    pub waystones: Vec<Waystone>,
    /// Which region (`zones::WILDS`, `zones::HELLSCAPE`, ...) each tile of the island is in.
    pub zones: Vec<u8>,
    /// Beyond this distance from the middle the land is scorched (`OUTER_RING`).
    pub scorch: Fx,
    /// How many rows of the pocket grid each Abyss takes up.
    pub abyss_rows: i32,
    /// How many slots stand side by side in the dungeon strip (`dungeon::slot_plan`).
    pub columns: i32,
    /// The seed each realm's island was generated from. A realm is an instance: a new island
    /// from a new seed every time it opens (`Terrain::install`), so these change as realms
    /// come and go.
    pub realm_seeds: [u64; REALMS],
}

/// One realm's island, generated off to the side (`Terrain::island`) and then put in its
/// square (`Terrain::install`). Coordinates are the island's own, from its top-left corner.
pub struct Island {
    pub seed: u64,
    pub tiles: Vec<u8>,
    pub zones: Vec<u8>,
    pub pois: Vec<PoiSite>,
    /// The ground under each site before its prefab was laid (`w * h`, row by row), so a
    /// prefab edited live can be laid again where it stands (EDIT-009).
    pub under: Vec<Vec<u8>>,
    pub lairs: Vec<Lair>,
    pub waystones: Vec<Waystone>,
}

/// Where somebody is, as far as what they can see goes. Every place is its own instance: a
/// realm, Pocket Dim, a dungeon or the hideout. Nothing of one is seen from another.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Space {
    Realm(usize),
    PocketDim,
    /// A dungeon instance slot (the Abysses and the hideout are slots too).
    Pocket(usize),
    /// The open sea between them: nobody stands here.
    Sea,
}

#[derive(Clone, Copy)]
enum GridAt {
    Realm(usize),
    Lobby,
    Slot(usize),
}

/// How many realms a world has: islands side by side, opened one after another as they fill
/// (Austin, 2026-12-12: 5, so a world of 1,000 fits in its realms at 200 each).
pub const REALMS: usize = 5;
/// The squares (realms and Pocket Dim) stand in this many columns, west of the dungeon strip.
pub const SQUARE_COLUMNS: i32 = 3;
/// Open sea between two realms' squares: more than anyone sees, so they never meet.
pub const REALM_GAP: i32 = 64;

/// The slot of the first Abyss: one great pocket across the first rows of the strip, where
/// the realm goes when it collapses. Realm `k`'s Abyss is slot `ABYSS + k`.
pub const ABYSS: usize = 0;

/// Realm `k`'s square: its top-left tile.
/// The squares are three across and two down: realms 0, 1, 3 in the top row, 2, Pocket Dim,
/// 4 in the bottom one.
pub const fn realm_origin(island: i32, k: usize) -> (i32, i32) {
    let p = island + REALM_GAP;
    match k {
        0 => (0, 0),
        1 => (p, 0),
        2 => (0, p),
        3 => (2 * p, 0),
        _ => (2 * p, p),
    }
}

/// Realm `k`'s seed when the world starts: the first is the world's own.
pub fn realm_seed(seed: u64, k: usize) -> u64 {
    if k == 0 { seed } else { mix(seed ^ 0x5EA1_0000 ^ k as u64) }
}

/// The seed of realm `k`'s `n`th island (n = 0 is the one the world starts with): every time
/// a realm opens again after closing, it is a new realm.
pub fn realm_seed_n(seed: u64, k: usize, n: u32) -> u64 {
    if n == 0 { realm_seed(seed, k) } else { mix(seed ^ 0x5EA1_0000 ^ k as u64 ^ (n as u64) << 20) }
}

/// Pocket Dim's own square, beside the realms (the corner the three leave free): its top-left
/// tile. It is an instance of its own, out of sight of every realm.
pub const fn lobby_origin(island: i32) -> (i32, i32) {
    (island + REALM_GAP, island + REALM_GAP)
}

/// Can this tile be stood on? The sea (the edge of the world) and walls block: dungeon rock,
/// and out in the realm the raised walls of prefabs, lairs and ruins. Shallows only slow (see
/// `move_step`). Monsters find their way around walls with `kernel::nav`.
#[inline]
pub fn blocked(tile: u8) -> bool {
    tile == OCEAN || tile == WALL || tile == LAVA
}

fn hash(seed: u64, x: i32, y: i32) -> u32 {
    (mix(seed ^ (x as u32 as u64) << 32 ^ y as u32 as u64) >> 40) as u32 & 255
}

/// Smooth value noise, 0..=255, with features about `cell` tiles across.
pub(crate) fn noise(seed: u64, x: i32, y: i32, cell: i32) -> i32 {
    let (gx, gy) = (x.div_euclid(cell), y.div_euclid(cell));
    let ease = |f: i32| f * f * (3 * 256 - 2 * f) / 65536;
    let (fx, fy) = (ease(x.rem_euclid(cell) * 256 / cell), ease(y.rem_euclid(cell) * 256 / cell));
    let v = |dx: i32, dy: i32| hash(seed, gx + dx, gy + dy) as i32;
    let top = v(0, 0) * (256 - fx) + v(1, 0) * fx;
    let bottom = v(0, 1) * (256 - fx) + v(1, 1) * fx;
    (top * (256 - fy) + bottom * fy) >> 16
}

/// How far the coast is from the middle in each direction: noise around the circle.
fn coast(seed: u64, angle: Angle, near: i32, far: i32) -> i32 {
    const LOBES: u32 = 40;
    let at = angle as u32 * LOBES;
    let (i, f) = ((at >> 16) as i32, ((at & 0xFFFF) >> 8) as i32);
    let v = |k: i32| hash(seed ^ 0xC0A57, k.rem_euclid(LOBES as i32), 0) as i32;
    near + (far - near) * (v(i) * (256 - f) + v(i + 1) * f) / 65536
}

impl Terrain {
    /// Generate the map: `REALMS` islands, each `island` tiles square with open sea between
    /// them, Pocket Dim in the fourth square, and the strip of dungeon pockets east of them all.
    pub fn generate(seed: u64, island: i32, pois: &[PoiDef]) -> Terrain {
        Self::generate_with(seed, std::array::from_fn(|k| realm_seed(seed, k)), island, pois)
    }

    /// As `generate`, with each realm's island from its own seed (a server that has been up a
    /// while has opened new realms since it started).
    pub fn generate_with(seed: u64, seeds: [u64; REALMS], island: i32, pois: &[PoiDef]) -> Terrain {
        let zones = vec![crate::zones::WILDS; REALMS * (island * island) as usize];
        let mut t = Self::finish(seed, island, zones, Vec::new(), Vec::new());
        // The islands are independent of each other: build them side by side.
        let islands: Vec<Island> = std::thread::scope(|sc| {
            let jobs: Vec<_> = seeds.iter().map(|&s| sc.spawn(move || Self::island(s, island, pois))).collect();
            jobs.into_iter().map(|j| j.join().expect("island")).collect()
        });
        for (k, isl) in islands.into_iter().enumerate() {
            t.install(k, isl);
        }
        t
    }

    /// Put a newly generated island in realm `k`'s square, in place of whatever was there.
    pub fn install(&mut self, k: usize, isl: Island) {
        let (ox, oy) = realm_origin(self.island, k);
        let n = self.island as usize;
        debug_assert_eq!(isl.tiles.len(), n * n);
        self.realm_grids[k] = Grid { x0: ox, y0: oy, w: self.island, h: self.island, tiles: isl.tiles };
        self.zones[k * n * n..(k + 1) * n * n].copy_from_slice(&isl.zones);
        let keep: Vec<bool> = self.pois.iter().map(|p| p.realm as usize != k).collect();
        let mut i = 0;
        self.poi_under.retain(|_| (keep[i], i += 1).0);
        self.pois.retain(|p| p.realm as usize != k);
        self.pois.extend(isl.pois.into_iter().map(|s| PoiSite { corner: (s.corner.0 + ox, s.corner.1 + oy), realm: k as u8, ..s }));
        self.poi_under.extend(isl.under);
        self.lairs.retain(|l| l.realm as usize != k);
        self.lairs.extend(isl.lairs.into_iter().map(|l| Lair { corner: (l.corner.0 + ox, l.corner.1 + oy), realm: k as u8, ..l }));
        self.waystones.retain(|w| w.realm as usize != k);
        self.waystones.extend(isl.waystones.into_iter().map(|w| Waystone { at: (w.at.0 + ox, w.at.1 + oy), realm: k as u8, ..w }));
        self.realm_seeds[k] = isl.seed;
    }

    /// One realm's island, `island` tiles square: its tiles (row by row), regions, points of
    /// interest and lairs. Takes a while on a full-sized realm: servers make them on the side.
    pub fn island(seed: u64, island: i32, pois: &[PoiDef]) -> Island {
        let total = island;
        let side = island;
        let mut map = vec![OCEAN; (total * total) as usize];
        let mid = side / 2;
        let reach = side / 2 - 24;
        let glade = GLADE_RADIUS >> FX_SHIFT;
        let scorch = scorch_radius(island) >> FX_SHIFT;
        let mut zones = vec![crate::zones::WILDS; (island * island) as usize];
        for y in 0..side {
            for x in 0..side {
                let wander = (noise(seed ^ 0x70, x, y, 29) - 128, noise(seed ^ 0x71, x, y, 29) - 128);
                zones[(y * island + x) as usize] = crate::zones::theme_at(seed, island, x, y, wander);
            }
        }
        for y in 0..side {
            for x in 0..side {
                let (dx, dy) = (x - mid, y - mid);
                let d = ((dx * dx + dy * dy) as u32).isqrt() as i32;
                let tile = if d > side / 2 {
                    OCEAN
                } else {
                    let shore = coast(seed, atan2(tiles(dy), tiles(dx)), reach + 6, side / 2 - 4);
                    if d > shore + 2 {
                        OCEAN
                    } else if d > shore {
                        SHALLOW
                    } else if d > shore - 3 {
                        SAND
                    } else if d < glade {
                        GLADE
                    } else {
                        let wet = noise(seed ^ 1, x, y, 26);
                        let warm = noise(seed ^ 2, x, y, 34);
                        // From the outer rings the land is scorched: green ground turns to dirt.
                        let wild = d > scorch + 1 && noise(seed ^ 5, x, y, 7) < 200;
                        let n = |salt: u64, cell: i32| noise(seed ^ salt, x, y, cell);
                        let theme = zones[(y * island + x) as usize];
                        let wilds = if noise(seed ^ 3, x, y, 11) > 206 {
                            SHALLOW
                        } else if noise(seed ^ 4, x, y, 9) > 205 {
                            ROCK
                        } else if warm > 158 && wet < 120 {
                            SAND
                        } else if warm < 72 {
                            SNOW
                        } else if wet > 168 {
                            SWAMP
                        } else if wild {
                            DIRT
                        } else if wet > 124 {
                            FOREST
                        } else {
                            GRASS
                        };
                        crate::zones::ground(theme, &n, wilds)
                    }
                };
                map[(y * total + x) as usize] = tile;
            }
        }
        let (pois, under, lairs, waystones) = place_pois(&mut map, seed, island, total, pois, &zones);
        Island { seed, tiles: map, zones, pois, under, lairs, waystones }
    }

    fn finish(seed: u64, island: i32, zones: Vec<u8>, pois: Vec<PoiSite>, lairs: Vec<Lair>) -> Terrain {
        let strip_x = SQUARE_COLUMNS * (island + REALM_GAP) - REALM_GAP;
        // The Abysses (one for each realm) take the first rows; the other slots are ordinary
        // dungeons, and the last of those is the hideout.
        let plan = crate::dungeon::slot_plan(strip_x);
        let (total, abyss_rows, columns) = (plan.side, plan.abyss_rows, plan.columns);
        // Each realm's square is sea until its island is installed.
        let realm_grids = (0..REALMS)
            .map(|k| {
                let (ox, oy) = realm_origin(island, k);
                Grid::new(ox, oy, island, island, OCEAN)
            })
            .collect();
        let mut terrain = Terrain { seed, side: total, island, realm_grids, lobby_grid: Grid::new(0, 0, 0, 0, OCEAN), pocket_grids: Vec::new(), pockets: Vec::new(), pois, poi_under: Vec::new(), lairs, waystones: Vec::new(), zones, scorch: scorch_radius(island), abyss_rows, columns, realm_seeds: [0; REALMS] };
        // Pocket Dim: a marble platform in its own square, ringed by sea. Only the platform's
        // square is stored.
        let l = terrain.lobby();
        let (lx0, ly0, lr) = (l.x >> FX_SHIFT, l.y >> FX_SHIFT, LOBBY_RADIUS >> FX_SHIFT);
        terrain.lobby_grid = Grid::new(lx0 - lr, ly0 - lr, 2 * lr + 1, 2 * lr + 1, OCEAN);
        for y in -lr..=lr {
            for x in -lr..=lr {
                if x * x + y * y <= lr * lr {
                    terrain.set_tile(lx0 + x, ly0 + y, crate::town::lobby_tile(x, y, lr));
                }
            }
        }
        // Instance space: a strip of solid rock beside the islands, never part of a realm. Each
        // slot is a grid of its own; the rock between them is not stored (`tile` reads it as
        // wall). Each slot gets a cave now so its monsters have somewhere to sleep; a new cave
        // is carved over it, from a new seed, every time an instance opens there.
        let slots = REALMS + plan.ordinary as usize;
        for slot in 0..slots {
            terrain.pockets.push(Pocket::empty());
            let (px, py) = terrain.slot_corner(slot);
            let (w, h) = terrain.slot_size(slot);
            terrain.pocket_grids.push(Grid::new(px, py, w, h, WALL));
        }
        for slot in 0..slots {
            terrain.carve(slot, seed ^ slot as u64);
        }
        // The last slot is never a dungeon: it is the hideout, a room every player has to
        // themselves (the server sends nobody in it to anybody else).
        let slot = terrain.hideout_slot();
        let (px, py) = terrain.pockets[slot].corner;
        let homes = terrain.pockets[slot].homes.len();
        let at = |(x, y): (i32, i32)| V2::new(tiles(px + x) + ONE / 2, tiles(py + y) + ONE / 2);
        // The hideout room is laid from the slot's corner, in the generated map's square.
        terrain.pocket_grids[slot].tiles.fill(WALL);
        for y in 0..DEN_SIDE {
            for x in 0..DEN_SIDE {
                terrain.set_tile(px + x, py + y, crate::town::hideout_tile(x, y));
            }
        }
        terrain.pockets[slot] = Pocket { entrance: at(crate::town::HIDEOUT_DOOR), boss: at((20, 20)), homes: vec![at((20, 20)); homes], corner: (px, py), stages: vec![(0, homes)], ..Pocket::empty() };
        terrain
    }

    /// The pocket that holds the hideout.
    pub fn hideout_slot(&self) -> usize {
        self.pockets.len() - 1
    }

    pub fn in_hideout(&self, p: V2) -> bool {
        self.pocket_at(p) == Some(self.hideout_slot())
    }

    /// Where a bank chest stands.
    pub fn chest(&self, k: usize) -> V2 {
        let (px, py) = self.pockets[self.hideout_slot()].corner;
        let (x, y) = crate::town::CHESTS[k % crate::town::VAULT_CHESTS];
        V2::new(tiles(px + x) + ONE / 2, tiles(py + y) + ONE / 2)
    }

    /// The station within reach of `p`, if any: in the lobby, or a chest in the hideout.
    pub fn station_near(&self, p: V2) -> Option<crate::town::Station> {
        use crate::town::*;
        if self.in_hideout(p) {
            return (0..VAULT_CHESTS).filter(|&k| self.chest(k).dist2(p) <= sq(STATION_REACH)).min_by_key(|&k| self.chest(k).dist2(p)).map(|k| Station::Chest(k as u8));
        }
        if !self.in_lobby(p) {
            return None;
        }
        let l = self.lobby();
        [(HIDEOUT_PORTAL, Station::HideoutPortal), (EXCHANGE, Station::Exchange), (SHOP, Station::Shop)]
            .into_iter()
            .find(|&(at, _)| station_at(l, at).dist2(p) <= sq(STATION_REACH))
            .map(|(_, s)| s)
    }

    /// Carve a fresh cave into an instance slot, from `seed`: an entrance chamber at the
    /// bottom, four chambers winding upward, and a boss chamber at the top, joined by
    /// corridors. The server does this when an instance opens; a client does it, with the
    /// seed its portal carried, as it steps through.
    pub fn carve(&mut self, slot: usize, seed: u64) {
        self.carve_styled(slot, seed, crate::dens::CAVE)
    }

    /// Carve dungeon instance `slot` in `style`, then lay its dungeon's overlay on it
    /// (`layout.rs`, EDIT-002). The overlay applies whole or not at all: when this seed's map
    /// cannot take it (an edit would block the way through), the plain generated map stays and
    /// this says false. The server (opening an instance) and the client (stepping in) both
    /// call this with the same content, so both get the same map.
    pub fn carve_with(&mut self, slot: usize, seed: u64, style: u8, overlay: Option<&crate::layout::Overlay>) -> bool {
        self.carve_styled(slot, seed, style);
        let Some(o) = overlay.filter(|o| !o.edits.is_empty()) else { return true };
        if slot >= self.pockets.len() || slot == self.hideout_slot() {
            return false;
        }
        let Some(base) = self.layout_base(slot) else { return false };
        let Ok(laid) = o.apply(&base) else { return false };
        self.install_laid(slot, laid);
        true
    }

    /// Lay `overlay` on open instance `slot` again, as the live editor does (EDIT-004): carve
    /// its generated map from `seed` and `style` afresh and lay the overlay on it. When the
    /// map cannot take the overlay, the slot is left exactly as it was and this says why.
    pub fn relay(&mut self, slot: usize, seed: u64, style: u8, overlay: &crate::layout::Overlay) -> Result<(), String> {
        if slot >= self.pockets.len() || slot == self.hideout_slot() {
            return Err("only a dungeon or the Abyss takes a layout".into());
        }
        let (tiles, pocket) = (self.pocket_grids[slot].tiles.clone(), self.pockets[slot].clone());
        self.carve_styled(slot, seed, style);
        let laid = self.layout_base(slot).ok_or_else(|| "not a dungeon slot".to_string()).and_then(|base| overlay.apply(&base));
        match laid {
            Ok(laid) => {
                self.install_laid(slot, laid);
                Ok(())
            }
            Err(why) => {
                self.pocket_grids[slot].tiles = tiles;
                self.pockets[slot] = pocket;
                Err(why)
            }
        }
    }

    /// Instance `slot`'s map as generated from `seed` and `style`, before any overlay (what
    /// edits are counted from), leaving the slot as it is.
    pub fn generated_base(&mut self, slot: usize, seed: u64, style: u8) -> Option<crate::layout::Base> {
        if slot >= self.pockets.len() || slot == self.hideout_slot() {
            return None;
        }
        let (tiles, pocket) = (self.pocket_grids[slot].tiles.clone(), self.pockets[slot].clone());
        self.carve_styled(slot, seed, style);
        let base = self.layout_base(slot);
        self.pocket_grids[slot].tiles = tiles;
        self.pockets[slot] = pocket;
        base
    }

    /// Write a laid map (local tiles) into instance `slot`, with its homes and scenery.
    fn install_laid(&mut self, slot: usize, laid: crate::layout::Laid) {
        let (px, py) = self.pockets[slot].corner;
        let centre = |(x, y): (i32, i32)| V2::new(tiles(px + x) + ONE / 2, tiles(py + y) + ONE / 2);
        let homes: Vec<V2> = laid.homes.iter().map(|&h| centre(h)).collect();
        let (w, h) = self.pockets[slot].size;
        for y in 0..h {
            for x in 0..w {
                self.set_tile(px + x, py + y, laid.tiles[(y * w + x) as usize]);
            }
        }
        let p = &mut self.pockets[slot];
        p.homes = homes;
        p.props = laid.props.into_iter().map(|(x, y, n)| (px + x, py + y, n)).collect();
        p.bare = laid.bare.into_iter().map(|(x0, y0, x1, y1)| (px + x0, py + y0, px + x1, py + y1)).collect();
        p.solid = laid.solid.into_iter().map(|(x, y, k)| (px + x, py + y, k)).collect();
    }

    /// Instance `slot`'s map in its local tiles, as an overlay is laid on it (`layout::Base`):
    /// a dungeon's `POCKET` square or the Abyss's whole slot (with its gates and stage bosses).
    /// None for the hideout or a slot not carved.
    pub fn layout_base(&self, slot: usize) -> Option<crate::layout::Base> {
        let abyss = slot < REALMS;
        let p = self.pockets.get(slot).filter(|p| slot != self.hideout_slot() && (abyss || p.size == (POCKET, POCKET)) && p.entrance.x != 0)?;
        let (px, py) = p.corner;
        let (w, h) = p.size;
        let local = |v: V2| ((v.x >> FX_SHIFT) - px, (v.y >> FX_SHIFT) - py);
        let mut tiles = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            for x in 0..w {
                tiles.push(self.tile(px + x, py + y));
            }
        }
        let homes = p.homes.iter().map(|&h| local(h)).collect();
        let path = p.path.iter().map(|&q| local(q)).collect();
        if !abyss {
            return Some(crate::layout::Base::den(tiles, local(p.entrance), local(p.boss), homes, path));
        }
        // The gates as generated (shut, rock), whatever this instance has opened since.
        for &(x0, y0, x1, y1) in &p.gates {
            for y in y0..=y1 {
                for x in x0..=x1 {
                    tiles[((y - py) * w + (x - px)) as usize] = WALL;
                }
            }
        }
        Some(crate::layout::Base {
            tiles,
            w,
            h,
            origin: (0, 0),
            gates: p.gates.iter().map(|&(x0, y0, x1, y1)| (x0 - px, y0 - py, x1 - px, y1 - py)).collect(),
            must_reach: p.stages.iter().map(|&(_, end)| end).filter(|&j| j < p.homes.len()).collect(),
            entrance: local(p.entrance),
            boss: local(p.boss),
            homes,
            path,
        })
    }

    /// Carve a dungeon laid out in `style` (`dens`): a den, a warren, a stronghold... The
    /// server and the client both carve with the style of the dungeon the portal leads to.
    pub fn carve_styled(&mut self, slot: usize, seed: u64, style: u8) {
        if slot >= self.pockets.len() || (slot == self.hideout_slot() && self.pockets[slot].entrance.x != 0) {
            return;
        }
        if slot < REALMS {
            return self.carve_abyss(slot, seed);
        }
        if let Some(l) = crate::dens::layout(style, seed ^ slot as u64) {
            let (px, py) = self.slot_corner(slot);
            // The generated map sits `DEN_AT` in from the corner; rock all round it.
            self.pocket_grids[slot].tiles.fill(WALL);
            let (ox, oy) = (px + DEN_AT, py + DEN_AT);
            for y in 0..DEN_SIDE {
                for x in 0..DEN_SIDE {
                    self.set_tile(ox + x, oy + y, l.tiles[(y * DEN_SIDE + x) as usize]);
                }
            }
            let at = |(x, y): (i32, i32)| V2::new(tiles(ox + x) + ONE / 2, tiles(oy + y) + ONE / 2);
            self.pockets[slot] = Pocket {
                entrance: at(l.entrance),
                boss: at(l.boss),
                homes: l.homes.iter().map(|&h| at(h)).collect(),
                corner: (px, py),
                size: (POCKET, POCKET),
                stages: vec![(0, MINIONS)],
                path: l.path.iter().map(|&p| at(p)).collect(),
                style,
                ..Pocket::empty()
            };
            return;
        }
        let i = slot as i32;
        let (px, py) = self.slot_corner(slot);
        let (ox, oy) = (px + DEN_AT, py + DEN_AT);
        let grid = &mut self.pocket_grids[slot];
        grid.tiles.fill(WALL);
        let mut rooms = vec![(20, 35, 4)];
        for k in 1..=4 {
            rooms.push((7 + (hash(seed ^ 0xD06, i, k) % 26) as i32, 35 - k * 6, 3 + (hash(seed ^ 0xD07, i, k) % 2) as i32));
        }
        rooms.push((20, 7, 6));
        let mut dig = |cx: i32, cy: i32, r: i32| {
            for y in (cy - r).max(1)..=(cy + r).min(DEN_SIDE - 2) {
                for x in (cx - r).max(1)..=(cx + r).min(DEN_SIDE - 2) {
                    if (x - cx) * (x - cx) + (y - cy) * (y - cy) <= r * r + 1 {
                        *grid.get_mut(ox + x, oy + y).expect("in the slot") = FLOOR;
                    }
                }
            }
        };
        for w in rooms.windows(2) {
            let ((ax, ay, _), (bx, by, _)) = (w[0], w[1]);
            for x in ax.min(bx)..=ax.max(bx) {
                dig(x, ay, 1);
            }
            for y in ay.min(by)..=ay.max(by) {
                dig(bx, y, 1);
            }
        }
        for &(cx, cy, r) in &rooms {
            dig(cx, cy, r);
        }
        let at = |x: i32, y: i32| V2::new(tiles(ox + x) + ONE / 2, tiles(oy + y) + ONE / 2);
        let homes = (0..MINIONS as i32).map(|m| {
            let (cx, cy, _) = rooms[1 + (m % 4) as usize];
            at(cx + (m / 4 - 1), cy + (m % 3 - 1))
        });
        let path = rooms.windows(2).flat_map(|w| [at(w[0].0, w[0].1), at(w[1].0, w[0].1)]).chain([at(20, 7)]).collect();
        self.pockets[slot] = Pocket { entrance: at(20, 35), boss: at(20, 7), homes: homes.collect(), corner: (px, py), size: (POCKET, POCKET), stages: vec![(0, MINIONS)], path, ..Pocket::empty() };
    }

    /// The grid cell a slot starts in: the Abysses (one for each realm) cover the first rows,
    /// `abyss_rows` each.
    fn slot_corner(&self, slot: usize) -> (i32, i32) {
        let c = self.columns;
        let g = if slot < REALMS { c * self.abyss_rows * slot as i32 } else { c * self.abyss_rows * REALMS as i32 + (slot - REALMS) as i32 };
        (self.strip_x() + ISOLATION + (g % c) * POCKET_PITCH, (g / c) * POCKET_PITCH + ISOLATION / 2)
    }

    /// How many tiles a slot's grid covers: an Abyss spans every column of its rows.
    fn slot_size(&self, slot: usize) -> (i32, i32) {
        if slot < REALMS { (ABYSS_W, abyss_h(self.abyss_rows)) } else { (POCKET, POCKET) }
    }

    /// Carve Abyss `k` (`abyss.rs`): the great set-piece dungeon on a full-sized map, a small
    /// one on a small map. Its gates start shut.
    fn carve_abyss(&mut self, k: usize, seed: u64) {
        let (px, py) = self.slot_corner(k);
        let (w, h) = self.slot_size(k);
        let l = if h >= 150 { crate::abyss::layout(seed, w, h) } else { crate::abyss::small(seed, w, h) };
        self.pocket_grids[k].tiles.copy_from_slice(&l.tiles[..(w * h) as usize]);
        let at = |(x, y): (i32, i32)| V2::new(tiles(px + x) + ONE / 2, tiles(py + y) + ONE / 2);
        self.pockets[k] = Pocket {
            style: crate::dens::PIT, // its scenery: flesh, skulls, hellish ruins
            entrance: at(l.entrance),
            boss: at(l.boss),
            homes: l.homes.iter().map(|&p| at(p)).collect(),
            corner: (px, py),
            size: (w, h),
            stages: l.stages,
            path: l.path.iter().map(|&p| at(p)).collect(),
            elites: l.elites,
            gates: l.gates.iter().map(|&(x0, y0, x1, y1)| (px + x0, py + y0, px + x1, py + y1)).collect(),
            ..Pocket::empty()
        };
    }

    /// Open or shut gate `g` of pocket `slot`.
    pub fn set_gate(&mut self, slot: usize, g: usize, open: bool) {
        let Some(&(x0, y0, x1, y1)) = self.pockets.get(slot).and_then(|p| p.gates.get(g)) else { return };
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.set_tile(x, y, if open { FLOOR } else { WALL });
            }
        }
    }

    /// The tile someone in `space` can see at (x, y). Every place is an instance: from a realm
    /// only that realm exists, from Pocket Dim only Pocket Dim, from a dungeon only the dungeon.
    pub fn seen(&self, x: i32, y: i32, space: Space) -> u8 {
        let ((x0, y0, x1, y1), outside) = self.bounds(space);
        if x >= x0 && y >= y0 && x < x1 && y < y1 { self.tile(x, y) } else { outside }
    }

    /// The part of the map someone in `space` can see, as (x0, y0, x1, y1) in tiles, and what
    /// lies beyond it.
    pub fn bounds(&self, space: Space) -> ((i32, i32, i32, i32), u8) {
        let square = |(ox, oy): (i32, i32)| (ox, oy, ox + self.island, oy + self.island);
        match space {
            Space::Pocket(slot) => match self.pockets.get(slot) {
                Some(p) => ((p.corner.0, p.corner.1, p.corner.0 + p.size.0, p.corner.1 + p.size.1), WALL),
                None => ((0, 0, 0, 0), WALL),
            },
            Space::Realm(k) => (square(realm_origin(self.island, k)), OCEAN),
            Space::PocketDim => (square(lobby_origin(self.island)), OCEAN),
            Space::Sea => ((0, 0, 0, 0), OCEAN),
        }
    }

    /// Which instance slot a position is inside, if any.
    pub fn pocket_at(&self, p: V2) -> Option<usize> {
        self.slot_of_tile(p.x >> FX_SHIFT, p.y >> FX_SHIFT)
    }

    #[inline]
    pub fn tile(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.side || y >= self.side {
            return OCEAN;
        }
        match self.grid_at(x, y) {
            Some(g) => g.get(x, y).unwrap_or(OCEAN),
            // Rock between the dungeon slots.
            None if x >= self.strip_x() => WALL,
            None => OCEAN,
        }
    }

    /// The grid holding map tile (x, y), if any: a realm's square, Pocket Dim's platform or a
    /// dungeon slot. Pure arithmetic on the layout, no search.
    #[inline]
    pub fn grid_at(&self, x: i32, y: i32) -> Option<&Grid> {
        self.grid_index(x, y).map(|i| match i {
            GridAt::Realm(k) => &self.realm_grids[k],
            GridAt::Lobby => &self.lobby_grid,
            GridAt::Slot(s) => &self.pocket_grids[s],
        })
    }

    #[inline]
    fn grid_index(&self, x: i32, y: i32) -> Option<GridAt> {
        if x < 0 || y < 0 {
            return None;
        }
        let strip = self.strip_x();
        if x >= strip {
            let slot = self.slot_of_tile(x, y)?;
            return self.pocket_grids[slot].get(x, y).is_some().then_some(GridAt::Slot(slot));
        }
        let p = self.island + REALM_GAP;
        let (col, row) = (x / p, y / p);
        if x % p >= self.island || y % p >= self.island {
            return None;
        }
        match (col, row) {
            (0, 0) => Some(GridAt::Realm(0)),
            (1, 0) => Some(GridAt::Realm(1)),
            (0, 1) => Some(GridAt::Realm(2)),
            (2, 0) => Some(GridAt::Realm(3)),
            (2, 1) => Some(GridAt::Realm(4)),
            (1, 1) => self.lobby_grid.get(x, y).is_some().then_some(GridAt::Lobby),
            _ => None,
        }
    }

    /// Write one tile of a place. Tiles outside every place (the sea, the rock between slots)
    /// cannot be written.
    pub fn set_tile(&mut self, x: i32, y: i32, t: u8) {
        let g = match self.grid_index(x, y) {
            Some(GridAt::Realm(k)) => &mut self.realm_grids[k],
            Some(GridAt::Lobby) => &mut self.lobby_grid,
            Some(GridAt::Slot(s)) => &mut self.pocket_grids[s],
            None => return,
        };
        if let Some(v) = g.get_mut(x, y) {
            *v = t;
        }
    }

    /// The tiles a renderer draws for someone in `space`: its grid (what is stored) and what
    /// to draw in its bounds outside that grid.
    pub fn grid_for(&self, space: Space) -> Option<&Grid> {
        match space {
            Space::Realm(k) => self.realm_grids.get(k),
            Space::PocketDim => Some(&self.lobby_grid),
            Space::Pocket(slot) => self.pocket_grids.get(slot),
            Space::Sea => None,
        }
    }

    /// Which dungeon slot's cell a tile east of the realms is in (see `pocket_at`).
    #[inline]
    fn slot_of_tile(&self, x: i32, y: i32) -> Option<usize> {
        let c = self.columns;
        let per = c * self.abyss_rows;
        (x >= self.strip_x() && y >= 0)
            .then(|| (y / POCKET_PITCH) * c + ((x - self.strip_x()) / POCKET_PITCH).min(c - 1))
            .map(|g| if g < per * REALMS as i32 { (g / per) as usize } else { (g - per * REALMS as i32) as usize + REALMS })
            .filter(|&i| i < self.pockets.len())
    }

    #[inline]
    pub fn at(&self, p: V2) -> u8 {
        self.tile(p.x >> FX_SHIFT, p.y >> FX_SHIFT)
    }

    /// The middle of Pocket Dim, in the middle of its own square.
    pub fn lobby(&self) -> V2 {
        let (ox, oy) = lobby_origin(self.island);
        V2::new(tiles(ox + self.island / 2) + ONE / 2, tiles(oy + self.island / 2) + ONE / 2)
    }

    /// Which instance a spot is in: a realm, Pocket Dim, a dungeon slot, or none (the sea).
    pub fn space_at(&self, p: V2) -> Space {
        let (x, y) = (p.x >> FX_SHIFT, p.y >> FX_SHIFT);
        if let Some(slot) = self.pocket_at(p) {
            Space::Pocket(slot)
        } else if let Some(k) = self.realm_of_tile(x, y) {
            Space::Realm(k)
        } else if self.in_lobby_square(x, y) {
            Space::PocketDim
        } else {
            Space::Sea
        }
    }

    fn in_lobby_square(&self, x: i32, y: i32) -> bool {
        let (ox, oy) = lobby_origin(self.island);
        x >= ox && y >= oy && x < ox + self.island && y < oy + self.island
    }

    pub fn portal(&self) -> V2 {
        let l = self.lobby();
        V2::new(l.x, l.y - PORTAL_NORTH)
    }

    /// Where realm `k`'s portal stands in Pocket Dim: the first straight north, the others
    /// either side of it.
    pub fn realm_portal(&self, k: usize) -> V2 {
        let p = self.portal();
        match k {
            0 => p,
            1 => V2::new(p.x - tiles(5), p.y + tiles(1)),
            2 => V2::new(p.x + tiles(5), p.y + tiles(1)),
            3 => V2::new(p.x - tiles(10), p.y + tiles(4)),
            _ => V2::new(p.x + tiles(10), p.y + tiles(4)),
        }
    }

    /// The middle of the first realm.
    pub fn realm(&self) -> V2 {
        self.realm_center(0)
    }

    /// The middle of realm `k`: its landing glade.
    pub fn realm_center(&self, k: usize) -> V2 {
        let (ox, oy) = realm_origin(self.island, k);
        V2::new(tiles(ox + self.island / 2), tiles(oy + self.island / 2))
    }

    /// Where the dungeon strip starts: everything west of it is realms (and Pocket Dim).
    pub fn strip_x(&self) -> i32 {
        SQUARE_COLUMNS * (self.island + REALM_GAP) - REALM_GAP
    }

    /// Which realm's square a tile is in, if any.
    pub fn realm_of_tile(&self, x: i32, y: i32) -> Option<usize> {
        (0..REALMS).find(|&k| {
            let (ox, oy) = realm_origin(self.island, k);
            x >= ox && y >= oy && x < ox + self.island && y < oy + self.island
        })
    }

    /// Which realm a spot is in, if any (Pocket Dim counts as none).
    pub fn realm_of(&self, p: V2) -> Option<usize> {
        if self.in_lobby(p) {
            return None;
        }
        self.realm_of_tile(p.x >> FX_SHIFT, p.y >> FX_SHIFT)
    }

    /// The danger ring (1..=20) of a spot in a realm: 0 in the landing glade, or outside.
    pub fn ring(&self, p: V2) -> u8 {
        let Some(k) = self.realm_of(p) else { return 0 };
        let d = ((p.dist2(self.realm_center(k)) as u64).isqrt()) as Fx;
        if d < RING_INNER {
            0
        } else {
            (1 + (d - RING_INNER) / ring_band(self.island)).min(RINGS) as u8
        }
    }

    /// The ring at distance `d` from a realm's middle (0 in the glade).
    fn ring_at(&self, d: Fx) -> u8 {
        if d < RING_INNER { 0 } else { (1 + (d - RING_INNER) / ring_band(self.island)).min(RINGS) as u8 }
    }

    /// If tile (x, y) is within the first `width` tiles of a ring with a danger edge
    /// (`DANGER_EDGES`), that edge's colour: the minimap draws these as lines round the realm
    /// (wider when zoomed out, so the line stays solid).
    pub fn danger_edge(&self, x: i32, y: i32, width: i32) -> Option<u32> {
        let k = self.realm_of_tile(x, y)?;
        let c = self.realm_center(k);
        let p = V2::new(tiles(x) + ONE / 2, tiles(y) + ONE / 2);
        let d = ((p.dist2(c) as u64).isqrt()) as Fx;
        let ring = self.ring_at(d);
        if ring == 0 || ring == self.ring_at(d - ONE * width.max(1)) {
            return None;
        }
        DANGER_EDGES.iter().find(|e| e.0 == ring).map(|e| e.1)
    }

    /// The point of interest this spot is inside, if any.
    /// The site (index into `pois`) whose prefab covers tile (x, y), if any.
    pub fn site_of_tile(&self, x: i32, y: i32, defs: &[PoiDef]) -> Option<usize> {
        self.pois.iter().position(|s| defs.get(s.def as usize).is_some_and(|d| x >= s.corner.0 && y >= s.corner.1 && x < s.corner.0 + d.w as i32 && y < s.corner.1 + d.h as i32))
    }

    /// Lay prefab `def` (edited live, the same size as before) again at every site of it in
    /// every realm: its cells, or the ground that was there where a cell keeps the ground.
    /// The tiles changed, as (x, y).
    pub fn relay_place(&mut self, def: u8, d: &PoiDef) -> Vec<(i32, i32)> {
        let mut changed = Vec::new();
        for i in 0..self.pois.len() {
            let s = self.pois[i];
            let Some(under) = self.poi_under.get(i).filter(|u| s.def == def && u.len() == d.w as usize * d.h as usize) else { continue };
            let under = under.clone();
            for y in 0..d.h as i32 {
                for x in 0..d.w as i32 {
                    let k = (y * d.w as i32 + x) as usize;
                    let t = d.laid(x, y, under[k]);
                    let (mx, my) = (s.corner.0 + x, s.corner.1 + y);
                    if self.realm_of_tile(mx, my) == Some(s.realm as usize) && self.tile(mx, my) != t {
                        self.set_tile(mx, my, t);
                        changed.push((mx, my));
                    }
                }
            }
        }
        changed
    }

    /// Hand-placed props, bare areas and solid props' ground of every realm place (EDIT-010),
    /// for drawing.
    pub fn place_decor(&self, defs: &[PoiDef]) -> PlaceDecor {
        let mut out = PlaceDecor::default();
        for (i, s) in self.pois.iter().enumerate() {
            let Some(d) = defs.get(s.def as usize) else { continue };
            let under = self.poi_under.get(i);
            let (cx, cy) = s.corner;
            for p in &d.props {
                let (x, y) = (cx + p.x as i32, cy + p.y as i32);
                out.props.push((x, y, p.sprite.clone()));
                if p.block {
                    let u = under.and_then(|u| u.get(p.y as usize * d.w as usize + p.x as usize)).copied().unwrap_or(DIRT);
                    out.solid.push((x, y, d.ground(p.x as i32, p.y as i32, u)));
                }
            }
            out.bare.extend(d.bare.iter().map(|&(x, y, w, h)| (cx + x as i32, cy + y as i32, cx + (x + w) as i32 - 1, cy + (y + h) as i32 - 1)));
        }
        out.props.sort_by_key(|p| (p.1, p.0));
        out.props.dedup_by_key(|p| (p.0, p.1));
        out
    }

    pub fn poi_at<'a>(&self, p: V2, defs: &'a [PoiDef]) -> Option<&'a PoiDef> {
        let (x, y) = (p.x >> FX_SHIFT, p.y >> FX_SHIFT);
        self.pois.iter().find_map(|s| {
            let d = defs.get(s.def as usize)?;
            (x >= s.corner.0 && y >= s.corner.1 && x < s.corner.0 + d.w as i32 && y < s.corner.1 + d.h as i32).then_some(d)
        })
    }

    pub fn in_lobby(&self, p: V2) -> bool {
        p.dist2(self.lobby()) <= sq(LOBBY_RADIUS + ONE)
    }

    /// Is the straight line from `a` to `b` open? With `walk`, for something `r` wide walking
    /// it (sea and walls block); otherwise for sight and bullets (only walls block). Samples
    /// every quarter tile along the line and on both of its edges.
    pub fn line_open(&self, a: V2, b: V2, r: Fx, walk: bool) -> bool {
        let (dx, dy) = ((b.x - a.x) as i64, (b.y - a.y) as i64);
        let len = (dx * dx + dy * dy).isqrt();
        let n = (len / (ONE as i64 / 4)).max(1);
        let (px, py) = if len > 0 { (-dy * r as i64 / len, dx * r as i64 / len) } else { (0, 0) };
        let stops = |t: u8| if walk { blocked(t) } else { t == WALL };
        for k in 1..=n {
            let (x, y) = (a.x as i64 + dx * k / n, a.y as i64 + dy * k / n);
            for (ox, oy) in [(0, 0), (px, py), (-px, -py)] {
                if stops(self.at(V2::new((x + ox) as Fx, (y + oy) as Fx))) {
                    return false;
                }
                if r == 0 {
                    break;
                }
            }
        }
        true
    }

    /// The lair whose room `p` is inside, if any.
    /// The region (`zones::*`) a spot of the realm is in.
    pub fn zone(&self, p: V2) -> u8 {
        self.zone_tile(p.x >> FX_SHIFT, p.y >> FX_SHIFT)
    }

    /// The region of a tile: `zones::WILDS` outside every realm.
    pub fn zone_tile(&self, x: i32, y: i32) -> u8 {
        match self.realm_of_tile(x, y) {
            Some(k) => {
                let (ox, oy) = realm_origin(self.island, k);
                self.zones[(k as i32 * self.island * self.island + (y - oy) * self.island + x - ox) as usize]
            }
            None => crate::zones::WILDS,
        }
    }

    /// Realm `k`'s waystones, in their index order.
    pub fn realm_waystones(&self, k: usize) -> impl Iterator<Item = &Waystone> {
        self.waystones.iter().filter(move |w| w.realm as usize == k)
    }

    pub fn lair_at(&self, p: V2) -> Option<usize> {
        self.lairs.iter().position(|l| in_room(l.center(), LAIR_HALF, p))
    }
}

/// Place the points of interest and boss lairs, join them to the middle with roads, dig the
/// Wilderness Ditch, stamp the prefabs and lairs, and scatter ruined walls over the open land.
/// Integers only, like the rest of generation.
#[allow(clippy::type_complexity)]
fn place_pois(map: &mut [u8], seed: u64, island: i32, total: i32, defs: &[PoiDef], zones: &[u8]) -> (Vec<PoiSite>, Vec<Vec<u8>>, Vec<Lair>, Vec<Waystone>) {
    let mid = island / 2;
    let dist = |x: i32, y: i32| (((x - mid) * (x - mid) + (y - mid) * (y - mid)) as u32).isqrt() as i32;
    let scorch = scorch_radius(island) >> FX_SHIFT;
    let band = ring_band(island) >> FX_SHIFT;
    let get = |map: &[u8], x: i32, y: i32| if x < 0 || y < 0 || x >= island || y >= island { OCEAN } else { map[(y * total + x) as usize] };

    // Everything placed so far, as rectangles (x, y, w, h): new things keep 6 tiles from them.
    let mut taken: Vec<(i32, i32, i32, i32)> = Vec::new();
    let apart = |taken: &[(i32, i32, i32, i32)], x0: i32, y0: i32, w: i32, h: i32, gap: i32| {
        taken.iter().all(|&(x, y, ow, oh)| x0 + w + gap <= x || x + ow + gap <= x0 || y0 + h + gap <= y || y + oh + gap <= y0)
    };
    // A spot for something w x h somewhere in ring `ring`, from roll `r`: its top-left corner.
    let spot = |map: &[u8], taken: &[(i32, i32, i32, i32)], r: u64, ring: i32, w: i32, h: i32| -> Option<(i32, i32)> {
        let at = (ring_start(island, ring) >> FX_SHIFT) + w.max(h) / 2 + 1 + ((r >> 8) % (band - w.max(h) / 2).max(1) as u64) as i32;
        let (cx, cy) = angle_step(mid, mid, ((r >> 24) & 0xFFFF) as Angle, at);
        let (x0, y0) = (cx - w / 2, cy - h / 2);
        let land = (y0..y0 + h).all(|y| (x0..x0 + w).all(|x| !matches!(get(map, x, y), OCEAN | MARBLE | LAVA)));
        let clear = (dist(cx, cy) - scorch).abs() > w.max(h) / 2 + 3;
        (land && clear && apart(taken, x0, y0, w, h, 6) && dist(cx, cy) > (GLADE_RADIUS >> FX_SHIFT) + w.max(h)).then_some((x0, y0))
    };

    // Sites: each prefab `count` times, in one of its rings, on dry land, apart from the others
    // and clear of the outer rings' edge. The count is for a full-sized realm and shrinks with a small one.
    let scale = |count: u32| (count * (island as u32).min(1000) / 1000).max(count.min(1));
    let mut sites: Vec<PoiSite> = Vec::new();
    for (d, def) in defs.iter().enumerate().take(255) {
        let (w, h) = (def.w as i32, def.h as i32);
        let (lo, hi) = (def.rings.0.clamp(1, RINGS as u8) as i32, def.rings.1.clamp(def.rings.0.max(1), RINGS as u8) as i32);
        for k in 0..scale(def.count as u32) {
            for attempt in 0..16u32 {
                let r = mix(seed ^ 0x9015_0000 ^ (d as u64) << 32 ^ (k as u64) << 16 ^ attempt as u64);
                let ring = lo + (r % (hi - lo + 1) as u64) as i32;
                if let Some((x0, y0)) = spot(map, &taken, r, ring, w, h) {
                    sites.push(PoiSite { def: d as u8, corner: (x0, y0), ring: ring as u8, realm: 0 });
                    taken.push((x0, y0, w, h));
                    break;
                }
            }
        }
    }

    // Boss lairs, the realm's elites: walled arenas in every ring, at least three in the first
    // and more the further out (twelve in the tenth, twenty-two in the twentieth on a
    // full-sized realm: about as thick on the ground everywhere, since a ring's length grows
    // with how far out it is).
    let mut lairs: Vec<Lair> = Vec::new();
    let full = island >= 800;
    for ring in 1..=RINGS {
        let count = if full { 2 + ring } else { 1 + ring / 4 };
        for k in 0..count {
            // Many tries: a narrow inner ring crowded by prefabs can take a while to fit one.
            for attempt in 0..400u32 {
                let r = mix(seed ^ 0x1A12_0000 ^ (ring as u64) << 32 ^ (k as u64) << 16 ^ attempt as u64);
                if let Some(corner) = spot(map, &taken, r, ring, LAIR_SIDE, LAIR_SIDE) {
                    lairs.push(Lair { corner, ring: ring as u8, realm: 0 });
                    taken.push((corner.0, corner.1, LAIR_SIDE, LAIR_SIDE));
                    break;
                }
            }
        }
    }

    // Waystones (Austin, 2026-12-14): from the second ring out, more the further out (a ring's
    // length grows with its distance): one in rings 2-4, two in 5-9, three in 10-14, four in
    // 15-19, five in the twentieth on a full-sized realm (53); one every fourth ring on a small
    // one. Each gets a name no other in the realm has.
    let mut waystones: Vec<Waystone> = Vec::new();
    let side = 2 * PLAZA + 1;
    let mut names: Vec<u8> = (0..WAYSTONE_NAMES.len() as u8).collect();
    for i in (1..names.len()).rev() {
        names.swap(i, (mix(seed ^ 0x3A75_0000 ^ i as u64) % (i as u64 + 1)) as usize);
    }
    for ring in 2..=RINGS {
        let count = if full { 1 + ring / 5 } else { (ring % 4 == 2) as i32 };
        for k in 0..count {
            for attempt in 0..400u32 {
                let r = mix(seed ^ 0x3A75_5701 ^ (ring as u64) << 32 ^ (k as u64) << 16 ^ attempt as u64);
                if waystones.len() >= MAX_WAYSTONES.min(names.len()) {
                    break;
                }
                if let Some(corner) = spot(map, &taken, r, ring, side, side) {
                    waystones.push(Waystone { at: (corner.0 + PLAZA, corner.1 + PLAZA), ring: ring as u8, realm: 0, name: names[waystones.len()] });
                    taken.push((corner.0, corner.1, side, side));
                    break;
                }
            }
        }
    }

    // Roads: nearest to the middle first, each joins the closest place already on the network
    // (the middle, or a place nearer the middle), so the roads branch outward like a tree.
    let mut centres: Vec<(i32, i32)> = sites.iter().map(|s| (s.corner.0 + defs[s.def as usize].w as i32 / 2, s.corner.1 + defs[s.def as usize].h as i32 / 2)).collect();
    centres.extend(lairs.iter().map(|l| (l.corner.0 + LAIR_SIDE / 2, l.corner.1 + LAIR_SIDE / 2)));
    centres.extend(waystones.iter().map(|w| w.at));
    centres.sort_by_key(|&(x, y)| (dist(x, y), x, y));
    let mut joined: Vec<(i32, i32)> = vec![(mid, mid)];
    for (n, &(bx, by)) in centres.iter().enumerate() {
        let &(ax, ay) = joined.iter().min_by_key(|&&(x, y)| (x - bx) * (x - bx) + (y - by) * (y - by)).unwrap();
        lay_road(map, seed ^ n as u64, island, total, (ax, ay), (bx, by));
        joined.push((bx, by));
    }

    // The prefabs themselves, over everything. Their walls stand as raised walls. The ground
    // under each is kept, for laying a prefab edited live again (EDIT-009).
    let mut under = Vec::with_capacity(sites.len());
    for s in &sites {
        let def = &defs[s.def as usize];
        let mut was = Vec::with_capacity(def.w as usize * def.h as usize);
        for y in 0..def.h as i32 {
            for x in 0..def.w as i32 {
                let (mx, my) = (s.corner.0 + x, s.corner.1 + y);
                let inside = mx >= 0 && my >= 0 && mx < island && my < island;
                let old = if inside { map[(my * total + mx) as usize] } else { OCEAN };
                was.push(old);
                if inside {
                    map[(my * total + mx) as usize] = def.laid(x, y, old);
                }
            }
        }
        under.push(was);
    }

    // The lairs: a wall all round with a wide doorway in two to four sides, ground of the
    // region inside (ash and fire pits in a hellscape, snow in the frostlands...), and eight
    // pillars round the boss to duck behind, leaving the middle open to fight in.
    for (i, l) in lairs.iter().enumerate() {
        let r = mix(seed ^ 0x1A12_D00D ^ i as u64);
        let mut doors = [r & 1 != 0, r & 2 != 0, r & 4 != 0, r & 8 != 0];
        let first = (r >> 8) as usize % 4;
        doors[first] = true;
        doors[(first + 2) % 4] = true;
        let (e, h) = (LAIR_SIDE - 1, LAIR_SIDE / 2);
        let door = |v: i32| (h - 2..=h + 2).contains(&v);
        let zone = zones.get(((l.corner.1 + h).clamp(0, island - 1) * island + (l.corner.0 + h).clamp(0, island - 1)) as usize).copied().unwrap_or(0);
        let (ground, accent) = match zone {
            crate::zones::HELLSCAPE => (ASH, LAVA),
            crate::zones::FROSTLANDS => (SNOW, ROCK),
            crate::zones::DUNE_SEA => (SAND, DIRT),
            crate::zones::CURSED_LAND => (CURSED, DIRT),
            crate::zones::DEAD_CITY | crate::zones::RUINED_TOWN => (CONCRETE, RUBBLE),
            _ => (ROCK, DIRT),
        };
        for y in 0..LAIR_SIDE {
            for x in 0..LAIR_SIDE {
                let edge = [y == 0 && !(doors[0] && door(x)), x == e && !(doors[1] && door(y)), y == e && !(doors[2] && door(x)), x == 0 && !(doors[3] && door(y))];
                let pillar = [(5, 5), (22, 5), (5, 22), (22, 22), (9, 9), (18, 9), (9, 18), (18, 18)].iter().any(|&(px, py)| (px..px + 2).contains(&x) && (py..py + 2).contains(&y));
                // Fire pits (or patches of the accent ground) in the corners, off every doorway.
                let pit = [(3, 3), (25, 3), (3, 25), (25, 25)].iter().any(|&(px, py)| (x - px).abs() + (y - py).abs() <= 1);
                let t = if edge.iter().any(|&b| b) || pillar {
                    WALL
                } else if pit {
                    accent
                } else if hash(seed ^ 0x1A12, l.corner.0 + x, l.corner.1 + y) < 40 {
                    if accent == LAVA { RUBBLE } else { accent }
                } else {
                    ground
                };
                let (mx, my) = (l.corner.0 + x, l.corner.1 + y);
                if mx >= 0 && my >= 0 && mx < island && my < island {
                    map[(my * total + mx) as usize] = t;
                }
            }
        }
    }

    // Each waystone's plaza: road all round the crystal, so it can always be stood at.
    for w in &waystones {
        for y in w.at.1 - PLAZA..=w.at.1 + PLAZA {
            for x in w.at.0 - PLAZA..=w.at.0 + PLAZA {
                if x >= 0 && y >= 0 && x < island && y < island {
                    map[(y * total + x) as usize] = ROAD;
                }
            }
        }
    }

    // Towns of ruined houses, hellish spires: each region's own buildings.
    {
        let glade = (GLADE_RADIUS >> FX_SHIFT) + 4;
        let free = |map: &[u8], x: i32, y: i32| {
            dist(x, y) > glade
                && !matches!(get(map, x, y), OCEAN | SHALLOW | MARBLE | WALL | ROAD | DITCH | LAVA | GLADE)
                && apart(&taken, x - 1, y - 1, 3, 3, 0)
        };
        crate::zones::build(map, seed, island, total, zones, &free);
    }

    // Ruins: short broken walls over the open land, never touching another wall (so they can
    // never close a space off), never on a road, and never in the landing glade.
    let ruins = island * island / 600;
    for k in 0..ruins {
        let r = mix(seed ^ 0x2B1A_0000 ^ k as u64);
        let (x, y) = ((r % island as u64) as i32, ((r >> 16) % island as u64) as i32);
        if dist(x, y) < (GLADE_RADIUS >> FX_SHIFT) + 6 || !apart(&taken, x - 2, y - 2, 9, 9, 2) {
            continue;
        }
        let len = 3 + ((r >> 32) % 4) as i32;
        let (horiz, bend, gap) = ((r >> 36) & 1 == 0, (r >> 37) % 3 == 0, (r >> 40) % 3 == 0);
        let mut cells: Vec<(i32, i32)> = (0..len).filter(|&i| !(gap && i == len / 2)).map(|i| if horiz { (x + i, y) } else { (x, y + i) }).collect();
        if bend {
            let (ex, ey) = *cells.last().unwrap();
            cells.extend((1..3).map(|i| if horiz { (ex, ey + i) } else { (ex + i, ey) }));
        }
        let free = cells.iter().all(|&(cx, cy)| {
            (cy - 2..=cy + 2).all(|yy| (cx - 2..=cx + 2).all(|xx| !matches!(get(map, xx, yy), OCEAN | SHALLOW | MARBLE | WALL | ROAD | DITCH | GLADE | LAVA)))
        });
        if free {
            for &(cx, cy) in &cells {
                map[(cy * total + cx) as usize] = WALL;
            }
        }
    }
    (sites, under, lairs, waystones)
}

/// Integer step from (x, y) by `r` tiles at `angle`.
fn angle_step(x: i32, y: i32, angle: Angle, r: i32) -> (i32, i32) {
    let p = V2::new(tiles(x), tiles(y)).step(angle, tiles(r) as i64);
    (p.x >> FX_SHIFT, p.y >> FX_SHIFT)
}

/// A road from a to b, three tiles wide, wandering gently to the side and back.
fn lay_road(map: &mut [u8], seed: u64, island: i32, total: i32, a: (i32, i32), b: (i32, i32)) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = ((dx * dx + dy * dy) as u32).isqrt() as i32;
    if len == 0 {
        return;
    }
    let steps = len * 2;
    for s in 0..=steps {
        // Sideways wander: smooth noise along the road, fading to nothing at both ends.
        let along = s * 128 / steps.max(1);
        let fade = along * (128 - along) / 32;
        let side = (noise(seed ^ 0x40AD, s, 0, 24) - 128) * fade / 128 * len / 160;
        let x = a.0 + (dx * s - dy * side / 16) / steps;
        let y = a.1 + (dy * s + dx * side / 16) / steps;
        for (ox, oy) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (px, py) = (x + ox, y + oy);
            if px < 0 || py < 0 || px >= island || py >= island {
                continue;
            }
            let t = &mut map[(py * total + px) as usize];
            if !matches!(*t, OCEAN | MARBLE | WALL) {
                *t = ROAD;
            }
        }
    }
}

/// A realm's name, from its seed.
/// Every realm's name (Austin's list, 2026-12-12). A realm takes one by its seed; the server
/// makes sure no two open at once share one.
pub const REALM_NAMES: [&str; 54] = [
    "Terminus",
    "Null",
    "Avaris",
    "Neverwhere",
    "Earth-404",
    "Gehenna",
    "Paradox",
    "Babylon",
    "Mortis",
    "Uncreation",
    "Kharos",
    "Eden",
    "Sector 9",
    "Earth-0",
    "Earth-13",
    "Prometheus",
    "Icarus",
    "Providence",
    "Arcadia",
    "Veyra",
    "Erevos",
    "Oryn",
    "Naraka",
    "Varn",
    "Azrath",
    "Elyra",
    "Tharos",
    "Extinction",
    "Oblivion",
    "Calamity",
    "Aftermath",
    "Silence",
    "Haven",
    "Purgatory",
    "Ruin",
    "Zero",
    "Origin",
    "Beyond",
    "Entropy",
    "Eclipse",
    "Axiom",
    "Anomaly",
    "Echo",
    "Zenith",
    "Threshold",
    "Genesis",
    "Exodus",
    "Malice",
    "Stygia",
    "Hollow",
    "Dread",
    "Limbo",
    "Abaddon",
    "Tenebris",
];

/// Which of `REALM_NAMES` an island from this seed is.
pub fn realm_name_index(seed: u64) -> usize {
    (mix(seed ^ 0x4E414D45) % REALM_NAMES.len() as u64) as usize
}

pub fn realm_name(seed: u64) -> String {
    REALM_NAMES[realm_name_index(seed)].to_string()
}

/// One tick of walking. The server and the predicting client both call exactly this.
/// Shallow water slows; ocean and rock cannot be entered, and a blocked step slides along them.
#[inline]
/// A character's step (players and residents; not monsters): 18% faster on a road
/// (Austin, 2026-12-10). Server and client both move characters through this, so prediction
/// matches.
pub fn walk_step(pos: V2, mv: Option<Angle>, speed: Fx, map: &Terrain) -> V2 {
    let speed = if map.at(pos) == ROAD { speed * ROAD_SPEED_PCT / 100 } else { speed };
    move_step(pos, mv, speed, map)
}

/// Characters' speed on a road, in percent.
pub const ROAD_SPEED_PCT: Fx = 118;

pub fn move_step(pos: V2, mv: Option<Angle>, speed: Fx, map: &Terrain) -> V2 {
    let Some(angle) = mv else { return pos };
    let speed = if map.at(pos) == SHALLOW { speed * 3 / 5 } else { speed };
    let to = pos.step(angle, speed as i64);
    if !blocked(map.at(to)) {
        return to;
    }
    let (along_x, along_y) = (V2::new(to.x, pos.y), V2::new(pos.x, to.y));
    if !blocked(map.at(along_x)) {
        along_x
    } else if !blocked(map.at(along_y)) {
        along_y
    } else {
        pos
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Following the way on from the entrance gets you to the boss.
    fn walks_through(a: &Terrain, p: &Pocket) {
        let mut at = p.entrance;
        for _ in 0..40_000 {
            let to = p.onward(at).unwrap_or(p.boss);
            if at.dist2(p.boss) <= sq(ONE) {
                return;
            }
            at = move_step(at, Some(at.angle_to(to)), ONE / 4, a);
        }
        panic!("stuck at {:?} on the way from {:?} to {:?}", (at.x >> FX_SHIFT, at.y >> FX_SHIFT), p.entrance, p.boss);
    }

    /// A realm place edited live (EDIT-009) is laid again at every copy of it in every realm,
    /// only inside its own square; a cell that keeps the ground gets back the ground that was
    /// there before the place went down; and a new island built with the edit is the same.
    #[test]
    fn an_edited_place_is_laid_again_at_every_copy() {
        let pois = crate::content::Content::shipped().pois;
        let mut a = Terrain::generate(42, 960, &pois);
        let def = (0..pois.len()).max_by_key(|&i| a.pois.iter().filter(|s| s.def as usize == i).count()).unwrap() as u8;
        let sites: Vec<PoiSite> = a.pois.iter().copied().filter(|s| s.def == def).collect();
        assert!(sites.len() >= 2, "a place with several copies");
        let before = a.clone();
        let mut d = pois[def as usize].clone();
        // A wall along the top row, and the rest of the place given back to the ground.
        for x in 0..d.w as usize {
            d.cells[x] = WALL;
        }
        for c in d.cells[d.w as usize..].iter_mut() {
            *c = POI_KEEP;
        }
        d.camps.retain(|&(_, y)| y > 0);
        let changed = a.relay_place(def, &d);
        assert!(!changed.is_empty());
        for s in &sites {
            let i = a.pois.iter().position(|q| q.corner == s.corner).unwrap();
            for y in 0..d.h as i32 {
                for x in 0..d.w as i32 {
                    let (tx, ty) = (s.corner.0 + x, s.corner.1 + y);
                    let want = if y == 0 { WALL } else { a.poi_under[i][(y * d.w as i32 + x) as usize] };
                    assert_eq!(a.tile(tx, ty), want, "site {:?} cell {x},{y}", s.corner);
                }
            }
        }
        // Nothing outside the copies moved.
        for &(x, y) in &changed {
            assert!(sites.iter().any(|s| x >= s.corner.0 && y >= s.corner.1 && x < s.corner.0 + d.w as i32 && y < s.corner.1 + d.h as i32));
            assert_eq!(a.site_of_tile(x, y, &pois).map(|i| a.pois[i].def), Some(def));
        }
        // Laying the pack's place again puts every tile back.
        let mut back = a.clone();
        back.relay_place(def, &pois[def as usize]);
        for s in &sites {
            for y in 0..d.h as i32 {
                for x in 0..d.w as i32 {
                    assert_eq!(back.tile(s.corner.0 + x, s.corner.1 + y), before.tile(s.corner.0 + x, s.corner.1 + y));
                }
            }
        }
        // A realm built new with the edit has it at its copies too.
        let mut edited = pois.clone();
        edited[def as usize] = d.clone();
        let isl = Terrain::island(a.realm_seeds[0], a.island, &edited);
        let mut fresh = a.clone();
        fresh.install(0, isl);
        for s in fresh.pois.iter().filter(|s| s.def == def && s.realm == 0) {
            for x in 0..d.w as i32 {
                assert_eq!(fresh.tile(s.corner.0 + x, s.corner.1), WALL);
            }
        }
    }

    /// On a full-sized map each realm's Abyss is one great pocket in three stages: arenas
    /// for the stage bosses, whose gates open the way on, elites standing guard, and a way
    /// through from the entrance hall to the throne.
    #[test]
    fn the_abyss_is_one_long_dungeon() {
        let mut a = Terrain::generate(42, 960, &crate::content::Content::shipped().pois);
        for k in 0..REALMS {
            a.carve(ABYSS + k, 5 + k as u64);
            let p = &a.pockets[ABYSS + k];
            assert!(p.size.0 >= 160 && p.size.1 >= 160, "{:?}", p.size);
            assert_eq!((p.stages.len(), p.gates.len(), p.elites.len()), (3, 2, 12));
            assert!(p.homes.len() >= 3 * 50 + 2 && p.homes.iter().all(|&h| !blocked(a.at(h)) && a.pocket_at(h) == Some(ABYSS + k)));
            assert!(a.pocket_at(p.entrance) == Some(ABYSS + k) && a.pocket_at(p.boss) == Some(ABYSS + k));
        }
        // Shut, the gates bar the way; open, it goes through to the throne.
        let p = &a.pockets[ABYSS];
        let (x0, y0, ..) = p.gates[0];
        assert_eq!(a.tile(x0, y0), WALL);
        for g in 0..2 {
            a.set_gate(ABYSS, g, true);
        }
        walks_through(&a, &a.pockets[ABYSS]);
        // The first ordinary slot sits clear of the last Abyss.
        let (q, last) = (&a.pockets[REALMS], &a.pockets[REALMS - 1]);
        assert!(q.corner.1 >= last.corner.1 + last.size.1 + ISOLATION, "{:?} {:?}", q.corner, (last.corner, last.size));
        assert_eq!(a.pocket_at(q.entrance), Some(REALMS));
    }

    /// EDIT-008: the Abyss takes a layout over its whole slot. `corner` is the slot's corner,
    /// the gates stay as generated whatever is painted on them, every stage boss must stay
    /// reachable (gates counted open), and spawn edits reach all of its homes.
    #[test]
    fn the_abyss_takes_a_layout_but_keeps_its_gates_and_stage_bosses() {
        use crate::layout::{Anchor, At, Edit, Overlay};
        let mut a = Terrain::generate(42, 960, &[]);
        a.carve(ABYSS, 5);
        let base = a.layout_base(ABYSS).expect("the Abyss has a base");
        let p = a.pockets[ABYSS].clone();
        assert_eq!((base.w, base.h, base.origin), (p.size.0, p.size.1, (0, 0)));
        assert_eq!((base.gates.len(), base.must_reach.len()), (2, 2), "two gates, two stage bosses before the throne");
        let o = |edits: Vec<Edit>| Overlay { dungeon: "abyss".into(), edits };
        let at = |from, x, y| At { from, x, y };
        // Floor painted over the whole of a gate: the gate is still shut rock.
        let (gx0, gy0, gx1, gy1) = base.gates[0];
        let over_gate = Edit::Tile { at: at(Anchor::Corner, gx0 - 1, gy0 - 1), w: (gx1 - gx0 + 3) as u8, h: (gy1 - gy0 + 3) as u8, kind: FLOOR };
        let laid = o(vec![over_gate.clone(), Edit::Prop { at: at(Anchor::Corner, gx0, gy0), sprite: "skull".into(), block: true }]).apply(&base).expect("a gate painted over is fine");
        assert!((gy0..=gy1).all(|y| (gx0..=gx1).all(|x| laid.tiles[(y * base.w + x) as usize] == WALL)), "the gate stays shut");
        assert!(laid.props.is_empty() && laid.solid.is_empty(), "nothing stands in a gate");
        // A wall all round stage 1's boss: refused (the throne is still reachable round it?
        // no matter: a stage boss must be).
        let j = base.must_reach[0];
        let (bx, by) = base.homes[j];
        let ring: Vec<Edit> = (-3..=3).flat_map(|d| [(d, -3), (d, 3), (-3, d), (3, d)]).map(|(dx, dy)| Edit::Tile { at: at(Anchor::Home(j as u8), dx, dy), w: 1, h: 1, kind: WALL }).collect();
        let why = o(ring).apply(&base).unwrap_err();
        assert!(why.contains("cannot be reached"), "{why}");
        // A spawn far past the old 12: home 100 moves; `corner` counts from the slot's corner.
        let laid = o(vec![Edit::Spawn { home: 100, at: at(Anchor::Entrance, 1, 0) }, Edit::Tile { at: at(Anchor::Corner, base.entrance.0 + 2, base.entrance.1), w: 1, h: 1, kind: RUBBLE }]).apply(&base).unwrap();
        assert_eq!(laid.homes[100], (base.entrance.0 + 1, base.entrance.1));
        assert_eq!(laid.tiles[(base.entrance.1 * base.w + base.entrance.0 + 2) as usize], RUBBLE);
        // Laid in the map (as the server and the client do), with the gate opened afterwards.
        a.set_gate(ABYSS, 0, true);
        a.relay(ABYSS, 5, crate::dens::PIT, &o(vec![over_gate])).unwrap();
        assert_eq!(a.tile(p.corner.0 + gx0, p.corner.1 + gy0), WALL, "laid afresh: shut until reopened");
        assert_eq!(a.pockets[ABYSS].stages, p.stages);
        assert_eq!(a.pockets[ABYSS].gates, p.gates);
    }

    /// Three realms, each an island of its own with sea between, rings and regions measured
    /// from its own middle; Pocket Dim off the first one's corner.
    impl Terrain {
        /// The whole map as one array, as it was stored before stage C1: for comparing maps.
        fn dense(&self) -> Vec<u8> {
            (0..self.side * self.side).map(|i| self.tile(i % self.side, i / self.side)).collect()
        }
    }

    /// Every tile of the whole map, folded into one number, after carving dungeons of every
    /// style and opening a gate: pins that the per-place storage (ARCHITECTURE-SPEC.md 4b, stage
    /// C1) reads exactly what the one shared array did.
    fn map_print(t: &Terrain) -> u64 {
        let mut h = 0xCBF2_9CE4_8422_2325u64;
        for y in -2..t.side + 2 {
            for x in -2..t.side + 2 {
                h = (h ^ t.tile(x, y) as u64).wrapping_mul(0x100_0000_01B3);
            }
        }
        h
    }

    fn print_world(seed: u64, island: i32) -> u64 {
        let mut t = Terrain::generate(seed, island, &[]);
        for (i, slot) in (REALMS..t.hideout_slot()).step_by(3).enumerate() {
            t.carve_styled(slot, seed ^ i as u64, (i % 8) as u8);
        }
        t.carve_abyss(1, seed ^ 77);
        if !t.pockets[1].gates.is_empty() {
            t.set_gate(1, 0, true);
        }
        map_print(&t)
    }

    #[test]
    fn waystones_stand_on_road_plazas_in_their_rings_with_their_own_names() {
        // A full-sized island: a few in every ring from the second, more further out.
        let pois = crate::content::Content::shipped().pois;
        let isl = Terrain::island(41, 900, &pois);
        let n = isl.waystones.len();
        assert!((45..=MAX_WAYSTONES).contains(&n), "{n} waystones");
        let mid = 900 / 2;
        for w in &isl.waystones {
            assert!((2..=RINGS as u8).contains(&w.ring));
            assert_eq!(isl.tiles[(w.at.1 * 900 + w.at.0) as usize], ROAD, "{w:?} stands on its plaza");
            let d = tiles((((w.at.0 - mid).pow(2) + (w.at.1 - mid).pow(2)) as u32).isqrt() as i32);
            assert!(d >= ring_start(900, w.ring as i32) && d < ring_start(900, w.ring as i32 + 1), "{w:?} in its ring");
        }
        let mut names: Vec<u8> = isl.waystones.iter().map(|w| w.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), n, "no two share a name");
        assert!(isl.waystones.iter().filter(|w| w.ring == 20).count() > isl.waystones.iter().filter(|w| w.ring == 2).count());
        // The same seed gives the same stones (client and server never send them).
        assert_eq!(Terrain::island(41, 900, &pois).waystones, isl.waystones);
        // Installed, each realm keeps its own, moved into its square, still on road.
        let t = Terrain::generate(7, 200, &pois);
        for k in 0..REALMS {
            assert!(t.realm_waystones(k).count() >= 1, "realm {k}");
            for w in t.realm_waystones(k) {
                assert_eq!(t.realm_of_tile(w.at.0, w.at.1), Some(k));
                assert_eq!(t.tile(w.at.0, w.at.1), ROAD);
                assert!(!blocked(t.at(w.landing())));
            }
        }
    }

    /// Protocol 132 (DUNG-001): a dungeon slot is 64 tiles square with the generated 40-tile
    /// map `DEN_AT` in from its corner, exactly as generated, and rock all round it; the Abyss
    /// keeps its size and the hideout its room at the slot's corner.
    #[test]
    fn dungeon_slots_keep_their_generated_maps_in_the_middle() {
        let mut t = Terrain::generate(7, 200, &[]);
        assert_eq!(t.pockets[0].size, (ABYSS_W, abyss_h(t.abyss_rows)));
        for style in 0..8u8 {
            let slot = REALMS + 1 + style as usize;
            t.carve_styled(slot, 1234, style);
            let p = &t.pockets[slot];
            assert_eq!(p.size, (POCKET, POCKET));
            let (px, py) = p.corner;
            let Some(l) = crate::dens::layout(style, 1234 ^ slot as u64) else { continue };
            for y in 0..POCKET {
                for x in 0..POCKET {
                    let (dx, dy) = (x - DEN_AT, y - DEN_AT);
                    let want = if (0..DEN_SIDE).contains(&dx) && (0..DEN_SIDE).contains(&dy) { l.tiles[(dy * DEN_SIDE + dx) as usize] } else { WALL };
                    assert_eq!(t.tile(px + x, py + y), want, "style {style} at {x},{y}");
                }
            }
            assert_eq!(p.entrance, V2::new(tiles(px + DEN_AT + l.entrance.0) + ONE / 2, tiles(py + DEN_AT + l.entrance.1) + ONE / 2));
        }
        let h = t.hideout_slot();
        let (px, py) = t.pockets[h].corner;
        assert_eq!(t.tile(px + crate::town::HIDEOUT_DOOR.0, py + crate::town::HIDEOUT_DOOR.1), crate::town::hideout_tile(crate::town::HIDEOUT_DOOR.0, crate::town::HIDEOUT_DOOR.1));
        assert_eq!(t.tile(px + DEN_SIDE + 5, py + 5), WALL, "nothing but rock past the hideout's room");
    }

    /// Protocol 132: the slots grew but a world has as many as before, and its Abyss the same
    /// rows (counts taken on main 8fccfc9 for these island sizes).
    #[test]
    fn slot_count_and_abyss_rows_are_what_they_were_before_slots_grew() {
        for (island, slots, rows) in [(160, 26, 1), (320, 35, 2), (960, 95, 4), (1920, 230, 4), (2240, 275, 4), (4960, 656, 4)] {
            let strip = SQUARE_COLUMNS * (island + REALM_GAP) - REALM_GAP;
            let plan = crate::dungeon::slot_plan(strip);
            assert_eq!((REALMS as i32 + plan.ordinary, plan.abyss_rows), (slots, rows), "island {island}");
            // Every slot fits in the strip, the Abyss's blocks first.
            let cells = plan.columns * plan.abyss_rows * REALMS as i32 + plan.ordinary;
            assert!(cells <= plan.columns * (plan.side / POCKET_PITCH), "island {island}");
        }
        let t = Terrain::generate(7, 320, &[]);
        assert_eq!(t.pockets.len(), 35);
        for s in 0..t.pockets.len() {
            let (x, y) = t.pockets[s].corner;
            let (w, h) = t.pockets[s].size;
            assert!(x + w <= t.side && y + h <= t.side, "slot {s} inside the map");
            assert_eq!(t.pocket_at(V2::new(tiles(x + w / 2), tiles(y + h / 2))), Some(s));
        }
    }

    #[test]
    fn each_place_keeps_its_own_tiles_and_reads_as_the_one_map_did() {
        // Prints taken from the single shared array just before stage C1 (2026-12-14), and
        // taken again when realms grew to twenty rings (stage D2) and when the Wilderness Ditch
        // went and the waystones came (same day): the ground changed, the storage did not.
        // Retaken for protocol 136 (DUNG-007): `pit` varies by seed and styles 6-7 (`stronghold`,
        // `bastion`) exist, where 6-7 fell back to the old cave before. With styles 0-4 only, the
        // old and new generators print the same (0x5018_791d_4ecc_b48f, 0xabc2_d69d_78ef_243c),
        // so nothing else moved. Before: 0xe182_3969_e407_0c19 and 0x0498_2079_9428_fd39.
        assert_eq!(print_world(7, 200), 0x17a2_d797_384c_0df5);
        assert_eq!(print_world(99, 320), 0x536c_47b3_46ed_1e7f);
        // (Protocol 132: dungeon slots grew to 64 tiles with the 40-tile generated maps in
        // their middle, in as many columns as hold the same number of slots, so the strip and
        // the map grew; the prints above were retaken then, see
        // `dungeon_slots_keep_their_generated_maps_in_the_middle` and `slot_count_and_abyss_*`.)
        // Nothing is stored for the sea between the squares or the rock between the slots.
        let t = Terrain::generate(7, 200, &[]);
        let stored: usize = t.realm_grids.iter().chain([&t.lobby_grid]).chain(&t.pocket_grids).map(|g| g.tiles.len()).sum();
        assert!(stored < (t.side * t.side) as usize / 2, "{stored} of {}", t.side * t.side);
    }

    #[test]
    fn three_realms_side_by_side() {
        let a = Terrain::generate(3, 300, &crate::content::Content::shipped().pois);
        for k in 0..REALMS {
            let c = a.realm_center(k);
            assert_eq!(a.realm_of(c), Some(k));
            assert_eq!(a.ring(c), 0);
            assert!(matches!(a.at(c), GLADE | ROAD));
            assert!(a.ring(V2::new(c.x + tiles(100), c.y)) > 0);
        }
        assert_eq!(a.realm_of(a.lobby()), None);
        assert_eq!((a.space_at(a.realm_center(1)), a.space_at(a.lobby())), (Space::Realm(1), Space::PocketDim));
        assert!(a.lairs.iter().any(|l| l.realm == 2) && a.pois.iter().any(|p| p.realm == 1));
        // Between two realms is open sea.
        let gap = a.island + REALM_GAP / 2;
        assert!((0..a.island).all(|y| a.tile(gap, y) == OCEAN));
    }

    #[test]
    fn a_realm_is_rebuilt_from_a_new_seed() {
        let pois = crate::content::Content::shipped().pois;
        let mut a = Terrain::generate(7, 200, &pois);
        let before = a.dense();
        let (lairs0, pois0) = (a.lairs.iter().filter(|l| l.realm == 0).count(), a.pois.iter().filter(|p| p.realm == 0).count());
        a.install(1, Terrain::island(realm_seed_n(7, 1, 1), 200, &pois));
        assert_eq!(a.realm_seeds[1], realm_seed_n(7, 1, 1));
        // Only realm 1's square changed; realm 0 kept its lairs and sites.
        let (ox, oy) = realm_origin(200, 1);
        let changed: Vec<usize> = { let now = a.dense(); (0..now.len()).filter(|&i| now[i] != before[i]).collect::<Vec<usize>>() }.into_iter().collect();
        assert!(!changed.is_empty());
        assert!(changed.iter().all(|&i| a.realm_of_tile(i as i32 % a.side, i as i32 / a.side) == Some(1)));
        assert!(ox > 0 && oy == 0);
        assert_eq!((a.lairs.iter().filter(|l| l.realm == 0).count(), a.pois.iter().filter(|p| p.realm == 0).count()), (lairs0, pois0));
        // The same seeds make the same map, however it was come by.
        let b = Terrain::generate_with(7, a.realm_seeds, 200, &pois);
        assert_eq!(a.dense(), b.dense());
        assert_eq!(a.zones, b.zones);
    }

    #[test]
    fn a_seed_is_a_world_and_different_seeds_differ() {
        let (a, b, c) = (Terrain::generate(7, 200, &crate::content::Content::shipped().pois), Terrain::generate(7, 200, &crate::content::Content::shipped().pois), Terrain::generate(8, 200, &crate::content::Content::shipped().pois));
        assert_eq!(a.dense(), b.dense());
        assert_ne!(a.dense(), c.dense());
        // The lobby and the landing glade are where they should be, and the edge is sea.
        assert_eq!(a.at(a.lobby()), MARBLE);
        assert!(a.in_lobby(a.portal()) && !blocked(a.at(a.portal())));
        for (dx, dy) in [(0, 15), (15, 0), (11, 11)] {
            // Open sea all round the lobby: no coast can touch it.
            assert_eq!(a.tile((a.lobby().x >> FX_SHIFT) + dx + 2, (a.lobby().y >> FX_SHIFT) + dy + 2), OCEAN);
        }
        assert!(matches!(a.at(a.realm()), GLADE | ROAD), "roads meet in the landing glade");
        // Points of interest stand on the map, joined by road; no red ditch since the Wilderness went.
        let defs = crate::content::Content::shipped().pois;
        assert!(a.pois.len() >= 6);
        for s in &a.pois {
            assert!(a.poi_at(s.center(&defs), &defs).is_some());
        }
        assert!(a.dense().iter().filter(|&&t| t == ROAD).count() > 200);
        let east = |r: Fx| V2::new(a.realm().x + r, a.realm().y);
        assert!(!a.dense().contains(&DITCH));
        assert_eq!((a.ring(a.realm()), a.ring(east(a.scorch + ONE))), (0, OUTER_RING as u8));
        assert_eq!(a.tile(100, 0), OCEAN);
        // Carving a slot again from another seed gives another cave, and the same seed the same.
        let mut d = Terrain::generate(7, 200, &crate::content::Content::shipped().pois);
        d.carve(0, 99);
        assert_ne!(d.dense(), a.dense());
        d.carve(0, 7);
        assert_eq!(d.dense(), a.dense());
        assert_eq!((a.seen(a.island + 10, 10, Space::Realm(0)), a.seen(5, 5, Space::Pocket(0))), (OCEAN, WALL));
        // Pocket Dim is an instance of its own: nothing of any realm is seen from it, and it
        // is seen from none of them.
        let l = a.lobby();
        assert_eq!(a.space_at(l), Space::PocketDim);
        let (lx, ly) = (l.x >> FX_SHIFT, l.y >> FX_SHIFT);
        assert_eq!(a.seen(lx, ly, Space::PocketDim), MARBLE);
        assert!((0..REALMS).all(|k| a.seen(lx, ly, Space::Realm(k)) == OCEAN));
        assert!((0..a.island).all(|y| (0..a.island).all(|x| a.seen(x, y, Space::PocketDim) == OCEAN)));
        // Every instance slot has a floor to arrive on, a boss chamber, and a way between them.
        assert!(!a.pockets.is_empty());
        for (i, p) in a.pockets[..a.hideout_slot()].iter().enumerate() {
            assert_eq!((a.at(p.entrance), a.at(p.boss)), (FLOOR, FLOOR));
            assert!((i < REALMS || p.homes.len() == MINIONS) && p.homes.iter().all(|&h| !blocked(a.at(h))));
            assert_eq!(a.pocket_at(p.entrance), Some(i));
            assert_eq!(a.pocket_at(p.boss), Some(i));
            assert_eq!(a.pocket_at(V2::new(tiles(p.corner.0), tiles(p.corner.1))), Some(i));
            walks_through(&a, p);
        }
        // The hideout: a room you arrive in, six chests you can walk up to, never carved over.
        let h = &a.pockets[a.hideout_slot()];
        assert!(!blocked(a.at(h.entrance)) && a.in_hideout(h.entrance) && !a.in_hideout(a.lobby()));
        for k in 0..crate::town::VAULT_CHESTS {
            let mut at = h.entrance;
            for _ in 0..600 {
                at = move_step(at, Some(at.angle_to(a.chest(k))), ONE / 4, &a);
            }
            assert_eq!(a.station_near(at), Some(crate::town::Station::Chest(k as u8)));
        }
        let mut e = Terrain::generate(7, 200, &crate::content::Content::shipped().pois);
        e.carve(a.hideout_slot(), 1234);
        assert_eq!(e.dense(), a.dense(), "a dungeon never opens in the hideout");
        let l = a.lobby();
        assert_eq!(a.station_near(crate::town::station_at(l, crate::town::EXCHANGE)), Some(crate::town::Station::Exchange));
        assert_eq!(a.station_near(crate::town::station_at(l, crate::town::HIDEOUT_PORTAL)), Some(crate::town::Station::HideoutPortal));
        assert_eq!(a.station_near(l), None);
        // An instance is a place of its own: farther from every other slot and from the realm,
        // on one axis or the other, than anything is ever replicated.
        assert!(a.pockets.len() >= 2 * a.columns as usize);
        let apart = |(ax, ay): (i32, i32), (bx, by): (i32, i32)| (ax - bx).abs().max((ay - by).abs()) - POCKET;
        for (i, p) in a.pockets.iter().enumerate() {
            assert_eq!(a.pocket_at(p.entrance), Some(i));
            assert!(p.corner.0 - a.island > crate::dungeon::VIEW_REACH);
            assert!(a.pockets.iter().enumerate().all(|(j, q)| i == j || apart(p.corner, q.corner) > crate::dungeon::VIEW_REACH));
        }
        // Every direction from the middle is land as far as camps reach.
        for k in 0..64u32 {
            let p = a.realm().step((k * 1024) as u16, camp_reach(200) as i64 + tiles(4) as i64);
            assert_ne!(a.at(p), OCEAN, "camps must stand on land");
        }
        let names: std::collections::HashSet<String> = (0..400u64).map(realm_name).collect();
        assert!(names.len() > REALM_NAMES.len() * 3 / 4, "the seed picks from the whole list");
        assert!(REALM_NAMES.iter().all(|n| !n.is_empty()));
    }

    #[test]
    fn the_sea_cannot_be_walked_into_and_shallows_slow() {
        let t = Terrain::generate(7, 200, &crate::content::Content::shipped().pois);
        // Walk west off the lobby: the character stops at the edge of the marble.
        let mut p = t.lobby();
        for _ in 0..400 {
            p = move_step(p, Some(HALF), ONE / 5, &t);
        }
        assert_eq!(t.at(p), MARBLE);
        assert!(t.lobby().x - p.x >= LOBBY_RADIUS - ONE);
    }

    /// Austin: characters go 18% faster on a road (Austin found 1.5x too fast) (monsters don't: `move_step`).
    #[test]
    fn roads_are_faster_for_characters() {
        let a = Terrain::generate(7, 200, &crate::content::Content::shipped().pois);
        let (side, mut road) = (a.island, None);
        'find: for y in 0..side {
            for x in 0..side - 4 {
                if (x..x + 4).all(|xx| a.at(V2::new(tiles(xx) + ONE / 2, tiles(y) + ONE / 2)) == ROAD) {
                    road = Some(V2::new(tiles(x) + ONE / 2, tiles(y) + ONE / 2));
                    break 'find;
                }
            }
        }
        let p = road.expect("a road");
        let speed = ONE / 10;
        let (fast, slow) = (walk_step(p, Some(0), speed, &a).dist2(p), move_step(p, Some(0), speed, &a).dist2(p));
        assert!((fast * 10000 - slow * 13924).abs() <= slow * 200, "{fast} vs {slow}");
    }

    /// Every dungeon style carved into a real map can be walked from the entrance to the
    /// boss, and the bigger lairs still fit in every ring of a full-sized realm.
    /// Layout overlays (EDIT-002) on real generated dungeons of every style: none, or an
    /// empty one, leaves the map exactly as generated; one that keeps the map working applies
    /// on every seed; one that blocks the way in is refused whole and the plain map stays.
    #[test]
    fn layout_overlays_apply_whole_or_not_at_all() {
        use crate::layout::{Anchor, At, Edit, Overlay};
        let mut t = Terrain::generate(7, 1920, &[]);
        let slot = REALMS + 1;
        let at = |from, x, y| At { from, x, y };
        let empty = Overlay { dungeon: "x".into(), edits: Vec::new() };
        let dress = Overlay {
            dungeon: "x".into(),
            edits: vec![
                Edit::Tile { at: at(Anchor::Entrance, -1, -1), w: 3, h: 3, kind: RUBBLE },
                Edit::Bare { at: at(Anchor::Boss, -3, -3), w: 7, h: 7 },
                Edit::Prop { at: at(Anchor::Entrance, 0, -1), sprite: "skull".into(), block: false },
                Edit::Spawn { home: 0, at: at(Anchor::Home(1), 0, 0) },
            ],
        };
        let block = Overlay { dungeon: "x".into(), edits: vec![Edit::Tile { at: at(Anchor::Entrance, 0, 0), w: 1, h: 1, kind: WALL }] };
        // The slot as it stands: its tiles and places (the rest of the map is never touched:
        // every write goes through the slot's own grid), and the overlay's scenery.
        let state = |t: &Terrain| {
            let p = &t.pockets[slot];
            (t.layout_base(slot).unwrap(), p.props.clone(), p.bare.clone(), p.homes.clone())
        };
        let outside = |t: &Terrain| (t.tile(t.pockets[slot].corner.0 - 1, t.pockets[slot].corner.1 + 3), t.tile(t.pockets[slot].corner.0 + POCKET, t.pockets[slot].corner.1 + 3));
        let around = outside(&{
            let mut u = t.clone();
            u.carve_styled(slot, 0, 0);
            u
        });
        for style in 0..crate::dens::STYLES as u8 {
            for seed in 0..8 {
                t.carve_styled(slot, seed, style);
                let plain = state(&t);
                for o in [None, Some(&empty)] {
                    assert!(t.carve_with(slot, seed, style, o));
                    assert_eq!(state(&t), plain, "style {style} seed {seed}");
                }
                assert!(!t.carve_with(slot, seed, style, Some(&block)), "style {style} seed {seed}: a walled entrance is refused");
                assert_eq!(state(&t), plain);
                assert!(t.carve_with(slot, seed, style, Some(&dress)), "style {style} seed {seed}");
                let p = t.pockets[slot].clone();
                let (ex, ey) = (p.entrance.x >> FX_SHIFT, p.entrance.y >> FX_SHIFT);
                assert_eq!(t.tile(ex, ey), RUBBLE);
                assert_eq!(p.props, vec![(ex, ey - 1, "skull".to_string())]);
                assert_eq!(p.homes[0], plain.3[1]);
                assert_eq!(p.bare.len(), 1);
                assert_eq!(outside(&t), around, "nothing outside the slot changes");
                walks_through(&t, &p);
            }
        }
    }

    #[test]
    fn styled_dungeons_walk_through_and_lairs_fit() {
        let mut a = Terrain::generate(42, 1920, &crate::content::Content::shipped().pois);
        let slot = REALMS + 1;
        for style in 1..crate::dens::STYLES as u8 {
            for seed in 0..6 {
                a.carve_styled(slot, seed, style);
                let p = a.pockets[slot].clone();
                assert_eq!(p.style, style);
                walks_through(&a, &p);
            }
        }
        for k in 0..REALMS as u8 {
            let n = a.lairs.iter().filter(|l| l.realm == k).count();
            assert!(n >= 60, "realm {k} has only {n} lairs");
            for ring in 1..=RINGS as u8 {
                let n = a.lairs.iter().filter(|l| l.realm == k && l.ring == ring).count();
                // The first ring is narrow beside the glade: a lair or more; the rest, several.
                assert!(n >= if ring == 1 { 1 } else { 2 + ring as usize }, "realm {k} ring {ring}: {n} lairs");
            }
        }
    }
}
