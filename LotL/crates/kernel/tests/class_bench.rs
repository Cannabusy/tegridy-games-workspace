//! Measured class benchmarks (Austin's Protocol 107 directive, section 7 "Measurement").
//!
//! Every number this file writes comes from the deterministic kernel running the game's own
//! combat, status, device, loot and ledger code, seeded, with a scripted controller standing in
//! for a player. Nothing here is a formula standing in for play, and nothing is extrapolated:
//! what could not be measured is listed in `notes.md` beside the CSVs, not estimated.
//!
//! The scripted controller (`control`) is a fixed policy, not optimal play: it aims at the
//! nearest enemy it can hurt, holds fire, keeps a fixed share of its weapon's reach (backing
//! off and closing in to hold it, and circling in fights that can kill it), casts its ability
//! whenever it is ready and useful (damage, crowd control, a heal when someone is below 80%
//! health, a buff or form that is not already on), and drinks a health potion below 35% health
//! in the fights that allow potions. docs/class-benchmarks.md describes it and the matrix.
//!
//! The fast tests pin the harness; the `#[ignore]` ones are the measurement runs and write CSV
//! files to `LOTL_BENCH_OUT` (default `target/class-bench` in the workspace).

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::harness::Harness;
use lw_kernel::item::{self, Gear};
use lw_kernel::monster::Move;
use lw_kernel::status;
use lw_kernel::world::{Command, Kind, World};
use std::sync::Arc;

mod bench_dodge;
use bench_dodge::{angle_gap, dodge, tracks, Skill, HUMANLIKE};

// ---- Output ----------------------------------------------------------------------------------

fn out_dir() -> std::path::PathBuf {
    let dir = std::env::var("LOTL_BENCH_OUT").map(std::path::PathBuf::from).unwrap_or_else(|_| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/class-bench"));
    std::fs::create_dir_all(&dir).expect("create the output folder");
    dir
}

fn write_csv(name: &str, header: &str, rows: &[String]) {
    let path = out_dir().join(name);
    let mut s = String::from(header);
    s.push('\n');
    for r in rows {
        s.push_str(r);
        s.push('\n');
    }
    std::fs::write(&path, s).expect("write a CSV");
    println!("wrote {} ({} rows)", path.display(), rows.len());
}

/// A CSV field: quoted when it holds a comma or a quote.
fn q(s: &str) -> String {
    if s.contains(',') || s.contains('"') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

const ROW_HEADER: &str = "class_id,class,gear_stage,tier,build,level,elixirs,kit,loadout,seed,metric,value,units,measurement,notes";

fn measured(seed: u64) -> String {
    format!("measured (kernel simulation, scripted controller, seed {seed})")
}

// ---- Content, arena ----------------------------------------------------------------------------

/// The shipped pack plus one row of our own: a training dummy (a shipped enemy's row with its
/// attacks taken away, standing still, immune to nothing). It never fights back, so damage,
/// crowd control and healing can be counted on it alone. Nothing else in the pack is touched.
fn bench_content() -> (Arc<Content>, u16) {
    let mut content = Content::shipped();
    let base = content.monsters.iter().position(|m| m.id == "grey-wolf").expect("grey-wolf row");
    let mut d = content.monsters[base].clone();
    d.id = "bench-dummy".into();
    d.name = "Training Dummy".into();
    d.immune = 0;
    d.phases.truncate(1);
    d.phases[0].attacks.clear();
    d.phases[0].movement = Move::Still;
    d.phases[0].immune = 0;
    (d.enrage, d.stagger) = (None, None);
    content.monsters.push(d);
    content.link().expect("link the pack");
    let kind = content.monsters.len() as u16 - 1;
    (Arc::new(content), kind)
}

/// A realm world with nobody in it but whoever we add, and no monster but those we spawn: the
/// realm's own monsters are put away for good (they never respawn).
fn arena(content: &Arc<Content>, seed: u64) -> World {
    let mut w = World::new(WorldConfig::for_seats(seed, 16), content.clone());
    w.sites.clear();
    for m in w.monsters.iter_mut() {
        (m.hp, m.respawn_at) = (0, u32::MAX);
    }
    w
}

/// Put away any monster that came up near `at` and is not one of `keep` or theirs (a world
/// event, a roamer): the fight stays the one we set.
fn quiet(w: &mut World, at: V2, keep: &[usize]) {
    let r = sq(tiles(40));
    for i in 0..w.monsters.len() {
        let m = &w.monsters[i];
        if m.respawn_at == 0 && !keep.contains(&i) && !keep.contains(&(m.master as usize)) && m.pos.dist2(at) < r {
            (w.monsters[i].hp, w.monsters[i].respawn_at) = (0, u32::MAX);
        }
    }
}

fn enemy(content: &Content, id: &str) -> u16 {
    content.monsters.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("enemy {id}")) as u16
}

/// Spawn `kind` at `at` going by `danger` (tier `tier`), at full health.
fn spawn(w: &mut World, kind: u16, tier: u8, danger: u8, at: V2) -> usize {
    let m = w.spawn_monster(kind, tier.clamp(1, MAX_TIER), at) as usize;
    w.monsters[m].danger = danger.clamp(1, MAX_TIER);
    let content = w.content.clone();
    w.monsters[m].hp = w.monsters[m].max_hp(&content);
    m
}

/// A training dummy that does not die: health far above anything dealt in a tick, topped up
/// after every tick by `refill`.
fn dummy(w: &mut World, kind: u16, danger: u8, at: V2) -> usize {
    let m = spawn(w, kind, danger, danger, at);
    w.monsters[m].hp_pct = 65_000;
    let content = w.content.clone();
    w.monsters[m].hp = w.monsters[m].max_hp(&content);
    m
}

/// Damage taken by `ms` since the last refill; then back to full and standing.
fn refill(w: &mut World, ms: &[usize], at: &[V2]) -> i64 {
    let content = w.content.clone();
    let mut done = 0;
    for (k, &m) in ms.iter().enumerate() {
        let max = w.monsters[m].max_hp(&content);
        done += (max - w.monsters[m].hp) as i64;
        let mm = &mut w.monsters[m];
        (mm.hp, mm.respawn_at, mm.pos) = (max, 0, at[k]);
    }
    done
}

// ---- Loadouts -----------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    Early,
    Mid,
    End,
}

impl Stage {
    const ALL: [Stage; 3] = [Stage::Early, Stage::Mid, Stage::End];
    fn name(self) -> &'static str {
        match self {
            Stage::Early => "early",
            Stage::Mid => "mid",
            Stage::End => "end",
        }
    }
    /// The gear tier: early T2, mid T5, end T10 (the top tier).
    fn tier(self) -> u8 {
        match self {
            Stage::Early => 2,
            Stage::Mid => 5,
            Stage::End => item::MAX_TIER,
        }
    }
    /// The level a character first wears it at (the min build).
    fn level(self) -> u16 {
        match self {
            Stage::Early => 5,
            Stage::Mid => 12,
            Stage::End => MAX_LEVEL,
        }
    }
    /// The danger of the dummies and the enemy pack for this stage.
    fn danger(self) -> u8 {
        match self {
            Stage::Early => 2,
            Stage::Mid => 6,
            Stage::End => 14,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Build {
    Min,
    Mid,
    Max,
}

impl Build {
    fn name(self) -> &'static str {
        match self {
            Build::Min => "min",
            Build::Mid => "mid",
            Build::Max => "max",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kit {
    Tiered,
    /// The class's own four-piece set (Untiered set pieces).
    Set,
    /// Untiered weapon, ability and armour of the class's own families; tiered ring.
    Ut,
}

impl Kit {
    fn name(self) -> &'static str {
        match self {
            Kit::Tiered => "tiered",
            Kit::Set => "class set",
            Kit::Ut => "untiered",
        }
    }
}

#[derive(Clone)]
struct Loadout {
    class: u8,
    stage: Stage,
    build: Build,
    kit: Kit,
    equip: [Gear; 4],
    level: u16,
    elixirs: Elixirs,
    names: String,
}

impl Loadout {
    fn new(content: &Content, class: u8, stage: Stage, build: Build, kit: Kit) -> Option<Loadout> {
        let t = stage.tier();
        let mut equip = [item::weapon(class, t), item::ability(class, t), item::armor(class, t), item::ring(HP as u8, (t / 2).min(item::RING_MAX_TIER))];
        match kit {
            Kit::Tiered => {}
            Kit::Set => {
                let own = content.sets.iter().find(|s| s.pieces.len() == 4 && s.pieces.iter().all(|&d| item::item(item::def_gear(d)).is_some_and(|it| it.untiered() && it.fits(class, it.slot))))?;
                for &d in &own.pieces {
                    let it = item::item(item::def_gear(d))?;
                    equip[it.slot as usize] = it.gear();
                }
            }
            Kit::Ut => {
                let fam = [item::WEAPON_FAMILY[class as usize], item::ABILITY_FAMILY[class as usize], item::ARMOR_FAMILY[class as usize]];
                let mut any = false;
                for (slot, f) in [(item::WEAPON, fam[0]), (item::ABILITY, fam[1]), (item::ARMOR, fam[2])] {
                    if let Some(g) = item::ut(slot, f, 0).filter(|&g| item::item(g).is_some_and(|it| it.fits(class, slot) || (slot == item::WEAPON && item::wields(class, it.kind)))) {
                        equip[slot as usize] = g;
                        any = true;
                    }
                }
                if !any {
                    return None;
                }
            }
        }
        let level = match build {
            Build::Min => stage.level(),
            Build::Mid => (stage.level() + MAX_LEVEL) / 2,
            Build::Max => MAX_LEVEL,
        };
        let elixirs = std::array::from_fn(|k| match build {
            Build::Min => 0,
            Build::Mid => elixir_cap(class, k) / 2,
            Build::Max => elixir_cap(class, k),
        });
        let names = equip.iter().map(|&g| item::item(g).map_or("-".to_string(), |i| i.name())).collect::<Vec<_>>().join(" / ");
        Some(Loadout { class, stage, build, kit, equip, level, elixirs, names })
    }

    fn row(&self, seed: u64, metric: &str, value: f64, units: &str, notes: &str) -> String {
        self.row_as(&seed.to_string(), &measured(seed), metric, value, units, notes)
    }

    /// A row with its own seed label and measurement wording (several seeds, another policy).
    fn row_as(&self, seed: &str, how: &str, metric: &str, value: f64, units: &str, notes: &str) -> String {
        format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            self.class,
            q(class(self.class).name),
            self.stage.name(),
            self.stage.tier(),
            self.build.name(),
            self.level,
            elixirs_drunk(&self.elixirs),
            q(self.kit.name()),
            q(&self.names),
            seed,
            metric,
            fmt(value),
            q(units),
            q(how),
            q(notes)
        )
    }
}

fn fmt(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{v:.3}")
    }
}

/// The benchmark matrix: every class at every gear stage with the mid build; at end gear the
/// min and max builds too, the class set and the untiered kit (mid build). With `full`, every
/// build at every stage.
fn matrix(content: &Content, full: bool) -> Vec<Loadout> {
    let mut out = Vec::new();
    for &c in PLAYABLE.iter().filter(|&&c| only_classes().map_or(true, |o| o.contains(&c))) {
        for s in Stage::ALL {
            for b in [Build::Min, Build::Mid, Build::Max] {
                if b == Build::Mid || s == Stage::End || full {
                    out.extend(Loadout::new(content, c, s, b, Kit::Tiered));
                }
            }
        }
        for k in [Kit::Set, Kit::Ut] {
            out.extend(Loadout::new(content, c, Stage::End, Build::Mid, k));
        }
    }
    out
}

/// A character wearing `l`, at `at`, full health and mana, nothing on it, with the starting
/// potions (`grant_maturity`).
fn hero(w: &mut World, l: &Loadout, seed: u64, at: V2) -> u32 {
    let id = w.add_character(Kind::Visitor, seed, l.class);
    w.set_online(id, true);
    w.grant_maturity(id, l.level, l.stage.tier().min(MAX_WEAPON));
    let c = &mut w.chars[id as usize];
    c.equip = l.equip;
    c.elixirs = l.elixirs;
    c.recompute();
    (c.hp, c.mp, c.pos, c.last_pos) = (c.max_hp(), c.max_mp(), at, at);
    c.status = [0; status::COUNT];
    id
}

// ---- The scripted controller ----------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Policy {
    /// Move to hold range (and circle, when `circle`). Off: stand where placed.
    moves: bool,
    circle: bool,
    potions: bool,
    /// Dummy runs: no Stasis casts (they shut the target away from damage).
    dummy: bool,
    /// Use a movement-only ability (a dash or step) along the direction of travel.
    dash: bool,
    /// S53: keep inside `(anchor, radius)` so the fight stays inside the enemies' leash (a
    /// move that would carry it farther out is turned along the edge). None: no limit, as
    /// before S53.
    bound: Option<(V2, Fx)>,
    /// S53 target and ability rules (`target_threat`, the Stasis rule). False: the rules
    /// as before S53, word for word.
    rules: bool,
}

const STILL: Policy = Policy { moves: false, circle: false, potions: false, dummy: true, dash: false, bound: None, rules: false };
const FIGHT: Policy = Policy { moves: true, circle: true, potions: true, dummy: false, dash: false, bound: None, rules: false };

fn dist_tiles(a: V2, b: V2) -> f64 {
    (a.dist2(b) as f64).sqrt() / ONE as f64
}

/// The nearest live monster within 20 tiles that can be hurt now (else the nearest live one).
fn target(w: &World, at: V2) -> Option<usize> {
    let content = &w.content;
    let mut best: Option<(bool, i64, usize)> = None;
    for (i, m) in w.monsters.iter().enumerate() {
        if m.respawn_at != 0 || m.hp <= 0 {
            continue;
        }
        let d = m.pos.dist2(at);
        if d > sq(tiles(20)) {
            continue;
        }
        let key = (m.state(content, w.tick) == 2, d, i);
        if best.map_or(true, |b| key < b) {
            best = Some(key);
        }
    }
    best.map(|b| b.2)
}

/// S53 target choice: among the live monsters within 20 tiles, one that can be hurt now before
/// one that cannot; then one that is attacking this character (its target) before one that is
/// not; then the nearest. Before S53 the nearest was taken whatever it was doing.
fn target_threat(w: &World, id: u32, at: V2) -> Option<usize> {
    let content = &w.content;
    let mut best: Option<(bool, bool, i64, usize)> = None;
    for (i, m) in w.monsters.iter().enumerate() {
        if m.respawn_at != 0 || m.hp <= 0 {
            continue;
        }
        let d = m.pos.dist2(at);
        if d > sq(tiles(20)) {
            continue;
        }
        let key = (m.state(content, w.tick) == 2, m.target != id, d, i);
        if best.map_or(true, |b| key < b) {
            best = Some(key);
        }
    }
    best.map(|b| b.3)
}

/// Stasis and Banish shut their target away: it cannot be hurt while they last.
fn shuts_away(s: u8) -> bool {
    s == status::STASIS || s == status::BANISHED
}

/// S53 leash bound: `mv` from `pos`, kept inside `radius` of `anchor`. Past the radius a move
/// with any outward part is turned along the edge (the side nearer the move); more than 2
/// tiles past it, straight back in.
fn bound_move(pos: V2, mv: Option<Angle>, (anchor, radius): (V2, Fx)) -> Option<Angle> {
    let d2 = pos.dist2(anchor);
    let Some(m) = mv else { return mv };
    if d2 <= sq(radius) {
        return mv;
    }
    let out = anchor.angle_to(pos);
    if d2 > sq(radius + tiles(2)) {
        return Some(out.wrapping_add(HALF));
    }
    if angle_gap(m, out) >= QUARTER as u32 {
        return mv;
    }
    let (l, r) = (out.wrapping_add(QUARTER), out.wrapping_sub(QUARTER));
    Some(if angle_gap(m, l) <= angle_gap(m, r) { l } else { r })
}

/// One tick of the fixed policy for character `id`. `allies` are the others it may heal.
fn control(w: &mut World, id: u32, allies: &[u32], pol: Policy, t: u32) {
    let content = w.content.clone();
    let tick = w.tick;
    let c = w.chars[id as usize];
    if !c.alive() {
        return;
    }
    let mut input = c.input;
    input.fire = false;
    input.ability = false;
    input.mv = None;
    // In a form whose attack fires another shot (a Druid's animal forms, Hexed), that shot's
    // reach is the one that counts, and the controller closes to it even where it otherwise
    // stands still: a form's claws cannot hit from a wand's distance.
    let form_reach = content.form(c.form).and_then(|f| f.weapon).map(|(s, _, _)| content.shot(s).range());
    let reach = form_reach.unwrap_or_else(|| item::weapon_reach(&content, c.class, c.equip[0]));
    let mut hold = (reach * 7 / 10).clamp(tiles(3) / 2, tiles(6));
    if form_reach.is_some() {
        hold = hold.min(reach);
    }
    let tgt = if pol.rules { target_threat(w, id, c.pos) } else { target(w, c.pos) };
    let a = c.ability();
    let (cost, _) = w.tune.ability_cost(item::ability_cost(c.class, c.equip[1]));
    let mut dist = Fx::MAX;
    if let Some(m) = tgt {
        let at = w.monsters[m].pos;
        dist = (c.pos.dist2(at) as f64).sqrt() as Fx;
        input.aim = c.pos.angle_to(at);
        input.fire = true;
        input.reach = (dist / (ONE / 4)).clamp(0, 255) as u8;
        if !pol.moves && form_reach.is_some_and(|r| dist > r) {
            input.mv = Some(input.aim);
        } else if pol.moves {
            input.mv = if dist > hold + ONE / 2 {
                Some(input.aim)
            } else if dist < hold - ONE / 2 {
                Some(input.aim.wrapping_add(HALF))
            } else if pol.circle {
                Some(input.aim.wrapping_add(if (t / 90) % 2 == 0 { QUARTER } else { HALF + QUARTER }))
            } else {
                None
            };
        }
    }
    // Is the ability useful now?
    let engaged = tgt.is_some() && dist <= reach.max(a.reach) + ONE;
    let me = c.smask();
    let hurt = |h: i32, max: i32| h * 100 < max * 80;
    let someone_hurt = hurt(c.hp, c.max_hp()) || allies.iter().any(|&o| {
        let x = &w.chars[o as usize];
        x.alive() && hurt(x.hp, x.max_hp()) && x.pos.dist2(c.pos) <= sq(a.heal_radius.max(ONE))
    });
    let damaging = (a.dmg > 0 || a.dmg_per_level > 0) && (a.shots > 0 || !a.device.is_empty() || a.leech > 0);
    let control_cast = a.shots > 0 && a.on_hit.0 != NO_STATUS && !(pol.dummy && a.on_hit.0 == status::STASIS);
    let heals = a.heal > 0 && a.leech == 0 && a.ward == 0;
    let ward = a.ward > 0 && !status::has(me, status::WARDED);
    let buff = (a.on_self.0 != NO_STATUS && !status::has(me, a.on_self.0)) || (a.on_allies.0 != NO_STATUS && !status::has(me, a.on_allies.0)) || (!a.form.0.is_empty() && c.form == 0) || (!a.device.is_empty() && !damaging);
    let dash_only = a.blink > 0 && !damaging && !control_cast && !heals && a.ward == 0 && a.on_self.0 == NO_STATUS && a.on_allies.0 == NO_STATUS && a.form.0.is_empty() && a.device.is_empty();
    let stasis_skip = pol.dummy && a.on_hit.0 == status::STASIS;
    let mut want = !stasis_skip && ((engaged && (damaging || control_cast || buff || ward)) || (heals && someone_hurt));
    // S53 Stasis rule: an ability that shuts its target away (Stasis, Banish) is not cast on
    // the enemy being killed. With another enemy in the ability's reach it is cast at that
    // one (it stops its fire while the rest are fought); alone, only below half health (it
    // buys time). Before S53 it was cast at the target whenever ready, so the target spent
    // part of every fight untouchable.
    if pol.rules && a.shots > 0 && shuts_away(a.on_hit.0) && want {
        let reach_a = a.reach.max(reach) + ONE;
        let other = w.monsters.iter().enumerate().filter(|(i, m)| Some(*i) != tgt && m.respawn_at == 0 && m.hp > 0 && m.state(&content, tick) != 2 && m.pos.dist2(c.pos) <= sq(reach_a)).min_by_key(|(_, m)| m.pos.dist2(c.pos)).map(|(i, _)| i);
        if let Some(o) = other {
            let at = w.monsters[o].pos;
            input.aim = c.pos.angle_to(at);
            input.reach = ((c.pos.dist2(at) as f64).sqrt() as Fx / (ONE / 4)).clamp(0, 255) as u8;
        } else {
            want = c.hp * 100 < c.max_hp() * 50;
        }
    }
    if dash_only {
        want = false;
        if pol.dash {
            want = true;
            if let Some(mv) = input.mv {
                input.aim = mv;
                input.reach = 255;
            }
        } else if pol.moves && tgt.is_some() && dist < hold / 2 {
            want = true;
            input.aim = input.aim.wrapping_add(HALF);
            input.reach = 255;
        }
    }
    if a.recall > 0 && c.mark.1 > tick {
        want = false;
    }
    input.ability = if a.charge.0 > 0 {
        want && c.ability_cd == 0 && c.mp >= cost as i32 && c.held < a.charge.0
    } else if a.channel > 0 {
        want && c.mp >= cost as i32
    } else {
        want && c.ability_cd == 0 && c.mp >= cost as i32
    };
    // S53: inside the leash. The move, and a step or dash used to back off, are turned along
    // the edge rather than carrying the fight out of the enemies' leash.
    if let Some(b) = pol.bound {
        input.mv = bound_move(c.pos, input.mv, b);
        if dash_only && input.ability {
            input.aim = bound_move(c.pos, Some(input.aim), b).unwrap_or(input.aim);
        }
    }
    w.chars[id as usize].input = input;
    if pol.potions && c.hp * 100 < c.max_hp() * 35 && c.potion_cd == 0 && c.inv[POTION] > 0 {
        w.command(id, Command::UsePotion);
    }
}

/// What a tick did to a character: did it cast, what mana it spent (net fall), what health it
/// lost, how far it moved.
#[derive(Default, Clone, Copy)]
struct Tick {
    cast: bool,
    mana: i64,
    lost: i64,
    moved: f64,
}

fn before(w: &World, id: u32) -> (u16, i32, i32, V2) {
    let c = &w.chars[id as usize];
    (c.ability_cd, c.mp, c.hp, c.pos)
}

fn after(w: &World, id: u32, b: (u16, i32, i32, V2)) -> Tick {
    let c = &w.chars[id as usize];
    Tick {
        cast: c.ability_cd > b.0.saturating_sub(1),
        mana: (b.1 - c.mp).max(0) as i64,
        lost: (b.2 - c.hp).max(0) as i64,
        moved: dist_tiles(b.3, c.pos),
    }
}

// ---- Status counting ------------------------------------------------------------------------------

/// Crowd control on an enemy: what stops, slows or turns it.
const CC: [u8; 13] = [status::STUNNED, status::PARALYZED, status::PETRIFIED, status::TIME_LOCKED, status::STASIS, status::SLOWED, status::TEMPORAL_SLOW, status::DAZED, status::CONFUSED, status::BLIND, status::BANISHED, status::HEXED, status::SILENCED];
/// What helps a character.
const GOOD: [u8; 10] = [status::ARMORED, status::BERSERK, status::DAMAGING, status::ENERGIZED, status::HEALING, status::SPEEDY, status::INSPIRED, status::INVINCIBLE, status::INVISIBLE, status::WARDED];

#[derive(Default, Clone)]
struct Statuses {
    /// New applications (from off to on) per status id; index COUNT is the volley stun.
    applied: Vec<u32>,
    /// Ticks under any crowd control (incl. stun), and ticks under any status at all.
    cc_ticks: u32,
}

impl Statuses {
    fn new() -> Self {
        Statuses { applied: vec![0; status::COUNT + 1], cc_ticks: 0 }
    }
    fn names(&self, only: Option<&[u8]>) -> String {
        let mut v = Vec::new();
        for (s, &n) in self.applied.iter().enumerate().take(status::COUNT) {
            if n > 0 && only.map_or(true, |o| o.contains(&(s as u8))) {
                v.push(format!("{} x{n}", status::NAMES[s]));
            }
        }
        if self.applied[status::COUNT] > 0 && only.map_or(true, |o| o.contains(&status::STUNNED)) {
            v.push(format!("stun (volley) x{}", self.applied[status::COUNT]));
        }
        v.join("; ")
    }
    fn count(&self, set: &[u8], stun: bool) -> u32 {
        set.iter().map(|&s| self.applied[s as usize]).sum::<u32>() + if stun { self.applied[status::COUNT] } else { 0 }
    }
}

/// Watch a monster's statuses across a tick.
fn monster_watch(w: &World, m: usize) -> ([u16; status::COUNT], bool) {
    let mm = &w.monsters[m];
    let mut s = [0u16; status::COUNT];
    for (k, v) in s.iter_mut().enumerate() {
        *v = mm.status[k] as u16;
    }
    (s, mm.stun_until > w.tick)
}

fn monster_note(w: &World, m: usize, was: &([u16; status::COUNT], bool), into: &mut Statuses) {
    let (now, stunned) = monster_watch(w, m);
    for k in 0..status::COUNT {
        if was.0[k] == 0 && now[k] > 0 {
            into.applied[k] += 1;
        }
    }
    if !was.1 && stunned {
        into.applied[status::COUNT] += 1;
    }
    if stunned || CC.iter().any(|&s| now[s as usize] > 0) {
        into.cc_ticks += 1;
    }
}

fn char_watch(w: &World, id: u32) -> [u16; status::COUNT] {
    let c = &w.chars[id as usize];
    std::array::from_fn(|k| c.status[k] as u16)
}

fn char_note(w: &World, id: u32, was: &[u16; status::COUNT], into: &mut Statuses) {
    let now = char_watch(w, id);
    for k in 0..status::COUNT {
        if was[k] == 0 && now[k] > 0 {
            into.applied[k] += 1;
        }
    }
    if GOOD.iter().any(|&s| now[s as usize] > 0) {
        into.cc_ticks += 1; // here: ticks with any helpful status
    }
}


// ---- Measurements: one loadout ----------------------------------------------------------------------

/// Ticks a character stands untouched after being placed, before anything is counted (as in
/// `builds.rs`).
const SETTLE: u32 = 70;
const SEED: u64 = 107;

/// Single target: 30 s against one dummy 2.5 tiles away, standing still. Rows: sustained and
/// burst damage, mana, casts and what it put on the dummy. With `ability` false the ability
/// key is never pressed (the weapon alone).
fn single(content: &Arc<Content>, dk: u16, l: &Loadout, ability: bool, rows: &mut Vec<String>) -> f64 {
    let mut w = arena(content, SEED);
    let me = w.terrain.realm();
    let id = hero(&mut w, l, SEED, me);
    let at = [V2::new(me.x + tenths(25), me.y)];
    let m = dummy(&mut w, dk, l.stage.danger(), at[0]);
    for _ in 0..SETTLE {
        w.step();
        refill(&mut w, &[m], &at);
    }
    let n = 30 * TICK_HZ;
    let mut per = Vec::with_capacity(n as usize);
    let (mut mana, mut casts) = (0i64, 0u32);
    let mut st = Statuses::new();
    let shots0 = w.chars[id as usize].shots;
    for t in 0..n {
        control(&mut w, id, &[], STILL, t);
        if !ability {
            w.chars[id as usize].input.ability = false;
        }
        let b = before(&w, id);
        let was = monster_watch(&w, m);
        w.step();
        let tk = after(&w, id, b);
        monster_note(&w, m, &was, &mut st);
        (mana, casts) = (mana + tk.mana, casts + tk.cast as u32);
        per.push(refill(&mut w, &[m], &at));
        let c = &mut w.chars[id as usize];
        (c.pos, c.last_pos) = (me, me);
    }
    let total: i64 = per.iter().sum();
    let dps = total as f64 / 30.0;
    if !ability {
        rows.push(l.row(SEED, "sustained_dps_weapon_only", dps, "damage per second", "one dummy at 2.5 tiles, 30 s, ability key never pressed"));
        return dps;
    }
    let w3 = (3 * TICK_HZ) as usize;
    let first: i64 = per[..w3].iter().sum();
    let best = per.windows(w3).map(|x| x.iter().sum::<i64>()).max().unwrap_or(0);
    let note = format!("one dummy (danger {}, Defence of that danger, immune to nothing) at 2.5 tiles, 30 s after a {SETTLE}-tick settle; the character stands still", l.stage.danger());
    rows.push(l.row(SEED, "sustained_dps", dps, "damage per second", &note));
    rows.push(l.row(SEED, "burst_first_3s", first as f64, "damage", "damage in the first 3 s of the 30 s run"));
    rows.push(l.row(SEED, "burst_best_3s", best as f64, "damage", "most damage in any 3 s window of the 30 s run"));
    rows.push(l.row(SEED, "volleys_fired", (w.chars[id as usize].shots - shots0) as f64, "volleys in 30 s", ""));
    rows.push(l.row(SEED, "ability_casts", casts as f64, "casts in 30 s", "a cast: the ability cooldown was set this tick (a channel's beat counts)"));
    rows.push(l.row(SEED, "mana_spent", mana as f64, "mana in 30 s", "net mana fall per tick, summed: a cast tick's regeneration offsets it (well under 1 point a tick)"));
    if total > 0 {
        rows.push(l.row(SEED, "mana_per_1000_damage", mana as f64 * 1000.0 / total as f64, "mana per 1000 damage", "single target, ability and weapon together"));
    }
    let mins = 0.5;
    rows.push(l.row(SEED, "enemy_cc_applications_per_min", st.count(&CC, true) as f64 / mins, "applications per minute", &format!("crowd control newly put on the dummy: {}", st.names(Some(&CC)))));
    rows.push(l.row(SEED, "enemy_cc_uptime_pct", st.cc_ticks as f64 * 100.0 / n as f64, "percent of ticks", "share of ticks the dummy was under any crowd control or a volley stun"));
    let harmful: Vec<u8> = (0..status::COUNT as u8).filter(|s| !GOOD.contains(s) && *s != status::INVULNERABLE).collect();
    rows.push(l.row(SEED, "enemy_debuff_applications_per_min", st.count(&harmful, true) as f64 / mins, "applications per minute", &format!("every harmful status newly put on the dummy: {}", st.names(Some(&harmful)))));
    dps
}

/// Five dummies in a cluster 2.5 to 3.5 tiles away, 30 s.
fn multi(content: &Arc<Content>, dk: u16, l: &Loadout, one: f64, rows: &mut Vec<String>) {
    let mut w = arena(content, SEED);
    let me = w.terrain.realm();
    let id = hero(&mut w, l, SEED, me);
    let at: Vec<V2> = [(25, 0), (30, -6), (30, 6), (35, -3), (35, 3)].iter().map(|&(x, y)| V2::new(me.x + tenths(x), me.y + tenths(y))).collect();
    let ms: Vec<usize> = at.iter().map(|&p| dummy(&mut w, dk, l.stage.danger(), p)).collect();
    for _ in 0..SETTLE {
        w.step();
        refill(&mut w, &ms, &at);
    }
    let mut total = 0i64;
    for t in 0..30 * TICK_HZ {
        control(&mut w, id, &[], STILL, t);
        w.step();
        total += refill(&mut w, &ms, &at);
        let c = &mut w.chars[id as usize];
        (c.pos, c.last_pos) = (me, me);
    }
    let dps = total as f64 / 30.0;
    rows.push(l.row(SEED, "aoe_dps_5_targets", dps, "damage per second (all five summed)", "five dummies 0.6 tiles apart, 2.5-3.5 tiles away, 30 s, aiming at the nearest"));
    if one > 0.0 {
        rows.push(l.row(SEED, "aoe_scaling_vs_single", dps / one, "ratio", "five-target damage over single-target damage (1.0: one target at a time; 5.0: all five as hard as one; above 5: area effects such as set procs or devices hit the cluster more often than the lone dummy)"));
    }
}

/// Healing and buffs: the character and an ally (a Knight of the same gear stage, 1 tile
/// away) are held at half health every tick, a dummy 2.5 tiles away. Once with the policy,
/// once standing idle (regeneration alone); the difference is the healing done.
fn support(content: &Arc<Content>, dk: u16, l: &Loadout, rows: &mut Vec<String>) {
    let ally_l = Loadout::new(content, KNIGHT, l.stage, Build::Mid, Kit::Tiered).unwrap();
    let run = |active: bool| -> (i64, i64, Statuses, u32, u32) {
        let mut w = arena(content, SEED);
        let me = w.terrain.realm();
        let id = hero(&mut w, l, SEED, me);
        let ally_at = V2::new(me.x, me.y - ONE);
        let ally = hero(&mut w, &ally_l, SEED + 1, ally_at);
        let at = [V2::new(me.x + tenths(25), me.y)];
        let m = dummy(&mut w, dk, l.stage.danger(), at[0]);
        for _ in 0..SETTLE {
            w.step();
            refill(&mut w, &[m], &at);
        }
        let (mut own, mut other) = (0i64, 0i64);
        let mut st = Statuses::new();
        let n = 20 * TICK_HZ;
        for t in 0..n {
            for (who, pos) in [(id, me), (ally, ally_at)] {
                let c = &mut w.chars[who as usize];
                (c.hp, c.pos, c.last_pos) = (c.max_hp() / 2, pos, pos);
            }
            if active {
                control(&mut w, id, &[ally], STILL, t);
            }
            let was = char_watch(&w, ally);
            w.step();
            char_note(&w, ally, &was, &mut st);
            own += (w.chars[id as usize].hp - w.chars[id as usize].max_hp() / 2).max(0) as i64;
            other += (w.chars[ally as usize].hp - w.chars[ally as usize].max_hp() / 2).max(0) as i64;
            refill(&mut w, &[m], &at);
        }
        (own, other, st, n, w.chars[id as usize].support)
    };
    let (own_a, other_a, st, n, points) = run(true);
    let (own_b, other_b, st_b, _, _) = run(false);
    let note = "both held at half health each tick for 20 s; minus the same 20 s standing idle (regeneration alone, also measured)";
    rows.push(l.row(SEED, "healing_self_per_s", (own_a - own_b) as f64 / 20.0, "health per second", note));
    rows.push(l.row(SEED, "healing_ally_per_s", (other_a - other_b) as f64 / 20.0, "health per second", &format!("{note}; ally: a Knight 1 tile away")));
    rows.push(l.row(SEED, "support_points_20s", points as f64, "support points", "the kernel's own support credit (config::SUPPORT_LOOT) earned in the 20 s"));
    let applied = st.count(&GOOD, false).saturating_sub(st_b.count(&GOOD, false));
    rows.push(l.row(SEED, "ally_buff_applications_per_min", applied as f64 * 3.0, "applications per minute", &format!("helpful statuses newly put on the ally, minus the idle run: {}", st.names(Some(&GOOD)))));
    rows.push(l.row(SEED, "ally_buff_uptime_pct", st.cc_ticks.saturating_sub(st_b.cc_ticks) as f64 * 100.0 / n as f64, "percent of ticks", "share of ticks the ally had any helpful status, minus the idle run"));
}

/// Mobility: 10 s circling a dummy at the controller's holding range, dashing whenever a
/// movement ability is ready.
fn mobility(content: &Arc<Content>, dk: u16, l: &Loadout, rows: &mut Vec<String>) {
    let mut w = arena(content, SEED);
    let me = w.terrain.realm();
    let id = hero(&mut w, l, SEED, me);
    let at = [V2::new(me.x + tiles(4), me.y)];
    let m = dummy(&mut w, dk, l.stage.danger(), at[0]);
    for _ in 0..SETTLE {
        w.step();
        refill(&mut w, &[m], &at);
    }
    let pol = Policy { moves: true, circle: true, potions: false, dummy: true, dash: true, bound: None, rules: false };
    let (mut moved, mut dashes, mut dash_len) = (0.0, 0u32, 0.0);
    let blink = w.chars[id as usize].ability().blink > 0;
    for t in 0..10 * TICK_HZ {
        control(&mut w, id, &[], pol, t);
        let b = before(&w, id);
        w.step();
        let tk = after(&w, id, b);
        moved += tk.moved;
        if tk.cast && blink {
            dashes += 1;
            dash_len += tk.moved;
        }
        refill(&mut w, &[m], &at);
    }
    rows.push(l.row(SEED, "move_tiles_per_s", moved / 10.0, "tiles per second", "path length over 10 s circling a dummy at holding range (keeps range, circles, dashes when it can)"));
    if dashes > 0 {
        rows.push(l.row(SEED, "dash_tiles_per_cast", dash_len / dashes as f64, "tiles", &format!("ground covered on the tick of each step or dash cast ({dashes} casts in 10 s)")));
    }
}

/// The shipped enemies used for kill times and the survival pack: a melee rusher, a ranged
/// caster and a heavy hitter.
const PACK: [&str; 3] = ["grey-wolf", "renegade-caster", "orc-skullcrusher"];

/// Survivability: the three pack enemies at the stage's danger, 6 tiles off, never dying (their
/// health is topped up), against the controller with no potions, until death or 120 s.
fn survival(content: &Arc<Content>, l: &Loadout, rows: &mut Vec<String>) {
    let mut w = arena(content, SEED);
    let me = w.terrain.realm();
    let id = hero(&mut w, l, SEED, me);
    let ms: Vec<usize> = PACK.iter().enumerate().map(|(k, e)| spawn(&mut w, enemy(content, e), l.stage.danger(), l.stage.danger(), me.step((k as u16).wrapping_mul(21845), tiles(6) as i64))).collect();
    let limit = 120 * TICK_HZ;
    let (mut lost, mut t) = (0i64, 0u32);
    let deaths0 = w.chars[id as usize].deaths;
    let pol = Policy { potions: false, ..FIGHT };
    while t < limit && w.chars[id as usize].deaths == deaths0 {
        control(&mut w, id, &[], pol, t);
        let b = before(&w, id);
        w.step();
        lost += after(&w, id, b).lost;
        t += 1;
        let content = w.content.clone();
        for &m in &ms {
            let mm = &mut w.monsters[m];
            (mm.hp, mm.respawn_at) = (mm.max_hp(&content), 0);
        }
        if t % TICK_HZ == 0 {
            quiet(&mut w, me, &ms);
        }
    }
    let died = w.chars[id as usize].deaths > deaths0;
    let secs_f = t as f64 / TICK_HZ as f64;
    let note = format!("{} at danger {}, 6 tiles off, health kept full; scripted controller, no potions; {}", PACK.join(", "), l.stage.danger(), if died { "died" } else { "alive at the 120 s limit" });
    rows.push(l.row(SEED, "time_to_death_s", secs_f, "seconds", &note));
    rows.push(l.row(SEED, "survived_120s", if died { 0.0 } else { 1.0 }, "1 alive at 120 s, 0 died", &note));
    rows.push(l.row(SEED, "damage_taken_per_s", lost as f64 / secs_f.max(1.0 / TICK_HZ as f64), "health lost per second", "net health fall per tick (after Defence, shields and same-tick regeneration), over the time alive"));
}

/// Kill times: each pack enemy alone at dangers 1, 5, 10, 15 and 20, 7 tiles off, the
/// controller with potions, until the enemy or the character dies or 60 s pass.
fn kills(content: &Arc<Content>, l: &Loadout, rows: &mut Vec<String>) {
    for e in PACK {
        for danger in [1u8, 5, 10, 15, 20] {
            let mut w = arena(content, SEED);
            let me = w.terrain.realm();
            let id = hero(&mut w, l, SEED, me);
            let m = spawn(&mut w, enemy(content, e), danger, danger, V2::new(me.x, me.y - tiles(7)));
            let deaths0 = w.chars[id as usize].deaths;
            let mut t = 0;
            while t < 60 * TICK_HZ && w.monsters[m].respawn_at == 0 && w.chars[id as usize].deaths == deaths0 {
                control(&mut w, id, &[], FIGHT, t);
                w.step();
                t += 1;
                if t % TICK_HZ == 0 {
                    quiet(&mut w, me, &[m]);
                }
            }
            let killed = w.monsters[m].respawn_at != 0;
            let died = w.chars[id as usize].deaths > deaths0;
            let outcome = if killed { "killed" } else if died { "character died" } else { "neither dead at 60 s" };
            let note = format!("{e} at danger {danger}, 7 tiles off; scripted controller with potions; {outcome}");
            rows.push(l.row(SEED, &format!("kill_{e}_d{danger}_outcome"), if killed { 1.0 } else { 0.0 }, "1 killed, 0 not", &note));
            if killed {
                rows.push(l.row(SEED, &format!("kill_{e}_d{danger}_s"), t as f64 / TICK_HZ as f64, "seconds", &note));
            }
        }
    }
}

// ---- S53: corrected survival and kill-time method ------------------------------------------------

/// How a survival or kill-time fight is played (S53, 2026-12-15). `Old` is the method before
/// S53, word for word (no leash bound, nearest target, Stasis cast whenever ready, no dodge);
/// the others add one correction at a time, so each correction's effect can be read alone.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Method {
    Old,
    /// The leash bound alone.
    Bound,
    /// The leash bound with the S53 target and ability rules.
    Rules,
    /// The same with the human-like dodge (`bench_dodge::HUMANLIKE`: 266 ms reaction, a choice
    /// every 100 ms, 10% lapses) laid over the move.
    Dodge,
}

impl Method {
    const ALL: [Method; 4] = [Method::Old, Method::Bound, Method::Rules, Method::Dodge];
    fn suffix(self) -> &'static str {
        match self {
            Method::Old => "",
            Method::Bound => "_s53_bound",
            Method::Rules => "_s53",
            Method::Dodge => "_s53_dodge",
        }
    }
    /// The metric name suffix: none for the old method (its rows keep their earlier names and
    /// meaning), `_s53...` for the corrected ones.
    fn label(self) -> &'static str {
        match self {
            Method::Old => "method before S53 (no leash bound, nearest target, Stasis whenever ready, no dodge)",
            Method::Bound => "S53 leash bound only",
            Method::Rules => "S53 corrected: leash bound, threat target, Stasis rule, no dodge",
            Method::Dodge => "S53 corrected with the human-like dodge (266 ms reaction, 100 ms choices, 10% lapses)",
        }
    }
    fn policy(self, base: Policy, anchor: V2) -> Policy {
        match self {
            Method::Old => base,
            Method::Bound => Policy { bound: Some((anchor, BOUND)), ..base },
            Method::Rules | Method::Dodge => Policy { bound: Some((anchor, BOUND)), rules: true, ..base },
        }
    }
    fn skill(self) -> Option<Skill> {
        (self == Method::Dodge).then_some(HUMANLIKE)
    }
}

/// The leash bound: the controller keeps within 15 tiles of where it started (2 more at most
/// when a dodge pushes it out). The enemies' homes are 6-7 tiles from there, so it is never more
/// than 24 tiles from a home, inside the leash (`LEASH` 16 plus the pack's sight, 9 tiles).
const BOUND: Fx = tiles(15);

fn measured_s53(m: Method) -> String {
    if m == Method::Old {
        return measured(SEED);
    }
    format!("measured (kernel simulation, scripted controller, {}, seed {SEED})", m.label())
}

/// One tick: the controller, then the dodge over its move (if any), then the bound again.
fn play(w: &mut World, id: u32, pol: Policy, sk: Option<Skill>, t: u32) {
    control(w, id, &[], pol, t);
    if let Some(sk) = sk {
        let at = w.chars[id as usize].pos;
        let tr = tracks(w, at, tiles(10), &sk);
        dodge(w, id, &sk, &tr);
        if let Some(b) = pol.bound {
            let c = &mut w.chars[id as usize];
            c.input.mv = bound_move(c.pos, c.input.mv, b);
        }
    }
}

/// Survivability, S53: the same pack and limit as `survival`, played by `m`. Also counts how
/// long the pack was in the fight: a tick is engaged when at least one pack enemy has the
/// character as its target; `pack_engaged_pct` is the mean share of ticks each enemy has it;
/// `target_losses` counts an enemy dropping the character as its target while it lives (the
/// leash, or anything else that ends a chase). Damage is given per second alive and per
/// engaged second.
fn survival_s53(content: &Arc<Content>, l: &Loadout, m: Method, rows: &mut Vec<String>) {
    let mut w = arena(content, SEED);
    let me = w.terrain.realm();
    let id = hero(&mut w, l, SEED, me);
    let ms: Vec<usize> = PACK.iter().enumerate().map(|(k, e)| spawn(&mut w, enemy(content, e), l.stage.danger(), l.stage.danger(), me.step((k as u16).wrapping_mul(21845), tiles(6) as i64))).collect();
    let limit = 120 * TICK_HZ;
    let (mut lost, mut t, mut engaged, mut pack_ticks, mut losses) = (0i64, 0u32, 0u32, 0u64, 0u32);
    let deaths0 = w.chars[id as usize].deaths;
    let pol = m.policy(Policy { potions: false, ..FIGHT }, me);
    let mut had: Vec<bool> = vec![false; ms.len()];
    while t < limit && w.chars[id as usize].deaths == deaths0 {
        play(&mut w, id, pol, m.skill(), t);
        let b = before(&w, id);
        w.step();
        lost += after(&w, id, b).lost;
        t += 1;
        let alive = w.chars[id as usize].deaths == deaths0;
        let mut any = false;
        for (k, &mi) in ms.iter().enumerate() {
            let on = w.monsters[mi].target == id;
            if had[k] && !on && alive {
                losses += 1;
            }
            had[k] = on;
            any |= on;
            pack_ticks += on as u64;
        }
        engaged += any as u32;
        let content = w.content.clone();
        for &mi in &ms {
            let mm = &mut w.monsters[mi];
            (mm.hp, mm.respawn_at) = (mm.max_hp(&content), 0);
        }
        if t % TICK_HZ == 0 {
            quiet(&mut w, me, &ms);
        }
    }
    let died = w.chars[id as usize].deaths > deaths0;
    let secs_f = t as f64 / TICK_HZ as f64;
    let eng_s = engaged as f64 / TICK_HZ as f64;
    let sfx = m.suffix();
    let note = format!("{} at danger {}, 6 tiles off, health kept full; {}, no potions; {}; engaged {:.1} of {:.1} s", PACK.join(", "), l.stage.danger(), m.label(), if died { "died" } else { "alive at the 120 s limit" }, eng_s, secs_f);
    let ms_ = measured_s53(m);
    rows.push(l.row_as(&SEED.to_string(), &ms_, &format!("time_to_death_s{sfx}"), secs_f, "seconds", &note));
    rows.push(l.row_as(&SEED.to_string(), &ms_, &format!("survived_120s{sfx}"), if died { 0.0 } else { 1.0 }, "1 alive at 120 s, 0 died", &note));
    rows.push(l.row_as(&SEED.to_string(), &ms_, &format!("damage_taken_per_s{sfx}"), lost as f64 / secs_f.max(1.0 / TICK_HZ as f64), "health lost per second alive", "net health fall per tick (after Defence, shields and same-tick regeneration), over the time alive"));
    rows.push(l.row_as(&SEED.to_string(), &ms_, &format!("damage_taken_per_engaged_s{sfx}"), lost as f64 / eng_s.max(1.0 / TICK_HZ as f64), "health lost per engaged second", "net health fall over the seconds at least one pack enemy had the character as its target"));
    rows.push(l.row_as(&SEED.to_string(), &ms_, &format!("engaged_s{sfx}"), eng_s, "seconds", "seconds with at least one pack enemy targeting the character"));
    rows.push(l.row_as(&SEED.to_string(), &ms_, &format!("pack_engaged_pct{sfx}"), 100.0 * pack_ticks as f64 / (t.max(1) as f64 * ms.len() as f64), "percent", "mean share of the run each pack enemy had the character as its target"));
    rows.push(l.row_as(&SEED.to_string(), &ms_, &format!("target_losses{sfx}"), losses as f64, "count", "times a pack enemy dropped the character as its target while it lived (leash or other)"));
}

/// Kill times, S53: as `kills`, played by `m` (the corrected methods only; the old rows are
/// the earlier run's `class_kill_times.csv`).
fn kills_s53(content: &Arc<Content>, l: &Loadout, m: Method, rows: &mut Vec<String>) {
    let sfx = m.suffix();
    let ms_ = measured_s53(m);
    for e in PACK {
        for danger in [1u8, 5, 10, 15, 20] {
            let mut w = arena(content, SEED);
            let me = w.terrain.realm();
            let id = hero(&mut w, l, SEED, me);
            let mi = spawn(&mut w, enemy(content, e), danger, danger, V2::new(me.x, me.y - tiles(7)));
            let deaths0 = w.chars[id as usize].deaths;
            let pol = m.policy(FIGHT, me);
            let (mut t, mut engaged, mut lost) = (0, 0u32, 0i64);
            while t < 60 * TICK_HZ && w.monsters[mi].respawn_at == 0 && w.chars[id as usize].deaths == deaths0 {
                play(&mut w, id, pol, m.skill(), t);
                let b = before(&w, id);
                w.step();
                lost += after(&w, id, b).lost;
                t += 1;
                engaged += (w.monsters[mi].target == id) as u32;
                if t % TICK_HZ == 0 {
                    quiet(&mut w, me, &[mi]);
                }
            }
            let killed = w.monsters[mi].respawn_at != 0;
            let died = w.chars[id as usize].deaths > deaths0;
            let outcome = if killed { "killed" } else if died { "character died" } else { "neither dead at 60 s" };
            let note = format!("{e} at danger {danger}, 7 tiles off; {} with potions; {outcome}; engaged {:.1} s; health lost {lost}", m.label(), engaged as f64 / TICK_HZ as f64);
            rows.push(l.row_as(&SEED.to_string(), &ms_, &format!("kill_{e}_d{danger}_outcome{sfx}"), if killed { 1.0 } else if died { -1.0 } else { 0.0 }, "1 killed, 0 neither dead at 60 s, -1 character died", &note));
            if killed {
                rows.push(l.row_as(&SEED.to_string(), &ms_, &format!("kill_{e}_d{danger}_s{sfx}"), t as f64 / TICK_HZ as f64, "seconds", &note));
            }
        }
    }
}

// ---- Bosses and groups ----------------------------------------------------------------------------

/// Shipped bosses by gear stage, each fought at its own dungeon's tier and danger.
const BOSSES: [(Stage, &str, &str); 7] = [
    (Stage::Early, "old-grizzly", "wolf-den"),
    (Stage::Mid, "renegade-commander", "renegade-keep"),
    (Stage::Mid, "patient-zero", "quarantine-sector"),
    (Stage::End, "the-first-beast", "primordial-grove"),
    (Stage::End, "the-last-astronomer", "dead-observatory"),
    (Stage::End, "the-fallen-king", "crownless-keep"),
    (Stage::End, "the-architect", "convergence"),
];
const BOSS_SEEDS: u64 = 5;
const BOSS_LIMIT_S: u32 = 300;

fn dungeon_of(content: &Content, id: &str) -> (u8, u8) {
    let d = content.dungeons.iter().find(|d| d.id == id).unwrap_or_else(|| panic!("dungeon {id}"));
    (d.tier, d.danger.max(d.tier))
}

#[derive(Clone, Copy, Default)]
struct Attempt {
    cleared: bool,
    secs: f64,
    deaths: u32,
    lost: i64,
    boss_left_pct: f64,
}

/// `party` against one shipped boss in the open, 7 tiles north, at its dungeon's danger. The
/// boss's health does not grow with the party (that is the dungeon rule, `PARTY_HP_PCT`; out
/// here it is the realm's). Everyone runs the controller with potions and may die.
fn fight_boss(content: &Arc<Content>, party: &[Loadout], boss: &str, dungeon: &str, seed: u64) -> Attempt {
    let (tier, danger) = dungeon_of(content, dungeon);
    let mut w = arena(content, seed);
    let me = w.terrain.realm();
    let ids: Vec<u32> = party.iter().enumerate().map(|(k, l)| hero(&mut w, l, seed * 31 + k as u64, V2::new(me.x + tiles(k as i32 % 3 - 1), me.y + tiles(k as i32 / 3)))).collect();
    let m = spawn(&mut w, enemy(content, boss), tier.min(MAX_TIER), danger, V2::new(me.x, me.y - tiles(7)));
    let max = w.monsters[m].max_hp(content) as f64;
    let deaths0: Vec<u32> = ids.iter().map(|&i| w.chars[i as usize].deaths).collect();
    let (mut t, mut lost, mut low) = (0u32, 0i64, max);
    let alive = |w: &World| ids.iter().zip(&deaths0).any(|(&i, &d)| w.chars[i as usize].deaths == d);
    while t < BOSS_LIMIT_S * TICK_HZ && w.monsters[m].respawn_at == 0 && alive(&w) {
        for (k, &i) in ids.iter().enumerate() {
            if w.chars[i as usize].deaths == deaths0[k] {
                let others: Vec<u32> = ids.iter().copied().filter(|&o| o != i).collect();
                control(&mut w, i, &others, FIGHT, t);
            }
        }
        let b: Vec<_> = ids.iter().map(|&i| before(&w, i)).collect();
        w.step();
        for (k, &i) in ids.iter().enumerate() {
            lost += after(&w, i, b[k]).lost;
        }
        t += 1;
        if w.monsters[m].respawn_at == 0 {
            low = low.min(w.monsters[m].hp as f64);
        }
        if t % TICK_HZ == 0 {
            quiet(&mut w, me, &[m]);
        }
    }
    let cleared = w.monsters[m].respawn_at != 0;
    Attempt {
        cleared,
        secs: t as f64 / TICK_HZ as f64,
        deaths: ids.iter().zip(&deaths0).map(|(&i, &d)| w.chars[i as usize].deaths - d).sum(),
        lost,
        boss_left_pct: if cleared { 0.0 } else { (low.max(0.0) * 100.0 / max).round() },
    }
}

/// Mean and count of the cleared attempts' times, success share, deaths.
fn summarize(a: &[Attempt]) -> (f64, f64, u32, f64) {
    let won: Vec<&Attempt> = a.iter().filter(|x| x.cleared).collect();
    let mean = if won.is_empty() { f64::NAN } else { won.iter().map(|x| x.secs).sum::<f64>() / won.len() as f64 };
    let left = a.iter().map(|x| x.boss_left_pct).sum::<f64>() / a.len() as f64;
    (won.len() as f64 / a.len() as f64, mean, a.iter().map(|x| x.deaths).sum(), left)
}

fn boss_rows(l: &Loadout, boss: &str, dungeon: &str, (tier, danger): (u8, u8), runs: &[Attempt], attempts: &mut Vec<String>, summary: &mut Vec<String>) {
    let note = format!("{boss} ({dungeon} tier {tier} danger {danger}) in the open, alone; scripted controller with potions; {BOSS_LIMIT_S} s limit");
    for (k, a) in runs.iter().enumerate() {
        let seed = 1000 + k as u64;
        let n = format!("{note}; {}", if a.cleared { "cleared" } else if a.deaths > 0 { "character died" } else { "time limit" });
        attempts.push(l.row(seed, &format!("{boss}_cleared"), a.cleared as u8 as f64, "1 cleared, 0 not", &n));
        attempts.push(l.row(seed, &format!("{boss}_time_s"), a.secs, "seconds", &n));
        attempts.push(l.row(seed, &format!("{boss}_deaths"), a.deaths as f64, "deaths", &n));
        attempts.push(l.row(seed, &format!("{boss}_boss_health_left_pct"), a.boss_left_pct, "percent", &n));
        attempts.push(l.row(seed, &format!("{boss}_damage_taken"), a.lost as f64, "health", &n));
    }
    let (rate, mean, deaths, left) = summarize(runs);
    let seeds = format!("{}-{}", 1000, 1000 + runs.len() as u64 - 1);
    let how = format!("measured (kernel simulation, scripted controller, seeds {seeds})");
    let mut push = |metric: &str, v: f64, units: &str| summary.push(l.row_as(&seeds, &how, metric, v, units, &format!("{note}; {} seeded attempts", runs.len())));
    push(&format!("{boss}_success_rate"), rate, "share of attempts cleared");
    if !mean.is_nan() {
        push(&format!("{boss}_mean_clear_s"), mean, "seconds (cleared attempts only)");
    }
    push(&format!("{boss}_deaths_total"), deaths as f64, "deaths over the attempts");
    push(&format!("{boss}_death_rate"), deaths as f64 / runs.len() as f64, "deaths per attempt");
    push(&format!("{boss}_mean_boss_health_left_pct"), left, "percent (0 when cleared)");
}

// ---- Dungeon clears (the resident brain) -------------------------------------------------------

/// A party of four of `l`'s class and loadout enters `dungeon` and plays it with the resident
/// brain (the residents' own policy, not the scripted controller), until the boss is dead,
/// nobody is left inside, or `limit_s` pass. As `dungeon_runs.rs` does it.
fn dungeon_clear(content: &Arc<Content>, l: &Loadout, dungeon: &str, seed: u64, limit_s: u32) -> (bool, u32, u32, i32) {
    let kind = content.dungeons.iter().position(|d| d.id == dungeon).unwrap() as u8;
    let mut h = Harness::new(WorldConfig::for_seats(seed, 4), content.clone(), 0);
    h.world.sites.clear();
    let at = h.world.terrain.realm();
    assert!(h.world.open_instance(kind, at, 3600, 0));
    let slot = h.world.instances.iter().position(|i| i.open && i.dungeon == kind).unwrap();
    let inst = h.world.instances[slot];
    let entrance = h.world.terrain.pockets[slot].entrance;
    let ids: Vec<usize> = (0..h.world.chars.len()).filter(|&i| h.world.chars[i].kind == Kind::Resident).collect();
    for &id in &ids {
        h.world.chars[id].class = l.class;
        h.world.grant_maturity(id as u32, l.level, l.stage.tier().min(MAX_WEAPON));
        let c = &mut h.world.chars[id];
        c.equip = l.equip;
        c.elixirs = l.elixirs;
        c.recompute();
        (c.hp, c.mp, c.pos) = (c.max_hp(), c.max_mp(), entrance);
        let me = h.world.chars[id];
        h.director.brains[id].summoned(&me, &h.world.senses(), h.world.tick);
    }
    let boss = (inst.first + inst.count - 1) as usize;
    let max = h.world.monsters[boss].max_hp(content);
    let inside = |h: &Harness| ids.iter().filter(|&&i| h.world.chars[i].online && h.world.chars[i].alive() && h.world.terrain.pocket_at(h.world.chars[i].pos) == Some(slot)).count();
    let (mut t, mut low) = (0u32, max);
    while t < limit_s * TICK_HZ && h.world.monsters[boss].respawn_at == 0 && h.world.instances[slot].open && (t < 60 || inside(&h) > 0) {
        h.step();
        t += 1;
        if h.world.monsters[boss].respawn_at == 0 {
            low = low.min(h.world.monsters[boss].hp);
        }
    }
    let cleared = h.world.monsters[boss].respawn_at != 0 && h.world.monsters[boss].hp <= 0;
    let deaths = ids.iter().map(|&i| h.world.chars[i].deaths).sum();
    (cleared, t / TICK_HZ, deaths, if cleared { 0 } else { (low.max(0) as i64 * 100 / max.max(1) as i64) as i32 })
}

/// Dungeons by gear stage for the party runs (the Abyss opens only when a realm closes, and the
/// world event dungeons open from their bosses: neither is here).
const DUNGEONS: [(Stage, &str); 9] = [
    (Stage::Early, "wolf-den"),
    (Stage::Early, "goblin-warren"),
    (Stage::Mid, "renegade-keep"),
    (Stage::Mid, "quarantine-sector"),
    (Stage::Mid, "demon-pit"),
    (Stage::End, "primordial-grove"),
    (Stage::End, "dead-observatory"),
    (Stage::End, "crownless-keep"),
    (Stage::End, "convergence"),
];
const DUNGEON_SEEDS: u64 = 3;

// ---- Loot: seeded kills through the real roll against the exact chances --------------------------

/// What one kill left the killer, by kind.
#[derive(Default, Clone, Copy)]
struct Haul {
    gear: u32,
    potions: u32,
    fortune: u32,
    pouch: u32,
    elixirs: u32,
    mats: [u32; 3],
    rare: u32,
    untiered: u32,
    set: u32,
}

/// Kill `kind` at realm ring `ring` once, with one blow from `who` standing beside it: the
/// game's own `World::hurt_monster` and `World::roll_loot`, nothing mirrored. Returns what
/// landed in `who`'s bags.
fn kill_once(w: &mut World, who: u32, kind: u16, ring: u8) -> Haul {
    let at = w.chars[who as usize].pos;
    let m = w.spawn_monster(kind, ring, V2::new(at.x + ONE, at.y));
    w.monsters[m as usize].danger = ring;
    (w.monsters[m as usize].hp, w.monsters[m as usize].shield) = (1, 0);
    w.monsters[m as usize].status = [0; status::COUNT];
    w.monsters[m as usize].stun_until = u32::MAX;
    w.bags.clear();
    w.strike(m, who, i32::MAX / 4);
    assert!(w.monsters[m as usize].hp <= 0, "the blow kills");
    let elixirs: Vec<Gear> = (0..STAT_COUNT).map(item::elixir).collect();
    let mut h = Haul::default();
    for b in w.bags.iter().filter(|b| b.owner == who) {
        for &g in b.items.iter().filter(|&&g| g != 0) {
            if let Some(k) = item::material_of(g) {
                h.mats[k as usize] += item::stack_count(g);
                continue;
            }
            let Some(it) = item::item(g) else { continue };
            if it.slot <= item::RING {
                h.gear += 1;
                h.rare += (it.tier >= 7 && !it.untiered()) as u32;
                h.untiered += it.untiered() as u32;
                h.set += lw_kernel::set::of(item::def_id(g)).is_some() as u32;
            } else if g == item::FORTUNE_ELIXIR as Gear {
                h.fortune += 1;
            } else if g == item::GOLD_POUCH as Gear {
                h.pouch += 1;
            } else if elixirs.contains(&item::plain_gear(g)) {
                h.elixirs += 1;
            } else if it.slot == item::POTION {
                h.potions += 1;
            }
        }
    }
    w.bags.clear();
    h
}

/// Expected copies of one dropped thing under a character-mode percentage (`loot::mode_copies`:
/// pct / 100 copies and one more with chance pct % 100, at most 4).
fn copies(pct: u32) -> f64 {
    if pct >= 400 {
        4.0
    } else {
        (pct / 100) as f64 + (pct % 100) as f64 / 100.0
    }
}

/// Mean and standard error of a per-kill count.
fn mean_se(xs: &[u32]) -> (f64, f64) {
    let n = xs.len() as f64;
    let m = xs.iter().map(|&x| x as f64).sum::<f64>() / n;
    let var = xs.iter().map(|&x| (x as f64 - m).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
    (m, (var / n).sqrt())
}

const LOOT_HEADER: &str = "enemy,boss,ring_danger,kills,seed,what,measured_per_1000_kills,std_error_per_1000,exact_per_1000_kills,z,measurement,exact_source,notes";

fn loot_rows(content: &Arc<Content>, enemy_id: &str, ring: u8, kills: u32, seed: u64, rows: &mut Vec<String>) {
    let mut w = World::new(WorldConfig::for_seats(seed, 16), content.clone());
    w.sites.clear();
    let id = w.add_character(Kind::Visitor, seed, KNIGHT);
    w.set_online(id, true);
    let c = &mut w.chars[id as usize];
    c.soft = false;
    c.pos = V2::new(w.terrain.realm().x - tiles(8), w.terrain.realm().y);
    let kind = enemy(content, enemy_id);
    let boss = content.monster(kind).boss;
    let hauls: Vec<Haul> = (0..kills).map(|_| kill_once(&mut w, id, kind, ring)).collect();
    let tune = w.tune;
    let lucky = w.chars[id as usize].loot_pct();
    assert_eq!(lucky, 100, "a plain looter");
    let luck = tune.boost(lw_kernel::tune::B_LOOT) as u32;
    let row = lw_kernel::loot::ring(ring);
    use lw_kernel::tune as tn;
    // Gear categories must share one mode percentage for the expected count to be exact
    // without the tier spread (permadeath: they follow "All rewards").
    let gear_pcts: Vec<u32> = [tn::M_GEAR, tn::M_RARE, tn::M_UT, tn::M_SET].iter().map(|&c| tune.mode_pct(false, c)).collect();
    let gear_copies = if gear_pcts.windows(2).all(|p| p[0] == p[1]) { Some(copies(gear_pcts[0])) } else { None };
    let cat = |g: Gear| lw_kernel::loot::loot_category(g, false).map_or(100, |c| tune.mode_pct(false, c));
    let pouch_p = if tune.on(tn::POUCH) { 1.0 / (item::GOLD_POUCH_ODDS as u64 * 100 / tune.get(tn::POUCH) as u64).clamp(1, u32::MAX as u64) as f64 } else { 0.0 };
    let elixir_odds = item::ELIXIR_ODDS / if boss { 10 } else { 1 };
    let elixir_p = if tune.on(tn::ELIXIRS) && ring >= item::ELIXIR_TIER { 1.0 / (elixir_odds as u64 * 100 / tune.get(tn::ELIXIRS) as u64).clamp(1, u32::MAX as u64) as f64 } else { 0.0 };
    let mats_pct = tune.get(tn::MATS) as i64 * tune.boost(tn::B_MATS) as i64 / 100;
    let (herb, ore, essence) = DROPS[ring as usize - 1];
    let mat_p = |v: u32| (tn::pct(v as i64, mats_pct as i32).clamp(0, 100)) as f64 / 100.0;
    let potion_g = item::potion_drop(ring, 1);
    let mut exact: Vec<(&str, Option<f64>, &str)> = Vec::new();
    if boss {
        let second = (50 * lucky / 100).min(100) as f64 / 100.0;
        exact.push(("gear pieces", gear_copies.map(|c| (1.0 + second) * c), "World::roll_loot boss branch: one piece, a second at 50% x loot rate"));
        let fortune = 1.0 / item::FORTUNE_BOSS_ODDS as f64;
        exact.push(("Elixir of Fortune", Some(fortune * copies(cat(item::FORTUNE_ELIXIR as Gear))), "1 in item::FORTUNE_BOSS_ODDS, in the potion's place"));
        exact.push(("potions", Some((1.0 - fortune) * copies(cat(potion_g))), "item::potion_drop unless the Elixir of Fortune"));
    } else {
        let gp = lw_kernel::loot::chance_per_1000(row.gear_pct, 100, lucky, tune.get(tn::GEAR) as u32, luck).min(1000) as f64 / 1000.0;
        let pp = lw_kernel::loot::chance_per_1000(row.potion_pct, 100, lucky, tune.get(tn::POTIONS) as u32, luck).min(1000) as f64 / 1000.0;
        exact.push(("gear pieces", gear_copies.map(|c| gp * c), "loot::chance_per_1000(ring gear %) x mode copies"));
        exact.push(("potions", Some(pp * copies(cat(potion_g))), "loot::chance_per_1000(ring potion %)"));
    }
    exact.push(("gold pouch", Some(pouch_p * copies(cat(item::GOLD_POUCH as Gear))), "1 in item::GOLD_POUCH_ODDS x 100 / Pouch knob"));
    exact.push(("stat elixir", Some(elixir_p * copies(cat(item::elixir(0)))), "from item::ELIXIR_TIER; 1 in ELIXIR_ODDS (bosses ten times as often)"));
    for (n, v) in [("herb units", herb), ("ore units", ore), ("essence units", essence)] {
        exact.push((n, if boss { None } else { Some(mat_p(v)) }, "loot::MATERIALS of the ring x Materials knob (one unit, never mode-scaled); bosses add config::boss_materials stacks of random size, measured only"));
    }
    let pick = |name: &str, h: &Haul| -> u32 {
        match name {
            "gear pieces" => h.gear,
            "Elixir of Fortune" => h.fortune,
            "potions" => h.potions,
            "gold pouch" => h.pouch,
            "stat elixir" => h.elixirs,
            "herb units" => h.mats[0],
            "ore units" => h.mats[1],
            "essence units" => h.mats[2],
            "rare gear (T7+)" => h.rare,
            "untiered pieces" => h.untiered,
            _ => h.set,
        }
    };
    let how = format!("measured (kernel simulation, {kills} real kills through World::hurt_monster and World::roll_loot, permadeath looter, seed {seed})");
    for (what, ex, src) in exact.iter().copied().chain([("rare gear (T7+)", None, "needs the tier spread of item::drop_for: measured only"), ("untiered pieces", None, "measured only"), ("set pieces", None, "measured only")]) {
        let xs: Vec<u32> = hauls.iter().map(|h| pick(what, h)).collect();
        let (m, se) = mean_se(&xs);
        // The z score's error: the sample's, or (none seen) the exact chance's own, sqrt(p(1-p)/n).
        let se_z = if se > 0.0 { se } else { (ex.unwrap_or(0.0) * (1.0 - ex.unwrap_or(0.0).min(1.0)) / xs.len() as f64).sqrt() };
        let (exs, z) = match ex {
            Some(e) => (fmt(e * 1000.0), if se_z > 0.0 { fmt((m - e) / se_z) } else if (m - e).abs() < 1e-12 { "0".into() } else { "inf".into() }),
            None => (String::new(), String::new()),
        };
        let note = if ex.is_none() && !src.contains("measured only") && gear_copies.is_none() && what == "gear pieces" { "gear categories have different mode percentages: no single exact figure" } else { "" };
        rows.push(format!("{},{},{},{},{},{},{},{},{},{},{},{},{}", enemy_id, boss, ring, kills, seed, q(what), fmt(m * 1000.0), fmt(se * 1000.0), exs, z, q(&how), q(if ex.is_some() { src } else { "" }), q(if ex.is_none() { src } else { note })));
    }
    // Acquisition, in kills: how many kills until the first piece of each kind, measured on
    // this seed's sequence, beside the exact mean wait (1 / chance) where the chance is exact.
    for (what, ex, _) in exact.iter().copied().filter(|e| e.0 == "gear pieces" || e.0 == "stat elixir").chain([("rare gear (T7+)", None, "")]) {
        let first = hauls.iter().position(|h| pick(what, h) > 0).map(|k| k as f64 + 1.0);
        let exact_wait = ex.filter(|&e| e > 0.0 && e <= 1.0 && what != "gear pieces" || (what == "gear pieces" && !boss)).and_then(|e| if e > 0.0 { Some(1.0 / e.min(1.0)) } else { None });
        rows.push(format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{}",
            enemy_id,
            boss,
            ring,
            kills,
            seed,
            q(&format!("kills until the first {what}")),
            first.map_or(String::new(), fmt),
            "",
            exact_wait.map_or(String::new(), fmt),
            "",
            q(&how),
            q(if exact_wait.is_some() { "1 / exact chance a kill (mean of a geometric wait; one seeded sequence will differ)" } else { "" }),
            q(if first.is_none() { "none in this run" } else { "a single seeded sequence: an acquisition time in kills, not seconds" })
        ));
    }
}

// ---- Economy: a residents-only world ----------------------------------------------------------------

const ECON_HEADER: &str = "seed,residents,warmup_s,measured_s,metric,value,units,measurement,notes";

fn economy_rows(seed: u64, residents: u32, warm_s: u32, run_s: u32, rows: &mut Vec<String>) {
    let mut h = Harness::new(WorldConfig::for_seats(seed, residents), Arc::new(Content::shipped()), 0);
    h.mature();
    for _ in 0..secs(warm_s) {
        h.step();
    }
    let gear_held = |h: &Harness| -> u64 {
        let gear = |g: &Gear| item::item(*g).is_some_and(|it| it.slot <= item::RING);
        h.world.chars.iter().filter(|c| c.kind == Kind::Resident).map(|c| (c.equip.iter().filter(|g| gear(g)).count() + c.pack.iter().filter(|g| gear(g)).count() + h.world.vaults[c.id as usize].iter().filter(|g| gear(g)).count()) as u64).sum()
    };
    let (l0, g0, d0, k0) = (h.world.ledger, gear_held(&h), h.world.chars.iter().map(|c| c.deaths as u64).sum::<u64>(), h.world.monsters.iter().filter(|m| m.respawn_at != 0).count());
    let _ = k0;
    let supply0 = h.world.money_supply();
    for _ in 0..secs(run_s) {
        h.step();
    }
    h.world.audit().expect("the books balance");
    let l1 = h.world.ledger;
    let hours = run_s as f64 / 3600.0;
    let how = format!("measured (kernel simulation, residents (bots) only, no players and no admin activity, seed {seed})");
    let mut push = |metric: &str, v: f64, units: &str, note: &str| rows.push(format!("{seed},{residents},{warm_s},{run_s},{metric},{},{},{},{}", fmt(v), q(units), q(&how), q(note)));
    push("gold_minted_per_hour", (l1.gold_minted - l0.gold_minted) as f64 / hours, "gold per simulated hour", "World ledger gold_minted, difference over the measured time");
    push("gold_burned_per_hour", (l1.gold_burned - l0.gold_burned) as f64 / hours, "gold per simulated hour", "World ledger gold_burned");
    push("money_supply_change", (h.world.money_supply() - supply0) as f64, "gold", "minted minus burned over the measured time");
    for k in 0..ITEM_COUNT {
        let (mi, bu) = (l1.minted[k] - l0.minted[k], l1.burned[k] - l0.burned[k]);
        if mi > 0 || bu > 0 {
            push(&format!("{}_minted_per_hour", ITEM_NAMES[k].to_lowercase().replace(' ', "_")), mi as f64 / hours, "units per simulated hour", "World ledger minted (stackable goods only: the ledger tracks these by kind)");
            push(&format!("{}_burned_per_hour", ITEM_NAMES[k].to_lowercase().replace(' ', "_")), bu as f64 / hours, "units per simulated hour", "World ledger burned");
        }
    }
    let g1 = gear_held(&h);
    push("resident_gear_held_start", g0 as f64, "pieces", "worn, carried and banked gear of all residents at the start of the measured time");
    push("resident_gear_held_end", g1 as f64, "pieces", "the same at the end; gear has no per-copy ledger, so gross creation and destruction of gear are not measured, only this net change");
    push("resident_deaths_per_hour", (h.world.chars.iter().map(|c| c.deaths as u64).sum::<u64>() - d0) as f64 / hours, "deaths per simulated hour", "");
}

// ---- Running in parallel ---------------------------------------------------------------------------

/// `f(0..n)` on every core, results in order (the output does not depend on the cores).
fn par<T: Send, F: Fn(usize) -> T + Sync>(n: usize, f: F) -> Vec<T> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out: Vec<std::sync::Mutex<Option<T>>> = (0..n).map(|_| std::sync::Mutex::new(None)).collect();
    // `LOTL_BENCH_THREADS` caps the threads (a shared machine); default every core.
    let most = std::env::var("LOTL_BENCH_THREADS").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(usize::MAX).max(1);
    let cores = std::thread::available_parallelism().map_or(4, |c| c.get()).min(most).min(n.max(1));
    std::thread::scope(|s| {
        for _ in 0..cores {
            s.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if i >= n {
                    break;
                }
                let r = f(i);
                *out[i].lock().unwrap() = Some(r);
            });
        }
    });
    out.into_iter().map(|m| m.into_inner().unwrap().unwrap()).collect()
}

/// `LOTL_BENCH_CLASSES=1,12`: only these class ids (a quick look; the full run leaves it unset).
fn only_classes() -> Option<Vec<u8>> {
    std::env::var("LOTL_BENCH_CLASSES").ok().map(|v| v.split(',').filter_map(|x| x.trim().parse().ok()).collect())
}

fn full_matrix() -> bool {
    std::env::var("LOTL_BENCH_FULL").map_or(true, |v| v != "0")
}

/// Pull a metric's value back out of a row (for the summaries).
fn value_of(rows: &[String], metric: &str) -> Option<f64> {
    rows.iter().find(|r| r.split(',').any(|f| f == metric)).and_then(|r| {
        let f: Vec<&str> = split_csv(r);
        let i = f.iter().position(|x| *x == metric)?;
        f.get(i + 1)?.parse().ok()
    })
}

fn split_csv(r: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut start, mut quoted) = (0, false);
    for (i, ch) in r.char_indices() {
        match ch {
            '"' => quoted = !quoted,
            ',' if !quoted => {
                out.push(&r[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&r[start..]);
    out
}

// ---- Tests that pin the harness ---------------------------------------------------------------------

/// Every playable class, mid gear and build: hurts the dummy with the scripted controller, and
/// kills a danger-1 grey wolf (mortal, potions) inside 30 s.
#[test]
fn every_playable_class_hurts_and_kills() {
    assert_eq!(PLAYABLE.len(), 20, "twenty playable classes");
    let (content, dk) = bench_content();
    let bad: Vec<String> = par(PLAYABLE.len(), |k| {
        let c = PLAYABLE[k];
        let l = Loadout::new(&content, c, Stage::Mid, Build::Mid, Kit::Tiered).unwrap();
        let mut w = arena(&content, SEED);
        let me = w.terrain.realm();
        let id = hero(&mut w, &l, SEED, me);
        let at = [V2::new(me.x + tenths(25), me.y)];
        let m = dummy(&mut w, dk, 2, at[0]);
        let mut done = 0;
        for t in 0..SETTLE + 5 * TICK_HZ {
            if t >= SETTLE {
                control(&mut w, id, &[], STILL, t);
            }
            w.step();
            done += refill(&mut w, &[m], &at);
        }
        let mut w = arena(&content, SEED);
        let id = hero(&mut w, &l, SEED, me);
        let wolf = spawn(&mut w, enemy(&content, "grey-wolf"), 1, 1, V2::new(me.x, me.y - tiles(6)));
        let mut t = 0;
        while t < 30 * TICK_HZ && w.monsters[wolf].respawn_at == 0 {
            control(&mut w, id, &[], FIGHT, t);
            w.step();
            t += 1;
        }
        let killed = w.monsters[wolf].respawn_at != 0;
        if done > 0 && killed { String::new() } else { format!("{}: dummy damage {done}, wolf killed {killed}", class(c).name) }
    })
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect();
    assert!(bad.is_empty(), "{bad:?}");
}

/// The same measurement twice gives the same rows: the runs are seeded, nothing else.
#[test]
fn a_measurement_repeats_exactly() {
    let (content, dk) = bench_content();
    let l = Loadout::new(&content, PRIEST_CLASS, Stage::Early, Build::Mid, Kit::Tiered).unwrap();
    let (mut a, mut b) = (Vec::new(), Vec::new());
    single(&content, dk, &l, true, &mut a);
    single(&content, dk, &l, true, &mut b);
    assert_eq!(a, b);
    assert!(a.iter().all(|r| r.contains("measured (kernel simulation, scripted controller, seed")));
    assert!(value_of(&a, "sustained_dps").unwrap() > 0.0);
}

// ---- Summaries -------------------------------------------------------------------------------------

/// A value from the long rows by class, stage, build, kit and metric.
fn get(rows: &[String], class_id: u8, stage: Stage, build: Build, kit: Kit, metric: &str) -> Option<f64> {
    rows.iter().find_map(|r| {
        let f = split_csv(r);
        let kit_name = f[7].trim_matches('"');
        (f[0] == class_id.to_string() && f[2] == stage.name() && f[4] == build.name() && kit_name == kit.name() && f[10] == metric).then(|| f[11].parse().ok()).flatten()
    })
}

fn cell(v: Option<f64>, digits: usize) -> String {
    v.map_or("-".into(), |v| format!("{v:.digits$}"))
}

const NOTES: &str = "# Class benchmark notes

Measured in the deterministic kernel (`crates/kernel/tests/class_bench.rs`) with the game's own
combat, status, device, loot and ledger code. See docs/class-benchmarks.md for the method.

## What every row is

- `measurement` says how the value was obtained: a kernel simulation, which controller (the
  scripted controller, or the resident brain for dungeon clears), and the seed or seeds.
- The scripted controller is a fixed policy, not optimal play and not a human: it aims at the
  nearest enemy it can hurt, holds fire, keeps 70% of its weapon's reach (1.5 to 6 tiles;
  in a form whose attack is another shot, such as a Druid's wolf or bear, within that shot's
  reach, closing in even in the stand-still runs), circles in fights that can kill it, casts
  its ability when ready and useful, and drinks a health potion below 35% health where potions
  are allowed.
- No network, no latency, no client prediction: the kernel alone.

## Not measured (left out rather than estimated)

- Human play: dodging, positioning, target choice and ability timing better or worse than the
  fixed policy.
- Prestige picks and class mastery (both 0 in every build); enchantments and rarity (every
  item is plain, Common, as `item::weapon`/`armor`/`ability`/`ring` make it); pets; food.
- Dungeon clears in every combination: nine of the 22 dungeons (two early, three mid, four end), parties
  of four of one class at the mid build only, the resident brain playing them; mixed parties
  and the other 13 dungeons are not run.
- Boss health growing with the party (`PARTY_HP_PCT`): bosses here are fought in the open
  realm, where it does not apply; the dungeon runs have it.
- Gold and items over time for players: the economy run is residents (bots) only. Gear has no
  per-copy ledger, so only the net change of the gear residents hold is reported, not gross
  creation and destruction of gear.
- Acquisition time in seconds: kills until a first drop are measured on one seeded sequence;
  turning them into hours would need a kill rate per player, which is a projection and is
  not given.
- Boss and dungeon materials: their stack sizes are counted (measured) but no exact figure is
  given for bosses.
";

fn write_notes() {
    std::fs::write(out_dir().join("notes.md"), NOTES).expect("notes");
}

// ---- The measurement runs ----------------------------------------------------------------------------

/// Damage, burst, mana, crowd control, healing, buffs, mobility, survivability and kill times
/// for every class and loadout of the matrix (`LOTL_BENCH_FULL=0` for the reduced one). Run:
/// `cargo test --release -p lw-kernel --test class_bench class_combat -- --ignored --nocapture`
#[test]
#[ignore]
fn class_combat() {
    let t0 = std::time::Instant::now();
    let (content, dk) = bench_content();
    let ls = matrix(&content, full_matrix());
    let res = par(ls.len(), |i| {
        let l = &ls[i];
        let (mut c, mut s, mut k) = (Vec::new(), Vec::new(), Vec::new());
        let one = single(&content, dk, l, true, &mut c);
        single(&content, dk, l, false, &mut c);
        multi(&content, dk, l, one, &mut c);
        support(&content, dk, l, &mut c);
        mobility(&content, dk, l, &mut c);
        survival(&content, l, &mut s);
        kills(&content, l, &mut k);
        (c, s, k)
    });
    let mut all = (Vec::new(), Vec::new(), Vec::new());
    for (c, s, k) in res {
        all.0.extend(c);
        all.1.extend(s);
        all.2.extend(k);
    }
    write_csv("class_combat.csv", ROW_HEADER, &all.0);
    write_csv("class_survival.csv", ROW_HEADER, &all.1);
    write_csv("class_kill_times.csv", ROW_HEADER, &all.2);
    write_notes();
    // The summary table for docs/class-benchmarks.md.
    let mut md = vec![
        format!("Measured: kernel simulation, scripted controller, seed {SEED}. {} loadouts.", ls.len()),
        String::new(),
        "| Class | DPS T2 | DPS T5 | DPS T10 | T10 max build | Class set | Untiered | Weapon only T10 | 5 targets T10 | Best 3 s T10 | Mana / 1k dmg | Ally healing / s | CC / min | Move tiles / s | Survives pack (s) |".to_string(),
        "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|".to_string(),
    ];
    let both: Vec<String> = all.0.iter().chain(&all.1).cloned().collect();
    for &c in PLAYABLE.iter() {
        let e = |m: &str| get(&both, c, Stage::End, Build::Mid, Kit::Tiered, m);
        md.push(format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            class(c).name,
            cell(get(&both, c, Stage::Early, Build::Mid, Kit::Tiered, "sustained_dps"), 0),
            cell(get(&both, c, Stage::Mid, Build::Mid, Kit::Tiered, "sustained_dps"), 0),
            cell(e("sustained_dps"), 0),
            cell(get(&both, c, Stage::End, Build::Max, Kit::Tiered, "sustained_dps"), 0),
            cell(get(&both, c, Stage::End, Build::Mid, Kit::Set, "sustained_dps"), 0),
            cell(get(&both, c, Stage::End, Build::Mid, Kit::Ut, "sustained_dps"), 0),
            cell(e("sustained_dps_weapon_only"), 0),
            cell(e("aoe_dps_5_targets"), 0),
            cell(e("burst_best_3s"), 0),
            cell(e("mana_per_1000_damage"), 1),
            cell(e("healing_ally_per_s"), 1),
            cell(e("enemy_cc_applications_per_min"), 1),
            cell(e("move_tiles_per_s"), 2),
            cell(e("time_to_death_s"), 1),
        ));
    }
    std::fs::write(out_dir().join("summary_combat.md"), md.join("\n") + "\n").unwrap();
    println!("{}", md.join("\n"));
    println!("class_combat: {} loadouts in {:.0} s", ls.len(), t0.elapsed().as_secs_f64());
}

/// Boss success and death rates: every loadout of the matrix against the shipped bosses of its
/// gear stage, `BOSS_SEEDS` seeded attempts each. Run:
/// `cargo test --release -p lw-kernel --test class_bench class_bosses -- --ignored --nocapture`
#[test]
#[ignore]
fn class_bosses() {
    let t0 = std::time::Instant::now();
    let (content, _) = bench_content();
    let ls = matrix(&content, full_matrix());
    let jobs: Vec<(usize, usize)> = ls.iter().enumerate().flat_map(|(i, l)| BOSSES.iter().enumerate().filter(|(_, b)| b.0 == l.stage).map(move |(b, _)| (i, b))).collect();
    let res = par(jobs.len(), |j| {
        let (li, bi) = jobs[j];
        let (l, (_, boss, dungeon)) = (&ls[li], BOSSES[bi]);
        let runs: Vec<Attempt> = (0..BOSS_SEEDS).map(|k| fight_boss(&content, std::slice::from_ref(l), boss, dungeon, 1000 + k)).collect();
        let (mut a, mut s) = (Vec::new(), Vec::new());
        boss_rows(l, boss, dungeon, dungeon_of(&content, dungeon), &runs, &mut a, &mut s);
        (a, s, summarize(&runs).0)
    });
    let (mut a, mut s) = (Vec::new(), Vec::new());
    for (x, y, _) in &res {
        a.extend(x.iter().cloned());
        s.extend(y.iter().cloned());
    }
    write_csv("class_boss_attempts.csv", ROW_HEADER, &a);
    write_csv("class_boss_summary.csv", ROW_HEADER, &s);
    write_notes();
    let mut md = vec![
        format!("Measured: kernel simulation, scripted controller, {BOSS_SEEDS} seeded attempts per cell (seeds 1000-{}), alone, {BOSS_LIMIT_S} s limit, potions allowed. Success rate (deaths in the attempts).", 1000 + BOSS_SEEDS - 1),
        String::new(),
    ];
    let mut head = "| Class |".to_string();
    let mut line = "|---|".to_string();
    let cols: Vec<(Stage, Build, Kit, &str)> = BOSSES.iter().filter(|b| b.0 != Stage::End).map(|b| (b.0, Build::Mid, Kit::Tiered, b.1)).chain(BOSSES.iter().filter(|b| b.0 == Stage::End).flat_map(|b| [(Stage::End, Build::Mid, Kit::Tiered, b.1), (Stage::End, Build::Max, Kit::Tiered, b.1)])).collect();
    for (st, b, _, boss) in &cols {
        head += &format!(" {boss} T{} {} |", st.tier(), b.name());
        line += "---|";
    }
    md.push(head);
    md.push(line);
    for &c in PLAYABLE.iter() {
        let mut r = format!("| {} |", class(c).name);
        for (st, b, k, boss) in &cols {
            let rate = get(&s, c, *st, *b, *k, &format!("{boss}_success_rate"));
            let deaths = get(&s, c, *st, *b, *k, &format!("{boss}_deaths_total"));
            r += &format!(" {} ({}) |", rate.map_or("-".into(), |v| format!("{:.0}%", v * 100.0)), cell(deaths, 0));
        }
        md.push(r);
    }
    std::fs::write(out_dir().join("summary_bosses.md"), md.join("\n") + "\n").unwrap();
    println!("{}", md.join("\n"));
    println!("class_bosses: {} cells, {} fights in {:.0} s", jobs.len(), jobs.len() as u64 * BOSS_SEEDS, t0.elapsed().as_secs_f64());
}

const GROUP_HEADER: &str = "party_size,classes,gear_stage,tier,build,boss,seed,metric,value,units,measurement,notes";

/// Group scaling: parties of 1, 3 and 5 of mixed classes against the same bosses, seeded
/// attempts. Run:
/// `cargo test --release -p lw-kernel --test class_bench group_scaling -- --ignored --nocapture`
#[test]
#[ignore]
fn group_scaling() {
    let t0 = std::time::Instant::now();
    let (content, _) = bench_content();
    let parties: [&[u8]; 3] = [&[KNIGHT], &[KNIGHT, PRIEST_CLASS, ARCHER], &[KNIGHT, PRIEST_CLASS, ARCHER, MAGE, WARRIOR]];
    let jobs: Vec<(usize, usize)> = (0..parties.len()).flat_map(|p| (0..BOSSES.len()).filter(|&b| BOSSES[b].0 != Stage::Early).map(move |b| (p, b))).collect();
    let res = par(jobs.len(), |j| {
        let (pi, bi) = jobs[j];
        let (stage, boss, dungeon) = BOSSES[bi];
        let party: Vec<Loadout> = parties[pi].iter().map(|&c| Loadout::new(&content, c, stage, Build::Mid, Kit::Tiered).unwrap()).collect();
        let names = parties[pi].iter().map(|&c| class(c).name).collect::<Vec<_>>().join(" + ");
        let (tier, danger) = dungeon_of(&content, dungeon);
        let runs: Vec<Attempt> = (0..BOSS_SEEDS).map(|k| fight_boss(&content, &party, boss, dungeon, 1000 + k)).collect();
        let note = format!("{boss} ({dungeon} tier {tier} danger {danger}) in the open; boss health does not grow with the party outside a dungeon; scripted controller with potions; {BOSS_LIMIT_S} s limit");
        let mut rows = Vec::new();
        let base = |seed: &str| format!("{},{},{},{},{},{},{}", party.len(), q(&names), stage.name(), stage.tier(), Build::Mid.name(), boss, seed);
        for (k, a) in runs.iter().enumerate() {
            let seed = 1000 + k as u64;
            let how = measured(seed);
            for (m, v, u) in [("cleared", a.cleared as u8 as f64, "1 cleared, 0 not"), ("time_s", a.secs, "seconds"), ("deaths", a.deaths as f64, "deaths in the party"), ("damage_taken", a.lost as f64, "health, whole party")] {
                rows.push(format!("{},{m},{},{},{},{}", base(&seed.to_string()), fmt(v), q(u), q(&how), q(&note)));
            }
        }
        let (rate, mean, deaths, left) = summarize(&runs);
        let seeds = format!("1000-{}", 1000 + BOSS_SEEDS - 1);
        let how = format!("measured (kernel simulation, scripted controller, seeds {seeds})");
        for (m, v, u) in [("success_rate", rate, "share of attempts cleared"), ("mean_clear_s", mean, "seconds (cleared attempts only)"), ("deaths_total", deaths as f64, "deaths over the attempts"), ("mean_boss_health_left_pct", left, "percent")] {
            if !v.is_nan() {
                rows.push(format!("{},{m},{},{},{},{}", base(&seeds), fmt(v), q(u), q(&how), q(&note)));
            }
        }
        println!("{names} vs {boss}: success {:.0}%, mean clear {mean:.1} s, deaths {deaths}", rate * 100.0);
        rows
    });
    write_csv("group_scaling.csv", GROUP_HEADER, &res.concat());
    println!("group_scaling: {:.0} s", t0.elapsed().as_secs_f64());
}

/// Whole-dungeon clears by parties of four of one class, played by the resident brain (the
/// bots' own policy), nine dungeons over the three gear stages, mid build, `DUNGEON_SEEDS`
/// worlds each. Run:
/// `cargo test --release -p lw-kernel --test class_bench dungeon_clears -- --ignored --nocapture`
#[test]
#[ignore]
fn dungeon_clears() {
    let t0 = std::time::Instant::now();
    let (content, _) = bench_content();
    let jobs: Vec<(u8, usize)> = PLAYABLE.iter().filter(|&&c| only_classes().map_or(true, |o| o.contains(&c))).flat_map(|&c| (0..DUNGEONS.len()).map(move |d| (c, d))).collect();
    let res = par(jobs.len(), |j| {
        let (c, d) = jobs[j];
        let (stage, dungeon) = DUNGEONS[d];
        let l = Loadout::new(&content, c, stage, Build::Mid, Kit::Tiered).unwrap();
        let (tier, danger) = dungeon_of(&content, dungeon);
        let (mut rows, mut sum) = (Vec::new(), Vec::new());
        let mut runs = Vec::new();
        for k in 0..DUNGEON_SEEDS {
            let seed = 0xD000 + c as u64 * 64 + d as u64 * 4 + k;
            let (cleared, secs_run, deaths, left) = dungeon_clear(&content, &l, dungeon, seed, 900);
            runs.push(Attempt { cleared, secs: secs_run as f64, deaths, lost: 0, boss_left_pct: left as f64 });
            let how = format!("measured (kernel simulation, resident brain controller, party of four, seed {seed})");
            let note = format!("{dungeon} (tier {tier}, danger {danger}): four {} in this loadout, played by the resident brain, boss health grown for the party (PARTY_HP_PCT); 900 s limit; {}", class(c).name, if cleared { "cleared" } else { "not cleared" });
            for (m, v, u) in [("cleared", cleared as u8 as f64, "1 cleared, 0 not"), ("time_s", secs_run as f64, "seconds"), ("deaths", deaths as f64, "deaths in the party"), ("boss_health_left_pct", left as f64, "percent (0 when cleared)")] {
                rows.push(l.row_as(&seed.to_string(), &how, &format!("{dungeon}_{m}"), v, u, &note));
            }
        }
        let (rate, mean, deaths, left) = summarize(&runs);
        let seeds = format!("{}-{}", 0xD000 + c as u64 * 64 + d as u64 * 4, 0xD000 + c as u64 * 64 + d as u64 * 4 + DUNGEON_SEEDS - 1);
        let how = format!("measured (kernel simulation, resident brain controller, party of four, seeds {seeds})");
        let note = format!("{dungeon} (tier {tier}, danger {danger}): four {}, resident brain, {DUNGEON_SEEDS} worlds", class(c).name);
        for (m, v, u) in [("success_rate", rate, "share of runs cleared"), ("mean_clear_s", mean, "seconds (cleared runs only)"), ("deaths_total", deaths as f64, "deaths over the runs"), ("mean_boss_health_left_pct", left, "percent")] {
            if !v.is_nan() {
                sum.push(l.row_as(&seeds, &how, &format!("{dungeon}_{m}"), v, u, &note));
            }
        }
        (rows, sum)
    });
    let (mut rows, mut sum) = (Vec::new(), Vec::new());
    for (r, s) in res {
        rows.extend(r);
        sum.extend(s);
    }
    write_csv("dungeon_clears.csv", ROW_HEADER, &rows);
    write_csv("dungeon_clear_summary.csv", ROW_HEADER, &sum);
    let mut md = vec![format!("Measured: kernel simulation, resident brain controller (the bots' own policy, not the scripted controller), parties of four of one class, mid build, {DUNGEON_SEEDS} worlds per cell. Share cleared (deaths over the runs)."), String::new()];
    md.push(format!("| Class |{}", DUNGEONS.iter().map(|d| format!(" {} T{} |", d.1, d.0.tier())).collect::<String>()));
    md.push(format!("|---|{}", "---|".repeat(DUNGEONS.len())));
    for &c in PLAYABLE.iter() {
        let mut r = format!("| {} |", class(c).name);
        for (st, d) in DUNGEONS {
            let rate = get(&sum, c, st, Build::Mid, Kit::Tiered, &format!("{d}_success_rate"));
            let deaths = get(&sum, c, st, Build::Mid, Kit::Tiered, &format!("{d}_deaths_total"));
            r += &format!(" {} ({}) |", rate.map_or("-".into(), |v| format!("{:.0}%", v * 100.0)), cell(deaths, 0));
        }
        md.push(r);
    }
    std::fs::write(out_dir().join("summary_dungeons.md"), md.join("\n") + "\n").unwrap();
    println!("{}", md.join("\n"));
    println!("dungeon_clears: {} cells in {:.0} s", jobs.len(), t0.elapsed().as_secs_f64());
}

/// Seeded kills through the real `World::roll_loot` beside the exact per-1000 chances, for two
/// ordinary enemies and two bosses at realm rings 1, 10 and 20; and kills until a first drop.
/// Run: `cargo test --release -p lw-kernel --test class_bench loot_measured_vs_exact -- --ignored --nocapture`
#[test]
#[ignore]
fn loot_measured_vs_exact() {
    let t0 = std::time::Instant::now();
    let content = Arc::new(Content::shipped());
    let jobs: Vec<(&str, u8)> = ["grey-wolf", "orc-skullcrusher", "old-grizzly", "patient-zero"].iter().flat_map(|&e| [1u8, 10, 20].map(|r| (e, r))).collect();
    let rows = par(jobs.len(), |j| {
        let (e, ring) = jobs[j];
        let boss = content.monster(enemy(&content, e)).boss;
        let mut rows = Vec::new();
        loot_rows(&content, e, ring, if boss { 50_000 } else { 100_000 }, 0x1007 + j as u64, &mut rows);
        rows
    });
    let rows = rows.concat();
    let worst = rows.iter().filter_map(|r| split_csv(r)[9].parse::<f64>().ok()).fold(0.0f64, |a, z| a.max(z.abs()));
    write_csv("loot_measured_vs_exact.csv", LOOT_HEADER, &rows);
    println!("loot: largest |z| between measured and exact {worst:.2}; {:.0} s", t0.elapsed().as_secs_f64());
}

/// Gold and stackable goods minted and burned per simulated hour in a world of residents
/// (bots) only: no players, no admin activity. Run:
/// `cargo test --release -p lw-kernel --test class_bench economy_residents -- --ignored --nocapture`
#[test]
#[ignore]
fn economy_residents() {
    let t0 = std::time::Instant::now();
    let rows = par(2, |k| {
        let mut rows = Vec::new();
        economy_rows(107 + k as u64, 100, 300, 3600, &mut rows);
        rows
    });
    write_csv("economy_residents.csv", ECON_HEADER, &rows.concat());
    println!("economy: {:.0} s", t0.elapsed().as_secs_f64());
}

// ---- Loot: the live configuration against the candidate (S42) ---------------------------------
//
// Austin's directive sections 2 and 5: the same kills, seed for seed, under `loot::LIVE` (the game
// today) and `loot::CANDIDATE` (the proposal, off in the game), for each character mode and two
// legitimate loot builds, in the realm at dangers 1-20 and in every non-legendary dungeon, enemy
// by enemy. The kills go through the game's own `World::hurt_monster` and `World::roll_loot`; the
// two configurations see the same rolls (common random numbers), so a difference between them
// is the configuration's and not chance's. Beside each measured figure, the exact one where the
// chance is closed-form. Per hour is a projection: per-kill (or per-run) measurements times
// measured kill and clear rates of a few classes, labelled as such.

/// What a kill left the looter, sorted the way the comparison counts it. Materials are not
/// counted (no configuration changes them).
#[derive(Default, Clone, Copy)]
struct Take {
    kills: u64,
    /// Tiered equipment (not Untiered, not set pieces), from any source.
    tiered: u64,
    tiered_sq: u64,
    /// Of those, pieces whose own tier is 8 or more.
    high: u64,
    high_sq: u64,
    /// Tiered pieces by rarity (Common to Divine).
    rarity: [u64; 5],
    /// Tiered pieces with at least one enchantment.
    enchanted: u64,
    /// Untiered pieces (set pieces apart), and set pieces.
    ut: u64,
    set: u64,
    /// Untiered and set pieces by rarity.
    ut_rarity: [u64; 5],
    /// Health potions and Elixirs of Fortune.
    potions: u64,
    potions_sq: u64,
    /// Any other item (stat elixirs, gold pouches, eggs, plans, keys).
    other: u64,
    /// Every item that is not a material.
    items: u64,
    items_sq: u64,
}

impl Take {
    fn add(&mut self, o: &Take) {
        self.kills += o.kills;
        (self.tiered, self.tiered_sq, self.high, self.high_sq) = (self.tiered + o.tiered, self.tiered_sq + o.tiered_sq, self.high + o.high, self.high_sq + o.high_sq);
        for r in 0..5 {
            self.rarity[r] += o.rarity[r];
            self.ut_rarity[r] += o.ut_rarity[r];
        }
        (self.enchanted, self.ut, self.set, self.other) = (self.enchanted + o.enchanted, self.ut + o.ut, self.set + o.set, self.other + o.other);
        (self.potions, self.potions_sq, self.items, self.items_sq) = (self.potions + o.potions, self.potions_sq + o.potions_sq, self.items + o.items, self.items_sq + o.items_sq);
    }
    /// Mean per kill and its standard error, from a sum and a sum of squares.
    fn per_kill(&self, sum: u64, sq: u64) -> (f64, f64) {
        let n = self.kills.max(1) as f64;
        let m = sum as f64 / n;
        let var = ((sq as f64 - n * m * m) / (n - 1.0).max(1.0)).max(0.0);
        (m, (var / n).sqrt())
    }
}

fn take_of(w: &World, who: u32) -> Take {
    let mut t = Take { kills: 1, ..Default::default() };
    for b in w.bags.iter().filter(|b| b.owner == who) {
        for &g in b.items.iter().filter(|&&g| g != 0) {
            if item::material_of(g).is_some() {
                continue;
            }
            let Some(it) = item::item(g) else { continue };
            t.items += 1;
            if it.slot <= item::RING {
                let r = (it.mods.rarity as usize).min(4);
                if lw_kernel::set::of(item::def_id(g)).is_some() {
                    t.set += 1;
                    t.ut_rarity[r] += 1;
                } else if it.untiered() {
                    t.ut += 1;
                    t.ut_rarity[r] += 1;
                } else {
                    t.tiered += 1;
                    t.high += (it.tier >= 8) as u64;
                    t.rarity[r] += 1;
                    t.enchanted += it.mods.ench.iter().any(|e| e.kind != 0) as u64;
                }
            } else if it.slot == item::POTION || g == item::FORTUNE_ELIXIR as Gear {
                t.potions += 1;
            } else {
                t.other += 1;
            }
        }
    }
    (t.tiered_sq, t.high_sq, t.potions_sq, t.items_sq) = (t.tiered * t.tiered, t.high * t.high, t.potions * t.potions, t.items * t.items);
    t
}

/// Kill `kind` once, one blow from `who` standing beside it, as a monster of tier `tier` and
/// danger `danger` in pocket `pocket` (255 the realm; otherwise an open instance's slot, so its
/// dungeon's table, rules and pools apply).
fn kill_at(w: &mut World, who: u32, kind: u16, tier: u8, danger: u8, pocket: u8) -> Take {
    let at = w.chars[who as usize].pos;
    let m = w.spawn_monster(kind, tier, V2::new(at.x + ONE, at.y)) as usize;
    let mm = &mut w.monsters[m];
    (mm.danger, mm.pocket, mm.hp, mm.shield, mm.stun_until) = (danger, pocket, 1, 0, u32::MAX);
    mm.status = [0; status::COUNT];
    w.bags.clear();
    w.strike(m as u32, who, i32::MAX / 4);
    assert!(w.monsters[m].hp <= 0, "the blow kills");
    let t = take_of(w, who);
    w.bags.clear();
    t
}

/// The two loot builds: none, and the most a player can legitimately carry (Fortunate IV on all
/// four worn items, capped at 40%, and an Elixir of Fortune running, 15%).
const LOOT_BUILDS: [&str; 2] = ["plain", "fortunate+fortune"];

/// A world under configuration `cfg` with one Knight looter in `soft` mode wearing loot build
/// `build`.
fn cmp_world(content: &Arc<Content>, cfg: &'static lw_kernel::loot::LootConfig, soft: bool, build: usize, seed: u64) -> (World, u32) {
    let mut w = World::new(WorldConfig::for_seats(seed, 16), content.clone());
    w.sites.clear();
    w.loot = cfg;
    let id = w.add_character(Kind::Visitor, seed, KNIGHT);
    w.set_online(id, true);
    let pos = V2::new(w.terrain.realm().x - tiles(8), w.terrain.realm().y);
    let c = &mut w.chars[id as usize];
    (c.soft, c.pos) = (soft, pos);
    // A full kit (the starter has no ring), so all four items can carry Fortunate.
    c.equip = [item::weapon(KNIGHT, 5), item::ability(KNIGHT, 5), item::armor(KNIGHT, 5), item::ring(HP as u8, 2)];
    c.recompute();
    if build == 1 {
        let k = item::ENCHANTS.iter().position(|e| e.name == "Fortunate").expect("Fortunate") as u8;
        for s in 0..4 {
            let mut it = item::item(c.equip[s]).expect("worn item");
            it.mods.ench[0] = item::Ench { kind: k, grade: 4 };
            c.equip[s] = it.gear();
        }
        c.recompute();
        c.luck = u32::MAX / 2;
    }
    let want = if build == 1 { 100 + 4 * item::LOOT_ENCHANT_MAX as u32 + item::LOOT_BOOST_PCT } else { 100 };
    assert_eq!(w.chars[id as usize].loot_pct(), want, "loot build {}", LOOT_BUILDS[build]);
    (w, id)
}

/// The exact expectation of a kill where it is closed-form: the ring roll's equipment (pieces
/// before the character mode, tiered pieces and T8+ after it), its rarity spread and the potion.
/// Dungeon tables and pools are measured only.
struct Exact {
    pieces: f64,
    tiered: f64,
    high: f64,
    rarity: [f64; 5],
    enchanted: f64,
    potions: f64,
    ring: u8,
    gear_danger: u8,
    gear_bp: u32,
    profile: &'static str,
}

fn rarity_exact(q: lw_kernel::loot::Quality) -> [f64; 5] {
    let mut p = [0.0; 5];
    let mut reach = 1.0;
    for r in q.least as usize..4 {
        let o = q.odds[r] as f64 / lw_kernel::loot::ODDS_SCALE as f64;
        p[r] = reach * (1.0 - o);
        reach *= o;
    }
    p[4] = reach;
    p
}

fn exact_kill(w: &World, who: u32, dungeon: Option<u8>, kind: u16, tier: u8, danger: u8) -> Exact {
    use lw_kernel::loot as lt;
    use lw_kernel::tune as tn;
    let content = &w.content;
    let def = content.monster(kind);
    let (cfg, tune) = (w.loot, w.tune);
    let soft = w.chars[who as usize].soft;
    let rules = cfg.kill_rules(dungeon.map(|d| content.dungeon(d)), kind, def.boss, tier, danger);
    let (gear_bp, potion_bp) = cfg.kill_bp(&rules);
    let boost = if dungeon.is_some() { tune.get(tn::DUNGEON_LOOT).max(1) as u32 } else { 100 };
    let lucky = w.chars[who as usize].loot_pct();
    let luck = tune.boost(tn::B_LOOT) as u32;
    let pieces = if def.boss { 1.0 + (50 * lucky / 100).min(100) as f64 / 100.0 } else { lt::chance_per_10000(gear_bp, boost, lucky, tune.get(tn::GEAR) as u32, luck).min(10_000) as f64 / 10_000.0 };
    // The tier and slot spread of `item::drop_for_q`, and each piece's mode category by its tier.
    let bias = &item::LOOT_BIAS[(def.loot as usize).min(item::LOOT_BIAS.len() - 1)];
    let total: u32 = bias.slots.iter().sum();
    let d = rules.gear_danger;
    let base = item::gear_tier_for(d);
    let (mut tiered, mut high) = (0.0, 0.0);
    for roll in 0..100u32 {
        let t = match roll {
            0..=59 if d > 10 && def.boss => base,
            _ if d > 10 && def.boss => base + 1,
            0..=24 => base.saturating_sub(1),
            25..=89 => base,
            _ => base + 1,
        };
        let cap = if d <= 10 { item::WILD_TOP_TIER + 2 * def.boss as u8 } else { item::MAX_TIER };
        let t = (t + (def.boss && d <= 10) as u8).min(cap);
        for (slot, &wt) in bias.slots.iter().enumerate() {
            let it_tier = match slot {
                0 | 1 => t,
                2 => item::ability_tier_for(t),
                _ => item::ring_tier_for(t),
            };
            let cat = if it_tier >= 7 { tn::M_RARE } else { tn::M_GEAR };
            let p = 0.01 * wt as f64 / total as f64 * copies(tune.mode_pct(soft, cat));
            tiered += p;
            if it_tier >= 8 {
                high += p;
            }
        }
    }
    let rarity = rarity_exact(rules.gear.q);
    let enchanted = if rules.gear.e == lt::Enchants::None { 0.0 } else { 1.0 - rarity[0] };
    let potions = if def.boss { 1.0 } else { lt::chance_per_10000(potion_bp, boost, lucky, tune.get(tn::POTIONS) as u32, luck).min(10_000) as f64 / 10_000.0 };
    let profile = lt::QUALITIES.iter().find(|(_, q)| *q == rules.gear.q).map_or("custom", |(n, _)| *n);
    Exact { pieces, tiered: pieces * tiered, high: pieces * high, rarity, enchanted, potions, ring: rules.ring, gear_danger: d, gear_bp, profile }
}

const CMP_HEADER: &str = "config,mode,build,place,dungeon,enemy,boss,tier,danger,ring_row,gear_danger,gear_bp,gear_profile,kills,seed,metric,measured,std_error,exact,z,units,measurement,exact_source";

/// Per-1000-kill rows of one cell.
#[allow(clippy::too_many_arguments)]
fn cmp_rows(cfg: &str, soft: bool, build: usize, place: &str, dungeon: &str, enemy_id: &str, boss: bool, tier: u8, danger: u8, seed: u64, t: &Take, ex: &Exact, rows: &mut Vec<String>) {
    let how = format!("measured (kernel simulation, {} real kills through World::hurt_monster and World::roll_loot, seed {seed})", t.kills);
    let head = format!("{cfg},{},{},{place},{dungeon},{enemy_id},{boss},{tier},{danger},{},{},{},{},{},{seed}", if soft { "softcore" } else { "permadeath" }, LOOT_BUILDS[build], ex.ring, ex.gear_danger, ex.gear_bp, ex.profile, t.kills);
    let mut push = |metric: &str, m: f64, se: Option<f64>, exact: Option<f64>, units: &str, src: &str| {
        let z = match (exact, se) {
            (Some(e), Some(s)) if s > 0.0 => fmt((m - e) / s),
            (Some(e), Some(_)) if (m - e).abs() < 1e-9 => "0".into(),
            _ => String::new(),
        };
        // Shares to five places: the rarest rarities are a few in ten thousand.
        let f = |v: f64| if units.starts_with("share") { format!("{v:.5}") } else { fmt(v) };
        rows.push(format!("{head},{metric},{},{},{},{z},{},{},{}", f(m), se.map_or(String::new(), f), exact.map_or(String::new(), f), q(units), q(&how), q(src)));
    };
    let k = 1000.0;
    let dun = if dungeon.is_empty() { "" } else { "; plus its dungeon table and pools, measured only (the exact figure is the ring roll alone)" };
    let (m, se) = t.per_kill(t.tiered, t.tiered_sq);
    push("tiered_equipment_per_1000", m * k, Some(se * k), Some(ex.tiered * k), "pieces per 1,000 kills", &format!("ring roll x tier spread x mode copies (loot::chance_per_10000, item::drop_for_q, loot::mode_copies){dun}"));
    let (m, se) = t.per_kill(t.high, t.high_sq);
    push("t8_plus_equipment_per_1000", m * k, Some(se * k), Some(ex.high * k), "tiered pieces of tier 8 or more per 1,000 kills", "the same, pieces whose own tier is 8+");
    push("equipment_drops_before_mode_per_1000", ex.pieces * k, None, Some(ex.pieces * k), "pieces per 1,000 kills", "exact only: ring roll (bosses: one piece and a second at 50% x loot rate)");
    let n = t.tiered.max(1) as f64;
    // A share's error from the exact chance (binomial over the pieces counted).
    for (r, name) in ["common", "uncommon", "rare", "legendary", "divine"].iter().enumerate() {
        let (p, e) = (t.rarity[r] as f64 / n, ex.rarity[r]);
        push(&format!("tiered_share_{name}"), p, Some((e * (1.0 - e) / n).sqrt()), Some(e), "share of tiered pieces", "the quality profile's closed form");
    }
    let (p, e) = (t.enchanted as f64 / n, ex.enchanted);
    push("tiered_enchanted_share", p, Some((e * (1.0 - e) / n).sqrt()), Some(e), "share of tiered pieces", "P(rarity above Common) under the profile's enchant eligibility");
    push("untiered_per_1000", t.ut as f64 / t.kills as f64 * k, None, None, "pieces per 1,000 kills", "measured only");
    push("set_per_1000", t.set as f64 / t.kills as f64 * k, None, None, "pieces per 1,000 kills", "measured only");
    let un = (t.ut + t.set).max(1) as f64;
    push("untiered_and_set_share_rare_or_better", (t.ut_rarity[2] + t.ut_rarity[3] + t.ut_rarity[4]) as f64 / un, None, None, "share of Untiered and set pieces", "measured only");
    let (m, se) = t.per_kill(t.potions, t.potions_sq);
    push("potions_per_1000", m * k, Some(se * k), Some(ex.potions * k), "potions (and Elixirs of Fortune) per 1,000 kills", &format!("ring potion roll (bosses: always one){dun}"));
    push("other_items_per_1000", t.other as f64 / t.kills as f64 * k, None, None, "items per 1,000 kills", "measured only: stat elixirs, pouches, eggs, plans, keys");
    let (m, se) = t.per_kill(t.items, t.items_sq);
    push("items_per_1000", m * k, Some(se * k), None, "items per 1,000 kills (materials apart)", "measured only");
}

/// One cell of the comparison: `kills` kills of each enemy in `kinds` at the place.
struct Cell {
    cfg: usize,
    soft: bool,
    build: usize,
    /// None the realm; Some the dungeon.
    dungeon: Option<u8>,
    /// Enemies and how many of each one opening of the dungeon holds (1 in the realm).
    kinds: Vec<(u16, u32)>,
    tier: u8,
    danger: u8,
}

fn cmp_cells(content: &Content, realm_dangers: &[u8], boss_dangers: &[u8], dungeons: bool) -> Vec<Cell> {
    let wolf = enemy(content, "grey-wolf");
    let grizzly = enemy(content, "old-grizzly");
    let mut places: Vec<(Option<u8>, Vec<(u16, u32)>, u8, u8)> = Vec::new();
    for &d in realm_dangers {
        places.push((None, vec![(wolf, 1)], d, d));
    }
    for &d in boss_dangers {
        places.push((None, vec![(grizzly, 1)], d, d));
    }
    if dungeons {
        for (k, d) in content.dungeons.iter().enumerate().filter(|(_, d)| !d.legendary) {
            places.push((Some(k as u8), Vec::new(), d.tier, d.danger.max(d.tier)));
        }
    }
    let mut out = Vec::new();
    for cfg in 0..lw_kernel::loot::CONFIGS.len() {
        for soft in [false, true] {
            for build in 0..LOOT_BUILDS.len() {
                for (dungeon, kinds, tier, danger) in &places {
                    out.push(Cell { cfg, soft, build, dungeon: *dungeon, kinds: kinds.clone(), tier: *tier, danger: *danger });
                }
            }
        }
    }
    out
}

/// Run one cell: returns its rows and, per enemy, the take (for the projections).
fn cmp_run(content: &Arc<Content>, cell: &Cell, kills: u32, seed: u64) -> (Vec<String>, Vec<(u16, u32, Take)>) {
    let cfg = lw_kernel::loot::CONFIGS[cell.cfg];
    let (mut w, id) = cmp_world(content, cfg, cell.soft, cell.build, seed);
    let (pocket, kinds) = match cell.dungeon {
        None => (255u8, cell.kinds.clone()),
        Some(d) => {
            let at = w.terrain.realm();
            assert!(w.open_instance(d, at, 3600, 0), "open {}", content.dungeon(d).id);
            let slot = w.instances.iter().position(|i| i.open && i.dungeon == d).unwrap();
            let inst = w.instances[slot];
            let mut kinds: Vec<(u16, u32)> = Vec::new();
            for i in inst.first..inst.first + inst.count {
                let k = w.monsters[i as usize].kind;
                match kinds.iter_mut().find(|e| e.0 == k) {
                    Some(e) => e.1 += 1,
                    None => kinds.push((k, 1)),
                }
            }
            (slot as u8, kinds)
        }
    };
    let (mut rows, mut takes) = (Vec::new(), Vec::new());
    let dname = cell.dungeon.map_or(String::new(), |d| content.dungeon(d).id.clone());
    for &(kind, count) in &kinds {
        let def = content.monster(kind);
        let n = if def.boss { kills / 2 } else { kills };
        let mut t = Take::default();
        for _ in 0..n {
            t.add(&kill_at(&mut w, id, kind, cell.tier, cell.danger, pocket));
        }
        let ex = exact_kill(&w, id, cell.dungeon, kind, cell.tier, cell.danger);
        let place = if cell.dungeon.is_some() { "dungeon" } else if def.boss { "realm boss" } else { "realm" };
        cmp_rows(cfg.id, cell.soft, cell.build, place, &dname, &def.id, def.boss, cell.tier, cell.danger, seed, &t, &ex, &mut rows);
        takes.push((kind, count, t));
    }
    (rows, takes)
}

/// The same kills give the same loot under both configurations wherever the candidate changes
/// nothing (the realm up to danger 10), and never less ordinary equipment where it raises the
/// chance (realm danger 11-20: every live drop is a candidate drop too, the same roll).
#[test]
fn candidate_changes_only_what_it_says() {
    let content = Arc::new(Content::shipped());
    let wolf = enemy(&content, "grey-wolf");
    let run = |cfg: &'static lw_kernel::loot::LootConfig, danger: u8| -> Vec<Vec<Gear>> {
        let (mut w, id) = cmp_world(&content, cfg, false, 0, 77);
        (0..400)
            .map(|_| {
                let at = w.chars[id as usize].pos;
                let m = w.spawn_monster(wolf, danger, V2::new(at.x + ONE, at.y)) as usize;
                (w.monsters[m].danger, w.monsters[m].hp) = (danger, 1);
                w.bags.clear();
                w.strike(m as u32, id, i32::MAX / 4);
                let mut got: Vec<Gear> = w.bags.iter().filter(|b| b.owner == id).flat_map(|b| b.items.iter().copied().filter(|&g| g != 0)).collect();
                got.sort_unstable();
                got
            })
            .collect()
    };
    use lw_kernel::loot::{CANDIDATE, LIVE};
    for danger in [1u8, 5, 10] {
        assert!(run(&LIVE, danger) == run(&CANDIDATE, danger), "realm danger {danger}: the candidate changes nothing here");
    }
    let gear = |v: &[Vec<Gear>]| v.iter().flatten().filter(|&&g| item::item(g).is_some_and(|it| it.slot <= item::RING)).count();
    let (live, cand) = (run(&LIVE, 20), run(&CANDIDATE, 20));
    assert!(gear(&cand) > gear(&live), "danger 20: 15% against 11%");
    for (a, b) in live.iter().zip(&cand) {
        for g in a.iter().filter(|&&g| item::item(g).is_some_and(|it| it.slot <= item::RING)) {
            assert!(b.contains(g), "a live drop is a candidate drop too");
        }
    }
}

/// The classes whose measured kill and clear rates the projections use.
const RATE_CLASSES: [&str; 4] = ["Wizard", "Knight", "Archer", "Priest"];
/// Realm dangers the kill rates are measured at, and the gear stage worn there.
const RATE_DANGERS: [(u8, Stage); 5] = [(1, Stage::Early), (5, Stage::Mid), (10, Stage::End), (15, Stage::End), (20, Stage::End)];

/// Seconds to kill `e` alone at `danger` from 7 tiles off (as `kills`), or None.
fn kill_secs(content: &Arc<Content>, l: &Loadout, e: &str, danger: u8) -> Option<f64> {
    let mut w = arena(content, SEED);
    let me = w.terrain.realm();
    let id = hero(&mut w, l, SEED, me);
    let m = spawn(&mut w, enemy(content, e), danger, danger, V2::new(me.x, me.y - tiles(7)));
    let deaths0 = w.chars[id as usize].deaths;
    let mut t = 0;
    while t < 60 * TICK_HZ && w.monsters[m].respawn_at == 0 && w.chars[id as usize].deaths == deaths0 {
        control(&mut w, id, &[], FIGHT, t);
        w.step();
        t += 1;
        if t % TICK_HZ == 0 {
            quiet(&mut w, me, &[m]);
        }
    }
    (w.monsters[m].respawn_at != 0).then(|| t as f64 / TICK_HZ as f64)
}

/// The full comparison. Writes `loot_live_vs_candidate.csv` (per 1,000 kills, measured beside
/// exact), `loot_live_vs_candidate_rates.csv` (measured kill and clear times) and
/// `loot_live_vs_candidate_hourly.csv` (projections) and `loot_live_vs_candidate_per_run.csv` (every
/// non-legendary dungeon, per run) to `LOTL_BENCH_OUT`. `LOTL_CMP_KILLS` sets
/// the kills per enemy and cell (default 50000; bosses half). Run:
/// `cargo test --release -p lw-kernel --test class_bench loot_live_vs_candidate -- --ignored --nocapture`
#[test]
#[ignore]
fn loot_live_vs_candidate() {
    let t0 = std::time::Instant::now();
    let content = Arc::new(Content::shipped());
    let kills: u32 = std::env::var("LOTL_CMP_KILLS").ok().and_then(|v| v.parse().ok()).unwrap_or(50_000);
    let realm: Vec<u8> = (1..=MAX_TIER).collect();
    let cells = cmp_cells(&content, &realm, &[1, 5, 10, 15, 20], true);
    // Seeds by place, not by configuration: both configurations see the same rolls.
    let places = cells.len() / (lw_kernel::loot::CONFIGS.len() * 2 * LOOT_BUILDS.len());
    let res = par(cells.len(), |j| cmp_run(&content, &cells[j], kills, 0x5420 + (j % places) as u64));
    let rows: Vec<String> = res.iter().flat_map(|r| r.0.clone()).collect();
    write_csv("loot_live_vs_candidate.csv", CMP_HEADER, &rows);
    println!("comparison: {} cells, {} rows in {:.0} s", cells.len(), rows.len(), t0.elapsed().as_secs_f64());

    // Measured rates: realm kill times (the class benchmark's enemy pack, one at a time) and
    // dungeon clear times (parties of four, the resident brain), for a few classes.
    let classes: Vec<u8> = RATE_CLASSES.iter().map(|n| *PLAYABLE.iter().find(|&&c| class(c).name == *n).expect("class")).collect();
    let jobs: Vec<(u8, usize)> = classes.iter().flat_map(|&c| (0..RATE_DANGERS.len() + DUNGEONS.len()).map(move |k| (c, k))).collect();
    let rates = par(jobs.len(), |j| {
        let (c, k) = jobs[j];
        if k < RATE_DANGERS.len() {
            let (danger, stage) = RATE_DANGERS[k];
            let l = Loadout::new(&content, c, stage, Build::Mid, Kit::Tiered).unwrap();
            let secs: Vec<f64> = PACK.iter().filter_map(|e| kill_secs(&content, &l, e, danger)).collect();
            (c, k, secs.len() as u32, if secs.is_empty() { f64::NAN } else { secs.iter().sum::<f64>() / secs.len() as f64 })
        } else {
            let (stage, dungeon) = DUNGEONS[k - RATE_DANGERS.len()];
            let l = Loadout::new(&content, c, stage, Build::Mid, Kit::Tiered).unwrap();
            let runs: Vec<f64> = (0..2u64).filter_map(|s| {
                let (cleared, secs, _, _) = dungeon_clear(&content, &l, dungeon, 0xC0DE + s * 97 + c as u64, 900);
                cleared.then_some(secs as f64)
            }).collect();
            (c, k, runs.len() as u32, if runs.is_empty() { f64::NAN } else { runs.iter().sum::<f64>() / runs.len() as f64 })
        }
    });
    let mut rate_rows = Vec::new();
    for &(c, k, n, s) in &rates {
        let (what, place) = if k < RATE_DANGERS.len() {
            ("mean_kill_s", format!("realm danger {} ({} gear)", RATE_DANGERS[k].0, RATE_DANGERS[k].1.name()))
        } else {
            ("mean_clear_s", DUNGEONS[k - RATE_DANGERS.len()].1.to_string())
        };
        let how = if k < RATE_DANGERS.len() { "measured (kernel simulation, scripted controller with potions, seed 107; grey-wolf, renegade-caster and orc-skullcrusher alone from 7 tiles off, approach included, 60 s limit; mean of the ones killed)" } else { "measured (kernel simulation, resident brain, party of four of the class, mid build, 2 worlds, 900 s limit; mean of the runs cleared)" };
        rate_rows.push(format!("{},{},{},{},{},{}", q(class(c).name), q(&place), what, if s.is_nan() { String::new() } else { fmt(s) }, n, q(how)));
    }
    write_csv("loot_live_vs_candidate_rates.csv", "class,place,metric,seconds,count,measurement", &rate_rows);

    // Projections: per kill (realm) or per run (dungeon, every enemy of the opening killed, the
    // character a looter of each) times the measured rate.
    let mut hourly = Vec::new();
    for (j, cell) in cells.iter().enumerate() {
        let cfg = lw_kernel::loot::CONFIGS[cell.cfg].id;
        let mode = if cell.soft { "softcore" } else { "permadeath" };
        let takes = &res[j].1;
        let sum = |f: &dyn Fn(&Take) -> u64| -> f64 { takes.iter().map(|(_, n, t)| *n as f64 * f(t) as f64 / t.kills.max(1) as f64).sum() };
        let per = [sum(&|t| t.tiered), sum(&|t| t.high), sum(&|t| t.ut + t.set), sum(&|t| t.items), sum(&|t| t.enchanted)];
        let (place, unit_s): (String, Vec<(u8, f64)>) = match cell.dungeon {
            None if content.monster(cell.kinds[0].0).boss => continue,
            None => {
                let Some(k) = RATE_DANGERS.iter().position(|r| r.0 == cell.danger) else { continue };
                (format!("realm danger {}", cell.danger), rates.iter().filter(|r| r.1 == k).map(|r| (r.0, r.3)).collect())
            }
            Some(d) => {
                let id = &content.dungeon(d).id;
                let Some(k) = DUNGEONS.iter().position(|x| x.1 == id.as_str()) else { continue };
                (id.clone(), rates.iter().filter(|r| r.1 == RATE_DANGERS.len() + k).map(|r| (r.0, r.3)).collect())
            }
        };
        for (c, s) in unit_s.into_iter().filter(|r| !r.1.is_nan()) {
            let per_hour = 3600.0 / s;
            for (metric, v) in ["tiered_equipment_per_hour", "t8_plus_equipment_per_hour", "untiered_and_set_per_hour", "items_per_hour", "enchanted_tiered_per_hour"].iter().zip(per) {
                hourly.push(format!("{cfg},{mode},{},{},{},{metric},{},{},{}", LOOT_BUILDS[cell.build], q(&place), q(class(c).name), fmt(v * per_hour), fmt(per_hour), q(if cell.dungeon.is_some() { "projected: measured loot per run (every enemy of one opening killed, the character a looter of each) x 3600 / measured clear time; no travel, queue or downtime" } else { "projected: measured loot per kill x 3600 / measured kill time (back to back, no search or travel: an upper bound)" })));
            }
        }
    }
    write_csv("loot_live_vs_candidate_hourly.csv", "config,mode,build,place,class,metric,value,kills_or_runs_per_hour,measurement", &hourly);
    // Per dungeon run: every enemy of one opening killed once, the character a looter of each.
    let mut runs = Vec::new();
    for (j, cell) in cells.iter().enumerate().filter(|(_, c)| c.dungeon.is_some()) {
        let d = content.dungeon(cell.dungeon.unwrap());
        let takes = &res[j].1;
        let cast = takes.iter().map(|(k, n, _)| format!("{} x{n}", content.monster(*k).id)).collect::<Vec<_>>().join("; ");
        let sum = |f: &dyn Fn(&Take) -> u64| -> f64 { takes.iter().map(|(_, n, t)| *n as f64 * f(t) as f64 / t.kills.max(1) as f64).sum() };
        let tiered = sum(&|t| t.tiered);
        let rare_up = sum(&|t| t.rarity[2] + t.rarity[3] + t.rarity[4]);
        for (metric, v) in [("tiered_equipment", tiered), ("t8_plus_equipment", sum(&|t| t.high)), ("tiered_rare_or_better", rare_up), ("tiered_enchanted", sum(&|t| t.enchanted)), ("untiered", sum(&|t| t.ut)), ("set", sum(&|t| t.set)), ("potions", sum(&|t| t.potions)), ("other_items", sum(&|t| t.other)), ("items", sum(&|t| t.items))] {
            runs.push(format!("{},{},{},{},{},{},{metric},{},{},{}", lw_kernel::loot::CONFIGS[cell.cfg].id, if cell.soft { "softcore" } else { "permadeath" }, LOOT_BUILDS[cell.build], d.id, d.tier, d.danger.max(d.tier), fmt(v), q(&cast), q("measured per kill (loot_live_vs_candidate.csv) x how many of each enemy one opening holds; every enemy killed, the character a looter of each")));
        }
    }
    write_csv("loot_live_vs_candidate_per_run.csv", "config,mode,build,dungeon,tier,danger,metric,per_run,cast,measurement", &runs);
    println!("loot_live_vs_candidate: {:.0} s", t0.elapsed().as_secs_f64());
}

// ---- S53: the corrected survival and kill-time run ------------------------------------------------

/// The S53 leash bound keeps the survival pack in the fight: no enemy drops the character, and
/// the pack is engaged far more of the run than with the old method (Wizard, end gear, mid build).
#[test]
fn s53_survival_stays_in_the_leash() {
    let (content, _) = bench_content();
    let l = matrix(&content, false).into_iter().find(|l| l.class == WIZARD && l.stage == Stage::End && l.build == Build::Mid && l.kit == Kit::Tiered).unwrap();
    let mut rows = Vec::new();
    for m in Method::ALL {
        survival_s53(&content, &l, m, &mut rows);
    }
    let v = |m: &str| value_of(&rows, m).unwrap();
    for m in Method::ALL {
        let x = m.suffix();
        println!("{m:?}: alive {} s, engaged {}%, lost/s {}, lost/engaged s {}, losses {}", v(&format!("time_to_death_s{x}")), v(&format!("pack_engaged_pct{x}")), v(&format!("damage_taken_per_s{x}")), v(&format!("damage_taken_per_engaged_s{x}")), v(&format!("target_losses{x}")));
    }
    // The leash no longer ends the chase: a pack enemy may still drop its target now and then
    // for other reasons, but not every few seconds as before.
    assert!(v("target_losses_s53") * 10.0 < v("target_losses"), "{rows:?}");
    assert!(v("pack_engaged_pct_s53") > 90.0 && v("pack_engaged_pct") < 60.0, "{rows:?}");
}

/// Old rows (`metric` -> value) for one loadout key from an earlier run's CSV, if
/// `LOTL_BENCH_PREV` names its folder.
fn prev_rows(file: &str) -> Vec<Vec<String>> {
    let Ok(dir) = std::env::var("LOTL_BENCH_PREV") else { return Vec::new() };
    let Ok(text) = std::fs::read_to_string(std::path::Path::new(&dir).join(file)) else { return Vec::new() };
    text.lines().skip(1).map(|r| split_csv(r).into_iter().map(|x| x.trim_matches('"').to_string()).collect()).collect()
}

fn prev_find<'a>(rows: &'a [Vec<String>], l: &Loadout, metric: &str) -> Option<&'a Vec<String>> {
    rows.iter().find(|r| r.len() > 14 && r[0] == l.class.to_string() && r[2] == l.stage.name() && r[4] == l.build.name() && r[7] == l.kit.name() && r[10] == metric)
}

fn prev_get(rows: &[Vec<String>], l: &Loadout, metric: &str) -> Option<f64> {
    prev_find(rows, l, metric).and_then(|r| r[11].parse().ok())
}

/// S53 (2026-12-15): the survival and kill-time rows again with the corrected method, beside the
/// old method. Survival: the old method (rerun; it must give the earlier rows exactly), the
/// leash bound alone, the bound with the target and ability rules, and that with the dodge.
/// Kill times: the corrected method with and without the dodge (the old rows are the earlier
/// `class_kill_times.csv`; `LOTL_BENCH_PREV` names its folder for the summary). Writes
/// `class_survival_s53.csv`, `class_kill_times_s53.csv` and `summary_s53.md`. Run:
/// `LOTL_BENCH_PREV=/path/to/earlier/run cargo test --release -p lw-kernel --test class_bench class_survival_kills_s53 -- --ignored --nocapture`
#[test]
#[ignore]
fn class_survival_kills_s53() {
    let t0 = std::time::Instant::now();
    let (content, _) = bench_content();
    let ls = matrix(&content, full_matrix());
    let res = par(ls.len(), |i| {
        let l = &ls[i];
        let (mut s, mut k) = (Vec::new(), Vec::new());
        for m in Method::ALL {
            survival_s53(&content, l, m, &mut s);
        }
        kills_s53(&content, l, Method::Rules, &mut k);
        kills_s53(&content, l, Method::Dodge, &mut k);
        (s, k)
    });
    let mut all = (Vec::new(), Vec::new());
    for (s, k) in res {
        all.0.extend(s);
        all.1.extend(k);
    }
    write_csv("class_survival_s53.csv", ROW_HEADER, &all.0);
    write_csv("class_kill_times_s53.csv", ROW_HEADER, &all.1);
    let prev_k = prev_rows("class_kill_times.csv");
    let prev_s = prev_rows("class_survival.csv");
    let mut md = vec![
        format!("Measured: kernel simulation, scripted controller, seed {SEED}. {} loadouts. S53 method correction (2026-12-15).", ls.len()),
        String::new(),
        "Survival: grey wolf, renegade caster and orc skullcrusher at the stage's danger, never dying, no potions, 120 s. Old = the method before S53 (rerun); S53 = leash bound + threat target + Stasis rule; +dodge = the same with the human-like dodge. Engaged = mean share of the run each pack enemy targets the character.".to_string(),
        String::new(),
        "| Class | Stage | Old: alive (s) | Old: engaged % | Old: lost / s alive | Bound only: alive (s) | S53: alive (s) | S53: engaged % | S53: lost / engaged s | S53+dodge: alive (s) | S53+dodge: lost / engaged s |".to_string(),
        "|---|---|---|---|---|---|---|---|---|---|---|".to_string(),
    ];
    let mut mismatch = 0;
    for &c in PLAYABLE.iter() {
        for st in [Stage::Early, Stage::Mid, Stage::End] {
            let g = |m: &str| get(&all.0, c, st, Build::Mid, Kit::Tiered, m);
            md.push(format!("| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |", class(c).name, st.name(), cell(g("time_to_death_s"), 1), cell(g("pack_engaged_pct"), 0), cell(g("damage_taken_per_s"), 1), cell(g("time_to_death_s_s53_bound"), 1), cell(g("time_to_death_s_s53"), 1), cell(g("pack_engaged_pct_s53"), 0), cell(g("damage_taken_per_engaged_s_s53"), 1), cell(g("time_to_death_s_s53_dodge"), 1), cell(g("damage_taken_per_engaged_s_s53_dodge"), 1)));
        }
    }
    // The old method must give the earlier rows exactly.
    for l in &ls {
        if let (Some(a), Some(b)) = (prev_get(&prev_s, l, "time_to_death_s"), get(&all.0, l.class, l.stage, l.build, l.kit, "time_to_death_s")) {
            if (a - b).abs() > 0.002 {
                mismatch += 1;
            }
        }
    }
    md.push(String::new());
    md.push(format!("Old-method rerun against the earlier class_survival.csv: {} loadouts compared, {mismatch} differ.", if prev_s.is_empty() { 0 } else { ls.len() }));
    md.push(String::new());
    md.push("Kill times: each pack enemy alone at dangers 1, 5, 10, 15, 20 (15 fights), potions, 60 s limit. Won = fights the enemy died in; mean = mean kill time over the fights won by all three methods (same fights).".to_string());
    md.push(String::new());
    md.push("| Class | Stage | Old: won /15 | S53: won /15 | S53+dodge: won /15 | Old: died | S53: died | S53+dodge: died | Common fights | Old mean (s) | S53 mean (s) | S53+dodge mean (s) |".to_string());
    md.push("|---|---|---|---|---|---|---|---|---|---|---|---|".to_string());
    for &c in PLAYABLE.iter() {
        for st in [Stage::Early, Stage::Mid, Stage::End] {
            let Some(l) = ls.iter().find(|l| l.class == c && l.stage == st && l.build == Build::Mid && l.kit == Kit::Tiered) else { continue };
            let (mut won, mut died, mut common, mut sum) = ([0u32; 3], [0u32; 3], 0u32, [0f64; 3]);
            for e in PACK {
                for d in [1u8, 5, 10, 15, 20] {
                    let o = [prev_get(&prev_k, l, &format!("kill_{e}_d{d}_outcome")), get(&all.1, c, st, Build::Mid, Kit::Tiered, &format!("kill_{e}_d{d}_outcome_s53")), get(&all.1, c, st, Build::Mid, Kit::Tiered, &format!("kill_{e}_d{d}_outcome_s53_dodge"))];
                    let s = [prev_get(&prev_k, l, &format!("kill_{e}_d{d}_s")), get(&all.1, c, st, Build::Mid, Kit::Tiered, &format!("kill_{e}_d{d}_s_s53")), get(&all.1, c, st, Build::Mid, Kit::Tiered, &format!("kill_{e}_d{d}_s_s53_dodge"))];
                    for k in 0..3 {
                        won[k] += (o[k] == Some(1.0)) as u32;
                        died[k] += (o[k] == Some(-1.0)) as u32;
                    }
                    // Old rows give 0 for "not killed" whatever the reason; the note says which.
                    died[0] += prev_find(&prev_k, l, &format!("kill_{e}_d{d}_outcome")).is_some_and(|r| r[14].contains("character died")) as u32;
                    if s.iter().all(|x| x.is_some()) {
                        common += 1;
                        for k in 0..3 {
                            sum[k] += s[k].unwrap();
                        }
                    }
                }
            }
            let n = common.max(1) as f64;
            md.push(format!("| {} | {} | {} | {} | {} | {} | {} | {} | {} | {:.1} | {:.1} | {:.1} |", class(c).name, st.name(), if prev_k.is_empty() { "-".into() } else { won[0].to_string() }, won[1], won[2], if prev_k.is_empty() { "-".into() } else { died[0].to_string() }, died[1], died[2], common, sum[0] / n, sum[1] / n, sum[2] / n));
        }
    }
    std::fs::write(out_dir().join("summary_s53.md"), md.join("\n") + "\n").unwrap();
    println!("{}", md.join("\n"));
    println!("class_survival_kills_s53: {} loadouts in {:.0} s", ls.len(), t0.elapsed().as_secs_f64());
}

/// Amendment A §3 (2026-12-16): tiered equipment by rarity per realm kill (dangers 1-20, an
/// ordinary wolf; a realm boss at 1/5/10/15/20) and per dungeon run (every enemy of one
/// opening killed once, the character a looter of each), live against the two danger-rarity
/// candidates (`loot::RARITY_A`, `RARITY_B`), permadeath, plain and max-luck builds. Writes
/// `loot_rarity_by_danger.csv` to `LOTL_BENCH_OUT`; `LOTL_CMP_KILLS` per enemy (default
/// 20,000, bosses half). The per-hour projection is in docs/loot-progression-audit.md (these
/// per-kill figures x the measured kill and clear rates of `loot_live_vs_candidate`). Run:
/// `cargo test --release -p lw-kernel --test class_bench loot_rarity_by_danger -- --ignored --nocapture`
#[test]
#[ignore]
fn loot_rarity_by_danger() {
    let t0 = std::time::Instant::now();
    let content = Arc::new(Content::shipped());
    let kills: u32 = std::env::var("LOTL_CMP_KILLS").ok().and_then(|v| v.parse().ok()).unwrap_or(20_000);
    let wolf = enemy(&content, "grey-wolf");
    let grizzly = enemy(&content, "old-grizzly");
    let cfgs: Vec<usize> = ["live", "rarity-a", "rarity-b"].iter().map(|id| lw_kernel::loot::CONFIGS.iter().position(|c| c.id == *id).expect("config")).collect();
    let mut places: Vec<(Option<u8>, Vec<(u16, u32)>, u8, u8)> = Vec::new();
    for d in 1..=MAX_TIER {
        places.push((None, vec![(wolf, 1)], d, d));
    }
    for d in [1u8, 5, 10, 15, 20] {
        places.push((None, vec![(grizzly, 1)], d, d));
    }
    for (k, d) in content.dungeons.iter().enumerate().filter(|(_, d)| !d.legendary) {
        places.push((Some(k as u8), Vec::new(), d.tier, d.danger.max(d.tier)));
    }
    let mut cells = Vec::new();
    for &cfg in &cfgs {
        for build in 0..LOOT_BUILDS.len() {
            for (dungeon, kinds, tier, danger) in &places {
                cells.push(Cell { cfg, soft: false, build, dungeon: *dungeon, kinds: kinds.clone(), tier: *tier, danger: *danger });
            }
        }
    }
    // Seeds by place only: every configuration sees the same rolls.
    let per_cfg = places.len() * LOOT_BUILDS.len();
    let res = par(cells.len(), |j| cmp_run(&content, &cells[j], kills, 0xA3A3 + (j % per_cfg) as u64));
    let mut rows = Vec::new();
    for (j, cell) in cells.iter().enumerate() {
        let takes = &res[j].1;
        let per = |f: &dyn Fn(&Take) -> u64| -> f64 { takes.iter().map(|(_, n, t)| *n as f64 * f(t) as f64 / t.kills.max(1) as f64).sum() };
        let (unit, place) = match cell.dungeon {
            Some(d) => ("run", content.dungeon(d).id.clone()),
            None if content.monster(cell.kinds[0].0).boss => ("kill", format!("realm boss danger {}", cell.danger)),
            None => ("kill", format!("realm danger {}", cell.danger)),
        };
        let r: Vec<String> = (0..5).map(|k| format!("{:.6}", per(&|t| t.rarity[k]))).collect();
        let kills_n: u64 = takes.iter().map(|(_, _, t)| t.kills).sum();
        rows.push(format!("{},{},{},{},{},{:.6},{},{:.6},{}", lw_kernel::loot::CONFIGS[cell.cfg].id, LOOT_BUILDS[cell.build], q(&place), cell.danger, unit, per(&|t| t.tiered), r.join(","), per(&|t| t.ut + t.set), kills_n));
    }
    write_csv("loot_rarity_by_danger.csv", "config,build,place,danger,per,tiered,common,uncommon,rare,legendary,divine,untiered_and_set,kills_measured", &rows);
    println!("loot_rarity_by_danger: {} cells in {:.0} s", cells.len(), t0.elapsed().as_secs_f64());
}
