//! Devices in the world: minions, turrets, decoys, traps, thrown explosives, totems and auras.
//!
//! What a device *is* comes from the content pack (`lw_shared::device`, world.json `devices`).
//! This module is the one authority that runs them. A device's shots and pulses are its
//! owner's: hits, kills, loot and experience go through exactly the same code as the owner's
//! own attacks (`hurt_monster`, `inflict_monster`, volleys).

use super::*;
use crate::device::{DeviceDef, Fire, Pulse, FOLLOW, MAX_DEVICES, MAX_PER_OWNER, SEEK, THROWN};
use crate::item::DefId;

/// A volley a device fired: clients never mistake it for the owner's own cast.
pub const V_DEVICE: u8 = 0x10;

/// Farther than this from its owner, a device that does not `keeps` is gone (and a follower
/// that fell this far behind steps to its owner's side).
const TETHER: Fx = tiles(24);
const FOLLOW_SNAP: Fx = tiles(10);
/// How near a resident sets a dungeon objective right, just by being there.
const RESIDENT_REACH: Fx = tiles(8);

/// How long a contagion chain is remembered after its last infection or spread.
pub const CHAIN_IDLE: u32 = secs(30);

/// One contagion chain (`set::Proc::spreads`, Black Plague, Widow's Tear, Vial of Black Rot):
/// what one kill set off. Its limits come from the proc that started it and never renew.
#[derive(Clone, Debug, Default)]
pub struct Chain {
    pub owner: u32,
    pub piece: DefId,
    /// The first device's power; generation g has `keep_pct`^(g-1) of it.
    pub base: i32,
    pub depth: u8,
    pub targets: u8,
    pub total: u16,
    pub keep_pct: u8,
    /// Enemies infected (each once), devices placed, infections its limits turned away, and
    /// the deepest generation that infected.
    pub infected: u16,
    pub devices: u16,
    pub refused: u32,
    pub deepest: u8,
    pub members: Vec<u32>,
    pub started: u32,
    pub last: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Device {
    /// Which row of the pack's devices it is.
    pub kind: u16,
    pub owner: u32,
    /// The monster whose it is, for one that works against players (a hazard); NONE for a
    /// player's. A hazard has no `owner`.
    pub foe: u32,
    pub pos: V2,
    /// A thrown one flies from here to there.
    pub from: V2,
    pub to: V2,
    pub born: u32,
    pub hp: i32,
    /// What its damage and healing are percentages of: set by whatever placed it.
    pub power: i32,
    /// The ability item that placed it (0: none). Unless the row `keeps`, the device goes
    /// when its owner no longer wears that item.
    pub gear: DefId,
    pub fire_cd: u16,
    /// Where a seeker is heading.
    pub heading: Angle,
    /// The last enemy bullets that struck it, so one bullet hurts it once.
    pub struck: [u32; 2],
    /// Contagion (`set::Proc::spreads`): how many times what placed it had spread before
    /// it (0: not a spreading device).
    pub gen: u8,
    /// Its contagion chain (`World::chains`; 0: none), and how many enemies it has infected.
    pub chain: u32,
    pub infected: u8,
    /// False: a free slot.
    pub live: bool,
}

impl Device {
    /// Flying to where it was thrown: it does nothing yet and nothing can touch it.
    pub fn flying(&self, def: &DeviceDef, tick: u32) -> bool {
        def.motion == THROWN && tick.wrapping_sub(self.born) < def.flight as u32
    }

    /// A trap that is ready, or anything else that is doing its work.
    pub fn armed(&self, def: &DeviceDef, tick: u32) -> bool {
        let age = tick.wrapping_sub(self.born);
        !self.flying(def, tick) && age >= def.flight as u32 + def.delay as u32 && def.trigger.map_or(true, |(arm, _)| age >= def.flight as u32 + arm as u32)
    }
}

impl World {
    /// Put a device of `kind` into the world for `owner`, at `at` (a thrown one flies there
    /// from the owner). Returns its slot, or None if it cannot stand there.
    pub fn deploy(&mut self, owner: u32, kind: u16, at: V2, power: i32, gear: DefId) -> Option<u32> {
        let from = self.chars.get(owner as usize)?.pos;
        self.deploy_from(owner, kind, from, at, power, gear)
    }

    /// The same, from anywhere: what a device leaves starts where the device was.
    /// Put a device into the world for a monster: it works against players (its pulses and
    /// shots hurt them, a trap waits for them) and goes when the monster dies or the fight
    /// ends. `power` is what the row's percentages are of.
    pub fn place_hazard(&mut self, foe: u32, kind: u16, at: V2, power: i32) -> Option<u32> {
        let from = self.monsters.get(foe as usize)?.pos;
        let slot = self.deploy_from(NONE, kind, from, at, power, 0)?;
        self.devices[slot as usize].foe = foe;
        // The row's limit is per monster: the oldest of its own goes.
        let limit = self.content.device(kind).limit as usize;
        loop {
            let mine = self.devices.iter().enumerate().filter(|(_, d)| d.live && d.foe == foe && d.kind == kind);
            if mine.clone().count() <= limit {
                break;
            }
            let oldest = mine.min_by_key(|(_, d)| d.born).map(|(i, _)| i)?;
            self.devices[oldest].live = false;
        }
        Some(slot)
    }

    /// Show a telegraph (`DeviceDef.mark`) for the monster `foe`, at `at`, pointing `heading`.
    pub(super) fn place_mark(&mut self, foe: u32, kind: u16, at: V2, heading: Angle) -> Option<u32> {
        let slot = self.deploy_from(NONE, kind, at, at, 0, 0)?;
        let d = &mut self.devices[slot as usize];
        (d.foe, d.heading) = (foe, heading);
        Some(slot)
    }

    /// Stand a dungeon's objective (`DeviceDef.objective`) at `at`, the boss `foe`'s: while
    /// it stands the boss cannot be hurt; a player sets it right with the interact key.
    pub fn place_objective(&mut self, foe: u32, kind: u16, at: V2) -> Option<u32> {
        let slot = self.deploy_from(NONE, kind, at, at, 0, 0)?;
        self.devices[slot as usize].foe = foe;
        Some(slot)
    }

    /// The objective within a player's reach at `pos`: its slot, where it stands, its seconds.
    pub(super) fn objective_near(&self, pos: V2) -> Option<(usize, V2, u8)> {
        let content = &self.content;
        self.devices.iter().enumerate().filter(|(_, d)| d.live && d.foe != NONE && content.device(d.kind).objective > 0 && d.pos.dist2(pos) <= sq(crate::gather::REACH)).min_by_key(|(_, d)| d.pos.dist2(pos)).map(|(i, d)| (i, d.pos, content.device(d.kind).objective))
    }

    fn deploy_from(&mut self, owner: u32, kind: u16, from: V2, at: V2, power: i32, gear: DefId) -> Option<u32> {
        let content = self.content.clone();
        // Austin's turret sheet: the Grenade held picks which turret the Sentry stands as.
        let kind = if owner != NONE { content.device_look(kind, gear) } else { kind };
        let def = content.devices.get(kind as usize)?;
        // As far toward the spot as the ground is open: nothing lands inside a wall.
        let (aim, want) = (from.angle_to(at), from.dist2(at));
        let mut to = from;
        loop {
            let next = to.step(aim, (ONE / 4) as i64);
            if from.dist2(next) > want || terrain::blocked(self.terrain.at(next)) {
                break;
            }
            to = next;
        }
        if terrain::blocked(self.terrain.at(to)) || in_safe(self.town, to) {
            return None;
        }
        // One more than the owner may have: the oldest goes. (A monster's: `place_hazard`.)
        while owner != NONE {
            let mine = self.devices.iter().enumerate().filter(|(_, d)| d.live && d.owner == owner);
            let (same, all) = (mine.clone().filter(|(_, d)| d.kind == kind).count(), mine.clone().count());
            if same < def.limit as usize && all < MAX_PER_OWNER {
                break;
            }
            let oldest = mine.filter(|(_, d)| d.kind == kind || same == 0).min_by_key(|(_, d)| d.born).map(|(i, _)| i)?;
            self.devices[oldest].live = false;
        }
        let slot = match self.devices.iter().position(|d| !d.live) {
            Some(i) => i,
            None if self.devices.len() < MAX_DEVICES => {
                self.devices.push(Device { kind: 0, owner: NONE, foe: NONE, pos: to, from, to, born: 0, hp: 0, power: 0, gear: 0, fire_cd: 0, heading: 0, struck: [0; 2], gen: 0, chain: 0, infected: 0, live: false });
                self.devices.len() - 1
            }
            None => return None,
        };
        // Summon Power: a character's minions and turrets (what follows or fires) hit harder.
        let summon = self.chars.get(owner as usize).filter(|_| def.motion == FOLLOW || def.fire.is_some()).map_or(0, |c| c.set_fx[crate::set::FX_SUMMON] as i64);
        let power = (power as i64 * (100 + summon) / 100) as i32;
        let thrown = def.motion == THROWN || def.motion == SEEK;
        self.devices[slot] = Device { kind, owner, foe: NONE, pos: if thrown { from } else { to }, from, to, born: self.tick, hp: def.hp as i32, power, gear, fire_cd: def.fire.map_or(0, |f| f.period / 2), heading: aim, struck: [0; 2], gen: 0, chain: 0, infected: 0, live: true };
        Some(slot as u32)
    }

    /// A device, if that slot holds one (tests and tools).
    pub fn device(&self, slot: u32) -> Option<&Device> {
        self.devices.get(slot as usize).filter(|d| d.live)
    }

    /// Where an engaged monster at `pos` is drawn to instead of its target: the nearest decoy
    /// it can see within `sight`.
    pub(super) fn lure(&self, pos: V2, sight: Fx) -> Option<V2> {
        let mut best = (sq(sight), None);
        for &p in &self.taunts {
            let d = p.dist2(pos);
            if d < best.0 && self.terrain.line_open(pos, p, 0, false) {
                best = (d, Some(p));
            }
        }
        best.1
    }

    /// An enemy bullet's step from `p0` to `p1`: devices with health in its way take the hit.
    pub(super) fn devices_struck(&mut self, p0: V2, p1: V2, radius: Fx, key: u32, dmg: i32) {
        if self.targets == 0 {
            return;
        }
        let (content, tick) = (self.content.clone(), self.tick);
        for d in self.devices.iter_mut().filter(|d| d.live) {
            let def = content.device(d.kind);
            if d.foe == NONE && def.hp > 0 && !d.struck.contains(&key) && !d.flying(def, tick) && seg_hit(p0, p1, d.pos, radius + def.radius()) {
                d.struck = [key, d.struck[0]];
                d.hp -= dmg.max(1);
            }
        }
    }

    /// A player's bullet's step from `p0` to `p1`: an enemy's device with health in its way
    /// (a hazard that can be destroyed) takes the hit. True if one did.
    pub(super) fn hazards_struck(&mut self, p0: V2, p1: V2, radius: Fx, key: u32, dmg: i32) -> bool {
        let (content, tick) = (self.content.clone(), self.tick);
        let mut any = false;
        for d in self.devices.iter_mut().filter(|d| d.live && d.foe != NONE) {
            let def = content.device(d.kind);
            if def.hp > 0 && d.hp > 0 && !d.struck.contains(&key) && !d.flying(def, tick) && seg_hit(p0, p1, d.pos, radius + def.radius()) {
                d.struck = [key, d.struck[0]];
                d.hp -= dmg.max(1);
                any = true;
            }
        }
        any
    }

    fn device_volley(&mut self, d: &Device, f: &Fire, aim: Angle) {
        let content = self.content.clone();
        let sd = content.shot(f.shot);
        let v = Volley {
            origin: d.pos,
            start: self.tick,
            base: aim,
            spread: ring_spread(f.shots, (f.spread_deg as u32 * 65536 / 360) as Angle),
            count: f.shots,
            shot: f.shot,
            dmg: (d.power as i64 * f.dmg_pct as i64 / 100).max(1) as i32,
            owner: d.owner,
            hostile: d.foe != NONE,
            live: live_mask(f.shots),
            flags: if d.foe != NONE { 0 } else { V_EVENT | V_DEVICE | if sd.pierce { V_PIERCE } else { 0 } },
            stun: 0,
            life: sd.life,
            far: 0,
            pierced: [NONE; 6],
            inflict: f.inflict.0,
            inflict_x10: f.inflict.1, chain: 0, leech: (0, 0),
        };
        self.volleys.push(v);
        self.new_volleys.push(v);
        self.spawned.push(v.origin);
    }

    /// A hazard's pulse: players in it are hurt (past their Defence) and given `enemy`'s effect; monsters in it are
    /// healed (`heal_pct` of its power).
    fn hazard_pulse(&mut self, d: &Device, p: &Pulse) {
        let (pos, radius, town) = (d.pos, tenths(p.radius_x10 as i32), self.town);
        let dmg = (d.power as i64 * p.dmg_pct as i64 / 100) as i32;
        let mut near = [NONE; 64];
        let chars = &self.chars;
        self.char_grid.around(pos, radius, |id| {
            let c = &chars[id as usize];
            if c.online && c.alive() && !in_safe(town, c.pos) && c.pos.dist2(pos) <= sq(radius) {
                if let Some(free) = near.iter_mut().find(|n| **n == NONE) {
                    *free = id;
                }
            }
        });
        for &id in near.iter().filter(|&&n| n != NONE) {
            // The ground does not care for armour: a hazard's pulse goes past Defence.
            if dmg > 0 {
                self.armor_pierce = true;
                self.hurt_character(id, dmg);
                self.armor_pierce = false;
            }
            if p.enemy.0 != u8::MAX {
                self.afflict_character(id, p.enemy.0, p.enemy.1 as u32);
            }
        }
        if p.heal_pct > 0 {
            let (content, heal) = (self.content.clone(), (d.power as i64 * p.heal_pct as i64 / 100) as i32);
            for m in self.monsters.iter_mut().filter(|m| m.respawn_at == 0 && m.pos.dist2(pos) <= sq(radius)) {
                m.hp = (m.hp + heal).min(m.max_hp(&content));
            }
        }
    }

    fn device_pulse(&mut self, slot: usize, d: &Device, p: &Pulse) {
        if d.foe != NONE {
            return self.hazard_pulse(d, p);
        }
        let (pos, radius, tick) = (d.pos, tenths(p.radius_x10 as i32), self.tick);
        if p.heal_pct > 0 || p.ally.0 != u8::MAX || p.cleanse {
            let heal = (d.power as i64 * p.heal_pct as i64 / 100) as i32;
            let chars = &mut self.chars;
            let (owner, mut points) = (d.owner, 0);
            self.char_grid.around(pos, radius, |id| {
                let c = &mut chars[id as usize];
                if c.pos.dist2(pos) > sq(radius) {
                    return;
                }
                let other = (id != owner) as u32;
                if heal > 0 && !status::has(c.smask(), status::SICK) {
                    points += (c.soak(heal) as i64 * 100 * SUPPORT_HEAL as i64 / c.max_hp().max(1) as i64) as u32 * other;
                }
                if p.ally.0 != u8::MAX {
                    status::give(&mut c.status, p.ally.0, status::ticks(p.ally.1 as u32));
                    points += SUPPORT_BUFF * other;
                }
                if p.cleanse {
                    let mut cleared = false;
                    for s in 0..status::COUNT as u8 {
                        if !status::positive(s) {
                            cleared |= c.status[s as usize] > 0;
                            c.status[s as usize] = 0;
                        }
                    }
                    points += SUPPORT_BUFF * other * cleared as u32;
                }
            });
            self.support(owner, points);
            // The ring clients draw for a heal.
            self.new_volleys.push(Volley { origin: pos, start: tick, base: 0, spread: 0, count: 0, shot: 0, dmg: 0, owner: d.owner, hostile: false, live: 0, flags: V_EVENT | V_HEAL | V_DEVICE, stun: 0, life: 10, far: 0, pierced: [NONE; 6], inflict: u8::MAX, inflict_x10: 0, chain: 0, leech: (0, 0) });
        }
        if p.dmg_pct > 0 || p.enemy.0 != u8::MAX || p.enemy2.0 != u8::MAX || p.pull_x10 > 0 {
            let dmg = (d.power as i64 * p.dmg_pct as i64 / 100) as i32;
            let (content, mons) = (self.content.clone(), &self.monsters);
            let mut near = [NONE; 48];
            self.mon_grid.around(pos, radius + tiles(2), |id| {
                let m = &mons[id as usize];
                if m.respawn_at == 0 && m.pos.dist2(pos) <= sq(radius + content.monster(m.kind).radius()) {
                    if let Some(free) = near.iter_mut().find(|n| **n == NONE) {
                        *free = id;
                    }
                }
            });
            for &id in near.iter().filter(|&&n| n != NONE) {
                // Drawn in first (a singularity), so its damage lands where it pulled them.
                if p.pull_x10 > 0 && self.monsters[id as usize].respawn_at == 0 && !self.content.monster(self.monsters[id as usize].kind).boss {
                    self.pull_monster(id, pos, p.pull_x10 as Fx * ONE / 10);
                }
                // A spreading device (contagion) infects before it hurts, so what it kills
                // falls infected and passes it on; any other device hurts first, as always.
                let infect_first = d.gen > 0;
                if p.dmg_pct > 0 && !infect_first {
                    self.device_hurt(id, d, dmg);
                }
                let boss = self.content.monster(self.monsters[id as usize].kind).boss;
                for (k, (which, x10)) in [p.enemy, p.enemy2].into_iter().enumerate() {
                    if which != u8::MAX && self.monsters[id as usize].respawn_at == 0 && !(k == 0 && boss && p.spare_bosses) {
                        // A chain's poison goes only where the chain's limits let it.
                        if which == status::POISONED && d.chain != 0 && !self.chain_admit(slot, id) {
                            continue;
                        }
                        (self.dot_from, self.dot_gen, self.dot_chain) = ((dmg.max(1), d.owner), d.gen, if which == status::POISONED { d.chain } else { 0 });
                        self.inflict_monster(id, which, x10 as u32);
                        self.support(d.owner, SUPPORT_DEBUFF);
                    }
                }
                if p.dmg_pct > 0 && infect_first && self.monsters[id as usize].respawn_at == 0 {
                    self.device_hurt(id, d, dmg);
                }
            }
        }
    }

    /// Whether chain device `slot` may poison monster `id` now, and if so, count it: never one
    /// its chain has infected before, at most `targets` new ones a device (one device is one
    /// poisoned death) and `total` in the whole chain (0: no limit). An enemy the chain holds
    /// at this device's generation is kept poisoned while it stands in the pools, uncounted:
    /// a refresh, not a new infection, so it neither deepens nor renews the chain.
    pub(super) fn chain_admit(&mut self, slot: usize, id: u32) -> bool {
        let tick = self.tick;
        let d = self.devices[slot];
        let held = self.monsters.get(id as usize).is_some_and(|m| m.chain == d.chain && m.infect == d.gen);
        let Some(ch) = self.chains.get_mut(&d.chain) else { return false };
        if held && ch.members.contains(&id) {
            return true;
        }
        if ch.members.contains(&id) || ch.targets > 0 && d.infected >= ch.targets || ch.total > 0 && ch.infected >= ch.total {
            ch.refused += 1;
            return false;
        }
        ch.members.push(id);
        ch.infected += 1;
        ch.deepest = ch.deepest.max(d.gen);
        ch.last = tick;
        self.devices[slot].infected = d.infected.saturating_add(1);
        true
    }

    /// A new contagion chain for a kill by `owner` with `piece`'s proc: its id.
    pub(super) fn chain_start(&mut self, owner: u32, piece: DefId, p: &crate::set::Proc, power: i32) -> u32 {
        self.chain_next = self.chain_next.wrapping_add(1).max(1);
        while self.chains.contains_key(&self.chain_next) {
            self.chain_next = self.chain_next.wrapping_add(1).max(1);
        }
        let id = self.chain_next;
        let ch = Chain { owner, piece, base: power, depth: p.spreads, targets: p.chain_targets, total: p.chain_total, keep_pct: p.chain_keep_pct, started: self.tick, last: self.tick, ..Chain::default() };
        self.chains.insert(id, ch);
        id
    }

    /// Forget chains that have done nothing for `CHAIN_IDLE` (their poison long gone).
    pub(super) fn chains_step(&mut self) {
        let tick = self.tick;
        if tick % TICK_HZ == 0 && !self.chains.is_empty() {
            self.chains.retain(|_, ch| tick.saturating_sub(ch.last) < CHAIN_IDLE);
        }
    }

    /// A device's pulse hurting monster `id`: its owner's damage, marked as a device's.
    fn device_hurt(&mut self, id: u32, d: &Device, dmg: i32) {
        self.by_device = true;
        self.hurt_monster(id, d.owner, dmg.max(1), 0, false);
        self.by_device = false;
    }

    /// Draw monster `id` up to `by` toward `to` (never past it), a quarter tile at a time,
    /// stopping at a wall.
    pub(super) fn pull_monster(&mut self, id: u32, to: V2, by: Fx) {
        self.wake(id);
        let m = self.monsters[id as usize];
        let (aim, mut left) = (m.pos.angle_to(to), by);
        let mut at = m.pos;
        while left > 0 {
            let stride = left.min(ONE / 4);
            if at.dist2(to) <= sq(stride) {
                break;
            }
            let next = at.step(aim, stride as i64);
            if terrain::blocked(self.terrain.at(next)) {
                break;
            }
            (at, left) = (next, left - stride);
        }
        self.monsters[id as usize].pos = at;
    }

    /// The nearest living monster a device at `pos` can see within `range`; for a hazard
    /// (`foe`), the nearest player.
    fn device_target(&self, foe: bool, pos: V2, range: Fx) -> Option<V2> {
        let (mons, map) = (&self.monsters, &self.terrain);
        let mut best = (sq(range), None);
        if foe {
            let (chars, town) = (&self.chars, self.town);
            self.char_grid.around(pos, range, |id| {
                let c = &chars[id as usize];
                let d = c.pos.dist2(pos);
                if c.online && c.alive() && d < best.0 && !in_safe(town, c.pos) && !status::has(c.smask(), status::INVISIBLE) && map.line_open(pos, c.pos, 0, false) {
                    best = (d, Some(c.pos));
                }
            });
            return best.1;
        }
        self.mon_grid.around(pos, range, |id| {
            let m = &mons[id as usize];
            let d = m.pos.dist2(pos);
            if m.respawn_at == 0 && d < best.0 && !status::untouchable(status::mask(&m.status)) && map.line_open(pos, m.pos, 0, false) {
                best = (d, Some(m.pos));
            }
        });
        best.1
    }

    /// Once a tick, after the monsters have moved.
    pub(super) fn devices_step(&mut self) {
        self.taunts.clear();
        self.sealed.clear();
        self.targets = 0;
        self.foe_targets = 0;
        if self.devices.iter().all(|d| !d.live) {
            self.devices.clear();
            return;
        }
        let (content, tick, town) = (self.content.clone(), self.tick, self.town);
        let mut left: Vec<(Device, (u16, u8, u8, u16))> = Vec::new();
        for i in 0..self.devices.len() {
            let mut d = self.devices[i];
            if !d.live {
                continue;
            }
            let def = content.device(d.kind);
            let age = tick.wrapping_sub(d.born);
            let owner = self.chars.get(d.owner as usize).copied();
            // Whose it is decides whether it stays (the rule for swapping equipment, too).
            let master = self.monsters.get(d.foe as usize).copied();
            // An objective stands, fight or no fight, until a player sets it right or its
            // boss is gone; while it stands its boss is sealed.
            if d.foe != NONE && def.objective > 0 {
                // Residents do not press keys: one of them within `RESIDENT_REACH` for the
                // objective's seconds sets it right (`fire_cd` counts their ticks).
                let chars = &self.chars;
                let mut resident = false;
                self.char_grid.around(d.pos, RESIDENT_REACH, |id| {
                    let c = &chars[id as usize];
                    resident |= c.kind == Kind::Resident && c.online && c.alive() && c.pos.dist2(d.pos) <= sq(RESIDENT_REACH);
                });
                let worked = if resident { d.fire_cd + 1 } else { 0 };
                self.devices[i].fire_cd = worked;
                if master.is_some_and(|m| m.respawn_at == 0) && age < def.life as u32 && (worked as u32) < secs(def.objective as u32) {
                    self.sealed.push(d.foe);
                } else {
                    self.devices[i].live = false;
                }
                continue;
            }
            let kept = if d.foe != NONE {
                // A hazard lasts while its monster lives and the fight goes on.
                master.is_some_and(|m| m.respawn_at == 0 && m.target != NONE)
            } else {
                def.keeps
                || owner.is_some_and(|c| {
                    c.online && c.dead_until == 0 && !in_safe(town, c.pos) && c.pos.dist2(d.pos) <= sq(TETHER) && (d.gear == 0 || c.equip.iter().any(|&g| g != 0 && item::def_id(g) == d.gear))
                })
            };
            if !kept || (def.hp > 0 && d.hp <= 0) {
                self.devices[i].live = false;
                continue;
            }
            if d.flying(def, tick) {
                let t = (age + 1) as i64;
                d.pos = V2::new(d.from.x + ((d.to.x - d.from.x) as i64 * t / def.flight as i64) as Fx, d.from.y + ((d.to.y - d.from.y) as i64 * t / def.flight as i64) as Fx);
                self.devices[i] = d;
                continue;
            }
            let mut off = age >= def.life as u32;
            let set_off = off && def.fuse;
            let mut sprung = false;
            if let (Some((_, r)), true) = (def.trigger, !off && d.armed(def, tick)) {
                sprung = self.device_target(d.foe != NONE, d.pos, tenths(r as i32)).is_some();
                off |= sprung;
            }
            if sprung || set_off {
                if let Some(b) = def.burst {
                    let aim = self.device_target(d.foe != NONE, d.pos, tiles(8)).map_or(0, |p| d.pos.angle_to(p));
                    self.device_volley(&d, &b, aim);
                }
                // A trap with no burst springs its pulse, once.
                if let (Some(p), true) = (def.pulse, def.trigger.is_some() || def.burst.is_none()) {
                    self.device_pulse(i, &d, &p);
                }
                left.extend(def.leaves.map(|l| (d, l)));
            }
            if off {
                self.devices[i].live = false;
                continue;
            }
            if def.motion == SEEK {
                // Turn toward the nearest enemy in sight, no faster than the row allows, and fly.
                if let Some(p) = self.device_target(d.foe != NONE, d.pos, tenths(def.seek.2 as i32)) {
                    let (want, max) = (d.pos.angle_to(p), (def.seek.1 as u32 * 65536 / 360 / TICK_HZ) as i32);
                    let diff = want.wrapping_sub(d.heading) as i16 as i32;
                    d.heading = d.heading.wrapping_add(diff.clamp(-max, max) as i16 as u16);
                }
                let next = d.pos.step(d.heading, (tenths(def.seek.0 as i32) / TICK_HZ as Fx) as i64);
                if terrain::blocked(self.terrain.at(next)) {
                    self.devices[i].live = false;
                    continue;
                }
                d.pos = next;
            }
            // A follower keeps by whoever it belongs to.
            if let (FOLLOW, Some((at, speed))) = (def.motion, master.filter(|_| d.foe != NONE).map(|m| (m.pos, MON_SPEED * 2)).or(owner.map(|c| (c.pos, c.speed().max(MON_SPEED))))) {
                let far = d.pos.dist2(at);
                if far > sq(FOLLOW_SNAP) || !self.terrain.line_open(d.pos, at, 0, true) && far > sq(tiles(4)) {
                    d.pos = at;
                } else if far > sq(tenths(def.follow_x10 as i32)) {
                    d.pos = move_step(d.pos, Some(d.pos.angle_to(at)), speed * 11 / 10, &self.terrain);
                }
            }
            // A trap's pulse waits for the trap; any other pulse beats on its own clock, the first
            // beat the tick after it is placed.
            if let (Some(p), None) = (def.pulse, def.trigger) {
                let wait = def.flight as u32 + def.delay as u32;
                if age > wait && (age - wait - 1) % p.period as u32 == 0 {
                    self.device_pulse(i, &d, &p);
                }
            }
            if let Some(f) = def.fire {
                if d.fire_cd > 0 {
                    d.fire_cd -= 1;
                } else if let Some(p) = self.device_target(d.foe != NONE, d.pos, tenths(f.range_x10 as i32)) {
                    self.device_volley(&d, &f, d.pos.angle_to(p));
                    d.fire_cd = f.period;
                }
            }
            // `hp` may have changed under it (nothing here hurts a device, but keep what did).
            d.hp = self.devices[i].hp;
            d.struck = self.devices[i].struck;
            d.infected = self.devices[i].infected;
            self.devices[i] = d;
            if def.taunt && d.foe == NONE {
                self.taunts.push(d.pos);
            }
            self.targets += (def.hp > 0 && d.foe == NONE) as u32;
            self.foe_targets += (def.hp > 0 && d.foe != NONE) as u32;
        }
        // What went off leaves its own behind: evenly round it, the first toward where it flew.
        for (d, (kind, count, scatter, pct)) in left {
            for k in 0..count as u32 {
                let at = d.pos.step(d.heading.wrapping_add((k * 65536 / count as u32) as u16), tenths(scatter as i32) as i64);
                if let Some(slot) = self.deploy_from(d.owner, kind, d.pos, at, d.power * pct as i32 / 100, d.gear) {
                    self.devices[slot as usize].foe = d.foe;
                }
            }
        }
    }
}
