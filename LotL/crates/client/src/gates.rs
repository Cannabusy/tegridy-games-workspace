//! Portal animations: a portal that has just opened plays its opening once, and one that runs
//! out (or a realm that collapses) plays its closing where it stood. Client-only: worked out
//! from the once-a-second S_PORTALS message by comparing it with the one before.
//!
//! A portal that only came into sight, or went out of it, does neither: one is "new" only if
//! its seconds left are close to a full portal's life, and "gone" only if it had run down.

use lw_shared::dungeon;
use lw_shared::terrain::REALMS;
use std::collections::HashMap;

use crate::game::Portal;
use crate::props;

/// A portal's identity across messages: where it stands (in 16ths of a tile) and its dungeon.
/// An Overgrown portal renewed behind the same spot keeps its key, so it never blinks.
type Key = (i32, i32, u8);

fn key(p: &Portal) -> Key {
    ((p.x * 16.0).round() as i32, (p.y * 16.0).round() as i32, p.dungeon)
}

/// A portal going away, drawn until its closing has played.
#[derive(Clone, Copy)]
pub struct Closing {
    pub x: f32,
    pub y: f32,
    pub kind: props::Portal,
    pub at: f64,
}

#[derive(Default)]
pub struct Gates {
    /// When each portal in sight opened, if we saw it open.
    opened: HashMap<Key, f64>,
    pub closing: Vec<Closing>,
    /// Each realm's gate: open (true) or collapsed/closed (false), and when that last changed,
    /// if we saw it change (None: it was so when we arrived).
    realm: [Option<(bool, Option<f64>)>; REALMS],
}

/// The art a dungeon's portal is drawn with, here and now.
pub fn dungeon_kind(content: &lw_shared::content::Content, p: &Portal, inside: Option<usize>) -> props::Portal {
    if inside.is_some() {
        return props::Portal::Exit;
    }
    let d = content.dungeon(p.dungeon);
    // An Overgrown portal tears further open while someone is inside fighting.
    let stage = (d.overgrown_stage() + (p.players > 0) as usize).min(2) as u8;
    props::Portal::Dungeon { theme: d.portal, color: d.color, stage }
}

impl Gates {
    /// A new S_PORTALS: `old` and `new` portal lists, the realm gates' states (open, shown),
    /// at `now`.
    pub fn update(&mut self, content: &lw_shared::content::Content, old: &[Portal], new: &[Portal], inside: Option<usize>, realms: [(bool, bool); REALMS], now: f64) {
        let fresh = |p: &Portal| {
            if content.dungeon(p.dungeon).overgrown() {
                return false;
            }
            [dungeon::DROPPED_SECS, dungeon::KEYED_SECS, dungeon::STANDING_SECS, dungeon::CLEARED_SECS].iter().any(|&life| (life.min(255) as i32 - p.secs as i32).abs() <= 2)
        };
        let before: HashMap<Key, &Portal> = old.iter().map(|p| (key(p), p)).collect();
        let after: HashMap<Key, &Portal> = new.iter().map(|p| (key(p), p)).collect();
        for p in new {
            let k = key(p);
            if !before.contains_key(&k) && fresh(p) {
                self.opened.insert(k, now);
            }
        }
        for p in old {
            let k = key(p);
            // Ran out, or (an Overgrown one, which never runs out) torn down in sight.
            if !after.contains_key(&k) && (p.secs <= 2 || content.dungeon(p.dungeon).overgrown()) {
                self.closing.push(Closing { x: p.x, y: p.y, kind: dungeon_kind(content, p, inside), at: now });
            }
        }
        self.opened.retain(|k, t| after.contains_key(k) && now - *t < 5.0);
        self.closing.retain(|c| now - c.at < 5.0);

        for (k, &(open, shown)) in realms.iter().enumerate() {
            let open = open && shown;
            self.realm[k] = match self.realm[k] {
                None => Some((open, None)),
                Some((was, at)) if was == open => Some((was, at)),
                Some(_) => Some((open, Some(now))),
            };
        }
    }

    /// When the portal opened, if it is recent: its opening is still to play.
    pub fn opened(&self, p: &Portal) -> Option<f64> {
        self.opened.get(&key(p)).copied()
    }

    /// Realm `k`'s gate: when it opened, if we saw it (for its opening).
    pub fn realm_opened(&self, k: usize) -> Option<f64> {
        match self.realm[k] {
            Some((true, at)) => at,
            _ => None,
        }
    }

    /// Realm `k`'s gate: how long ago it collapsed, if we saw it (for its closing); a long
    /// time if it was already shut when we came.
    pub fn realm_closed_for(&self, k: usize, now: f64) -> f64 {
        match self.realm[k] {
            Some((false, Some(at))) => now - at,
            _ => 1e9,
        }
    }
}
