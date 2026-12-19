//! Ore veins and fishing spots (`lw_shared::gather`): where they show, the F key, the work
//! piece by piece and what came of it. What each node has left (GATH-011: nodes are finite and
//! shared) is remembered here from what the server said, by realm seed and tile, so a vein you
//! half-mined shows its bar when you come back and an emptied one shows faded.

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
    /// What nodes had left when last heard of, and held in all, by (realm seed, x, y).
    left: HashMap<(u64, i32, i32), (u16, u16)>,
}

/// The realm seed of a node's tile (0 outside the realms).
fn seed_of(g: &Game, x: i32, y: i32) -> u64 {
    g.map.realm_of_tile(x, y).map_or(0, |k| g.map.realm_seeds[k])
}

impl Gathering {
    /// `S_GATHER`. Returns a line to float over the player, and its colour.
    pub fn on_message(&mut self, b: &[u8], now: f64, map: &lw_shared::terrain::Terrain) -> Option<(String, u32)> {
        let v = ga::View::decode(b.get(1..).unwrap_or(&[]))?;
        let before = self.view;
        (self.view, self.got) = (v, now);
        let node = Node { kind: v.kind, x: v.x, y: v.y };
        if v.kind != ga::OBJECTIVE && v.cap > 0 {
            let seed = map.realm_of_tile(v.x, v.y).map_or(0, |k| map.realm_seeds[k]);
            self.left.insert((seed, v.x, v.y), (v.left, v.cap));
        }
        // A piece came in: the same working with more had.
        let more = (before.x, before.y) == (v.x, v.y) && before.state == ga::WORKING && v.count > before.count;
        let piece = || {
            let name = item::item(item::gear_of(v.item)).map_or(String::new(), |it| it.name());
            let n = v.count - if more { before.count } else { 0 };
            Some((format!("+{n} {name}"), 0x9DFF7A))
        };
        match v.state {
            ga::DONE if v.kind == ga::OBJECTIVE => Some(("Done".to_string(), 0x9DFF7A)),
            ga::WORKING if more => piece(),
            ga::DONE if v.count > 0 => piece(),
            ga::SPENT => Some(("Depleted".to_string(), 0xC8C8C8)),
            ga::NEED_TOOL => Some((need_tool(node), 0xFF8A7A)),
            ga::PACK_FULL => Some(("Pack full".to_string(), 0xFF8A7A)),
            _ => None,
        }
    }

    /// What a node had left when last heard of, and held in all.
    fn known(&self, g: &Game, x: i32, y: i32) -> Option<(u16, u16)> {
        self.left.get(&(seed_of(g, x, y), x, y)).copied()
    }

    /// How far the node at (x, y) has been mined (0..1), counting the piece you are working
    /// now, if you know anything about it.
    fn mined(&self, g: &Game, x: i32, y: i32, now: f64) -> Option<f32> {
        let (left, cap) = self.known(g, x, y)?;
        let v = &self.view;
        let piece = if v.state == ga::WORKING && (v.x, v.y) == (x, y) { ((now - self.got) / v.secs.max(1) as f64).clamp(0.0, 1.0) as f32 } else { 0.0 };
        Some(((cap - left) as f32 + piece) / cap.max(1) as f32)
    }

    pub fn is_spent(&self, g: &Game, x: i32, y: i32) -> bool {
        self.known(g, x, y).is_some_and(|(left, _)| left == 0)
    }
}

/// What a node asks for when you have no tool for it, and where tools are made (NPE-09: a new
/// player's first vein is the only place this shows, so one name is enough, no instructions).
pub fn need_tool(node: Node) -> String {
    let (tool, tier) = node.tool();
    let name = if tool == item::ROD { "a fishing rod".to_string() } else if node.kind == ga::COAL_SEAM { "a pickaxe".to_string() } else { item::PICKAXE_NAMES[tier as usize % item::METALS].to_string() };
    format!("Needs {name} ({})", lw_shared::workshop::NAMES[lw_shared::workshop::BENCH as usize])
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
        .filter(|(_, e)| g.content.device(e.device_kind()).objective > 0)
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
    let spent = g.gathering.is_spent(g, node.x, node.y);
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
    let here = near(g) == Some(node);
    if spent {
        if here {
            art.tag(c, sx, top - art.tag.line, "Depleted", 0xC8C8C8);
        }
        return;
    }
    // NPE-09: the server said this node needs a tool you lack: the tag names it while you stand
    // there, so the first vein a new player tries says what is missing and where it is made.
    let v = &g.gathering.view;
    if here && v.state == ga::NEED_TOOL && (v.x, v.y) == (node.x, node.y) {
        art.tag(c, sx, top - art.tag.line, &need_tool(node), 0xFF8A7A);
        return;
    }
    // GATH-011: the bar fills as the node is mined, a piece each step, and stays where it is
    // when everyone walks away; the count says what is left.
    let working = g.gathering.view.state == ga::WORKING && (g.gathering.view.x, g.gathering.view.y) == (node.x, node.y);
    match g.gathering.mined(g, node.x, node.y, now).filter(|_| working || here) {
        Some(p) => {
            let (w, h) = ((0.9 * t) as i32, (0.12 * t).max(4.0) as i32);
            c.fill(sx - w / 2 - 1, top - h - 1, w + 2, h + 2, 0x101010);
            c.fill(sx - w / 2, top - h, (w as f32 * p) as i32, h, 0xFFD36A);
            if let Some((left, _)) = g.gathering.known(g, node.x, node.y) {
                art.tag(c, sx, top - h - 2 - art.tag.line, &format!("{} left", left), 0xFFFFFF);
            }
        }
        None if here => art.tag(c, sx, top - art.tag.line, &node.name(), 0xFFFFFF),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// NPE-09: a node with no tool names the tool and the station that makes it, in one line.
    #[test]
    fn a_node_without_a_tool_names_the_workbench() {
        let vein = need_tool(Node { kind: 0, x: 0, y: 0 });
        assert_eq!(vein, format!("Needs {} (Workbench)", item::PICKAXE_NAMES[0]));
        assert_eq!(need_tool(Node { kind: ga::FISHING_SPOT, x: 0, y: 0 }), "Needs a fishing rod (Workbench)");
        assert_eq!(need_tool(Node { kind: ga::COAL_SEAM, x: 0, y: 0 }), "Needs a pickaxe (Workbench)");
        // The bench makes every tool (`OP_TOOL`), and the copper pickaxe at the tier-1 bench
        // every new account has.
        assert_eq!(lw_shared::workshop::metal_tier(0), 1);
    }
}
