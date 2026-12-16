//! DR-03 code changes that ride with protocol 127, alone in this binary because the value
//! ceiling is process-wide (`town::set_uncapped_values`, set once by the server at start):
//! - D2: a herb, ore or essence item row is worth one unit of its stack, the same as the
//!   stackable code the Market lists it as (it read 800, a T0 piece's worth);
//! - `--uncapped-values` (off): default worths lose the 2B ceiling.

use lw_kernel::item::{self, Mods};
use lw_kernel::town;

#[test]
fn material_rows_price_as_their_stack_and_the_ceiling_lifts_only_when_asked() {
    for k in 0..3u8 {
        let row = item::material(k, 1);
        assert_eq!(item::material_of(row), Some(k));
        assert_eq!(town::code_price(row), town::STACK_PRICES[k as usize], "D2: material {k}");
        assert_eq!(town::code_price(row), town::code_price(town::stackable(k as usize)), "the row and the stack agree");
        assert_eq!(town::code_price(item::material(k, 40)), town::STACK_PRICES[k as usize], "a unit price, whatever the stack");
    }
    // The dearest thing the tables know: a Divine piece of the top tier.
    let top = item::all_gear().into_iter().max_by_key(|&g| town::code_price(g | Mods { rarity: 4, ..Mods::default() }.pack())).unwrap();
    let divine = top | Mods { rarity: 4, ..Mods::default() }.pack();
    assert_eq!(town::value_cap(), town::VALUE_CAP, "off by default");
    let capped = town::default_price(divine);
    assert!(capped <= town::VALUE_CAP);
    town::set_uncapped_values(true);
    let free = town::default_price(divine);
    assert!(free >= capped, "{free} < {capped}");
    assert_eq!(town::value_cap(), i64::MAX);
    town::set_uncapped_values(false);
    assert_eq!(town::default_price(divine), capped, "and back");
    println!("dearest Divine: capped {capped}, uncapped {free}");
}
