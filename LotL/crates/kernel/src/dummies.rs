//! The hideout's training dummies and the `/dps` meter (see `lw_shared::dummy`).
//!
//! Every player's hideout is the same room and nobody in it sees anyone else, so the dummies
//! need no state of their own: each player's bullets are tested against the fixed spots, and
//! what lands goes on that player's own meter.

use super::*;
use crate::dummy::{self, Meter, ARMED, COUNTING, DONE, IDLE, WINDOW_SECS};

const P_DUMMY: u32 = 1900;

/// One character's meter.
#[derive(Clone, Copy, Debug, Default)]
pub struct Dps {
    pub state: u8,
    /// The tick `/dps` was typed (ARMED) or the first hit landed (COUNTING).
    pub since: u32,
    pub last_hit: u32,
    pub damage: i64,
    pub hits: u32,
    pub result: u32,
    /// Counted ticks of the finished run.
    pub ticks: u32,
    /// Bumped whenever the meter changes, so the server knows to send it.
    pub rev: u32,
}

impl World {
    /// `/dps`: arm the meter (only in the hideout). Returns what to tell the player.
    pub fn dps_start(&mut self, id: u32) -> Result<(), &'static str> {
        let c = self.chars.get(id as usize).ok_or("No such character.")?;
        if !self.terrain.in_hideout(c.pos) {
            return Err("Use /dps in your hideout, by the training dummies.");
        }
        let tick = self.tick;
        let d = self.dps_mut(id);
        *d = Dps { state: ARMED, since: tick, rev: d.rev.wrapping_add(1), ..Dps::default() };
        Ok(())
    }

    fn dps_mut(&mut self, id: u32) -> &mut Dps {
        if self.dps.len() <= id as usize {
            self.dps.resize(id as usize + 1, Dps::default());
        }
        &mut self.dps[id as usize]
    }

    /// A character's meter as the client is told it.
    pub fn dps_meter(&self, id: u32) -> (u32, Meter) {
        let d = self.dps.get(id as usize).copied().unwrap_or_default();
        let counted = match d.state {
            COUNTING => self.tick.saturating_sub(d.since),
            DONE => d.ticks,
            _ => 0,
        };
        let m = Meter {
            state: d.state,
            tenths: (counted * 10 / TICK_HZ).min(u16::MAX as u32) as u16,
            hits: d.hits.min(u16::MAX as u32) as u16,
            damage: d.damage.clamp(0, u32::MAX as i64) as u32,
            dps: d.result,
        };
        (d.rev, m)
    }

    /// The dummy a player's bullet from `p0` to `p1` (radius `r`) strikes, if the player is
    /// in the hideout. Any player may shoot them, meter armed or not (the bullet stops either
    /// way); only an armed meter counts.
    pub(crate) fn dummy_struck(&self, owner: u32, p0: V2, p1: V2, r: Fx) -> bool {
        let Some(o) = self.chars.get(owner as usize) else { return false };
        if !self.terrain.in_hideout(o.pos) || !self.terrain.in_hideout(p1) {
            return false;
        }
        dummy::spots(&self.terrain).iter().any(|&s| seg_hit(p0, p1, s, r + dummy::RADIUS))
    }

    /// A player's bullet landed on a dummy: the weapon's crits roll as on a monster with no
    /// Defence and no statuses, and the damage goes on the meter. No loot, XP, kills, life
    /// steal, procs or missions.
    pub(crate) fn hurt_dummy(&mut self, owner: u32, dmg: i32, weapon: bool) {
        let tick = self.tick;
        let Some(c) = self.chars.get(owner as usize) else { return };
        let mut dmg = dmg;
        if weapon {
            let (wm, rm) = (c.weapon_mods(), item::item(c.equip[3]).map_or(item::Mods::default(), |i| i.mods));
            let crit = item::capped(Effect::Crit, wm.sum(Effect::Crit) + rm.sum(Effect::Crit));
            let r = roll(self.cfg.seed ^ owner as u64, tick, P_DUMMY);
            if (below(r, 100) as i32) < crit {
                dmg = (dmg as i64 * 2).min(i32::MAX as i64) as i32;
            }
        }
        let taken = status::damage_taken(dmg, 0, 0).max(1) as i64;
        let d = self.dps_mut(owner);
        match d.state {
            ARMED => {
                (d.state, d.since) = (COUNTING, tick);
            }
            COUNTING => {}
            _ => return,
        }
        d.damage += taken;
        d.hits += 1;
        d.last_hit = tick;
        d.rev = d.rev.wrapping_add(1);
    }

    /// Once a tick: finish runs whose window is up, give up on armed meters nothing hit, and
    /// drop the meter of anyone who left the hideout.
    pub(crate) fn dps_step(&mut self) {
        let tick = self.tick;
        let window = secs(WINDOW_SECS);
        for id in 0..self.dps.len() {
            let d = self.dps[id];
            if d.state == IDLE || d.state == DONE && self.terrain.in_hideout(self.chars[id].pos) {
                continue;
            }
            let here = self.chars[id].online && self.terrain.in_hideout(self.chars[id].pos);
            let d = &mut self.dps[id];
            if !here {
                *d = Dps { rev: d.rev.wrapping_add(1), ..Dps::default() };
                continue;
            }
            match d.state {
                // Nothing hit for the whole window: report nothing (zero).
                ARMED if tick - d.since >= window => {
                    (d.state, d.result, d.ticks) = (DONE, 0, 0);
                    d.rev = d.rev.wrapping_add(1);
                }
                // A full window of hits, or the hits stopped for a whole window (can only
                // happen if the window were longer than the gap; kept for safety).
                COUNTING if tick - d.since >= window || tick - d.last_hit >= window => {
                    let ticks = (tick - d.since).min(window);
                    (d.state, d.ticks) = (DONE, ticks);
                    d.result = dummy::per_second(d.damage, ticks, TICK_HZ);
                    d.rev = d.rev.wrapping_add(1);
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world_with_one_in_the_hideout() -> (World, u32) {
        let content = std::sync::Arc::new(crate::content::Content::shipped());
        let mut w = World::new(WorldConfig::for_seats(5, 16), content);
        let id = w.add_character(Kind::Visitor, 7, KNIGHT);
        w.set_online(id, true);
        w.chars[id as usize].pos = w.terrain.pockets[w.terrain.hideout_slot()].entrance;
        (w, id)
    }

    #[test]
    fn dps_only_starts_in_the_hideout() {
        let (mut w, id) = world_with_one_in_the_hideout();
        assert!(w.dps_start(id).is_ok());
        w.chars[id as usize].pos = w.terrain.lobby();
        assert!(w.dps_start(id).is_err());
        w.step();
        assert_eq!(w.dps_meter(id).1.state, IDLE, "leaving the hideout drops the meter");
    }

    #[test]
    fn five_seconds_of_hits_gives_damage_per_second() {
        let (mut w, id) = world_with_one_in_the_hideout();
        w.dps_start(id).unwrap();
        let before = w.dps_meter(id).0;
        // 100 a tick, unarmed shots (no crit roll), for well over the window.
        for _ in 0..secs(WINDOW_SECS) + 30 {
            w.hurt_dummy(id, 100, false);
            w.step();
            w.chars[id as usize].pos = w.terrain.pockets[w.terrain.hideout_slot()].entrance;
        }
        let (rev, m) = w.dps_meter(id);
        assert_ne!(rev, before);
        assert_eq!(m.state, DONE);
        assert_eq!(m.tenths, WINDOW_SECS as u16 * 10);
        // The first hit starts the clock, so the window holds one hit per tick plus that one.
        assert!((3000..=3020).contains(&m.dps), "{m:?}");
        // Hits after it finished do not count.
        let hits = m.hits;
        w.hurt_dummy(id, 100, false);
        assert_eq!(w.dps_meter(id).1.hits, hits);
    }

    #[test]
    fn armed_with_no_hits_gives_up_at_zero() {
        let (mut w, id) = world_with_one_in_the_hideout();
        w.dps_start(id).unwrap();
        for _ in 0..secs(WINDOW_SECS) + 1 {
            w.step();
            w.chars[id as usize].pos = w.terrain.pockets[w.terrain.hideout_slot()].entrance;
        }
        let m = w.dps_meter(id).1;
        assert_eq!((m.state, m.dps, m.hits), (DONE, 0, 0));
    }

    #[test]
    fn bullets_hit_dummies_only_in_the_hideout() {
        let (w, id) = world_with_one_in_the_hideout();
        let s = dummy::spot(&w.terrain, 1);
        let from = V2::new(s.x, s.y - tiles(3));
        assert!(w.dummy_struck(id, from, s, tenths(2)));
        assert!(!w.dummy_struck(id, from, V2::new(s.x, s.y - tiles(2)), tenths(2)), "short of it");
    }

    #[test]
    fn shooting_a_dummy_fills_the_meter() {
        let (mut w, id) = world_with_one_in_the_hideout();
        let s = dummy::spot(&w.terrain, 2);
        let at = V2::new(s.x, s.y - tiles(4));
        w.chars[id as usize].pos = at;
        w.dps_start(id).unwrap();
        w.set_input(id, Input { aim: at.angle_to(s), fire: true, ..Input::default() });
        for _ in 0..secs(WINDOW_SECS) + 60 {
            w.step();
        }
        let m = w.dps_meter(id).1;
        assert_eq!(m.state, DONE, "{m:?}");
        assert!(m.hits > 5 && m.dps > 0, "{m:?}");
    }
}
