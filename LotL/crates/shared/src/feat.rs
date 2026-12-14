//! Feats: challenges, achievements and collection milestones of the account, and the titles
//! some of them give (Austin's integration review 2: mastery is more than stat bonuses).
//!
//! A feat is a row of world.json "feats": something counted on the account's permanent record
//! (`legacy.rs`) and a number to reach. Nothing is stored for one: whether it is done is read
//! off the record every time, so a feat added later counts what was already done. A feat with
//! a `title` lets the account wear that title once it is done; a title is a name and nothing
//! else. No feat gives a stat.
//!
//! Rows are only ever appended: the title an account wears is saved as its row.

use crate::legacy::{mastery_rank, Legacy};

/// What a feat counts.
pub const BOSS: u8 = 0; // kills of enemy `of`
pub const DUNGEON: u8 = 1; // clears of dungeon `of`
pub const BOSSES: u8 = 2; // bosses slain, all told
pub const DUNGEONS: u8 = 3; // dungeons cleared, all told
pub const DIFFERENT_DUNGEONS: u8 = 4; // different dungeons cleared at least once
pub const COLLECT: u8 = 5; // item designs found
pub const MADE: u8 = 6; // things made at the stations
pub const PLANS: u8 = 7; // forge plans read
pub const CLASS_RANK: u8 = 8; // mastery rank with class `of`
pub const CLASSES_AT_RANK: u8 = 9; // classes at mastery rank `of` or better
pub const KINDS: [&str; 10] = ["boss", "dungeon", "bosses", "dungeons", "different_dungeons", "collect", "made", "plans", "class_rank", "classes_at_rank"];

/// The most rows a pack may hold (a worn title is sent as one byte, row + 1).
pub const MAX_FEATS: usize = 250;

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Feat {
    pub id: String,
    pub name: String,
    pub kind: u8,
    /// The enemy kind, dungeon index, class or rank the kind speaks of; 0 where it needs none.
    pub of: u16,
    pub count: u32,
    /// The title it gives, or empty.
    pub title: String,
    /// The row as written.
    pub src: String,
}

impl Feat {
    /// How far the record is, never past `count`.
    pub fn progress(&self, l: &Legacy) -> u32 {
        let sum = |m: &std::collections::BTreeMap<u16, u32>| m.values().fold(0u32, |a, &n| a.saturating_add(n));
        let n = match self.kind {
            BOSS => l.bosses.get(&self.of).copied().unwrap_or(0),
            DUNGEON => l.dungeons.get(&self.of).copied().unwrap_or(0),
            BOSSES => sum(&l.bosses),
            DUNGEONS => sum(&l.dungeons),
            DIFFERENT_DUNGEONS => l.dungeons.values().filter(|&&n| n > 0).count() as u32,
            COLLECT => l.items.len() as u32,
            MADE => l.made.values().fold(0u32, |a, &n| a.saturating_add(n)),
            PLANS => l.plans.len() as u32,
            CLASS_RANK => l.mastery.get(self.of as usize).map_or(0, |&p| mastery_rank(p) as u32),
            CLASSES_AT_RANK => l.mastery.iter().filter(|&&p| mastery_rank(p) as u16 >= self.of).count() as u32,
            _ => 0,
        };
        n.min(self.count)
    }

    pub fn done(&self, l: &Legacy) -> bool {
        self.progress(l) >= self.count
    }
}

/// The title of row `worn - 1`, if that row has one (what `Legacy.title` and the wire carry).
pub fn title(feats: &[Feat], worn: u8) -> Option<&str> {
    feats.get((worn as usize).wrapping_sub(1)).map(|f| f.title.as_str()).filter(|t| !t.is_empty())
}
