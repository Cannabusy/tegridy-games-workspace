//! Drawing the world: the ground under a turning camera, then characters, creatures, loot,
//! portals, bullets and effects.

/// An enemy's status mark was drawn on screen (headless `--shot-on-mark`, UX-102).
pub static ENEMY_MARK_DRAWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Where (x, y on the canvas) and which shown bits, packed: x << 48 | y << 32 | bits.
pub static ENEMY_MARK_AT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Headless `--fixture marks+S,S`: statuses added to an enemy that already shows a live mark,
/// to check the icon row with several at once (shown bits; never sent).
pub static EXTRA_MARKS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// A nameplate was moved up this run (headless `--shot-on-nudge`, REV-059).
pub static PLATE_NUDGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

thread_local! {
    /// Enemy nameplates placed this frame (x, y, w, h), so close enemies' names don't stack
    /// (REV-059): a name that would cover one moves up a line.
    static PLATES: std::cell::RefCell<Vec<(i32, i32, i32, i32)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// How many statuses at once that enemy must show (`--shot-on-marks N`).
pub static MARKS_WANTED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

use crate::props::Portal;
use crate::assets::*;
use crate::game::{Ent, Game};
use lw_draw::atlas::At;
use lw_draw::gfx::{Canvas, Ground, Look, WallLook};
use lw_protocol::{EntityRec, MONSTER_BIT, VF_HEAL, VF_HOSTILE};
use lw_shared::content::{ATTACK, DIE};
use lw_shared::dungeon;
use lw_shared::fx::ONE;
use lw_shared::shot::Shape;

/// The character hit circle, in tiles (kernel `CHAR_RADIUS`).
/// The realm grid with its solid place props drawn as ground (EDIT-010): (origin, solid props,
/// the grid it was made from, the patched grid).
#[allow(clippy::type_complexity)]
static REALM_PATCHED: std::sync::Mutex<Option<((i32, i32), Vec<(i32, i32, u8)>, Vec<u8>, Vec<u8>)>> = std::sync::Mutex::new(None);

const HIT_RADIUS: f32 = lw_shared::class::CHAR_HIT_TILES;

/// How tall walls stand, in tiles.
pub const WALL_HEIGHT: f32 = 0.65;


/// The camera: where it looks, how far it is turned, and the part of the canvas it draws to.
pub struct View {
    pub cx: f32,
    pub cy: f32,
    pub tile: f32,
    /// Size of the world's part of the canvas, and the screen point the camera looks at.
    pub w: f32,
    pub h: f32,
    /// The camera's turn, as a binary angle and as its cosine and sine.
    pub angle: u16,
    pub cos: f32,
    pub sin: f32,
}

impl View {
    pub fn new(cx: f32, cy: f32, tile: f32, w: f32, h: f32, angle: u16) -> View {
        let a = angle as f32 / 65536.0 * std::f32::consts::TAU;
        View { cx, cy, tile, w, h, angle, cos: a.cos(), sin: a.sin() }
    }

    /// World (tiles) to screen (pixels).
    #[inline]
    pub fn at(&self, x: f32, y: f32) -> (f32, f32) {
        let (dx, dy) = (x - self.cx, y - self.cy);
        (self.w * 0.5 + (dx * self.cos + dy * self.sin) * self.tile, self.h * 0.5 + (-dx * self.sin + dy * self.cos) * self.tile)
    }

    /// Screen (pixels) to world (tiles): `at` undone.
    #[inline]
    pub fn world(&self, sx: f32, sy: f32) -> (f32, f32) {
        let (u, v) = ((sx - self.w * 0.5) / self.tile, (sy - self.h * 0.5) / self.tile);
        (self.cx + u * self.cos - v * self.sin, self.cy + u * self.sin + v * self.cos)
    }

    /// Can something at this world point be on screen? A circle test, so it holds at any turn.
    #[inline]
    pub fn sees(&self, x: f32, y: f32) -> bool {
        (x - self.cx).hypot(y - self.cy) < self.w.hypot(self.h) * 0.5 / self.tile + 3.0
    }
}

/// Darkness (`status::DARKNESS`): everything further than a few tiles from the character goes
/// black, with a dimmer band at the edge. Drawn over the world and under the HUD.
/// With reduced screen effects (Settings): Drunk does not sway the view and Hallucinating does
/// not swap what enemies look like. Both still show their chip. Set every frame by `main`.
pub static REDUCE_FX: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn darkness(c: &mut Canvas, view: &View, x: f32, y: f32, blind: bool) {
    let (px, py) = view.at(x, y);
    let (clear, dim) = if blind { (view.tile * 1.5, view.tile * 2.2) } else { (view.tile * 3.0, view.tile * 4.2) };
    let (w, h) = (view.w as i32, view.h as i32);
    const BAND: i32 = 3;
    let mut row = 0;
    while row < h {
        let dy = row as f32 + BAND as f32 * 0.5 - py;
        // Half-width of each circle on this row (0 when the row misses it).
        let half = |r: f32| if dy.abs() < r { (r * r - dy * dy).sqrt() } else { 0.0 };
        let (a, b) = (half(clear), half(dim));
        let (l2, l1, r1, r2) = ((px - b) as i32, (px - a) as i32, (px + a) as i32, (px + b) as i32);
        let mut span = |from: i32, to: i32, alpha: u32| {
            let (from, to) = (from.clamp(0, w), to.clamp(0, w));
            if to > from {
                c.shade(from, row, to - from, BAND, 0x05060A, alpha);
            }
        };
        span(0, l2, 245);
        span(l2, l1, 150);
        span(r1, r2, 150);
        span(r2, w, 245);
        row += BAND;
    }
}

enum Draw<'a> {
    /// A piece of scenery (`decor.rs`).
    Decor(usize),
    Me,
    Char(&'a Ent, u16),
    Monster(&'a Ent, u16),
    /// Something a character left standing (`lw_shared::device`).
    Device(&'a Ent, u16),
    Corpse(usize),
    Bag(usize),
    Vfx(usize),
    /// A pet, by its owner's id; the Pet Sitter; her incubator.
    Pet(u16),
    Incubator,
    /// A crafting station in the hideout (`STATIONS`: the forge's anvil).
    Station(u8),
    /// A training dummy in the hideout (`lw_shared::dummy::SPOTS`).
    Dummy(usize),
    /// An ore vein or a fishing spot (`lw_shared::gather`).
    Node(lw_shared::gather::Node),
    /// Waystone i of the realm you are in.
    Waystone(u8),
    /// The Ascendant in Pocket Dim (prestige).
    Ascendant,
    /// The Wayfinder in Pocket Dim (daily missions).
    Wayfinder,
    /// The Fatekeeper in Pocket Dim.
    Insurance,
    /// A Pocket Dim building: the hideout entrance, the Market, the Shop (`trade::lobby_places`).
    Lobby(u8),
    /// A bullet in flight: its volley and its index in it.
    Bullet(usize, u8),
}

/// How far from the shooter's middle the weapon's tip is, in tiles, for a shot going in screen
/// direction (dx, dy): 0.55 to the side, less up or down the screen, where a weapon aimed at or
/// away from the camera is foreshortened. Bullets first show there and the muzzle flash is
/// there; nearer in they would be drawn on the shooter's body.
/// Players' shots fly at chest height, where the weapon is held: this far above the body's
/// middle on screen, in tiles. They are still sorted (and hit) by where they are on the ground.
const CHEST: f32 = 0.32;

fn muzzle(dx: f32, dy: f32) -> f32 {
    1.0 / ((dx / 0.55).powi(2) + (dy / 0.25).powi(2)).sqrt().max(0.01)
}

/// Which bag a loot bag is drawn as: the colour of the best thing inside (`item::bag_color`).
pub fn bag_kind(items: &[lw_shared::item::Gear]) -> usize {
    lw_shared::item::bag_color(items) as usize
}

/// A portal: its themed art (opening if it has just opened), or with no art, turning rings
/// in its colour and a bright heart. Returns where its name goes (screen y).
fn portal(c: &mut Canvas, art: &Art, v: &View, x: f32, y: f32, kind: Portal, color: u32, now: f64, opened: Option<f64>) -> f32 {
    let (sx, sy) = v.at(x, y);
    let label = sy - (art.props.portal_rise(kind) + 0.35) * v.tile;
    if art.props.portal(c, sx, sy, v.tile, kind, now, opened) {
        return label;
    }
    let r = 0.9 * v.tile;
    c.disc(sx, sy, r, 0x05080C, 150);
    for k in 0..3 {
        let pulse = ((now * 2.0 + k as f64 * 0.33).fract()) as f32;
        c.ring(sx, sy, r * (1.0 - pulse * 0.8), 3.0, color, (230.0 * (1.0 - pulse)) as u32);
    }
    c.ring(sx, sy, r, 3.0, color, 256);
    c.disc(sx, sy, r * 0.22, 0xFFFFFF, 200);
    sy - 2.2 * v.tile
}

pub fn world(c: &mut Canvas, art: &Art, g: &Game, v: &View, now: f64, alpha: f64, player_alpha: u32, hit_ring: bool, pet_alpha: u32, shot_alpha: u32, bars: u8) {
    let past = g.past_tick(now);
    let present = g.present_tick(alpha);

    let (bounds, outside) = g.map.bounds(g.space());
    let (tiles, side, origin) = g.map.grid_for(g.space()).map_or((&[][..], 0, (0, 0)), |gr| (&gr.tiles[..], gr.w, (gr.x0, gr.y0)));
    // Blocking props (EDIT-007) stand on rock in the map: draw the ground they stand on
    // instead, and the prop over it.
    let patched: Vec<u8>;
    let solid = match g.inside() {
        Some(slot) => &g.map.pockets[slot].solid,
        // Out in a realm, solid props in its places (EDIT-010).
        None => &g.place_decor.solid,
    };
    // A realm's grid is millions of tiles: its patched copy is kept until the map or the
    // solid props change (a compare is far cheaper than a copy every frame).
    let cache;
    let tiles = match Some(solid).filter(|s| !s.is_empty() && side > 0) {
        Some(solid) if g.inside().is_none() => {
            cache = {
                let mut cache = REALM_PATCHED.lock().unwrap_or_else(|e| e.into_inner());
                let fresh = cache.as_ref().is_some_and(|(o, sd, src, _)| *o == origin && sd == solid && src[..] == *tiles);
                if !fresh {
                    let mut t = tiles.to_vec();
                    for &(x, y, k) in solid {
                        let (gx, gy) = (x - origin.0, y - origin.1);
                        if gx >= 0 && gy >= 0 && gx < side && ((gy * side + gx) as usize) < t.len() {
                            t[(gy * side + gx) as usize] = k;
                        }
                    }
                    *cache = Some((origin, solid.clone(), tiles.to_vec(), t));
                }
                cache
            };
            cache.as_ref().map_or(tiles, |c| &c.3[..])
        }
        Some(solid) => {
            let mut t = tiles.to_vec();
            for &(x, y, k) in solid {
                let (gx, gy) = (x - origin.0, y - origin.1);
                if gx < 0 || gy < 0 || gx >= side || (gy * side + gx) as usize >= t.len() {
                    continue;
                }
                t[(gy * side + gx) as usize] = k;
            }
            patched = t;
            &patched[..]
        }
        None => tiles,
    };
    let ground = Ground { tiles, side, origin, texels: &art.texels, warp: &art.warp, drift: (now * 3.0) as i32, bounds, outside };
    c.ground(&ground, v.w as usize, v.cx, v.cy, v.cos, v.sin, v.tile, v.w * 0.5, v.h * 0.5);
    c.walls(&ground, &WallLook { side: &art.wall_side, height: WALL_HEIGHT }, v.w as usize, v.cx, v.cy, v.cos, v.sin, v.tile, v.w * 0.5, v.h * 0.5);

    // The way out of a dungeon, the realm portal, then healing rings on the ground.
    if let Some(slot) = g.inside() {
        let e = g.map.pockets[slot].entrance;
        let (x, y) = (e.x as f32 / ONE as f32, e.y as f32 / ONE as f32);
        let ly = portal(c, art, v, x, y, Portal::Exit, 0xFFC24A, now, None);
        let (sx, _) = v.at(x, y);
        art.tag(c, sx as i32, ly as i32, "Way out", 0xFFFFFF);
        // The way out that opens where the boss fell (not the Abyss's own at its entrance).
        for p in g.portals.iter().filter(|p| p.slot as usize == slot && (p.x - x).hypot(p.y - y) > 2.0 && v.sees(p.x, p.y)) {
            let ly = portal(c, art, v, p.x, p.y, Portal::Exit, 0xFFC24A, now, g.gates.opened(p));
            let (sx, _) = v.at(p.x, p.y);
            art.tag(c, sx as i32, ly as i32, "Way out", 0xFFFFFF);
        }
    }
    // One portal for each realm that is up, side by side: a new one opens as the others fill.
    for k in 0..lw_shared::terrain::REALMS {
        let gate = g.map.realm_portal(k);
        let gate = (gate.x as f32 / ONE as f32, gate.y as f32 / ONE as f32);
        if !v.sees(gate.0, gate.1) {
            continue;
        }
        let (sx, sy) = v.at(gate.0, gate.1);
        let since = g.gates.realm_closed_for(k, now);
        if k != 0 && g.realm_state(k)[0] & 1 == 0 {
            // An extra realm that has just shut: its rift closes, then nothing stands there.
            art.props.portal_closing(c, sx, sy, v.tile, Portal::Realm, since);
            continue;
        }
        let st = g.realm_state(k);
        // A collapsed realm has no portal: the dimension, and its way in, are gone for now.
        let (label, color, ly) = if st[0] & 2 != 0 || st[4] != 0 {
            art.props.portal_closing(c, sx, sy, v.tile, Portal::Realm, since);
            art.props.portal_closed(c, sx, sy, v.tile, now, since);
            (format!("{} - collapsed", g.realm_names[k]), 0x9A9A9A, sy - (art.props.portal_rise(Portal::Realm) + 0.35) * v.tile)
        } else {
            let ly = portal(c, art, v, gate.0, gate.1, Portal::Realm, 0x8FD8FF, now, g.gates.realm_opened(k));
            (format!("{}  {}/{}", g.realm_names[k], st[1], lw_protocol::REALM_CAP), 0xFFFFFF, ly)
        };
        art.tag(c, sx as i32, ly as i32, &label, color);
    }
    crate::trade::draw_world(c, art, g, v);
    crate::missions::draw_chest(c, art, g, v);
    for p in g.portals.iter().filter(|p| g.inside().is_none() && v.sees(p.x, p.y)) {
        let d = g.content.dungeon(p.dungeon);
        let kind = crate::gates::dungeon_kind(&g.content, p, None);
        let ly = portal(c, art, v, p.x, p.y, kind, d.color, now, g.gates.opened(p));
        let (sx, _) = v.at(p.x, p.y);
        // An Overgrown portal stands for good: no countdown on it.
        let (label, warn) = if d.overgrown() { (format!("{}  {}/{}", d.name, p.players, dungeon::cap(d)), false) } else { (format!("{}  {}s  {}/{}", d.name, p.secs, p.players, dungeon::cap(d)), p.secs <= 10) };
        art.tag(c, sx as i32, ly as i32, &label, if warn { 0xFF5A2A } else { 0xFFFFFF });
    }
    // Portals that have just run out, closing where they stood.
    for cl in g.gates.closing.iter().filter(|cl| v.sees(cl.x, cl.y)) {
        let (sx, sy) = v.at(cl.x, cl.y);
        art.props.portal_closing(c, sx, sy, v.tile, cl.kind, now - cl.at);
    }
    for vol in g.vols.iter().filter(|vol| vol.flags & VF_HEAL != 0) {
        let age = ((if vol.delayed { past } else { present }) - vol.start) as f32;
        if age > 0.0 {
            let fade = (1.0 - age / 10.0).clamp(0.0, 1.0);
            let (sx, sy) = v.at(vol.origin.x as f32 / ONE as f32, vol.origin.y as f32 / ONE as f32);
            // A pet's ring is smaller, and blue when it restores mana.
            let (size, color) = if vol.flags & lw_protocol::VF_PET != 0 { (0.18, if vol.shot == 2 { 0x5FB4FF } else { 0x9DFF7A }) } else { (0.5, 0x9DFF7A) };
            c.ring(sx, sy, size * age * v.tile, 4.0, color, (200.0 * fade) as u32);
            c.disc(sx, sy, size * age * v.tile, color, (40.0 * fade) as u32);
        }
    }

    // Everything that stands up, back to front as the camera sees it.
    let me = g.me_at(alpha);
    let mut order: Vec<(f32, f32, Draw)> = Vec::with_capacity(g.ents.len() + 8);
    PLATES.with(|p| p.borrow_mut().clear());
    for (&id, e) in &g.ents {
        let (x, y) = e.at(past);
        if v.sees(x, y) {
            let (sx, sy) = v.at(x, y);
            order.push((sx, sy, if id & MONSTER_BIT != 0 { Draw::Monster(e, id) } else { Draw::Char(e, id) }));
        }
    }
    for (&id, e) in &g.devices {
        let (x, y) = e.at(past);
        let r = EntityRec { id, x: 0, y: 0, bits: e.bits, ext: e.ext };
        if let Some(m) = g.content.device(r.kind()).mark {
            // A telegraph lies on the ground under everything, and is drawn even when
            // the enemy it belongs to is off the screen.
            let (sx, sy) = v.at(x, y);
            mark(c, v, &m, g.content.device(r.kind()).color, sx as f32, sy as f32, (e.ext as u16) << 8, (r.hp31().max(1) - 1) as f32 / 30.0);
            continue;
        }
        if v.sees(x, y) {
            let (sx, sy) = v.at(x, y);
            order.push((sx, sy, Draw::Device(e, id)));
        }
    }
    for (i, corpse) in g.corpses.iter().enumerate() {
        let (sx, sy) = v.at(corpse.x, corpse.y);
        order.push((sx, sy - 1.0, Draw::Corpse(i)));
    }
    for (i, bag) in g.bags.iter().enumerate().filter(|(_, b)| v.sees(b.x, b.y)) {
        let (sx, sy) = v.at(bag.x, bag.y);
        order.push((sx, sy - 2.0, Draw::Bag(i)));
    }
    for (i, fx) in g.vfx.iter().enumerate().filter(|(_, fx)| !fx.overlay()) {
        let (x, y) = if fx.on_me { me } else { (fx.x, fx.y) };
        if v.sees(x, y) {
            let (sx, sy) = v.at(x, y);
            // Just in front of whoever it is on.
            order.push((sx, sy + 0.5, Draw::Vfx(i)));
        }
    }
    if g.alive() && g.have_state {
        let (sx, sy) = v.at(me.0, me.1);
        order.push((sx, sy, Draw::Me));
    }
    // Waystones in view: a glowing crystal on its plaza, dim until you have reached it.
    if let Some(k) = g.map.realm_of(g.pos).filter(|_| g.inside().is_none() && !g.in_lobby()) {
        for (i, w) in g.map.realm_waystones(k).enumerate().take(lw_shared::terrain::MAX_WAYSTONES) {
            let (sx, sy) = v.at(w.at.0 as f32 + 0.5, w.at.1 as f32 + 0.5);
            if sx > -2.0 * v.tile && sx < v.w + 2.0 * v.tile && sy > -v.tile && sy < v.h + 3.0 * v.tile {
                order.push((sx, sy, Draw::Waystone(i as u8)));
            }
        }
    }
    // Scenery on the tiles in view: the realm's by region, a dungeon's by its style (the
    // hideout has none).
    if !g.in_lobby() && g.inside().is_none_or(|slot| slot != g.map.hideout_slot()) {
        let r = (v.w.hypot(v.h) * 0.5 / v.tile) as i32 + 3;
        let (tx, ty) = (v.cx.floor() as i32, v.cy.floor() as i32);
        for y in ty - r..=ty + r {
            for x in tx - r..=tx + r {
                // An ore vein or a fishing spot has the tile to itself.
                if let Some(node) = lw_shared::gather::node_at(&g.map, x, y).filter(|_| g.inside().is_none()) {
                    let (sx, sy) = v.at(x as f32 + 0.5, y as f32 + 0.5);
                    if sx > -v.tile && sx < v.w + v.tile && sy > -v.tile && sy < v.h + 2.0 * v.tile {
                        order.push((sx, sy, Draw::Node(node)));
                    }
                    continue;
                }
                if let Some((k, ox, oy)) = art.decor.at(&g.map, &g.place_decor, x, y) {
                    let (sx, sy) = v.at(x as f32 + ox, y as f32 + oy);
                    if sx > -4.0 * v.tile && sx < v.w + 4.0 * v.tile && sy > -v.tile && sy < v.h + 6.0 * v.tile {
                        order.push((sx, sy, Draw::Decor(k)));
                    }
                }
            }
        }
    }
    // Bullets stand in the same back-to-front order at the height they fly (a body's middle),
    // so one flying away from the camera passes behind its shooter, not over them.
    art.shots.new_frame();
    for (k, vol) in g.vols.iter().enumerate().filter(|(_, vol)| vol.flags & VF_HEAL == 0 && !(vol.other && shot_alpha == 0)) {
        let age = ((if vol.delayed { past } else { present }) - vol.start) as f32;
        let d = g.content.shot(vol.shot);
        if age <= 0.0 || age > d.life as f32 {
            continue;
        }
        for i in 0..vol.count.min(64) {
            if vol.live & 1 << i != 0 {
                let (bx, by) = vol.bullet(d, i, age);
                if v.sees(bx, by) {
                    let (sx, sy) = v.at(bx, by);
                    order.push((sx, sy, Draw::Bullet(k, i)));
                }
            }
        }
    }
    for (owner, x, y) in g.pets.followers().filter(|p| v.sees(p.1, p.2)) {
        let (sx, sy) = v.at(x, y);
        order.push((sx, sy, Draw::Pet(owner)));
    }
    for (k, (x, y)) in crate::pets::places(g).into_iter().enumerate().filter(|(_, p)| g.map.in_hideout(g.pos) && v.sees(p.0, p.1)) {
        let (sx, sy) = v.at(x, y);
        // The Pet Sitter is retired (Austin, 2026-12-11): the incubator alone stands there.
        if k != 0 {
            order.push((sx, sy, Draw::Incubator));
        }
    }
    for (st, x, y) in crate::workshop::places(g).into_iter().filter(|p| v.sees(p.1, p.2)) {
        let (sx, sy) = v.at(x, y);
        order.push((sx, sy, Draw::Station(st)));
    }
    for (k, x, y) in crate::dummies::places(g).into_iter().filter(|p| v.sees(p.1, p.2)) {
        let (sx, sy) = v.at(x, y);
        order.push((sx, sy, Draw::Dummy(k)));
    }
    let (ax, ay) = crate::prestige::place(g);
    if g.in_lobby() && v.sees(ax, ay) {
        let (sx, sy) = v.at(ax, ay);
        order.push((sx, sy, Draw::Ascendant));
    }
    let (wx, wy) = crate::missions::place(g);
    if g.in_lobby() && v.sees(wx, wy) {
        let (sx, sy) = v.at(wx, wy);
        order.push((sx, sy, Draw::Wayfinder));
    }
    let (ix, iy) = crate::insurance::place(g);
    if g.in_lobby() && v.sees(ix, iy) {
        let (sx, sy) = v.at(ix, iy);
        order.push((sx, sy, Draw::Insurance));
    }
    for (k, x, y) in crate::trade::lobby_places(g, v) {
        let (sx, sy) = v.at(x, y);
        order.push((sx, sy, Draw::Lobby(k)));
    }
    // Pets first, so every character stands in front of them; the rest back to front by
    // where each touches the ground. A character's position is the middle of its body, so its
    // feet are `body_mid` lower; scenery is anchored at its base. Sorting by the middle let a
    // rock whose base is just below your waist draw over you.
    let me_mid = art.atlas.body_mid(art.class_skin(g.class)) as f32;
    let ground = |sy: f32, what: &Draw| -> f32 {
        sy + match what {
            Draw::Me => me_mid,
            Draw::Char(e, id) => art.atlas.body_mid(art.class_skin(EntityRec { id: *id, x: 0, y: 0, bits: e.bits, ext: e.ext }.class())) as f32,
            Draw::Monster(e, id) => art.atlas.body_mid(g.content.monster(EntityRec { id: *id, x: 0, y: 0, bits: e.bits, ext: e.ext }.kind()).skin as usize) as f32,
            // Effects stay just in front of whoever they are on.
            Draw::Vfx(i) => {
                let fx = &g.vfx[*i];
                let base = if fx.on_me { me_mid } else { 0.6 * v.tile };
                // A muzzle flash stands where the weapon's tip is: behind the shooter when
                // aimed away from the camera, in front when aimed at it.
                match fx.kind {
                    crate::vfx::VfxKind::Muzzle(_, aim) => {
                        let (dx, dy) = screen_dir(aim, v);
                        base + dy * muzzle(dx, dy) * v.tile
                    }
                    _ => base,
                }
            }
            Draw::Bullet(..) => me_mid,
            Draw::Lobby(_) => crate::trade::lobby_base(v),
            _ => 0.0,
        }
    };
    let mut order: Vec<(f32, f32, f32, Draw)> = order.into_iter().map(|(x, y, d)| (x, y, ground(y, &d), d)).collect();
    order.sort_by(|a, b| (!matches!(a.3, Draw::Pet(_))).cmp(&!matches!(b.3, Draw::Pet(_))).then(a.2.total_cmp(&b.2)));

    let local = g.ticks as f64 + alpha;
    // The big bursts go under the bullets and characters (REV-005): a nova, a pillar or the
    // grenade's smoke never hides a shot.
    let now_me = g.me_at(1.0);
    for fx in g.vfx.iter().filter(|fx| matches!(fx.kind, crate::vfx::VfxKind::Burst(k) if crate::props::big_burst(k))) {
        let (x, y) = if fx.on_me { now_me } else { (fx.x, fx.y) };
        if v.sees(x, y) {
            let (sx, sy) = v.at(x, y);
            combat_flash(c, art, v, fx, fx.t(now), sx, sy);
        }
    }
    for (fx, fy, _, what) in &order {
        let (sx, sy) = (fx.round() as i32, fy.round() as i32);
        if let Draw::Bullet(k, i) = what {
            bullet(c, art, g, v, now, past, present, shot_alpha, *k, *i);
            continue;
        }
        if matches!(what, Draw::Pet(_)) {
            if pet_alpha > 0 {
                crate::pets::draw_pet(c, art, g, v, now, if let Draw::Pet(o) = what { *o } else { 0 }, sx, sy, pet_alpha);
            }
        } else {
            draw_one(c, art, g, v, now, past, local, player_alpha, hit_ring, bars, sx, sy, what);
        }
        // Walls in front of it cover it again; you still see yourself faintly through them.
        let (half, up) = ((1.6 * v.tile) as i32, (3.2 * v.tile) as i32);
        let alpha = if matches!(what, Draw::Me) { 150 } else { 256 };
        c.occlude(sx - half, sy - up, half * 2, up + (0.6 * v.tile) as i32, sy, alpha);
    }
    rest(c, art, g, v, now);
}

#[allow(clippy::too_many_arguments)]
/// Whose health bars show over their heads (Settings > Health bars): 0 yours only, 1 yours and
/// your friends' (the default), 2 everyone's. Enemies always show theirs.
#[allow(dead_code)]
pub const BARS_SELF: u8 = 0;
pub const BARS_FRIENDS: u8 = 1;
pub const BARS_ALL: u8 = 2;

#[allow(clippy::too_many_arguments)]
fn draw_one(c: &mut Canvas, art: &Art, g: &Game, v: &View, now: f64, past: f64, local: f64, player_alpha: u32, hit_ring: bool, bars: u8, sx: i32, sy: i32, what: &Draw) {
    {
        match what {
            Draw::Me => {
                // Holding an ability: a ring closes in on you as it fills, and turns white when full.
                let full = lw_shared::item::worn_ability(g.class, g.equip[1]).charge.0;
                if g.held > 0 && full > 0 {
                    let t = g.held as f32 / full as f32;
                    c.ring(sx as f32, sy as f32, (1.6 - 0.9 * t) * v.tile, 2.0, if t >= 1.0 { 0xFFFFFF } else { 0xFFD060 }, 110 + (120.0 * t) as u32);
                }
                // In a form that has its own look, that is what you are.
                let skin = g.form().and_then(|f| f.skin).map_or(art.class_skin(g.class), |k| k as usize);
                let attacking = local - g.last_shot < 15.0;
                let swing = ((local - g.last_shot) / g.fire_period().max(1.0)) as f32;
                let cast = ((local - g.last_cast) / 12.0) as f32;
                let p = art.atlas.pose(skin, g.moving, g.heading, (attacking || cast < 1.0).then_some(g.aim), (swing < 1.0).then_some(swing), (cast < 1.0).then_some(cast), now, v.angle);
                // The position is the middle of the body: the sprite hangs around it, and the
                // ring shows the hit circle.
                let (dx, mid) = art.atlas.body_offset(skin, p.torso.map_or(p.turn, |t| t.0));
                c.disc(sx as f32, (sy + mid) as f32, 0.3 * v.tile, 0x000000, 60);
                if hit_ring {
                    c.ring(sx as f32, sy as f32, HIT_RADIUS * v.tile, 1.5, 0x5FD4FF, 110);
                }
                let hurt = ((1.0 - (now - g.hurt_at) / 0.15).clamp(0.0, 1.0) * 180.0) as u32;
                // A potion glows as it is drunk: a ring that swells and fades (sparkles are a vfx).
                let since = now - g.drank.0;
                let glow = (since < 0.9).then(|| [0xFF4A4A, 0x4A9BFF, 0xFF9A2A, 0xC8D6E8][g.drank.1 as usize & 3]);
                if let Some(col) = glow {
                    let t = (since / 0.9) as f32;
                    let fade = ((1.0 - t) * 200.0) as u32;
                    c.disc(sx as f32, sy as f32, (0.5 + 0.4 * t) * v.tile, col, fade / 3);
                    c.ring(sx as f32, (sy + mid) as f32, (0.3 + 0.9 * t) * v.tile, 2.0, col, fade);
                }
                // A status at work (a tincture's, an ability's): its effect at your feet, see-through
                // (S58 review: PVFX art in place of colour rings). Drawn under you.
                for (st, fx, a) in [(lw_shared::status::DAMAGING, crate::props::SF_POWER, 120), (lw_shared::status::BERSERK, crate::props::SF_BERSERK, 140), (lw_shared::status::HEALING, crate::props::SF_REGEN, 140)] {
                    if lw_shared::status::has(g.smask(), st) {
                        art.props.status_fx(c, fx, sx, sy + mid + (0.45 * v.tile) as i32, v.tile, now, a);
                    }
                }
                // You are always drawn solid: the opacity setting only fades other players.
                // Under a fifth of your health you blink red, as a warning.
                let low = g.alive() && (g.me.hp as u32) * 5 < g.me.max_hp as u32;
                let tint = if low && (now * 4.0).fract() < 0.5 { [256, 120, 120] } else { [256, 256, 256] };
                // Under any debuff, the outline pulses red.
                let bad = (lw_shared::status::ARMOR_BROKEN..lw_shared::status::COUNT as u8).filter(|&s| !lw_shared::status::positive(s)).any(|s| lw_shared::status::has(g.smask(), s));
                let glow_k = if bad { 110 + (146.0 * (0.5 + 0.5 * (now * 5.0).sin())) as u32 } else { 0 };
                // Speedy: rushing air at your feet (S58 part 3, PVFX status/haste), behind you.
                let has = |st: u8| lw_shared::status::has(g.smask(), st);
                if has(lw_shared::status::SPEEDY) {
                    art.props.status_fx(c, crate::props::SF_HASTE, sx, sy + mid + (0.35 * v.tile) as i32, v.tile, now, 170);
                }
                // Invisible: you are drawn at a fifth (Austin 2026-12-16; to everyone else you are gone).
                let ghost = if has(lw_shared::status::INVISIBLE) { 51 } else { 256 };
                let top = art.atlas.draw_pose(c, skin, &p, sx + dx, sy + mid, &Look { white: hurt.max(glow.map_or(0, |_| (60.0 * (1.0 - since / 0.9)) as u32)), tint, glow: 0xFF2A2A, glow_k, alpha: ghost, edge: ghost, ..Look::PLAIN });
                // Warded: a see-through shield bubble round you.
                if has(lw_shared::status::ARMORED) {
                    art.props.status_fx(c, crate::props::SF_ARMOR, sx, sy + mid + (0.45 * v.tile) as i32, v.tile, now, 100);
                }
                if has(lw_shared::status::WARDED) {
                    art.props.status_fx(c, crate::props::SF_WARD, sx, sy + mid + (0.45 * v.tile) as i32, v.tile, now, 120);
                }
                // Your own health over your head while you are hurt.
                if g.alive() && g.me.hp < g.me.max_hp {
                    let hp31 = ((g.me.hp.max(0) as u32 * 31).div_ceil(g.me.max_hp.max(1) as u32)).min(31) as u8;
                    health_bar(c, sx, sy + mid - top - (0.2 * v.tile) as i32, (0.9 * v.tile) as i32, hp31, 0x58D36E);
                }
            }
            Draw::Char(e, id) => {
                let r = EntityRec { id: *id, x: 0, y: 0, bits: e.bits, ext: e.ext };
                let skin = art.class_skin(r.class());
                let attacking = past - e.last_shot < 15.0;
                let swing = ((past - e.last_shot) / 9.0) as f32;
                let p = art.atlas.pose(skin, e.walking(past), e.heading, attacking.then_some(r.aim()), (swing < 1.0).then_some(swing), None, now + *id as f64 * 0.37, v.angle);
                let (dx, mid) = art.atlas.body_offset(skin, p.torso.map_or(p.turn, |t| t.0));
                c.disc(sx as f32, (sy + mid) as f32, 0.3 * v.tile, 0x000000, 50);
                // Friends and clan members are drawn solid, with a soft outline that breathes:
                // green for friends, light blue for the clan.
                let friend = g.ally(*id);
                let (glow, tag_col) = if g.friend(*id) { (0x58E86E, 0x9DFF7A) } else { (CLAN_GLOW, CLAN_TAG) };
                let faded = if friend { 256 } else { player_alpha };
                let glow_k = if friend { 150 + (80.0 * (0.5 + 0.5 * (now * 2.5 + *id as f64).sin())) as u32 } else { 0 };
                // The opacity setting fades the outline too, not just the body (Austin).
                let top = art.atlas.draw_pose(c, skin, &p, sx + dx, sy + mid, &Look { alpha: faded, edge: faded, glow, glow_k, ..Look::PLAIN });
                // The mouse over a character shows its name, small, over its head.
                let (mx, my) = g.mouse;
                if (mx - sx).abs() < (0.55 * v.tile) as i32 && my > sy + mid - top - 4 && my < sy + mid + 4 {
                    if let Some(name) = g.names.get(id) {
                        let col = if friend { tag_col } else { 0xFFFFFF };
                        let ny = sy + mid - top - art.tag.line - if (bars >= BARS_ALL || bars >= BARS_FRIENDS && friend) && r.hp31() < 31 { (0.2 * v.tile) as i32 + 6 } else { 2 };
                        art.tag(c, sx, ny, name, col);
                        // Over the name: the title they wear, then their character mode.
                        if let Some(&(t, mode)) = g.titles.get(id) {
                            let mut ty = ny - art.tag.line;
                            if let Some(t) = lw_shared::feat::title(&g.content.feats, t) {
                                art.tag(c, sx, ty, t, 0xFFD36A);
                                ty -= art.tag.line;
                            }
                            art.tag(c, sx, ty, if mode & 1 != 0 { "Softcore" } else { "Permadeath" }, if mode & 1 != 0 { 0x9AD8FF } else { 0xFF8A70 });
                        }
                    }
                }
                // Its statuses (protocol 122 marks), standing at its feet like your own (FX-006).
                if let Some(&bits) = g.marks.get(id) {
                    art.props.marks(c, bits, sx, sy + mid + (0.45 * v.tile) as i32, v.tile, now + *id as f64 * 0.37);
                }
                let shown = bars >= BARS_ALL || bars >= BARS_FRIENDS && friend;
                if shown && r.hp31() < 31 {
                    health_bar(c, sx, sy + mid - top - (0.2 * v.tile) as i32, (0.9 * v.tile) as i32, r.hp31(), 0x58D36E);
                }
            }
            Draw::Monster(e, id) => {
                let r = EntityRec { id: *id, x: 0, y: 0, bits: e.bits, ext: e.ext };
                let def = g.content.monster(r.kind());
                // Hallucinating: each enemy wears some other enemy's look (the same one for
                // as long as it lasts). Its size, health and attacks are its own.
                let swap = lw_shared::status::has(g.smask(), lw_shared::status::HALLUCINATING) && !REDUCE_FX.load(std::sync::atomic::Ordering::Relaxed);
                let skin = if swap { g.content.monsters[(*id as usize).wrapping_mul(7919) % g.content.monsters.len()].skin as usize } else { def.skin as usize };
                let bob_tiles = g.content.skins.get(skin).map_or(0.0, |k| k.bob_x100 as f32 / 100.0);
                let bob = if r.stunned() { 0.0 } else { ((now * 3.0 + *id as f64).sin() as f32) * bob_tiles * v.tile };
                let flash = ((1.0 - (now - e.hit_at) / 0.12).clamp(0.0, 1.0) * 220.0) as u32;
                // An enemy faces what it is fighting; its attack clip plays from each volley.
                let swing = ((past - e.last_shot) / (art.atlas.seconds(skin, ATTACK) as f64 * 30.0)) as f32;
                let aiming = (r.has_target() || swing < 1.0).then_some(r.facing());
                let p = art.atlas.pose(skin, e.walking(past) && !r.stunned(), e.heading, aiming, (swing < 1.0).then_some(swing), None, now + *id as f64 * 0.37, v.angle);
                let reach = def.radius_x10 as f32 / 10.0 * v.tile;
                let mid = art.atlas.body_mid(skin);
                c.disc(sx as f32, (sy + mid) as f32, reach * 0.7, 0x000000, 50);
                let top = sy + mid - art.atlas.draw_pose(c, skin, &p, sx, sy + mid + bob as i32, &Look { white: flash, ..Look::PLAIN }) - (0.25 * v.tile) as i32;
                let barred = r.hp31() < 31 && !def.boss;
                if barred {
                    health_bar(c, sx, top, (reach * 1.6) as i32, r.hp31(), 0xE0483C);
                    // The name over the bar; nudged up past any nameplate it would cover.
                    let (nw, nh) = (art.tag.width(&def.name), art.tag.line);
                    let ny = PLATES.with(|p| {
                        let ny = plate_y(&p.borrow(), sx, nw, nh, top - nh - 1);
                        if ny != top - nh - 1 && sx > 40 && sx < c.w as i32 - crate::ui::SIDEBAR - 40 && ny > 60 {
                            PLATE_NUDGED.store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                        p.borrow_mut().push((sx - nw / 2, ny, nw, nh));
                        ny
                    });
                    art.tag(c, sx, ny, &def.name, 0xFFFFFF);
                }
                // Its statuses as small icons (REV-055: the sigil at its feet alone reads as
                // spell specks at 1x): beside the health bar, or over its head with no bar.
                if let Some(bits) = g.marks.get(id).map(|&b| b & lw_shared::status::MARK_STATUS_BITS).filter(|&b| b != 0).map(|b| b | EXTRA_MARKS.load(std::sync::atomic::Ordering::Relaxed)) {
                    let bw = (reach * 1.6) as i32;
                    status_row(c, art, bits, if barred { (sx + bw / 2 + 4, top + 2) } else { (sx, top - 8) }, !barred);
                }
                // The Hex a Mage built on it (protocol 138): a violet meter under its feet,
                // notched where a detonation starts to Curse; it glows when full (Petrify).
                if let Some(hex) = g.marks.get(id).map(|&b| lw_shared::status::mark_hex(b)).filter(|&h| h > 0) {
                    hex_meter(c, sx, sy + mid + (reach * 0.55) as i32, (reach * 1.4).max(0.8 * v.tile) as i32, hex, now);
                }
                // Its encounter state, as a ring round it: a shield (blue), untouchable (white),
                // enraged (red); staggered shows the stun's stars below.
                let ring = match r.state() {
                    lw_protocol::MS_SHIELDED => Some(0x60B0FF),
                    lw_protocol::MS_UNTOUCHABLE => Some(0xFFFFFF),
                    lw_protocol::MS_ENRAGED => Some(0xFF4030),
                    _ => None,
                };
                if let Some(col) = ring {
                    let beat = 1.0 + ((now * 4.0).sin() as f32) * 0.04;
                    c.ring(sx as f32, (sy + mid) as f32 - reach * 0.5, reach * 1.25 * beat, 2.5, col, 200);
                }
                // Its statuses (protocol 122 marks), standing at its feet like your own (FX-006).
                if let Some(bits) = g.marks.get(id).map(|&b| b & lw_shared::status::MARK_STATUS_BITS) {
                    art.props.marks(c, bits, sx, sy + mid + (0.1 * v.tile) as i32, v.tile, now + *id as f64 * 0.37);
                    if bits.count_ones() >= MARKS_WANTED.load(std::sync::atomic::Ordering::Relaxed).max(1) && sx > 40 && sy > 60 && sx < c.w as i32 - crate::ui::SIDEBAR - 40 && sy < c.h as i32 - 60 {
                        ENEMY_MARK_DRAWN.store(true, std::sync::atomic::Ordering::Relaxed);
                        ENEMY_MARK_AT.store((sx as u64) << 48 | (sy as u64 & 0xFFFF) << 32 | bits as u64, std::sync::atomic::Ordering::Relaxed);
                    }
                }
                if r.stunned() && art.props.status_fx(c, crate::props::SF_STUN, sx, top - 2, v.tile, now + *id as f64 * 0.37, 256) {
                    // Stars circling over its head (PVFX status/stun-stars).
                } else if r.stunned() {
                    let spin = (now * 6.0) as f32;
                    for k in 0..3 {
                        let a = spin + k as f32 * 2.094;
                        c.disc(sx as f32 + a.cos() * 0.35 * v.tile, top as f32 - 6.0 + a.sin() * 0.12 * v.tile, 3.0, 0xFFE066, 256);
                    }
                }
            }
            Draw::Device(e, id) => {
                let r = EntityRec { id: *id, x: 0, y: 0, bits: e.bits, ext: e.ext };
                let def = g.content.device(r.kind());
                let size = def.radius_x10 as f32 / 10.0 * v.tile;
                // What it reaches, faintly on the ground: a pulse's ring beats outward, a
                // trap's shows once it is armed.
                if let Some(p) = def.pulse.filter(|_| def.delay > 0 && !r.armed()) {
                    // Not at work yet: where it will be, filling up as its time comes.
                    let reach = p.radius_x10 as f32 / 10.0 * v.tile;
                    let fill = ((past - e.last_shot) / def.delay as f64).clamp(0.0, 1.0) as f32;
                    c.disc(sx as f32, sy as f32, reach * fill, def.color, 50);
                    c.ring(sx as f32, sy as f32, reach, 2.0, 0xFFFFFF, 150);
                } else if let Some(p) = def.pulse.filter(|_| def.trigger.is_none() && !(def.motion == lw_shared::device::FOLLOW && def.hp == 0)) {
                    // (An aura riding on a player beats no ring the size of its reach: it hid
                    // the fight round every player who wore one; Austin 2026-12-18.)
                    let reach = p.radius_x10 as f32 / 10.0 * v.tile;
                    let beat = ((past - e.last_shot) / p.period as f64).fract() as f32;
                    c.disc(sx as f32, sy as f32, reach, def.color, 14);
                    c.ring(sx as f32, sy as f32, reach * beat, 2.0, def.color, (90.0 * (1.0 - beat)) as u32);
                }
                if let Some((_, tr)) = def.trigger.filter(|_| r.armed()) {
                    c.ring(sx as f32, sy as f32, tr as f32 / 10.0 * v.tile, 1.5, def.color, 70);
                }
                // A thrown explosive down on its fuse: how far its burst reaches, filling as the
                // fuse burns (S58: the warning stays a ring; the grenade itself is drawn on it).
                if let Some(b) = def.burst.filter(|_| def.fuse && def.motion == lw_shared::device::THROWN && r.armed()) {
                    let reach = g.content.shot(b.shot).range() as f32 / lw_shared::fx::ONE as f32 * v.tile;
                    let lie = (def.life.saturating_sub(def.flight)).max(1) as f64;
                    let fill = ((past - e.last_shot - def.flight as f64) / lie).clamp(0.0, 1.0) as f32;
                    c.disc(sx as f32, sy as f32, reach * fill, def.color, 40);
                    c.ring(sx as f32, sy as f32, reach, 1.5, def.color, 120);
                }
                // In the air it rises and falls; on the ground it has a shadow under it.
                let flying = def.motion == lw_shared::device::THROWN && !r.armed();
                let lift = if flying { ((past - e.last_shot) / def.flight.max(1) as f64).clamp(0.0, 1.0) as f32 } else { 0.0 };
                let up = (4.0 * lift * (1.0 - lift) * 1.6 * v.tile) as i32;
                c.disc(sx as f32, sy as f32, size * 0.8, 0x000000, 50);
                let flash = ((1.0 - (now - e.hit_at) / 0.12).clamp(0.0, 1.0) * 220.0) as u32;
                let top = match def.skin {
                    Some(skin) => {
                        let skin = skin as usize;
                        let p = art.atlas.pose(skin, e.walking(past), e.heading, None, None, None, now + *id as f64 * 0.37, v.angle);
                        let mid = art.atlas.body_mid(skin);
                        sy + mid - up - art.atlas.draw_pose(c, skin, &p, sx, sy + mid - up, &Look { white: flash, ..Look::PLAIN })
                    }
                    None if art.props.device(&def.id).is_some() => {
                        // A thrown thing tumbles while it flies and lies still once down; a
                        // burst plays from its start; anything else loops, each out of step.
                        let t = if flying {
                            (past - e.last_shot) / 30.0
                        } else if def.motion == lw_shared::device::THROWN {
                            -1.0
                        } else if def.fuse && def.pulse.is_none() {
                            (past - e.last_shot) / 30.0
                        } else {
                            now + *id as f64 * 0.37
                        };
                        // Art with facings (the Sentry's turret) turns to the nearest enemy
                        // in its reach; with none, it faces the camera.
                        let aim = art.props.device(&def.id).filter(|(p, _)| p.facings > 0).map(|_| {
                            let reach = def.fire.map_or(8.0, |f| g.content.shot(f.shot).range() as f32 / lw_shared::fx::ONE as f32).max(4.0);
                            let (dx0, dy0) = e.at(past);
                            let mut best: Option<(f32, f32, f32)> = None;
                            for (mid, m) in g.ents.iter() {
                                if !(EntityRec { id: *mid, x: 0, y: 0, bits: m.bits, ext: m.ext }).is_monster() {
                                    continue;
                                }
                                let (mx, my) = m.at(past);
                                let d = (mx - dx0).hypot(my - dy0);
                                if d <= reach && best.is_none_or(|b| d < b.0) {
                                    best = Some((d, mx, my));
                                }
                            }
                            best.map_or(std::f32::consts::FRAC_PI_2, |(_, mx, my)| {
                                let (tx, ty) = v.at(mx, my);
                                (ty - sy as f32).atan2(tx - sx as f32)
                            })
                        });
                        device_art(c, &art.props, def, sx, sy - up, v.tile, t, flash, aim).unwrap_or(sy - up)
                    }
                    None => {
                        // No art yet: a plain marker in the row's colour, a bead on a short post.
                        let h = if def.hp > 0 || def.fire.is_some() { 0.9 * v.tile } else { 0.25 * v.tile };
                        let color = if flash > 0 { 0xFFFFFF } else { def.color };
                        if h > 0.5 * v.tile {
                            c.disc(sx as f32, sy as f32 - h * 0.5 - up as f32, size * 0.35, 0x303038, 256);
                        }
                        c.disc(sx as f32, sy as f32 - h - up as f32, size * 0.6 + 1.0, 0x101014, 256);
                        c.disc(sx as f32, sy as f32 - h - up as f32, size * 0.6, color, 256);
                        if def.trigger.is_some() && !r.armed() {
                            c.disc(sx as f32, sy as f32 - h - up as f32, size * 0.3, 0x101014, 256);
                        }
                        sy - h as i32 - up - size as i32
                    }
                };
                if def.hp > 0 && r.hp31() < 31 {
                    health_bar(c, sx, top - 4, (size * 2.4) as i32, r.hp31(), 0x60C0FF);
                }
                // A dungeon objective: its name and the key when you are in reach, a bar
                // while you set it right.
                if def.objective > 0 && crate::gather::objective_near(g) == Some(*id) {
                    match crate::gather::objective_progress(g, now) {
                        Some(p) => {
                            let (w, h) = ((0.9 * v.tile) as i32, (0.12 * v.tile).max(4.0) as i32);
                            c.fill(sx - w / 2 - 1, top - h - 5, w + 2, h + 2, 0x101010);
                            c.fill(sx - w / 2, top - h - 4, (w as f32 * p) as i32, h, 0xFFD36A);
                        }
                        None => art.tag(c, sx, top - art.tag.line - 4, &def.name, 0xFFFFFF),
                    }
                } else if def.objective > 0 {
                    art.tag(c, sx, top - art.tag.line - 4, &def.name, 0xFFD36A);
                }
            }
            Draw::Corpse(i) => {
                // Whatever fell plays its death clip once and fades. Art with no death clip
                // draws nothing here: it simply goes.
                let corpse = &g.corpses[*i];
                let age = now - corpse.at;
                let fade = ((2.5 - age as f32) / 1.0).clamp(0.0, 1.0);
                let mid = art.atlas.body_mid(corpse.skin);
                art.atlas.draw(c, corpse.skin, DIE, corpse.heading.wrapping_sub(v.angle), At::Time(age), sx, sy + mid, &Look { alpha: (fade * 256.0) as u32, edge: (fade * 256.0) as u32, ..Look::PLAIN });
            }
            Draw::Bag(i) => {
                let bag = &g.bags[*i];
                if let Some(p) = &art.props.bags {
                    // A gentle bob so loot catches the eye.
                    let bob = ((now * 2.5 + *i as f64).sin() * 0.06 * v.tile as f64) as i32;
                    c.disc(sx as f32, sy as f32 + 2.0, 0.3 * v.tile, 0x000000, 60);
                    p.draw(c, bag_kind(&bag.items), sx, sy + 2 - bob.abs(), v.tile, 1.0, &Look::PLAIN);
                } else {
                    c.blit(&art.bag, sx, sy + 2, &Look::PLAIN);
                }
            }
            Draw::Vfx(i) => {
                use crate::vfx::*;
                let fx = &g.vfx[*i];
                let t = fx.t(now);
                let (fx_x, fx_y) = (sx as f32, sy as f32 + 0.35 * v.tile);
                match fx.kind {
                    VfxKind::WarpOut => art.props.warp(c, fx_x, fx_y, v.tile, t, false, WARP_COLOR),
                    VfxKind::WarpIn => art.props.warp(c, fx_x, fx_y, v.tile, t, true, WARP_COLOR),
                    VfxKind::Sparkle(color) => art.props.sparkle(c, fx_x, fx_y, v.tile, t, color),
                    VfxKind::Muzzle(..) => combat_flash(c, art, v, fx, t, sx as f32, sy as f32 - CHEST * v.tile),
                    _ => {}
                }
            }
            Draw::Pet(_) => {}
            Draw::Decor(k) => art.decor.draw(c, *k, sx, sy, v.tile),
            Draw::Incubator => crate::pets::draw_incubator(c, art, g, v, now, sx, sy),
            Draw::Station(st) => crate::workshop::draw_station(c, art, g, v, now, *st, sx, sy),
            Draw::Dummy(k) => crate::dummies::draw(c, art, g, v, now, *k, sx, sy),
            Draw::Node(node) => crate::gather::draw(c, art, g, v, now, *node, sx, sy),
            Draw::Waystone(i) => draw_waystone(c, art, g, v, now, *i, sx, sy),
            Draw::Ascendant => crate::prestige::draw_world(c, art, g, v, now, sx, sy),
            Draw::Wayfinder => crate::missions::draw_world(c, art, g, v, now, sx, sy),
            Draw::Insurance => crate::insurance::draw_world(c, art, g, v, now, sx, sy),
            Draw::Lobby(k) => crate::trade::draw_lobby(c, art, g, v, now, *k, sx as f32, sy as f32),
            Draw::Bullet(..) => {}
        }
    }
}

/// An enemy's telegraph: the whole shape faintly, an outline, and a fill that grows from
/// the enemy outward until the attack comes. Readable by shape and motion, not by colour.
#[allow(clippy::too_many_arguments)]
fn mark(c: &mut Canvas, v: &View, m: &lw_shared::device::Mark, color: u32, sx: f32, sy: f32, heading: u16, fill: f32) {
    use lw_shared::device::{MARK_CONE, MARK_LINE};
    let len = m.len_x10 as f32 / 10.0 * v.tile;
    let (ux, uy) = screen_dir(heading, v);
    let fill = fill.clamp(0.0, 1.0);
    match m.shape {
        MARK_CONE => {
            let half = (m.width as f32).to_radians() * 0.5;
            c.sector(sx, sy, len, ux, uy, half, color, 36);
            c.sector(sx, sy, len * fill, ux, uy, half, color, 70);
            for side in [-half, half] {
                let (s, k) = side.sin_cos();
                let (ex, ey) = (ux * k - uy * s, ux * s + uy * k);
                c.band(sx, sy, sx + ex * len, sy + ey * len, 2.0, 0xFFFFFF, 150);
            }
        }
        MARK_LINE => {
            let w = m.width as f32 / 10.0 * v.tile;
            c.band(sx, sy, sx + ux * len, sy + uy * len, w, color, 36);
            c.band(sx, sy, sx + ux * len * fill, sy + uy * len * fill, w, color, 70);
            let (px, py) = (-uy * w * 0.5, ux * w * 0.5);
            for k in [-1.0f32, 1.0] {
                c.band(sx + px * k, sy + py * k, sx + px * k + ux * len, sy + py * k + uy * len, 2.0, 0xFFFFFF, 150);
            }
        }
        _ => {
            c.disc(sx, sy, len, color, 30);
            c.disc(sx, sy, len * fill, color, 60);
            c.ring(sx, sy, len, 2.0, 0xFFFFFF, 150);
        }
    }
}

/// A world angle as a unit direction on screen.
fn screen_dir(aim: u16, v: &View) -> (f32, f32) {
    let a = aim.wrapping_sub(v.angle) as f32 / 65536.0 * std::f32::consts::TAU;
    (a.cos(), a.sin())
}

/// One bullet, in its own shape, turned to face the way it is flying (taken from where it will
/// be a moment later, so curving paths point right). It shows from the weapon's tip on.
#[allow(clippy::too_many_arguments)]
fn bullet(c: &mut Canvas, art: &Art, g: &Game, v: &View, now: f64, past: f64, present: f64, shot_alpha: u32, k: usize, i: u8) {
    let vol = &g.vols[k];
    let age = ((if vol.delayed { past } else { present }) - vol.start) as f32;
    let d = g.content.shot(vol.shot);
    let swept = !matches!(d.shape, Shape::Slash | Shape::Blob);
    let (ox, oy) = (vol.origin.x as f32 / ONE as f32, vol.origin.y as f32 / ONE as f32);
    // Inside an ellipse round the shooter's middle (wider than the weapon's tip), it is still in the gun.
    let (osx, osy) = v.at(ox, oy);
    let out = |(x, y): (f32, f32)| {
        let (px, py) = v.at(x, y);
        let (ddx, ddy) = ((px - osx) / v.tile, (py - osy) / v.tile);
        // Past the tip by half a tracer's length, so its tail is not drawn across the body; and
        // further down the screen, where a shot comes at the camera across the legs.
        let ry = if ddy < 0.0 { 0.5 } else { 1.1 };
        !swept || (ddx / 0.85).powi(2) + (ddy / ry).powi(2) >= 1.0
    };
    let (bx, by) = vol.bullet(d, i, age);
    // A beam: a bright line from where it was fired to its end (or the wall in its way),
    // pulsing on the beat it hurts on.
    if let lw_shared::shot::Path::Beam { every, .. } = d.path {
        let len = (bx - ox).hypot(by - oy).max(0.01);
        let (dx, dy) = ((bx - ox) / len, (by - oy) / len);
        let width = d.radius_x10 as f32 / 10.0 * v.tile;
        let fade = ((d.life as f32 - age) / 4.0).clamp(0.0, 1.0) * (age / 2.0).clamp(0.0, 1.0);
        let beat = 0.75 + 0.25 * (1.0 - (age / every.max(2) as f32).fract());
        let lift = if vol.flags & VF_HOSTILE != 0 { 0.0 } else { CHEST * v.tile };
        let mut t = 0.0;
        while t <= len {
            let (x, y) = (ox + dx * t, oy + dy * t);
            if !d.passes_cover && g.map.tile(x as i32, y as i32) == lw_shared::terrain::WALL {
                break;
            }
            let (px, py) = v.at(x, y);
            c.disc(px, py - lift, width * 1.6, d.color, (50.0 * fade * beat) as u32);
            c.disc(px, py - lift, width * 0.8, 0xFFFFFF, (220.0 * fade * beat) as u32);
            t += (width / v.tile).max(0.12);
        }
        return;
    }
    if !out((bx, by)) {
        return;
    }
    let hostile = vol.flags & VF_HOSTILE != 0;
    let fade = (((d.life as f32 - age) / 2.0).clamp(0.0, 1.0) * 256.0) as u32;
    let alpha = if vol.other { fade * shot_alpha / 256 } else { fade };
    let look = Look { alpha, edge: alpha, ..Look::PLAIN };
    let lift = if hostile { 0.0 } else { CHEST * v.tile };
    let (sx, sy) = v.at(bx, by);
    // A straight shot points exactly the way it was aimed; one on a curving path points the
    // way it is going (from where it will be a moment later). Both before the lift below.
    let turn = if d.spin {
        ((now * 2.2).fract() * 65536.0) as u16
    } else if matches!(d.path, lw_shared::shot::Path::Straight | lw_shared::shot::Path::Accel { .. }) {
        vol.angle(i).wrapping_sub(v.angle)
    } else {
        let (nx, ny) = vol.bullet(d, i, age + 0.5);
        let (tx, ty) = v.at(nx, ny);
        if (tx - sx).abs() + (ty - sy).abs() < 0.01 { vol.angle(i).wrapping_sub(v.angle) } else { crate::game::angle_of(ty - sy, tx - sx) }
    };
    let sy = sy - lift;
    // A soft glow under it and a fading trail behind it (not for sweeping slashes), the trail
    // no further back than the weapon's tip.
    if swept {
        let fade = look.alpha.min(256);
        c.disc(sx, sy, v.tile * if hostile { 0.24 } else { 0.3 }, d.color, fade * 50 / 256);
        for k in 1..=3 {
            let back = age - k as f32 * 0.35;
            if back <= 0.0 {
                break;
            }
            let p = vol.bullet(d, i, back);
            if !out(p) {
                break;
            }
            let (tx, ty) = v.at(p.0, p.1);
            let ty = ty - lift;
            c.disc(tx, ty, v.tile * (0.13 - k as f32 * 0.025), d.color, fade * (150 - k * 40) / 256);
        }
    }
    art.shots.draw(c, &g.content, vol.shot, hostile, turn, age / 30.0, sx as i32, sy as i32, &look);
}

/// Combat flashes and floating numbers, over everything.
fn rest(c: &mut Canvas, art: &Art, g: &Game, v: &View, now: f64) {
    // Combat flashes over the bullets: muzzle flashes, casts, bullets striking.
    let me = g.me_at(1.0);
    for fx in g.vfx.iter().filter(|fx| fx.overlay() && !matches!(fx.kind, crate::vfx::VfxKind::Burst(k) if crate::props::big_burst(k))) {
        let (x, y) = if fx.on_me { me } else { (fx.x, fx.y) };
        if !v.sees(x, y) {
            continue;
        }
        let (sx, sy) = v.at(x, y);
        if let crate::vfx::VfxKind::Gone(kind) = fx.kind {
            // A device going: its "gone" burst, played over `GONE_SECS` at its feet.
            if let Some(b) = art.props.gone(&g.content.device(kind).id) {
                art.props.burst(c, b, sx, sy + 0.4 * v.tile, v.tile, fx.t(now));
            }
            continue;
        }
        combat_flash(c, art, v, fx, fx.t(now), sx, sy);
    }

    for f in &g.floats {
        let age = (now - f.at) as f32;
        if age < 0.0 {
            continue;
        }
        let (sx, sy) = v.at(f.x, f.y);
        let font = if f.small { &art.small } else { &art.body };
        let lift = if f.small { 1.4 } else { 1.8 };
        c.label(font, sx as i32 - font.width(&f.text) / 2, (sy - lift * v.tile - age * 28.0) as i32, &f.text, f.color);
    }
}

/// One combat flash, drawn with discs and rings so it takes the shot's colour at any size.
fn combat_flash(c: &mut Canvas, art: &Art, v: &View, fx: &crate::vfx::Vfx, t: f32, sx: f32, sy: f32) {
    use crate::vfx::VfxKind;
    let tile = v.tile;
    let fade = 1.0 - t;
    match fx.kind {
        VfxKind::Muzzle(color, aim) => {
            // The flash (PVFX scifi/muzzle-flash, turned to the shot) at the weapon's tip.
            let (dx, dy) = screen_dir(aim, v);
            let k = muzzle(dx, dy) / 0.55;
            let (x, y) = (sx + dx * 0.5 * k * tile, sy + dy * 0.5 * k * tile);
            if let Some(m) = &art.props.muzzle {
                let f = m.facing_frame(dy.atan2(dx));
                m.draw(c, f, x.round() as i32, y.round() as i32, tile, 1.0, &Look { alpha: (256.0 * fade) as u32, ..Look::PLAIN });
            } else {
                c.disc(x, y, tile * 0.2, color, (256.0 * fade) as u32);
            }
        }
        VfxKind::Burst(k) => {
            // Bursts on a character sit at its feet (a position is the middle of a body); a
            // smite lands where the bolt struck.
            let foot = if k == crate::props::SMITE || (crate::props::FX_HIT_0..crate::props::FX_CAST_0).contains(&k) { 0.0 } else { 0.4 * tile };
            if !art.props.burst(c, k, sx, sy + foot, tile, t) {
                c.ring(sx, sy, tile * (0.3 + 0.6 * t), 2.0, 0xFFF2C0, (200.0 * fade) as u32);
            }
        }
        _ => {}
    }
}

/// How wide an aura's emblem is drawn under the player it rides on, in tiles.
const AURA_TILES: f32 = 1.6;

/// A device's art (`tools/import_vfx.py`), standing at (x, y): a ground effect stretched to what
/// it reaches, or an upright thing (a grenade, a turret, a spirit) at its own size. `t`: seconds
/// into its animation (below 0: its first frame). Returns the top of the art, or None when the
/// device has no art.
pub(crate) fn device_art(c: &mut Canvas, props: &crate::props::Props, def: &lw_shared::device::DeviceDef, x: i32, y: i32, tile: f32, t: f64, flash: u32, aim: Option<f32>) -> Option<i32> {
    let (p, fit) = props.device(&def.id)?;
    // An aura riding on a player (Valor, Warding, set and ring auras) is a small emblem at its
    // feet, not art the size of what it reaches (Austin 2026-12-18: a 10-tile rune circle
    // followed a player and hid shots and enemies). What it reaches is unchanged.
    let rider = def.motion == lw_shared::device::FOLLOW && def.hp == 0;
    let grow = if rider {
        // Upright rider art (the Warding dome) only ever shrinks to the emblem size.
        let g = (AURA_TILES / p.wide().max(0.1)).max(0.2);
        if fit { g } else { g.min(1.0) }
    } else if fit {
        let reach = def.pulse.map(|p| p.radius_x10).or(def.trigger.map(|t| t.1)).unwrap_or(def.radius_x10 as u16) as f32 / 10.0;
        (2.0 * reach / p.wide().max(0.1)).max(0.2)
    } else {
        1.0
    };
    // Readable from above (Austin, 2026-12-15: an aura covered the whole fight): art stretched
    // over what it reaches is see-through, and so is art riding on a player with no body of its
    // own, so the fight under it always shows. A summoned thing with a body is drawn whole (its
    // art carries its own see-through where it is a spirit).
    let alpha = if rider { if fit { 90 } else { 150 } } else if fit { 110 } else { 256 };
    let look = Look { white: flash, alpha, ..Look::PLAIN };
    // Art whose frames are facings shows the one facing `aim` (screen radians), else the camera.
    let f = if p.facings > 0 { p.facing_frame(aim.unwrap_or(std::f32::consts::FRAC_PI_2)) } else if t < 0.0 { 0 } else { p.frame_at(t) };
    p.draw(c, f, x, y, tile, grow, &look);
    Some(y - (p.rise() * grow * tile) as i32)
}

/// Where a nameplate `w` x `h` centred on `cx` goes: at `y`, or a line higher for each plate
/// already placed that it would cover (at most four lines up).
fn plate_y(plates: &[(i32, i32, i32, i32)], cx: i32, w: i32, h: i32, y: i32) -> i32 {
    let mut ny = y;
    for _ in 0..4 {
        if !plates.iter().any(|&(px, py, pw, ph)| cx - w / 2 < px + pw && px < cx + w / 2 && ny < py + ph && py < ny + h) {
            break;
        }
        ny -= h;
    }
    ny
}

#[test]
fn close_nameplates_do_not_stack() {
    // Two enemies a few pixels apart: the second name moves up a line; a far one stays.
    let placed = [(100 - 40, 50, 80, 12)];
    assert_eq!(plate_y(&placed, 110, 90, 12, 52), 28);
    assert_eq!(plate_y(&placed, 400, 90, 12, 52), 52);
    let two = [(60, 50, 80, 12), (60, 38, 80, 12)];
    assert_eq!(plate_y(&two, 100, 80, 12, 50), 26);
}

/// Size of an enemy status icon cell (canvas pixels).
const STATUS_CELL: i32 = 14;

/// Up to three status icons in a row (shown bits, `status::SHOWN` order), then "+N". `at` is the
/// row's left end and vertical middle, or its centre when `centred`.
fn status_row(c: &mut Canvas, art: &Art, bits: u32, at: (i32, i32), centred: bool) {
    use lw_shared::status;
    let list: Vec<u8> = status::shown_list(bits).collect();
    let shown = list.len().min(3) as i32;
    let more = list.len() as i32 - shown;
    let plus = if more > 0 { format!("+{more}") } else { String::new() };
    let width = shown * (STATUS_CELL + 2) - 2 + if more > 0 { 3 + art.tag.width(&plus) } else { 0 };
    let (mut x, y) = (if centred { at.0 - width / 2 } else { at.0 }, at.1 - STATUS_CELL / 2);
    for &s in list.iter().take(3) {
        let bad = !status::positive(s);
        c.fill(x, y, STATUS_CELL, STATUS_CELL, 0x0A0E14);
        c.outline(x, y, STATUS_CELL, STATUS_CELL, if bad { 0xC83A2E } else { 0x3A9A5A });
        match art.status_icons.get(s as usize).filter(|sp| sp.bounds().is_some()) {
            Some(sp) => c.blit_scaled(sp, x + STATUS_CELL / 2, y + STATUS_CELL / 2, (STATUS_CELL - 2) as f32 / sp.w.max(sp.h).max(1) as f32, &Look::PLAIN),
            None => c.fill(x + 3, y + 3, STATUS_CELL - 6, STATUS_CELL - 6, status::COLORS[s as usize]),
        }
        x += STATUS_CELL + 2;
    }
    if more > 0 {
        art.tag(c, x + 1 + art.tag.width(&plus) / 2, y + (STATUS_CELL - art.tag.line) / 2, &plus, 0xFFFFFF);
    }
}

/// A monster's Hex (0-100) as a thin violet bar centred on `cx`.
fn hex_meter(c: &mut Canvas, cx: i32, y: i32, w: i32, hex: u8, now: f64) {
    use lw_shared::class::{HEX_CURSE_AT, HEX_MAX, HEX_PETRIFY_AT};
    let hex = hex.min(HEX_MAX) as i32;
    let full = hex >= HEX_PETRIFY_AT as i32;
    c.fill(cx - w / 2 - 1, y - 1, w + 2, 5, 0x05080C);
    let col = if full { if (now * 6.0).sin() > 0.0 { 0xF0A8FF } else { 0xC070F0 } } else if hex >= HEX_CURSE_AT as i32 { 0xB060E0 } else { 0x7A4AA8 };
    c.fill(cx - w / 2, y, w * hex / HEX_MAX as i32, 3, col);
    c.fill(cx - w / 2 + w * HEX_CURSE_AT as i32 / HEX_MAX as i32, y - 1, 1, 5, 0xE8E0F0);
}

fn health_bar(c: &mut Canvas, cx: i32, y: i32, w: i32, hp31: u8, color: u32) {
    c.fill(cx - w / 2 - 1, y - 1, w + 2, 6, 0x05080C);
    c.fill(cx - w / 2, y, w * hp31 as i32 / 31, 4, color);
}

/// Clan members' outline glow and name colour: light blue (friends are green).
pub const CLAN_GLOW: u32 = 0x4FB8FF;
pub const CLAN_TAG: u32 = 0x8FD8FF;

/// Seconds a chat bubble stays over a speaker's head.
const BUBBLE_SECS: f64 = 6.0;

/// Chat bubbles: what each player nearby said last, small and see-through over their head.
pub fn bubbles(c: &mut Canvas, art: &Art, g: &Game, v: &View, now: f64, alpha: f64, filter: bool) {
    use lw_protocol::chat::KIND_WORLD;
    let past = g.past_tick(now);
    let font = &art.tag;
    let mut done: Vec<u16> = Vec::new();
    for l in g.chat.iter().rev().take_while(|l| now - l.at < BUBBLE_SECS) {
        if l.kind != KIND_WORLD || done.contains(&l.id) {
            continue;
        }
        done.push(l.id);
        let (x, y) = if l.id == g.id {
            g.me_at(alpha)
        } else if let Some(e) = g.ents.get(&l.id) {
            e.at(past)
        } else {
            continue;
        };
        if !v.sees(x, y) {
            continue;
        }
        let (sx, sy) = v.at(x, y);
        let text = if filter { crate::chat::mask(&l.text) } else { l.text.clone() };
        let mut rows = crate::chat::wrap(font, "", &text, 150);
        if rows.len() > 3 {
            rows.truncate(3);
            rows[2].push_str("...");
        }
        let w = rows.iter().map(|r| font.width(r)).max().unwrap_or(0) + 10;
        let h = rows.len() as i32 * font.line + 6;
        let (bx, by) = (sx as i32 - w / 2, (sy - 1.45 * v.tile) as i32 - h);
        // Fades in its last half second.
        let fade = ((BUBBLE_SECS - (now - l.at)) / 0.5).clamp(0.0, 1.0);
        let a = (170.0 * fade) as u32;
        c.shade(bx + 1, by, w - 2, h, 0xF4F1E8, a);
        c.shade(bx, by + 1, 1, h - 2, 0xF4F1E8, a);
        c.shade(bx + w - 1, by + 1, 1, h - 2, 0xF4F1E8, a);
        // The tail, pointing down at the speaker.
        for k in 0..4 {
            c.shade(sx as i32 - 3 + k, by + h + k, 7 - 2 * k, 1, 0xF4F1E8, a);
        }
        if fade > 0.3 {
            for (i, r) in rows.iter().enumerate() {
                c.text(font, bx + 5, by + 3 + i as i32 * font.line, r, 0x14181F);
            }
        }
    }
}

/// Waystone `i` of the realm you are in, standing on its tile's middle (sx, sy): its crystal,
/// faded until you have reached it, and its name over it while you stand by it.
fn draw_waystone(c: &mut Canvas, art: &Art, g: &Game, v: &View, now: f64, i: u8, sx: i32, sy: i32) {
    let Some(k) = g.map.realm_of(g.pos) else { return };
    let Some(w) = g.map.realm_waystones(k).nth(i as usize) else { return };
    let reached = g.waystones & (1u64 << i) != 0;
    let look = if reached { Look::PLAIN } else { Look { alpha: 150, ..Look::PLAIN } };
    let t = v.tile;
    match &art.props.waystone {
        Some(p) => p.draw(c, p.frame_at(now + i as f64 * 0.41), sx, sy + (0.3 * t) as i32, t, 1.0, &look),
        None => c.disc(sx as f32, sy as f32 - 0.5 * t, 0.4 * t, crate::ui::WAYSTONE_LIT, look.alpha),
    }
    if g.pos.dist2(w.center()) <= lw_shared::fx::sq(lw_shared::terrain::WAYSTONE_REACH) {
        art.tag(c, sx, sy - (2.2 * t) as i32 - art.tag.line, w.name(), crate::ui::WAYSTONE_LIT);
    }
}

#[cfg(test)]
mod device_art_tests {
    use super::*;
    use lw_shared::content::Content;
    use std::path::Path;

    fn pack() -> (Content, crate::props::Props) {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        (Content::load(&dir).unwrap(), crate::props::Props::load(&dir.join("sprites")))
    }

    /// Amendment P121-A section 8: no device may fall back to the plain bead (a circle as the
    /// thing itself). Every device but a telegraph (`mark`, drawn as its shape on purpose) has
    /// a skin or art in the props index.
    #[test]
    fn every_device_has_art() {
        let (content, props) = pack();
        let bare: Vec<&str> = content.devices.iter().filter(|d| d.mark.is_none() && d.skin.is_none() && props.device(&d.id).is_none()).map(|d| d.id.as_str()).collect();
        assert!(bare.is_empty(), "devices drawn as a plain circle: {bare:?}");
    }

    /// Physical objects read as objects: upright art about a tile, never stretched to a reach,
    /// and nothing upright as large as the old Aura of Warding dome.
    #[test]
    fn objects_are_object_sized() {
        let (content, props) = pack();
        for d in &content.devices {
            let Some((p, fit)) = props.device(&d.id) else { continue };
            if d.motion == lw_shared::device::THROWN {
                assert!(!fit && p.rise() >= 0.35 && p.rise() <= 1.0, "{}: a thrown thing {} tiles tall", d.id, p.rise());
            }
            // A dungeon objective is scenery and may stand larger.
            if !fit && d.objective == 0 {
                assert!(p.rise() <= 2.4 && p.wide() <= 2.6, "{}: upright art {} x {} tiles", d.id, p.wide(), p.rise());
            }
        }
    }

    /// Draws every device with art on grass, a tile grid for scale, its ring (reach, trigger
    /// or, for a thrown one, a sample blast) under it, as the game does. LOTL_DEVICE_SHOTS=dir
    /// saves the sheets as PNGs for looking at; otherwise it only checks that something shows.
    #[test]
    fn device_sheet_draws() {
        let (content, mut props) = pack();
        const TILE: f32 = 48.0;
        props.rescale(TILE as i32);
        let ids: Vec<&lw_shared::device::DeviceDef> = content.devices.iter().filter(|d| d.mark.is_none() && props.device(&d.id).is_some()).collect();
        let per = 8;
        let cell = (4.0 * TILE) as i32;
        let out = std::env::var("LOTL_DEVICE_SHOTS").ok();
        for (sheet, chunk) in ids.chunks(per * 2).enumerate() {
            let mut c = Canvas::new(cell as usize * per, cell as usize * 2);
            c.fill(0, 0, c.w as i32, c.h as i32, 0x3C5A34);
            for x in (0..c.w as i32).step_by(TILE as usize) {
                c.fill(x, 0, 1, c.h as i32, 0x46663E);
            }
            for y in (0..c.h as i32).step_by(TILE as usize) {
                c.fill(0, y, c.w as i32, 1, 0x46663E);
            }
            for (i, d) in chunk.iter().enumerate() {
                let (x, y) = ((i % per) as i32 * cell + cell / 2, (i / per) as i32 * cell + cell * 3 / 4);
                let ring = d.trigger.map(|t| t.1).or(d.pulse.map(|p| p.radius_x10)).unwrap_or(if d.motion == lw_shared::device::THROWN { 15 } else { 0 });
                if ring > 0 {
                    c.ring(x as f32, y as f32, (ring as f32 / 10.0 * TILE).min(cell as f32 * 0.48), 1.5, d.color, 70);
                }
                c.disc(x as f32, y as f32, d.radius_x10 as f32 / 10.0 * TILE * 0.8, 0x000000, 50);
                let before = c.px.clone();
                let t = if d.motion == lw_shared::device::THROWN { -1.0 } else { 0.4 };
                device_art(&mut c, &props, d, x, y, TILE, t, 0, None).unwrap();
                assert!(c.px != before, "{}: its art drew nothing", d.id);
            }
            if let Some(dir) = &out {
                let names: Vec<&str> = chunk.iter().map(|d| d.id.as_str()).collect();
                std::fs::write(Path::new(dir).join(format!("devices-{sheet:02}.png")), lw_draw::png::encode_rgb(c.w, c.h, &c.px)).unwrap();
                std::fs::write(Path::new(dir).join(format!("devices-{sheet:02}.txt")), names.join("\n")).unwrap();
            }
        }
    }

    /// FX-006: every burst, status loop and mark drawn on a stand-in body (the training dummy)
    /// at 48 px a tile, on its layer and at the point the game anchors it, five moments across
    /// its life per row. LOTL_FX_SHOTS=dir saves fx.png and fx.txt (a row's name per line).
    #[test]
    fn fx_sheet_draws() {
        use crate::props::{BURSTS, FX_CAST_0, FX_HIT_0, MARK_FX, SMITE, STATUS_FX};
        let (_, mut props) = pack();
        const TILE: f32 = 48.0;
        props.rescale(TILE as i32);
        // (name, kind 0 burst / 1 self loop / 2 mark / 3 muzzle, index, under the body)
        let mut rows: Vec<(String, u8, usize, bool)> = vec![];
        for (i, (n, _, _)) in BURSTS.iter().enumerate() {
            rows.push((format!("{n} (burst)"), 0, i, false));
        }
        for (i, (n, _)) in STATUS_FX.iter().enumerate() {
            rows.push((format!("{n} (on you)"), 1, i, matches!(i, crate::props::SF_HASTE | crate::props::SF_POWER | crate::props::SF_BERSERK | crate::props::SF_REGEN)));
        }
        for (i, (n, _, _)) in MARK_FX.iter().enumerate() {
            rows.push((format!("{n} (mark on others)"), 2, i, false));
        }
        rows.push(("fx-muzzle (facing right)".into(), 3, 0, false));
        let cell = (2.5 * TILE) as i32;
        let high = (3.0 * TILE) as i32;
        let mut c = Canvas::new(cell as usize * 5, high as usize * rows.len());
        c.fill(0, 0, c.w as i32, c.h as i32, 0x3C5A34);
        for x in (0..c.w as i32).step_by(TILE as usize) {
            c.fill(x, 0, 1, c.h as i32, 0x46663E);
        }
        let body = props.device("decoy").map(|(p, _)| p);
        for (r, (name, kind, i, under)) in rows.iter().enumerate() {
            c.fill(0, r as i32 * high, c.w as i32, 1, 0x223322);
            for k in 0..5 {
                let t = k as f32 / 5.0 + 0.05;
                let (x, y) = (k * cell + cell / 2, r as i32 * high + (1.7 * TILE) as i32);
                let feet = y + (0.4 * TILE) as i32;
                let draw_body = |c: &mut Canvas| {
                    if let Some(b) = body {
                        b.draw(c, 0, x, feet, TILE, 1.0, &Look::PLAIN);
                    }
                };
                if !under {
                    draw_body(&mut c);
                }
                let before = c.px.clone();
                let ok = match kind {
                    0 => {
                        let w = *i as u8;
                        let foot = if w == SMITE || (FX_HIT_0..FX_CAST_0).contains(&w) { 0.0 } else { 0.4 * TILE };
                        props.burst(&mut c, w, x as f32, y as f32 + foot, TILE, t)
                    }
                    1 if *i == crate::props::SF_STUN => props.status_fx(&mut c, *i, x, y - (0.9 * TILE) as i32, TILE, t as f64 * 1.3, 256),
                    1 => props.status_fx(&mut c, *i, x, feet + (0.05 * TILE) as i32, TILE, t as f64 * 1.3, 140),
                    2 => props.marks(&mut c, 1 << i, x, feet + (0.05 * TILE) as i32, TILE, t as f64 * 1.3),
                    _ => {
                        let m = props.muzzle.as_ref().unwrap();
                        m.draw(&mut c, m.facing_frame(0.0), x + (0.5 * 0.9 * TILE) as i32, y, TILE, 1.0, &Look::PLAIN);
                        true
                    }
                };
                assert!(ok && c.px != before, "{name}: drew nothing");
                if *under {
                    draw_body(&mut c);
                }
            }
        }
        if let Ok(dir) = std::env::var("LOTL_FX_SHOTS") {
            std::fs::write(Path::new(&dir).join("fx.png"), lw_draw::png::encode_rgb(c.w, c.h, &c.px)).unwrap();
            std::fs::write(Path::new(&dir).join("fx.txt"), rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>().join("\n")).unwrap();
        }
    }

    /// REV-005: the big bursts (novas, pillars, the grenade's smoke) must not hide enemy
    /// bullets. A 2560 x 1369 combat scene at 48 px a tile: four rings of enemy shots crossing
    /// you while the seven big bursts go off round you, drawn at five moments of their lives,
    /// with and without the bullets. A bullet counts as seen when the picture with it differs
    /// from the one without it on at least a third of the pixels it covers with nothing else on
    /// screen. LOTL_FX_SHOTS=dir saves combat-N.png.
    #[test]
    fn big_bursts_leave_bullets_visible() {
        use crate::game::{Game, Vol};
        use crate::vfx::{Vfx, VfxKind};
        use lw_shared::fx::{V2, ONE};
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let mut g = Game::for_test(2);
        let mut art = crate::assets::Art::load(&dir, g.content.clone());
        const TILE: f32 = 48.0;
        art.rescale(TILE as i32);
        let (w, h) = (2560usize, 1369usize);
        let me = g.me_at(1.0);
        let present = g.present_tick(1.0);
        let view = View::new(me.0, me.1, TILE, w as f32, h as f32, 0);
        let rings = |age: f32| -> Vec<Vol> {
            [(-6.0f32, -4.0f32, 19u16), (6.0, -4.0, 21), (-6.0, 4.0, 21), (6.0, 4.0, 19)]
                .iter()
                .enumerate()
                .map(|(k, &(dx, dy, shot))| Vol {
                    origin: V2 { x: ((me.0 + dx) * ONE as f32) as i32, y: ((me.1 + dy) * ONE as f32) as i32 },
                    start: present - age as f64 - k as f64 * 3.0,
                    base: (k as u16).wrapping_mul(1500),
                    spread: (65536 / 16) as u16,
                    count: 16,
                    shot,
                    flags: lw_protocol::VF_HOSTILE,
                    live: u64::MAX,
                    delayed: false,
                    mine: false,
                    other: false,
                    flashed: true,
                    struck: 0,
                })
                .collect()
        };
        let draw = |g: &Game, now: f64| {
            let mut c = Canvas::new(w, h);
            world(&mut c, &art, g, &view, now, 1.0, 256, false, 256, 256, BARS_FRIENDS);
            c.px
        };
        let out = std::env::var("LOTL_FX_SHOTS").ok();
        let mut worst = 1.0f32;
        for (n, t) in [0.1f64, 0.3, 0.5, 0.7, 0.9].iter().enumerate() {
            // Bullets alone, then bursts alone, then both.
            g.vols = rings(12.0);
            g.vfx.clear();
            let bare = { let v = std::mem::take(&mut g.vols); let px = draw(&g, 100.0); g.vols = v; px };
            let shots = draw(&g, 100.0);
            g.vfx = (0..=crate::props::GRENADE_BLAST)
                .map(|k| {
                    let a = k as f32 * 0.9;
                    let mut f = Vfx::new(VfxKind::Burst(k), me.0 + a.cos() * 2.5, me.1 + a.sin() * 2.0, 0.0);
                    f.at = 100.0 - t * f.secs();
                    f
                })
                .collect();
            let fx = { let v = std::mem::take(&mut g.vols); let px = draw(&g, 100.0); g.vols = v; px };
            let both = draw(&g, 100.0);
            // Bullet pixels: where the bullets changed the bare scene; seen where they still change the burst scene.
            let mut covered = 0usize;
            let mut hidden = 0usize;
            for i in 0..bare.len() {
                if bare[i] != shots[i] {
                    let d = |a: u32, b: u32| (0..3).map(|s| ((a >> (8 * s)) as i32 & 255).abs_diff((b >> (8 * s)) as i32 & 255)).sum::<u32>();
                    if fx[i] != bare[i] {
                        covered += 1;
                        if d(both[i], fx[i]) < 30 {
                            hidden += 1;
                        }
                    }
                }
            }
            let seen = 1.0 - hidden as f32 / covered.max(1) as f32;
            println!("t {t:.1}: bullet pixels under bursts {covered}, still visible {:.0}%", seen * 100.0);
            worst = worst.min(seen);
            if let Some(d) = &out {
                std::fs::write(Path::new(d).join(format!("combat-{n}.png")), lw_draw::png::encode_rgb(w, h, &both)).unwrap();
            }
        }
        assert!(worst >= 0.6, "big bursts hide bullets: only {:.0}% of bullet pixels under them still show", worst * 100.0);
    }

    /// LOTL_FX_SHOTS=dir saves turrets.png and turrets.txt.
    #[test]
    fn turret_looks_draw() {
        // Austin's turret sheet: every Sentry look, eight of each in a ring round an enemy, so
        // each faces it from another side, drawn by the real renderer.
        use crate::game::{Ent, Game};
        use lw_protocol::{device_bits, monster_bits, DEVICE_BASE, MONSTER_BIT};
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let mut g = Game::for_test(2);
        let mut art = crate::assets::Art::load(&dir, g.content.clone());
        const TILE: f32 = 48.0;
        art.rescale(TILE as i32);
        let (w, h) = (2560usize, 1369usize);
        let me = g.me_at(1.0);
        let present = g.present_tick(1.0);
        let view = View::new(me.0, me.1 + 60.0, TILE, w as f32, h as f32, 0);
        let kinds: Vec<u16> = (0..g.content.devices.len() as u16).filter(|&k| g.content.devices[k as usize].id.starts_with("turret")).collect();
        assert_eq!(kinds.len(), 8, "the ballista and seven looks");
        g.ents.clear();
        g.devices.clear();
        for (n, &k) in kinds.iter().enumerate() {
            let (cx, cy) = (me.0 - 21.0 + (n % 4) as f32 * 12.0, me.1 + 60.0 - 6.0 + (n / 4) as f32 * 12.0);
            g.ents.insert(MONSTER_BIT | n as u16, Ent::still(monster_bits(31, false, false, 0, 0, 0), 0, cx, cy, present));
            for f in 0..8 {
                let a = f as f32 * std::f32::consts::FRAC_PI_4;
                let id = DEVICE_BASE + (n * 8 + f) as u16;
                g.devices.insert(id, Ent::still(device_bits(31, k, true), 0, cx + 3.5 * a.cos(), cy + 3.5 * a.sin(), present));
            }
        }
        let mut c = Canvas::new(w, h);
        world(&mut c, &art, &g, &view, 100.0, 1.0, 256, false, 256, 256, BARS_FRIENDS);
        if let Ok(d) = std::env::var("LOTL_FX_SHOTS") {
            std::fs::write(Path::new(&d).join("turrets.png"), lw_draw::png::encode_rgb(w, h, &c.px)).unwrap();
            let names: Vec<&str> = kinds.iter().map(|&k| g.content.devices[k as usize].id.as_str()).collect();
            std::fs::write(Path::new(&d).join("turrets.txt"), names.join("\n")).unwrap();
        }
    }

    /// FX-008/009: every gun round and every special unique's own shot, drawn by the game's
    /// renderer in flight (a 2560 x 1369 view at 48 px a tile, three columns of shots flying
    /// right). LOTL_FX_SHOTS=dir saves shots.png and shots.txt (the ids, column by column).
    #[test]
    fn shot_sheet_draws() {
        use crate::game::{Game, Vol};
        use lw_shared::fx::{V2, ONE};
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let mut g = Game::for_test(2);
        let mut art = crate::assets::Art::load(&dir, g.content.clone());
        const TILE: f32 = 48.0;
        art.rescale(TILE as i32);
        let (w, h) = (2560usize, 1369usize);
        let me = g.me_at(1.0);
        let present = g.present_tick(1.0);
        let view = View::new(me.0, me.1 + 60.0, TILE, w as f32, h as f32, 0);
        let ids: Vec<u16> = (0..g.content.shots.len() as u16).filter(|&k| {
            let id = &g.content.shots[k as usize].id;
            id.starts_with("ut-") || id.ends_with("-round") || id == "frag-shard"
        }).collect();
        let rows = (h as f32 / TILE / 1.0) as usize - 2;
        g.vols = ids
            .iter()
            .enumerate()
            .map(|(n, &shot)| {
                let (col, row) = (n / rows, n % rows);
                let (x, y) = (me.0 - 25.0 + col as f32 * 17.0, me.1 + 60.0 - 13.0 + row as f32);
                let d = g.content.shot(shot);
                // Far enough along to be clear of the gun, and not yet at its end.
                let age = (d.life as f32 * 0.4).max(2.0);
                Vol { origin: V2 { x: (x * ONE as f32) as i32, y: (y * ONE as f32) as i32 }, start: present - age as f64, base: 0, spread: 0, count: 1, shot, flags: 0, live: 1, delayed: false, mine: true, other: false, flashed: true, struck: 0 }
            })
            .collect();
        let mut c = Canvas::new(w, h);
        world(&mut c, &art, &g, &view, 100.0, 1.0, 256, false, 256, 256, BARS_FRIENDS);
        if let Ok(d) = std::env::var("LOTL_FX_SHOTS") {
            std::fs::write(Path::new(&d).join("shots.png"), lw_draw::png::encode_rgb(w, h, &c.px)).unwrap();
            let names: Vec<&str> = ids.iter().map(|&k| g.content.shots[k as usize].id.as_str()).collect();
            std::fs::write(Path::new(&d).join("shots.txt"), format!("{rows} per column\n{}", names.join("\n"))).unwrap();
        }
    }
}
