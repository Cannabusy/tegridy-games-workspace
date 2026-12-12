//! The Graveyard: each account's characters that died for good (Austin, 2026-12-12: a death
//! at the highest level is permanent, anywhere). One file per account in the accounts folder
//! every world on this machine shares, `graveyard/<account>.tsv`, a line per fallen character:
//!
//! `when<TAB>class<TAB>level<TAB>prestige<TAB>elixirs<TAB>kills<TAB>place`
//!
//! The roster (character select) shows the newest `SHOWN`.

use lw_protocol::auth::FallenEntry;
use std::path::{Path, PathBuf};

/// How many of an account's fallen the roster carries.
pub const SHOWN: usize = 30;

fn file(dir: &Path, account: &str) -> Option<PathBuf> {
    crate::store::file_safe(account).then(|| dir.join("graveyard").join(format!("{}.tsv", account.to_lowercase())))
}

/// Add a fallen character to the account's Graveyard.
pub fn bury(dir: &Path, account: &str, f: &FallenEntry) {
    use std::io::Write;
    let Some(path) = file(dir, account) else { return };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let place: String = f.place.chars().filter(|&c| c != '\t' && c != '\n').collect();
    let line = format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\n", f.when, f.class, f.level, f.prestige, f.elixirs, f.kills, place);
    let _ = std::fs::OpenOptions::new().create(true).append(true).open(&path).and_then(|mut out| out.write_all(line.as_bytes()));
}

/// The account's newest fallen, newest first. Lines it cannot read are skipped.
pub fn read(dir: &Path, account: &str) -> Vec<FallenEntry> {
    let Some(text) = file(dir, account).and_then(|p| std::fs::read_to_string(p).ok()) else { return Vec::new() };
    text.lines().rev().filter_map(parse).take(SHOWN).collect()
}

fn parse(line: &str) -> Option<FallenEntry> {
    let mut f = line.split('\t');
    Some(FallenEntry {
        when: f.next()?.parse().ok()?,
        class: f.next()?.parse().ok()?,
        level: f.next()?.parse().ok()?,
        prestige: f.next()?.parse().ok()?,
        elixirs: f.next()?.parse().ok()?,
        kills: f.next()?.parse().ok()?,
        place: f.next().unwrap_or("").to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallen_are_kept_newest_first() {
        let dir = std::env::temp_dir().join(format!("lotl-graveyard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(read(&dir, "Austin").is_empty());
        let a = FallenEntry { class: 1, level: 20, prestige: 2, elixirs: 5, kills: 300, when: 100, place: "Realm 1".into() };
        let b = FallenEntry { class: 3, level: 20, prestige: 0, elixirs: 0, kills: 40, when: 200, place: "Wolf\tDen".into() };
        bury(&dir, "Austin", &a);
        bury(&dir, "austin", &b);
        let got = read(&dir, "AUSTIN");
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].when, 200);
        assert_eq!(got[0].place, "WolfDen");
        assert_eq!(got[1], a);
        bury(&dir, "../evil", &a);
        assert!(read(&dir, "../evil").is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
