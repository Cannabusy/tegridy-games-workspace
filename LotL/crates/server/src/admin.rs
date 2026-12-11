//! Admins and bans: two small lists of account names beside `users.tsv`, shared by every
//! world on the machine.
//!
//! `admins.txt` holds the accounts that may open the admin panel (one name a line, `#` starts
//! a comment). A server that finds none writes one naming `DEFAULT_ADMIN`. `bans.txt` holds
//! banned accounts; the sign-in thread refuses them. Both are read again whenever the file
//! changes, and only when someone asks (an admin request, a sign-in), never on a tick.
//!
//! Being an admin is decided here and nowhere else: every admin request is checked against the
//! list on the server, whatever the client shows.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The account made an admin when no list exists yet (Austin's admin account).
pub const DEFAULT_ADMIN: &str = "cannabis";

/// A list of lowercase account names in a text file, read again when the file changes.
pub struct NameList {
    path: PathBuf,
    names: BTreeSet<String>,
    stamp: Option<SystemTime>,
}

impl NameList {
    pub fn open(path: PathBuf) -> NameList {
        let mut l = NameList { path, names: BTreeSet::new(), stamp: None };
        l.refresh();
        l
    }

    /// The admin list, written with the default admin first if there is none.
    pub fn admins(dir: &Path) -> NameList {
        let path = dir.join("admins.txt");
        if !path.exists() {
            let _ = std::fs::create_dir_all(dir);
            let _ = std::fs::write(&path, format!("# Accounts that may open the admin panel (/admin in chat), one a line.\n{DEFAULT_ADMIN}\n"));
        }
        NameList::open(path)
    }

    pub fn bans(dir: &Path) -> NameList {
        NameList::open(dir.join("bans.txt"))
    }

    fn refresh(&mut self) {
        let stamp = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        if stamp.is_some() && stamp == self.stamp {
            return;
        }
        self.stamp = stamp;
        self.names = std::fs::read_to_string(&self.path)
            .unwrap_or_default()
            .lines()
            .map(|l| l.split('#').next().unwrap_or("").trim().to_ascii_lowercase())
            .filter(|l| !l.is_empty())
            .collect();
    }

    pub fn has(&mut self, account: &str) -> bool {
        self.refresh();
        self.names.contains(&account.to_ascii_lowercase())
    }

    pub fn names(&mut self) -> Vec<String> {
        self.refresh();
        self.names.iter().cloned().collect()
    }

    /// Add or remove a name and write the file. True if the list changed.
    pub fn set(&mut self, account: &str, present: bool) -> bool {
        self.refresh();
        let name = account.to_ascii_lowercase();
        let changed = if present { self.names.insert(name) } else { self.names.remove(&name) };
        if changed {
            let mut text = String::from("# Banned accounts, one a line. Managed from the admin panel.\n");
            for n in &self.names {
                text += n;
                text.push('\n');
            }
            let tmp = self.path.with_extension("tmp");
            if std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &self.path)).is_ok() {
                self.stamp = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_default_persist_and_ignore_case() {
        let dir = std::env::temp_dir().join(format!("lotl-admin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut admins = NameList::admins(&dir);
        assert!(admins.has("Cannabis") && !admins.has("bob"));
        let mut bans = NameList::bans(&dir);
        assert!(!bans.has("bob"));
        assert!(bans.set("Bob", true) && !bans.set("bob", true));
        // Another reader (the sign-in thread) sees the change.
        assert!(NameList::bans(&dir).has("BOB"));
        assert!(bans.set("bob", false));
        assert!(!NameList::bans(&dir).has("bob"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
