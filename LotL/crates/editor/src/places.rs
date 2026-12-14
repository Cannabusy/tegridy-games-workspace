//! The Places stage: paint a point of interest's tiles with the game's own ground.

use crate::kit::*;
use crate::panels::{Edit, PLACES};
use lw_draw::gfx::{Ground, GROUND_TEX};
use lw_kernel::terrain::{DIRT, GRASS, POI_KEEP, POI_LEGEND};

pub struct Painter {
    texels: Vec<Vec<u32>>,
    warp: Vec<u32>,
}

impl Painter {
    pub fn new() -> Painter {
        let (texels, warp) = lw_draw::ground::textures();
        Painter { texels, warp }
    }

    /// Draw the selected place over a margin of grass, as the game would, and paint it.
    pub fn stage(&self, ui: &mut Ui, e: &mut Edit, stage: (i32, i32, i32, i32)) {
        let i = e.sel[PLACES];
        let Some(p) = e.content.pois.get_mut(i) else { return };
        let (pw, ph) = (p.w as i32, p.h as i32);
        let margin = 2;
        let (gw, gh) = (pw + 2 * margin, ph + 2 * margin);
        let cell = ((stage.2 - 40) / gw).min((stage.3 - 80) / gh).clamp(6, 64);
        let (x0, y0) = (stage.0 + (stage.2 - gw * cell) / 2, stage.1 + 50 + (stage.3 - 80 - gh * cell) / 2);

        // The ground: the place stamped on grass, kept cells showing grass, camps as dirt.
        let tiles: Vec<u8> = (0..gw * gh)
            .map(|k| {
                let (x, y) = (k % gw - margin, k / gw - margin);
                if x < 0 || y < 0 || x >= pw || y >= ph {
                    return GRASS;
                }
                match p.cell(x, y) {
                    POI_KEEP => GRASS,
                    t => t,
                }
            })
            .collect();
        let g = Ground { tiles: &tiles, side: gw, origin: (0, 0), texels: &self.texels, warp: &self.warp, drift: 0, bounds: (0, 0, gw, gh), outside: GRASS };
        let t = GROUND_TEX as i32;
        for py in 0..gh * cell {
            let row = (y0 + py) as usize;
            if row >= ui.c.h {
                break;
            }
            for px in 0..gw * cell {
                let col = (x0 + px) as usize;
                if col < ui.c.w {
                    ui.c.px[row * ui.c.w + col] = g.color(px * t / cell, py * t / cell);
                }
            }
        }
        // Grid lines and markers on the place itself.
        for y in 0..ph {
            for x in 0..pw {
                let (sx, sy) = (x0 + (x + margin) * cell, y0 + (y + margin) * cell);
                if p.cell(x, y) == POI_KEEP {
                    ui.c.shade(sx, sy, cell, cell, 0x000000, 60);
                }
                if p.camps.contains(&(x as u8, y as u8)) {
                    ui.c.shade(sx + cell / 4, sy + cell / 4, cell / 2, cell / 2, 0xFF3B30, 220);
                }
                ui.c.shade(sx, sy, cell, 1, 0x000000, 70);
                ui.c.shade(sx, sy, 1, cell, 0x000000, 70);
            }
        }
        ui.c.outline(x0 + margin * cell, y0 + margin * cell, pw * cell, ph * cell, ACCENT);
        let title = format!("{}  {}x{} tiles   rings {}-{}   {} camp(s)", p.name, pw, ph, p.rings.0, p.rings.1, p.camps.len());
        ui.c.label(ui.font, stage.0 + 12, stage.1 + 12, &title, SOFT);
        ui.c.label(ui.font, stage.0 + 12, stage.1 + stage.3 - 26, "Left button paints with the brush   right button clears to the ground underneath", MUTE);

        // Painting.
        let (mx, my) = ui.ev.mouse;
        let (cx, cy) = ((mx - x0) / cell.max(1) - margin, (my - y0) / cell.max(1) - margin);
        if mx < x0 || my < y0 || cx < 0 || cy < 0 || cx >= pw || cy >= ph || ui.st.busy() {
            return;
        }
        let at = (cy * pw + cx) as usize;
        let (ch, tile) = POI_LEGEND[e.brush.min(POI_LEGEND.len() - 1)];
        let spot = (cx as u8, cy as u8);
        let (new, camp) = if ui.ev.lmb { (tile, ch == 'M') } else if ui.ev.rmb { (POI_KEEP, false) } else { return };
        let had = p.camps.contains(&spot);
        if p.cells[at] != new || had != camp {
            p.cells[at] = if camp { DIRT } else { new };
            p.camps.retain(|&c| c != spot);
            if camp {
                p.camps.push(spot);
            }
            ui.st.changed = true;
        }
    }
}
