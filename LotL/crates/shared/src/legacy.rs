//! The account's permanent record: what outlives every character.
//!
//! Three layers of progression (Austin's directive): a character's own (levels, gear,
//! prestige: lost with it), a class's mastery, and the account's. This is the last two:
//! the collection log (every item design found, and how often), bosses slain and dungeons
//! cleared by kind, and mastery points per class. It is a record only: what mastery gives
//! waits for its own balancing pass, so nothing here changes a number in a fight.
//!
//! Like the purse, it is held by whichever of the account's characters plays, and goes to
//! the next when one dies (`World::move_purse`).

use crate::class::CLASS_COUNT;
use crate::item::DefId;
use std::collections::BTreeMap;

/// Mastery points a rank needs: rank n at `MASTERY_RANKS[n - 1]`. Claude's first picks.
pub const MASTERY_RANKS: [u32; 5] = [100, 400, 1_200, 3_000, 7_500];
/// Mastery for a boss: its dungeon's danger (the realm's ring out in the realm), doubled for
/// the last boss of a dungeon that was cleared.
pub const MASTERY_PER_DANGER: u32 = 1;
pub const MASTERY_CLEAR_BONUS: u32 = 2;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Legacy {
    /// Goes up on every change.
    pub rev: u32,
    /// Item designs found (dropped for this account), and how many times.
    pub items: BTreeMap<DefId, u32>,
    /// Bosses slain, by enemy kind; dungeons cleared, by dungeon index.
    pub bosses: BTreeMap<u8, u32>,
    pub dungeons: BTreeMap<u8, u32>,
    /// Mastery points, by class.
    pub mastery: [u32; CLASS_COUNT],
}

/// The rank `points` have reached (0 to `MASTERY_RANKS.len()`).
pub fn mastery_rank(points: u32) -> u8 {
    MASTERY_RANKS.iter().filter(|&&n| points >= n).count() as u8
}

fn map_text<K: std::fmt::LowerHex>(m: &BTreeMap<K, u32>) -> String {
    m.iter().map(|(k, n)| format!("{k:x}:{n}")).collect::<Vec<_>>().join(",")
}

impl Legacy {
    pub fn is_plain(&self) -> bool {
        self.items.is_empty() && self.bosses.is_empty() && self.dungeons.is_empty() && self.mastery.iter().all(|&m| m == 0)
    }

    /// Returns whether it is the first of its design.
    pub fn found(&mut self, d: DefId) -> bool {
        let n = self.items.entry(d).or_insert(0);
        *n = n.saturating_add(1);
        self.rev += 1;
        *n == 1
    }

    pub fn slew(&mut self, kind: u8, class: u8, points: u32) {
        let n = self.bosses.entry(kind).or_insert(0);
        *n = n.saturating_add(1);
        let m = &mut self.mastery[class as usize % CLASS_COUNT];
        *m = m.saturating_add(points);
        self.rev += 1;
    }

    pub fn cleared(&mut self, dungeon: u8, class: u8, points: u32) {
        let n = self.dungeons.entry(dungeon).or_insert(0);
        *n = n.saturating_add(1);
        let m = &mut self.mastery[class as usize % CLASS_COUNT];
        *m = m.saturating_add(points);
        self.rev += 1;
    }

    /// Take another record of the same account in: counts add, nothing is lost.
    pub fn merge(&mut self, other: &Legacy) {
        for (k, n) in &other.items {
            let e = self.items.entry(*k).or_insert(0);
            *e = e.saturating_add(*n);
        }
        for (k, n) in &other.bosses {
            let e = self.bosses.entry(*k).or_insert(0);
            *e = e.saturating_add(*n);
        }
        for (k, n) in &other.dungeons {
            let e = self.dungeons.entry(*k).or_insert(0);
            *e = e.saturating_add(*n);
        }
        for (m, o) in self.mastery.iter_mut().zip(other.mastery) {
            *m = m.saturating_add(o);
        }
        self.rev += 1;
    }

    /// The `legacy=` save field (without the name): hex keys, decimal counts.
    pub fn save(&self) -> String {
        let mastery: Vec<String> = self.mastery.iter().map(|m| m.to_string()).collect();
        format!("{};{};{};{}", map_text(&self.items), map_text(&self.bosses), map_text(&self.dungeons), mastery.join(","))
    }

    /// Reads `save`'s text leniently: anything unreadable is skipped.
    pub fn load(s: &str) -> Legacy {
        let mut l = Legacy::default();
        let parts: Vec<&str> = s.split(';').collect();
        let pairs = |i: usize| -> Vec<(u32, u32)> {
            parts.get(i).map(|p| p.split(',').filter_map(|e| e.split_once(':')).filter_map(|(k, n)| Some((u32::from_str_radix(k.trim(), 16).ok()?, n.trim().parse().ok()?))).collect()).unwrap_or_default()
        };
        l.items = pairs(0).into_iter().collect();
        l.bosses = pairs(1).into_iter().filter(|e| e.0 < 256).map(|(k, n)| (k as u8, n)).collect();
        l.dungeons = pairs(2).into_iter().filter(|e| e.0 < 256).map(|(k, n)| (k as u8, n)).collect();
        for (m, v) in l.mastery.iter_mut().zip(parts.get(3).map(|p| p.split(',').collect::<Vec<_>>()).unwrap_or_default()) {
            *m = v.trim().parse().unwrap_or(0);
        }
        l
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_saves_loads_and_merges() {
        let mut a = Legacy::default();
        assert!(a.is_plain() && a.found(0x1A3) && !a.found(0x1A3) && a.found(7));
        a.slew(94, 14, 4);
        a.cleared(10, 14, 8);
        assert_eq!((a.items[&0x1A3], a.bosses[&94], a.dungeons[&10], a.mastery[14]), (2, 1, 1, 12));
        let back = Legacy::load(&a.save());
        assert_eq!((&back.items, &back.bosses, &back.dungeons, back.mastery), (&a.items, &a.bosses, &a.dungeons, a.mastery));
        let mut b = Legacy::default();
        b.found(7);
        b.slew(94, 2, 90);
        b.merge(&a);
        assert_eq!((b.items[&7], b.items[&0x1A3], b.bosses[&94], b.mastery[14], b.mastery[2]), (2, 2, 2, 12, 90));
        assert_eq!((mastery_rank(99), mastery_rank(100), mastery_rank(7_500)), (0, 1, 5));
        // Junk is skipped, not fatal.
        assert!(Legacy::load("zz:1,:;;x").is_plain());
    }
}
