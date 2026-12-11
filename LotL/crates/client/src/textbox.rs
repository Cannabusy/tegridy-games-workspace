//! A text area that keeps long text inside its window: lines wrap to its width, and when
//! they need more room than it has, the wheel over it scrolls them and a thin bar on its
//! right shows where you are. Each area is known by an id; its scroll is kept between frames.

use lw_draw::gfx::{Canvas, Font};
use lw_draw::platform::Events;
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    /// The areas drawn last frame: id and rectangle.
    static AREAS: RefCell<Vec<(u64, (i32, i32, i32, i32))>> = RefCell::new(Vec::new());
    /// Lines scrolled past, by area id.
    static SCROLL: RefCell<HashMap<u64, i32>> = RefCell::new(HashMap::new());
}

/// At the start of a frame: the wheel over an area drawn last frame scrolls it (and is used
/// up, so the camera does not zoom).
pub fn frame(ev: &mut Events) {
    let areas = AREAS.with(|a| std::mem::take(&mut *a.borrow_mut()));
    if ev.wheel == 0 {
        return;
    }
    let m = ev.mouse;
    if let Some(&(id, _)) = areas.iter().find(|(_, (x, y, w, h))| m.0 >= *x && m.0 < x + w && m.1 >= *y && m.1 < y + h) {
        SCROLL.with(|s| *s.borrow_mut().entry(id).or_insert(0) -= ev.wheel.signum());
        ev.wheel = 0;
    }
}

/// Draw `lines` (text and colour) wrapped into (x, y, w, h), `line_h` pixels a line.
#[allow(clippy::too_many_arguments)]
pub fn draw(c: &mut Canvas, font: &Font, id: u64, x: i32, y: i32, w: i32, h: i32, line_h: i32, lines: &[(String, u32)]) {
    let rows: Vec<(String, u32)> = lines.iter().flat_map(|(t, col)| crate::report::wrap(font, t, w - 10).into_iter().map(move |l| (l, *col))).collect();
    let fit = (h / line_h).max(1);
    let over = rows.len() as i32 - fit;
    let top = SCROLL.with(|s| {
        let mut s = s.borrow_mut();
        let v = s.entry(id).or_insert(0);
        *v = (*v).clamp(0, over.max(0));
        *v
    });
    for (i, (l, col)) in rows.iter().skip(top as usize).take(fit as usize).enumerate() {
        c.text(font, x, y + i as i32 * line_h, l, *col);
    }
    if over > 0 {
        // The bar: a track, and a thumb for the part shown.
        let (bx, bh) = (x + w - 4, h);
        c.fill(bx, y, 3, bh, 0x1A2029);
        let th = (bh * fit / rows.len() as i32).max(10);
        let ty = y + (bh - th) * top / over;
        c.fill(bx, ty, 3, th, 0x6A7A8E);
        AREAS.with(|a| a.borrow_mut().push((id, (x, y, w, h))));
    }
}
