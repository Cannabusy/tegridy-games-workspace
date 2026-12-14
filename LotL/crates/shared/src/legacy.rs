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

/// What each mastery rank gives every character of that class, for good: (stat, amount).
/// Modest on purpose (Austin: no permanent advantage that leaves new players behind): all
/// five ranks together are worth less than two prestige picks and a tier of armour.
/// Claude's first picks, awaiting the balancing pass.
pub const MASTERY_REWARDS: [(usize, i32); 5] = [(crate::class::HP, 10), (crate::class::MP, 10), (crate::class::ATT, 1), (crate::class::DEF, 1), (crate::class::SPD, 1)];

/// Everything ranks 1 to `rank` give, by stat.
pub fn mastery_bonus(rank: u8) -> [i32; crate::class::STAT_COUNT] {
    let mut s = [0; crate::class::STAT_COUNT];
    for &(stat, n) in MASTERY_REWARDS.iter().take(rank as usize) {
        s[stat] += n;
    }
    s
}

/// A rank's reward as the Record window writes it: "+10 HP".
pub fn mastery_reward_text(rank: usize) -> String {
    MASTERY_REWARDS.get(rank.wrapping_sub(1)).map_or(String::new(), |&(stat, n)| format!("+{n} {}", crate::class::STAT_NAMES[stat]))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Legacy {
    /// Goes up on every change.
    pub rev: u32,
    /// Item designs found (dropped for this account), and how many times.
    pub items: BTreeMap<DefId, u32>,
    /// Bosses slain, by enemy kind; dungeons cleared, by dungeon index.
    pub bosses: BTreeMap<u16, u32>,
    pub dungeons: BTreeMap<u16, u32>,
    /// Mastery points, by class.
    pub mastery: [u32; CLASS_COUNT],
    /// Production: what this account forged from blueprints, by design, and how often.
    pub made: BTreeMap<DefId, u32>,
    /// Blueprints learned from a plan (`item::PLAN`), by the design each makes.
    pub plans: std::collections::BTreeSet<DefId>,
    /// The title worn: a feat's row plus one (`feat::title`), 0 for none.
    pub title: u8,
    /// The account has used its one switch between permadeath and softcore.
    pub mode_swapped: bool,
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
        self.items.is_empty() && self.bosses.is_empty() && self.dungeons.is_empty() && self.made.is_empty() && self.plans.is_empty() && self.title == 0 && !self.mode_swapped && self.mastery.iter().all(|&m| m == 0)
    }

    /// Returns whether it is the first of its design.
    pub fn found(&mut self, d: DefId) -> bool {
        let n = self.items.entry(d).or_insert(0);
        *n = n.saturating_add(1);
        self.rev += 1;
        *n == 1
    }

    /// Made at a station (forged from a blueprint, crafted, smelted, brewed, cooked): the
    /// account's production count of that design.
    pub fn made(&mut self, d: DefId) {
        self.made_n(d, 1);
    }

    pub fn made_n(&mut self, d: DefId, count: u32) {
        let n = self.made.entry(d).or_insert(0);
        *n = n.saturating_add(count);
        self.rev += 1;
    }

    /// Read a plan: the blueprint that makes `d` is known from now on. False if it already was.
    pub fn learn(&mut self, d: DefId) -> bool {
        let new = self.plans.insert(d);
        self.rev += new as u32;
        new
    }

    pub fn slew(&mut self, kind: u16, class: u8, points: u32) {
        let n = self.bosses.entry(kind).or_insert(0);
        *n = n.saturating_add(1);
        let m = &mut self.mastery[class as usize % CLASS_COUNT];
        *m = m.saturating_add(points);
        self.rev += 1;
    }

    pub fn cleared(&mut self, dungeon: u16, class: u8, points: u32) {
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
        for (k, n) in &other.made {
            let e = self.made.entry(*k).or_insert(0);
            *e = e.saturating_add(*n);
        }
        self.plans.extend(other.plans.iter().copied());
        if self.title == 0 {
            self.title = other.title;
        }
        self.mode_swapped |= other.mode_swapped;
        self.rev += 1;
    }

    /// The wire form (`S_LEGACY`): `op, items (u16) x (design u32, count u16), bosses (u16) x
    /// (kind u16, count u32), dungeons (u16) x (index u16, count u32), mastery (u32 per class)`.
    pub fn encode(&self, op: u8, out: &mut Vec<u8>) {
        out.push(op);
        let n = self.items.len().min(u16::MAX as usize);
        out.extend((n as u16).to_le_bytes());
        for (d, c) in self.items.iter().take(n) {
            out.extend(d.to_le_bytes());
            out.extend(((*c).min(u16::MAX as u32) as u16).to_le_bytes());
        }
        for m in [&self.bosses, &self.dungeons] {
            out.extend((m.len() as u16).to_le_bytes());
            for (k, c) in m {
                out.extend(k.to_le_bytes());
                out.extend(c.to_le_bytes());
            }
        }
        for m in self.mastery {
            out.extend(m.to_le_bytes());
        }
        // Protocol 79: what was forged from blueprints, as the items are written.
        let n = self.made.len().min(u16::MAX as usize);
        out.extend((n as u16).to_le_bytes());
        for (d, c) in self.made.iter().take(n) {
            out.extend(d.to_le_bytes());
            out.extend(((*c).min(u16::MAX as u32) as u16).to_le_bytes());
        }
        // Protocol 91: blueprints learned from plans.
        out.extend((self.plans.len().min(u16::MAX as usize) as u16).to_le_bytes());
        for d in self.plans.iter().take(u16::MAX as usize) {
            out.extend(d.to_le_bytes());
        }
        // Protocol 92: the title worn.
        out.push(self.title);
    }

    /// Reads `encode`'s bytes (with the op); `None` if they are cut short.
    pub fn decode(b: &[u8]) -> Option<Legacy> {
        let mut at = 1;
        let mut take = |n: usize| -> Option<&[u8]> {
            let s = b.get(at..at + n)?;
            at += n;
            Some(s)
        };
        let mut l = Legacy::default();
        let n = u16::from_le_bytes(take(2)?.try_into().ok()?);
        for _ in 0..n {
            let e = take(6)?;
            l.items.insert(u32::from_le_bytes(e[..4].try_into().ok()?), u16::from_le_bytes([e[4], e[5]]) as u32);
        }
        for which in 0..2 {
            let n = u16::from_le_bytes(take(2)?.try_into().ok()?);
            for _ in 0..n {
                let e = take(6)?;
                let (k, c) = (u16::from_le_bytes([e[0], e[1]]), u32::from_le_bytes(e[2..].try_into().ok()?));
                if which == 0 { l.bosses.insert(k, c) } else { l.dungeons.insert(k, c) };
            }
        }
        for m in l.mastery.iter_mut() {
            *m = u32::from_le_bytes(take(4)?.try_into().ok()?);
        }
        let n = u16::from_le_bytes(take(2)?.try_into().ok()?);
        for _ in 0..n {
            let e = take(6)?;
            l.made.insert(u32::from_le_bytes(e[..4].try_into().ok()?), u16::from_le_bytes([e[4], e[5]]) as u32);
        }
        let n = u16::from_le_bytes(take(2)?.try_into().ok()?);
        for _ in 0..n {
            l.plans.insert(u32::from_le_bytes(take(4)?.try_into().ok()?));
        }
        l.title = take(1)?[0];
        Some(l)
    }

    /// The `legacy=` save field (without the name): hex keys, decimal counts.
    pub fn save(&self) -> String {
        let mastery: Vec<String> = self.mastery.iter().map(|m| m.to_string()).collect();
        let plans: Vec<String> = self.plans.iter().map(|d| format!("{d:x}")).collect();
        format!("{};{};{};{};{};{};{};{}", map_text(&self.items), map_text(&self.bosses), map_text(&self.dungeons), mastery.join(","), map_text(&self.made), plans.join(","), self.title, self.mode_swapped as u8)
    }

    /// Reads `save`'s text leniently: anything unreadable is skipped.
    pub fn load(s: &str) -> Legacy {
        let mut l = Legacy::default();
        let parts: Vec<&str> = s.split(';').collect();
        let pairs = |i: usize| -> Vec<(u32, u32)> {
            parts.get(i).map(|p| p.split(',').filter_map(|e| e.split_once(':')).filter_map(|(k, n)| Some((u32::from_str_radix(k.trim(), 16).ok()?, n.trim().parse().ok()?))).collect()).unwrap_or_default()
        };
        l.items = pairs(0).into_iter().collect();
        l.bosses = pairs(1).into_iter().filter(|e| e.0 < 65536).map(|(k, n)| (k as u16, n)).collect();
        l.dungeons = pairs(2).into_iter().filter(|e| e.0 < 65536).map(|(k, n)| (k as u16, n)).collect();
        for (m, v) in l.mastery.iter_mut().zip(parts.get(3).map(|p| p.split(',').collect::<Vec<_>>()).unwrap_or_default()) {
            *m = v.trim().parse().unwrap_or(0);
        }
        // A save from before protocol 79 has no fifth part: nothing made.
        l.made = pairs(4).into_iter().collect();
        // And one from before protocol 91 no sixth: no plans read.
        l.plans = parts.get(5).map(|p| p.split(',').filter_map(|k| u32::from_str_radix(k.trim(), 16).ok()).collect()).unwrap_or_default();
        l.title = parts.get(6).and_then(|t| t.trim().parse().ok()).unwrap_or(0);
        l.mode_swapped = parts.get(7).is_some_and(|t| t.trim() == "1");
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
        let mut wire = Vec::new();
        b.encode(0x27, &mut wire);
        let got = Legacy::decode(&wire).unwrap();
        assert_eq!((&got.items, &got.bosses, &got.dungeons, got.mastery), (&b.items, &b.bosses, &b.dungeons, b.mastery));
        assert!(Legacy::decode(&wire[..wire.len() - 1]).is_none());
        // Junk is skipped, not fatal.
        assert!(Legacy::load("zz:1,:;;x").is_plain());
    }
}
