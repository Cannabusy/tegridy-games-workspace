//! ECON-BASE day-zero baseline table (on by default since Austin's 2026-12-18 23:18 UTC
//! approval): the shipped table sets where the Market's guide starts and drifts back to, and
//! nothing else. Alone in its file: the table is process-wide (`pricing::baseline`).

use lw_kernel::content::Content;
use lw_kernel::{item, pricing, town};

#[test]
fn the_shipped_table_moves_guides_only() {
    let c = Content::shipped();
    let d = &c.dungeons;
    // Malformed tables are refused whole.
    for bad in ["zz\t5\n", "10\t0\n", "10\n", "10\tabc\n"] {
        assert!(pricing::parse_baseline(bad).is_err(), "{bad:?}");
    }
    let shipped = pricing::parse_baseline(pricing::SHIPPED_BASELINE).expect("the shipped table parses");
    assert!(shipped.len() > 3000, "every Market code and rarity ({})", shipped.len());
    // Austin 2026-12-18 23:29 UTC: no default valuation over about 1.2B, at any rarity.
    assert!(shipped.values().all(|&v| v <= 1_200_000_000), "a default over 1.2B");

    let sword = town::listing(item::weapon_in(item::SWORD, 3));
    let top = town::listing(item::weapon_in(item::SWORD, 10) | 3 << 8);
    for code in [sword, top] {
        let b = pricing::baseline_price(code).expect("the shipped table prices it");
        assert_eq!(b, shipped[&code]);
        assert_eq!(pricing::initial_guide(code, d), b, "the guide starts at the table");
        // Shop price, stock worth and insurance are not the guide: today's tables still.
        assert_ne!(town::price_in(code, d), b);
    }
    assert!(pricing::baseline_hash().is_some());
    assert!(pricing::set_baseline_prices("10\t5\n").is_err(), "set once, before first use only");

    // A world's saved guides start again from the table (listings and offers are not touched).
    let other = 0xFFFF_FFFF_u64 << 20; // no such code: the table does not price it
    let mut w = lw_kernel::world::World::new(lw_kernel::config::WorldConfig::for_seats(1, 4), std::sync::Arc::new(c.clone()));
    w.restore_guides(&format!("{sword}\t9999999\n{other}\t777\n"));
    assert_eq!(w.reset_guides_to_baseline(), 1);
    assert_eq!(w.guide(sword), shipped[&sword]);
    assert_eq!(w.reset_guides_to_baseline(), 0, "idempotent");
}
