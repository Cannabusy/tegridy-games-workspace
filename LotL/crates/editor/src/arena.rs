//! The arena: a private world running the real simulation, for trying enemies out.
//!
//! It is the same kernel the server runs, stepped here with no network in between, so what a
//! boss does in the arena is exactly what it will do in the game. You fight in it yourself
//! (WASD, mouse, Space), spawn whatever is selected, pause, step a tick at a time, change
//! speed, and force a boss into a phase. Edits to the content take effect on the next tick.

use lw_draw::atlas::{At, Atlas};
use lw_draw::gfx::{Canvas, Look};
use lw_draw::paint::Shots;
use lw_draw::Fonts;
use lw_kernel::class::{class, ring_spread};
use lw_kernel::config::{tier_level, WorldConfig};
use lw_kernel::content::{Content, ATTACK, DIE};
use lw_kernel::fx::*;
use lw_kernel::world::{Input, Kind, Volley, World, NONE};
use std::sync::Arc;

use crate::kit::*;

pub const SPEEDS: [(f64, &str); 5] = [(0.25, "0.25x"), (0.5, "0.5x"), (1.0, "1x"), (2.0, "2x"), (4.0, "4x")];

/// What the person at the keyboard is asking their test character to do.
#[derive(Default, Clone, Copy)]
pub struct Controls {
    pub mv: Option<u16>,
    pub aim: u16,
    pub fire: bool,
    pub ability: bool,
    pub reach: u8,
}

/// What the editor remembers about a monster between ticks, to animate it.
#[derive(Clone, Copy)]
struct Seen {
    pos: V2,
    heading: u16,
    moving: bool,
    volleys: u32,
    attacked: u32,
    alive: bool,
}

struct Corpse {
    pos: V2,
    skin: usize,
    heading: u16,
    at: f64,
}

pub struct Arena {
    pub world: World,
    pub player: u32,
    /// Monsters the world came with (asleep in its instance slots). Spawned ones follow.
    base: usize,
    pub paused: bool,
    pub speed: usize,
    pub tier: u8,
    pub god: bool,
    pub sizes: bool,
    pub class: u8,
    acc: f64,
    seen: Vec<Option<Seen>>,
    corpses: Vec<Corpse>,
    player_was: V2,
    player_moving: bool,
    player_heading: u16,
    player_shots: u32,
    player_shot_at: u32,
    /// Damage the test character has taken, and how many hits, since the last reset.
    pub taken: i64,
    pub hits: u32,
    pub kills: u32,
    pub since: u32,
    /// Fire the selected shot from the middle, to look at it (the Shots tab).
    pub emitter: Option<u16>,
}

fn tiles_f(v: Fx) -> f32 {
    v as f32 / ONE as f32
}

fn angle_of(dy: f32, dx: f32) -> u16 {
    (dy.atan2(dx) / std::f32::consts::TAU * 65536.0) as i32 as u16
}

impl Arena {
    pub fn new(content: Arc<Content>, class_id: u8, tier: u8) -> Arena {
        let mut world = World::new(WorldConfig { seed: 7, seats: 0, side_tiles: 160, camps: 0 }, content);
        // Nothing but what is spawned: no standing portals.
        world.sites.clear();
        let player = world.add_character(Kind::Visitor, 1, class_id);
        world.set_online(player, true);
        let base = world.monsters.len();
        let mut arena = Arena {
            world,
            player,
            base,
            paused: false,
            speed: 2,
            tier,
            god: true,
            sizes: false,
            class: class_id,
            acc: 0.0,
            seen: Vec::new(),
            corpses: Vec::new(),
            player_was: V2::new(0, 0),
            player_moving: false,
            player_heading: 16384,
            player_shots: 0,
            player_shot_at: 0,
            taken: 0,
            hits: 0,
            kills: 0,
            since: 0,
            emitter: None,
        };
        arena.reset_player();
        arena
    }

    pub fn centre(&self) -> V2 {
        self.world.terrain.realm()
    }

    /// Put the test character back, healed and geared for the arena's tier.
    pub fn reset_player(&mut self) {
        self.world.grant_maturity(self.player, tier_level(self.tier) + 2, self.tier);
        let home = V2::new(self.centre().x, self.centre().y + tiles(6));
        let c = &mut self.world.chars[self.player as usize];
        (c.pos, c.dead_until) = (home, 0);
        (c.hp, c.mp) = (c.max_hp(), c.max_mp());
        (self.taken, self.hits, self.kills, self.since) = (0, 0, 0, self.world.tick);
        self.player_was = home;
    }

    pub fn spawn(&mut self, kind: u16, at: V2) {
        if (kind as usize) < self.world.content.monsters.len() {
            self.world.spawn_monster(kind, self.tier, at);
        }
    }

    /// Remove everything spawned, and every bullet.
    pub fn clear(&mut self) {
        self.world.monsters.truncate(self.base);
        self.world.volleys.clear();
        self.seen.clear();
        self.corpses.clear();
        for c in &mut self.world.chars {
            c.input = Input::default();
        }
    }

    /// Clear, reset, and spawn one of `kind` in front of the test character.
    pub fn fight(&mut self, kind: u16) {
        self.clear();
        self.reset_player();
        self.spawn(kind, V2::new(self.centre().x, self.centre().y - tiles(3)));
    }

    /// The content changed. Monsters of a kind that no longer exists are removed.
    pub fn set_content(&mut self, content: Arc<Content>) {
        let kinds = content.monsters.len();
        self.world.content = content;
        if self.world.monsters[self.base..].iter().any(|m| m.kind as usize >= kinds) {
            self.clear();
        }
        let content = self.world.content.clone();
        for m in &mut self.world.monsters[self.base..] {
            let max = m.max_hp(&content);
            m.hp = m.hp.min(max);
            m.phase = m.phase.min(content.monster(m.kind).phases.len() as u8 - 1);
        }
    }

    /// Put every spawned monster of `kind` at the start of one of its phases.
    pub fn force_phase(&mut self, kind: u16, phase: usize) {
        let content = self.world.content.clone();
        let Some(below) = content.monster(kind).phases.get(phase).map(|p| p.below_pct as i64) else { return };
        for m in self.world.monsters[self.base..].iter_mut().filter(|m| m.kind == kind && m.respawn_at == 0) {
            m.hp = ((m.max_hp(&content) as i64 * below / 100) as i32).max(1);
        }
    }

    pub fn alive(&self) -> usize {
        self.world.monsters[self.base..].iter().filter(|m| m.respawn_at == 0).count()
    }

    pub fn bullets(&self) -> u32 {
        self.world.volleys.iter().filter(|v| v.hostile).map(|v| v.live.count_ones()).sum()
    }

    fn tick(&mut self, controls: &Controls, now: f64) {
        let content = self.world.content.clone();
        let p = self.player as usize;
        self.world.set_input(self.player, Input { mv: controls.mv, aim: controls.aim, fire: controls.fire, ability: controls.ability, reach: controls.reach });
        if let Some(shot) = self.emitter.filter(|_| self.world.tick % 24 == 0) {
            // A fan of five toward the test character, harmless, to show how the shot flies.
            let origin = self.centre();
            let pierce = content.shot(shot).pierce as u8;
            let v = Volley { origin, start: self.world.tick, base: origin.angle_to(self.world.chars[p].pos), spread: ring_spread(5, 2200), count: 5, shot, dmg: 0, owner: NONE, hostile: true, live: 31, flags: pierce, stun: 0, life: content.shot(shot).life, far: 0, pierced: [NONE; 6], inflict: u8::MAX, inflict_x10: 0, chain: 0, leech: (0, 0) };
            self.world.volleys.push(v);
        }
        let before = self.world.chars[p];
        self.world.step();
        let c = &mut self.world.chars[p];
        if c.hp < before.hp && c.dead_until == 0 || c.dead_until != 0 && before.dead_until == 0 {
            self.taken += (before.hp - c.hp.max(0)) as i64;
            self.hits += 1;
        }
        if self.god {
            (c.hp, c.mp, c.dead_until) = (c.max_hp(), c.max_mp().max(c.mp), 0);
            if before.dead_until == 0 {
                c.pos = if c.pos.dist2(before.pos) > sq(tiles(3)) { before.pos } else { c.pos };
            }
        }
        self.player_moving = c.pos != self.player_was;
        if self.player_moving {
            self.player_heading = self.player_was.angle_to(c.pos);
        }
        self.player_was = c.pos;
        if c.shots != self.player_shots {
            (self.player_shots, self.player_shot_at) = (c.shots, self.world.tick);
        }
        // Follow each spawned monster: which way it moves, when it attacks, when it falls.
        let tick = self.world.tick;
        self.seen.resize(self.world.monsters.len() - self.base, None);
        for (i, m) in self.world.monsters[self.base..].iter().enumerate() {
            let s = self.seen[i].get_or_insert(Seen { pos: m.pos, heading: 16384, moving: false, volleys: m.volleys, attacked: 0, alive: m.respawn_at == 0 });
            s.moving = m.pos != s.pos;
            if s.moving {
                s.heading = s.pos.angle_to(m.pos);
            }
            if m.volleys != s.volleys {
                (s.volleys, s.attacked) = (m.volleys, tick);
            }
            if s.alive && m.respawn_at != 0 {
                self.kills += 1;
                self.corpses.push(Corpse { pos: m.pos, skin: content.monster(m.kind).skin as usize, heading: s.heading, at: now });
            }
            (s.pos, s.alive) = (m.pos, m.respawn_at == 0);
        }
    }

    /// Advance by `dt` seconds of real time at the chosen speed. `step` runs exactly one tick
    /// even when paused.
    pub fn advance(&mut self, dt: f64, step: bool, controls: &Controls, now: f64) {
        if step {
            self.tick(controls, now);
        }
        if !self.paused {
            self.acc += dt * 30.0 * SPEEDS[self.speed].0;
            let mut budget = 12;
            while self.acc >= 1.0 && budget > 0 {
                self.tick(controls, now);
                self.acc -= 1.0;
                budget -= 1;
            }
            self.acc = self.acc.min(2.0);
        }
        self.corpses.retain(|c| now - c.at < 2.5);
    }

    /// Screen point to a place in the world, for a view of `rect` centred on the player.
    pub fn at_screen(&self, rect: (i32, i32, i32, i32), tile: f32, mx: i32, my: i32) -> V2 {
        let me = self.world.chars[self.player as usize].pos;
        let (cx, cy) = (rect.0 + rect.2 / 2, rect.1 + rect.3 / 2);
        V2::new(me.x + ((mx - cx) as f32 / tile * ONE as f32) as Fx, me.y + ((my - cy) as f32 / tile * ONE as f32) as Fx)
    }

    /// Draw the arena into `rect` = (x, y, w, h), centred on the test character.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, c: &mut Canvas, fonts: &Fonts, atlas: &Atlas, shots: &Shots, rect: (i32, i32, i32, i32), selected: Option<u16>, now: f64) {
        let content = &self.world.content;
        let (rx, ry, rw, rh) = rect;
        let tile = atlas.tile_px() as f32;
        let me = self.world.chars[self.player as usize];
        let (cam_x, cam_y) = (tiles_f(me.pos.x), tiles_f(me.pos.y));
        let at = |p: V2| ((rx + rw / 2) as f32 + (tiles_f(p.x) - cam_x) * tile, (ry + rh / 2) as f32 + (tiles_f(p.y) - cam_y) * tile);

        // The floor: a tile grid, heavier every five, so distances can be read off.
        c.fill(rx, ry, rw, rh, 0x141C19);
        let (first_x, first_y) = ((cam_x - rw as f32 / 2.0 / tile).floor() as i32, (cam_y - rh as f32 / 2.0 / tile).floor() as i32);
        for gx in first_x..first_x + (rw as f32 / tile) as i32 + 2 {
            let sx = (rx + rw / 2) as f32 + (gx as f32 - cam_x) * tile;
            c.fill(sx as i32, ry, 1, rh, if gx % 5 == 0 { 0x2A3833 } else { 0x1B2622 });
        }
        for gy in first_y..first_y + (rh as f32 / tile) as i32 + 2 {
            let sy = (ry + rh / 2) as f32 + (gy as f32 - cam_y) * tile;
            c.fill(rx, sy as i32, rw, 1, if gy % 5 == 0 { 0x2A3833 } else { 0x1B2622 });
        }
        let (ox, oy) = at(self.centre());
        c.ring(ox, oy, 0.3 * tile, 2.0, 0x3A4D46, 256);

        // How far the selected kind notices a player, around each one of it.
        for m in self.world.monsters[self.base..].iter().filter(|m| m.respawn_at == 0 && Some(m.kind) == selected) {
            let (sx, sy) = at(m.home);
            c.ring(sx, sy, content.monster(m.kind).aggro as f32 * tile, 1.5, RESIN, 40);
        }

        enum Draw {
            Monster(usize),
            Corpse(usize),
            Player,
        }
        let mut order: Vec<(f32, f32, Draw)> = Vec::new();
        for (i, m) in self.world.monsters[self.base..].iter().enumerate().filter(|(_, m)| m.respawn_at == 0) {
            let (sx, sy) = at(m.pos);
            order.push((sx, sy, Draw::Monster(i)));
        }
        for (i, corpse) in self.corpses.iter().enumerate() {
            let (sx, sy) = at(corpse.pos);
            order.push((sx, sy - 1.0, Draw::Corpse(i)));
        }
        if me.dead_until == 0 {
            let (sx, sy) = at(me.pos);
            order.push((sx, sy, Draw::Player));
        }
        order.sort_by(|a, b| a.1.total_cmp(&b.1));
        let tick = self.world.tick;
        for (fx, fy, what) in &order {
            let (sx, sy) = (fx.round() as i32, fy.round() as i32);
            match *what {
                Draw::Monster(i) => {
                    let m = &self.world.monsters[self.base + i];
                    let def = content.monster(m.kind);
                    let skin = def.skin as usize;
                    let seen = self.seen.get(i).copied().flatten().unwrap_or(Seen { pos: m.pos, heading: 16384, moving: false, volleys: 0, attacked: 0, alive: true });
                    let stunned = tick < m.stun_until;
                    let swing = (tick.saturating_sub(seen.attacked)) as f32 / (atlas.seconds(skin, ATTACK) * 30.0).max(1.0);
                    let swinging = seen.attacked > 0 && swing < 1.0;
                    let aiming = (m.target != NONE).then(|| m.pos.angle_to(self.world.chars[m.target as usize].pos));
                    let p = atlas.pose(skin, seen.moving && !stunned, seen.heading, aiming, swinging.then_some(swing), None, now + i as f64 * 0.37, 0);
                    let bob_tiles = content.skins.get(skin).map_or(0.0, |k| k.bob_x100 as f32 / 100.0);
                    let bob = if stunned { 0.0 } else { (now * 3.0 + i as f64).sin() as f32 * bob_tiles * tile };
                    let reach = def.radius_x10 as f32 / 10.0 * tile;
                    c.disc(sx as f32, sy as f32, reach * 0.9, 0x000000, 50);
                    let top = sy - atlas.draw(c, skin, p.role, p.turn, p.at, sx, sy + bob as i32, &Look::PLAIN) - 10;
                    if self.sizes {
                        c.ring(sx as f32, sy as f32, reach, 1.5, EMBER, 220);
                    }
                    let max = m.max_hp(content).max(1);
                    if !def.boss {
                        let w = (reach * 1.8) as i32;
                        c.fill(sx - w / 2 - 1, top - 1, w + 2, 6, 0x05080C);
                        c.fill(sx - w / 2, top, w * m.hp.max(0) / max, 4, 0xE0483C);
                    }
                    let label = if def.phases.len() > 1 { format!("{}  phase {}", def.name, m.phase + 1) } else { def.name.clone() };
                    c.label(&fonts.small, sx - fonts.small.width(&label) / 2, (top - fonts.small.line - 1).max(ry + 100), &label, if stunned { RESIN } else { FROST });
                }
                Draw::Corpse(i) => {
                    let corpse = &self.corpses[i];
                    let age = now - corpse.at;
                    let fade = ((2.5 - age as f32) / 1.0).clamp(0.0, 1.0);
                    atlas.draw(c, corpse.skin, DIE, corpse.heading, At::Time(age), sx, sy, &Look { alpha: (fade * 256.0) as u32, ..Look::PLAIN });
                }
                Draw::Player => {
                    let skin = content.class_skins[self.class as usize % lw_shared::class::CLASS_COUNT] as usize;
                    let swing = (tick.saturating_sub(self.player_shot_at)) as f32 / me.fire_period().max(1) as f32 * 256.0 / 256.0;
                    let swinging = self.player_shot_at > 0 && tick - self.player_shot_at < 15;
                    let p = atlas.pose(skin, self.player_moving, self.player_heading, swinging.then_some(me.input.aim), (swinging && swing < 1.0).then_some(swing), None, now, 0);
                    c.ring(sx as f32, sy as f32, 0.42 * tile, 2.0, ACCENT, 150);
                    atlas.draw(c, skin, p.role, p.turn, p.at, sx, sy, &Look::PLAIN);
                    if self.sizes {
                        c.ring(sx as f32, sy as f32, 0.4 * tile, 1.5, LEAF, 220);
                    }
                }
            }
        }

        // Bullets, straight from the world's volleys: where the simulation says they are.
        for v in &self.world.volleys {
            let d = content.shot(v.shot);
            let age = tick.saturating_sub(v.start);
            for i in 0..v.count.min(64) {
                if v.live & 1 << i == 0 {
                    continue;
                }
                let (pos, next) = (v.bullet_at(content, i, age), v.bullet_at(content, i, age + 1));
                let (sx, sy) = at(pos);
                if sx < rx as f32 - 40.0 || sy < ry as f32 - 40.0 || sx > (rx + rw) as f32 + 40.0 || sy > (ry + rh) as f32 + 40.0 {
                    continue;
                }
                let turn = if d.spin { ((now * 2.2).fract() * 65536.0) as u16 } else if pos == next { v.angle(i) } else { pos.angle_to(next) };
                shots.draw(c, content, v.shot, v.hostile, turn, age as f32 / 30.0, sx as i32, sy as i32, &Look::PLAIN);
                if self.sizes {
                    c.ring(sx, sy, tiles_f(d.radius()) * tile, 1.0, 0xFFFFFF, 200);
                }
            }
        }

        // A boss in the arena shows its health across the top, with a mark where each phase starts.
        let boss = self.world.monsters[self.base..].iter().find(|m| m.respawn_at == 0 && content.monster(m.kind).boss);
        if let Some(m) = boss {
            let def = content.monster(m.kind);
            let (bw, bx, by) = ((rw - 240).clamp(200, 520), rx + rw / 2, ry + 52);
            let max = m.max_hp(content).max(1);
            c.shade(bx - bw / 2 - 10, by - 6, bw + 20, 46, 0x05080C, 190);
            c.text(&fonts.body, bx - bw / 2, by - 4, &def.name, FROST);
            let tag = format!("Phase {} of {}   {} / {}", m.phase + 1, def.phases.len(), m.hp.max(0), max);
            c.text(&fonts.small, bx + bw / 2 - fonts.small.width(&tag), by, &tag, RESIN);
            c.fill(bx - bw / 2, by + 24, bw, 10, 0x2A1414);
            c.fill(bx - bw / 2, by + 24, (bw as i64 * m.hp.max(0) as i64 / max as i64) as i32, 10, 0xE0483C);
            for p in def.phases.iter().skip(1) {
                c.fill(bx - bw / 2 + bw * p.below_pct as i32 / 100, by + 22, 2, 14, FROST);
            }
        }

        // The test character's state, and what the fight has cost so far.
        let secs = (tick - self.since) as f32 / 30.0;
        let line = format!(
            "{} Lv {}   hp {} / {}   mp {}      hit {} times for {}  ({:.1} a second)   kills {}      {} enemies   {} bullets   tick {}",
            class(self.class).name, me.level, me.hp.max(0), me.max_hp(), me.mp, self.hits, self.taken, self.taken as f32 / secs.max(1.0), self.kills, self.alive(), self.bullets(), tick
        );
        c.shade(rx, ry + rh - 26, rw, 26, 0x05080C, 200);
        c.text(&fonts.small, rx + 12, ry + rh - 22, &line, SOFT);
        if me.dead_until != 0 {
            c.label(&fonts.title, rx + (rw - fonts.title.width("DOWN")) / 2, ry + rh / 2 - 40, "DOWN", EMBER);
        }
    }

    /// Turn keys and mouse into controls for the test character.
    pub fn controls(&self, ev: &lw_draw::platform::Events, rect: (i32, i32, i32, i32), tile: f32, active: bool) -> Controls {
        if !active {
            return Controls::default();
        }
        let (dx, dy) = (ev.down(b'D') as i32 - ev.down(b'A') as i32, ev.down(b'S') as i32 - ev.down(b'W') as i32);
        let (cx, cy) = (rect.0 + rect.2 / 2, rect.1 + rect.3 / 2);
        let (ax, ay) = ((ev.mouse.0 - cx) as f32, (ev.mouse.1 - cy) as f32);
        Controls {
            mv: (dx != 0 || dy != 0).then(|| angle_of(dy as f32, dx as f32)),
            aim: angle_of(ay, ax),
            fire: ev.lmb,
            ability: ev.down(lw_draw::platform::KEY_SPACE),
            reach: ((ax.hypot(ay) / tile * 4.0) as i32).clamp(0, 255) as u8,
        }
    }
}
