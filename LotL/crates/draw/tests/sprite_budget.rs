//! The built-sprite budget (Phase A, S56): monster skins drawn long ago are let go once the
//! budget is passed, the classes and pinned skins never are, nor a skin drawn this frame, and
//! a skin let go draws again (built on the spot, never invisible).

use lw_draw::atlas::{Atlas, At};
use lw_draw::gfx::{Canvas, Look};
use lw_shared::content::{Content, IDLE};
use std::path::Path;
use std::sync::Arc;

fn pack() -> (Arc<Content>, Atlas, Vec<usize>) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let content = Arc::new(Content::load(&dir).unwrap());
    let atlas = Atlas::new(dir.join("sprites"), content.clone(), 44);
    let mut monsters: Vec<usize> = content.monsters.iter().map(|m| m.skin as usize).filter(|s| !content.class_skins.contains(&(*s as u16))).collect();
    monsters.sort_unstable();
    monsters.dedup();
    (content, atlas, monsters)
}

fn drawn(atlas: &Atlas, skin: usize) -> bool {
    let mut c = Canvas::new(160, 160);
    atlas.draw(&mut c, skin, IDLE, 0, At::Time(0.0), 80, 100, &Look::PLAIN);
    c.px.iter().any(|&p| p != 0)
}

#[test]
fn budget_holds_and_evicted_skins_draw_again() {
    let (content, atlas, monsters) = pack();
    let classes: Vec<usize> = content.class_skins.iter().map(|&s| s as usize).collect();
    let keeper = monsters[0];
    atlas.pin(keeper);
    for &s in &classes {
        atlas.build_skin(s);
    }
    atlas.build_skin(keeper);
    let first = atlas.held().0;
    // A budget a little over the first batch, then many monsters met, one a frame.
    let budget = first + (8 << 20);
    atlas.set_budget(budget);
    let mut let_go = Vec::new();
    for &s in monsters.iter().skip(1).take(120) {
        atlas.next_frame();
        assert!(drawn(&atlas, s) || !atlas.has(s, IDLE), "skin {s} drew nothing");
        let_go.extend(atlas.trim(4));
        // Never the skin drawn this frame.
        assert!(!let_go.contains(&s) || atlas.is_built(s) || !atlas.has(s, IDLE));
    }
    assert!(!let_go.is_empty(), "nothing was let go under a tight budget");
    // After each trim the sprites held stay within the budget, give or take the skins of the
    // last few frames (which may not be let go yet).
    let last_few: usize = 6 * (64 << 20) / 16; // generous: a few skins' worth
    assert!(atlas.held().0 <= budget + last_few, "held {} over budget {}", atlas.held().0, budget);
    // The first batch is untouched.
    for &s in classes.iter().chain([&keeper]) {
        assert!(atlas.is_built(s), "first-batch skin {s} was let go");
        assert!(!let_go.contains(&s));
    }
    // A skin let go draws again, and is built again.
    let back = *let_go.iter().find(|&&s| atlas.has(s, IDLE)).unwrap();
    assert!(!atlas.is_built(back));
    atlas.next_frame();
    assert!(drawn(&atlas, back));
    assert!(atlas.is_built(back));
    // And through the builders' path too.
    let other = *let_go.iter().rev().find(|&&s| s != back && atlas.has(s, IDLE) && !atlas.is_built(s)).unwrap();
    atlas.build_skin(other);
    assert!(atlas.is_built(other));
}

#[test]
fn under_budget_nothing_is_let_go() {
    let (_, atlas, monsters) = pack();
    for &s in monsters.iter().take(10) {
        atlas.next_frame();
        drawn(&atlas, s);
    }
    for _ in 0..10 {
        atlas.next_frame();
    }
    assert!(atlas.trim(1).is_empty());
    assert!(monsters.iter().take(10).all(|&s| atlas.is_built(s) || !atlas.has(s, IDLE)));
}

#[test]
fn draws_beside_builders_and_trims_stay_whole() {
    // Builders on other threads while the main thread draws and trims between frames: no
    // panic, every drawn skin shows.
    let (_, atlas, monsters) = pack();
    let atlas = Arc::new(atlas);
    atlas.set_budget(16 << 20);
    let jobs: Vec<usize> = monsters.iter().copied().take(60).collect();
    let builders: Vec<_> = (0..2)
        .map(|k| {
            let (atlas, jobs) = (atlas.clone(), jobs.clone());
            std::thread::spawn(move || {
                for s in jobs.iter().skip(k).step_by(2) {
                    atlas.build_skin(*s);
                }
            })
        })
        .collect();
    for &s in jobs.iter().rev() {
        atlas.next_frame();
        assert!(drawn(&atlas, s) || !atlas.has(s, IDLE));
        atlas.trim(2);
    }
    for b in builders {
        b.join().unwrap();
    }
}

#[test]
fn deferred_drawing_asks_instead_of_building() {
    // PERF-002: with builders on the side, drawing an unbuilt skin builds nothing on the spot:
    // it is left out and listed once for the builders; built, it draws; never built, it is
    // built on the spot after WAIT_FRAMES, one set a frame.
    let (_, atlas, monsters) = pack();
    atlas.set_defer(true);
    let (a, b) = (monsters[0], monsters[1]);
    atlas.next_frame();
    assert!(!drawn(&atlas, a), "nothing built on the spot");
    assert!(!drawn(&atlas, a));
    assert_eq!(atlas.take_missed(), vec![a], "asked for once");
    assert!(atlas.take_missed().is_empty());
    atlas.build_skin(a);
    atlas.next_frame();
    assert!(drawn(&atlas, a), "built on the side, it draws");
    // Nobody builds b: it waits, then is built on the spot.
    let mut frames = 0;
    while !drawn(&atlas, b) {
        atlas.next_frame();
        frames += 1;
        assert!(frames <= lw_draw::atlas::WAIT_FRAMES + 2, "built on the spot once overdue");
    }
    assert!(frames >= lw_draw::atlas::WAIT_FRAMES - 1, "not before it is overdue ({frames})");
    atlas.set_defer(false);
}
