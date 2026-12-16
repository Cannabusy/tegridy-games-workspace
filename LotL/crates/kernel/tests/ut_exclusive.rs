//! LOOT-011/014 candidate `--ut-exclusive`: the Untiered items the acquisition review
//! recommends for a class (batches A, B, C, E, F) roll a blank in the general pool instead of
//! dropping. No redistribution: every other item keeps exactly its chance.
//!
//!     cargo test --release -p lw-kernel --test ut_exclusive -- --nocapture

use lw_kernel::config::WorldConfig;
use lw_kernel::content::Content;
use lw_kernel::item;
use lw_kernel::progression::EconConfig;
use lw_kernel::rng::mix;
use lw_kernel::sources;
use lw_kernel::world::World;
use std::sync::Arc;

#[test]
fn the_flag_parses_and_the_set_is_the_review() {
    assert!(EconConfig::FLAGS.contains(&"--ut-exclusive"));
    assert!(EconConfig::from_args(&["--ut-exclusive".into()]).ut_exclusive);
    assert!(!EconConfig::LIVE.ut_exclusive && !EconConfig::B_CAT.ut_exclusive);
    let c = Content::shipped();
    let set = sources::exclusive_candidates(&c);
    let rows = sources::untiered_register(&c);
    let review = sources::acquisition_review(&c, &rows);
    // Every item of batches A, B, C, E and F; none of D or G (kept general).
    for r in &review {
        let want = matches!(r.batch, "A" | "B" | "C" | "E" | "F");
        assert_eq!(set.contains(&r.row.def), want, "{} in batch {}", r.row.def, r.batch);
    }
    assert_eq!(set.len(), 95, "the review's A+B+C+E+F count");
    // Each still has its own source (a table row or a recipe): taking it off the pool leaves a way to get it.
    for r in review.iter().filter(|r| set.contains(&r.row.def)) {
        assert!(r.row.sources.iter().any(|s| s.kind != "general pool"), "{} would have no source left: {:?}", r.row.def, r.row.sources.iter().map(|s| s.kind).collect::<Vec<_>>());
    }
}

#[test]
fn off_is_live_and_on_only_blanks_the_exclusives() {
    let content = Arc::new(Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(3, 8), content.clone());
    let set = sources::exclusive_candidates(&content);
    let (mut kept, mut n) = (0u64, 0u64);
    for i in 0..40_000u64 {
        let class = lw_kernel::class::PLAYABLE[(i % lw_kernel::class::PLAYABLE.len() as u64) as usize];
        let r = mix(i ^ 0x07A4);
        w.econ_cfg = EconConfig::LIVE;
        let off = w.general_untiered(class, r);
        assert_eq!(off, item::drop_untiered(Some(class), r), "off is live");
        w.econ_cfg = EconConfig { ut_exclusive: true, ..EconConfig::LIVE };
        let on = w.general_untiered(class, r);
        if set.contains(&item::def_id(off)) {
            assert_eq!(on, 0);
        } else {
            assert_eq!(on, off, "every other pick drops exactly as before");
            kept += 1;
        }
        n += 1;
    }
    let share = kept as f64 / n as f64;
    // The review's figure: 43.87% of general-pool drops are the exclusives.
    println!("kept {:.2}% of general-pool drops", share * 100.0);
    assert!((share - (1.0 - 0.4387)).abs() < 0.01, "kept {share}");
}
