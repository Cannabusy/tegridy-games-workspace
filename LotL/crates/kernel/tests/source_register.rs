//! The Untiered source register (Austin, Protocol 107 completion review §4, 2026-12-15):
//! every Untiered definition has a class and its sources, the six signature uniques come from
//! their bosses only, the general pool lists each item once at weight 1, and
//! docs/untiered-source-register.md is current. Write it again with
//! `LOTL_WRITE_REGISTER=1 cargo test --release -p lw-kernel --test source_register`.

use lw_kernel::acquisition::{self, Acq};
use lw_kernel::content::Content;
use lw_kernel::item;
use lw_kernel::sources;

fn doc_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/untiered-source-register.md")
}

#[test]
fn every_untiered_item_has_a_class_and_the_six_stay_with_their_bosses() {
    let c = Content::shipped();
    let rows = sources::untiered_register(&c);
    assert_eq!(rows.len(), item::UT_ITEMS.len(), "one row per Untiered definition");
    let n: usize = sources::counts(&rows).iter().map(|x| x.1).sum();
    assert_eq!(n, rows.len(), "each in exactly one class");
    // The general pool's shares add up to the whole, before and now.
    for (what, total) in [("before", rows.iter().map(|r| r.share_before).sum::<f64>()), ("now", rows.iter().map(|r| r.share_now).sum::<f64>())] {
        assert!((total - 1.0).abs() < 1e-9, "general pool shares {what} add to {total}");
    }
    for a in acquisition::ASSIGNED.iter().filter(|a| a.signature) {
        let r = rows.iter().find(|r| r.key == a.key).unwrap_or_else(|| panic!("{} in the register", a.key));
        assert_eq!(r.class, Acq::BossExclusive, "{}", r.name);
        assert!(r.share_before > 0.0, "{} was in the general pool", r.name);
        assert_eq!(r.share_now, 0.0, "{} is out of the general pool", r.name);
        assert!(!r.sources.is_empty());
        for s in &r.sources {
            assert!(s.kind == "dungeon table" && s.place.contains("(boss)") || s.kind == "recipe", "{}: only its boss's table or its recipe: {s:?}", r.name);
        }
        assert!(r.sources.iter().any(|s| s.kind == "dungeon table"), "{} drops from its boss", r.name);
    }
    // Event Horizon keeps its approved alternate path, the plan-only recipe.
    let eh = rows.iter().find(|r| r.key == "staff-event-horizon").unwrap();
    assert!(eh.sources.iter().any(|s| s.kind == "recipe" && s.place.contains("plan only")), "{:?}", eh.sources);
    // Every other item in the general pool before is in it now, and its share only rose.
    for r in rows.iter().filter(|r| !r.signature && r.share_before > 0.0) {
        assert!(r.share_now > r.share_before, "{}: {} -> {}", r.name, r.share_before, r.share_now);
        assert_eq!(r.class, Acq::General, "{}", r.name);
    }
}

/// Register 3 S26 still holds: each class's general pool lists every item once, weight 1, and
/// no dungeon table lists the same item twice for the same enemy.
#[test]
fn no_duplicate_entries() {
    let c = Content::shipped();
    for &k in lw_kernel::class::PLAYABLE.iter() {
        let pool = item::ut_pool(k);
        let mut seen = std::collections::BTreeSet::new();
        for &(g, w) in &pool {
            assert!(seen.insert(item::def_id(g)), "class {k}: listed twice");
            assert_eq!(w, 1, "a weight other than 1 is written in ut_pool");
        }
    }
    for d in &c.dungeons {
        let mut seen = std::collections::BTreeSet::new();
        for l in d.loot.iter().filter(|l| l.pool.is_none()) {
            assert!(seen.insert((l.from, l.def)), "{}: {} listed twice for one enemy", d.id, item::def_key(l.def).unwrap_or_default());
        }
    }
    for p in &c.pools {
        let mut seen = std::collections::BTreeSet::new();
        assert!(p.entries.iter().all(|e| seen.insert(e.0)), "pool {}: an item twice (write a weight instead)", p.id);
    }
}

fn review_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/acquisition-review.md")
}

/// S45: every flagged item is reviewed once, in a batch, with a reason; nothing is applied (each
/// is still general and in the pool); the six signature uniques are not among them.
#[test]
fn every_flagged_item_is_reviewed_once() {
    let c = Content::shipped();
    let rows = sources::untiered_register(&c);
    let rev = sources::acquisition_review(&c, &rows);
    assert_eq!(rev.len(), rows.iter().filter(|r| r.flag.is_some()).count());
    for r in &rev {
        assert!(!r.reason.is_empty() && sources::BATCHES.iter().any(|b| b.id == r.batch), "{}", r.row.name);
        assert_eq!(r.row.class, Acq::General, "{}: nothing applied", r.row.name);
        assert!(r.row.share_now > 0.0 && !r.row.signature, "{}", r.row.name);
    }
    // Taking nothing out changes nothing; taking items out only raises the others.
    let none = std::collections::BTreeSet::new();
    let (held, lo, hi, _, _) = sources::move_effect(&none);
    assert_eq!((held, lo, hi), (0.0, 1.0, 1.0));
}

#[test]
fn review_doc_is_current() {
    let c = Content::shipped();
    let rows = sources::untiered_register(&c);
    let text = sources::review_markdown(&c, &rows);
    let path = review_path();
    if std::env::var("LOTL_WRITE_REGISTER").is_ok() {
        std::fs::write(&path, &text).expect("write the review");
        println!("wrote {}", path.display());
        return;
    }
    let have = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(have == text, "docs/acquisition-review.md is out of date. Write it again:\n    LOTL_WRITE_REGISTER=1 cargo test --release -p lw-kernel --test source_register");
}

#[test]
fn register_doc_is_current() {
    let c = Content::shipped();
    let rows = sources::untiered_register(&c);
    let text = sources::register_markdown(&rows);
    let path = doc_path();
    if std::env::var("LOTL_WRITE_REGISTER").is_ok() {
        std::fs::write(&path, &text).expect("write the register");
        println!("wrote {}", path.display());
        return;
    }
    let have = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(have == text, "docs/untiered-source-register.md is out of date (an Untiered item or a loot row changed). Write it again:\n    LOTL_WRITE_REGISTER=1 cargo test --release -p lw-kernel --test source_register");
}
