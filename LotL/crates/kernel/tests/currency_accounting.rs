//! Currency accounting (ECON-011, P121 §36) and the residents' balances by origin (RES-004,
//! P121 §14): every gold minted or burned is counted under a named flow, the flows sum to the
//! ledger, and `currency.tsv`'s holdings reconcile with the supply. Logging only.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::item;
use lw_kernel::town;
use lw_kernel::world::econ::{self, FLOWS, HOLDINGS, MINTS};
use lw_kernel::world::watch::RESIDENT_COLUMNS;
use lw_kernel::world::{Command, Kind, World};
use std::sync::Arc;

fn world() -> World {
    World::new(WorldConfig::for_seats(7, 16), Arc::new(Content::shipped()))
}

fn player(w: &mut World, seed: u64) -> u32 {
    let id = w.add_character(Kind::Visitor, seed, KNIGHT);
    w.set_online(id, true);
    w.chars[id as usize].pos = V2 { x: w.town.x, y: w.town.y };
    w.chars[id as usize].pack = [0; item::PACK_SLOTS];
    id
}

fn flows_match_ledger(w: &World) {
    let (mints, burns) = w.econ.flow.split_at(MINTS);
    assert_eq!(mints.iter().sum::<i64>(), w.ledger.gold_minted, "mints {:?}", w.econ.flow);
    assert_eq!(burns.iter().sum::<i64>(), w.ledger.gold_burned, "burns {:?}", w.econ.flow);
}

fn holdings(w: &World) -> Vec<i64> {
    let line = w.currency_line("", 7 * 86_400);
    let v: Vec<i64> = line.trim_end().split('\t').map(|x| x.parse().unwrap()).collect();
    assert_eq!(v.len(), FLOWS.len() + HOLDINGS.len());
    v[FLOWS.len()..].to_vec()
}

#[test]
fn every_flow_is_named_and_the_books_reconcile() {
    let mut w = world();
    let (a, b) = (player(&mut w, 21), player(&mut w, 22));
    // Admin gold, gold packs and the daily login are minted under their own names.
    w.admin_gold(b, 50_000_000);
    w.command(a, Command::BuyGold { pack: 0 });
    w.step();
    w.grant_daily(a);
    assert_eq!(w.econ.flow[econ::F_ADMIN], 50_000_000);
    assert_eq!(w.econ.flow[econ::F_GOLD_PACKS], town::GOLD_PACKS[0].gold);
    // A Market trade: the seller's tax is burned as Market tax.
    w.admin_give(a, item::def_id(item::weapon(KNIGHT, 3)), 1).unwrap();
    w.step();
    let code = town::plain(item::weapon(KNIGHT, 3));
    let price = w.guide(code);
    w.command(a, Command::Offer { slot: 0, code, buy: false, qty: 1, price });
    w.command(b, Command::Offer { slot: 0, code, buy: true, qty: 1, price });
    for _ in 0..3 {
        w.step();
    }
    assert!(w.econ.flow[econ::B_TAX] > 0, "the trade's tax is a named burn");
    flows_match_ledger(&w);
    let h = holdings(&w);
    let at = |k: &str| h[HOLDINGS.iter().position(|&x| x == k).unwrap()];
    assert_eq!(at("unreconciled"), 0, "everything held adds up to the supply");
    assert_eq!(at("supply"), w.money_supply());
    assert_eq!(at("tester_held"), w.chars[b as usize].purse() + w.exchange.offers[b as usize].iter().map(|o| o.held_gold()).sum::<i64>(), "admin gold made b a tester: its gold is apart");
    assert!(at("human_active") > 0 && at("human_active") <= at("human_carried") + at("human_bank") + at("human_escrow"));
    w.audit().unwrap();
}

#[test]
fn residents_balances_by_origin() {
    let mut w = world();
    let r = w.add_character(Kind::Resident, 31, KNIGHT);
    w.set_online(r, true);
    w.chars[r as usize].pos = V2 { x: w.town.x, y: w.town.y };
    w.chars[r as usize].pack = [0; item::PACK_SLOTS];
    let p = player(&mut w, 32);
    w.chars[p as usize].bank += 10_000_000;
    w.ledger.gold_minted += 10_000_000;
    w.econ.flow[econ::F_ADMIN] += 10_000_000;
    // The resident lists two swords; a player buys one.
    let sword = item::weapon(KNIGHT, 2);
    w.chars[r as usize].pack[0] = sword;
    w.chars[r as usize].pack[1] = sword;
    w.step();
    let code = town::plain(sword);
    let price = w.guide(code);
    w.command(r, Command::Offer { slot: 0, code, buy: false, qty: 2, price });
    w.step();
    w.command(p, Command::Offer { slot: 0, code, buy: true, qty: 1, price });
    for _ in 0..3 {
        w.step();
    }
    let m = w.watch.resident_market;
    assert_eq!(m.listed_units, 2);
    assert_eq!((m.sold_human_units, m.sold_human_gold), (1, price));
    assert_eq!(m.granted_gold, 0, "residents are granted no gold (P121 §14)");
    let line = w.watch_report("0\t0\t");
    let v: Vec<&str> = line.trim_end().split('\t').collect();
    assert_eq!(v.len(), 2 + RESIDENT_COLUMNS.len());
    let col = |k: &str| v[2 + RESIDENT_COLUMNS.iter().position(|&x| x == k).unwrap()].parse::<i64>().unwrap();
    assert_eq!(col("gold_from_sales"), price - m.tax);
    assert_eq!(col("unsold_units"), 1);
    assert_eq!(col("sequestered_gold"), col("gold_held"));
    flows_match_ledger(&w);
    w.audit().unwrap();
}

#[test]
fn wealth_distribution_columns() {
    // ECON-014: percentiles, top shares and Gini (per-mille) from players' gold.
    let s = econ::wealth_stats(vec![100, 0, 0, 0]);
    assert_eq!(s, [4, 0, 0, 0, 0, 0, 100, 1000, 1000, 750]);
    let even = econ::wealth_stats(vec![10; 200]);
    assert_eq!((even[2], even[7], even[8], even[9]), (10, 10, 100, 0), "equal wealth: top 1% holds 1%, top 10% holds 10%, Gini 0");
    assert_eq!(econ::wealth_stats(Vec::new()), [0; 10]);
    let mut w = world();
    let a = player(&mut w, 41);
    w.chars[a as usize].bank += 1_000;
    w.ledger.gold_minted += 1_000;
    w.econ.flow[econ::F_ADMIN] += 1_000;
    let h = holdings(&w);
    let at = |k: &str| h[HOLDINGS.iter().position(|&x| x == k).unwrap()];
    assert_eq!((at("wealth_players"), at("wealth_median"), at("unreconciled")), (1, 1_000, 0));
}

/// Writes sample `currency.tsv`, `economy.tsv` and `economy-residents.tsv` from a matured world of
/// residents, a line every 10 game minutes, to the folder in ECON_LOGS_OUT (tools/econ-report
/// reads them). Run by hand:
/// `ECON_LOGS_OUT=/tmp/econ cargo test --release -p lw-kernel --test currency_accounting sample_logs -- --ignored`
#[test]
#[ignore]
fn sample_logs() {
    use lw_kernel::harness::Harness;
    let out = std::path::PathBuf::from(std::env::var("ECON_LOGS_OUT").unwrap_or_else(|_| "/tmp/econ-logs".into()));
    std::fs::create_dir_all(&out).unwrap();
    let mut h = Harness::new(WorldConfig::for_seats(48, 60), Arc::new(Content::shipped()), 0);
    h.mature();
    let lead = |w: &World| format!("{}\t{}\t", 1_765_000_000 + w.tick / TICK_HZ, w.tick / TICK_HZ);
    let (mut cur, mut eco, mut res) = (
        format!("unix_time\tworld_secs\t{}\t{}\n", FLOWS.join("\t"), HOLDINGS.join("\t")),
        format!("unix_time\tworld_secs\t{}\t{}\n", econ::COLUMNS.join("\t"), lw_kernel::world::pet_econ::PetEcon::header()),
        format!("unix_time\tworld_secs\t{}\n", RESIDENT_COLUMNS.join("\t")),
    );
    for _ in 0..6 {
        for _ in 0..TICK_HZ * 600 {
            h.step();
        }
        let l = lead(&h.world);
        cur += &h.world.currency_line(&l, 7 * 86_400);
        eco += &h.world.economy_lines(&l);
        res += &h.world.watch_report(&l);
    }
    std::fs::write(out.join("currency.tsv"), cur).unwrap();
    std::fs::write(out.join("economy.tsv"), eco).unwrap();
    std::fs::write(out.join("economy-residents.tsv"), res).unwrap();
    flows_match_ledger(&h.world);
}
