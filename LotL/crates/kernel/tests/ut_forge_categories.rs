//! D-BASE-3 candidate (`--ut-forge-categories`, off; Austin 2026-12-19 00:16 UTC): an Untiered
//! piece's forge steps by its acquisition category (items.json `"ut_category"`): catalysts for
//! the Legendary and Divine step (his initial candidate 0/0, 0/1, 0/1, 1/1, 1/3, 3/10) and the
//! ingots and essence of the category's tier. Tiered pieces and the live F1 rule are unchanged.
//! The economics are in tools/valuation/forge_ut.py and docs/forge-categories-2026-12-19.md.

use lw_kernel::content::Content;
use lw_kernel::item::{self, Mods};
use lw_kernel::progression::*;
use lw_shared::itemdef::{ut_category_of, UT_CATEGORIES};

fn f1() -> EconConfig {
    EconConfig { forge_f1: true, catalyst_x: CATALYST_X_F1, ..EconConfig::B_ALL }
}

fn cats() -> EconConfig {
    EconConfig { ut_forge_categories: true, ..f1() }
}

fn ut(c: &Content, key: &str) -> item::Gear {
    item::def_gear(c.items.by_key(key).unwrap_or_else(|| panic!("{key}")).def)
}

fn at(_cfg: &EconConfig, g: item::Gear, r: u8) -> item::Gear {
    g | Mods { rarity: r, ..Mods::default() }.pack()
}

#[test]
fn the_flag_is_off_needs_f1_and_reaches_the_client() {
    assert!(EconConfig::FLAGS.contains(&"--ut-forge-categories"));
    assert!(!EconConfig::LIVE.ut_forge_categories && !EconConfig::B_ALL.ut_forge_categories);
    let a = |v: &[&str]| EconConfig::from_args(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert!(!a(&["--ut-forge-categories"]).ut_forge_categories, "needs the F1 forge");
    let on = a(&["--ut-forge-categories", "--forge-f1", "--divine-catalyst", "--upgrade-candidate"]);
    assert!(on.ut_forge_categories && on.describe().contains("Untiered forge by acquisition category"));
    // The client learns it from the second crafting byte; an older server sends none (off).
    assert!(EconConfig::from_craft_bytes(on.craft_bits(), Some(on.craft_bits2())).ut_forge_categories);
    assert!(!EconConfig::from_craft_bytes(on.craft_bits(), None).ut_forge_categories);
    assert_eq!(EconConfig::from_craft_bytes(on.craft_bits(), Some(on.craft_bits2())).craft_bits(), on.craft_bits());
}

/// Every live Untiered row carries one of the six categories; no other row has one.
#[test]
fn every_untiered_row_has_a_category() {
    let c = Content::shipped();
    let mut by = [0usize; 6];
    for d in c.items.defs.iter().filter(|d| !d.retired) {
        match (d.class == lw_shared::itemdef::UNTIERED, d.ut_category) {
            (true, Some(k)) => by[k as usize] += 1,
            (true, None) => panic!("{} has no ut_category", d.key),
            (false, Some(_)) => panic!("{} is not Untiered", d.key),
            (false, None) => {}
        }
        assert_eq!(ut_category_of(d.def), d.ut_category, "{}", d.key);
    }
    // SB-01 (Austin 2026-12-16 22:19 UTC): 6 Accessible, 23 Desirable, 57 Rare endgame, 67
    // Exceptional, 19 Mega-rare, 2 Mythical.
    assert_eq!(by, [6, 23, 57, 67, 19, 2], "{UT_CATEGORIES:?}");
}

#[test]
fn catalysts_and_materials_follow_the_category() {
    let c = Content::shipped();
    let (f1, on) = (f1(), cats());
    for d in c.items.defs.iter().filter(|d| !d.retired && d.ut_category.is_some()) {
        let g = item::def_gear(d.def);
        let k = d.ut_category.unwrap() as usize;
        let (mt, l, dv) = UT_FORGE_BY_CATEGORY[k];
        let steps: Vec<u32> = (0..5).map(|r| on.forge_catalysts(at(&on, g, r))).collect();
        assert_eq!(steps, vec![0, 0, l, dv, 0], "{}", d.key);
        // The flat F1 rule without the flag.
        assert_eq!((0..5).map(|r| f1.forge_catalysts(at(&f1, g, r))).collect::<Vec<_>>(), vec![0, 0, 3, 10, 0], "{}", d.key);
        // Ingots and essence are the category tier's, at every step, and scrap follows them.
        let it = item::item(g).unwrap();
        assert_eq!(on.forge_tier(&it), mt);
        for r in 0..4u8 {
            let (_, m, bars) = on.forge_cost(at(&on, g, r), 3).unwrap();
            assert_eq!((m[2], bars), (upgrade_essence(mt, r + 1), Some((upgrade_metal(mt), upgrade_bars(mt, r + 1)))), "{} to {}", d.key, r + 1);
        }
    }
    // Austin's numbers, in the order of `UT_CATEGORIES`.
    assert_eq!(UT_FORGE_BY_CATEGORY.map(|(_, l, d)| (l, d)), [(0, 0), (0, 1), (0, 1), (1, 1), (1, 3), (3, 10)]);
    // Material tiers never rise with scarcity falling, and the scarce three keep T10 amounts.
    assert!(UT_FORGE_BY_CATEGORY.windows(2).all(|w| w[0].0 <= w[1].0));
    assert_eq!(UT_FORGE_BY_CATEGORY[3..].iter().map(|r| r.0).collect::<Vec<_>>(), vec![10, 10, 10]);
    // Tiered pieces are untouched.
    for t in 0..=10u8 {
        let g = item::weapon(0, t);
        for r in 0..5u8 {
            assert_eq!(on.forge_catalysts(at(&on, g, r)), f1.forge_catalysts(at(&f1, g, r)), "T{t} r{r}");
            if r < 4 {
                assert_eq!(on.forge_cost(at(&on, g, r), 3), f1.forge_cost(at(&f1, g, r), 3), "T{t} r{r}");
            }
        }
    }
    // The Mythical rows keep today's rule exactly.
    let myth = c.items.defs.iter().find(|d| d.ut_category == Some(5)).unwrap();
    let g = item::def_gear(myth.def);
    for r in 0..4u8 {
        assert_eq!(on.forge_cost(at(&on, g, r), 3), f1.forge_cost(at(&f1, g, r), 3));
        assert_eq!(on.forge_catalysts(at(&on, g, r)), f1.forge_catalysts(at(&f1, g, r)));
    }
}

/// Scrapping returns a share of what the forge path really cost under the flag, never the T10
/// amounts a cheaper category no longer pays.
#[test]
fn scrap_follows_the_category_materials() {
    let c = Content::shipped();
    let on = cats();
    let off = f1();
    let acc = c.items.defs.iter().find(|d| d.ut_category == Some(0)).unwrap();
    let g = at(&on, item::def_gear(acc.def), 4);
    let (_, b_on) = on.scrap_back(g, &c.blueprints).unwrap();
    let (_, b_off) = off.scrap_back(g, &c.blueprints).unwrap();
    let bars = |b: [Option<(u8, u32)>; 2]| b.iter().flatten().filter(|(k, _)| *k == upgrade_metal(10)).map(|(_, n)| *n).sum::<u32>();
    assert!(bars(b_on) < bars(b_off), "{b_on:?} vs {b_off:?}");
    let _ = ut(&c, "greatsword-riftreaver");
}

/// D-BASE-3 tiered option 3 (`--forge-low-steps`, off; Austin's card 2026-12-19 08:41 UTC):
/// tiered steps to Uncommon and Rare take `FORGE_LOW_STEP_PCT` of their materials; Legendary
/// and Divine steps, catalysts and Untiered pieces are unchanged.
#[test]
fn low_steps_cut_only_tiered_common_to_rare() {
    let a = |v: &[&str]| EconConfig::from_args(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert!(EconConfig::FLAGS.contains(&"--forge-low-steps") && !EconConfig::LIVE.forge_low_steps);
    let base = f1();
    let on = EconConfig { forge_low_steps: true, ..base };
    assert!(a(&["--forge-low-steps"]).forge_low_steps);
    assert!(EconConfig::from_craft_bytes(on.craft_bits(), Some(on.craft_bits2())).forge_low_steps);
    assert!(!EconConfig::from_craft_bytes(on.craft_bits(), None).forge_low_steps);
    for t in 0..=10u8 {
        let g = item::weapon(0, t);
        for r in 0..4u8 {
            let (lo, hi) = (on.forge_cost(at(&on, g, r), 3).unwrap(), base.forge_cost(at(&base, g, r), 3).unwrap());
            let p = FORGE_LOW_STEP_PCT[t as usize];
            if r < 2 {
                let (b, e) = (upgrade_bars(t, r + 1), upgrade_essence(t, r + 1));
                assert_eq!(lo.2, Some((upgrade_metal(t), ((b * p + 50) / 100).max(1))), "T{t} to {}", r + 1);
                assert_eq!(lo.1[2], ((e * p + 50) / 100).max(ESSENCE_MIN));
                assert!(lo.2.unwrap().1 <= hi.2.unwrap().1);
            } else {
                assert_eq!(lo, hi, "T{t} to {}: Legendary and Divine unchanged", r + 1);
            }
            assert_eq!(on.forge_catalysts(at(&on, g, r)), base.forge_catalysts(at(&base, g, r)));
        }
    }
    let c = Content::shipped();
    let ut = item::def_gear(c.items.by_key("greatsword-riftreaver").unwrap().def);
    for r in 0..4u8 {
        assert_eq!(on.forge_cost(at(&on, ut, r), 3), base.forge_cost(at(&base, ut, r), 3), "Untiered unchanged");
    }
}

/// With `--forge-low-steps`, scrapping a tiered Common-Rare piece gives back the workbench share
/// at the low steps' percent too (the scrap candidate gave 1-11x the day-zero guide).
#[test]
fn low_steps_scrap_follows_the_cheaper_path() {
    let c = Content::shipped();
    let base = EconConfig { scrap: true, ..f1() };
    let on = EconConfig { forge_low_steps: true, ..base };
    for t in [0u8, 4, 6, 10] {
        for r in 0..5u8 {
            let g = at(&on, item::weapon(0, t), r);
            let (m0, b0) = base.scrap_back(g, &c.blueprints).unwrap();
            let (m1, b1) = on.scrap_back(g, &c.blueprints).unwrap();
            let n = |b: [Option<(u8, u32)>; 2]| b.iter().flatten().map(|x| x.1).sum::<u32>();
            assert!(n(b1) <= n(b0) && m1.iter().zip(m0).all(|(a, b)| *a <= b), "T{t} r{r}");
        }
    }
    let ut = item::def_gear(c.items.by_key("greatsword-riftreaver").unwrap().def);
    assert_eq!(on.scrap_back(ut, &c.blueprints), base.scrap_back(ut, &c.blueprints), "Untiered unchanged");
}
