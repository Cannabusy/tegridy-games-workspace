//! Who owns which character on this world, and the roster a signed-in player is shown.
//!
//! A character is a name and a class (`name#class`, as before accounts). A name belongs to one
//! account: nobody else may take it in any class, while its owner may use it for each class.
//! Each account has `SLOTS` characters, the same on every world (`store.rs` moves them to
//! whichever world the player plays on).

use lw_kernel::harness::Harness;
use lw_protocol::auth::*;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

#[derive(Default)]
pub struct Owners {
    /// Character id to its account (lowercase).
    pub of: HashMap<u32, String>,
    /// Account (lowercase) to its name as typed, for the roster's greeting.
    pub display: HashMap<String, String>,
    pub worlds: Vec<WorldEntry>,
    pub here: u8,
    /// Where deleted characters are written, one save line each, in case one must come back.
    pub graveyard: PathBuf,
    /// Account (lowercase) to the last day number (days since 1970, UTC) its login gold was paid.
    pub daily: HashMap<String, u64>,
    /// Accounts (lowercase) that have had their starter kit, the key and start gold (SEC-01,
    /// D-PRR-08): kept in the account file's header as `kit=1`.
    pub kit: HashSet<String>,
    /// Where `daily` is kept: one `account<TAB>day` line each.
    pub daily_file: PathBuf,
    /// `daily` changed since `daily.tsv` was last handed to the disk thread.
    pub daily_dirty: bool,
    /// Writes for the disk thread (SEC-08: the tick never writes these files itself).
    pub writes: Vec<crate::sidedisk::Job>,
    /// Each account's newest fallen as the claims thread last read them (`claims::Job::Roster`),
    /// kept up to date as characters fall here: the roster never reads the Graveyard on the
    /// tick (wave 2 finding). At most `FALLEN_CACHED` accounts; past that it starts over.
    pub fallen: HashMap<String, Vec<FallenEntry>>,
}

/// Accounts whose Graveyard the roster cache keeps at most.
pub const FALLEN_CACHED: usize = 4096;

impl Owners {
    /// Reads who has had today's login gold.
    pub fn load_daily(&mut self, file: PathBuf) {
        if let Ok(text) = std::fs::read_to_string(&file) {
            for line in text.lines() {
                if let Some((a, d)) = line.split_once('\t') {
                    if let Ok(d) = d.trim().parse() {
                        self.daily.insert(a.to_string(), d);
                    }
                }
            }
        }
        self.daily_file = file;
    }

    /// True once a day per account: the account has not been paid its login gold today.
    /// The record is written by the disk thread (`daily_write`, once a second at most; SEC-08:
    /// it was a whole-file rewrite on the tick at every account's first login of the day).
    /// The account file's header carries the day too (`daily=`), saved with the account, so a
    /// lagging `daily.tsv` never pays twice.
    pub fn claim_daily(&mut self, account: &str, today: u64) -> bool {
        let key = account.to_lowercase();
        if self.daily.get(&key).is_some_and(|&d| d >= today) {
            return false;
        }
        self.daily.insert(key, today);
        self.daily_dirty = true;
        true
    }

    /// If `daily` changed: queue the whole of `daily.tsv` (sorted) for the disk thread.
    pub fn daily_write(&mut self) {
        if !std::mem::take(&mut self.daily_dirty) || self.daily_file.as_os_str().is_empty() {
            return;
        }
        let mut lines: Vec<(&String, &u64)> = self.daily.iter().collect();
        lines.sort_unstable();
        let body: String = lines.into_iter().map(|(a, d)| format!("{a}\t{d}\n")).collect();
        self.writes.push(crate::sidedisk::Job::Write { path: self.daily_file.clone(), body });
    }
}

pub fn name_of(key: &str) -> &str {
    key.rsplit_once('#').map_or(key, |(n, _)| n)
}

impl Owners {
    /// The Graveyard as the claims thread read it, for an account's roster.
    pub fn set_fallen(&mut self, account: &str, fallen: Vec<FallenEntry>) {
        if self.fallen.len() >= FALLEN_CACHED && !self.fallen.contains_key(account) {
            self.fallen.clear();
        }
        self.fallen.insert(account.to_string(), fallen);
    }

    /// A character fell here: newest first in the cached Graveyard, as the file will have it.
    pub fn fell(&mut self, account: &str, entry: FallenEntry) {
        if let Some(v) = self.fallen.get_mut(account) {
            v.insert(0, entry);
            v.truncate(crate::graveyard::SHOWN);
        }
    }

    fn fallen_of(&self, account: &str) -> Vec<FallenEntry> {
        self.fallen.get(account).cloned().unwrap_or_default()
    }

    /// The account's characters here, oldest first.
    pub fn mine(&self, accounts: &HashMap<String, u32>, account: &str) -> Vec<(u32, String)> {
        let mut v: Vec<(u32, String)> = accounts.iter().filter(|(_, ch)| self.of.get(ch).is_some_and(|a| a == account)).map(|(k, &ch)| (ch, name_of(k).to_string())).collect();
        v.sort_unstable();
        v
    }

    /// Someone other than `account` already has a character by this name (any class, any case).
    pub fn name_taken(&self, accounts: &HashMap<String, u32>, account: &str, name: &str) -> bool {
        accounts.iter().any(|(k, ch)| name_of(k).eq_ignore_ascii_case(name) && self.of.get(ch).is_some_and(|a| a != account))
    }

    /// `S_ACCOUNT, code, roster`.
    pub fn roster(&self, h: &Harness, accounts: &HashMap<String, u32>, account: &str, code: u8) -> Vec<u8> {
        let mine = self.mine(accounts, account);
        // Gold is the account's, so every character shows the whole purse.
        let purse: i64 = mine.iter().map(|&(ch, _)| {
            let c = &h.world.chars[ch as usize];
            c.purse() + h.world.exchange.offers[ch as usize].iter().map(|o| o.gold).sum::<i64>()
        }).sum();
        let chars = mine
            .into_iter()
            .map(|(ch, name)| {
                let c = &h.world.chars[ch as usize];
                CharEntry { name, class: c.class, level: c.level.min(255) as u8, weapon: lw_kernel::item::plain_gear(c.equip[0]), gold: purse.clamp(0, u32::MAX as i64) as u32, mode: c.soft as u8 | (c.converted as u8) << 1, gear: c.equip }
            })
            .collect();
        let r = Roster { account: self.display.get(account).cloned().unwrap_or_else(|| account.to_string()), here: self.here, worlds: self.worlds.clone(), chars, slots: SLOTS as u8, fallen: self.fallen_of(account) };
        let mut out = vec![S_ACCOUNT, code];
        r.encode(&mut out);
        out
    }

    /// The roster of an account another world holds, from its save.
    pub fn roster_saved(&self, account: &str, saved: &[crate::persist::Saved], code: u8) -> Vec<u8> {
        let purse: i64 = saved.iter().map(|s| s.gold + s.bank + s.pack.iter().filter_map(|&g| lw_kernel::item::coins_of(g)).sum::<i64>() + s.offers.iter().map(|(_, o)| o.gold).sum::<i64>()).sum();
        let chars = saved
            .iter()
            .map(|s| CharEntry { name: s.name.clone(), class: s.class, level: s.level.min(255) as u8, weapon: lw_kernel::item::plain_gear(s.equip[0]), gold: purse.clamp(0, u32::MAX as i64) as u32, mode: if s.extra.contains("soft=2") { 3 } else if s.extra.contains("soft=1") { 1 } else { 0 }, gear: s.equip })
            .collect();
        let r = Roster { account: self.display.get(account).cloned().unwrap_or_else(|| account.to_string()), here: self.here, worlds: self.worlds.clone(), chars, slots: SLOTS as u8, fallen: self.fallen_of(account) };
        let mut out = vec![S_ACCOUNT, code];
        r.encode(&mut out);
        out
    }

    /// A deleted character's last line, for `deleted.tsv` (appended by the disk thread).
    pub fn bury(&mut self, line: &str) {
        self.writes.push(crate::sidedisk::Job::Append { path: self.graveyard.clone(), body: line.to_string() });
    }
}
