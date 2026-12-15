//! Mode conversion (S47, 2026-12-15). Austin's directive of 2026-12-15, section 5: "Require
//! server-authoritative mode conversion location validation and dated conversion history."
//! FINDINGS 9: the conversion was confirmed only by the client (standing by the Fatekeeper);
//! the server accepted it anywhere in Pocket Dim or the hideout, and kept no history.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::town;
use lw_kernel::world::modes::{self, ModeChange, ModeRefusal};
use lw_kernel::world::{Kind, World};
use std::sync::Arc;

fn world() -> (World, u32) {
    let mut w = World::new(WorldConfig::for_seats(5, 16), Arc::new(Content::shipped()));
    let id = w.add_character(Kind::Visitor, 7, KNIGHT);
    w.set_online(id, true);
    w.today = 20_437;
    (w, id)
}

fn fatekeeper(w: &World) -> V2 {
    town::station_at(w.terrain.lobby(), town::INSURANCE)
}

/// Everywhere but by the Fatekeeper the server refuses, with the reason, and nothing changes:
/// the middle of Pocket Dim (where the old check said yes), the hideout (likewise), out in a
/// realm, and one step past the Fatekeeper's reach. By the Fatekeeper, to the edge of the
/// reach, it converts.
#[test]
fn only_the_fatekeeper_converts_and_the_server_checks_where_you_stand() {
    let (mut w, id) = world();
    let i = id as usize;
    let f = fatekeeper(&w);
    let places = [
        ("the middle of Pocket Dim", V2 { x: w.town.x, y: w.town.y }),
        ("the hideout, by a chest", w.terrain.chest(0)),
        ("out in a realm", w.terrain.realm()),
        ("just past the Fatekeeper's reach", V2 { x: f.x + town::STATION_REACH + 1, y: f.y }),
    ];
    for (what, at) in places {
        w.chars[i].pos = at;
        assert!(!w.at_fatekeeper(at), "{what}");
        assert_eq!(w.switch_mode(id), Err(ModeRefusal::NotAtFatekeeper), "{what}");
        assert!(w.permadeath(id) && !w.chars[i].converted && w.mode_history(id).is_empty(), "{what}: nothing changed");
    }
    assert!(w.in_town(V2 { x: w.town.x, y: w.town.y }) && w.in_town(w.terrain.chest(0)), "both were enough before");
    // At the edge of the reach: yes.
    w.chars[i].pos = V2 { x: f.x + town::STATION_REACH, y: f.y };
    w.save_soon = false;
    let m = w.switch_mode(id).expect("by the Fatekeeper");
    assert!(w.chars[i].soft && w.chars[i].converted && !w.permadeath(id) && w.mode_swapped(id));
    assert!(w.save_soon, "saved soon: a conversion is for good");
    assert_eq!(m, ModeChange { day: 20_437, tick: w.tick, from: modes::PERMADEATH, to: modes::SOFTCORE, place: modes::AT_FATEKEEPER, x: (f.x + town::STATION_REACH).div_euclid(ONE), y: f.y.div_euclid(ONE) });
    assert_eq!(w.mode_history(id), &[m], "dated, from, to and where, in the history");
    // No way back, and the refusal says so; the history keeps the one entry.
    assert_eq!(w.switch_mode(id), Err(ModeRefusal::NotPermadeath));
    assert_eq!(w.mode_history(id).len(), 1);
    w.audit().unwrap();
}

/// The other refusals: the dead, a character that is Softcore from the start, a resident.
#[test]
fn the_dead_softcore_and_residents_are_refused_with_a_reason() {
    let (mut w, id) = world();
    let f = fatekeeper(&w);
    w.chars[id as usize].pos = f;
    w.chars[id as usize].dead_until = w.tick + 100;
    assert!(!w.chars[id as usize].alive());
    assert_eq!(w.switch_mode(id), Err(ModeRefusal::Dead));
    let soft = w.add_character(Kind::Visitor, 8, ARCHER);
    w.set_online(soft, true);
    (w.chars[soft as usize].soft, w.chars[soft as usize].pos) = (true, f);
    assert_eq!(w.switch_mode(soft), Err(ModeRefusal::NotPermadeath));
    let bot = w.add_character(Kind::Resident, 9, WIZARD);
    w.chars[bot as usize].pos = f;
    assert_eq!(w.switch_mode(bot), Err(ModeRefusal::NotAPlayer));
    assert_eq!(w.switch_mode(9_999), Err(ModeRefusal::NotAPlayer), "no such character");
    for r in [ModeRefusal::NotAPlayer, ModeRefusal::Dead, ModeRefusal::NotPermadeath, ModeRefusal::NotAtFatekeeper] {
        assert!(!r.text().is_empty());
    }
    assert!([id, soft, bot].iter().all(|&c| w.mode_history(c).is_empty()));
}

/// The saved form: `day:tick:from:to:place:x:y` joined by `;`; a damaged entry is skipped, an
/// empty or missing field is no history.
#[test]
fn a_history_round_trips_and_a_damaged_entry_costs_only_itself() {
    let a = ModeChange { day: 20_437, tick: 123_456, from: modes::PERMADEATH, to: modes::SOFTCORE, place: modes::AT_FATEKEEPER, x: -1_234, y: 5_678 };
    let b = ModeChange { day: 20_500, tick: 9, x: 3, y: -4, ..a };
    let text = modes::save_history(&[a, b]);
    assert_eq!(text, "20437:123456:P:S:1:-1234:5678;20500:9:P:S:1:3:-4");
    assert_eq!(modes::load_history(&text), vec![a, b]);
    assert_eq!(modes::load_history("20437:1:P:S:1:2:3;rubbish;1:2:X:S:1:2:3;"), vec![ModeChange { day: 20_437, tick: 1, x: 2, y: 3, ..a }]);
    assert!(modes::load_history("").is_empty());
}
