//! The Smith's anvil in the lobby: stand at it and press Space to upgrade or reroll the
//! weapon you wear, like every other station. The rules are the server's
//! (`Command::Forge`, `item::smith_upgrade`, `item::reroll`); this draws the anvil and its window.

use crate::assets::Art;
use crate::game::Game;
use crate::render::View;
use crate::ui::{button, FROST, LINE, MUTE, PANEL, RESIN, SOFT};
use lw_draw::gfx::{Canvas, Look};
use lw_draw::platform::Events;
use lw_shared::class::MAX_WEAPON;
use lw_shared::fx::{sq, ONE};
use lw_shared::item;
use lw_shared::town;

#[derive(Default)]
pub struct Anvil {
    pub open: bool,
}

/// Standing at the anvil, alive.
pub fn near(g: &Game) -> bool {
    g.alive() && g.in_lobby() && g.pos.dist2(town::station_at(g.map.lobby(), town::ANVIL)) <= sq(town::STATION_REACH)
}

impl Anvil {
    pub fn space(&mut self) {
        self.open = !self.open;
    }

    /// Esc closes it. True if it did.
    pub fn esc(&mut self) -> bool {
        std::mem::take(&mut self.open)
    }

    /// The prompt, or the window. Returns a forge request (false: upgrade, true: reroll) and
    /// whether the mouse is over the window.
    pub fn frame(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, view_w: i32) -> (Option<bool>, bool) {
        if !near(g) {
            self.open = false;
            return (None, false);
        }
        let (small, body) = (&art.small, &art.body);
        let vh = c.h as i32;
        if !self.open {
            let p = "Space   Use the anvil";
            let tw = body.width(p) + 28;
            c.panel((view_w - tw) / 2, vh - 96, tw, 36, PANEL, crate::ui::ACCENT);
            c.text(body, (view_w - tw) / 2 + 14, vh - 90, p, FROST);
            return (None, false);
        }
        let (w, h) = (420, 250);
        let (x, y) = ((view_w - w) / 2, (vh - h) / 2 - 40);
        let over = ev.mouse.0 >= x && ev.mouse.0 < x + w && ev.mouse.1 >= y && ev.mouse.1 < y + h;
        c.shade(x - 4, y - 4, w + 8, h + 8, 0x000000, 120);
        c.fill(x, y, w, h, PANEL);
        c.outline(x, y, w, h, LINE);
        c.fill(x, y, w, 3, 0xFF9A3A);
        c.text(body, x + 14, y + 12, "Anvil", FROST);
        let gold = g.me.gold as i64;
        let gs = format!("{gold} gold");
        c.text(small, x + w - 48 - small.width(&gs), y + 16, &gs, RESIN);
        if button(c, small, ev, x + w - 36, y + 10, 24, 22, "X", true) {
            self.open = false;
        }
        let Some(wpn) = item::item(g.equip[0]) else {
            c.text(small, x + 14, y + 60, "Wear a weapon to work on it.", MUTE);
            return (None, over);
        };
        // The weapon: its icon, name in its rarity's colour, and what is on it.
        c.fill(x + 14, y + 46, 46, 46, 0x060B11);
        c.outline(x + 14, y + 46, 46, 46, if wpn.mods.rarity > 0 { wpn.rarity_color() } else { LINE });
        if let Some(s) = art.icon(g.equip[0]) {
            c.blit(s, x + 37, y + 69, &lw_draw::gfx::Look::PLAIN);
        }
        c.text(body, x + 70, y + 46, &wpn.name(), if wpn.mods.rarity > 0 { wpn.rarity_color() } else { FROST });
        c.text(small, x + 70, y + 70, &wpn.describe(), SOFT);
        let mut ly = y + 100;
        for (i, l) in wpn.enchant_lines().iter().enumerate() {
            c.text(small, x + 14, ly, l, if i == 0 { wpn.rarity_color() } else { 0xB8E0FF });
            ly += 18;
        }
        // Two jobs, paid in gold.
        let up = (wpn.tier < MAX_WEAPON).then(|| item::forge_cost(wpn.tier, false));
        let re = (wpn.mods.rarity > 0).then(|| item::forge_cost(wpn.tier, true));
        let mut req = None;
        let by = y + h - 70;
        for (k, (label, cost, note)) in [
            ("Upgrade", up, if up.is_some() { "A tier up; keeps and grows enchantments" } else { "Already the highest tier" }),
            ("Reroll", re, if re.is_some() { "Same rarity, new enchantments" } else { "Common items have nothing to reroll" }),
        ]
        .into_iter()
        .enumerate()
        {
            let bx = x + 14 + k as i32 * 200;
            let price = cost.map_or(String::new(), |f| format!("  {f} g"));
            if button(c, small, ev, bx, by, 190, 28, &format!("{label}{price}"), cost.is_some_and(|f| gold >= f)) {
                req = Some(k == 1);
            }
            c.text(small, bx, by + 34, note, MUTE);
        }
        (req, over)
    }
}

/// The anvil in the lobby: pixel-art iron on a stump, and its name.
pub fn draw_world(c: &mut Canvas, art: &Art, g: &Game, v: &View, now: f64) {
    let at = town::station_at(g.map.lobby(), town::ANVIL);
    let (x, y) = (at.x as f32 / ONE as f32, at.y as f32 / ONE as f32);
    if !v.sees(x, y) {
        return;
    }
    let (sx, sy) = v.at(x, y);
    let t = v.tile;
    // Snap to whole "art pixels" of a tenth of a tile, so it reads as pixel art at any zoom.
    let p = (t / 10.0).max(1.0);
    let rect = |c: &mut Canvas, x0: f32, y0: f32, w: f32, h: f32, col: u32| {
        c.fill((sx + x0 * p).round() as i32, (sy + y0 * p).round() as i32, (w * p).round() as i32, (h * p).round() as i32, col);
    };
    if let Some(prop) = &art.props.anvil {
        c.disc(sx, sy + 0.15 * t, 0.7 * t, 0x000000, 35);
        prop.draw(c, prop.frame_at(now), sx as i32, (sy + 0.5 * t) as i32, t, 1.0, &Look::PLAIN);
        art.tag(c, sx as i32, (sy - 2.0 * t) as i32, "Anvil", 0xFFFFFF);
        return;
    }
    c.disc(sx, sy + 2.0 * p, 7.0 * p, 0x000000, 70);
    // Stump.
    rect(c, -5.0, -2.0, 10.0, 6.0, 0x5A3A22);
    rect(c, -5.0, -2.0, 10.0, 1.0, 0x8A6238);
    rect(c, -6.0, 3.0, 12.0, 1.0, 0x3A2414);
    // Anvil: foot, waist, body, horn, face.
    rect(c, -4.0, -4.0, 8.0, 2.0, 0x24282E);
    rect(c, -2.0, -6.0, 4.0, 2.0, 0x30353C);
    rect(c, -5.0, -9.0, 10.0, 3.0, 0x3E444C);
    rect(c, -8.0, -9.0, 3.0, 2.0, 0x3E444C);
    rect(c, -9.0, -9.0, 1.0, 1.0, 0x3E444C);
    rect(c, -8.0, -10.0, 13.0, 1.0, 0x8C96A2);
    rect(c, 5.0, -9.0, 1.0, 2.0, 0x30353C);
    // A glowing ingot that cools and is reheated.
    let glow = 0.5 + 0.5 * (now * 1.7).sin() as f32;
    let hot = if glow > 0.5 { 0xFFB347 } else { 0xFF6A2A };
    rect(c, -2.0, -11.0, 4.0, 1.0, hot);
    c.disc(sx, sy - 10.5 * p, 3.0 * p, 0xFF9A3A, (40.0 + 60.0 * glow) as u32);
    let name = "Anvil";
    art.tag(c, sx as i32, (sy - 1.9 * t) as i32, name, 0xFFFFFF);
}
