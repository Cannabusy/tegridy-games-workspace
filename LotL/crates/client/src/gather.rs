//! Ore veins and fishing spots (`lw_shared::gather`): where they show, the F key, the three
//! seconds of work and what came of it. Which nodes are spent is remembered here from what the
//! server said; a node it says is spent after a reconnect is marked again then.

use crate::assets::Art;
use crate::game::Game;
use crate::render::View;
use lw_draw::gfx::{Canvas, Look};
use lw_shared::gather::{self as ga, Node};
use lw_shared::item;
use std::collections::HashMap;

#[derive(Default)]
pub struct Gathering {
    pub view: ga::View,
    got: f64,
    /// Nodes spent for you, and when each is back.
    spent: HashMap<(i32, i32), f64>,
}

impl Gathering {
    /// `S_GATHER`. Returns a line to float over the player, and its colour.
    pub fn on_message(&mut self, b: &[u8], now: f64) -> Option<(String, u32)> {
        let v = ga::View::decode(b.get(1..).unwrap_or(&[]))?;
        (self.view, self.got) = (v, now);
        let node = Node { kind: v.kind, x: v.x, y: v.y };
        match v.state {
            ga::DONE if v.kind == ga::OBJECTIVE => Some(("Done".to_string(), 0x9DFF7A)),
            ga::DONE => {
                self.spent.insert((v.x, v.y), now + v.secs as f64);
                let name = item::item(item::gear_of(v.item)).map_or(String::new(), |it| it.name());
                Some((format!("+{} {name}", v.count), 0x9DFF7A))
            }
            ga::SPENT => {
                self.spent.insert((v.x, v.y), now + v.secs as f64);
                Some((format!("Back in {}:{:02}", v.secs / 60, v.secs % 60), 0xC8C8C8))
            }
            ga::NEED_TOOL => {
                let (tool, tier) = node.tool();
                let name = if tool == item::ROD { "a fishing rod".to_string() } else if v.kind == ga::COAL_SEAM { "a pickaxe".to_string() } else { item::PICKAXE_NAMES[tier as usize % item::METALS].to_string() };
                Some((format!("Needs {name}"), 0xFF8A7A))
            }
            ga::PACK_FULL => Some(("Pack full".to_string(), 0xFF8A7A)),
            _ => None,
        }
    }

    pub fn is_spent(&self, x: i32, y: i32, now: f64) -> bool {
        self.spent.get(&(x, y)).is_some_and(|&back| back > now)
    }

    /// How far through the work you are (0..1), if you are working the node at (x, y).
    fn progress(&self, x: i32, y: i32, now: f64) -> Option<f32> {
        let v = &self.view;
        (v.state == ga::WORKING && (v.x, v.y) == (x, y)).then(|| ((now - self.got) / v.secs.max(1) as f64).clamp(0.0, 1.0) as f32)
    }
}

/// The node you could work from where you stand (realms only).
pub fn near(g: &Game) -> Option<Node> {
    if g.in_lobby() || g.inside().is_some() || !g.alive() {
        return None;
    }
    ga::nearest(&g.map, g.pos)
}

/// The dungeon objective (a device with `objective` seconds) you could set right from
/// where you stand: its entity id.
pub fn objective_near(g: &Game) -> Option<u16> {
    if !g.alive() {
        return None;
    }
    let me = (g.pos.x as f32 / lw_shared::fx::ONE as f32, g.pos.y as f32 / lw_shared::fx::ONE as f32);
    let reach = ga::REACH as f32 / lw_shared::fx::ONE as f32;
    g.devices
        .iter()
        .filter(|(_, e)| g.content.device(((e.bits >> 5) & 127) as u8).objective > 0)
        .map(|(id, e)| {
            let (x, y) = e.at(f64::MAX);
            (*id, (x - me.0).powi(2) + (y - me.1).powi(2))
        })
        .filter(|&(_, d)| d <= reach * reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// How far through setting an objective right you are (0..1), if you are at it.
pub fn objective_progress(g: &Game, now: f64) -> Option<f32> {
    let v = &g.gathering.view;
    (v.state == ga::WORKING && v.kind == ga::OBJECTIVE).then(|| ((now - g.gathering.got) / v.secs.max(1) as f64).clamp(0.0, 1.0) as f32)
}

pub fn icon_key(kind: u8) -> String {
    format!("node/{kind}")
}

/// A node standing on its tile; (sx, sy) is the tile's middle on screen.
pub fn draw(c: &mut Canvas, art: &Art, g: &Game, v: &View, now: f64, node: Node, sx: i32, sy: i32) {
    let t = v.tile;
    let spent = g.gathering.is_spent(node.x, node.y, now);
    let look = if spent { Look { alpha: 90, ..Look::PLAIN } } else { Look::PLAIN };
    let top = sy - (0.95 * t) as i32;
    // Veins and the coal seam: a boulder with the ore in it (`tools/make_veins.py`); the
    // fishing spot, or a vein with no art, draws its icon.
    let vein = art.props.veins.as_ref().filter(|p| (node.kind as usize) < p.frames());
    match art.named_icon(&icon_key(node.kind)) {
        _ if vein.is_some() => vein.unwrap().draw(c, node.kind as usize, sx, sy + (0.25 * t) as i32, t, 1.0, &look),
        Some(s) => c.blit_scaled(s, sx, sy - (0.4 * t) as i32, t / 28.0, &look),
        None => c.disc(sx as f32, sy as f32 - 0.3 * t, 0.3 * t, if node.kind == ga::FISHING_SPOT { 0x6FB6E8 } else { 0x9A8F80 }, if spent { 90 } else { 255 }),
    }
    if spent {
        return;
    }
    if let Some(p) = g.gathering.progress(node.x, node.y, now) {
        let (w, h) = ((0.9 * t) as i32, (0.12 * t).max(4.0) as i32);
        c.fill(sx - w / 2 - 1, top - h - 1, w + 2, h + 2, 0x101010);
        c.fill(sx - w / 2, top - h, (w as f32 * p) as i32, h, 0xFFD36A);
    } else if near(g) == Some(node) {
        art.tag(c, sx, top - art.tag.line, &format!("{}  [F]", node.name()), 0xFFFFFF);
    }
}
