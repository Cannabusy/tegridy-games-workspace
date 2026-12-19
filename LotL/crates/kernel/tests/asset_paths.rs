//! Asset paths under abuse (stability pass, phase 2, 2026-12-14): players in town and in the
//! realm send every command that moves gold or items, with ordinary, repeated, stale,
//! malformed and extreme arguments, in random order, many to a tick, while others disconnect,
//! die, come back and move their purse to another character. After every step the books must
//! balance (`World::audit`: gold and materials minted minus burned equal what is held, Market
//! escrow included) and no piece of gear may exist twice (`World::check_instances`).
//!
//! The generator is a small xorshift, seeded, so a failure replays exactly.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::item;
use lw_kernel::market::Side;
use lw_kernel::world::{Command, Kind, World};
use std::sync::Arc;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    /// A byte: mostly small and real, sometimes past every slot.
    fn byte(&mut self) -> u8 {
        match self.below(10) {
            0 => 255,
            1 => self.next() as u8,
            _ => self.below(28) as u8,
        }
    }
    /// A bank slot: mostly a byte, sometimes high in a 420-slot bank or past it.
    fn bank(&mut self) -> u16 {
        match self.below(8) {
            0 => 400 + self.below(40) as u16,
            1 => u16::MAX,
            _ => self.byte() as u16,
        }
    }
    /// An amount: ordinary, zero, negative or past every limit.
    fn amount(&mut self) -> i64 {
        match self.below(12) {
            0 => 0,
            1 => -1 - self.below(1000) as i64,
            2 => i64::MAX,
            3 => i64::MIN,
            4 => town_max() + 1,
            _ => 1 + self.below(50_000) as i64,
        }
    }
    fn count(&mut self) -> u32 {
        match self.below(10) {
            0 => 0,
            1 => u32::MAX,
            2 => 10_001,
            _ => 1 + self.below(20) as u32,
        }
    }
}

fn town_max() -> i64 {
    lw_kernel::town::MAX_PRICE
}

/// A thing to trade: real gear, a stackable, coins, a key, nonsense, or something held.
fn code(r: &mut Rng, w: &World, id: u32) -> u64 {
    let c = &w.chars[id as usize];
    match r.below(8) {
        0 => item::weapon(KNIGHT, r.below(11) as u8),
        1 => item::armor(KNIGHT, r.below(8) as u8),
        2 => lw_kernel::town::stackable(r.below(6) as usize),
        3 => item::coins(1 + r.below(100) as i64),
        4 => r.next(),
        5 => item::key(r.below(20) as u8),
        _ => c.pack[r.below(c.pack.len() as u64) as usize],
    }
}

fn command(r: &mut Rng, w: &World, id: u32, others: &[u32]) -> Command {
    let other = others[r.below(others.len() as u64) as usize];
    match r.below(33) {
        0 => Command::Offer {
            slot: r.byte() % 14,
            code: code(r, w, id),
            buy: r.below(2) == 0,
            qty: r.count(),
            price: r.amount(),
        },
        // Offers that meet: a few things at a few prices, so trades really happen.
        29 | 30 | 31 => {
            let things = [
                item::weapon(KNIGHT, 2),
                lw_kernel::town::stackable(0),
                lw_kernel::town::stackable(1),
            ];
            Command::Offer {
                slot: r.below(12) as u8,
                code: things[r.below(3) as usize],
                buy: r.below(2) == 0,
                qty: 1 + r.below(3) as u32,
                price: [900, 1_000, 1_100][r.below(3) as usize],
            }
        }
        1 => Command::AbortOffer {
            slot: r.byte() % 14,
        },
        2 => Command::Collect {
            slot: if r.below(4) == 0 { 255 } else { r.byte() % 14 },
        },
        3 => Command::ShopBuy {
            code: code(r, w, id),
            qty: r.count(),
        },
        4 => Command::Vault {
            slot: r.bank(),
            pack: r.byte(),
            into_bank: r.below(2) == 0,
        },
        5 => Command::BankCoins { amount: r.amount() },
        6 => Command::SplitCoins {
            slot: r.byte(),
            amount: r.amount(),
        },
        7 => Command::VaultSwap {
            a: r.bank(),
            b: r.bank(),
        },
        8 => Command::VaultWear {
            slot: r.bank(),
            worn: r.byte(),
        },
        9 => Command::VaultUpgrade,
        10 => Command::VaultSort,
        11 => Command::MoveItem {
            from: r.byte(),
            to: r.byte(),
        },
        12 => Command::UseItem { slot: r.byte() },
        13 => Command::BarterAsk { target: other },
        14 => Command::BarterOffer { pack: r.byte() },
        15 => Command::BarterAccept {
            rev: if r.below(3) == 0 {
                r.next() as u32
            } else {
                w.barter_rev_of(id)
            },
        },
        16 => Command::BarterCancel,
        17 => Command::Workshop {
            op: r.byte() % 12,
            a: r.byte(),
            b: r.byte(),
        },
        18 => Command::Craft { potions: r.count() },
        19 => Command::Upgrade,
        20 => Command::Place {
            item: r.below(40) as usize,
            side: if r.below(2) == 0 {
                Side::Buy
            } else {
                Side::Sell
            },
            qty: r.count(),
            price: r.amount(),
        },
        21 => Command::CancelOrders,
        22 => Command::Deposit,
        23 => Command::Pet {
            op: r.byte() % 10,
            arg: r.byte(),
        },
        24 => Command::Journey {
            op: r.byte() % 8,
            a: r.byte(),
            b: r.byte(),
        },
        25 => Command::Insure { at: r.byte() },
        26 => Command::UseQuick(r.byte()),
        27 => Command::Prestige { stat: r.byte() % 9 },
        28 => Command::BuyGold { pack: r.byte() },
        _ => Command::Quote {
            code: code(r, w, id),
        },
    }
}

fn run(seed: u64, steps: u32, players: usize) {
    let mut r = Rng(seed | 1);
    let mut w = World::new(WorldConfig::for_seats(5, 16), Arc::new(Content::shipped()));
    let mut ids: Vec<u32> = (0..players)
        .map(|i| w.add_character(Kind::Visitor, 900 + i as u64, PLAYABLE[i % PLAYABLE.len()]))
        .collect();
    for &id in &ids {
        w.set_online(id, true);
        let c = &mut w.chars[id as usize];
        c.pos = V2 {
            x: w.town.x,
            y: w.town.y,
        };
        c.soft = id % 2 == 0;
        c.level = 20;
        c.bank += 5_000_000;
        w.ledger.gold_minted += 5_000_000;
        // Counted as admin gold, so the currency flows (ECON-011) sum to the ledger.
        w.econ.flow[lw_kernel::world::econ::F_ADMIN] += 5_000_000;
        for k in 0..6 {
            let _ = w.admin_give(
                id,
                item::def_id(item::weapon(PLAYABLE[k % PLAYABLE.len()], (k % 7) as u8)),
                1,
            );
        }
        for _ in 0..4 {
            let _ = w.admin_give(id, item::def_id(item::weapon(KNIGHT, 2)), 1);
        }
        for k in 0..2 {
            let n = w.chars[id as usize].give_stock(k, 500);
            w.ledger.minted[k] += n as u64;
        }
    }
    w.audit().expect("start");
    for step in 0..steps {
        for k in 0..ids.len() {
            let id = ids[k];
            if !w.chars[id as usize].online {
                continue;
            }
            for _ in 0..r.below(4) {
                let cmd = command(&mut r, &w, id, &ids);
                w.command(id, cmd);
            }
        }
        // Now and then: someone drops the line, comes back, dies, walks out to the realm, or
        // the account starts playing another character (its purse and offers move).
        match r.below(40) {
            0 => {
                let id = ids[r.below(ids.len() as u64) as usize];
                let on = !w.chars[id as usize].online;
                w.set_online(id, on);
            }
            1 => {
                let id = ids[r.below(ids.len() as u64) as usize];
                if w.chars[id as usize].alive() {
                    w.chars[id as usize].status = [0; lw_kernel::status::COUNT];
                    w.wound(id, 1_000_000);
                }
            }
            2 => {
                let id = ids[r.below(ids.len() as u64) as usize];
                w.chars[id as usize].pos = w.terrain.realm();
            }
            3 => {
                let k = r.below(ids.len() as u64) as usize;
                let from = ids[k];
                let to = w.add_character(
                    Kind::Visitor,
                    2_000 + step as u64,
                    PLAYABLE[r.below(PLAYABLE.len() as u64) as usize],
                );
                w.set_online(from, false);
                w.set_online(to, true);
                w.chars[to as usize].pos = V2 {
                    x: w.town.x,
                    y: w.town.y,
                };
                w.move_purse(from, to);
                ids[k] = to;
            }
            _ => {}
        }
        w.step();
        if let Err(e) = w.audit() {
            panic!("seed {seed}, step {step}: books do not balance: {e}");
        }
        // ECON-011: every mint and burn went through a named currency flow.
        let (mints, burns) = w.econ.flow.split_at(lw_kernel::world::econ::MINTS);
        assert_eq!(mints.iter().sum::<i64>(), w.ledger.gold_minted, "seed {seed}, step {step}: a mint outside the flows {:?}", w.econ.flow);
        assert_eq!(burns.iter().sum::<i64>(), w.ledger.gold_burned, "seed {seed}, step {step}: a burn outside the flows {:?}", w.econ.flow);
        if let Err(e) = w.check_instances() {
            panic!("seed {seed}, step {step}: a duplicated item: {e}");
        }
    }
    w.exchange.check().unwrap();
    // The run did reach the paths: trades happened, gold left the game, some died.
    let deaths = w.econ.by.iter().map(|c| c.deaths).sum::<u64>();
    eprintln!(
        "seed {seed}: traded {:?}, burned {}, deaths {deaths}, market trades kept {}",
        w.exchange.traded,
        w.ledger.gold_burned,
        w.exchange.trades.len()
    );
    assert!(
        w.exchange.traded.0 > 0 && w.ledger.gold_burned > 0,
        "the abuse never reached the Market or a sink"
    );
}

#[test]
fn every_asset_path_balances_under_random_abuse() {
    for seed in [1, 2, 3] {
        run(seed * 0x9E37_79B9_7F4A_7C15, 3_000, 8);
    }
}
