//! Character modes (Permadeath, Softcore): the Fatekeeper's conversion and each character's
//! dated history of it (S47, 2026-12-15).
//!
//! Austin's directive of 2026-12-15, section 5: "Require server-authoritative mode conversion
//! location validation and dated conversion history." The client only offers the conversion
//! while standing by the Fatekeeper in Pocket Dim (`client/src/insurance.rs` `near`); the
//! server now holds a request to the same rule and refuses anything else with a reason. Every
//! conversion is kept with the character (saved as `modes=`): the day and tick, the modes it
//! went from and to, and where it stood.

use super::*;

/// Modes as kept in the history.
pub const PERMADEATH: u8 = 0;
pub const SOFTCORE: u8 = 1;
/// Where a conversion was made: at the Fatekeeper in Pocket Dim (the only place today).
pub const AT_FATEKEEPER: u8 = 1;

/// One mode change of one character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModeChange {
    /// The UTC day (days since 1970, `World::today`; 0 if the server's clock had not said).
    pub day: u32,
    /// The world's tick (it restarts with the server; the day is what dates it).
    pub tick: u32,
    pub from: u8,
    pub to: u8,
    /// `AT_FATEKEEPER`.
    pub place: u8,
    /// Where the character stood, in whole tiles.
    pub x: i32,
    pub y: i32,
}

/// Why a conversion was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModeRefusal {
    /// Residents and unknown characters have no mode to change.
    NotAPlayer,
    Dead,
    /// Softcore already, from the start or converted: there is no way back.
    NotPermadeath,
    /// Not standing by the Fatekeeper in Pocket Dim (the client's own condition).
    NotAtFatekeeper,
}

impl ModeRefusal {
    /// The line the player is told.
    pub fn text(self) -> &'static str {
        match self {
            ModeRefusal::NotAPlayer => "Only a player's character has a mode to change.",
            ModeRefusal::Dead => "The dead cannot change their mode.",
            ModeRefusal::NotPermadeath => "This character is already Softcore. There is no way back to Permadeath.",
            ModeRefusal::NotAtFatekeeper => "Stand by the Fatekeeper in Pocket Dim to convert to Softcore.",
        }
    }
}

fn mode_name(m: u8) -> &'static str {
    if m == SOFTCORE { "S" } else { "P" }
}

impl ModeChange {
    /// `day:tick:from:to:place:x:y`, modes as `P` or `S`.
    pub fn save(&self) -> String {
        format!("{}:{}:{}:{}:{}:{}:{}", self.day, self.tick, mode_name(self.from), mode_name(self.to), self.place, self.x, self.y)
    }

    pub fn load(text: &str) -> Option<ModeChange> {
        let p: Vec<&str> = text.trim().split(':').collect();
        let mode = |t: &str| match t {
            "P" => Some(PERMADEATH),
            "S" => Some(SOFTCORE),
            _ => None,
        };
        (p.len() == 7).then_some(())?;
        Some(ModeChange { day: p[0].parse().ok()?, tick: p[1].parse().ok()?, from: mode(p[2])?, to: mode(p[3])?, place: p[4].parse().ok()?, x: p[5].parse().ok()?, y: p[6].parse().ok()? })
    }
}

/// A history as a save field's value: entries joined by `;`, oldest first.
pub fn save_history(list: &[ModeChange]) -> String {
    list.iter().map(|m| m.save()).collect::<Vec<_>>().join(";")
}

/// The other way; an entry that cannot be read is skipped, so a damaged field loses only it.
pub fn load_history(text: &str) -> Vec<ModeChange> {
    text.split(';').filter(|t| !t.trim().is_empty()).filter_map(ModeChange::load).collect()
}

impl World {
    /// Standing by the Fatekeeper in Pocket Dim: the place the client offers the conversion
    /// (`town::INSURANCE`, within `town::STATION_REACH`), checked on the server's position.
    pub fn at_fatekeeper(&self, p: V2) -> bool {
        self.terrain.in_lobby(p) && p.dist2(town::station_at(self.terrain.lobby(), town::INSURANCE)) <= sq(town::STATION_REACH)
    }

    /// The Fatekeeper's conversion: a permadeath character becomes softcore, by the Fatekeeper
    /// in Pocket Dim, once and for good. There is no way back. The character is marked as
    /// converted (saved with it) so it never counts for permadeath-only records; its items are
    /// untouched. The change goes into the character's history; a refusal says why.
    pub fn switch_mode(&mut self, id: u32) -> Result<ModeChange, ModeRefusal> {
        let Some(c) = self.chars.get(id as usize).filter(|c| c.kind == Kind::Visitor) else { return Err(ModeRefusal::NotAPlayer) };
        if !c.alive() {
            return Err(ModeRefusal::Dead);
        }
        if c.soft {
            return Err(ModeRefusal::NotPermadeath);
        }
        if !self.at_fatekeeper(c.pos) {
            return Err(ModeRefusal::NotAtFatekeeper);
        }
        let change = ModeChange { day: self.today, tick: self.tick, from: PERMADEATH, to: SOFTCORE, place: AT_FATEKEEPER, x: c.pos.x.div_euclid(ONE), y: c.pos.y.div_euclid(ONE) };
        let c = &mut self.chars[id as usize];
        (c.soft, c.converted) = (true, true);
        c.inv_rev += 1;
        self.mode_history_mut(id).push(change);
        // On disk soon: a conversion is for good.
        self.save_soon = true;
        Ok(change)
    }

    /// Whether `id` was converted from permadeath (it can never go back).
    pub fn mode_swapped(&self, id: u32) -> bool {
        self.chars.get(id as usize).is_some_and(|c| c.converted)
    }

    /// A character's mode changes, oldest first (empty for one that never changed, and for
    /// one converted before histories were kept: its `converted` flag still says so).
    pub fn mode_history(&self, id: u32) -> &[ModeChange] {
        self.mode_history.get(id as usize).map_or(&[], |l| l.as_slice())
    }

    /// Put a saved history back (after `restore_character`).
    pub fn restore_mode_history(&mut self, id: u32, list: Vec<ModeChange>) {
        *self.mode_history_mut(id) = list;
    }

    fn mode_history_mut(&mut self, id: u32) -> &mut Vec<ModeChange> {
        if self.mode_history.len() <= id as usize {
            self.mode_history.resize(id as usize + 1, Vec::new());
        }
        &mut self.mode_history[id as usize]
    }
}
