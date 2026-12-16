//! DR-01 (Austin's decision response 2026-12-16, decision 1): `--egg-hatch-up=off` under the
//! deployed egg configuration. Egg rarity decides pet rarity; pets already owned (including
//! Legendary and Divine pets that hatched up before) are kept as they are.
//!
//! The per-pet acquisition table is `per_pet_acquisition` (ignored; prints the tables in
//! docs/egg-sources-dr01-2026-12-16.md):
//!
//! ```text
//! cargo test --release -p lw-kernel --test egg_hatch_off -- --nocapture
//! cargo test --release -p lw-kernel --test egg_hatch_off per_pet_acquisition -- --ignored --nocapture
//! ```

use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::pet::{self, Book, Egg, EggConfig, EggFormula, HatchUp, Look, Pet, RARITIES};
use lw_kernel::world::pet_econ::PERMADEATH;
use lw_kernel::world::pets::*;
use lw_kernel::world::{Command, Kind, World};
use std::sync::Arc;

/// What `deploy/server.args` runs (Formula D, Pet Sitter and guaranteed rewards up to Rare) with
/// hatching up off instead of `no-divine`.
const DEPLOYED_OFF: EggConfig = EggConfig { formula: EggFormula::D, incubator_top: 2, hatch_up: HatchUp::Off, guaranteed_top: 2 };

fn sitter_world(cfg: EggConfig) -> (World, u32) {
    let mut w = World::new(WorldConfig::for_seats(5, 16), Arc::new(Content::shipped()));
    w.egg_cfg = cfg;
    let id = w.add_character(Kind::Visitor, 21, lw_kernel::class::KNIGHT);
    w.set_online(id, true);
    w.chars[id as usize].bank += 20_000_000;
    w.ledger.gold_minted += 20_000_000;
    w.chars[id as usize].pos = pet::incubator(&w.terrain);
    (w, id)
}

#[test]
fn the_flag_parses_to_off() {
    assert!(pet::HATCH_UPS.iter().any(|&(n, h)| n == "off" && h == HatchUp::Off));
    for egg in 0..RARITIES as u8 {
        for s in 0..20_000u64 {
            assert_eq!(pet::hatched_rarity(egg, lw_kernel::rng::mix(s), HatchUp::Off), egg);
        }
    }
}

/// Every egg rarity, through the world's incubator, under the deployed configuration with
/// hatching up off: the pet is the egg's rarity every time, and the telemetry counts no
/// hatch-up. A Rare egg never makes a Legendary pet.
#[test]
fn every_egg_hatches_at_its_own_rarity_in_the_world() {
    let (mut w, id) = sitter_world(DEPLOYED_OFF);
    let per = 30;
    for egg in 0..RARITIES as u8 {
        for k in 0..per {
            w.restore_pets(id, Book { eggs: vec![Egg { rarity: egg, look: 0 }], ..Book::default() }, 0);
            w.command(id, Command::Pet { op: PET_INCUBATE, arg: 0 });
            for _ in 0..secs(pet::HATCH_SECS) + 3 {
                w.step();
            }
            let b = w.pet_book(id).unwrap();
            assert_eq!(b.pets.len(), 1, "egg {egg} hatch {k}");
            let p = b.pets[0];
            assert_eq!(p.rarity, egg, "egg {egg} hatch {k}");
            // The species comes from the rarity's own pool (its rarity or one below), never retired.
            let s = pet::species(p.species);
            assert!(s.look != Look::Retired && (s.rarity == egg || s.rarity + 1 == egg), "egg {egg}: {}", s.name);
        }
    }
    assert_eq!(w.pet_econ.by[PERMADEATH].hatched_up, [0; RARITIES]);
    w.pet_audit().unwrap();
    w.audit().unwrap();
}

/// Pets owned before the switch keep their species, rarity, level and abilities: a book with a
/// Legendary and a Divine pet that hatched up under the old rule, saved, loaded into a world
/// running hatching-up off, stepped, and saved again, is unchanged.
#[test]
fn pets_owned_before_the_switch_are_kept() {
    let mut book = Book::default();
    for (egg, rarity, r) in [(2u8, 3u8, 11u64), (3, 4, 12), (0, 0, 13), (4, 4, 14)] {
        let mut p = pet::hatch(Egg { rarity: egg, look: 0 }, r);
        p.rarity = rarity; // as if it hatched up under the live rule
        p.level = 7;
        book.pets.push(p);
    }
    book.eggs = vec![Egg { rarity: 3, look: 16 }, Egg { rarity: 2, look: 9 }];
    book.active = Some(1);
    let saved = book.save(0);
    let (loaded, _) = Book::load(&saved);
    let (mut w, id) = sitter_world(DEPLOYED_OFF);
    w.restore_pets(id, loaded, 0);
    for _ in 0..secs(30) {
        w.step();
    }
    let after = w.pet_book(id).unwrap();
    let key = |p: &Pet| (p.species, p.rarity, p.level, p.skills.map(|s| (s.kind, s.quality)));
    assert_eq!(after.pets.iter().map(key).collect::<Vec<_>>(), book.pets.iter().map(key).collect::<Vec<_>>());
    assert_eq!(after.eggs.iter().map(|e| e.rarity).collect::<Vec<_>>(), vec![3, 2]);
    assert_eq!(after.save(0).split(';').nth(4), saved.split(';').nth(4), "pets field saves the same");
    w.pet_audit().unwrap();
}

/// The Pet Sitter under the deployed configuration still sells Common to Rare only, and a
/// bought Rare egg now hatches Rare.
#[test]
fn a_bought_rare_egg_hatches_rare() {
    let (mut w, id) = sitter_world(DEPLOYED_OFF);
    for r in 0..RARITIES as u8 {
        w.command(id, Command::Pet { op: PET_BUY, arg: r });
        w.step();
    }
    let got: Vec<u8> = w.pet_book(id).unwrap().eggs.iter().map(|e| e.rarity).collect();
    assert_eq!(got, vec![0, 1, 2]);
    let rare = got.iter().position(|&r| r == 2).unwrap() as u8;
    w.command(id, Command::Pet { op: PET_INCUBATE, arg: rare });
    for _ in 0..secs(pet::HATCH_SECS) + 3 {
        w.step();
    }
    assert_eq!(w.pet_book(id).unwrap().pets.last().unwrap().rarity, 2);
    w.pet_audit().unwrap();
    w.audit().unwrap();
}

/// Per-pet acquisition under the deployed configuration with hatching up off: eggs an hour by
/// source and danger, each rarity's species pool, and the wait for one specific pet (species at
/// a rarity), mean / median / p90 / p99, from found eggs alone. Bought eggs (Common to Rare) are
/// given in gold. Printed as CSV for the DR-01 report.
#[test]
#[ignore]
fn per_pet_acquisition() {
    let ln = |q: f64| -(1.0 - q).ln();
    let pool = |r: u8| -> Vec<u8> {
        (0..pet::SPECIES.len() as u8).filter(|&i| {
            let s = pet::species(i);
            s.look != Look::Retired && (s.rarity == r || s.rarity + 1 == r)
        }).collect()
    };
    println!("pool,rarity,size,species");
    for r in 0..RARITIES as u8 {
        let p = pool(r);
        println!("pool,{},{},{}", pet::RARITY_NAMES[r as usize], p.len(), p.iter().map(|&i| pet::species(i).name).collect::<Vec<_>>().join("|"));
    }
    // Eggs an hour from ordinary kills (Formula D: chance by danger to 10, then flat; quality by
    // danger), at 700 and 2,600 kills an hour, no Forager.
    println!("\nspecific,who,danger,species,rarity,eggs_h,rarity_share_ppm,pool,per_h,mean_h,median_h,p90_h,p99_h");
    for (who, kph) in [("fresh", 700.0), ("endgame", 2600.0)] {
        for d in [1u8, 5, 10, 15, 20] {
            let eggs = kph * pet::c_egg_chance(d, false) as f64 / 10_000.0;
            let q = pet::d_quality(d, false);
            for r in 2..RARITIES as u8 {
                let p = pool(r);
                for &s in &p {
                    let rate = eggs * q[r as usize] as f64 / 1e6 / p.len() as f64;
                    println!(
                        "specific,{who},{d},{},{},{eggs:.1},{},{},{rate:.6},{:.1},{:.1},{:.1},{:.1}",
                        pet::species(s).name, pet::RARITY_NAMES[r as usize], q[r as usize], p.len(), 1.0 / rate, ln(0.5) / rate, ln(0.9) / rate, ln(0.99) / rate
                    );
                }
            }
        }
    }
    println!("\nbought,rarity,egg_price,pool,expected_gold_for_one_specific_species");
    for r in 0..=2u8 {
        println!("bought,{},{},{},{}", pet::RARITY_NAMES[r as usize], pet::EGG_PRICE[r as usize], pool(r).len(), pet::EGG_PRICE[r as usize] * pool(r).len() as i64);
    }
}
