//! The world list: `worlds.cfg`, one world per line, handed to every player after sign-in.
//!
//!     # heading | world name | address | seats | note
//!     Main worlds | World 1 | :7777 | 1050 | The main world
//!     Main worlds | World 2 | :7778 | 350  | Quieter
//!
//! The heading groups worlds on the world screen, where each heading folds open and shut. An
//! address of `:port` means "the same machine as the server the player signed in to". The
//! server started by hand is one of the worlds (found by `--world NAME`, or else by its port);
//! it starts every other world on this machine that has seats, as a child process sharing the
//! same accounts. Add a line and restart to add a world.

use lw_protocol::auth::WorldEntry;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct World {
    pub entry: WorldEntry,
    /// Seats for a world this server starts itself (the fewest, when a range). 0: someone
    /// else runs it.
    pub seats: u32,
    /// The seats as written ("150" or "150-200"): passed on as `--seats`.
    pub seats_spec: String,
}

pub fn parse(text: &str) -> Vec<World> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&str> = l.split('|').map(str::trim).collect();
            let name = f.get(1).filter(|n| !n.is_empty())?.to_string();
            Some(World {
                entry: WorldEntry { group: f[0].to_string(), name, address: f.get(2).unwrap_or(&"").to_string(), note: f.get(4).unwrap_or(&"").to_string() },
                seats: f.get(3).and_then(|s| s.split('-').next()?.trim().parse().ok()).unwrap_or(0),
                seats_spec: f.get(3).unwrap_or(&"").to_string(),
            })
        })
        .collect()
}

pub fn load(path: &Path) -> Vec<World> {
    std::fs::read_to_string(path).map(|t| parse(&t)).unwrap_or_default()
}

pub fn port_of(address: &str) -> Option<u16> {
    address.rsplit_once(':').and_then(|(_, p)| p.parse().ok())
}

/// Runs on this machine: `:port`, or a loopback host.
pub fn local(address: &str) -> bool {
    address.starts_with(':') || ["127.0.0.1:", "localhost:", "0.0.0.0:"].iter().any(|h| address.starts_with(h))
}

/// Which listed world this server is. A server with no list (or not in it) lists itself alone.
pub fn find_self(list: &mut Vec<World>, name: Option<&str>, port: u16) -> u8 {
    let found = match name {
        Some(n) => list.iter().position(|w| w.entry.name.eq_ignore_ascii_case(n)),
        None => list.iter().position(|w| local(&w.entry.address) && port_of(&w.entry.address) == Some(port)),
    };
    match found {
        Some(i) => i as u8,
        None => {
            list.insert(0, World { entry: WorldEntry { group: "Worlds".into(), name: name.unwrap_or("World 1").into(), address: format!(":{port}"), note: String::new() }, seats: 0, seats_spec: String::new() });
            0
        }
    }
}

/// A folder name for a world's saves.
pub fn slug(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_reads_finds_itself_and_falls_back() {
        let mut w = parse("# comment\nMain | World 1 | :7777 | 1050 | Main\n\nMain | World 2 | 127.0.0.1:7778 | 350\nFar | Remote | 10.0.0.9:7777 | | Someone else's\nbroken line\n");
        assert_eq!(w.len(), 3);
        assert_eq!((w[1].seats, w[1].entry.note.as_str(), w[2].seats), (350, "", 0));
        assert_eq!(find_self(&mut w, None, 7778), 1);
        assert_eq!(find_self(&mut w, Some("world 1"), 1), 0);
        assert!(local(&w[1].entry.address) && !local(&w[2].entry.address));
        let mut none = Vec::new();
        assert_eq!(find_self(&mut none, None, 7777), 0);
        assert_eq!(none[0].entry.address, ":7777");
        assert_eq!(slug("World 2"), "world-2");
    }
}
