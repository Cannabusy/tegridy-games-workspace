//! A text area that keeps long text inside its window: lines wrap to its width, and when
//! they need more room than it has, the wheel over it scrolls them and a thin bar on its
//! right shows where you are. Each area is known by an id; its scroll is kept between frames.

use lw_draw::gfx::{Canvas, Font};
use lw_draw::platform::Events;
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    /// The areas drawn last frame: id, rectangle, and how many lines they could scroll.
    static AREAS: RefCell<Vec<(u64, (i32, i32, i32, i32), i32)>> = RefCell::new(Vec::new());
    /// The area whose bar is being dragged (UX-011).
    static DRAG: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
    /// Lines scrolled past, by area id.
    static SCROLL: RefCell<HashMap<u64, i32>> = RefCell::new(HashMap::new());
}

/// At the start of a frame: the wheel over an area drawn last frame scrolls it (and is used
/// up, so the camera does not zoom); a press on its bar, held, drags it (UX-011).
pub fn frame(ev: &mut Events) {
    let areas = AREAS.with(|a| std::mem::take(&mut *a.borrow_mut()));
    let m = ev.mouse;
    if !ev.lmb {
        DRAG.with(|d| d.set(None));
    }
    if ev.click {
        // The bar's strip, a little wider than it is drawn, so it is easy to catch.
        if let Some(&(id, _, _)) = areas.iter().find(|(_, (x, y, w, h), _)| m.0 >= x + w - 10 && m.0 < x + w + 2 && m.1 >= *y && m.1 < y + h) {
            DRAG.with(|d| d.set(Some(id)));
            ev.click = false;
        }
    }
    if let Some(&(id, (_, y, _, h), over)) = DRAG.with(|d| d.get()).and_then(|id| areas.iter().find(|a| a.0 == id)) {
        let top = ((m.1 - y) * (over + 1) / h.max(1)).clamp(0, over);
        SCROLL.with(|s| s.borrow_mut().insert(id, top));
    }
    if ev.wheel == 0 {
        return;
    }
    if let Some(&(id, _, _)) = areas.iter().find(|(_, (x, y, w, h), _)| m.0 >= *x && m.0 < x + w && m.1 >= *y && m.1 < y + h) {
        SCROLL.with(|s| *s.borrow_mut().entry(id).or_insert(0) -= ev.wheel.signum());
        ev.wheel = 0;
    }
}

/// Draw `lines` (text and colour) wrapped into (x, y, w, h), `line_h` pixels a line.
#[allow(clippy::too_many_arguments)]
pub fn draw(c: &mut Canvas, font: &Font, id: u64, x: i32, y: i32, w: i32, h: i32, line_h: i32, lines: &[(String, u32)]) {
    let rows: Vec<(String, u32)> = lines.iter().flat_map(|(t, col)| crate::ui::wrap(font, t, w - 10).into_iter().map(move |l| (l, *col))).collect();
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
        AREAS.with(|a| a.borrow_mut().push((id, (x, y, w, h), over)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UX-011: a press on an area's bar, held and moved, scrolls it; letting go stops.
    #[test]
    fn dragging_the_bar_scrolls() {
        // An area 100 tall at (10, 10), 20 lines it can scroll, drawn last frame.
        AREAS.with(|a| a.borrow_mut().push((7, (10, 10, 200, 100), 20)));
        let mut ev = Events { mouse: (205, 12), click: true, lmb: true, ..Events::new(640, 360) };
        frame(&mut ev);
        assert!(!ev.click, "the press is the bar's");
        AREAS.with(|a| a.borrow_mut().push((7, (10, 10, 200, 100), 20)));
        let mut ev = Events { mouse: (205, 110), lmb: true, ..Events::new(640, 360) };
        frame(&mut ev);
        assert_eq!(SCROLL.with(|s| s.borrow()[&7]), 20, "dragged to the bottom");
        let mut ev = Events { mouse: (205, 10), ..Events::new(640, 360) };
        frame(&mut ev);
        assert!(DRAG.with(|d| d.get()).is_none());
    }
}
