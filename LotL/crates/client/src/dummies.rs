//! The hideout's training dummies on the client: the mannequins and archery targets standing
//! in the room, rocking when your shots land, the "Type /dps to begin" hint under the mouse,
//! and the `/dps` meter drawn over the dummy you last hit. The meter itself is the server's
//! (`kernel::world::dummies`); this draws what `S_DPS` says.

use crate::assets::Art;
use crate::game::Game;
use crate::render::View;
use lw_draw::gfx::{Canvas, Look};
use lw_shared::dummy::{self, Meter, ARMED, COUNTING, DONE, MANNEQUIN, SPOTS};
use lw_shared::fx::ONE;

/// The dummies' art pixels to a tile. 16 (was 12): drawn 25% smaller (Austin 2026-12-18,
/// UX-128). Their hit radius (`dummy::RADIUS`, a shared rule) is unchanged.
pub const DUMMY_PX: f32 = 16.0;
/// How long a hit's rocking plays, in seconds.
const ROCK_SECS: f64 = 0.3;
/// Which mannequin sheet each spot uses (the targets ignore it).
const LOOKS: [u8; SPOTS.len()] = [0, 1, 3, 0];

#[derive(Default)]
pub struct Dummies {
    pub meter: Meter,
    got: f64,
    /// When each dummy was last struck by your shots, and from which side (0 s, 1 w, 2 e, 3 n).
    hit_at: [f64; SPOTS.len()],
    side: [u8; SPOTS.len()],
    /// The dummy the meter is shown over: the one you hit last.
    shown: usize,
}

impl Dummies {
    /// `S_DPS`.
    pub fn on_message(&mut self, b: &[u8], now: f64) {
        if let Some(m) = Meter::decode(b.get(1..).unwrap_or(&[])) {
            (self.meter, self.got) = (m, now);
        }
    }

    /// One of your shots stopped on dummy `k`, flying along (dx, dy).
    pub fn struck(&mut self, k: usize, dx: f32, dy: f32, now: f64) {
        if k >= SPOTS.len() {
            return;
        }
        self.hit_at[k] = now;
        self.side[k] = if dy.abs() >= dx.abs() {
            if dy > 0.0 { 3 } else { 0 }
        } else if dx > 0.0 {
            1
        } else {
            2
        };
        if self.meter.state != DONE {
            self.shown = k;
        }
    }
}

/// Where each dummy stands, in tiles (empty outside the hideout).
pub fn places(g: &Game) -> Vec<(usize, f32, f32)> {
    if !g.map.in_hideout(g.pos) {
        return Vec::new();
    }
    dummy::spots(&g.map).iter().enumerate().map(|(k, p)| (k, p.x as f32 / ONE as f32, p.y as f32 / ONE as f32)).collect()
}

/// A dummy's hit radius in tiles, for the client's own bullets.
pub fn radius() -> f32 {
    dummy::RADIUS as f32 / ONE as f32
}

/// Dummy `k` with its foot at (sx, sy); the hint when the mouse is on it, and the meter over
/// the one it is shown on.
pub fn draw(c: &mut Canvas, art: &Art, g: &Game, v: &View, now: f64, k: usize, sx: i32, sy: i32) {
    let d = &g.dummies;
    let t = v.tile;
    let kind = SPOTS[k].2;
    let since = now - d.hit_at[k];
    let rocking = since < ROCK_SECS;
    let name = if kind == MANNEQUIN {
        let n = LOOKS[k] + 1;
        if rocking { format!("mannequin{n}-hit-{}", ["s", "w", "e", "n"][d.side[k] as usize]) } else { format!("mannequin{n}-idle") }
    } else if k == 0 {
        "target-arrow".to_string()
    } else {
        "target".to_string()
    };
    let mut rise = 1.4;
    if let Some(p) = art.props.dummy(&name) {
        let f = if rocking { ((since / ROCK_SECS) * p.frames() as f64) as usize } else { 0 };
        // A target has no hit frames: it shivers instead.
        let jig = if kind != MANNEQUIN && rocking { ((since * 60.0).sin() * 0.04 * t as f64) as i32 } else { 0 };
        p.draw(c, f, sx + jig, sy, t, 1.0, &Look::PLAIN);
        rise = p.rise();
    } else {
        // No art: a plain post.
        c.disc(sx as f32, sy as f32 - 0.7 * t, 0.3 * t, 0xB08850, 255);
    }
    let top = sy - (rise * t) as i32;
    let (mx, my) = g.mouse;
    let hover = (mx - sx).abs() < (0.45 * t) as i32 && my > top && my < sy + 4;
    let line = meter_line(&d.meter, now - d.got);
    if let (true, Some((text, color))) = (k == d.shown, line) {
        let w = art.body.width(&text);
        c.outlined(&art.body, sx - w / 2, top - art.body.line - 4, &text, color);
    } else if hover {
        art.tag(c, sx, top - art.tag.line - 4, dummy::HINT, 0xFFFFFF);
    }
}

/// What the meter says over the dummy (Austin: keep text short).
fn meter_line(m: &Meter, age: f64) -> Option<(String, u32)> {
    let window = dummy::WINDOW_SECS as f64;
    match m.state {
        ARMED => Some(("Ready".into(), 0xFFFFFF)),
        COUNTING => Some((format!("{:.1} s", (m.tenths as f64 / 10.0 + age).min(window)), 0xFFFFFF)),
        DONE => Some((format!("{} DPS", short(m.dps)), 0xFFD36A)),
        _ => None,
    }
}

/// 950, 12.3K, 4.5M.
fn short(n: u32) -> String {
    match n {
        0..=9_999 => n.to_string(),
        10_000..=999_999 => format!("{:.1}K", n as f64 / 1000.0),
        _ => format!("{:.1}M", n as f64 / 1_000_000.0),
    }
}

/// Headless (`--station dummy`, `dummy:hover` to stop short and just point at it), once in
/// the hideout: walk four tiles north of the middle mannequin, then shoot it. Returns the
/// controls and whether it is time to type `/dps` (once, on arriving).
pub fn visit(g: &Game, which: &str) -> (crate::game::Controls, bool) {
    let p = dummy::spot(&g.map, 2);
    let at = (p.x as f32 / ONE as f32, p.y as f32 / ONE as f32);
    let stand = (at.0, at.1 - 4.0);
    let me = g.me_at(1.0);
    let far = (stand.0 - me.0).hypot(stand.1 - me.1);
    let mut c = crate::game::Controls::default();
    if far > 0.3 {
        c.mv = Some(crate::game::angle_of(stand.1 - me.1, stand.0 - me.0));
        return (c, false);
    }
    if which.ends_with(":hover") {
        return (c, false);
    }
    c.aim = crate::game::angle_of(at.1 - me.1, at.0 - me.0);
    c.fire = true;
    (c, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meter_lines_read_short() {
        assert_eq!(short(950), "950");
        assert_eq!(short(12_345), "12.3K");
        let done = Meter { state: DONE, tenths: 50, hits: 30, damage: 12_345, dps: 2_469 };
        assert_eq!(meter_line(&done, 9.0).unwrap().0, "2469 DPS");
        assert!(meter_line(&Meter::default(), 0.0).is_none());
    }
}
