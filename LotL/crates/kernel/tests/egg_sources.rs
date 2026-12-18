//! REV-011 candidate `--egg-guaranteed-top=<rarity>` (with `--egg-incubator-top`): no
//! guaranteed reward and no purchase gives a Legendary or Divine egg. The ignored test prints
//! every guaranteed source of Legendary/Divine eggs or gear with its yearly yield per player.
//!
//!     cargo test --release -p lw-kernel --test egg_sources -- --ignored --nocapture

use lw_kernel::config::*;
use lw_kernel::item;
use lw_kernel::journey::{self as jn};
use lw_kernel::pet::{EggConfig, EGG_LIVE};
use lw_kernel::world::{Command, Kind, World};

const DAY: u32 = 20_799;
const CAPPED: EggConfig = EggConfig { incubator_top: 2, guaranteed_top: 2, ..EGG_LIVE };

fn world(eggs: EggConfig) -> (World, u32) {
    let content = std::sync::Arc::new(lw_kernel::content::Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(5, 16), content);
    w.egg_cfg = eggs;
    let id = w.add_character(Kind::Visitor, 21, lw_kernel::class::KNIGHT);
    w.set_online(id, true);
    w.set_today(DAY);
    for _ in 0..TICK_HZ {
        w.step();
    }
    (w, id)
}

/// Eggs in the pack and bank, and waiting in the reward chest (pass rewards go there).
fn eggs_held(w: &World, id: u32) -> Vec<u8> {
    let i = id as usize;
    let held = w.chars[i].pack.iter().chain(w.vaults[i].iter()).map(|&g| (g, item::stack_count(g).max(1) as usize));
    let chest = w.journey(id).chest.into_iter().map(|s| (s.item, s.count as usize));
    held.chain(chest).filter_map(|(g, n)| item::item(g).and_then(|it| it.egg_rarity()).map(|r| std::iter::repeat(r).take(n))).flatten().collect()
}

/// Claim premium pass tiers 10, 20 and 30: live gives Legendary, Legendary, Divine; capped,
/// three Rare eggs. The gold that comes with them is unchanged.
#[test]
fn the_pass_gives_no_egg_above_the_cap() {
    for (cfg, want) in [(EGG_LIVE, vec![3u8, 3, 4]), (CAPPED, vec![2, 2, 2])] {
        let (mut w, id) = world(cfg);
        let mut j = w.journey(id);
        j.points = jn::PASS_STEP * 30;
        j.premium = true;
        w.restore_journey(id, j);
        w.chars[id as usize].pos = w.town;
        let bank = w.chars[id as usize].bank;
        for t in [10u8, 20, 30] {
            w.command(id, Command::Journey { op: jn::OP_PASS_CLAIM, a: t, b: 1 });
            w.step();
        }
        let mut got = eggs_held(&w, id);
        got.sort();
        assert_eq!(got, want, "{}", cfg.describe());
        let gold: i64 = [20, 30].iter().map(|&t| jn::pass_reward(t, true).gold).sum();
        assert_eq!(w.chars[id as usize].bank - bank, gold, "gold unchanged");
        w.audit().expect("ledger");
    }
}

#[test]
fn capping_only_touches_rarer_eggs() {
    for t in 1..=jn::PASS_TIERS {
        for premium in [false, true] {
            let r = jn::pass_reward(t, premium);
            let c = jn::cap_egg(r, 2);
            assert_eq!((c.gold, c.mats, c.count, c.points), (r.gold, r.mats, r.count, r.points));
            match item::item(r.item).and_then(|it| it.egg_rarity()) {
                Some(e) if e > 2 => assert_eq!(c.item, item::egg_item(2)),
                _ => assert_eq!(c.item, r.item),
            }
        }
    }
    // The client learns both tops.
    let b = CAPPED.client_byte();
    let back = EggConfig::from_client_byte(Some(b));
    assert_eq!((back.incubator_top, back.guaranteed_top), (2, 2));
    assert_eq!(EggConfig::from_client_byte(None), EGG_LIVE);
    assert!(!back.sells(3) && !back.sells(4) && back.sells(2));
}

/// Every guaranteed or bought source of Legendary/Divine eggs and gear, per player per year.
#[test]
#[ignore]
fn list_guaranteed_sources() {
    let count = |premium: bool, cap: u8| {
        let mut n = [0u32; 5];
        for t in 1..=jn::PASS_TIERS {
            if let Some(e) = item::item(jn::cap_egg(jn::pass_reward(t, premium), cap).item).and_then(|it| it.egg_rarity()) {
                n[e as usize] += 1;
            }
        }
        n
    };
    let cal = |cap: u8| {
        let mut n = [0u32; 5];
        for d in 1..=jn::CALENDAR_DAYS {
            if let Some(e) = item::item(jn::cap_egg(jn::calendar_reward(d), cap).item).and_then(|it| it.egg_rarity()) {
                n[e as usize] += 1;
            }
        }
        n
    };
    for (name, cap) in [("live", 4u8), ("capped (Rare)", 2)] {
        let (f, p, c) = (count(false, cap), count(true, cap), cal(cap));
        println!("{name}: free pass L/D a month {}/{}, premium {}/{}, calendar {}/{}; a year (12 seasons): free {}/{}, premium {}/{}, calendar {}/{}", f[3], f[4], p[3], p[4], c[3], c[4], f[3] * 12, f[4] * 12, p[3] * 12, p[4] * 12, c[3] * 12, c[4] * 12);
    }
}
