//! The live dungeon editor's in-game mode (EDIT-004), for admins: started from the admin
//! panel's Server tab while standing in a dungeon. A small palette sits at the top of the
//! view. Walls: the left button builds walls, the right button knocks walls down (the
//! dungeon's own walls too). Props: left places the chosen prop, right deletes the props on a
//! tile (its own scenery too). Ground: left paints the chosen ground, right puts the
//! generated ground back. Spawn: click a numbered spawn, then where it should stand.
//! Every action is an admin request (`AD_LAYOUT_*`): the server checks the account and the
//! edit, lays it for everyone inside and sends the layout back (`S_LAYOUT`); its answer is
//! shown on the palette. Nothing here changes the map by itself.
//!
//! Out in a realm, standing in a place (a prefab: a camp, a ruin, EDIT-009), the same palette
//! edits that place at every copy of it in every realm, and every new realm: Walls and Ground
//! (right puts the realm's own ground back), Props with Solid (right clears props and the
//! realm's scattered scenery off the tile) and Spawn, which moves one of its monster camps
//! (EDIT-010).

use crate::assets::Art;
use crate::game::Game;
use crate::render::View;
use crate::ui::{button, clip_text, inside, toggle, ACCENT, EMBER, FROST, MUTE, PANEL, SOFT};
use lw_draw::gfx::Canvas;
use lw_draw::platform::Events;
use lw_protocol::admin::*;
use lw_shared::fx::{FX_SHIFT, ONE};
use lw_shared::layout::{Anchor, At, Base, Edit, KINDS};
use lw_shared::terrain::{blocked, WALL};

const TOOLS: [&str; 4] = ["Walls", "Props", "Ground", "Spawn"];
const WALLS: usize = 0;
const PROPS: usize = 1;
const GROUND: usize = 2;
const SPAWN: usize = 3;
const SIZES: [u8; 3] = [1, 3, 5];

#[derive(Default)]
pub struct LayoutEdit {
    pub on: bool,
    tool: usize,
    kind: usize,
    prop: usize,
    size: usize,
    /// Props placed now block walking and shots (EDIT-007).
    block: bool,
    /// The spawn picked up by the Spawn tool.
    home: Option<u8>,
    /// The last tile changed while a button is held (and which), so a drag sends each tile once.
    last: Option<(i32, i32, bool)>,
    /// The instance's generated map (what edits count from), for the instance it was made for.
    base: Option<((u8, u32), Base)>,
}

fn req(op: u8, arg: u32, text: &str) -> AdminReq {
    AdminReq { op, target: 0, arg, text: text.to_string() }
}

impl LayoutEdit {
    /// Esc leaves edit mode.
    pub fn esc(&mut self) -> bool {
        std::mem::take(&mut self.on)
    }

    /// The palette and the clicks on the map. Returns the requests to send, and whether the
    /// mouse is over the palette (so nothing else takes the click).
    pub fn frame(&mut self, c: &mut Canvas, art: &Art, g: &mut Game, ev: &Events, view: &View, view_w: i32, busy: bool, now: f64) -> (Vec<AdminReq>, bool) {
        let mut out = Vec::new();
        if !self.on {
            return (out, false);
        }
        // Only inside a dungeon the server has told us about, or in a realm place.
        let Some(((slot, seed), kind)) = g.carved().zip(g.dungeon) else {
            return match g.place_here() {
                Some(site) => self.place_frame(c, art, g, ev, view, view_w, busy, now, site),
                None => {
                    self.on = false;
                    (out, false)
                }
            };
        };
        let style = g.content.dungeon(kind).style;
        if self.base.as_ref().is_none_or(|(k, _)| *k != (slot, seed)) {
            self.base = g.map.generated_base(slot as usize, seed as u64, style).map(|b| ((slot, seed), b));
            self.home = None;
        }
        let props = art.decor.style_names(style);
        let small = &art.small;

        // The palette.
        let (w, h) = (880.min(view_w - 16), 66);
        let (x, y) = ((view_w - w) / 2, 8);
        c.shade(x, y, w, h, PANEL, 235);
        c.outline(x, y, w, h, ACCENT);
        let over = inside(ev, x, y, w, h);
        let name = &g.content.dungeon(kind).name;
        c.text(small, x + 10, y + 8, &clip_text(small, &format!("Layout: {name}"), 200), FROST);
        let mut bx = x + 10;
        let by = y + 32;
        for (i, t) in TOOLS.iter().enumerate() {
            if toggle(c, small, ev, bx, by, 62, 26, t, self.tool == i, true) {
                (self.tool, self.home) = (i, None);
            }
            bx += 66;
        }
        bx += 6;
        let choice: Option<(String, usize)> = match self.tool {
            GROUND => Some((KINDS[self.kind % KINDS.len()].0.to_string(), KINDS.len())),
            PROPS if !props.is_empty() => Some((props[self.prop % props.len()].clone(), props.len())),
            _ => None,
        };
        if let Some((label, n)) = choice {
            let cur = if self.tool == GROUND { &mut self.kind } else { &mut self.prop };
            if button(c, small, ev, bx, by, 26, 26, "<", true) {
                *cur = (*cur + n - 1) % n;
            }
            c.text(small, bx + 32, by + 5, &clip_text(small, &label, 130), SOFT);
            if button(c, small, ev, bx + 166, by, 26, 26, ">", true) {
                *cur = (*cur + 1) % n;
            }
        }
        bx += 198;
        if matches!(self.tool, WALLS | GROUND) {
            let s = SIZES[self.size % SIZES.len()];
            if button(c, small, ev, bx, by, 54, 26, &format!("{s}x{s}"), true) {
                self.size = (self.size + 1) % SIZES.len();
            }
        }
        if self.tool == PROPS && toggle(c, small, ev, bx, by, 62, 26, "Solid", self.block, true) {
            self.block = !self.block;
        }
        let right = x + w - 10;
        let mut rx = right;
        for (label, k) in [("Exit", 0), ("Revert", 1), ("Save", 2), ("Undo", 3)] {
            let bw = 58;
            rx -= bw;
            if button(c, small, ev, rx, by, bw, 26, label, true) {
                match k {
                    0 => self.on = false,
                    1 => out.push(req(AD_LAYOUT_REVERT, 0, "")),
                    2 => out.push(req(AD_LAYOUT_SAVE, 0, "")),
                    _ => out.push(req(AD_LAYOUT_UNDO, LAYOUT_LAST, "")),
                }
            }
            rx -= 4;
        }
        // The server's latest answer (a refusal says why), else what the buttons do.
        let answer = g.chat.iter().rev().take(8).find(|l| l.kind == lw_protocol::chat::KIND_NOTICE && l.text.starts_with("Layout") && now - l.at < 8.0);
        let (hint, col) = match answer {
            Some(l) => (l.text.as_str(), if l.text.contains("saved") || l.text.contains("back") { ACCENT } else { EMBER }),
            None => (
                match self.tool {
                    WALLS => "Left: build wall   Right: knock wall down",
                    PROPS if self.block => "Left: place solid prop   Right: delete props",
                    PROPS => "Left: place prop   Right: delete props",
                    GROUND => "Left: paint ground   Right: original ground",
                    _ if self.home.is_some() => "Click where the spawn should stand",
                    _ => "Click a numbered spawn to pick it up",
                },
                MUTE,
            ),
        };
        c.text(small, x + 220, y + 8, &clip_text(small, hint, w - 230), col);

        // The map under the mouse.
        let Some((_, base)) = self.base.as_ref() else { return (out, over) };
        let pocket = &g.map.pockets[slot as usize];
        let (px, py) = pocket.corner;
        if self.tool == SPAWN {
            for (j, hm) in pocket.homes.iter().enumerate() {
                let (sx, sy) = view.at(hm.x as f32 / ONE as f32, hm.y as f32 / ONE as f32);
                let col = if self.home == Some(j as u8) { FROST } else { 0xFF9A3A };
                c.outlined(small, sx as i32 - 4, sy as i32 - 8, &j.to_string(), col);
            }
        }
        if over || busy {
            self.last = None;
            return (out, over);
        }
        let (wx, wy) = view.world(ev.mouse.0 as f32, ev.mouse.1 as f32);
        let (tx, ty) = (wx.floor() as i32 - px, wy.floor() as i32 - py);
        if tx < 1 || ty < 1 || tx > base.w - 2 || ty > base.h - 2 {
            return (out, false);
        }
        let s = if matches!(self.tool, WALLS | GROUND) { SIZES[self.size % SIZES.len()] as i32 } else { 1 };
        let half = s / 2;
        // The brush, on the map.
        let corners = [(tx - half, ty - half), (tx + half + 1, ty - half), (tx + half + 1, ty + half + 1), (tx - half, ty + half + 1)];
        let pts: Vec<(f32, f32)> = corners.iter().map(|&(cx, cy)| view.at((px + cx) as f32, (py + cy) as f32)).collect();
        for k in 0..4 {
            let (a, b) = (pts[k], pts[(k + 1) % 4]);
            let steps = ((b.0 - a.0).abs().max((b.1 - a.1).abs()) as i32).max(1);
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                c.fill((a.0 + (b.0 - a.0) * t) as i32, (a.1 + (b.1 - a.1) * t) as i32, 2, 2, if ev.rmb { EMBER } else { ACCENT });
            }
        }
        let (left, rightb) = (ev.lmb || ev.click, ev.rmb);
        if !left && !rightb {
            self.last = None;
            return (out, false);
        }
        // A held button changes each tile once.
        if self.last == Some((tx, ty, rightb)) {
            return (out, false);
        }
        self.last = Some((tx, ty, rightb));
        let here = tx as u32 | (ty as u32) << 8;
        let (a, dx, dy) = Anchor::nearest(base, (tx, ty));
        let rect = |w: i32| At { from: a, x: dx - w / 2, y: dy - w / 2 };
        let tile_now = g.map.tile(px + tx, py + ty);
        let made = base.tiles[(ty * base.w + tx) as usize];
        let edit = match (self.tool, rightb) {
            (WALLS, false) => Some(Edit::Tile { at: rect(s), w: s as u8, h: s as u8, kind: WALL }),
            // Knocking a wall down: a wall someone built goes (its edit is taken out); the
            // dungeon's own wall becomes its usual floor.
            (WALLS, true) if blocked(tile_now) && !blocked(made) => {
                out.push(req(AD_LAYOUT_UNDO, here | LAYOUT_GROUND, ""));
                None
            }
            (WALLS, true) if (-half..=half).any(|dy| (-half..=half).any(|dx| blocked(g.map.tile(px + tx + dx, py + ty + dy)))) => Some(Edit::Tile { at: rect(s), w: s as u8, h: s as u8, kind: floor_of(base) }),
            (WALLS, true) => None,
            (PROPS, false) if !props.is_empty() && ev.click => Some(Edit::Prop { at: rect(1), sprite: props[self.prop % props.len()].clone(), block: self.block }),
            (PROPS, true) if pocket.props.iter().any(|&(x, y, _)| (x, y) == (px + tx, py + ty)) => {
                out.push(req(AD_LAYOUT_UNDO, here | LAYOUT_PROPS, ""));
                None
            }
            (PROPS, true) => Some(Edit::Bare { at: rect(1), w: 1, h: 1 }),
            (GROUND, false) => Some(Edit::Tile { at: rect(s), w: s as u8, h: s as u8, kind: KINDS[self.kind % KINDS.len()].1 }),
            (GROUND, true) => {
                out.push(req(AD_LAYOUT_UNDO, here | LAYOUT_GROUND, ""));
                None
            }
            (SPAWN, false) if ev.click => match self.home.take() {
                None => {
                    self.home = pocket.homes.iter().position(|hm| ((hm.x >> FX_SHIFT) - px - tx).abs() <= 1 && ((hm.y >> FX_SHIFT) - py - ty).abs() <= 1).map(|j| j as u8);
                    None
                }
                Some(j) => {
                    let (a, dx, dy) = if a == Anchor::Home(j) { (Anchor::Corner, tx - base.origin.0, ty - base.origin.1) } else { (a, dx, dy) };
                    Some(Edit::Spawn { home: j, at: At { from: a, x: dx, y: dy } })
                }
            },
            _ => None,
        };
        if let Some(e) = edit {
            out.push(req(AD_LAYOUT_EDIT, 0, &e.to_line()));
        }
        (out, false)
    }

    /// The palette and clicks in a realm place (EDIT-009): Walls and Ground, in tiles from the
    /// place's corner (`tile <kind|keep> corner x y w h`).
    fn place_frame(&mut self, c: &mut Canvas, art: &Art, g: &mut Game, ev: &Events, view: &View, view_w: i32, busy: bool, now: f64, site: usize) -> (Vec<AdminReq>, bool) {
        let mut out = Vec::new();
        let s = g.map.pois[site];
        let Some(d) = g.places.get(s.def as usize) else { return (out, false) };
        let (pw, ph) = (d.w as i32, d.h as i32);
        let (px, py) = s.corner;
        let props = art.decor.style_names(u8::MAX);
        let small = &art.small;
        let (w, h) = (880.min(view_w - 16), 66);
        let (x, y) = ((view_w - w) / 2, 8);
        c.shade(x, y, w, h, PANEL, 235);
        c.outline(x, y, w, h, ACCENT);
        let over = inside(ev, x, y, w, h);
        c.text(small, x + 10, y + 8, &clip_text(small, &format!("Place: {}", d.name), 200), FROST);
        let mut bx = x + 10;
        let by = y + 32;
        for (i, t) in TOOLS.iter().enumerate() {
            if toggle(c, small, ev, bx, by, 62, 26, t, self.tool == i, true) {
                (self.tool, self.home) = (i, None);
            }
            bx += 66;
        }
        bx += 6;
        let choice: Option<(String, usize)> = match self.tool {
            GROUND => Some((KINDS[self.kind % KINDS.len()].0.to_string(), KINDS.len())),
            PROPS if !props.is_empty() => Some((props[self.prop % props.len()].clone(), props.len())),
            _ => None,
        };
        if let Some((label, n)) = choice {
            let cur = if self.tool == GROUND { &mut self.kind } else { &mut self.prop };
            if button(c, small, ev, bx, by, 26, 26, "<", true) {
                *cur = (*cur + n - 1) % n;
            }
            c.text(small, bx + 32, by + 5, &clip_text(small, &label, 130), SOFT);
            if button(c, small, ev, bx + 166, by, 26, 26, ">", true) {
                *cur = (*cur + 1) % n;
            }
        }
        bx += 198;
        let sz = if matches!(self.tool, WALLS | GROUND) { SIZES[self.size % SIZES.len()] } else { 1 };
        if matches!(self.tool, WALLS | GROUND) && button(c, small, ev, bx, by, 54, 26, &format!("{sz}x{sz}"), true) {
            self.size = (self.size + 1) % SIZES.len();
        }
        if self.tool == PROPS && toggle(c, small, ev, bx, by, 62, 26, "Solid", self.block, true) {
            self.block = !self.block;
        }
        let mut rx = x + w - 10;
        for (label, k) in [("Exit", 0), ("Revert", 1), ("Save", 2), ("Undo", 3)] {
            rx -= 58;
            if button(c, small, ev, rx, by, 58, 26, label, true) {
                match k {
                    0 => self.on = false,
                    1 => out.push(req(AD_LAYOUT_REVERT, 0, "")),
                    2 => out.push(req(AD_LAYOUT_SAVE, 0, "")),
                    _ => out.push(req(AD_LAYOUT_UNDO, LAYOUT_LAST, "")),
                }
            }
            rx -= 4;
        }
        let answer = g.chat.iter().rev().take(8).find(|l| l.kind == lw_protocol::chat::KIND_NOTICE && l.text.starts_with("Layout") && now - l.at < 8.0);
        let (hint, col) = match answer {
            Some(l) => (l.text.as_str(), if l.text.contains("saved") || l.text.contains("back") { ACCENT } else { EMBER }),
            None => (
                match self.tool {
                    WALLS => "Every copy of this place: Left build wall   Right realm ground",
                    GROUND => "Every copy of this place: Left paint   Right realm ground",
                    PROPS if self.block => "Every copy: Left place solid prop   Right clear props",
                    PROPS => "Every copy: Left place prop   Right clear props",
                    _ if self.home.is_some() => "Click where the camp should stand",
                    _ => "Click a numbered camp to pick it up",
                },
                MUTE,
            ),
        };
        c.text(small, x + 220, y + 8, &clip_text(small, hint, w - 230), col);
        // The place's outline, so its edge is plain.
        let pts = [(0, 0), (pw, 0), (pw, ph), (0, ph)].map(|(cx, cy)| view.at((px + cx) as f32, (py + cy) as f32));
        for k in 0..4 {
            let (a, b) = (pts[k], pts[(k + 1) % 4]);
            let steps = ((b.0 - a.0).abs().max((b.1 - a.1).abs()) as i32).max(1);
            for i in (0..=steps).step_by(6) {
                let t = i as f32 / steps as f32;
                c.fill((a.0 + (b.0 - a.0) * t) as i32, (a.1 + (b.1 - a.1) * t) as i32, 2, 2, FROST);
            }
        }
        if self.tool == SPAWN {
            for (j, &(cx, cy)) in d.camps.iter().enumerate() {
                let (sx, sy) = view.at(px as f32 + cx as f32 + 0.5, py as f32 + cy as f32 + 0.5);
                let col = if self.home == Some(j as u8) { FROST } else { 0xFF9A3A };
                c.outlined(small, sx as i32 - 4, sy as i32 - 8, &j.to_string(), col);
            }
        }
        let camps = d.camps.clone();
        if over || busy {
            self.last = None;
            return (out, over);
        }
        let (wx, wy) = view.world(ev.mouse.0 as f32, ev.mouse.1 as f32);
        let (tx, ty) = (wx.floor() as i32 - px, wy.floor() as i32 - py);
        if tx < 0 || ty < 0 || tx >= pw || ty >= ph {
            return (out, false);
        }
        let sz = sz as i32;
        let half = sz / 2;
        let corners = [(tx - half, ty - half), (tx + half + 1, ty - half), (tx + half + 1, ty + half + 1), (tx - half, ty + half + 1)];
        let pts: Vec<(f32, f32)> = corners.iter().map(|&(cx, cy)| view.at((px + cx) as f32, (py + cy) as f32)).collect();
        for k in 0..4 {
            let (a, b) = (pts[k], pts[(k + 1) % 4]);
            let steps = ((b.0 - a.0).abs().max((b.1 - a.1).abs()) as i32).max(1);
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                c.fill((a.0 + (b.0 - a.0) * t) as i32, (a.1 + (b.1 - a.1) * t) as i32, 2, 2, if ev.rmb { EMBER } else { ACCENT });
            }
        }
        let (left, rightb) = (ev.lmb || ev.click, ev.rmb);
        if (!left && !rightb) || self.last == Some((tx, ty, rightb)) {
            if !left && !rightb {
                self.last = None;
            }
            return (out, false);
        }
        self.last = Some((tx, ty, rightb));
        let line = match (self.tool, rightb) {
            (WALLS | GROUND, true) => Some(format!("tile keep corner {} {} {sz} {sz}", tx - half, ty - half)),
            (WALLS, false) => Some(format!("tile wall corner {} {} {sz} {sz}", tx - half, ty - half)),
            (GROUND, false) => Some(format!("tile {} corner {} {} {sz} {sz}", KINDS[self.kind % KINDS.len()].0, tx - half, ty - half)),
            (PROPS, false) if ev.click && !props.is_empty() => Some(format!("prop {} corner {tx} {ty}{}", props[self.prop % props.len()], if self.block { " block" } else { "" })),
            (PROPS, true) => Some(format!("bare corner {tx} {ty} 1 1")),
            (SPAWN, false) if ev.click => match self.home.take() {
                None => {
                    self.home = camps.iter().position(|&(cx, cy)| (cx as i32 - tx).abs() <= 1 && (cy as i32 - ty).abs() <= 1).map(|j| j as u8);
                    None
                }
                Some(j) => Some(format!("spawn {j} corner {tx} {ty}")),
            },
            _ => None,
        };
        if let Some(l) = line {
            out.push(req(AD_LAYOUT_EDIT, 0, &l));
        }
        (out, false)
    }
}

/// The dungeon's usual floor: the commonest open ground on its generated map.
fn floor_of(base: &Base) -> u8 {
    let mut count = [0u32; 256];
    for &t in &base.tiles {
        if !blocked(t) {
            count[t as usize] += 1;
        }
    }
    let best = (0..256).max_by_key(|&k| (count[k], std::cmp::Reverse(k))).unwrap_or(0) as u8;
    if count[best as usize] == 0 { lw_shared::terrain::FLOOR } else { best }
}
