//! ECON-BASE `--baseline-prices` candidate (off): the day-zero baseline table sets where the
//! Market's guide starts and drifts back to, and nothing else. Alone in its file: the table is
//! process-wide (`pricing::set_baseline_prices`, set once by the server at start).

use lw_kernel::content::Content;
use lw_kernel::{item, pricing, town};

#[test]
fn the_table_moves_guides_only() {
    let c = Content::shipped();
    let d = &c.dungeons;
    let sword = town::listing(item::weapon_in(item::SWORD, 3));
    let other = town::listing(item::weapon_in(item::SWORD, 4));
    let (guide, shop, worth, insure) = (pricing::initial_guide(sword, d), town::shop_cost(sword, d), town::price_in(sword, d), town::insurance_cost(sword, d));
    assert!(pricing::baseline_price(sword).is_none() && pricing::baseline_hash().is_none(), "off unless loaded");

    // Malformed tables are refused whole.
    for bad in ["zz\t5\n", "10\t0\n", "10\n", "10\tabc\n"] {
        assert!(pricing::parse_baseline(bad).is_err(), "{bad:?}");
    }
    let text = format!("code\tvalue\tkey\n# comment\n{sword:x}\t4321\tsword\n");
    assert_eq!(pricing::set_baseline_prices(&text), Ok(1));
    assert!(pricing::set_baseline_prices(&text).is_err(), "set once");
    assert!(pricing::baseline_hash().is_some());

    assert_eq!(pricing::initial_guide(sword, d), 4321);
    assert_ne!(guide, 4321);
    assert_eq!(pricing::initial_guide(other, d), town::price_in(other, d), "codes not in the table keep today's guide");
    // Shop price, stock worth and insurance are not the guide.
    assert_eq!((town::shop_cost(sword, d), town::price_in(sword, d), town::insurance_cost(sword, d)), (shop, worth, insure));

    // A world's saved guides start again from the table (listings and offers are not touched).
    let mut w = lw_kernel::world::World::new(lw_kernel::config::WorldConfig::for_seats(1, 4), std::sync::Arc::new(c.clone()));
    w.restore_guides(&format!("{sword}\t9999999\n{other}\t777\n"));
    assert_eq!(w.reset_guides_to_baseline(), 1);
    assert_eq!(w.guide(sword), 4321);
    assert_eq!(w.guide(other), 777, "a guide the table does not price keeps where players moved it");
    assert_eq!(w.reset_guides_to_baseline(), 0, "idempotent");
}
