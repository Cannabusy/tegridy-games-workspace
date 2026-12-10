//! The preview stage of the Skins and Rigs tabs: a skin, large, playing a clip and facing the
//! mouse; every facing in a row beneath it; and marks for where its feet are and how big a
//! tile is, so scale and anchor can be judged by eye.

use crate::kit::*;
use lw_draw::atlas::{At, Atlas};
use lw_draw::gfx::Look;
use lw_draw::Fonts;
use lw_kernel::content::Content;

/// Draw the stage. `big` is an atlas at the zoomed size, `small` one at the arena's. Returns
/// the clip a click on the clip buttons chose, if any.
#[allow(clippy::too_many_arguments)]
pub fn stage(ui: &mut Ui, fonts: &Fonts, big: &Atlas, small: &Atlas, content: &Content, skin: Option<usize>, clip: usize, rect: (i32, i32, i32, i32), now: f64) -> Option<usize> {
    let (rx, ry, rw, rh) = rect;
    // A checker, so both light and dark art read, and transparent edges show.
    ui.c.fill(rx, ry, rw, rh, 0x1A2026);
    for gy in 0..rh / 24 + 1 {
        for gx in (gy % 2..rw / 24 + 1).step_by(2) {
            ui.c.fill(rx + gx * 24, ry + gy * 24, 24, 24, 0x1E252C);
        }
    }
    let Some((skin, k)) = skin.and_then(|i| content.skins.get(i).map(|k| (i, k))) else {
        ui.c.text(&fonts.body, rx + 30, ry + 60, "No skin uses this rig yet: make one on the Skins tab to see it.", MUTE);
        return None;
    };
    let Some(rig) = content.rigs.get(k.rig as usize) else { return None };

    // One button per clip of the rig, across the top.
    let mut picked = None;
    let (mut bx, mut by) = (rx + 12, ry + 10);
    for (i, c) in rig.clips.iter().enumerate() {
        let w = fonts.small.width(&c.name) + 18;
        if bx + w > rx + rw - 12 {
            (bx, by) = (rx + 12, by + ROW);
        }
        if ui.button_at(bx, by, w, &c.name, i == clip) {
            picked = Some(i);
        }
        bx += w + 4;
    }
    let Some(def) = rig.clips.get(clip) else {
        ui.c.text(&fonts.body, rx + 30, by + 60, "This rig has no clips yet: add them on the Rigs tab.", MUTE);
        return picked;
    };

    // The skin, large, facing the mouse.
    let (cx, cy) = (rx + rw / 2, ry + rh * 52 / 100);
    let tile = big.tile_px() as f32;
    let half = (tile * 0.5) as i32;
    ui.c.fill(cx - half, cy - half / 2, half * 2, 1, 0x3A4A58);
    ui.c.fill(cx - half, cy + half / 2, half * 2, 1, 0x3A4A58);
    ui.c.fill(cx - half, cy - half / 2, 1, half, 0x3A4A58);
    ui.c.fill(cx + half, cy - half / 2, 1, half + 1, 0x3A4A58);
    ui.c.text(&fonts.small, cx + half + 6, cy - 9, "one tile", MUTE);
    let (mx, my) = ui.ev.mouse;
    let facing = if mx > rx && my > by + ROW { (((my - cy) as f32).atan2((mx - cx) as f32) / std::f32::consts::TAU * 65536.0) as i32 as u16 } else { 16384 };
    let top = big.draw_clip(ui.c, skin, clip, facing, At::Time(now), cx, cy, &Look::PLAIN);
    // Where its feet are: the point that stands on the ground and that everything is measured from.
    ui.c.fill(cx - 9, cy, 19, 1, EMBER);
    ui.c.fill(cx, cy - 9, 1, 19, EMBER);
    if top == 0 {
        ui.c.text(&fonts.body, cx - 150, cy - 60, "Nothing to draw for this clip.", EMBER);
    }

    // Every facing, in sheet order, beneath.
    let dirs = rig.dirs.max(1) as i32;
    let each = ((rw - 40) / dirs).min(110);
    let (sy, sx0) = (ry + rh - 64, rx + (rw - each * dirs) / 2 + each / 2);
    for d in 0..dirs {
        let step = if rig.clockwise { d } else { -d };
        let turn = ((rig.first_deg as i64 * 65536 / 360) + step as i64 * 65536 / dirs as i64) as u16;
        small.draw_clip(ui.c, skin, clip, turn, At::Time(now), sx0 + d * each, sy, &Look::PLAIN);
        let label = format!("{}", d + 1);
        ui.c.text(&fonts.small, sx0 + d * each - fonts.small.width(&label) / 2, sy + 10, &label, MUTE);
    }

    let info = format!(
        "{}   {} frames at {} a second ({:.2} s){}   sheet {} x {} px   {} layers   rows are facings, row 1 faces {} deg",
        def.file,
        def.frames,
        def.fps,
        def.frames as f32 / def.fps.max(1) as f32,
        if def.looping { ", loops" } else { ", plays once" },
        rig.cell.0 as u32 * def.frames as u32,
        rig.cell.1 as u32 * rig.dirs as u32,
        k.layers.len(),
        rig.first_deg
    );
    ui.c.shade(rx, ry + rh - 26, rw, 26, 0x05080C, 200);
    ui.c.text(&fonts.small, rx + 12, ry + rh - 22, &info, SOFT);

    // Sheets that are there but wrong: the commonest mistake is a cell size or frame count.
    for (n, p) in big.problems().iter().take(4).enumerate() {
        ui.c.label(&fonts.small, rx + 14, by + ROW + 8 + n as i32 * 20, p, EMBER);
    }
    picked
}
