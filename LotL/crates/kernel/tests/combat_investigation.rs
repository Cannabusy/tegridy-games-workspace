//! Combat investigation (Protocol 107 completion review, section 10): The Architect,
//! Convergence and eight class benchmark flags, measured before any numbers change.
//!
//! Nothing in the game is changed by this file. It builds worlds and characters through the
//! public `World` API, as `class_bench.rs` does, and adds two things of its own:
//!
//! - **Instrumentation**: which enemy attack every hit on a character came from (a hit is
//!   matched to its bullet through `Character::pierced_by` and `Volley::bullet_key`), its
//!   damage after Defence (estimated with `status::damage_taken` from the bullet's damage),
//!   how old the bullet was when it hit, the boss's phase, and what killed each character.
//! - **A skilled scripted controller** (`skilled`): it reads the bullets in flight from the
//!   world's volleys (every bullet is a pure function of its volley, so its path is known the
//!   moment it is drawn), sees telegraphs and ground hazards as the client draws them, ignores
//!   both for a set reaction time, and each tick picks the move (stand, or one of 16
//!   directions) that the predicted bullets hit least over the next half second, preferring
//!   the move that keeps its fighting range. It retreats from an untouchable boss, drinks
//!   potions at half health, casts heals, wards and blinks to escape, and casts Stasis where
//!   the target is not immune. Still a fixed policy, not a human.
//!
//! The baseline controller (`baseline`) is `class_bench.rs`'s `control`, copied word for word
//! so both are measured in the same file. The fast tests pin the harness; the `#[ignore]`
//! ones are the measurement runs and write CSV files to `LOTL_INV_OUT` (default
//! `target/combat-investigation`). `LOTL_INV_THREADS` (default 2) sets the worker threads.
//! docs/combat-investigation.md has the method, the results and what they mean.
//!
//! Run any one of them (each prints its tables and stays under ~15 minutes on two cores):
//! `cargo test --release -p lw-kernel --features investigation --test combat_investigation <name> -- --ignored --nocapture`

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::harness::Harness;
use lw_kernel::item::{self, Gear};
use lw_kernel::monster::Move;
use lw_kernel::status;
use lw_kernel::world::{Command, Kind, World};
use std::collections::BTreeMap;
use std::sync::Arc;

mod bench_dodge;
use bench_dodge::*;

// ---- Output and threads ----------------------------------------------------------------------

fn out_dir() -> std::path::PathBuf {
    let dir = std::env::var("LOTL_INV_OUT").map(std::path::PathBuf::from).unwrap_or_else(|_| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/combat-investigation"));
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

fn q(s: &str) -> String {
    if s.contains(',') || s.contains('"') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// `f(0..n)` on `LOTL_INV_THREADS` threads (default 2), results in order.
fn par<T: Send, F: Fn(usize) -> T + Sync>(n: usize, f: F) -> Vec<T> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out: Vec<std::sync::Mutex<Option<T>>> = (0..n).map(|_| std::sync::Mutex::new(None)).collect();
    let threads = std::env::var("LOTL_INV_THREADS").ok().and_then(|s| s.parse().ok()).unwrap_or(2usize).clamp(1, 16).min(n.max(1));
    std::thread::scope(|s| {
        for _ in 0..threads {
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

/// `LOTL_INV_CLASSES=8,21`: only these class ids (default: every playable class).
fn only_classes() -> Vec<u8> {
    let only: Option<Vec<u8>> = std::env::var("LOTL_INV_CLASSES").ok().map(|s| s.split(',').filter_map(|x| x.trim().parse().ok()).collect());
    PLAYABLE.iter().copied().filter(|c| only.as_ref().map_or(true, |o| o.contains(c))).collect()
}

fn mean(xs: &[f64]) -> f64 {
    if xs.is_empty() { f64::NAN } else { xs.iter().sum::<f64>() / xs.len() as f64 }
}

// ---- Content and arena (as class_bench.rs) ----------------------------------------------------

/// The shipped pack plus two rows of our own: a training dummy (a grey wolf's row without
/// attacks, standing still, radius 0.6 tiles, as in `class_bench.rs`) and a boss-sized dummy
/// (the same with The Architect's radius, 1.1 tiles). Nothing else in the pack is touched.
fn inv_content() -> (Arc<Content>, u16, u16) {
    let mut content = Content::shipped();
    let base = content.monsters.iter().position(|m| m.id == "grey-wolf").expect("grey-wolf row");
    let big_r = content.monsters.iter().find(|m| m.id == "the-architect").expect("the-architect").radius_x10;
    let mut d = content.monsters[base].clone();
    d.id = "bench-dummy".into();
    d.name = "Training Dummy".into();
    d.immune = 0;
    d.phases.truncate(1);
    d.phases[0].attacks.clear();
    d.phases[0].movement = Move::Still;
    d.phases[0].immune = 0;
    (d.enrage, d.stagger) = (None, None);
    let mut big = d.clone();
    big.id = "bench-dummy-boss-size".into();
    big.radius_x10 = big_r;
    content.monsters.push(d);
    content.monsters.push(big);
    content.link().expect("link the pack");
    let n = content.monsters.len() as u16;
    (Arc::new(content), n - 2, n - 1)
}

fn arena(content: &Arc<Content>, seed: u64) -> World {
    let mut w = World::new(WorldConfig::for_seats(seed, 16), content.clone());
    w.sites.clear();
    for m in w.monsters.iter_mut() {
        (m.hp, m.respawn_at) = (0, u32::MAX);
    }
    w
}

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

fn spawn(w: &mut World, kind: u16, tier: u8, danger: u8, at: V2) -> usize {
    let m = w.spawn_monster(kind, tier.clamp(1, MAX_TIER), at) as usize;
    w.monsters[m].danger = danger.clamp(1, MAX_TIER);
    let content = w.content.clone();
    w.monsters[m].hp = w.monsters[m].max_hp(&content);
    m
}

fn dummy(w: &mut World, kind: u16, danger: u8, at: V2) -> usize {
    let m = spawn(w, kind, danger, danger, at);
    w.monsters[m].hp_pct = 65_000;
    let content = w.content.clone();
    w.monsters[m].hp = w.monsters[m].max_hp(&content);
    m
}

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

fn dungeon_of(content: &Content, id: &str) -> (u8, u8) {
    let d = content.dungeons.iter().find(|d| d.id == id).unwrap_or_else(|| panic!("dungeon {id}"));
    (d.tier, d.danger.max(d.tier))
}

// ---- Kits ---------------------------------------------------------------------------------------

#[derive(Clone)]
struct Kit {
    class: u8,
    equip: [Gear; 4],
    level: u16,
    elixirs: Elixirs,
    label: String,
    /// Live tuning knobs set on the world this kit is put into (DR-12 candidates).
    tune: Vec<(usize, i32)>,
}

impl Kit {
    /// Tiered gear of tier `t` (ring T/2, ability capped at its own top tier by `item::ability`),
    /// at level 20 with every elixir (`max`) or half of each (the bench's mid build at end gear).
    fn tiered(class: u8, t: u8, max: bool) -> Kit {
        let equip = [item::weapon(class, t), item::ability(class, t), item::armor(class, t), item::ring(HP as u8, (t / 2).min(item::RING_MAX_TIER))];
        Kit::of(class, equip, max, &format!("T{t} tiered, {} build", if max { "max" } else { "mid" }))
    }

    fn of(class: u8, equip: [Gear; 4], max: bool, label: &str) -> Kit {
        let elixirs = std::array::from_fn(|k| if max { elixir_cap(class, k) } else { elixir_cap(class, k) / 2 });
        Kit { class, equip, level: MAX_LEVEL, elixirs, label: label.into(), tune: Vec::new() }
    }

    /// The class's own four-piece set, if it has one (as `class_bench.rs`).
    fn set(content: &Content, class: u8, max: bool) -> Option<Kit> {
        let mut k = Kit::tiered(class, item::MAX_TIER, max);
        let own = content.sets.iter().find(|s| s.pieces.len() == 4 && s.pieces.iter().all(|&d| item::item(item::def_gear(d)).is_some_and(|it| it.untiered() && it.fits(class, it.slot))))?;
        for &d in &own.pieces {
            let it = item::item(item::def_gear(d))?;
            k.equip[it.slot as usize] = it.gear();
        }
        k.label = format!("class set, {} build", if max { "max" } else { "mid" });
        Some(k)
    }

    /// The first Untiered weapon, ability and armour of the class's families, tiered ring (as
    /// `class_bench.rs`'s untiered kit), mid build.
    fn ut(class: u8) -> Kit {
        let mut k = Kit::tiered(class, item::MAX_TIER, false);
        let fam = [item::WEAPON_FAMILY[class as usize], item::ABILITY_FAMILY[class as usize], item::ARMOR_FAMILY[class as usize]];
        for (slot, f) in [(item::WEAPON, fam[0]), (item::ABILITY, fam[1]), (item::ARMOR, fam[2])] {
            if let Some(g) = item::ut(slot, f, 0).filter(|&g| item::item(g).is_some_and(|it| it.fits(class, slot) || (slot == item::WEAPON && item::wields(class, it.kind)))) {
                k.equip[slot as usize] = g;
            }
        }
        k.label = "untiered kit, mid build".into();
        k
    }

    /// The same with the ability item in style `s` (0 the standard one).
    fn style(mut self, s: u8) -> Kit {
        self.equip[1] |= item::Mods { variant: s, ..Default::default() }.pack();
        if s > 0 {
            self.label = format!("{}, {}", self.label, worn_name(self.class, self.equip[1]));
        }
        self
    }

    fn names(&self) -> String {
        self.equip.iter().map(|&g| item::item(g).map_or("-".to_string(), |i| i.name())).collect::<Vec<_>>().join(" / ")
    }
}

fn worn_name(class: u8, g: Gear) -> &'static str {
    item::worn_ability(class, g).name
}

/// A character wearing `k` at `at`, full health and mana, nothing on it, the starting potions.
fn hero(w: &mut World, k: &Kit, seed: u64, at: V2) -> u32 {
    for &(i, v) in &k.tune {
        if i == BEAR_DAZE {
            w.econ_cfg.bear_daze = v != 0;
        } else if i == INSPIRED_FLAG {
            w.econ_cfg.inspired_dmg = v != 0;
        } else if i == WOLF_C_FLAG {
            w.econ_cfg.druid_wolf_c = v != 0;
        } else if i == BEAR_C_FLAG {
            w.econ_cfg.druid_bear_c = v != 0;
        } else if i == REGEN_FLAG {
            w.econ_cfg.regen_after_hurt = v != 0;
        } else {
            w.tune.set(i, v);
        }
    }
    let id = w.add_character(Kind::Visitor, seed, k.class);
    w.set_online(id, true);
    w.grant_maturity(id, k.level, item::MAX_TIER.min(MAX_WEAPON));
    let c = &mut w.chars[id as usize];
    c.equip = k.equip;
    c.elixirs = k.elixirs;
    c.recompute();
    (c.hp, c.mp, c.pos, c.last_pos) = (c.max_hp(), c.max_mp(), at, at);
    c.status = [0; status::COUNT];
    id
}

// ---- The baseline controller: class_bench.rs's `control`, word for word ------------------------

#[derive(Clone, Copy)]
struct Policy {
    moves: bool,
    circle: bool,
    potions: bool,
    dummy: bool,
    dash: bool,
}

const STILL: Policy = Policy { moves: false, circle: false, potions: false, dummy: true, dash: false };
const FIGHT: Policy = Policy { moves: true, circle: true, potions: true, dummy: false, dash: false };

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

fn baseline(w: &mut World, id: u32, allies: &[u32], pol: Policy, t: u32) {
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
    let form_reach = content.form(c.form).and_then(|f| f.weapon).map(|(s, _, _)| content.shot(s).range());
    let reach = form_reach.unwrap_or_else(|| item::weapon_reach(&content, c.class, c.equip[0]));
    let mut hold = (reach * 7 / 10).clamp(tiles(3) / 2, tiles(6));
    if form_reach.is_some() {
        hold = hold.min(reach);
    }
    let tgt = target(w, c.pos);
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
    w.chars[id as usize].input = input;
    if pol.potions && c.hp * 100 < c.max_hp() * 35 && c.potion_cd == 0 && c.inv[POTION] > 0 {
        w.command(id, Command::UsePotion);
    }
}

// ---- The skilled controller -------------------------------------------------------------------

// `Skill`, its presets, the bullet tracks, `move_danger` and `dodge` are in `bench_dodge/`
// (shared with `class_bench.rs` since S53).

/// The skilled policy for one character this tick. `tr` are the bullets in view (shared by a
/// party, computed once a tick).
fn skilled(w: &mut World, id: u32, allies: &[u32], sk: &Skill, tr: &[Track], t: u32) {
    skilled_focus(w, id, allies, sk, tr, t, None);
}

/// `skilled` with the party's chosen target (`focus`, when it lives) in place of the nearest
/// enemy, and (only then) a way round walls when the target is behind one (DR-12 route
/// controller). With `focus` None it is exactly `skilled`.
fn skilled_focus(w: &mut World, id: u32, allies: &[u32], sk: &Skill, tr: &[Track], t: u32, focus: Option<usize>) {
    let content = w.content.clone();
    let tick = w.tick;
    let c = w.chars[id as usize];
    if !c.alive() {
        return;
    }
    let mut input = c.input;
    (input.fire, input.ability, input.mv) = (false, false, None);
    let form_reach = content.form(c.form).and_then(|f| f.weapon).map(|(s, _, _)| content.shot(s).range());
    let reach = form_reach.unwrap_or_else(|| item::weapon_reach(&content, c.class, c.equip[0]));
    let mut hold = (reach * 85 / 100).clamp(tiles(3) / 2, tiles(9));
    if form_reach.is_some() {
        hold = hold.min(reach * 8 / 10);
    }
    // The nearest enemy that can be hurt within 20 tiles (`target`); if that is an untouchable
    // boss, the nearest one that can be hurt within 40 tiles (a boss's anchors may stand far
    // apart in a hall).
    let focus = focus.filter(|&m| w.monsters[m].respawn_at == 0 && w.monsters[m].hp > 0);
    let mut tgt = focus.or_else(|| target(w, c.pos));
    if focus.is_none() && tgt.is_some_and(|m| w.monsters[m].state(&content, tick) == 2) {
        if let Some(o) = w.monsters.iter().enumerate().filter(|(_, m)| m.respawn_at == 0 && m.hp > 0 && m.state(&content, tick) != 2 && m.pos.dist2(c.pos) < sq(tiles(40))).min_by_key(|(_, m)| m.pos.dist2(c.pos)).map(|(i, _)| i) {
            tgt = Some(o);
        }
    }
    let a = c.ability();
    let (cost, _) = w.tune.ability_cost(item::ability_cost(c.class, c.equip[1]));
    let mut dist = Fx::MAX;
    let mut desired = None;
    let mut untouchable = false;
    if let Some(m) = tgt {
        let mm = &w.monsters[m];
        untouchable = mm.state(&content, tick) == 2;
        let at = mm.pos;
        dist = (c.pos.dist2(at) as f64).sqrt() as Fx;
        input.aim = c.pos.angle_to(at);
        input.fire = !untouchable;
        input.reach = (dist / (ONE / 4)).clamp(0, 255) as u8;
        // Nothing to hurt: keep out of the reach of most of its attacks until it can be hurt.
        let want = if untouchable { tiles(sk.back_off) } else { hold };
        if sk.moves {
            desired = if dist > want + ONE / 2 {
                Some(input.aim)
            } else if dist < want - ONE / 2 {
                Some(input.aim.wrapping_add(HALF))
            } else {
                None
            };
            // A chosen target behind a wall: walk round it (the nearest-enemy policy never
            // picks one it cannot see past, so this only changes the route controller).
            if focus.is_some() && (dist > want + ONE / 2 || !w.terrain.line_open(c.pos, at, 0, false)) && !w.terrain.line_open(c.pos, at, CHAR_RADIUS, true) {
                desired = route_dir(w, c.pos, at).or(desired);
                input.fire = input.fire && w.terrain.line_open(c.pos, at, 0, false);
            }
        }
    }
    // Dodge: the desired move if nothing predicted hits it, else the least-hit move, nearest to
    // the desired one.
    let mut hz = Vec::new();
    w.senses().hazards_near(c.pos, &mut hz);
    hz.retain(|h| h.len > 0 && h.age as u32 >= sk.react);
    let mine: Vec<&Track> = tr.iter().filter(|t| t.pts[0].dist2(c.pos) <= sq(tiles(9))).collect();
    let mut mine: Vec<Track> = mine.into_iter().map(|t| Track { key: t.key, pts: t.pts.clone(), alive: t.alive, reach: t.reach, dmg: t.dmg }).collect();
    if sk.attention > 0 && mine.len() > sk.attention {
        mine.sort_by_key(|t| t.pts[0].dist2(c.pos));
        mine.truncate(sk.attention);
    }
    let near: Vec<(V2, Fx)> = w.monsters.iter().enumerate().filter(|(i, m)| m.respawn_at == 0 && m.hp > 0 && Some(*i) != tgt && m.pos.dist2(c.pos) < sq(tiles(8))).map(|(_, m)| (m.pos, content.monster(m.kind).radius())).collect();
    let want_d = move_danger(w, &c, desired, &mine, &hz, &near);
    let mut best = (want_d, 0u32, desired);
    if want_d > 0 {
        let mut consider = |mv: Option<Angle>| {
            let gap = match (mv, desired) {
                (Some(x), Some(d)) => angle_gap(x, d),
                (None, None) => 0,
                _ => 20000,
            };
            let d = move_danger(w, &c, mv, &mine, &hz, &near);
            if (d, gap) < (best.0, best.1) {
                best = (d, gap, mv);
            }
        };
        consider(None);
        for k in 0..16u32 {
            consider(Some((k * 4096) as Angle));
        }
    }
    input.mv = best.2;
    let in_danger = best.0 > 0;
    // Between choices, and on a lapse, the last move is kept.
    let roll = lw_kernel::rng::mix(w.cfg.seed ^ (id as u64) << 40 ^ tick as u64) % 100;
    if (sk.every > 1 && (tick + id) % sk.every != 0) || (roll as u32) < sk.lapse_pct {
        input.mv = c.input.mv;
    }
    // The ability.
    let engaged = tgt.is_some() && !untouchable && dist <= reach.max(a.reach) + ONE;
    let me = c.smask();
    let hurt = |h: i32, max: i32| h * 100 < max * 75;
    let someone_hurt = hurt(c.hp, c.max_hp()) || allies.iter().any(|&o| {
        let x = &w.chars[o as usize];
        x.alive() && hurt(x.hp, x.max_hp()) && x.pos.dist2(c.pos) <= sq(a.heal_radius.max(ONE))
    });
    let damaging = (a.dmg > 0 || a.dmg_per_level > 0) && (a.shots > 0 || !a.device.is_empty() || a.leech > 0);
    // Stasis shuts its target away from damage: cast it only where it will not land (pure damage)
    // or on an add while hurt (to stop its fire).
    let stasis = a.on_hit.0 == status::STASIS;
    let tgt_immune = tgt.is_some_and(|m| {
        let mm = &w.monsters[m];
        content.monster(mm.kind).immune_to(mm.phase as usize, a.on_hit.0)
    });
    let control_cast = a.shots > 0 && a.on_hit.0 != NO_STATUS && (!stasis || tgt_immune || hurt(c.hp, c.max_hp()));
    let heals = a.heal > 0 && a.leech == 0 && a.ward == 0;
    let ward = a.ward > 0 && !status::has(me, status::WARDED) && (in_danger || someone_hurt);
    let form_ok = !sk.no_form && !a.form.0.is_empty() && c.form == 0;
    let buff = (a.on_self.0 != NO_STATUS && !status::has(me, a.on_self.0)) || (a.on_allies.0 != NO_STATUS && !status::has(me, a.on_allies.0)) || form_ok || (!a.device.is_empty() && !damaging);
    let blink_escape = a.blink > 0 && in_danger && best.0 >= 2 * c.max_hp() as i64;
    let dash_only = a.blink > 0 && !damaging && !(a.shots > 0 && a.on_hit.0 != NO_STATUS) && !heals && a.ward == 0 && a.on_self.0 == NO_STATUS && a.on_allies.0 == NO_STATUS && a.form.0.is_empty() && a.device.is_empty();
    let mut want = (engaged && (damaging || control_cast || buff || ward)) || (heals && someone_hurt) || ward;
    if !a.form.0.is_empty() && sk.no_form {
        want = false;
    }
    if stasis && !control_cast {
        want = false;
    }
    if a.blink > 0 {
        // A step or dash goes the safest way when shots are coming, else (a damaging dash)
        // at the target as usual; a movement-only step is kept for escapes.
        if blink_escape {
            want = true;
            input.aim = best.2.unwrap_or(input.aim.wrapping_add(HALF));
            input.reach = 255;
        } else if dash_only || in_danger {
            want = false;
        } else {
            // A dash at the target stops at the held distance, not on top of it (a step aimed
            // at the target's centre lands inside a boss's bullet spawn).
            input.reach = ((dist - hold).max(0) / (ONE / 4)).clamp(0, 255) as u8;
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
    let _ = t;
    w.chars[id as usize].input = input;
    if c.hp * 100 < c.max_hp() * 50 && c.potion_cd == 0 && c.inv[POTION] > 0 {
        w.command(id, Command::UsePotion);
    }
}

#[derive(Clone, Copy, Debug)]
enum Ctl {
    Baseline,
    Skilled(Skill),
}

impl Ctl {
    fn name(&self) -> String {
        match self {
            Ctl::Baseline => "baseline (class_bench control)".into(),
            Ctl::Skilled(s) if s.lapse_pct > 0 || s.every > 1 => format!("human-like (reaction {} ms, a choice every {} ms, {}% lapses{}{})", s.react * 1000 / TICK_HZ, s.every * 1000 / TICK_HZ, s.lapse_pct, if s.attention > 0 { format!(", {} nearest bullets", s.attention) } else { String::new() }, if s.no_form { ", no forms" } else { "" }),
            Ctl::Skilled(s) => format!("skilled (reaction {} ms{})", s.react * 1000 / TICK_HZ, if s.no_form { ", no forms" } else { "" }),
        }
    }
}

/// One tick of `ctl` for every living character of `ids`.
fn drive(w: &mut World, ids: &[u32], ctl: Ctl, t: u32) {
    match ctl {
        Ctl::Baseline => {
            for &i in ids {
                let others: Vec<u32> = ids.iter().copied().filter(|&o| o != i).collect();
                baseline(w, i, &others, FIGHT, t);
            }
        }
        Ctl::Skilled(sk) => {
            let alive: Vec<u32> = ids.iter().copied().filter(|&i| w.chars[i as usize].alive()).collect();
            if alive.is_empty() {
                return;
            }
            let (sx, sy) = alive.iter().fold((0i64, 0i64), |a, &i| (a.0 + w.chars[i as usize].pos.x as i64, a.1 + w.chars[i as usize].pos.y as i64));
            let centre = V2::new((sx / alive.len() as i64) as Fx, (sy / alive.len() as i64) as Fx);
            let spread = alive.iter().map(|&i| w.chars[i as usize].pos.dist2(centre)).max().unwrap_or(0);
            let tr = tracks(w, centre, (spread as f64).sqrt() as Fx + tiles(10), &sk);
            for &i in &alive {
                let others: Vec<u32> = ids.iter().copied().filter(|&o| o != i).collect();
                skilled(w, i, &others, &sk, &tr, t);
            }
        }
    }
}

// ---- Hit attribution ----------------------------------------------------------------------------

/// What hit a character this tick, by enemy attack: `(label, estimated damage after Defence,
/// bullet age in ticks, telegraphed)`.
fn hits_this_tick(w: &World, id: u32, before: &[u32; PIERCE_MEMORY], mask: status::Mask, boss: Option<usize>) -> Vec<(String, i64, u32, bool)> {
    let c = &w.chars[id as usize];
    let content = &w.content;
    let new: Vec<u32> = c.pierced_by.iter().copied().filter(|k| *k != 0 && !before.contains(k)).collect();
    let mut out = Vec::new();
    for key in new {
        for v in w.volleys.iter().filter(|v| v.hostile) {
            if let Some(b) = (0..v.count).find(|&b| v.bullet_key(b) == key) {
                let _ = b;
                let sd = content.shot(v.shot);
                let def = if sd.armor_pierce { 0 } else { c.stats[DEF] as i32 + content.form(c.form).map_or(0, |f| f.def_add as i32) };
                let taken = status::damage_taken(v.dmg, def, mask) as i64;
                let (label, warned) = attack_label(content, w, v.shot, v.count, boss);
                out.push((label, taken, w.tick.saturating_sub(v.start), warned));
                break;
            }
        }
    }
    out
}

/// "<shot> x<count>", with the boss's phase when its current phase has that attack (same shot
/// and bullet count; an add's attack with the same shot and another count is not the boss's),
/// and whether that phase telegraphs it.
fn attack_label(content: &Content, w: &World, shot: u16, count: u8, boss: Option<usize>) -> (String, bool) {
    let name = &content.shot(shot).id;
    let mut warned = false;
    let mut phase = String::new();
    if let Some(b) = boss {
        let m = &w.monsters[b];
        let def = content.monster(m.kind);
        if let Some(p) = def.phases.get(m.phase as usize) {
            warned = p.attacks.iter().any(|a| a.shot == shot && a.count == count && a.warn > 0);
            if p.attacks.iter().any(|a| a.shot == shot && a.count == count) {
                phase = format!(" (boss phase {})", m.phase + 1);
            }
        }
    }
    (format!("{name} x{count}{phase}"), warned)
}

// ---- Boss fights, instrumented ------------------------------------------------------------------

#[derive(Clone, Default, Debug)]
struct Fight {
    cleared: bool,
    secs: f64,
    deaths: u32,
    boss_left_pct: f64,
    /// Deepest boss phase reached (1-based).
    phase: u8,
    enraged: bool,
    /// Damage taken (estimated after Defence) and hits, by attack label.
    taken: BTreeMap<String, (i64, u32, u32)>,
    /// Hits whose bullet was under 6 ticks (0.2 s) old.
    quick_hits: u32,
    hits: u32,
    /// Health lost that no bullet explains: ground hazards (rift tears) and the rest.
    ground: i64,
    /// What each death's last tick held (labels of the hits that tick, or "ground/other").
    killers: Vec<String>,
    /// Damage dealt to the boss and to its adds.
    dealt_boss: i64,
    dealt_adds: i64,
    /// Ticks in each boss phase, and ticks the boss could not be hurt.
    phase_ticks: [u32; 8],
    untouchable_ticks: u32,
    /// Health lost in each boss phase.
    phase_taken: [i64; 8],
    /// Character-ticks with the boss hurtable and within the character's weapon reach.
    in_reach_ticks: u32,
    alive_ticks: u32,
    potions: u32,
}

/// `party` against `boss` in the open, 7 tiles north, at its dungeon's danger, with the boss's
/// health grown for the party as in its dungeon when `party_hp`. Everyone runs `ctl`; potions
/// allowed; until the boss or the whole party is dead or `limit_s` pass.
fn fight(content: &Arc<Content>, party: &[Kit], boss: &str, dungeon: &str, seed: u64, ctl: Ctl, party_hp: bool, limit_s: u32) -> Fight {
    let (tier, danger) = dungeon_of(content, dungeon);
    let mut w = arena(content, seed);
    let me = w.terrain.realm();
    let ids: Vec<u32> = party.iter().enumerate().map(|(k, l)| hero(&mut w, l, seed * 31 + k as u64, V2::new(me.x + tiles(k as i32 % 3 - 1), me.y + tiles(k as i32 / 3)))).collect();
    let m = spawn(&mut w, enemy(content, boss), tier.min(MAX_TIER), danger, V2::new(me.x, me.y - tiles(7)));
    // In the open the world sets every monster's health percent to the realm's once a second,
    // so a party's share is held here each tick (keeping the boss's share of its health).
    let hold = party_hp.then(|| lw_kernel::world::party_hp_pct(party.len()));
    if let Some(pct) = hold {
        w.monsters[m].hp_pct = pct;
        w.monsters[m].hp = w.monsters[m].max_hp(content);
    }
    run_fight(&mut w, &ids, m, ctl, limit_s, Some(me), hold)
}

/// The fight loop, instrumented: `ids` against monster `m` (and its adds) until `m` or the
/// whole party is dead or `limit_s` pass. `quiet_at`: in the open, put away anything else
/// that comes up near there once a second.
fn run_fight(w: &mut World, ids: &[u32], m: usize, ctl: Ctl, limit_s: u32, quiet_at: Option<V2>, hold_pct: Option<u16>) -> Fight {
    let content = &w.content.clone();

    let deaths0: Vec<u32> = ids.iter().map(|&i| w.chars[i as usize].deaths).collect();
    let pots0: u32 = ids.iter().map(|&i| w.chars[i as usize].inv[POTION]).sum();
    let mut f = Fight { phase: 1, ..Default::default() };
    let (mut t, mut low) = (0u32, 100.0f64);
    let alive = |w: &World| ids.iter().zip(&deaths0).any(|(&i, &d)| w.chars[i as usize].deaths == d);
    let def = content.monster(w.monsters[m].kind).clone();
    while t < limit_s * TICK_HZ && w.monsters[m].respawn_at == 0 && alive(w) {
        if let Some(pct) = hold_pct {
            let b = &mut w.monsters[m];
            if b.hp_pct != pct && b.hp > 0 {
                b.hp = (b.hp as i64 * pct as i64 / b.hp_pct.max(1) as i64).max(1) as i32;
                b.hp_pct = pct;
            }
        }
        drive(w, ids, ctl, t);
        let before: Vec<([u32; PIERCE_MEMORY], status::Mask, i32, u32)> = ids.iter().map(|&i| {
            let c = &w.chars[i as usize];
            (c.pierced_by, c.smask(), c.hp, c.deaths)
        }).collect();
        let (boss_hp0, pct0) = (w.monsters[m].hp, w.monsters[m].hp_pct);
        let adds0: i64 = w.monsters.iter().filter(|x| x.master == m as u32 && x.respawn_at == 0).map(|x| x.hp as i64).sum();
        let phase = w.monsters[m].phase as usize;
        let untouch = w.monsters[m].state(content, w.tick) == 2;
        for &i in ids {
            let c = &w.chars[i as usize];
            if c.alive() {
                f.alive_ticks += 1;
                if !untouch && c.pos.dist2(w.monsters[m].pos) <= sq(item::weapon_reach(content, c.class, c.equip[0]) + def.radius()) {
                    f.in_reach_ticks += 1;
                }
            }
        }
        w.step();
        t += 1;
        f.phase_ticks[phase.min(7)] += 1;
        f.untouchable_ticks += untouch as u32;
        if w.monsters[m].respawn_at == 0 {
            // A health-percent change this tick rescales the health it had (not damage).
            let hp0 = if w.monsters[m].hp_pct != pct0 { (boss_hp0 as i64 * w.monsters[m].hp_pct as i64 / pct0.max(1) as i64) as i32 } else { boss_hp0 };
            f.dealt_boss += (hp0 - w.monsters[m].hp).max(0) as i64;
            low = low.min(w.monsters[m].hp.max(0) as f64 * 100.0 / w.monsters[m].max_hp(content).max(1) as f64);
            f.phase = f.phase.max(w.monsters[m].phase + 1);
            if def.enrage.is_some_and(|e| w.monsters[m].fight >= secs(e.secs as u32)) {
                f.enraged = true;
            }
        } else {
            f.dealt_boss += boss_hp0.max(0) as i64;
        }
        let adds1: i64 = w.monsters.iter().filter(|x| x.master == m as u32 && x.respawn_at == 0).map(|x| x.hp as i64).sum();
        // Adds that died this tick took their remaining health with them.
        f.dealt_adds += (adds0 - adds1).max(0);
        for (k, &i) in ids.iter().enumerate() {
            let (pb, mask, hp0, d0) = before[k];
            let hits = hits_this_tick(w, i, &pb, mask, Some(m));
            let c = &w.chars[i as usize];
            let died = c.deaths > d0;
            let net = if died { hp0.max(0) as i64 } else { (hp0 - c.hp).max(0) as i64 };
            let mut est = 0;
            for (label, taken, age, warned) in &hits {
                let e = f.taken.entry(format!("{label}{}", if *warned { " [telegraphed]" } else { "" })).or_default();
                e.0 += taken;
                e.1 += 1;
                if *age < 6 {
                    e.2 += 1;
                    f.quick_hits += 1;
                }
                f.hits += 1;
                est += taken;
            }
            f.phase_taken[phase.min(7)] += net;
            if net > est {
                f.ground += net - est;
            }
            if died {
                let what = if hits.is_empty() { "ground/other".to_string() } else { hits.iter().map(|h| h.0.clone()).collect::<Vec<_>>().join(" + ") };
                f.killers.push(what);
            }
        }
        if let (true, Some(at)) = (t % TICK_HZ == 0, quiet_at) {
            quiet(w, at, &[m]);
        }
    }
    // Killed, not put away (a dungeon that closes puts its monsters away with their health).
    f.cleared = w.monsters[m].respawn_at != 0 && w.monsters[m].hp <= 0;
    f.secs = t as f64 / TICK_HZ as f64;
    f.deaths = ids.iter().zip(&deaths0).map(|(&i, &d)| w.chars[i as usize].deaths - d).sum();
    f.boss_left_pct = if f.cleared { 0.0 } else { low.round() };
    f.potions = pots0 - ids.iter().map(|&i| w.chars[i as usize].inv[POTION]).sum::<u32>();
    f
}

const FIGHT_HEADER: &str = "boss,controller,party,kit,seed,party_hp,cleared,secs,deaths,boss_left_pct,deepest_phase,enraged,hits,hits_under_0.2s,ground_damage,dealt_boss,dealt_adds,untouchable_s,boss_in_reach_share,potions,killers,taken_by_attack,taken_by_phase";

fn fight_row(boss: &str, ctl: Ctl, party: &[Kit], seed: u64, party_hp: bool, f: &Fight) -> String {
    let names = party.iter().map(|k| class(k.class).name).collect::<Vec<_>>().join("+");
    let taken = f.taken.iter().map(|(k, v)| format!("{k}: {} in {} hits", v.0, v.1)).collect::<Vec<_>>().join("; ");
    let phases = (0..8).filter(|&p| f.phase_ticks[p] > 0).map(|p| format!("p{}: {:.0} s, {} lost", p + 1, f.phase_ticks[p] as f64 / TICK_HZ as f64, f.phase_taken[p])).collect::<Vec<_>>().join("; ");
    format!(
        "{},{},{},{},{seed},{party_hp},{},{:.1},{},{},{},{},{},{},{},{},{},{:.1},{:.3},{},{},{},{}",
        q(boss),
        q(&ctl.name()),
        q(&names),
        q(&party[0].label),
        f.cleared as u8,
        f.secs,
        f.deaths,
        f.boss_left_pct,
        f.phase,
        f.enraged as u8,
        f.hits,
        f.quick_hits,
        f.ground,
        f.dealt_boss,
        f.dealt_adds,
        f.untouchable_ticks as f64 / TICK_HZ as f64,
        f.in_reach_ticks as f64 / f.alive_ticks.max(1) as f64,
        f.potions,
        q(&f.killers.join(" | ")),
        q(&taken),
        q(&phases)
    )
}

/// The endgame kit a class takes to the Architect: level 20, every elixir, and the better
/// (higher measured single-target DPS on the boss-sized dummy, `best_kit`) of T10 tiered and
/// its class set.
fn endgame(content: &Arc<Content>, class_id: u8, big: u16) -> Kit {
    let a = Kit::tiered(class_id, item::MAX_TIER, true);
    let Some(b) = Kit::set(content, class_id, true) else { return a };
    let da = single_dps(content, big, &a, 3, true, false, 20);
    let db = single_dps(content, big, &b, 3, true, false, 20);
    if db > da { b } else { a }
}

// ---- Single-target and area damage ------------------------------------------------------------

/// Damage a second against one dummy (`kind`) `dist_x10` tenths of a tile away for `secs`
/// seconds, standing still, with the baseline policy. `ability`: the key may be pressed;
/// `stasis`: Stasis casts are allowed.
fn single_dps(content: &Arc<Content>, kind: u16, k: &Kit, dist_x10: i32, ability: bool, stasis: bool, secs_n: u32) -> f64 {
    let dist_x10 = if dist_x10 < 5 { 25 } else { dist_x10 };
    let mut w = arena(content, 107);
    let me = w.terrain.realm();
    let id = hero(&mut w, k, 107, me);
    let at = [V2::new(me.x + tenths(dist_x10), me.y)];
    let m = dummy(&mut w, kind, 14, at[0]);
    for _ in 0..70 {
        w.step();
        refill(&mut w, &[m], &at);
    }
    let mut total = 0i64;
    let pol = Policy { dummy: !stasis, ..STILL };
    for t in 0..secs_n * TICK_HZ {
        baseline(&mut w, id, &[], pol, t);
        if !ability {
            w.chars[id as usize].input.ability = false;
        }
        w.step();
        total += refill(&mut w, &[m], &at);
        let c = &mut w.chars[id as usize];
        (c.pos, c.last_pos) = (me, me);
    }
    total as f64 / secs_n as f64
}

// ---- Fast tests: the harness ---------------------------------------------------------------------

/// Every hit on a character in an Architect fight is matched to an attack of the boss or its
/// adds, and the fight repeats exactly.
#[test]
fn hits_are_attributed_and_fights_repeat() {
    let (content, _, _) = inv_content();
    let k = Kit::tiered(KNIGHT, item::MAX_TIER, true);
    let a = fight(&content, &[k.clone()], "the-architect", "convergence", 1000, Ctl::Baseline, false, 20);
    let b = fight(&content, &[k], "the-architect", "convergence", 1000, Ctl::Baseline, false, 20);
    assert!(a.hits > 0, "the boss hit the character");
    assert!(a.taken.keys().all(|l| ["arc-orb", "frost-shard", "ember-star", "great-orb", "fireball", "spell-spark"].iter().any(|s| l.starts_with(s))), "{:?}", a.taken.keys());
    assert_eq!(format!("{:?}", a.taken), format!("{:?}", b.taken));
    assert_eq!(a.deaths, b.deaths);
}

/// The skilled controller takes fewer hits than the baseline in the Architect's first phase
/// (the fixed rings and aimed shards), with the same kit and seed.
#[test]
fn the_skilled_controller_dodges() {
    let (content, _, _) = inv_content();
    let k = Kit::tiered(WIZARD, item::MAX_TIER, true);
    let a = fight(&content, &[k.clone()], "the-architect", "convergence", 1001, Ctl::Baseline, false, 12);
    let b = fight(&content, &[k], "the-architect", "convergence", 1001, Ctl::Skilled(PERFECT), false, 12);
    assert!(b.hits < a.hits, "skilled {} hits, baseline {}", b.hits, a.hits);
}

// ---- Measurement runs -------------------------------------------------------------------------------

/// Numbers every other run relies on: each class's health, Defence and speed at the endgame
/// build, the Architect's health and its adds', and each of its attacks' damage per bullet
/// after a plate, a leather and a robe wearer's Defence.
/// `cargo test --release -p lw-kernel --features investigation --test combat_investigation probe -- --ignored --nocapture`
#[test]
#[ignore]
fn probe() {
    let (content, _, _) = inv_content();
    let mut w = arena(&content, 1);
    let me = w.terrain.realm();
    println!("| Class | Kit | Health | Defence | Speed (tiles/s) | Weapon reach (tiles) | Potions | Mana potions |");
    println!("|---|---|---|---|---|---|---|---|");
    let mut defs = Vec::new();
    for &c in PLAYABLE.iter() {
        for k in [Kit::tiered(c, item::MAX_TIER, false), Kit::tiered(c, item::MAX_TIER, true)] {
            let id = hero(&mut w, &k, 1, me);
            let ch = &w.chars[id as usize];
            println!("| {} | {} | {} | {} | {:.2} | {:.1} | {} | {} |", class(c).name, k.label, ch.max_hp(), ch.stats[DEF], ch.speed() as f64 * TICK_HZ as f64 / ONE as f64, item::weapon_reach(&content, c, k.equip[0]) as f64 / ONE as f64, ch.inv[POTION], ch.mana_pots);
            defs.push((class(c).name, ch.stats[DEF] as i32, ch.max_hp()));
        }
    }
    let (tier, danger) = dungeon_of(&content, "convergence");
    for (boss, dg) in [("the-architect", "convergence"), ("the-fallen-king", "crownless-keep"), ("the-last-astronomer", "dead-observatory"), ("the-first-beast", "primordial-grove")] {
        let (t, d) = dungeon_of(&content, dg);
        let m = spawn(&mut w, enemy(&content, boss), t, d, me);
        println!("{boss}: tier {t} danger {d}, health {}, Defence {}, bullet base damage {}", w.monsters[m].max_hp(&content), monster_def(d), monster_dmg(d));
    }
    let m = spawn(&mut w, enemy(&content, "dimensional-anchor"), tier, danger, me);
    println!("dimensional-anchor at danger {danger}: health {} each (4 of them)", w.monsters[m].max_hp(&content));
    // The end dungeons' layout: how far the boss stands from the way in, and how many enemies.
    println!("\n| Dungeon | Danger | Enemies | Boss from the entrance (tiles) | Enemies within 16.5 tiles of the boss (its hall) |");
    println!("|---|---|---|---|---|");
    for dg in ["convergence", "crownless-keep", "dead-observatory", "primordial-grove"] {
        let kind = content.dungeons.iter().position(|d| d.id == dg).unwrap() as u8;
        let mut w2 = World::new(WorldConfig::for_seats(0xD000, 4), content.clone());
        w2.sites.clear();
        let at = w2.terrain.realm();
        assert!(w2.open_instance(kind, at, 3600, 0));
        let slot = w2.instances.iter().position(|i| i.open && i.dungeon == kind).unwrap();
        let inst = w2.instances[slot];
        let (b, e) = (w2.terrain.pockets[slot].boss, w2.terrain.pockets[slot].entrance);
        let ms = &w2.monsters[inst.first as usize..(inst.first + inst.count) as usize];
        let near = ms.iter().filter(|m| (m.pos.x - b.x).abs() <= DUNGEON_ROOM_HALF && (m.pos.y - b.y).abs() <= DUNGEON_ROOM_HALF).count();
        println!("| {dg} | {} | {} | {:.1} | {} |", dungeon_of(&content, dg).1, inst.count, (b.dist2(e) as f64).sqrt() / ONE as f64, near);
    }
    let def = content.monster(enemy(&content, "the-architect"));
    println!("\n| Phase | Attack | Bullets | Every (s) | Telegraph | Damage per bullet | after Defence 20 | 30 | 41 | Shot reach (tiles) |");
    println!("|---|---|---|---|---|---|---|---|---|---|");
    for (p, ph) in def.phases.iter().enumerate() {
        for a in &ph.attacks {
            let dmg = monster_dmg(danger) * a.dmg_pct as i32 / 100;
            let sd = content.shot(a.shot);
            println!("| {} (below {}%) | {} | {} | {:.2} | {} | {} | {} | {} | {} | {:.1} |", p + 1, ph.below_pct, sd.id, a.count, a.period as f64 / TICK_HZ as f64, if a.warn > 0 { content.devices[a.warn as usize - 1].id.as_str() } else { "-" }, dmg, after_defense(dmg, 20), after_defense(dmg, 30), after_defense(dmg, 41), sd.range() as f64 / ONE as f64);
        }
    }
}

/// The Architect alone: every class, the bench's T10 mid build and the endgame build, the
/// baseline and skilled controllers (0.2 s reaction, and instant reaction), 5 seeds
/// (1000-1004), 600 s (the enrage is at 480 s). ~10 minutes on two threads.
/// `cargo test --release -p lw-kernel --features investigation --test combat_investigation architect_solo -- --ignored --nocapture`
#[test]
#[ignore]
fn architect_solo() {
    let t0 = std::time::Instant::now();
    let (content, _, big) = inv_content();
    let classes = only_classes();
    let kits: Vec<Kit> = par(classes.len(), |i| endgame(&content, classes[i], big));
    let mut jobs = Vec::new();
    for (ci, &c) in classes.iter().enumerate() {
        for (kit, ctl) in [(Kit::tiered(c, item::MAX_TIER, false), Ctl::Baseline), (kits[ci].clone(), Ctl::Baseline), (kits[ci].clone(), Ctl::Skilled(AVERAGE)), (kits[ci].clone(), Ctl::Skilled(HUMANLIKE)), (kits[ci].clone(), Ctl::Skilled(SKILLED)), (kits[ci].clone(), Ctl::Skilled(PERFECT))] {
            for s in 0..5u64 {
                jobs.push((kit.clone(), ctl, 1000 + s));
            }
        }
    }
    let res = par(jobs.len(), |i| {
        let (k, ctl, seed) = &jobs[i];
        fight(&content, &[k.clone()], "the-architect", "convergence", *seed, *ctl, false, 600)
    });
    let rows: Vec<String> = jobs.iter().zip(&res).map(|((k, ctl, s), f)| fight_row("the-architect", *ctl, &[k.clone()], *s, false, f)).collect();
    write_csv("architect_solo.csv", FIGHT_HEADER, &rows);
    summarize_fights(&jobs.iter().map(|(k, c, _)| format!("{} | {} | {}", class(k.class).name, k.label, c.name())).collect::<Vec<_>>(), &res);
    println!("{:.0} s", t0.elapsed().as_secs_f64());
}

/// Print a table of fights grouped by `keys` (one key per fight, in order), and the killers and
/// damage by attack over all of them.
fn summarize_fights(keys: &[String], res: &[Fight]) {
    let mut groups: Vec<(String, Vec<&Fight>)> = Vec::new();
    for (k, f) in keys.iter().zip(res) {
        match groups.iter_mut().find(|g| &g.0 == k) {
            Some(g) => g.1.push(f),
            None => groups.push((k.clone(), vec![f])),
        }
    }
    println!("| Group | Cleared | Mean time (s) | Deaths | Deepest phase reached (mean) | Boss health left (mean %) | Hits (mean) | Share of hits under 0.2 s | Boss in reach (share of alive time) |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for (k, fs) in &groups {
        let n = fs.len();
        let cl = fs.iter().filter(|f| f.cleared).count();
        let hits: u32 = fs.iter().map(|f| f.hits).sum();
        let quick: u32 = fs.iter().map(|f| f.quick_hits).sum();
        println!(
            "| {k} | {cl}/{n} | {:.0} | {} | {:.1} | {:.0} | {:.0} | {:.2} | {:.2} |",
            mean(&fs.iter().map(|f| f.secs).collect::<Vec<_>>()),
            fs.iter().map(|f| f.deaths).sum::<u32>(),
            mean(&fs.iter().map(|f| f.phase as f64).collect::<Vec<_>>()),
            mean(&fs.iter().map(|f| f.boss_left_pct).collect::<Vec<_>>()),
            hits as f64 / n as f64,
            quick as f64 / hits.max(1) as f64,
            fs.iter().map(|f| f.in_reach_ticks).sum::<u32>() as f64 / fs.iter().map(|f| f.alive_ticks).sum::<u32>().max(1) as f64,
        );
    }
    // Killers and damage by attack, per controller.
    let mut by_ctl: BTreeMap<String, (BTreeMap<String, u32>, BTreeMap<String, (i64, u32, u32)>, i64, u32)> = BTreeMap::new();
    for (k, f) in keys.iter().zip(res) {
        let ctl = k.rsplit(" | ").next().unwrap_or("").to_string();
        let e = by_ctl.entry(ctl).or_default();
        for x in &f.killers {
            *e.0.entry(x.clone()).or_default() += 1;
        }
        for (l, v) in &f.taken {
            let t = e.1.entry(l.clone()).or_default();
            t.0 += v.0;
            t.1 += v.1;
            t.2 += v.2;
        }
        e.2 += f.ground;
        e.3 += 1;
    }
    for (ctl, (killers, taken, ground, n)) in by_ctl {
        println!("\n{ctl}: {n} fights. Killing blows:");
        let mut kv: Vec<_> = killers.into_iter().collect();
        kv.sort_by(|a, b| b.1.cmp(&a.1));
        for (k, v) in kv {
            println!("  {v:4}  {k}");
        }
        println!("Damage taken by attack (estimated after Defence; hits; hits under 0.2 s):");
        let mut tv: Vec<_> = taken.into_iter().collect();
        tv.sort_by(|a, b| b.1 .0.cmp(&a.1 .0));
        for (k, v) in tv {
            println!("  {:9} {:6} {:6}  {k}", v.0, v.1, v.2);
        }
        println!("  {ground:9} (health lost no bullet explains: ground hazards and the rest)");
    }
}

/// The Architect against parties of 1, 3 and 5 (the bench's: Knight; + Priest, Archer; + Mage,
/// Warrior; T10 mid build), in the open, with and without the dungeon's health growth for the
/// party (`PARTY_HP_PCT`), the baseline and two human-like controllers, 5 seeds, 600 s.
/// `cargo test --release -p lw-kernel --features investigation --test combat_investigation architect_party -- --ignored --nocapture`
#[test]
#[ignore]
fn architect_party() {
    let t0 = std::time::Instant::now();
    let (content, _, _) = inv_content();
    let all = [KNIGHT, PRIEST_CLASS, ARCHER, MAGE, WARRIOR];
    let mut jobs = Vec::new();
    for n in [1usize, 3, 5] {
        let party: Vec<Kit> = all[..n].iter().map(|&c| Kit::tiered(c, item::MAX_TIER, false)).collect();
        for party_hp in [false, true] {
            for ctl in [Ctl::Baseline, Ctl::Skilled(AVERAGE), Ctl::Skilled(HUMANLIKE)] {
                for s in 0..5u64 {
                    jobs.push((party.clone(), party_hp, ctl, 1000 + s));
                }
            }
        }
    }
    let res = par(jobs.len(), |i| {
        let (p, hp, ctl, seed) = &jobs[i];
        fight(&content, p, "the-architect", "convergence", *seed, *ctl, *hp, 600)
    });
    let rows: Vec<String> = jobs.iter().zip(&res).map(|((p, hp, ctl, s), f)| fight_row("the-architect", *ctl, p, *s, *hp, f)).collect();
    write_csv("architect_party.csv", FIGHT_HEADER, &rows);
    let keys: Vec<String> = jobs.iter().map(|(p, hp, c, _)| format!("party of {} | {} | {}", p.len(), if *hp { "boss health grown for the party" } else { "boss health as alone (bench)" }, c.name())).collect();
    summarize_fights(&keys, &res);
    println!("{:.0} s", t0.elapsed().as_secs_f64());
}

/// Where a character stands in a dungeon instance: inside the boss hall or not.
fn in_hall(w: &World, slot: usize, p: V2) -> bool {
    let b = w.terrain.pockets[slot].boss;
    (p.x - b.x).abs() <= DUNGEON_ROOM_HALF && (p.y - b.y).abs() <= DUNGEON_ROOM_HALF
}

#[derive(Default, Clone, Debug)]
struct Run {
    cleared: bool,
    secs: u32,
    deaths: u32,
    deaths_in_hall: u32,
    boss_left_pct: i32,
    /// Seconds until the first character entered the boss hall, and until the boss first had a
    /// target (None: never).
    hall_at: Option<u32>,
    boss_engaged_at: Option<u32>,
    killers: Vec<String>,
    taken: BTreeMap<String, i64>,
    /// The party's own devices that fight or follow (minions: wisps, swarmlings, guardians,
    /// decoys): mean number alive while the party is in the dungeon, how many were placed, and
    /// how many were destroyed (health to 0) rather than timing out.
    minions_mean: f64,
    minions_made: u32,
    minions_killed: u32,
}

/// A party of four residents of `k`'s class and kit plays `dungeon` with the resident brain
/// (as `class_bench.rs`'s `dungeon_clear`), instrumented.
/// `dodge`: after the brain has chosen each character's input, the skilled controller's dodge
/// (`dodge`) replaces its move when predicted bullets would hit it (navigation, targeting and
/// abilities stay the brain's).
/// `ability`: false keeps the ability key up (the brain still plays everything else).
fn brain_run(content: &Arc<Content>, k: &Kit, dungeon: &str, seed: u64, limit_s: u32, dodge_sk: Option<Skill>, ability: bool) -> Run {
    brain_run_kits(content, std::slice::from_ref(k), dungeon, seed, limit_s, dodge_sk, ability)
}

/// `brain_run` with a mixed party: resident `n` wears `kits[n % kits.len()]`.
fn brain_run_kits(content: &Arc<Content>, kits: &[Kit], dungeon: &str, seed: u64, limit_s: u32, dodge_sk: Option<Skill>, ability: bool) -> Run {
    let kind = content.dungeons.iter().position(|d| d.id == dungeon).unwrap() as u8;
    let mut h = Harness::new(WorldConfig::for_seats(seed, 4), content.clone(), 0);
    h.world.sites.clear();
    let at = h.world.terrain.realm();
    assert!(h.world.open_instance(kind, at, 3600, 0));
    let slot = h.world.instances.iter().position(|i| i.open && i.dungeon == kind).unwrap();
    let inst = h.world.instances[slot];
    let entrance = h.world.terrain.pockets[slot].entrance;
    let ids: Vec<usize> = (0..h.world.chars.len()).filter(|&i| h.world.chars[i].kind == Kind::Resident).collect();
    for k in kits {
        for &(i, v) in &k.tune {
            h.world.tune.set(i, v);
        }
    }
    for (n, &id) in ids.iter().enumerate() {
        let k = &kits[n % kits.len()];
        h.world.chars[id].class = k.class;
        h.world.grant_maturity(id as u32, k.level, item::MAX_TIER.min(MAX_WEAPON));
        let c = &mut h.world.chars[id];
        c.equip = k.equip;
        c.elixirs = k.elixirs;
        c.recompute();
        (c.hp, c.mp, c.pos) = (c.max_hp(), c.max_mp(), entrance);
        let me = h.world.chars[id];
        h.director.brains[id].summoned(&me, &h.world.senses(), h.world.tick);
    }
    let boss = (inst.first + inst.count - 1) as usize;
    let inside = |h: &Harness| ids.iter().filter(|&&i| h.world.chars[i].online && h.world.chars[i].alive() && h.world.terrain.pocket_at(h.world.chars[i].pos) == Some(slot)).count();
    let mut r = Run { boss_left_pct: 100, ..Default::default() };
    let mut t = 0u32;
    let owners: Vec<u32> = ids.iter().map(|&i| i as u32).collect();
    let mut minions: BTreeMap<usize, u32> = BTreeMap::new();
    let mut minion_ticks = 0u64;
    while t < limit_s * TICK_HZ && h.world.monsters[boss].respawn_at == 0 && h.world.instances[slot].open && (t < 60 || inside(&h) > 0) {
        if let Some(sk) = dodge_sk {
            let tr = tracks(&h.world, entrance, tiles(400), &sk);
            for &i in &ids {
                dodge(&mut h.world, i as u32, &sk, &tr);
            }
        }
        if !ability {
            for &i in &ids {
                h.world.chars[i].input.ability = false;
            }
        }
        let before: Vec<([u32; PIERCE_MEMORY], status::Mask, u32, V2)> = ids.iter().map(|&i| {
            let c = &h.world.chars[i];
            (c.pierced_by, c.smask(), c.deaths, c.pos)
        }).collect();
        h.step();
        t += 1;
        let w = &h.world;
        if r.hall_at.is_none() && ids.iter().any(|&i| w.chars[i].alive() && in_hall(w, slot, w.chars[i].pos)) {
            r.hall_at = Some(t / TICK_HZ);
        }
        if r.boss_engaged_at.is_none() && w.monsters[boss].target != u32::MAX {
            r.boss_engaged_at = Some(t / TICK_HZ);
        }
        if w.monsters[boss].respawn_at == 0 {
            let pct = (w.monsters[boss].hp.max(0) as i64 * 100 / w.monsters[boss].max_hp(content).max(1) as i64) as i32;
            r.boss_left_pct = r.boss_left_pct.min(pct);
        }
        // Minions: live devices of the party's that follow or seek (not traps, auras or
        // hazards); one that goes with its health at 0 was destroyed.
        for (slot_d, born) in minions.clone() {
            let d = &w.devices[slot_d];
            if !d.live || d.born != born {
                if d.born == born && d.hp <= 0 {
                    r.minions_killed += 1;
                }
                minions.remove(&slot_d);
            }
        }
        for (k2, d) in w.devices.iter().enumerate() {
            if d.live && owners.contains(&d.owner) && d.foe == u32::MAX && { let dd = content.device(d.kind); dd.motion != lw_kernel::device::THROWN && (dd.motion == lw_kernel::device::FOLLOW || dd.hp > 0) } && !minions.contains_key(&k2) {
                minions.insert(k2, d.born);
                r.minions_made += 1;
            }
        }
        minion_ticks += minions.len() as u64;
        for (k2, &i) in ids.iter().enumerate() {
            let (pb, mask, d0, pos0) = before[k2];
            let hits = hits_this_tick(w, i as u32, &pb, mask, Some(boss));
            for (l, taken, _, _) in &hits {
                *r.taken.entry(l.clone()).or_default() += taken;
            }
            if w.chars[i].deaths > d0 {
                r.deaths += 1;
                let hall = in_hall(w, slot, pos0);
                r.deaths_in_hall += hall as u32;
                let what = if hits.is_empty() { "ground/other".to_string() } else { hits.iter().map(|x| x.0.clone()).collect::<Vec<_>>().join(" + ") };
                r.killers.push(format!("{}{what}", if hall { "[hall] " } else { "[outside] " }));
            }
        }
    }
    r.cleared = h.world.monsters[boss].respawn_at != 0 && h.world.monsters[boss].hp <= 0;
    if r.cleared {
        r.boss_left_pct = 0;
    }
    r.secs = t / TICK_HZ;
    r.minions_mean = minion_ticks as f64 / t.max(1) as f64;
    r
}

/// Convergence as `class_bench.rs` plays it (four of a class, T10 mid build, the resident
/// brain, the bench's seeds, 900 s), instrumented: where the party dies (in the boss hall or
/// before it), what killed them, whether the boss was ever reached, and its health at the end.
/// Then the same for the other three end dungeons for comparison.
/// `cargo test --release -p lw-kernel --features investigation --test combat_investigation convergence_brain -- --ignored --nocapture`
#[test]
#[ignore]
fn convergence_brain() {
    end_dungeons("convergence_brain.csv", None);
}

/// The same with the skilled controller's dodge (human-like: 0.27 s reaction, a choice every
/// 0.1 s, 10% lapses) laid over the resident brain: the brain still walks the dungeon, picks
/// targets and casts; only a move that predicted bullets would hit is replaced.
/// `cargo test --release -p lw-kernel --features investigation --test combat_investigation convergence_brain_dodge -- --ignored --nocapture`
#[test]
#[ignore]
fn convergence_brain_dodge() {
    end_dungeons("convergence_brain_dodge.csv", Some(HUMANLIKE));
}

fn end_dungeons(csv: &str, dodge_sk: Option<Skill>) {
    let t0 = std::time::Instant::now();
    let (content, _, _) = inv_content();
    let classes = only_classes();
    let dungeons = [("convergence", 8u64), ("crownless-keep", 7), ("dead-observatory", 6), ("primordial-grove", 5)];
    let mut jobs = Vec::new();
    for &c in &classes {
        for &(d, di) in &dungeons {
            for k in 0..3u64 {
                jobs.push((c, d, 0xD000 + c as u64 * 64 + di * 4 + k));
            }
        }
    }
    let res = par(jobs.len(), |i| {
        let (c, d, seed) = jobs[i];
        brain_run(&content, &Kit::tiered(c, item::MAX_TIER, false), d, seed, 900, dodge_sk, true)
    });
    let mut rows = Vec::new();
    for ((c, d, seed), r) in jobs.iter().zip(&res) {
        let taken = r.taken.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("; ");
        rows.push(format!("{d},{},{seed},{},{},{},{},{},{},{},{},{}", q(class(*c).name), r.cleared as u8, r.secs, r.deaths, r.deaths_in_hall, r.boss_left_pct, r.hall_at.map_or("never".into(), |x| x.to_string()), r.boss_engaged_at.map_or("never".into(), |x| x.to_string()), q(&r.killers.join(" | ")), q(&taken)));
    }
    write_csv(csv, "dungeon,class,seed,cleared,secs,deaths,deaths_in_boss_hall,boss_left_pct,first_in_hall_s,boss_engaged_s,killers,taken_by_attack", &rows);
    for &(d, _) in &dungeons {
        println!("\n{d}: resident brain{}, four of a class, T10 mid build, 3 seeds each", if dodge_sk.is_some() { " with the skilled dodge" } else { "" });
        println!("| Class | Cleared | Deaths (in boss hall) | Boss reached (runs) | Boss health left (mean %) | Mean time (s) |");
        println!("|---|---|---|---|---|---|");
        let mut all_k: BTreeMap<String, u32> = BTreeMap::new();
        for &c in &classes {
            let rs: Vec<&Run> = jobs.iter().zip(&res).filter(|(j, _)| j.0 == c && j.1 == d).map(|(_, r)| r).collect();
            for r in &rs {
                for k in &r.killers {
                    *all_k.entry(k.clone()).or_default() += 1;
                }
            }
            println!(
                "| {} | {}/{} | {} ({}) | {} | {:.0} | {:.0} |",
                class(c).name,
                rs.iter().filter(|r| r.cleared).count(),
                rs.len(),
                rs.iter().map(|r| r.deaths).sum::<u32>(),
                rs.iter().map(|r| r.deaths_in_hall).sum::<u32>(),
                rs.iter().filter(|r| r.boss_engaged_at.is_some()).count(),
                mean(&rs.iter().map(|r| r.boss_left_pct as f64).collect::<Vec<_>>()),
                mean(&rs.iter().map(|r| r.secs as f64).collect::<Vec<_>>())
            );
        }
        let mut kv: Vec<_> = all_k.into_iter().collect();
        kv.sort_by(|a, b| b.1.cmp(&a.1));
        println!("Killing blows (top 12):");
        for (k, v) in kv.into_iter().take(12) {
            println!("  {v:4}  {k}");
        }
    }
    println!("{:.0} s", t0.elapsed().as_secs_f64());
}

/// The Architect in its own boss hall in Convergence (walls, and the dungeon's health growth
/// for the party, as in play), the rest of the dungeon put away: four of a class in their
/// endgame kit, placed 7 tiles from it, with the baseline and two human-like controllers,
/// 3 seeds, 600 s.
/// `cargo test --release -p lw-kernel --features investigation --test combat_investigation architect_arena -- --ignored --nocapture`
#[test]
#[ignore]
fn architect_arena() {
    let t0 = std::time::Instant::now();
    let (content, _, big) = inv_content();
    let classes = only_classes();
    let kits: Vec<Kit> = par(classes.len(), |i| endgame(&content, classes[i], big));
    let mut jobs = Vec::new();
    for k in &kits {
        for ctl in [Ctl::Baseline, Ctl::Skilled(Skill { back_off: 7, ..AVERAGE }), Ctl::Skilled(Skill { back_off: 7, ..HUMANLIKE })] {
            for s in 0..3u64 {
                jobs.push((k.clone(), ctl, 2000 + s));
            }
        }
    }
    let res = par(jobs.len(), |i| {
        let (k, ctl, seed) = &jobs[i];
        arena_fight(&content, &vec![k.clone(); 4], "convergence", *seed, *ctl, 600)
    });
    let rows: Vec<String> = jobs.iter().zip(&res).map(|((k, ctl, s), f)| fight_row("the-architect (in Convergence's hall, party of 4)", *ctl, &vec![k.clone(); 4], *s, true, f)).collect();
    write_csv("architect_arena.csv", FIGHT_HEADER, &rows);
    summarize_fights(&jobs.iter().map(|(k, c, _)| format!("4 x {} | {} | {}", class(k.class).name, k.label, c.name())).collect::<Vec<_>>(), &res);
    println!("{:.0} s", t0.elapsed().as_secs_f64());
}

/// `party` in `dungeon`'s boss hall against its boss alone.
fn arena_fight(content: &Arc<Content>, party: &[Kit], dungeon: &str, seed: u64, ctl: Ctl, limit_s: u32) -> Fight {
    let (mut w, ids, boss) = arena_world(content, party, dungeon, seed);
    run_fight(&mut w, &ids, boss, ctl, limit_s, None, None)
}

/// The world of `arena_fight` before the fight: the party placed, the boss's own enemies put
/// away, the instance kept open.
fn arena_world(content: &Arc<Content>, party: &[Kit], dungeon: &str, seed: u64) -> (World, Vec<u32>, usize) {
    let kind = content.dungeons.iter().position(|d| d.id == dungeon).unwrap() as u8;
    let mut w = World::new(WorldConfig::for_seats(seed, 16), content.clone());
    w.sites.clear();
    let at = w.terrain.realm();
    assert!(w.open_instance(kind, at, 3600, 0));
    let slot = w.instances.iter().position(|i| i.open && i.dungeon == kind).unwrap();
    w.instances[slot].close_at = u32::MAX;
    let inst = w.instances[slot];
    let boss = (inst.first + inst.count - 1) as usize;
    for i in inst.first as usize..boss {
        (w.monsters[i].hp, w.monsters[i].respawn_at) = (0, u32::MAX);
    }
    let bp = w.monsters[boss].pos;
    // A spot 7 tiles from the boss on open ground with a clear line to it.
    let start = (0..16u32).map(|k| bp.step((k * 4096) as Angle, tiles(7) as i64)).find(|&p| !lw_kernel::terrain::blocked(w.terrain.at(p)) && w.terrain.line_open(p, bp, tenths(4), true)).unwrap_or(bp.step(0, tiles(5) as i64));
    let ids: Vec<u32> = party.iter().enumerate().map(|(k, l)| hero(&mut w, l, seed * 31 + k as u64, start.step((k as u32 * 16384) as Angle, tenths(6) as i64))).collect();
    (w, ids, boss)
}

/// The arena fights that ran out of time with the boss behind its anchors: where each anchor
/// stood, whether it is in a wall, whether a character could see it, and its health, for four
/// Rogues (human-like, 7-tile back-off) on the arena's seeds.
/// `cargo test --release -p lw-kernel --features investigation --test combat_investigation architect_anchors -- --ignored --nocapture`
#[test]
#[ignore]
fn architect_anchors() {
    let (content, _, big) = inv_content();
    let classes = only_classes();
    let classes: Vec<u8> = if classes.len() == PLAYABLE.len() { vec![ROGUE, WITCH, SORCERER] } else { classes };
    for &c in &classes {
        let k = endgame(&content, c, big);
        for seed in 2000..2003u64 {
            let (mut w, ids, boss) = arena_world(&content, &vec![k.clone(); 4], "convergence", seed);
            let f = run_fight(&mut w, &ids, boss, Ctl::Skilled(Skill { back_off: 7, ..HUMANLIKE }), 600, None, None);
            let bp = w.monsters[boss].pos;
            println!("\n{} seed {seed}: cleared {} at {:.0} s, phase {}, boss {}% ({} untouchable s)", class(c).name, f.cleared, f.secs, f.phase, f.boss_left_pct, f.untouchable_ticks / TICK_HZ);
            for (i, m) in w.monsters.iter().enumerate().filter(|(_, m)| m.master == boss as u32 && m.respawn_at == 0 && m.hp > 0) {
                let near = ids.iter().map(|&j| w.chars[j as usize].pos).min_by_key(|p| p.dist2(m.pos)).unwrap();
                println!(
                    "  add {i} ({}): {:.1} tiles from the boss, health {}/{}, in a wall: {}, nearest character {:.1} tiles off, line open: {}",
                    content.monster(m.kind).id,
                    (m.pos.dist2(bp) as f64).sqrt() / ONE as f64,
                    m.hp,
                    m.max_hp(&content),
                    lw_kernel::terrain::blocked(w.terrain.at(m.pos)),
                    (m.pos.dist2(near) as f64).sqrt() / ONE as f64,
                    w.terrain.line_open(near, m.pos, tenths(4), true)
                );
                // Can a character walk to a spot 5 tiles or nearer with a clear shot at it?
                // A breadth-first walk over open tiles from the nearest character.
                let mut seen = std::collections::HashSet::new();
                let mut q = std::collections::VecDeque::new();
                q.push_back((0i32, 0i32));
                seen.insert((0, 0));
                let mut found: Option<(V2, u32)> = None;
                while let Some((x, y)) = q.pop_front() {
                    let p = V2::new(near.x + tiles(x), near.y + tiles(y));
                    if p.dist2(m.pos) <= sq(tiles(5)) && w.terrain.line_open(p, m.pos, tenths(4), true) {
                        found = Some((p, seen.len() as u32));
                        break;
                    }
                    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let n = (x + dx, y + dy);
                        let np = V2::new(near.x + tiles(n.0), near.y + tiles(n.1));
                        if n.0.abs() <= 40 && n.1.abs() <= 40 && !seen.contains(&n) && !lw_kernel::terrain::blocked(w.terrain.at(np)) {
                            seen.insert(n);
                            q.push_back(n);
                        }
                    }
                }
                match found {
                    Some((p, _)) => println!("    reachable: a spot {:.1} tiles from it with a clear shot, walking over open tiles", (p.dist2(m.pos) as f64).sqrt() / ONE as f64),
                    None => println!("    no open spot within 5 tiles with a clear shot can be walked to ({} tiles searched)", seen.len()),
                }
            }
        }
    }
}

// ---- The dodge on its own ------------------------------------------------------------------------
// ---- Dummy runs for the class flags --------------------------------------------------------------

#[derive(Clone, Debug, Default)]
struct DummyRun {
    /// Damage a second on each dummy over the whole run.
    per: Vec<f64>,
    total: f64,
    /// Damage a second over the last 30 s of the run.
    last30: f64,
    casts: u32,
    mp_end: i32,
    max_mp: i32,
    /// Seconds the first dummy could not be hurt (Stasis and the like).
    untouchable_s: f64,
}

/// `k` standing still (pinned) against dummies of `kind` at `at10` (tenths of a tile from it),
/// the baseline policy, `secs_n` seconds after the 70-tick settle. `ability`: the key may be
/// pressed; `stasis`: Stasis casts are allowed.
fn dummy_run(content: &Arc<Content>, kind: u16, k: &Kit, at10: &[(i32, i32)], secs_n: u32, ability: bool, stasis: bool) -> DummyRun {
    let mut w = arena(content, 107);
    let me = w.terrain.realm();
    let id = hero(&mut w, k, 107, me);
    let at: Vec<V2> = at10.iter().map(|&(x, y)| V2::new(me.x + tenths(x), me.y + tenths(y))).collect();
    let ms: Vec<usize> = at.iter().map(|&p| dummy(&mut w, kind, 14, p)).collect();
    for _ in 0..70 {
        w.step();
        refill(&mut w, &ms, &at);
    }
    let pol = Policy { dummy: !stasis, ..STILL };
    let mut r = DummyRun { per: vec![0.0; ms.len()], ..Default::default() };
    let tail = secs_n.saturating_sub(30) * TICK_HZ;
    for t in 0..secs_n * TICK_HZ {
        baseline(&mut w, id, &[], pol, t);
        if !ability {
            w.chars[id as usize].input.ability = false;
        }
        let cd0 = w.chars[id as usize].ability_cd;
        w.step();
        if w.chars[id as usize].ability_cd > cd0 {
            r.casts += 1;
        }
        if status::untouchable(status::mask(&w.monsters[ms[0]].status)) {
            r.untouchable_s += 1.0 / TICK_HZ as f64;
        }
        for (j, &m) in ms.iter().enumerate() {
            let d = (w.monsters[m].max_hp(content) - w.monsters[m].hp) as f64;
            r.per[j] += d;
            if t >= tail {
                r.last30 += d;
            }
        }
        refill(&mut w, &ms, &at);
        let c = &mut w.chars[id as usize];
        (c.pos, c.last_pos) = (me, me);
    }
    for x in r.per.iter_mut() {
        *x /= secs_n as f64;
    }
    r.total = r.per.iter().sum();
    r.last30 /= secs_n.min(30) as f64;
    let c = &w.chars[id as usize];
    (r.mp_end, r.max_mp) = (c.mp, c.max_mp());
    r
}

/// A party standing in a column one tile apart, 4 tiles from one dummy of `kind`, the baseline
/// policy with allies (so buffs go out), `secs_n` seconds. Returns the party's damage a second.
fn party_dummy(content: &Arc<Content>, kind: u16, kits: &[Kit], secs_n: u32) -> f64 {
    let mut w = arena(content, 107);
    let me = w.terrain.realm();
    let n = kits.len() as i32;
    let spots: Vec<V2> = (0..n).map(|k| V2::new(me.x, me.y + tiles(k) - tiles(n - 1) / 2)).collect();
    let ids: Vec<u32> = kits.iter().zip(&spots).enumerate().map(|(k, (kit, &p))| hero(&mut w, kit, 107 + k as u64, p)).collect();
    let at = [V2::new(me.x + tiles(4), me.y)];
    let m = dummy(&mut w, kind, 14, at[0]);
    for _ in 0..70 {
        w.step();
        refill(&mut w, &[m], &at);
    }
    let mut total = 0i64;
    for t in 0..secs_n * TICK_HZ {
        for &i in &ids {
            let others: Vec<u32> = ids.iter().copied().filter(|&o| o != i).collect();
            baseline(&mut w, i, &others, STILL, t);
        }
        w.step();
        total += refill(&mut w, &[m], &at);
        for (k, &i) in ids.iter().enumerate() {
            let c = &mut w.chars[i as usize];
            (c.pos, c.last_pos) = (spots[k], spots[k]);
        }
    }
    total as f64 / secs_n as f64
}

/// The five-dummy cluster of `cluster_dps` at a gap of `gap_x10` tenths of a tile.
fn cluster_at(gap_x10: i32) -> Vec<(i32, i32)> {
    let s = gap_x10 as f64 / 6.0;
    [(25.0, 0.0), (25.0 + 5.0 * s, -6.0 * s), (25.0 + 5.0 * s, 6.0 * s), (25.0 + 10.0 * s, -3.0 * s), (25.0 + 10.0 * s, 3.0 * s)].iter().map(|&(x, y): &(f64, f64)| (x.round() as i32, y.round() as i32)).collect()
}

/// Damage and status measurements behind the class flags: sustained damage over 5 minutes
/// (Wizard and the other ring casters), the Mage with and without its Untiered pieces and
/// Banish, the Death Knight's and Paladin's weapons with Riftreaver, the Bard's bow by
/// distance and target size, and area damage by cluster gap with dummies stacked on one spot
/// (a bullet that pierces should strike each enemy once). About 2 minutes on two threads.
/// `cargo test --release -p lw-kernel --features investigation --test combat_investigation class_flags_damage -- --ignored --nocapture`
#[test]
#[ignore]
fn class_flags_damage() {
    let t0 = std::time::Instant::now();
    let (content, small, big) = inv_content();
    let mut rows = Vec::new();
    let one = [(25, 0)];

    // Sustained single-target damage: 30 s and 300 s, ability on and off.
    println!("\n### Sustained single-target damage (T10 mid build, one dummy 2.5 tiles off)\n");
    println!("| Class | 30 s DPS | 300 s DPS | Last 30 s of 300 | Weapon only | Ability share | Casts in 300 s | Mana left / max | Ability damage per cast |");
    println!("|---|---|---|---|---|---|---|---|---|");
    let sus = [WIZARD, NECROMANCER, ASSASSIN, SOLDIER, SORCERER, MAGE, ROGUE, KNIGHT, DEATH_KNIGHT];
    let res = par(sus.len(), |i| {
        let k = Kit::tiered(sus[i], item::MAX_TIER, false);
        (dummy_run(&content, small, &k, &one, 30, true, false), dummy_run(&content, small, &k, &one, 300, true, false), dummy_run(&content, small, &k, &one, 300, false, false))
    });
    for (c, (a, b, wo)) in sus.iter().zip(&res) {
        let per_cast = if b.casts > 0 { (b.total - wo.total) * 300.0 / b.casts as f64 } else { 0.0 };
        println!("| {} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0}% | {} | {} / {} | {:.0} |", class(*c).name, a.total, b.total, b.last30, wo.total, 100.0 * (b.total - wo.total) / b.total.max(1.0), b.casts, b.mp_end, b.max_mp, per_cast);
        rows.push(format!("sustained,{},T10 mid,{:.1},{:.1},{:.1},{:.1},{},{}", q(class(*c).name), a.total, b.total, b.last30, wo.total, b.casts, b.mp_end));
    }

    // Ring-at-cursor abilities: how many of the ring's bullets strike a lone target and a cluster.
    println!("\n### Rings cast where you aim: ability damage per cast, one dummy and five (gap 0.6)\n");
    println!("| Class | Ability | Bullets | One dummy: damage per cast | Five dummies: damage per cast | Five over one |");
    println!("|---|---|---|---|---|---|");
    let rings = [WIZARD, NECROMANCER, ASSASSIN, MAGE];
    let res = par(rings.len(), |i| {
        let k = Kit::tiered(rings[i], item::MAX_TIER, false);
        let on1 = dummy_run(&content, small, &k, &one, 60, true, true);
        let off1 = dummy_run(&content, small, &k, &one, 60, false, true);
        let on5 = dummy_run(&content, small, &k, &cluster_at(6), 60, true, true);
        let off5 = dummy_run(&content, small, &k, &cluster_at(6), 60, false, true);
        (on1, off1, on5, off5)
    });
    for (c, (on1, off1, on5, off5)) in rings.iter().zip(&res) {
        let a = &class(*c).ability;
        let p1 = (on1.total - off1.total) * 60.0 / on1.casts.max(1) as f64;
        let p5 = (on5.total - off5.total) * 60.0 / on5.casts.max(1) as f64;
        println!("| {} | {} | {} | {:.0} | {:.0} | {:.2} |", class(*c).name, a.name, a.shots, p1, p5, p5 / p1.max(1.0));
        rows.push(format!("ring,{},{},{:.1},{:.1},{},{}", q(class(*c).name), q(a.name), p1, p5, on1.casts, on5.casts));
    }

    // The Mage.
    println!("\n### Mage (T10, mid build, one dummy 2.5 tiles off, 60 s)\n");
    println!("| Kit | Dummy | Banish cast | DPS | Casts | Dummy untouchable (s of 60) |");
    println!("|---|---|---|---|---|---|");
    let mut mage_kits = vec![Kit::tiered(MAGE, item::MAX_TIER, false), Kit::ut(MAGE)];
    let mut mixed = Kit::ut(MAGE);
    mixed.equip[0] = item::weapon(MAGE, item::MAX_TIER);
    mixed.label = "untiered kit with the T10 tiered staff".into();
    mage_kits.push(mixed.clone());
    for s in 1..4 {
        mage_kits.push(Kit::tiered(MAGE, item::MAX_TIER, false).style(s));
        mage_kits.push(mixed.clone().style(s));
    }
    let mut mjobs = Vec::new();
    for k in &mage_kits {
        for (dk, dn) in [(small, "small"), (big, "boss-sized")] {
            for st in [false, true] {
                mjobs.push((k.clone(), dk, dn, st));
            }
        }
    }
    let res = par(mjobs.len(), |i| {
        let (k, dk, _, st) = &mjobs[i];
        dummy_run(&content, *dk, k, &one, 60, true, *st)
    });
    for ((k, _, dn, st), r) in mjobs.iter().zip(&res) {
        println!("| {} ({}) | {dn} | {} | {:.0} | {} | {:.1} |", k.label, k.names(), if *st { "yes" } else { "no (as the bench)" }, r.total, r.casts, r.untouchable_s);
        rows.push(format!("mage,{},{},{dn},{st},{:.1},{}", q(&k.label), q(&k.names()), r.total, r.casts));
    }

    // Death Knight and Paladin weapons, with and without Riftreaver.
    println!("\n### Greatswords, weapon only (T10 mid build, one dummy 2.5 tiles off and five at gap 0.6, 30 s)\n");
    println!("| Class | Weapon | One dummy DPS | Five dummies DPS |");
    println!("|---|---|---|---|");
    let mut gk = Vec::new();
    for c in [DEATH_KNIGHT, PALADIN, WARRIOR, KNIGHT] {
        let t = Kit::tiered(c, item::MAX_TIER, false);
        let mut u = t.clone();
        u.equip[0] = Kit::ut(c).equip[0];
        gk.push(t);
        gk.push(u);
    }
    let res = par(gk.len(), |i| (dummy_run(&content, small, &gk[i], &one, 30, false, false), dummy_run(&content, small, &gk[i], &cluster_at(6), 30, false, false)));
    for (k, (a, b)) in gk.iter().zip(&res) {
        let wn = item::item(k.equip[0]).map_or("-".into(), |i| i.name());
        println!("| {} | {} | {:.0} | {:.0} |", class(k.class).name, wn, a.total, b.total);
        rows.push(format!("greatsword,{},{},{:.1},{:.1}", q(class(k.class).name), q(&wn), a.total, b.total));
    }

    // Bard: the bow by distance and dummy size.
    println!("\n### Bard and Archer bows by distance (T10 mid build, weapon only, 30 s)\n");
    println!("| Class | Dummy | 2.5 tiles | 4 tiles | 5.5 tiles | 7 tiles |");
    println!("|---|---|---|---|---|---|");
    let mut bj = Vec::new();
    for c in [BARD, ARCHER] {
        for (dk, dn) in [(small, "small"), (big, "boss-sized")] {
            bj.push((c, dk, dn));
        }
    }
    let res = par(bj.len(), |i| {
        let (c, dk, _) = bj[i];
        let k = Kit::tiered(c, item::MAX_TIER, false);
        [25, 40, 55, 70].map(|d| dummy_run(&content, dk, &k, &[(d, 0)], 30, false, false).total)
    });
    for ((c, _, dn), r) in bj.iter().zip(&res) {
        println!("| {} | {dn} | {:.0} | {:.0} | {:.0} | {:.0} |", class(*c).name, r[0], r[1], r[2], r[3]);
        rows.push(format!("bow,{},{dn},{:.1},{:.1},{:.1},{:.1}", q(class(*c).name), r[0], r[1], r[2], r[3]));
    }

    // Area damage by gap, and stacked dummies.
    println!("\n### Area damage, weapon only (T10 mid build, 30 s): five dummies by gap, and n dummies stacked on one spot\n");
    println!("| Class | One | Five, gap 0.6 | gap 1.2 | gap 2.0 | Most-hit dummy at gap 0.6 over one | Stacked 2 / one | Stacked 3 / one | Stacked 5 / one |");
    println!("|---|---|---|---|---|---|---|---|---|");
    let area = [NINJA, SAMURAI, ARCHER, BARD, DEATH_KNIGHT, SORCERER, ROGUE, KNIGHT];
    let res = par(area.len(), |i| {
        let k = Kit::tiered(area[i], item::MAX_TIER, false);
        let one_r = dummy_run(&content, small, &k, &one, 30, false, false);
        let g = [6, 12, 20].map(|gap| dummy_run(&content, small, &k, &cluster_at(gap), 30, false, false));
        let st = [2usize, 3, 5].map(|n| dummy_run(&content, small, &k, &vec![(25, 0); n], 30, false, false).total);
        (one_r, g, st)
    });
    for (c, (o, g, st)) in area.iter().zip(&res) {
        let top = g[0].per.iter().cloned().fold(0.0, f64::max);
        println!("| {} | {:.0} | {:.0} | {:.0} | {:.0} | {:.2} | {:.2} | {:.2} | {:.2} |", class(*c).name, o.total, g[0].total, g[1].total, g[2].total, top / o.total.max(1.0), st[0] / o.total.max(1.0), st[1] / o.total.max(1.0), st[2] / o.total.max(1.0));
        rows.push(format!("area,{},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1}", q(class(*c).name), o.total, g[0].total, g[1].total, g[2].total, top, st[0], st[1], st[2]));
    }
    write_csv("class_flags_damage.csv", "section,a,b,c,d,e,f,g,h,i", &rows);
    println!("{:.0} s", t0.elapsed().as_secs_f64());
}

/// What a Bard adds to a party: three players (Knight, Archer, Wizard, T10 mid build) and a
/// fourth (none, a Bard in each Ballad style, or another damage dealer) against one boss-sized
/// dummy 4 tiles off, standing, 60 s. The Bard's own damage is measured alone.
/// `cargo test --release -p lw-kernel --features investigation --test combat_investigation bard_party -- --ignored --nocapture`
#[test]
#[ignore]
fn bard_party() {
    let (content, _, big) = inv_content();
    let base: Vec<Kit> = [KNIGHT, ARCHER, WIZARD].iter().map(|&c| Kit::tiered(c, item::MAX_TIER, false)).collect();
    let mut fourth: Vec<Option<Kit>> = vec![None];
    for s in 0..4 {
        fourth.push(Some(Kit::tiered(BARD, item::MAX_TIER, false).style(s)));
    }
    for c in [ARCHER, ROGUE, PRIEST_CLASS, PALADIN] {
        fourth.push(Some(Kit::tiered(c, item::MAX_TIER, false)));
    }
    let res = par(fourth.len(), |i| {
        let mut p = base.clone();
        if let Some(k) = &fourth[i] {
            p.push(k.clone());
        }
        let party = party_dummy(&content, big, &p, 60);
        let alone = fourth[i].as_ref().map_or(0.0, |k| party_dummy(&content, big, &[k.clone()], 60));
        (party, alone)
    });
    let none = res[0].0;
    println!("\n| Fourth member | Party DPS | Added by the fourth | Its own DPS alone | Added beyond its own |");
    println!("|---|---|---|---|---|");
    let mut rows = Vec::new();
    for (k, (p, a)) in fourth.iter().zip(&res) {
        let name = k.as_ref().map_or("none".to_string(), |k| format!("{} ({})", class(k.class).name, worn_name(k.class, k.equip[1])));
        println!("| {name} | {p:.0} | {:.0} | {a:.0} | {:.0} |", p - none, p - none - a);
        rows.push(format!("{},{p:.1},{a:.1}", q(&name)));
    }
    write_csv("bard_party.csv", "fourth,party_dps,alone_dps", &rows);
}

/// The class flags against the four end bosses alone, with the skilled controller (average and
/// human-like): Druid in each form style and with no forms, Bard in each Ballad style,
/// Summoner in each style, Assassin, Death Knight, Witch and Samurai, and Rogue, Wizard and
/// Knight for comparison. T10 max build (the class set where it does more single-target
/// damage, as `architect_solo`), 3 seeds, 600 s. About 10 minutes on two threads.
/// `cargo test --release -p lw-kernel --features investigation --test combat_investigation class_bosses -- --ignored --nocapture`
#[test]
#[ignore]
fn class_bosses() {
    let t0 = std::time::Instant::now();
    let (content, _, big) = inv_content();
    let mut kits: Vec<(Kit, bool)> = Vec::new();
    let eg = |c: u8| endgame(&content, c, big);
    for s in 0..4 {
        kits.push((eg(DRUID).style(s), false));
    }
    kits.push((eg(DRUID), true));
    for s in 0..4 {
        kits.push((eg(BARD).style(s), false));
    }
    for s in 0..4 {
        kits.push((eg(SUMMONER).style(s), false));
    }
    for c in [ASSASSIN, DEATH_KNIGHT, WITCH, SAMURAI, ROGUE, WIZARD, KNIGHT] {
        kits.push((eg(c), false));
    }
    let bosses = [("the-architect", "convergence"), ("the-fallen-king", "crownless-keep"), ("the-last-astronomer", "dead-observatory"), ("the-first-beast", "primordial-grove")];
    let mut jobs = Vec::new();
    for (k, nf) in &kits {
        for &(b, d) in &bosses {
            for sk in [AVERAGE, HUMANLIKE] {
                for s in 0..3u64 {
                    jobs.push((k.clone(), Ctl::Skilled(Skill { no_form: *nf, ..sk }), b, d, 1000 + s));
                }
            }
        }
    }
    let res = par(jobs.len(), |i| {
        let (k, ctl, b, d, seed) = &jobs[i];
        fight(&content, &[k.clone()], b, d, *seed, *ctl, false, 600)
    });
    let rows: Vec<String> = jobs.iter().zip(&res).map(|((k, ctl, b, _, s), f)| fight_row(b, *ctl, &[k.clone()], *s, false, f)).collect();
    write_csv("class_bosses.csv", FIGHT_HEADER, &rows);
    println!("\n| Class | Kit | Boss | Average player: cleared | deaths | boss left % | Human-like: cleared | deaths | boss left % | time (s) |");
    println!("|---|---|---|---|---|---|---|---|---|---|");
    for (k, nf) in &kits {
        for &(b, _) in &bosses {
            let pick = |hl: bool| -> Vec<&Fight> {
                jobs.iter().zip(&res).filter(|(j, _)| j.0.label == k.label && j.0.class == k.class && j.0.equip == k.equip && j.2 == b && matches!(j.1, Ctl::Skilled(s) if s.no_form == *nf && (s.every == 3) == hl)).map(|(_, f)| f).collect()
            };
            let (a, h) = (pick(false), pick(true));
            let cl = |v: &[&Fight]| v.iter().filter(|f| f.cleared).count();
            println!(
                "| {} | {}{} | {} | {}/{} | {} | {:.0} | {}/{} | {} | {:.0} | {:.0} |",
                class(k.class).name,
                k.label,
                if *nf { ", no forms" } else { "" },
                b,
                cl(&a),
                a.len(),
                a.iter().map(|f| f.deaths).sum::<u32>(),
                mean(&a.iter().map(|f| f.boss_left_pct).collect::<Vec<_>>()),
                cl(&h),
                h.len(),
                h.iter().map(|f| f.deaths).sum::<u32>(),
                mean(&h.iter().map(|f| f.boss_left_pct).collect::<Vec<_>>()),
                mean(&h.iter().map(|f| f.secs).collect::<Vec<_>>())
            );
        }
    }
    println!("{:.0} s", t0.elapsed().as_secs_f64());
}

/// Summoner dungeon clears against two robe-wearing casters on the same worlds: the end
/// dungeons where its bench parties were inconsistent and demon-pit, eight shared seeds,
/// resident brain, T10 mid build, in each Summon style; with the wisps it keeps up and how
/// many of them are destroyed. Then the standard Summoner with the skilled dodge laid over
/// the brain.
/// `cargo test --release -p lw-kernel --features investigation --test combat_investigation summoner_dungeons -- --ignored --nocapture`
#[test]
#[ignore]
fn summoner_dungeons() {
    let t0 = std::time::Instant::now();
    let (content, _, _) = inv_content();
    let mut kits: Vec<(Kit, Option<Skill>, bool)> = Vec::new();
    for s in 0..4 {
        kits.push((Kit::tiered(SUMMONER, item::MAX_TIER, false).style(s), None, true));
    }
    kits.push((Kit::tiered(SUMMONER, item::MAX_TIER, false), Some(HUMANLIKE), true));
    kits.push((Kit::tiered(SORCERER, item::MAX_TIER, false), None, true));
    kits.push((Kit::tiered(NECROMANCER, item::MAX_TIER, false), None, true));
    // The same wand with the ability key held up: what the wisps (and the Lightning) add.
    kits.push((Kit::tiered(SUMMONER, item::MAX_TIER, false), None, false));
    kits.push((Kit::tiered(SORCERER, item::MAX_TIER, false), None, false));
    kit_dungeons(&content, &kits, "summoner_dungeons.csv", 8, 0xE000);
    println!("{:.0} s", t0.elapsed().as_secs_f64());
}

/// Parties of four of each kit through demon-pit and three end dungeons with the resident
/// brain (900 s each), `seeds` shared worlds a dungeon; the bool in each kit says whether the
/// ability key may be used. Prints one row a kit and dungeon, with minion counts.
fn kit_dungeons(content: &Arc<Content>, kits: &[(Kit, Option<Skill>, bool)], csv: &str, seeds: u64, seed0: u64) {
    let dungeons = ["demon-pit", "primordial-grove", "dead-observatory", "crownless-keep"];
    let mut jobs = Vec::new();
    for (ki, _) in kits.iter().enumerate() {
        for (di, &d) in dungeons.iter().enumerate() {
            for s in 0..seeds {
                jobs.push((ki, d, seed0 + di as u64 * 16 + s));
            }
        }
    }
    let res = par(jobs.len(), |i| {
        let (ki, d, seed) = jobs[i];
        brain_run(content, &kits[ki].0, d, seed, 900, kits[ki].1, kits[ki].2)
    });
    let mut rows = Vec::new();
    for ((ki, d, seed), r) in jobs.iter().zip(&res) {
        let (k, dg, ab) = &kits[*ki];
        rows.push(format!("{d},{},{},{},{seed},{},{},{},{},{},{:.2},{},{},{}", q(class(k.class).name), q(if *ab { worn_name(k.class, k.equip[1]) } else { "(not cast)" }), dg.is_some() as u8, r.cleared as u8, r.secs, r.deaths, r.deaths_in_hall, r.boss_left_pct, r.minions_mean, r.minions_made, r.minions_killed, q(&r.killers.join(" | "))));
    }
    write_csv(csv, "dungeon,class,ability,dodge,seed,cleared,secs,deaths,deaths_in_boss_hall,boss_left_pct,minions_mean,minions_made,minions_killed,killers", &rows);
    println!("\n| Class | Ability | Dodge | Dungeon | Cleared | Deaths (in hall) | Boss left (mean %) | Minions alive (mean) | Made | Destroyed |");
    println!("|---|---|---|---|---|---|---|---|---|---|");
    for (ki, (k, dg, ab)) in kits.iter().enumerate() {
        for &d in &dungeons {
            let rs: Vec<&Run> = jobs.iter().zip(&res).filter(|(j, _)| j.0 == ki && j.1 == d).map(|(_, r)| r).collect();
            println!(
                "| {} | {} | {} | {d} | {}/{} | {} ({}) | {:.0} | {:.2} | {} | {} |",
                class(k.class).name,
                if *ab { worn_name(k.class, k.equip[1]) } else { "(not cast)" },
                if dg.is_some() { "yes" } else { "no" },
                rs.iter().filter(|r| r.cleared).count(),
                rs.len(),
                rs.iter().map(|r| r.deaths).sum::<u32>(),
                rs.iter().map(|r| r.deaths_in_hall).sum::<u32>(),
                mean(&rs.iter().map(|r| r.boss_left_pct as f64).collect::<Vec<_>>()),
                mean(&rs.iter().map(|r| r.minions_mean).collect::<Vec<_>>()),
                rs.iter().map(|r| r.minions_made).sum::<u32>(),
                rs.iter().map(|r| r.minions_killed).sum::<u32>()
            );
        }
    }
}

/// Druid and Bard dungeon clears by style, with the ability never cast, against the Archer
/// (the Bard's bow family) on the same worlds: resident brain, T10 mid build, eight shared
/// seeds. Shows whether the Druid's forms are what sinks its parties, and how a Bard party
/// fares in each song.
/// `cargo test --release -p lw-kernel --features investigation --test combat_investigation druid_bard_dungeons -- --ignored --nocapture`
#[test]
#[ignore]
fn druid_bard_dungeons() {
    let t0 = std::time::Instant::now();
    let (content, _, _) = inv_content();
    let mut kits: Vec<(Kit, Option<Skill>, bool)> = Vec::new();
    for c in [DRUID, BARD] {
        for s in 0..4 {
            kits.push((Kit::tiered(c, item::MAX_TIER, false).style(s), None, true));
        }
        kits.push((Kit::tiered(c, item::MAX_TIER, false), None, false));
    }
    kits.push((Kit::tiered(ARCHER, item::MAX_TIER, false), None, true));
    kit_dungeons(&content, &kits, "druid_bard_dungeons.csv", 8, 0xE000);
    println!("{:.0} s", t0.elapsed().as_secs_f64());
}

// ---- S53: Convergence and Demon Pit, the ordinary encounters ------------------------------------

/// One run of a standard party through a dungeon, instrumented by enemy (S53, 2026-12-15).
#[derive(Default, Clone, Debug)]
struct EncRun {
    cleared: bool,
    secs: u32,
    deaths: u32,
    deaths_in_hall: u32,
    boss_left_pct: i32,
    boss_engaged: bool,
    trash: u32,
    trash_killed: u32,
    first_death_s: Option<u32>,
    /// Damage taken (estimated after Defence) and hits, by enemy id.
    by_enemy: BTreeMap<String, (i64, u32)>,
    /// Killing blows, by enemy id and by "enemy: attack".
    kill_enemy: BTreeMap<String, u32>,
    kill_attack: BTreeMap<String, u32>,
    /// Damage from bullets under 0.2 s old (no time to react), and all bullet damage.
    quick: i64,
    total: i64,
    potions: u32,
    /// Bullet damage taken by each party member, in party order.
    member_taken: Vec<i64>,
    /// Bullet damage the first three members take, by enemy id (group-value diagnosis).
    first3_by_enemy: BTreeMap<String, i64>,
    /// Sum over ticks of living monsters targeting each member, and of all engaged monsters.
    member_aggro: Vec<u64>,
    engaged_ticks: u64,
    ticks: u64,
    /// Damage each member dealt to monsters (from `World::dealt`; misses the damage of the
    /// tick a monster dies in, about one hit per kill).
    member_dealt: Vec<i64>,
    /// Ticks the first three members spent under each status, ticks enemies that had a target
    /// spent under each status, and health the first three regained (all sources).
    mate_status: Vec<u64>,
    foe_status: Vec<u64>,
    mate_healed: i64,
    /// Member 0: ticks alive, in a form, and with under 35 mana (a form costs 35).
    first_alive_ticks: u64,
    first_form_ticks: u64,
    first_low_mp_ticks: u64,
    /// Ticks each member was alive and pressing fire, and the route controller's fight,
    /// fall-back and between-fights ticks.
    member_fire: Vec<u64>,
    member_alive: Vec<u64>,
    route_fight: u64,
    route_retreat: u64,
    route_between: u64,
    /// Second the boss first took a target.
    boss_engage_s: Option<u32>,
}

/// A volley's identity for `shooters`: start tick, origin, shot.
type VolleyKey = (u32, i64, i64, u16);

fn volley_key(v: &lw_kernel::world::Volley) -> VolleyKey {
    (v.start, v.origin.x as i64, v.origin.y as i64, v.shot)
}

/// Enemy volleys carry no owner (`owner` is NONE), so each new one is given to the monster of
/// `range` nearest its origin when it appears (within 3 tiles; else "unattributed").
fn note_shooters(w: &World, range: std::ops::RangeInclusive<usize>, into: &mut BTreeMap<VolleyKey, String>) {
    for v in w.volleys.iter().filter(|v| v.hostile && v.start + 1 >= w.tick) {
        let k = volley_key(v);
        if into.contains_key(&k) {
            continue;
        }
        let near = range.clone().filter(|&m| w.monsters[m].pos.dist2(v.origin) <= sq(tiles(3))).min_by_key(|&m| w.monsters[m].pos.dist2(v.origin));
        into.insert(k, near.map_or("unattributed".to_string(), |m| w.content.monster(w.monsters[m].kind).id.clone()));
    }
}

/// What hit a character this tick: `(enemy id, attack label, damage after Defence, bullet age)`.
/// As `hits_this_tick`, with the enemy that fired the volley (from `note_shooters`).
fn hits_by_enemy(w: &World, id: u32, before: &[u32; PIERCE_MEMORY], mask: status::Mask, shooters: &BTreeMap<VolleyKey, String>) -> Vec<(String, String, i64, u32)> {
    let c = &w.chars[id as usize];
    let content = &w.content;
    let new: Vec<u32> = c.pierced_by.iter().copied().filter(|k| *k != 0 && !before.contains(k)).collect();
    let mut out = Vec::new();
    for key in new {
        for v in w.volleys.iter().filter(|v| v.hostile) {
            if (0..v.count).any(|b| v.bullet_key(b) == key) {
                let sd = content.shot(v.shot);
                let def = if sd.armor_pierce { 0 } else { c.stats[DEF] as i32 + content.form(c.form).map_or(0, |f| f.def_add as i32) };
                let taken = status::damage_taken(v.dmg, def, mask) as i64;
                let who = shooters.get(&volley_key(v)).cloned().unwrap_or_else(|| "unattributed".to_string());
                out.push((who, format!("{} x{}", sd.id, v.count), taken, w.tick.saturating_sub(v.start)));
                break;
            }
        }
    }
    out
}

/// A party of `classes` plays `dungeon` with the resident brain exactly as
/// `dungeon_runs.rs`'s `run_seeded` sets it up (same world seed, level, gear and endgame kit, so
/// the plain runs repeat the encounter benchmark's), instrumented by enemy. `dodge_sk` lays the
/// dodge over the brain's moves as `brain_run` does; `danger` (a counterfactual for measurement
/// only) sets every monster of the dungeon to that danger after it opens.
#[allow(clippy::too_many_arguments)]
fn enc_run(content: &Arc<Content>, dungeon: &str, classes: &[u8], level: u16, gear: u8, salt: u64, dodge_sk: Option<Skill>, danger: Option<u8>, limit_s: u32) -> EncRun {
    enc_run_ctl(content, dungeon, classes, level, gear, salt, dodge_sk, danger, limit_s, false)
}

/// `enc_run` with the choice of controller: `route` false is the resident brain (with the
/// dodge laid over it when `dodge_sk` is set); `route` true takes the brains off the party and
/// plays it with the DR-12 route controller (`Route`), dodging with `dodge_sk` (HUMANLIKE when
/// None).
#[allow(clippy::too_many_arguments)]
fn enc_run_ctl(content: &Arc<Content>, dungeon: &str, classes: &[u8], level: u16, gear: u8, salt: u64, dodge_sk: Option<Skill>, danger: Option<u8>, limit_s: u32, route: bool) -> EncRun {
    enc_run_full(content, dungeon, classes, level, gear, salt, dodge_sk, danger, limit_s, route, &[], &[], &[])
}

/// `enc_run_ctl` with each member's ability in style `styles[n]` (when given) and live tuning
/// knobs set on the world (the DR-12 candidates).
#[allow(clippy::too_many_arguments)]
fn enc_run_full(content: &Arc<Content>, dungeon: &str, classes: &[u8], level: u16, gear: u8, salt: u64, dodge_sk: Option<Skill>, danger: Option<u8>, limit_s: u32, route: bool, styles: &[u8], knobs: &[(usize, i32)], kits: &[Kit]) -> EncRun {
    let kind = content.dungeons.iter().position(|d| d.id == dungeon).unwrap() as u8;
    let mut h = Harness::new(WorldConfig::for_seats(0xD06 + classes.len() as u64 + (salt << 20), classes.len() as u32), content.clone(), 0);
    h.world.sites.clear();
    let at = h.world.terrain.realm();
    assert!(h.world.open_instance(kind, at, 3600, 0));
    let slot = h.world.instances.iter().position(|i| i.open && i.dungeon == kind).unwrap();
    let inst = h.world.instances[slot];
    let entrance = h.world.terrain.pockets[slot].entrance;
    let boss = (inst.first + inst.count - 1) as usize;
    if let Some(d) = danger {
        for m in inst.first as usize..=boss {
            h.world.monsters[m].danger = d;
            let hp = h.world.monsters[m].max_hp(content);
            h.world.monsters[m].hp = hp;
        }
    }
    let ids: Vec<usize> = (0..h.world.chars.len()).filter(|&i| h.world.chars[i].kind == Kind::Resident).collect();
    assert_eq!(ids.len(), classes.len());
    for &(i, v) in knobs.iter().chain(kits.iter().flat_map(|k| k.tune.iter())) {
        if i == BEAR_DAZE {
            h.world.econ_cfg.bear_daze = v != 0;
        } else if i == INSPIRED_FLAG {
            h.world.econ_cfg.inspired_dmg = v != 0;
        } else if i == WOLF_C_FLAG {
            h.world.econ_cfg.druid_wolf_c = v != 0;
        } else if i == BEAR_C_FLAG {
            h.world.econ_cfg.druid_bear_c = v != 0;
        } else if i == REGEN_FLAG {
            h.world.econ_cfg.regen_after_hurt = v != 0;
        } else {
            h.world.tune.set(i, v);
        }
    }
    for (n, (&id, &class)) in ids.iter().zip(classes).enumerate() {
        h.world.chars[id].class = class;
        h.world.grant_maturity(id as u32, level, gear);
        let c = &mut h.world.chars[id];
        if gear > MAX_WEAPON {
            c.equip = [item::weapon(class, gear), item::ability(class, gear), item::armor(class, gear), item::ring(0, 5)];
            c.elixirs = std::array::from_fn(|k| elixir_cap(class, k));
            c.recompute();
        }
        if let Some(&st) = styles.get(n) {
            c.equip[1] |= item::Mods { variant: st, ..Default::default() }.pack();
            c.recompute();
        }
        // A whole kit (DR-12 builds): its gear and elixirs in place of the class's tiered set.
        if let Some(k) = kits.get(n) {
            assert_eq!(k.class, class);
            (c.equip, c.elixirs) = (k.equip, k.elixirs);
            c.recompute();
        }
        c.hp = c.max_hp();
        c.pos = entrance;
        let me = h.world.chars[id];
        h.director.brains[id].summoned(&me, &h.world.senses(), h.world.tick);
        h.director.manual[id] = route;
    }
    let mut plan = Route::new(entrance);
    let potions0: u32 = ids.iter().map(|&i| h.world.chars[i].inv[POTION]).sum();
    let boss_max = h.world.monsters[boss].max_hp(content);
    let inside = |h: &Harness| ids.iter().filter(|&&i| h.world.chars[i].online && h.world.chars[i].alive() && h.world.terrain.pocket_at(h.world.chars[i].pos) == Some(slot)).count();
    let mut r = EncRun { trash: (boss - inst.first as usize) as u32, ..Default::default() };
    let mut dealt_prev: std::collections::HashMap<(u32, u32), i32> = std::collections::HashMap::new();
    let mut mate_hp_prev = [0i32; 3];
    let mut low = boss_max;
    let mut t = 0u32;
    let mut spent = 0u32;
    let mut shooters: BTreeMap<VolleyKey, String> = BTreeMap::new();
    while t < limit_s * TICK_HZ && h.world.monsters[boss].respawn_at == 0 && h.world.instances[slot].open && (t < 60 || inside(&h) > 0) {
        if route {
            plan.tick(&mut h.world, &ids, slot, inst.first as usize, boss, &dodge_sk.unwrap_or(HUMANLIKE), t);
            if r.member_fire.len() < ids.len() {
                r.member_fire.resize(ids.len(), 0);
                r.member_alive.resize(ids.len(), 0);
            }
            for (k, &i) in ids.iter().enumerate() {
                let c = &h.world.chars[i];
                if c.alive() {
                    r.member_alive[k] += 1;
                    if c.input.fire {
                        r.member_fire[k] += 1;
                    }
                }
            }
            (r.route_fight, r.route_retreat, r.route_between) = (plan.fight_ticks, plan.retreat_ticks, plan.between_ticks);
        } else if let Some(sk) = dodge_sk {
            let tr = tracks(&h.world, entrance, tiles(400), &sk);
            for &i in &ids {
                dodge(&mut h.world, i as u32, &sk, &tr);
            }
        }
        let before: Vec<([u32; PIERCE_MEMORY], status::Mask, u32, V2, u32)> = ids.iter().map(|&i| {
            let c = &h.world.chars[i];
            (c.pierced_by, c.smask(), c.deaths, c.pos, c.inv[POTION])
        }).collect();
        h.step();
        t += 1;
        note_shooters(&h.world, inst.first as usize..=boss, &mut shooters);
        if t % 300 == 0 {
            let now = h.world.tick;
            shooters.retain(|k, _| k.0 + 600 > now);
        }
        let w = &h.world;
        r.boss_engaged |= w.monsters[boss].target != u32::MAX;
        if r.boss_engaged && r.boss_engage_s.is_none() {
            r.boss_engage_s = Some(t / TICK_HZ);
        }
        if w.monsters[boss].respawn_at == 0 {
            low = low.min(w.monsters[boss].hp);
        }
        if r.member_dealt.len() < ids.len() {
            r.member_dealt.resize(ids.len(), 0);
        }
        {
            let mut now_book = std::collections::HashMap::new();
            for (&m, book) in w.dealt.iter() {
                for &(c, amt) in book {
                    if let Some(k) = ids.iter().position(|&i| i as u32 == c) {
                        let d = amt - dealt_prev.get(&(m, c)).copied().unwrap_or(0);
                        if d > 0 {
                            r.member_dealt[k] += d as i64;
                        }
                        now_book.insert((m, c), amt);
                    }
                }
            }
            dealt_prev = now_book;
        }
        if r.mate_status.is_empty() {
            r.mate_status = vec![0; 64];
            r.foe_status = vec![0; 64];
        }
        {
            let c = &w.chars[ids[0]];
            if c.alive() {
                r.first_alive_ticks += 1;
                if c.form != 0 {
                    r.first_form_ticks += 1;
                }
                if c.mp < 35 {
                    r.first_low_mp_ticks += 1;
                }
            }
        }
        for (k, &i) in ids.iter().enumerate().take(3) {
            let c = &w.chars[i];
            if !c.alive() {
                continue;
            }
            let mk = c.smask();
            for b in 0..64 {
                if status::has(mk, b as u8) {
                    r.mate_status[b] += 1;
                }
            }
            if c.hp > mate_hp_prev[k] && mate_hp_prev[k] > 0 {
                r.mate_healed += (c.hp - mate_hp_prev[k]) as i64;
            }
            mate_hp_prev[k] = c.hp;
        }
        for m in w.monsters.iter() {
            if m.respawn_at != 0 || m.hp <= 0 || m.target == u32::MAX {
                continue;
            }
            let mk = status::mask(&m.status);
            for b in 0..64 {
                if status::has(mk, b as u8) {
                    r.foe_status[b] += 1;
                }
            }
        }
        if r.member_aggro.len() < ids.len() {
            r.member_aggro.resize(ids.len(), 0);
        }
        r.ticks += 1;
        for m in w.monsters.iter() {
            if m.respawn_at != 0 || m.hp <= 0 || m.target == u32::MAX {
                continue;
            }
            r.engaged_ticks += 1;
            if let Some(k) = ids.iter().position(|&i| i as u32 == m.target) {
                r.member_aggro[k] += 1;
            }
        }
        for (k, &i) in ids.iter().enumerate() {
            let (pb, mask, d0, pos0, p0) = before[k];
            spent += p0.saturating_sub(w.chars[i].inv[POTION]);
            let hits = hits_by_enemy(w, i as u32, &pb, mask, &shooters);
            if r.member_taken.len() < ids.len() {
                r.member_taken.resize(ids.len(), 0);
            }
            for (e, _, taken, age) in &hits {
                r.member_taken[k] += taken;
                if k < 3 {
                    *r.first3_by_enemy.entry(e.clone()).or_default() += taken;
                }
                let x = r.by_enemy.entry(e.clone()).or_default();
                x.0 += taken;
                x.1 += 1;
                r.total += taken;
                if *age < 6 {
                    r.quick += taken;
                }
            }
            if w.chars[i].deaths > d0 {
                r.deaths += 1;
                r.first_death_s.get_or_insert(t / TICK_HZ);
                r.deaths_in_hall += in_hall(w, slot, pos0) as u32;
                if hits.is_empty() {
                    *r.kill_enemy.entry("ground/other".into()).or_default() += 1;
                    *r.kill_attack.entry("ground/other".into()).or_default() += 1;
                }
                for (e, a, _, _) in &hits {
                    *r.kill_enemy.entry(e.clone()).or_default() += 1;
                    *r.kill_attack.entry(format!("{e}: {a}")).or_default() += 1;
                }
            }
        }
    }
    let w = &h.world;
    r.cleared = w.monsters[boss].respawn_at != 0 && w.monsters[boss].hp <= 0;
    r.boss_left_pct = if r.cleared { 0 } else { (low.max(0) as i64 * 100 / boss_max.max(1) as i64) as i32 };
    r.trash_killed = (inst.first as usize..boss).filter(|&m| w.monsters[m].respawn_at != 0).count() as u32;
    r.secs = t / TICK_HZ;
    r.potions = spent.min(potions0);
    r
}

/// The six standard parties of `dungeon_runs.rs` (`standard_parties`).
fn standard_parties() -> [(&'static str, &'static [u8]); 6] {
    [
        ("solo knight", &[KNIGHT]),
        ("knight + paladin", &[KNIGHT, PALADIN]),
        ("mixed four", &[KNIGHT, PALADIN, ARCHER, MAGE]),
        ("ranged four", &[ARCHER, MAGE, WIZARD, HUNTER]),
        ("melee four", &[KNIGHT, WARRIOR, SAMURAI, NINJA]),
        ("mixed eight", &[KNIGHT, PALADIN, ARCHER, MAGE, WARRIOR, NECROMANCER, HUNTER, WIZARD]),
    ]
}

/// The roster of a dungeon as it opens: each enemy id with its count, health at the dungeon's
/// danger and at `other` danger, and its attacks (shot x bullets) in its first phase.
fn roster(content: &Arc<Content>, dungeon: &str, other: u8) -> Vec<String> {
    let kind = content.dungeons.iter().position(|d| d.id == dungeon).unwrap() as u8;
    let mut h = Harness::new(WorldConfig::for_seats(0xD06 + 4, 4), content.clone(), 0);
    h.world.sites.clear();
    let at = h.world.terrain.realm();
    assert!(h.world.open_instance(kind, at, 3600, 0));
    let slot = h.world.instances.iter().position(|i| i.open && i.dungeon == kind).unwrap();
    let inst = h.world.instances[slot];
    let mut by: BTreeMap<String, (u32, i32, i32, u8, String)> = BTreeMap::new();
    for m in inst.first as usize..(inst.first + inst.count) as usize {
        let mut mm = h.world.monsters[m];
        let def = content.monster(mm.kind);
        let hp = mm.max_hp(content);
        mm.danger = other;
        let hp2 = mm.max_hp(content);
        let atk = def.phases.first().map_or(String::new(), |p| p.attacks.iter().map(|a| format!("{} x{} every {:.2} s", content.shot(a.shot).id, a.count, a.period as f64 / TICK_HZ as f64)).collect::<Vec<_>>().join("; "));
        let e = by.entry(def.id.clone()).or_insert((0, hp, hp2, h.world.monsters[m].danger, atk));
        e.0 += 1;
    }
    by.into_iter().map(|(id, (n, hp, hp2, d, atk))| format!("| {id} | {n} | {d} | {hp} | {hp2} | {atk} |")).collect()
}

fn top(m: &BTreeMap<String, u32>, n: usize) -> String {
    let mut v: Vec<_> = m.iter().collect();
    v.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    v.into_iter().take(n).map(|(k, x)| format!("{k} {x}")).collect::<Vec<_>>().join("; ")
}

/// S53 (2026-12-15): why parties fail Convergence's ordinary encounters and Demon Pit. The six
/// standard parties of the encounter benchmark, its world seeds, levels and gear, 5 worlds each,
/// 900 s, played five ways: the resident brain as the benchmark has it (repeats its runs); the
/// brain with the human-like dodge; with the perfect dodge (0 ms: an upper bound for dodging);
/// and, as a counterfactual for measurement only (the game is not changed), the roster set to a
/// lower danger with and without the human-like dodge (Convergence 13, its neighbour Crownless
/// Keep's; Demon Pit 4). Writes `encounters_s53.csv` and prints the tables in
/// docs/benchmark-method-and-encounters.md.
/// `cargo test --release -p lw-kernel --features investigation --test combat_investigation encounters_s53 -- --ignored --nocapture`
#[test]
#[ignore]
fn encounters_s53() {
    let t0 = std::time::Instant::now();
    let content = Arc::new(Content::shipped());
    let parties = standard_parties();
    let only: Option<String> = std::env::var("LOTL_ENC_DUNGEON").ok();
    let dungeons: Vec<(&str, u16, u8, u8)> = [("convergence", 20u16, 10u8, 13u8), ("demon-pit", 12, 5, 4)].into_iter().filter(|d| only.as_deref().map_or(true, |o| o == d.0)).collect();
    let variants: [(&str, Option<Skill>, bool); 5] = [("brain", None, false), ("brain + human-like dodge", Some(HUMANLIKE), false), ("brain + perfect dodge", Some(PERFECT), false), ("brain, roster at lower danger", None, true), ("brain + human-like dodge, roster at lower danger", Some(HUMANLIKE), true)];
    let mut jobs = Vec::new();
    for (di, _) in dungeons.iter().enumerate() {
        for vi in 0..variants.len() {
            for pi in 0..parties.len() {
                for salt in 0..5u64 {
                    jobs.push((di, vi, pi, salt));
                }
            }
        }
    }
    let res = par(jobs.len(), |j| {
        let (di, vi, pi, salt) = jobs[j];
        let (d, level, gear, low) = dungeons[di];
        let (_, sk, lower) = variants[vi];
        enc_run(&content, d, parties[pi].1, level, gear, salt, sk, lower.then_some(low), 900)
    });
    let mut rows = Vec::new();
    for (&(di, vi, pi, salt), r) in jobs.iter().zip(&res) {
        let dmg = r.by_enemy.iter().map(|(k, v)| format!("{k}: {} in {} hits", v.0, v.1)).collect::<Vec<_>>().join("; ");
        rows.push(format!("{},{},{},{salt},{},{},{},{},{},{},{},{},{},{},{},{},{},{}", dungeons[di].0, q(variants[vi].0), q(parties[pi].0), r.cleared as u8, r.secs, r.deaths, r.deaths_in_hall, r.boss_engaged as u8, r.boss_left_pct, r.trash_killed, r.trash, r.first_death_s.map_or("never".into(), |x| x.to_string()), r.potions, r.quick, r.total, q(&top(&r.kill_attack, 99)), q(&dmg)));
    }
    write_csv("encounters_s53.csv", "dungeon,controller,party,salt,cleared,secs,deaths,deaths_in_boss_hall,boss_engaged,boss_left_pct,trash_killed,trash,first_death_s,potions_used,damage_from_bullets_under_0.2s,bullet_damage,killing_blows_by_attack,damage_taken_by_enemy", &rows);
    for (di, &(d, level, gear, low)) in dungeons.iter().enumerate() {
        println!("\n## {d}: level {level}, T{gear}; lower-danger counterfactual: {low}\n");
        println!("| Enemy | Count | Danger | Health | Health at danger {low} | First-phase attacks |\n|---|---|---|---|---|---|");
        for l in roster(&content, d, low) {
            println!("{l}");
        }
        println!("\n| Controller | Cleared /30 | Deaths per run | Deaths before boss hall | Boss engaged (runs) | Boss health left (mean %) | Trash killed (mean %) | Bullet damage under 0.2 s old | Clears by party (solo / K+P / mixed 4 / ranged 4 / melee 4 / mixed 8) |\n|---|---|---|---|---|---|---|---|---|");
        for (vi, v) in variants.iter().enumerate() {
            let rs: Vec<(&(usize, usize, usize, u64), &EncRun)> = jobs.iter().zip(&res).filter(|(j, _)| j.0 == di && j.1 == vi).collect();
            let n = rs.len() as f64;
            let deaths: u32 = rs.iter().map(|x| x.1.deaths).sum();
            let hall: u32 = rs.iter().map(|x| x.1.deaths_in_hall).sum();
            let (q_, tot) = rs.iter().fold((0i64, 0i64), |a, x| (a.0 + x.1.quick, a.1 + x.1.total));
            let by_party = (0..parties.len()).map(|p| format!("{}/5", rs.iter().filter(|x| x.0 .2 == p && x.1.cleared).count())).collect::<Vec<_>>().join(" ");
            println!("| {} | {} | {:.2} | {} of {} | {} | {:.0} | {:.0} | {:.0}% | {} |", v.0, rs.iter().filter(|x| x.1.cleared).count(), deaths as f64 / n, deaths - hall, deaths, rs.iter().filter(|x| x.1.boss_engaged).count(), mean(&rs.iter().map(|x| x.1.boss_left_pct as f64).collect::<Vec<_>>()), mean(&rs.iter().map(|x| 100.0 * x.1.trash_killed as f64 / x.1.trash.max(1) as f64).collect::<Vec<_>>()), 100.0 * q_ as f64 / tot.max(1) as f64, by_party);
        }
        for (vi, v) in variants.iter().enumerate() {
            let rs: Vec<&EncRun> = jobs.iter().zip(&res).filter(|(j, _)| j.0 == di && j.1 == vi).map(|(_, r)| r).collect();
            let mut dmg: BTreeMap<String, i64> = BTreeMap::new();
            let (mut ke, mut ka) = (BTreeMap::new(), BTreeMap::new());
            for r in &rs {
                for (k, x) in &r.by_enemy {
                    *dmg.entry(k.clone()).or_default() += x.0;
                }
                for (k, x) in &r.kill_enemy {
                    *ke.entry(k.clone()).or_default() += *x;
                }
                for (k, x) in &r.kill_attack {
                    *ka.entry(k.clone()).or_default() += *x;
                }
            }
            let tot: i64 = dmg.values().sum();
            let mut dv: Vec<_> = dmg.into_iter().collect();
            dv.sort_by(|a, b| b.1.cmp(&a.1));
            println!("\n{}: damage taken by enemy: {}", v.0, dv.iter().take(8).map(|(k, x)| format!("{k} {:.0}%", 100.0 * *x as f64 / tot.max(1) as f64)).collect::<Vec<_>>().join("; "));
            println!("{}: killing blows by enemy: {}", v.0, top(&ke, 8));
            println!("{}: killing blows by attack: {}", v.0, top(&ka, 8));
        }
    }
    println!("\n{} runs in {:.0} s", jobs.len(), t0.elapsed().as_secs_f64());
}

// ---- DR-12: Druid forms and Bard songs, live against the candidates (P121 sections 7-8) --------

/// A kit with live tuning knobs set (the DR-12 candidates), and a label naming them.
fn tuned(mut k: Kit, knobs: &[(usize, i32)], name: &str) -> Kit {
    k.tune = knobs.to_vec();
    if !name.is_empty() {
        k.label = format!("{} [{name}]", k.label);
    }
    k
}

/// What one character does to dummies of `kind` at `at10` (tenths of a tile from it) standing
/// still for `secs_n` seconds after the settle, ability allowed: damage a second (all dummies),
/// the share of ticks in a form, mana spent a second, casts, and the share of ticks the status
/// `watch` was on it.
#[derive(Default, Clone, Debug)]
struct Solo {
    dps: f64,
    form_pct: f64,
    mana_s: f64,
    casts: u32,
    watch_pct: f64,
}

fn solo(content: &Arc<Content>, kind: u16, k: &Kit, at10: &[(i32, i32)], secs_n: u32, watch: u8) -> Solo {
    let mut w = arena(content, 107);
    let me = w.terrain.realm();
    let id = hero(&mut w, k, 107, me);
    let at: Vec<V2> = at10.iter().map(|&(x, y)| V2::new(me.x + tenths(x), me.y + tenths(y))).collect();
    let ms: Vec<usize> = at.iter().map(|&p| dummy(&mut w, kind, 14, p)).collect();
    for _ in 0..70 {
        w.step();
        refill(&mut w, &ms, &at);
    }
    let mut r = Solo::default();
    let (mut total, mut form_t, mut watch_t, mut spent) = (0i64, 0u32, 0u32, 0i64);
    for t in 0..secs_n * TICK_HZ {
        baseline(&mut w, id, &[], STILL, t);
        let (cd0, mp0) = (w.chars[id as usize].ability_cd, w.chars[id as usize].mp);
        w.step();
        let c = &w.chars[id as usize];
        r.casts += (c.ability_cd > cd0) as u32;
        spent += (mp0 - c.mp).max(0) as i64;
        form_t += (c.form != 0) as u32;
        watch_t += (watch != NO_STATUS && status::has(c.smask(), watch)) as u32;
        total += refill(&mut w, &ms, &at);
        let c = &mut w.chars[id as usize];
        (c.pos, c.last_pos) = (me, me);
    }
    let n = (secs_n * TICK_HZ) as f64;
    r.dps = total as f64 / secs_n as f64;
    r.form_pct = 100.0 * form_t as f64 / n;
    r.watch_pct = 100.0 * watch_t as f64 / n;
    r.mana_s = spent as f64 / secs_n as f64;
    r
}

/// A party in a column one tile apart (the first kit in the middle), 4 tiles from one dummy of
/// `kind`, the baseline policy with allies, `secs_n` seconds: the party's damage a second, the
/// share of ally-ticks (everyone but the first) with status `watch`, and the first member's
/// mana spent a second. `cast`: the first member may use its ability.
fn party_run(content: &Arc<Content>, kind: u16, kits: &[Kit], secs_n: u32, watch: u8, cast: bool) -> (f64, f64, f64) {
    let mut w = arena(content, 107);
    let me = w.terrain.realm();
    let n = kits.len() as i32;
    // Middle first: 0, +1, -1, +2, -2 ...
    let spots: Vec<V2> = (0..n).map(|k| { let off = (k + 1) / 2 * if k % 2 == 1 { 1 } else { -1 }; V2::new(me.x, me.y + tiles(off)) }).collect();
    let ids: Vec<u32> = kits.iter().zip(&spots).enumerate().map(|(k, (kit, &p))| hero(&mut w, kit, 107 + k as u64, p)).collect();
    let at = [V2::new(me.x + tiles(4), me.y)];
    let m = dummy(&mut w, kind, 14, at[0]);
    for _ in 0..70 {
        w.step();
        refill(&mut w, &[m], &at);
    }
    let (mut total, mut watch_t, mut spent) = (0i64, 0u64, 0i64);
    for t in 0..secs_n * TICK_HZ {
        for &i in &ids {
            let others: Vec<u32> = ids.iter().copied().filter(|&o| o != i).collect();
            baseline(&mut w, i, &others, STILL, t);
        }
        if !cast {
            w.chars[ids[0] as usize].input.ability = false;
        }
        let mp0 = w.chars[ids[0] as usize].mp;
        w.step();
        spent += (mp0 - w.chars[ids[0] as usize].mp).max(0) as i64;
        total += refill(&mut w, &[m], &at);
        for &i in &ids[1..] {
            watch_t += (watch != NO_STATUS && status::has(w.chars[i as usize].smask(), watch)) as u64;
        }
        for (k, &i) in ids.iter().enumerate() {
            let c = &mut w.chars[i as usize];
            (c.pos, c.last_pos) = (spots[k], spots[k]);
        }
    }
    let allies = (ids.len() as u64 - 1).max(1) * (secs_n * TICK_HZ) as u64;
    (total as f64 / secs_n as f64, 100.0 * watch_t as f64 / allies as f64, spent as f64 / secs_n as f64)
}

/// Bosses alone and parties of four through dungeons for a list of kits: (boss clears, boss
/// runs, deaths, mean seconds of the clears, health lost per second alive) with the human-like
/// controller against the four end bosses (3 seeds, 600 s); and per dungeon set (four of the
/// kit, then the kit with Knight, Priest and Archer) the clears out of runs and deaths, resident
/// brain, 8 shared seeds, the three end dungeons.
struct Enc {
    boss_cleared: usize,
    boss_runs: usize,
    boss_deaths: u32,
    boss_secs: f64,
    boss_lost_s: f64,
    same4: (usize, usize, u32),
    mixed4: (usize, usize, u32),
    same4_dodge: (usize, usize, u32),
}

const END_BOSSES: [(&str, &str); 4] = [("the-architect", "convergence"), ("the-fallen-king", "crownless-keep"), ("the-last-astronomer", "dead-observatory"), ("the-first-beast", "primordial-grove")];
const END_DUNGEONS: [&str; 3] = ["primordial-grove", "dead-observatory", "crownless-keep"];

fn encounters(content: &Arc<Content>, big: u16, kits: &[(Kit, bool)]) -> Vec<Enc> {
    encounters_with(content, big, kits, false)
}

/// `encounters`; `as_is`: the bosses are fought in the kit itself, not the endgame build.
fn encounters_with(content: &Arc<Content>, big: u16, kits: &[(Kit, bool)], as_is: bool) -> Vec<Enc> {
    // Bosses: the kit's own class at the endgame build (the better of T10 and its set), with
    // its style and knobs carried over.
    let mut bjobs = Vec::new();
    for (ki, (k, ab)) in kits.iter().enumerate() {
        let mut e = if as_is { k.clone() } else { endgame(content, k.class, big) };
        e.equip[1] = (e.equip[1] & !item::Mods { variant: 3, ..Default::default() }.pack()) | (k.equip[1] & item::Mods { variant: 3, ..Default::default() }.pack());
        e.tune = k.tune.clone();
        for &(b, d) in &END_BOSSES {
            for s in 0..3u64 {
                bjobs.push((ki, e.clone(), *ab, b, d, 1000 + s));
            }
        }
    }
    let bres = par(bjobs.len(), |i| {
        let (_, k, ab, b, d, seed) = &bjobs[i];
        fight(content, &[k.clone()], b, d, *seed, Ctl::Skilled(Skill { no_form: !*ab, ..HUMANLIKE }), false, 600)
    });
    let mates = [KNIGHT, PRIEST_CLASS, ARCHER];
    let mut djobs = Vec::new();
    for (ki, _) in kits.iter().enumerate() {
        for (di, &d) in END_DUNGEONS.iter().enumerate() {
            for s in 0..8u64 {
                for mode in 0..3u8 {
                    djobs.push((ki, d, 0xE000 + di as u64 * 16 + s, mode));
                }
            }
        }
    }
    let dres = par(djobs.len(), |i| {
        let (ki, d, seed, mode) = djobs[i];
        let (k, ab) = &kits[ki];
        match mode {
            0 => brain_run(content, k, d, seed, 900, None, *ab),
            1 => {
                let mut ks = vec![k.clone()];
                ks.extend(mates.iter().map(|&c| Kit::tiered(c, item::MAX_TIER, false)));
                // The ability key is the kit's own choice for everyone (the mates cast too when it does).
                brain_run_kits(content, &ks, d, seed, 900, None, *ab)
            }
            _ => brain_run(content, k, d, seed, 900, Some(HUMANLIKE), *ab),
        }
    });
    (0..kits.len()).map(|ki| {
        let fs: Vec<&Fight> = bjobs.iter().zip(&bres).filter(|(j, _)| j.0 == ki).map(|(_, f)| f).collect();
        let lost: i64 = fs.iter().map(|f| f.taken.values().map(|v| v.0).sum::<i64>() + f.ground).sum();
        let alive: u32 = fs.iter().map(|f| f.alive_ticks).sum();
        let dset = |mode: u8| -> (usize, usize, u32) {
            let rs: Vec<&Run> = djobs.iter().zip(&dres).filter(|(j, _)| j.0 == ki && j.3 == mode).map(|(_, r)| r).collect();
            (rs.iter().filter(|r| r.cleared).count(), rs.len(), rs.iter().map(|r| r.deaths).sum())
        };
        let cleared: Vec<&&Fight> = fs.iter().filter(|f| f.cleared).collect();
        Enc {
            boss_cleared: cleared.len(),
            boss_runs: fs.len(),
            boss_deaths: fs.iter().map(|f| f.deaths).sum(),
            boss_secs: mean(&cleared.iter().map(|f| f.secs).collect::<Vec<_>>()),
            boss_lost_s: lost as f64 / (alive.max(1) as f64 / TICK_HZ as f64),
            same4: dset(0),
            mixed4: dset(1),
            same4_dodge: dset(2),
        }
    }).collect()
}

fn frac(x: (usize, usize, u32)) -> String {
    format!("{}/{} ({} deaths)", x.0, x.1, x.2)
}

/// DR-12, P121 section 7: every Druid Charm (Wolf, Bear, Hawk, Serpent) and no form, live and
/// with the melee-form candidate (`druid_forms_c`): reach, speed, Defence, single-target and
/// five-target damage, form uptime, mana, bosses alone and dungeon parties. T10 mid build for
/// the dummies and dungeons, the endgame build for the bosses. About 10 minutes on 3 threads.
/// `cargo test --release -p lw-kernel --features investigation --test combat_investigation dr12_druid -- --ignored --nocapture`
#[test]
#[ignore]
fn dr12_druid() {
    let t0 = std::time::Instant::now();
    let (content, small, big) = inv_content();
    let variants: [(&str, Vec<(usize, i32)>); 2] = [("live", vec![]), ("candidate", vec![(lw_kernel::tune::DRUID_FORMS_C, 2)])];
    let mut kits: Vec<(Kit, bool, &str)> = Vec::new();
    for (vn, knobs) in &variants {
        for s in 0..4 {
            if *vn == "candidate" && s == 3 {
                continue; // Serpent has no candidate row: the same as live.
            }
            kits.push((tuned(Kit::tiered(DRUID, item::MAX_TIER, false).style(s), knobs, vn), true, vn));
        }
    }
    kits.push((Kit::tiered(DRUID, item::MAX_TIER, false), false, "live"));
    for c in [KNIGHT, SAMURAI, ARCHER] {
        kits.push((Kit::tiered(c, item::MAX_TIER, false), true, "reference"));
    }
    // The form a kit takes, and its reach, speed and Defence.
    let form_of = |k: &Kit, ab: bool| -> Option<lw_kernel::form::FormDef> {
        if !ab || k.class != DRUID {
            return None;
        }
        let a = item::worn_ability(k.class, k.equip[1]);
        if a.form.0.is_empty() {
            return None;
        }
        let cand = k.tune.iter().find(|&&(i, _)| i == lw_kernel::tune::DRUID_FORMS_C).map_or(0, |x| x.1);
        let cand = cand == 2 || (cand == 1 && a.form.0 != "hawk");
        let id = if cand && content.form_id(&format!("{}-c", a.form.0)) > 0 { format!("{}-c", a.form.0) } else { a.form.0.to_string() };
        content.forms.iter().find(|f| f.id == id).cloned()
    };
    // Dummies at 80% of the reach in a form (the claw has to touch), else 2.5 tiles.
    let dist = |k: &Kit, ab: bool| -> i32 {
        match form_of(k, ab).and_then(|f| f.weapon) {
            Some((s, _, _)) => ((content.shot(s).range() * 8 / 10) as i64 * 10 / ONE as i64) as i32,
            None => 25,
        }
    };
    let solo_res = par(kits.len() * 2, |i| {
        let (k, ab, _) = &kits[i / 2];
        let d = dist(k, *ab).max(6);
        let mut k = k.clone();
        if !*ab {
            k.equip[1] = 0;
        }
        if i % 2 == 0 {
            solo(&content, big, &k, &[(d, 0)], 60, NO_STATUS)
        } else {
            let s = 12.0 / 6.0;
            let pts: Vec<(i32, i32)> = [(0.0, 0.0), (5.0 * s, -6.0 * s), (5.0 * s, 6.0 * s), (10.0 * s, -3.0 * s), (10.0 * s, 3.0 * s)].iter().map(|&(x, y): &(f64, f64)| ((d as f64 + x).round() as i32, y.round() as i32)).collect();
            solo(&content, small, &k, &pts, 60, NO_STATUS)
        }
    });
    let enc = encounters(&content, big, &kits.iter().map(|(k, ab, _)| (k.clone(), *ab)).collect::<Vec<_>>());
    println!("\n| Class | Charm | Config | Reach (tiles) | Move speed | Defence added | One target DPS | Five targets DPS | Form uptime | Mana a second | Bosses alone, human-like: cleared | deaths | lost per s alive | Four of it: end dungeons | With Knight, Priest, Archer | Four of it, human-like dodge |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    let mut rows = Vec::new();
    for (ki, (k, ab, vn)) in kits.iter().enumerate() {
        let f = form_of(k, *ab);
        let reach = match f.as_ref().and_then(|f| f.weapon) {
            Some((s, _, _)) => content.shot(s).range(),
            None => item::weapon_reach(&content, k.class, k.equip[0]),
        } as f64 / ONE as f64;
        let (one, five) = (&solo_res[ki * 2], &solo_res[ki * 2 + 1]);
        let e = &enc[ki];
        let charm = if *ab { worn_name(k.class, k.equip[1]).to_string() } else { "(none cast)".into() };
        println!(
            "| {} | {charm} | {vn} | {reach:.1} | {}% | {} | {:.0} | {:.0} | {:.0}% | {:.1} | {}/{} | {} | {:.0} | {} | {} | {} |",
            class(k.class).name,
            f.as_ref().map_or(100, |f| f.speed_pct),
            f.as_ref().map_or(0, |f| f.def_add),
            one.dps,
            five.dps,
            one.form_pct,
            one.mana_s,
            e.boss_cleared,
            e.boss_runs,
            e.boss_deaths,
            e.boss_lost_s,
            frac(e.same4),
            frac(e.mixed4),
            frac(e.same4_dodge)
        );
        rows.push(format!("{},{},{vn},{reach:.2},{},{},{:.1},{:.1},{:.1},{:.2},{},{},{},{:.1},{:.1},{},{},{},{},{},{},{},{},{}", q(class(k.class).name), q(&charm), f.as_ref().map_or(100, |f| f.speed_pct), f.as_ref().map_or(0, |f| f.def_add), one.dps, five.dps, one.form_pct, one.mana_s, e.boss_cleared, e.boss_runs, e.boss_deaths, e.boss_secs, e.boss_lost_s, e.same4.0, e.same4.1, e.same4.2, e.mixed4.0, e.mixed4.1, e.mixed4.2, e.same4_dodge.0, e.same4_dodge.1, e.same4_dodge.2));
    }
    write_csv("dr12_druid.csv", "class,charm,config,reach_tiles,speed_pct,def_add,one_target_dps,five_target_dps,form_uptime_pct,mana_per_s,boss_cleared,boss_runs,boss_deaths,boss_clear_secs,boss_lost_per_s_alive,same4_cleared,same4_runs,same4_deaths,mixed4_cleared,mixed4_runs,mixed4_deaths,same4_dodge_cleared,same4_dodge_runs,same4_dodge_deaths", &rows);
    println!("{:.0} s", t0.elapsed().as_secs_f64());
}

/// DR-12, P121 section 8: the Bard in each Lute style and not casting, live and with Inspired
/// adding weapon damage (`inspired_dmg` 15 and 25): its own damage, what its song adds to
/// parties of two, four and eight (against the same party with the Bard not casting, and with
/// an Archer in its place), buff uptime on allies, mana, bosses alone and dungeon parties.
/// About 8 minutes on 3 threads.
/// `cargo test --release -p lw-kernel --features investigation --test combat_investigation dr12_bard -- --ignored --nocapture`
#[test]
#[ignore]
fn dr12_bard() {
    let t0 = std::time::Instant::now();
    let (content, _, big) = inv_content();
    let knob = lw_kernel::tune::INSPIRED_DMG;
    let variants: [(&str, Vec<(usize, i32)>); 3] = [("live", vec![]), ("Inspired +15%", vec![(knob, 15)]), ("Inspired +25%", vec![(knob, 25)])];
    let mut kits: Vec<(Kit, bool, &str)> = Vec::new();
    for (vn, knobs) in &variants {
        for s in 0..4 {
            if *vn != "live" && s != 0 {
                continue; // Only Ballad gives Inspired.
            }
            kits.push((tuned(Kit::tiered(BARD, item::MAX_TIER, false).style(s), knobs, vn), true, vn));
        }
    }
    kits.push((Kit::tiered(BARD, item::MAX_TIER, false), false, "live"));
    let groups: [(&str, Vec<u8>); 3] = [("2", vec![KNIGHT]), ("4", vec![KNIGHT, ARCHER, WIZARD]), ("8", vec![KNIGHT, ARCHER, WIZARD, PALADIN, WARRIOR, NINJA, SORCERER])];
    // Per kit: own DPS; per group: party DPS casting, not casting, the status uptime on allies,
    // the Bard's mana a second. Then the same parties with an Archer in the Bard's place.
    let mut jobs: Vec<(usize, usize, bool)> = Vec::new();
    for ki in 0..kits.len() {
        for gi in 0..groups.len() {
            jobs.push((ki, gi, true));
            jobs.push((ki, gi, false));
        }
    }
    let watch = |k: &Kit| item::worn_ability(k.class, k.equip[1]).on_allies.0;
    let pres = par(jobs.len(), |j| {
        let (ki, gi, cast) = jobs[j];
        let k = &kits[ki].0;
        let mut p = vec![k.clone()];
        p.extend(groups[gi].1.iter().map(|&c| Kit::tiered(c, item::MAX_TIER, false)));
        party_run(&content, big, &p, 60, watch(k), cast && kits[ki].1)
    });
    let archer = par(groups.len(), |gi| {
        let mut p = vec![Kit::tiered(ARCHER, item::MAX_TIER, false)];
        p.extend(groups[gi].1.iter().map(|&c| Kit::tiered(c, item::MAX_TIER, false)));
        party_run(&content, big, &p, 60, NO_STATUS, true).0
    });
    let own = par(kits.len(), |ki| {
        let (k, ab, _) = &kits[ki];
        let mut k = k.clone();
        if !*ab {
            k.equip[1] = 0;
        }
        solo(&content, big, &k, &[(25, 0)], 60, watch(&k))
    });
    let enc = encounters(&content, big, &kits.iter().map(|(k, ab, _)| (k.clone(), *ab)).collect::<Vec<_>>());
    println!("\nArcher in the Bard's place, party DPS: {}", groups.iter().zip(&archer).map(|(g, a)| format!("{} players {a:.0}", g.0)).collect::<Vec<_>>().join("; "));
    println!("\n| Lute | Config | Own DPS (alone) | Song on self | Mana a second | 2: added by the song | 4: added | 8: added | Ally uptime (4) | Party DPS (4) vs Archer's party | Bosses alone, human-like | deaths | lost per s alive | Four Bards: end dungeons | Bard + Knight, Priest, Archer | Four, human-like dodge |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    let mut rows = Vec::new();
    for (ki, (k, ab, vn)) in kits.iter().enumerate() {
        let get = |gi: usize, cast: bool| pres[jobs.iter().position(|&j| j == (ki, gi, cast)).unwrap()];
        let added: Vec<f64> = (0..groups.len()).map(|gi| get(gi, true).0 - get(gi, false).0).collect();
        let e = &enc[ki];
        let lute = if *ab { worn_name(k.class, k.equip[1]).to_string() } else { "(not cast)".into() };
        let (p4, up4, mana4) = get(1, true);
        println!(
            "| {lute} | {vn} | {:.0} | {:.0}% | {:.1} | {:.0} | {:.0} | {:.0} | {up4:.0}% | {p4:.0} vs {:.0} | {}/{} | {} | {:.0} | {} | {} | {} |",
            own[ki].dps, own[ki].watch_pct, mana4, added[0], added[1], added[2], archer[1], e.boss_cleared, e.boss_runs, e.boss_deaths, e.boss_lost_s, frac(e.same4), frac(e.mixed4), frac(e.same4_dodge)
        );
        rows.push(format!("{},{vn},{:.1},{:.1},{mana4:.2},{:.1},{:.1},{:.1},{up4:.1},{p4:.1},{:.1},{},{},{},{:.1},{},{},{},{},{},{},{},{},{}", q(&lute), own[ki].dps, own[ki].watch_pct, added[0], added[1], added[2], archer[1], e.boss_cleared, e.boss_runs, e.boss_deaths, e.boss_lost_s, e.same4.0, e.same4.1, e.same4.2, e.mixed4.0, e.mixed4.1, e.mixed4.2, e.same4_dodge.0, e.same4_dodge.1, e.same4_dodge.2));
    }
    write_csv("dr12_bard.csv", "lute,config,own_dps,song_on_self_pct,mana_per_s_party4,added_2,added_4,added_8,ally_uptime_4_pct,party4_dps,archer_party4_dps,boss_cleared,boss_runs,boss_deaths,boss_lost_per_s_alive,same4_cleared,same4_runs,same4_deaths,mixed4_cleared,mixed4_runs,mixed4_deaths,same4_dodge_cleared,same4_dodge_runs,same4_dodge_deaths", &rows);
    println!("{:.0} s", t0.elapsed().as_secs_f64());
}

/// DR-12: every dungeon of danger 10 and up (the Abyss stages aside; `abyss_finale.rs` measures
/// them through a real collapse) played by a mixed party of four and of eight at level 20 in
/// the T10 kit, 6 worlds each, with the resident brain alone, with the human-like dodge and
/// with the perfect dodge laid over it. Clears, median clear seconds and deaths, to set the
/// clears an hour behind the danger 11-20 loot scaling (docs/dungeon-progression-dr12-2026-12-16.md).
/// About 6 minutes on 3 threads.
/// `cargo test --release -p lw-kernel --features investigation --test combat_investigation dr12_dungeons -- --ignored --nocapture`
#[test]
#[ignore]
fn dr12_dungeons() {
    let t0 = std::time::Instant::now();
    let content = Arc::new(Content::shipped());
    let parties = standard_parties();
    let picked = [2usize, 5];
    let variants: [(&str, Option<Skill>); 3] = [("brain", None), ("brain + human-like dodge", Some(HUMANLIKE)), ("brain + perfect dodge", Some(PERFECT))];
    let dungeons: Vec<(String, u8, u8)> = content.dungeons.iter().filter(|d| !d.legendary && d.danger.max(d.tier) >= 10).map(|d| (d.id.clone(), d.danger.max(d.tier), d.tier)).collect();
    let mut jobs = Vec::new();
    for di in 0..dungeons.len() {
        for vi in 0..variants.len() {
            for &pi in &picked {
                for salt in 0..6u64 {
                    jobs.push((di, vi, pi, salt));
                }
            }
        }
    }
    let res = par(jobs.len(), |j| {
        let (di, vi, pi, salt) = jobs[j];
        enc_run(&content, &dungeons[di].0, parties[pi].1, MAX_LEVEL, item::MAX_TIER, salt, variants[vi].1, None, 900)
    });
    let mut rows = Vec::new();
    for (&(di, vi, pi, salt), r) in jobs.iter().zip(&res) {
        rows.push(format!("{},{},{},{},{},{salt},{},{},{},{}", dungeons[di].0, dungeons[di].1, dungeons[di].2, q(variants[vi].0), q(parties[pi].0), r.cleared as u8, r.secs, r.deaths, r.boss_left_pct));
    }
    write_csv("dr12_dungeons.csv", "dungeon,danger,tier,controller,party,salt,cleared,secs,deaths,boss_left_pct", &rows);
    println!("\n| Dungeon | Danger | Controller | Four: cleared | median s | deaths/run | Eight: cleared | median s | deaths/run |\n|---|---|---|---|---|---|---|---|---|");
    for (di, (d, danger, _)) in dungeons.iter().enumerate() {
        for (vi, v) in variants.iter().enumerate() {
            let cell = |pi: usize| {
                let rs: Vec<&EncRun> = jobs.iter().zip(&res).filter(|(j, _)| j.0 == di && j.1 == vi && j.2 == pi).map(|(_, r)| r).collect();
                let mut cs: Vec<u32> = rs.iter().filter(|r| r.cleared).map(|r| r.secs).collect();
                cs.sort();
                let med = if cs.is_empty() { "-".to_string() } else { format!("{}", cs[cs.len() / 2]) };
                format!("{}/{} | {med} | {:.2}", cs.len(), rs.len(), rs.iter().map(|r| r.deaths).sum::<u32>() as f64 / rs.len() as f64)
            };
            println!("| {d} | {danger} | {} | {} | {} |", v.0, cell(2), cell(5));
        }
    }
    println!("{} runs in {:.0} s", jobs.len(), t0.elapsed().as_secs_f64());
}

/// DR-12 diagnostic: what Berserk and Inspired (with `inspired_dmg` 25) are each worth to one
/// character on the boss-sized dummy, held on it every tick, weapon and ability as usual.
#[test]
#[ignore]
fn dr12_buff_worth() {
    let (content, _, big) = inv_content();
    let cases: Vec<(u8, u8, i32)> = [KNIGHT, ARCHER, WIZARD, PALADIN, WARRIOR, NINJA, SORCERER].iter().flat_map(|&c| [(c, NO_STATUS, 0), (c, status::BERSERK, 0), (c, status::INSPIRED, 25), (c, status::INSPIRED, 0)]).collect();
    let res = par(cases.len(), |i| {
        let (c, st, knob) = cases[i];
        let k = Kit::tiered(c, item::MAX_TIER, false);
        let mut w = arena(&content, 107);
        w.tune.set(lw_kernel::tune::INSPIRED_DMG, knob);
        let me = w.terrain.realm();
        let id = hero(&mut w, &k, 107, me);
        let at = [V2::new(me.x + tiles(4), me.y)];
        let m = dummy(&mut w, big, 14, at[0]);
        for _ in 0..70 {
            w.step();
            refill(&mut w, &[m], &at);
        }
        let (mut total, mut weapon_only) = (0i64, 0i64);
        for pass in 0..2 {
            for t in 0..60 * TICK_HZ {
                baseline(&mut w, id, &[], STILL, t);
                if pass == 1 {
                    w.chars[id as usize].input.ability = false;
                }
                if st != NO_STATUS {
                    status::give(&mut w.chars[id as usize].status, st, 30);
                }
                w.step();
                let d = refill(&mut w, &[m], &at);
                if pass == 0 { total += d } else { weapon_only += d }
                let c = &mut w.chars[id as usize];
                (c.pos, c.last_pos) = (me, me);
            }
        }
        (total as f64 / 60.0, weapon_only as f64 / 60.0)
    });
    println!("| Class | Status | DPS | Weapon only |\n|---|---|---|---|");
    for ((c, st, knob), (a, b)) in cases.iter().zip(&res) {
        let name = match (*st, *knob) { (NO_STATUS, _) => "none".to_string(), (s, 0) if s == status::BERSERK => "Berserk".into(), (_, 0) => "Inspired (range only)".into(), _ => format!("Inspired +{knob}%") };
        println!("| {} | {name} | {a:.0} | {b:.0} |", class(*c).name);
    }
}

/// DR-12 diagnostic: War Song and Ballad (+25%) with each mate of the four-party alone.
#[test]
#[ignore]
fn dr12_song_pairs() {
    let (content, _, big) = inv_content();
    let mut jobs = Vec::new();
    for mates in [vec![KNIGHT], vec![ARCHER], vec![WIZARD], vec![KNIGHT, ARCHER], vec![KNIGHT, WIZARD], vec![ARCHER, WIZARD], vec![KNIGHT, ARCHER, WIZARD]] {
        for (s, knob) in [(2u8, 0), (0, 25)] {
            for cast in [true, false] {
                jobs.push((mates.clone(), s, knob, cast));
            }
        }
    }
    let res = par(jobs.len(), |i| {
        let (mates, s, knob, cast) = &jobs[i];
        let mut p = vec![tuned(Kit::tiered(BARD, item::MAX_TIER, false).style(*s), &[(lw_kernel::tune::INSPIRED_DMG, *knob)], "")];
        p.extend(mates.iter().map(|&c| Kit::tiered(c, item::MAX_TIER, false)));
        party_run(&content, big, &p, 60, NO_STATUS, *cast).0
    });
    for (i, (mates, s, _, cast)) in jobs.iter().enumerate() {
        if *cast {
            println!("{:?} style {s}: added {:.0} (cast {:.0}, not {:.0})", mates.iter().map(|&c| class(c).name).collect::<Vec<_>>(), res[i] - res[i + 1], res[i], res[i + 1]);
        }
    }
}

/// DR-12 (CLASS-004): every playable class's three endgame builds from `builds.rs` (tier 10
/// with an attack ring and the standard ability; its class set; another weapon family with a
/// shared set and ability style 1), measured on what each build is for: one-target and
/// five-target damage, mana a second, move speed, Defence, health, whether the ability
/// controls (stun or a status on enemies), bosses alone with the human-like controller, four
/// of the build through the end dungeons and the build with Knight, Priest and Archer. About
/// 15 minutes on 4 threads. `LOTL_INV_CLASSES` limits the classes.
/// `cargo test --release -p lw-kernel --features investigation --test combat_investigation dr12_builds -- --ignored --nocapture`
#[test]
#[ignore]
fn dr12_builds() {
    let t0 = std::time::Instant::now();
    let (content, small, big) = inv_content();
    let shared: Vec<_> = content.sets.iter().filter(|s| s.pieces.len() == 4 && s.thresholds.last().is_some_and(|t| t.pieces == 2)).collect();
    let mut kits: Vec<(Kit, bool)> = Vec::new();
    for c in only_classes() {
        let n = PLAYABLE.iter().position(|&x| x == c).unwrap();
        let mut sharp = Kit::tiered(c, item::MAX_TIER, true);
        sharp.equip[3] = item::ring(ATT as u8, item::RING_MAX_TIER);
        sharp.label = "damage: T10, attack ring".into();
        kits.push((sharp, true));
        if let Some(mut set) = Kit::set(&content, c, true) {
            set.label = "class set".into();
            kits.push((set, true));
        }
        let family = item::WEAPON_ALSO[c as usize][0];
        let sh = shared[n % shared.len()];
        let mut other = Kit::tiered(c, item::MAX_TIER, true).style(1);
        other.equip[0] = item::weapon_in(family, item::MAX_TIER);
        for &d in &sh.pieces {
            let it = item::item(item::def_gear(d)).unwrap();
            if it.fits(c, it.slot) {
                other.equip[it.slot as usize] = it.gear();
            }
        }
        other.label = format!("{} {}, {}, {}", "T10", item::WEAPON_KINDS[family as usize], worn_name(c, other.equip[1]), sh.name);
        kits.push((other, true));
    }
    let solo_res = par(kits.len() * 2, |i| {
        let (k, _) = &kits[i / 2];
        if i % 2 == 0 {
            solo(&content, big, k, &[(25, 0)], 60, NO_STATUS)
        } else {
            solo(&content, small, k, &cluster_at(12), 60, NO_STATUS)
        }
    });
    let enc = encounters_with(&content, big, &kits, true);
    println!("\n| Class | Build | Health | Defence | Speed | Ability controls | One target DPS | Five targets DPS | Mana a second | Bosses alone (human-like) | lost per s alive | Four of it: end dungeons | With Knight, Priest, Archer |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    let mut rows = Vec::new();
    for (ki, (k, _)) in kits.iter().enumerate() {
        let mut w = arena(&content, 1);
        let at = w.terrain.realm();
        let id = hero(&mut w, k, 1, at);
        let ch = &w.chars[id as usize];
        let (hp, def, spd) = (ch.max_hp(), ch.stats[DEF], ch.stats[2]);
        let a = item::worn_ability(k.class, k.equip[1]);
        let controls = if a.stun > 0 { "stun".to_string() } else if a.on_hit.0 != NO_STATUS { status::NAMES.get(a.on_hit.0 as usize).copied().unwrap_or("status").to_string() } else { "-".into() };
        let (one, five, e) = (&solo_res[ki * 2], &solo_res[ki * 2 + 1], &enc[ki]);
        println!("| {} | {} | {hp} | {def} | {spd} | {controls} | {:.0} | {:.0} | {:.1} | {}/{} | {:.0} | {} | {} |", class(k.class).name, k.label, one.dps, five.dps, one.mana_s, e.boss_cleared, e.boss_runs, e.boss_lost_s, frac(e.same4), frac(e.mixed4));
        rows.push(format!("{},{},{},{hp},{def},{spd},{},{:.1},{:.1},{:.2},{},{},{},{:.1},{:.1},{},{},{},{},{},{}", q(class(k.class).name), q(&k.label), q(&k.names()), q(&controls), one.dps, five.dps, one.mana_s, e.boss_cleared, e.boss_runs, e.boss_deaths, e.boss_secs, e.boss_lost_s, e.same4.0, e.same4.1, e.same4.2, e.mixed4.0, e.mixed4.1, e.mixed4.2));
    }
    write_csv("dr12_builds.csv", "class,build,wears,health,defence,speed,ability_controls,one_target_dps,five_target_dps,mana_per_s,boss_cleared,boss_runs,boss_deaths,boss_clear_secs,boss_lost_per_s_alive,same4_cleared,same4_runs,same4_deaths,mixed4_cleared,mixed4_runs,mixed4_deaths", &rows);
    println!("{:.0} s", t0.elapsed().as_secs_f64());
}

// ---- DR-12 (CD-06): a route-planning party controller for Convergence (DUNG-002) --------------

/// Which way to walk from `from` to `to`: straight when the way is open, else toward the next
/// point of an A* route round the walls (the kernel's own `Nav`, as monsters use it).
/// Can member `i` shoot monster `m` from where it stands (in its weapon's reach, nothing in the way)?
fn in_line(w: &World, i: u32, m: usize) -> bool {
    let c = &w.chars[i as usize];
    let at = w.monsters[m].pos;
    let content = w.content.clone();
    let form_reach = content.form(c.form).and_then(|f| f.weapon).map(|(s, _, _)| content.shot(s).range());
    let reach = form_reach.unwrap_or_else(|| item::weapon_reach(&content, c.class, c.equip[0]));
    c.pos.dist2(at) <= sq(reach) && w.terrain.line_open(c.pos, at, 0, false)
}

/// A monster that never attacks (a boss's shield anchor): walking up to it costs nothing.
fn harmless(w: &World, m: usize) -> bool {
    w.content.monster(w.monsters[m].kind).phases.iter().all(|p| p.attacks.is_empty())
}

fn route_dir(w: &World, from: V2, to: V2) -> Option<Angle> {
    if from.dist2(to) < sq(ONE / 2) {
        return None;
    }
    if w.terrain.line_open(from, to, CHAR_RADIUS, true) {
        return Some(from.angle_to(to));
    }
    let mut nav = lw_kernel::nav::Nav::default();
    nav.route(&w.terrain, from, to, CHAR_RADIUS).map(|p| from.angle_to(p)).or(Some(from.angle_to(to)))
}

/// What the route controller is doing between fights.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Leg {
    /// Waiting for the party to close up and heal before the next pull.
    Regroup,
    /// Walking to the chosen enemy and pulling it (from range when anyone can shoot it).
    Travel,
}

/// The route controller (DR-12, DUNG-002): plays a party the way an organised group of
/// players clears a dungeon, as opposed to the resident brain, which walks at whatever it
/// sees. Between fights the party closes up behind its sturdiest member and waits to heal
/// (at most 15 s); then it picks the next enemy, preferring the near one that stands
/// furthest from other enemies (a lone enemy before a pack), walks to it round the walls and
/// pulls it, shooting from the longest reach anyone has. When something turns on the party
/// it falls back along the way it came (6 tiles behind where the pull began, at most 6 s),
/// so the pulled enemies follow it out of the sight of the rest; it then fights them one at
/// a time, everyone on the same target (the weakest engaged enemy), with the skilled
/// controller's dodge, abilities and potions at the given skill. When three or more enemies
/// are on it, it falls back again. With the trash gone it walks into the boss hall and fights
/// the boss with the skilled controller as `fight` does. Nothing is exploited: it never runs
/// past an enemy's leash to reset it (fall-backs are at most 6 s and stay on the path the
/// party already cleared), never stands outside a boss room shooting in, and dead members
/// stay out (they respawn outside the dungeon). Enemies it cannot reach in 60 s are skipped.
struct Route {
    leg: Leg,
    since: u32,
    trail: Vec<V2>,
    target: Option<usize>,
    target_since: u32,
    skipped: Vec<usize>,
    pull_at: Option<u32>,
    fallback: V2,
    retreat_until: u32,
    /// Walking distance (tiles, 4-way) to a goal tile over the whole dungeon, by goal tile:
    /// the long way round that `Nav`'s 56-tile window cannot see.
    fields: BTreeMap<(i32, i32), Vec<u32>>,
    /// Ticks spent fighting, of those falling back, and between fights (diagnostics).
    fight_ticks: u64,
    retreat_ticks: u64,
    between_ticks: u64,
    /// The last tick the party was fighting (to hold a fight through a Vanish).
    last_fight: u32,
}

impl Route {
    fn new(entrance: V2) -> Route {
        Route { leg: Leg::Regroup, since: 0, trail: vec![entrance], target: None, target_since: 0, skipped: Vec::new(), pull_at: None, fallback: entrance, retreat_until: 0, fields: BTreeMap::new(), fight_ticks: 0, retreat_ticks: 0, between_ticks: 0, last_fight: 0 }
    }

    /// Which way to walk from `from` to `to` anywhere in pocket `slot`: straight when open,
    /// else down the distance field to the furthest point of the way in a straight line.
    fn way(&mut self, w: &World, slot: usize, from: V2, to: V2) -> Option<V2> {
        if from.dist2(to) < sq(ONE / 2) {
            return None;
        }
        if w.terrain.line_open(from, to, CHAR_RADIUS, true) {
            return Some(to);
        }
        let pk = &w.terrain.pockets[slot];
        let (cx, cy, sw, sh) = (pk.corner.0, pk.corner.1, pk.size.0, pk.size.1);
        let tile = |p: V2| (p.x >> FX_SHIFT, p.y >> FX_SHIFT);
        let goal = tile(to);
        if self.fields.len() > 12 {
            self.fields.clear();
        }
        let terrain = &w.terrain;
        let field = self.fields.entry(goal).or_insert_with(|| {
            let mut d = vec![u32::MAX; (sw * sh) as usize];
            let ix = |x: i32, y: i32| ((y - cy) * sw + (x - cx)) as usize;
            let inside = |x: i32, y: i32| x >= cx && y >= cy && x < cx + sw && y < cy + sh;
            let mut q = std::collections::VecDeque::new();
            if inside(goal.0, goal.1) {
                d[ix(goal.0, goal.1)] = 0;
                q.push_back(goal);
            }
            while let Some((x, y)) = q.pop_front() {
                let here = d[ix(x, y)];
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, ny) = (x + dx, y + dy);
                    if inside(nx, ny) && d[ix(nx, ny)] == u32::MAX && !lw_kernel::terrain::blocked(terrain.tile(nx, ny)) {
                        d[ix(nx, ny)] = here + 1;
                        q.push_back((nx, ny));
                    }
                }
            }
            d
        });
        let ix = |x: i32, y: i32| -> Option<usize> { (x >= cx && y >= cy && x < cx + sw && y < cy + sh).then(|| ((y - cy) * sw + (x - cx)) as usize) };
        let mut at = tile(from);
        let mut best = None;
        for _ in 0..16 {
            let here = ix(at.0, at.1).map_or(u32::MAX, |k| field[k]);
            let next = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().map(|(dx, dy)| (at.0 + dx, at.1 + dy)).filter_map(|p| ix(p.0, p.1).map(|k| (field[k], p))).min();
            match next {
                Some((v, p)) if v < here => {
                    at = p;
                    let c = V2::new((p.0 << FX_SHIFT) + ONE / 2, (p.1 << FX_SHIFT) + ONE / 2);
                    if w.terrain.line_open(from, c, CHAR_RADIUS, true) {
                        best = Some(c);
                    } else if best.is_some() {
                        break;
                    }
                }
                _ => break,
            }
        }
        best.or_else(|| {
            let mut nav = lw_kernel::nav::Nav::default();
            nav.route(&w.terrain, from, to, CHAR_RADIUS)
        }).or(Some(to))
    }

    /// A point on the way the party came, at least `back` behind `from` (the start when the
    /// trail is shorter).
    fn behind(&self, from: V2, back: Fx) -> V2 {
        self.trail.iter().rev().find(|p| p.dist2(from) >= sq(back)).copied().unwrap_or(self.trail[0])
    }

    #[allow(clippy::too_many_arguments)]
    fn tick(&mut self, w: &mut World, ids: &[usize], slot: usize, first: usize, boss: usize, sk: &Skill, t: u32) {
        let content = w.content.clone();
        let alive: Vec<u32> = ids.iter().copied().filter(|&i| {
            let c = &w.chars[i];
            c.online && c.alive() && w.terrain.pocket_at(c.pos) == Some(slot)
        }).map(|i| i as u32).collect();
        if alive.is_empty() {
            return;
        }
        let pos = |w: &World, i: u32| w.chars[i as usize].pos;
        let (sx, sy) = alive.iter().fold((0i64, 0i64), |a, &i| (a.0 + pos(w, i).x as i64, a.1 + pos(w, i).y as i64));
        let centre = V2::new((sx / alive.len() as i64) as Fx, (sy / alive.len() as i64) as Fx);
        let spread = alive.iter().map(|&i| pos(w, i).dist2(centre)).max().unwrap_or(0);
        let tr = tracks(w, centre, (spread as f64).sqrt() as Fx + tiles(12), sk);
        let lives = |w: &World, m: usize| w.monsters[m].respawn_at == 0 && w.monsters[m].hp > 0;
        let mut engaged: Vec<usize> = (first..=boss).filter(|&m| lives(w, m) && alive.contains(&w.monsters[m].target)).collect();
        // Through a Vanish (reviewer, 2026-12-17 19:05 UTC): enemies lose an invisible member, but a player keeps
        // fighting the ones it was fighting. Hold the fight on the wounded enemies near the
        // party for a few seconds after the last fight tick while anyone is invisible.
        let hidden = alive.iter().any(|&i| status::has(w.chars[i as usize].smask(), status::INVISIBLE));
        if engaged.is_empty() && hidden && t < self.last_fight + secs(6) {
            engaged = (first..=boss).filter(|&m| lives(w, m) && w.monsters[m].hp < w.monsters[m].max_hp(&content) && w.monsters[m].pos.dist2(centre) < sq(tiles(12))).collect();
        }
        if !engaged.is_empty() {
            self.last_fight = t;
        }
        // The sturdiest member leads.
        let leader = *alive.iter().max_by_key(|&&i| (w.chars[i as usize].max_hp(), std::cmp::Reverse(i))).unwrap();
        let others = |i: u32| -> Vec<u32> { alive.iter().copied().filter(|&o| o != i).collect() };
        let in_boss_hall = in_hall(w, slot, centre) || in_hall(w, slot, pos(w, leader));
        if t % 15 == 0 && self.trail.last().is_none_or(|p| p.dist2(centre) >= sq(ONE)) {
            self.trail.push(centre);
        }
        // A sealed boss with nothing else on the party: its controls come first (below).
        let sealed = engaged.iter().all(|&m| m == boss) && w.senses().objective(slot, centre).is_some();
        if (!engaged.is_empty() || in_boss_hall) && !sealed {
            let boss_fight = in_boss_hall || engaged.contains(&boss);
            if self.pull_at.is_none() {
                self.pull_at = Some(t);
                self.fallback = self.behind(centre, tiles(6));
                self.retreat_until = t + secs(4);
            }
            let trash_on: usize = engaged.iter().filter(|&&m| m != boss).count();
            if !boss_fight && trash_on >= 3 && self.retreat_until + secs(3) < t {
                self.fallback = self.behind(centre, tiles(6));
                self.retreat_until = t + secs(4);
            }
            // In the hall: at the boss, round any pillar; while it cannot be hurt, the skilled
            // controller's own choice (what can be hurt, or keep away).
            let focus = if boss_fight {
                if lives(w, boss) && w.monsters[boss].state(&content, w.tick) != 2 {
                    Some(boss)
                } else {
                    // The boss's guarded adds (anchors) first, else anything left that can be hurt.
                    let hurtable = |m: &usize| lives(w, *m) && w.monsters[*m].state(&content, w.tick) != 2;
                    let near = |m: &usize| (w.monsters[*m].master != boss as u32, w.monsters[*m].pos.dist2(centre));
                    (0..w.monsters.len()).filter(|m| hurtable(m) && w.monsters[*m].pos.dist2(centre) < sq(tiles(40)) && (w.monsters[*m].master == boss as u32 || (first..boss).contains(m))).min_by_key(near)
                }
            } else {
                engaged.iter().copied().filter(|&m| m != boss).min_by_key(|&m| (w.monsters[m].hp as i64 * 1000 / w.monsters[m].max_hp(&content).max(1) as i64 / 100, w.monsters[m].pos.dist2(centre), m))
            };
            if t % 300 == 0 && std::env::var("LOTL_ROUTE_TRACE").is_ok() {
                let b = &w.monsters[boss];
                eprintln!("t {} FIGHT engaged {:?} boss_fight {} hall {} centre ({},{}) boss ({},{}) hp {} state {} target {}", t / TICK_HZ, engaged.iter().map(|&m| content.monster(w.monsters[m].kind).id.clone()).collect::<Vec<_>>(), boss_fight, in_boss_hall, centre.x >> FX_SHIFT, centre.y >> FX_SHIFT, b.pos.x >> FX_SHIFT, b.pos.y >> FX_SHIFT, b.hp, b.state(&content, w.tick), b.target);
            }
            if t % 300 == 0 && std::env::var("LOTL_ROUTE_TRACE").is_ok() {
                for (k, m) in w.monsters.iter().enumerate() {
                    if content.monster(m.kind).id == "shield-anchor" {
                        eprintln!("   anchor {k} at ({},{}) hp {} respawn {} target {} state {} pos-tile {:?}", m.pos.x >> FX_SHIFT, m.pos.y >> FX_SHIFT, m.hp, m.respawn_at, m.target, m.state(&content, w.tick), w.terrain.at(m.pos));
                    }
                }
            }
            if t % 300 == 0 && std::env::var("LOTL_ROUTE_TRACE").is_ok() {
                eprintln!("   focus {:?} chars {:?}", focus, alive.iter().map(|&i| { let c = &w.chars[i as usize]; (c.pos.x >> FX_SHIFT, c.pos.y >> FX_SHIFT, c.input.fire, c.form) }).collect::<Vec<_>>());
            }
            let retreat = !boss_fight && t < self.retreat_until && centre.dist2(self.fallback) > sq(tiles(2));
            self.fight_ticks += 1;
            if retreat {
                self.retreat_ticks += 1;
            }
            for &i in &alive {
                if retreat {
                    self.walk(w, slot, i, self.fallback, focus, sk, &tr);
                } else if let Some(m) = focus.filter(|&m| boss_fight && m != boss && harmless(w, m) && !in_line(w, i, m)) {
                    // A boss's add out of this member's line of fire (behind a wall from the
                    // door the party fought from): walk to it round the walls, shooting once
                    // in line, instead of dodging in place while the boss cannot be hurt.
                    let at = w.monsters[m].pos;
                    self.walk(w, slot, i, at, Some(m), sk, &tr);
                } else {
                    skilled_focus(w, i, &others(i), sk, &tr, t, focus);
                }
            }
            self.leg = Leg::Regroup;
            self.since = t;
            return;
        }
        self.pull_at = None;
        self.between_ticks += 1;
        // Between fights.
        let lp = pos(w, leader);
        if self.leg == Leg::Regroup {
            let hurt = alive.iter().any(|&i| {
                let c = &w.chars[i as usize];
                c.hp * 100 < c.max_hp() * 85
            });
            let apart = alive.iter().any(|&i| pos(w, i).dist2(lp) > sq(tiles(4)));
            if (hurt || apart) && t < self.since + secs(15) {
                for &i in &alive {
                    let to = if i == leader { pos(w, i) } else { lp };
                    self.walk(w, slot, i, to, None, sk, &tr);
                    if i != leader && pos(w, i).dist2(lp) < sq(tiles(2)) {
                        w.chars[i as usize].input.mv = None;
                    }
                }
                return;
            }
            self.leg = Leg::Travel;
            self.target = None;
        }
        // The next enemy: near, and alone rather than in a pack.
        if self.target.is_some_and(|m| !lives(w, m)) || (self.target.is_some() && t > self.target_since + secs(60)) {
            if let Some(m) = self.target.filter(|&m| lives(w, m)) {
                self.skipped.push(m);
            }
            self.target = None;
        }
        if self.target.is_none() {
            let trash: Vec<usize> = (first..boss).filter(|&m| lives(w, m) && !self.skipped.contains(&m)).collect();
            self.target = trash.iter().copied().min_by_key(|&m| {
                let mp = w.monsters[m].pos;
                let pack = trash.iter().filter(|&&o| o != m && w.monsters[o].pos.dist2(mp) <= sq(content.monster(w.monsters[o].kind).aggro() + tiles(3))).count() as i64;
                ((mp.dist2(centre) as f64).sqrt() as i64 + pack * tiles(10) as i64, m)
            }).or(Some(boss));
            self.target_since = t;
        }
        let m = self.target.unwrap();
        // A sealed boss (Crownless Keep's): with the trash down, set its controls right first,
        // as players do (stand by one and hold the interact key).
        if m == boss {
            if let Some((_, at)) = w.senses().objective(slot, centre) {
                for &i in &alive {
                    let c = w.chars[i as usize];
                    let here = c.pos.dist2(at) <= sq(lw_kernel::gather::REACH - ONE / 4);
                    let to = if i == leader { at } else { lp };
                    self.walk(w, slot, i, to, None, sk, &tr);
                    if here || (i != leader && c.pos.dist2(lp) < sq(tiles(2))) {
                        w.chars[i as usize].input.mv = None;
                    }
                    if here && t % 15 == 0 {
                        w.command(i, Command::Gather);
                    }
                }
                return;
            }
        }
        let mp = w.monsters[m].pos;
        if t % 300 == 0 && std::env::var("LOTL_ROUTE_TRACE").is_ok() {
            let mm = &w.monsters[m];
            eprintln!("t {} target {} {} hp {} at ({},{}) centre ({},{}) leader ({},{}) alive {} state {} boss_hall {}", t / TICK_HZ, m, content.monster(mm.kind).id, mm.hp, mp.x >> FX_SHIFT, mp.y >> FX_SHIFT, centre.x >> FX_SHIFT, centre.y >> FX_SHIFT, lp.x >> FX_SHIFT, lp.y >> FX_SHIFT, alive.len(), mm.state(&content, w.tick), in_boss_hall);
        }
        for &i in &alive {
            let c = w.chars[i as usize];
            let reach = item::weapon_reach(&content, c.class, c.equip[0]);
            let sees = c.pos.dist2(mp) <= sq(reach) && w.terrain.line_open(c.pos, mp, 0, false);
            // The leader walks at the enemy; the rest follow 2-3 tiles behind; anyone who can
            // shoot it stops and does (the pull).
            let to = if i == leader || m == boss { mp } else { lp };
            if sees && m != boss {
                self.walk(w, slot, i, c.pos, Some(m), sk, &tr);
            } else {
                self.walk(w, slot, i, to, None, sk, &tr);
                if i != leader && m != boss && c.pos.dist2(lp) < sq(tiles(2)) {
                    w.chars[i as usize].input.mv = None;
                }
            }
        }
    }

    /// Walk toward `to` (round walls), shooting `shoot` when it is in reach and in sight, with
    /// the dodge laid over the walk; a potion at half health.
    #[allow(clippy::too_many_arguments)]
    fn walk(&mut self, w: &mut World, slot: usize, i: u32, to: V2, shoot: Option<usize>, sk: &Skill, tr: &[Track]) {
        let content = w.content.clone();
        let c = w.chars[i as usize];
        let mut input = c.input;
        (input.fire, input.ability) = (false, false);
        input.mv = self.way(w, slot, c.pos, to).map(|p| c.pos.angle_to(p));
        if let Some(m) = shoot.filter(|&m| w.monsters[m].respawn_at == 0 && w.monsters[m].hp > 0) {
            let at = w.monsters[m].pos;
            let reach = item::weapon_reach(&content, c.class, c.equip[0]);
            if c.pos.dist2(at) <= sq(reach) && w.terrain.line_open(c.pos, at, 0, false) {
                input.aim = c.pos.angle_to(at);
                input.fire = true;
                input.reach = (((c.pos.dist2(at) as f64).sqrt() as Fx) / (ONE / 4)).clamp(0, 255) as u8;
            }
        }
        w.chars[i as usize].input = input;
        dodge(w, i, sk, tr);
        if c.hp * 100 < c.max_hp() * 50 && c.potion_cd == 0 && c.inv[POTION] > 0 {
            w.command(i, Command::UsePotion);
        }
    }
}

/// One route-controller run, printed (a harness check): `LOTL_ROUTE_DUNGEON` (convergence),
/// `LOTL_ROUTE_PARTY` (index into `standard_parties`, 2), `LOTL_ROUTE_SALT` (0).
#[test]
#[ignore]
fn dr12_route_probe() {
    let content = Arc::new(Content::shipped());
    let d = std::env::var("LOTL_ROUTE_DUNGEON").unwrap_or("convergence".into());
    let p: usize = std::env::var("LOTL_ROUTE_PARTY").ok().and_then(|x| x.parse().ok()).unwrap_or(2);
    let salt: u64 = std::env::var("LOTL_ROUTE_SALT").ok().and_then(|x| x.parse().ok()).unwrap_or(0);
    let (level, gear) = if d == "demon-pit" { (12, 5) } else { (MAX_LEVEL, item::MAX_TIER) };
    for (name, route) in [("brain + human-like", false), ("route + human-like", true)] {
        let r = enc_run_ctl(&content, &d, standard_parties()[p].1, level, gear, salt, Some(HUMANLIKE), None, 900, route);
        println!("{name}: cleared {} secs {} deaths {} (hall {}) boss left {}% trash {}/{} first death {:?} kills {}", r.cleared, r.secs, r.deaths, r.deaths_in_hall, r.boss_left_pct, r.trash_killed, r.trash, r.first_death_s, top(&r.kill_attack, 5));
    }
}

/// DR-12 / DUNG-002 (CD-06): Convergence played by the route controller (`Route`) against the
/// resident brain, the six standard parties of the encounter benchmark, 5 worlds each, 900 s,
/// level 20 T10 endgame kit (as `encounters_s53`). Convergence with the brain and the
/// human-like dodge, and the route controller with the average, human-like and perfect dodge;
/// the three other danger 16-19 end dungeons with the brain and the route controller
/// (human-like) as a check that the controller is not just good at Convergence. Writes
/// `dr12_route.csv`.
/// `LOTL_INV_THREADS=4 cargo test --release -p lw-kernel --features investigation --test combat_investigation dr12_route -- --ignored --nocapture --exact`
#[test]
#[ignore]
fn dr12_route() {
    let t0 = std::time::Instant::now();
    let content = Arc::new(Content::shipped());
    let parties = standard_parties();
    let ctls: [(&str, Skill, bool); 4] = [("brain + human-like dodge", HUMANLIKE, false), ("route + average", AVERAGE, true), ("route + human-like", HUMANLIKE, true), ("route + perfect dodge", PERFECT, true)];
    let mut dungeons = vec!["convergence"];
    dungeons.extend(END_DUNGEONS);
    let mut jobs = Vec::new();
    for (di, _) in dungeons.iter().enumerate() {
        for (ci, _) in ctls.iter().enumerate() {
            if di > 0 && (ci == 1 || ci == 3) {
                continue;
            }
            for pi in 0..parties.len() {
                for salt in 0..5u64 {
                    jobs.push((di, ci, pi, salt));
                }
            }
        }
    }
    let res = par(jobs.len(), |j| {
        let (di, ci, pi, salt) = jobs[j];
        enc_run_ctl(&content, dungeons[di], parties[pi].1, MAX_LEVEL, item::MAX_TIER, salt, Some(ctls[ci].1), None, 900, ctls[ci].2)
    });
    let mut rows = Vec::new();
    for (&(di, ci, pi, salt), r) in jobs.iter().zip(&res) {
        rows.push(format!("{},{},{},{salt},{},{},{},{},{},{},{},{},{},{},{}", dungeons[di], q(ctls[ci].0), q(parties[pi].0), r.cleared as u8, r.secs, r.deaths, r.deaths_in_hall, r.boss_engaged as u8, r.boss_left_pct, r.trash_killed, r.trash, r.first_death_s.map_or("never".into(), |x| x.to_string()), r.potions, q(&top(&r.kill_attack, 99))));
    }
    write_csv("dr12_route.csv", "dungeon,controller,party,salt,cleared,secs,deaths,deaths_in_boss_hall,boss_engaged,boss_left_pct,trash_killed,trash,first_death_s,potions_used,killing_blows_by_attack", &rows);
    println!("\n| Dungeon | Controller | Cleared /30 | Median clear s | Deaths per run | Deaths before boss hall | Trash killed (mean %) | Boss health left (mean %) | Potions per run | Clears by party (solo / K+P / mixed 4 / ranged 4 / melee 4 / mixed 8) |\n|---|---|---|---|---|---|---|---|---|---|");
    for (di, d) in dungeons.iter().enumerate() {
        for (ci, c) in ctls.iter().enumerate() {
            let rs: Vec<(&(usize, usize, usize, u64), &EncRun)> = jobs.iter().zip(&res).filter(|(j, _)| j.0 == di && j.1 == ci).collect();
            if rs.is_empty() {
                continue;
            }
            let n = rs.len() as f64;
            let mut cs: Vec<u32> = rs.iter().filter(|x| x.1.cleared).map(|x| x.1.secs).collect();
            cs.sort();
            let med = cs.get(cs.len() / 2).map_or("-".to_string(), |x| x.to_string());
            let deaths: u32 = rs.iter().map(|x| x.1.deaths).sum();
            let hall: u32 = rs.iter().map(|x| x.1.deaths_in_hall).sum();
            let by_party = (0..parties.len()).map(|p| format!("{}/5", rs.iter().filter(|x| x.0 .2 == p && x.1.cleared).count())).collect::<Vec<_>>().join(" ");
            println!("| {d} | {} | {} | {med} | {:.2} | {} of {} | {:.0} | {:.0} | {:.1} | {} |", c.0, cs.len(), deaths as f64 / n, deaths - hall, deaths, mean(&rs.iter().map(|x| 100.0 * x.1.trash_killed as f64 / x.1.trash.max(1) as f64).collect::<Vec<_>>()), mean(&rs.iter().map(|x| x.1.boss_left_pct as f64).collect::<Vec<_>>()), rs.iter().map(|x| x.1.potions).sum::<u32>() as f64 / n, by_party);
        }
        for (ci, c) in ctls.iter().enumerate() {
            let mut ka = BTreeMap::new();
            for (_, r) in jobs.iter().zip(&res).filter(|(j, _)| j.0 == di && j.1 == ci) {
                for (k, x) in &r.kill_attack {
                    *ka.entry(k.clone()).or_default() += *x;
                }
            }
            if !ka.is_empty() {
                println!("{d}, {}: killing blows by attack: {}", c.0, top(&ka, 6));
            }
        }
    }
    println!("{} runs in {:.0} s", jobs.len(), t0.elapsed().as_secs_f64());
}

/// DR-12 (CD-06): the candidate Bear's close-range control (`"inflict"` on the `bear-c` row: its
/// claws Daze, so an ordinary enemy it hits fires half its bullets for a second; bosses shrug
/// Daze off, `status::BOSS_IMMUNE`). Candidate on (`druid_forms_c` 2), four Bear Druids and a
/// Knight, Priest, Archer and Bear Druid, through the four end dungeons with the route
/// controller (human-like), 15 worlds each, with and without the Daze. Writes `dr12_bear_daze.csv`.
/// `LOTL_INV_THREADS=4 cargo test --release -p lw-kernel --features investigation --test combat_investigation dr12_bear_daze -- --ignored --nocapture`
#[test]
#[ignore]
fn dr12_bear_daze() {
    let t0 = std::time::Instant::now();
    let with = Arc::new(Content::shipped());
    let bear = with.forms.iter().position(|f| f.id == "bear-c").expect("bear-c row");
    assert_ne!(with.forms[bear].inflict.0, u8::MAX, "bear-c has its Daze");
    let mut plain = (*with).clone();
    plain.forms[bear].inflict = (u8::MAX, 0);
    let plain = Arc::new(plain);
    let variants: [(&str, &Arc<Content>); 2] = [("bear-c, no Daze", &plain), ("bear-c, Daze 1 s", &with)];
    let parties: [(&str, &[u8], &[u8]); 2] = [("four Bear Druids", &[DRUID; 4], &[1, 1, 1, 1]), ("Knight, Priest, Archer, Bear Druid", &[KNIGHT, PRIEST, ARCHER, DRUID], &[0, 0, 0, 1])];
    let mut dungeons = vec!["convergence"];
    dungeons.extend(END_DUNGEONS);
    let mut jobs = Vec::new();
    for di in 0..dungeons.len() {
        for vi in 0..variants.len() {
            for pi in 0..parties.len() {
                for salt in 0..15u64 {
                    jobs.push((di, vi, pi, salt));
                }
            }
        }
    }
    let knobs = [(lw_kernel::tune::DRUID_FORMS_C, 2)];
    let res = par(jobs.len(), |j| {
        let (di, vi, pi, salt) = jobs[j];
        enc_run_full(variants[vi].1, dungeons[di], parties[pi].1, MAX_LEVEL, item::MAX_TIER, salt, Some(HUMANLIKE), None, 900, true, parties[pi].2, &knobs, &[])
    });
    let mut rows = Vec::new();
    for (&(di, vi, pi, salt), r) in jobs.iter().zip(&res) {
        rows.push(format!("{},{},{},{salt},{},{},{},{},{},{}", dungeons[di], q(variants[vi].0), q(parties[pi].0), r.cleared as u8, r.secs, r.deaths, r.total, r.boss_left_pct, r.potions));
    }
    write_csv("dr12_bear_daze.csv", "dungeon,variant,party,salt,cleared,secs,deaths,bullet_damage_taken,boss_left_pct,potions_used", &rows);
    println!("\n| Party | Variant | Cleared /60 | Deaths per run | Damage taken per minute | Median clear s | Potions per run |\n|---|---|---|---|---|---|---|");
    for (pi, p) in parties.iter().enumerate() {
        for (vi, v) in variants.iter().enumerate() {
            let rs: Vec<&EncRun> = jobs.iter().zip(&res).filter(|(j, _)| j.1 == vi && j.2 == pi).map(|(_, r)| r).collect();
            let n = rs.len() as f64;
            let mut cs: Vec<u32> = rs.iter().filter(|r| r.cleared).map(|r| r.secs).collect();
            cs.sort();
            let secs: u32 = rs.iter().map(|r| r.secs).sum();
            println!("| {} | {} | {} | {:.2} | {:.0} | {} | {:.1} |", p.0, v.0, cs.len(), rs.iter().map(|r| r.deaths).sum::<u32>() as f64 / n, rs.iter().map(|r| r.total).sum::<i64>() as f64 * 60.0 / secs.max(1) as f64, cs.get(cs.len() / 2).map_or("-".into(), |x| x.to_string()), rs.iter().map(|r| r.potions).sum::<u32>() as f64 / n);
        }
    }
    println!("{} runs in {:.0} s", jobs.len(), t0.elapsed().as_secs_f64());
}

/// DR-12 / CLASS-004: the designed third build of each class (replacing `dr12_builds`' shared
/// set picked in turn): a role the damage and class-set builds do not cover, from the class's
/// own weapon families, ability styles and the twelve shared sets (no new items). Each:
/// (role, weapon family or None for the class's own, ability style, shared set id).
fn designed_third(c: u8) -> (&'static str, Option<&'static str>, u8, &'static str) {
    match c {
        ROGUE => ("ranged control", Some("Crossbow"), 2, "wild-hunt"),
        WIZARD => ("control caster", Some("Wand"), 1, "astral-conductor"),
        PRIEST_CLASS => ("battle priest", Some("Staff"), 3, "revenant"),
        WARRIOR => ("bulwark", Some("Axe"), 2, "iron-vanguard"),
        ASSASSIN => ("paralyser", Some("Katana"), 2, "riftwalker"),
        NECROMANCER => ("blood sustain", Some("Scythe"), 2, "survivor"),
        MAGE => ("time weaver", Some("Wand"), 2, "soulbound"),
        WITCH => ("trickster", Some("Wand"), 3, "bloodbound"),
        SORCERER => ("stunner", Some("Staff"), 2, "astral-conductor"),
        NINJA => ("bleeder", Some("Dagger"), 2, "wild-hunt"),
        BARD => ("field medic", Some("Crossbow"), 1, "survivor"),
        SUMMONER => ("warden", Some("Staff"), 2, "soulbound"),
        SAMURAI => ("berserker", Some("Greatsword"), 2, "bloodbound"),
        DRUID => ("hawk caster", Some("Staff"), 2, "astral-conductor"),
        SOLDIER => ("bunker", Some("Shotgun"), 2, "iron-vanguard"),
        GUNSLINGER => ("marksman", Some("Rifle"), 1, "wild-hunt"),
        ARCHER => ("trapper", Some("Crossbow"), 3, "riftwalker"),
        KNIGHT => ("breaker", Some("Hammer"), 3, "bloodbound"),
        PALADIN => ("aura bearer", Some("Hammer"), 3, "survivor"),
        DEATH_KNIGHT => ("grasping guard", Some("Sword"), 3, "iron-vanguard"),
        _ => ("other", None, 1, "survivor"),
    }
}

fn designed_kit(content: &Content, c: u8) -> Kit {
    let (role, fam, style, set_id) = designed_third(c);
    let mut k = Kit::tiered(c, item::MAX_TIER, true).style(style);
    if let Some(f) = fam {
        let fi = item::WEAPON_KINDS.iter().position(|&n| n == f).expect("family") as u8;
        assert!(item::WEAPON_ALSO[c as usize].contains(&fi) || item::WEAPON_FAMILY[c as usize] == fi, "{} cannot wield {f}", class(c).name);
        k.equip[0] = item::weapon_in(fi, item::MAX_TIER);
    }
    let set = content.sets.iter().find(|s| s.id == set_id).expect("set");
    let mut worn = 0;
    for &d in &set.pieces {
        let it = item::item(item::def_gear(d)).unwrap();
        if it.fits(c, it.slot) && it.slot != item::WEAPON {
            k.equip[it.slot as usize] = it.gear();
            worn += 1;
        }
    }
    assert!(worn >= 2, "{}: {set_id} gives {worn} pieces", class(c).name);
    k.label = format!("{role}: T10 {}, {}, {}", fam.unwrap_or("own"), worn_name(c, k.equip[1]), set.name);
    k
}

/// DR-12 / CLASS-004 (2026-12-17): every class's three builds (damage, class set, the designed
/// third) measured with the route controller (pierce fix in): one and five targets, mana, the
/// four end bosses alone (3 seeds, human-like), and the four end dungeons including Convergence
/// (5 worlds each, 900 s) as four of the build and with Knight, Priest and Archer.
/// Writes `dr12_builds_route.csv`.
/// `LOTL_INV_THREADS=4 cargo test --release -p lw-kernel --features investigation --test combat_investigation dr12_builds_route -- --ignored --nocapture`
#[test]
#[ignore]
fn dr12_builds_route() {
    let t0 = std::time::Instant::now();
    let (content, small, big) = inv_content();
    let mut kits: Vec<Kit> = Vec::new();
    for c in only_classes() {
        let mut sharp = Kit::tiered(c, item::MAX_TIER, true);
        sharp.equip[3] = item::ring(ATT as u8, item::RING_MAX_TIER);
        sharp.label = "damage: T10, attack ring".into();
        kits.push(sharp);
        if let Some(mut set) = Kit::set(&content, c, true) {
            set.label = "class set".into();
            kits.push(set);
        }
        kits.push(designed_kit(&content, c));
    }
    measure_builds(&content, small, big, &kits, "dr12_builds_route.csv");
    println!("{:.0} s", t0.elapsed().as_secs_f64());
}

/// The measurements of `dr12_builds_route` for any kits; writes `csv`.
fn measure_builds(content: &Arc<Content>, small: u16, big: u16, kits: &[Kit], csv: &str) {
    let content = content.clone();
    let solo_res = par(kits.len() * 2, |i| {
        let k = &kits[i / 2];
        if i % 2 == 0 { solo(&content, big, k, &[(25, 0)], 60, NO_STATUS) } else { solo(&content, small, k, &cluster_at(12), 60, NO_STATUS) }
    });
    let mut bjobs = Vec::new();
    for ki in 0..kits.len() {
        for &(b, d) in &END_BOSSES {
            for s in 0..3u64 {
                bjobs.push((ki, b, d, 1000 + s));
            }
        }
    }
    let bres = par(bjobs.len(), |i| {
        let (ki, b, d, seed) = bjobs[i];
        fight(&content, &[kits[ki].clone()], b, d, seed, Ctl::Skilled(HUMANLIKE), false, 600)
    });
    let mut dungeons = vec!["convergence"];
    dungeons.extend(END_DUNGEONS);
    let mates = [KNIGHT, PRIEST_CLASS, ARCHER];
    let mut djobs = Vec::new();
    for ki in 0..kits.len() {
        for di in 0..dungeons.len() {
            for salt in 0..5u64 {
                for mode in 0..2u8 {
                    djobs.push((ki, di, salt, mode));
                }
            }
        }
    }
    let dres = par(djobs.len(), |i| {
        let (ki, di, salt, mode) = djobs[i];
        let k = &kits[ki];
        let party: Vec<Kit> = if mode == 0 { vec![k.clone(); 4] } else { let mut v = vec![k.clone()]; v.extend(mates.iter().map(|&c| Kit::tiered(c, item::MAX_TIER, false))); v };
        let classes: Vec<u8> = party.iter().map(|k| k.class).collect();
        enc_run_full(&content, dungeons[di], &classes, MAX_LEVEL, item::MAX_TIER, salt, Some(HUMANLIKE), None, 900, true, &[], &[], &party)
    });
    println!("\n| Class | Build | Health | Def | Control | One target | Five targets | Mana/s | Bosses alone | Lost/s alive | Four of it: end dungeons (Convergence) | Deaths/run | With Knight, Priest, Archer (Convergence) | Deaths/run |\n|---|---|---:|---:|---|---:|---:|---:|---|---:|---|---:|---|---:|");
    let mut rows = Vec::new();
    for (ki, k) in kits.iter().enumerate() {
        let mut w = arena(&content, 1);
        let at = w.terrain.realm();
        let id = hero(&mut w, k, 1, at);
        let ch = &w.chars[id as usize];
        let (hp, def) = (ch.max_hp(), ch.stats[DEF]);
        let a = item::worn_ability(k.class, k.equip[1]);
        let controls = if a.stun > 0 { "stun".to_string() } else if a.on_hit.0 != NO_STATUS { status::NAMES.get(a.on_hit.0 as usize).copied().unwrap_or("status").to_string() } else { "-".into() };
        let (one, five) = (&solo_res[ki * 2], &solo_res[ki * 2 + 1]);
        let fs: Vec<&Fight> = bjobs.iter().zip(&bres).filter(|(j, _)| j.0 == ki).map(|(_, f)| f).collect();
        let lost: i64 = fs.iter().map(|f| f.taken.values().map(|v| v.0).sum::<i64>() + f.ground).sum();
        let alive: u32 = fs.iter().map(|f| f.alive_ticks).sum();
        let bc = fs.iter().filter(|f| f.cleared).count();
        let cell = |mode: u8| {
            let rs: Vec<(&(usize, usize, u64, u8), &EncRun)> = djobs.iter().zip(&dres).filter(|(j, _)| j.0 == ki && j.3 == mode).collect();
            let conv = rs.iter().filter(|x| x.0 .1 == 0);
            (rs.iter().filter(|x| x.1.cleared).count(), rs.len(), conv.clone().filter(|x| x.1.cleared).count(), conv.count(), rs.iter().map(|x| x.1.deaths).sum::<u32>() as f64 / rs.len().max(1) as f64)
        };
        let (s4, m4) = (cell(0), cell(1));
        let lost_s = lost as f64 / (alive.max(1) as f64 / TICK_HZ as f64);
        println!("| {} | {} | {hp} | {def} | {controls} | {:.0} | {:.0} | {:.1} | {bc}/{} | {:.0} | {}/{} ({}/{}) | {:.2} | {}/{} ({}/{}) | {:.2} |", class(k.class).name, k.label, one.dps, five.dps, one.mana_s, fs.len(), lost_s, s4.0, s4.1, s4.2, s4.3, s4.4, m4.0, m4.1, m4.2, m4.3, m4.4);
        rows.push(format!("{},{},{},{hp},{def},{},{:.1},{:.1},{:.2},{bc},{},{:.1},{},{},{},{},{:.2},{},{},{},{},{:.2}", q(class(k.class).name), q(&k.label), q(&k.names()), q(&controls), one.dps, five.dps, one.mana_s, fs.len(), lost_s, s4.0, s4.1, s4.2, s4.3, s4.4, m4.0, m4.1, m4.2, m4.3, m4.4));
    }
    write_csv(csv, "class,build,wears,health,defence,ability_controls,one_target_dps,five_target_dps,mana_per_s,boss_cleared,boss_runs,boss_lost_per_s_alive,same4_cleared,same4_runs,same4_convergence_cleared,same4_convergence_runs,same4_deaths_per_run,mixed4_cleared,mixed4_runs,mixed4_convergence_cleared,mixed4_convergence_runs,mixed4_deaths_per_run", &rows);
    
}

/// Speed and the ability's movement for every class's designed third build (`dr12_builds_route`
/// prints the rest; the damage and set builds' speeds are in class-builds-dr12-2026-12-16.md).
#[test]
#[ignore]
fn dr12_build_mobility() {
    let (content, _, _) = inv_content();
    for c in only_classes() {
        let k = designed_kit(&content, c);
        let mut w = arena(&content, 1);
        let at = w.terrain.realm();
        let id = hero(&mut w, &k, 1, at);
        let a = item::worn_ability(c, k.equip[1]);
        let mv = if a.blink > 0 { format!("blink {:.1} tiles", a.blink as f64 / ONE as f64) } else if a.on_self.0 == status::SPEEDY || a.on_allies.0 == status::SPEEDY { "Speedy".into() } else { "-".into() };
        println!("{} | {} | speed {} | {mv}", class(c).name, k.label, w.chars[id as usize].stats[2]);
    }
}

/// Live tuning knob index the build harness reads as "server `--bear-daze` on" (test only).
const BEAR_DAZE: usize = usize::MAX;
/// Pseudo-knobs for the server.args switches `--inspired-dmg`, `--druid-wolf-c`, `--druid-bear-c`.
const INSPIRED_FLAG: usize = usize::MAX - 1;
const WOLF_C_FLAG: usize = usize::MAX - 2;
const BEAR_C_FLAG: usize = usize::MAX - 3;
const REGEN_FLAG: usize = usize::MAX - 4;

/// DR-12 / CLASS-004 second pass (REV-076): distinct builds for the classes whose damage and set
/// builds play alike (Rogue, Witch, Knight), the Druid's builds from existing items with the live
/// Bear Daze (`--bear-daze`, on since 8ddac4a), a Bard damage build and Archer third-build options.
fn extra_builds(content: &Content) -> Vec<Kit> {
    let mk = |c: u8, role: &str, fam: Option<&str>, style: u8, set_id: &str, ring: Option<u8>| -> Kit {
        let mut k = Kit::tiered(c, item::MAX_TIER, true).style(style);
        if let Some(f) = fam {
            let fi = item::WEAPON_KINDS.iter().position(|&n| n == f).unwrap() as u8;
            k.equip[0] = item::weapon_in(fi, item::MAX_TIER);
        }
        if let Some(stat) = ring {
            k.equip[3] = item::ring(stat, item::RING_MAX_TIER);
        }
        let set = content.sets.iter().find(|s| s.id == set_id).unwrap();
        for &d in &set.pieces {
            let it = item::item(item::def_gear(d)).unwrap();
            if it.fits(c, it.slot) && it.slot != item::WEAPON && !(ring.is_some() && it.slot == item::RING) {
                k.equip[it.slot as usize] = it.gear();
            }
        }
        k.label = format!("{role}: T10 {}, {}, {}", fam.unwrap_or("own"), worn_name(c, k.equip[1]), set.name);
        k
    };
    let mut v = vec![
        mk(ROGUE, "shadow", None, 0, "riftwalker", None),
        mk(ROGUE, "sprinter", None, 3, "survivor", None),
        mk(WITCH, "decoy", None, 0, "survivor", None),
        mk(WITCH, "flyer", None, 2, "wild-hunt", None),
        mk(KNIGHT, "rallier", None, 2, "wild-hunt", None),
        mk(KNIGHT, "warden", None, 1, "iron-vanguard", None),
        mk(DRUID, "serpent poisoner", Some("Staff"), 3, "bloodbound", None),
        mk(DRUID, "serpent poisoner (own weapon)", None, 3, "astral-conductor", None),
        mk(BARD, "discordant", Some("Crossbow"), 3, "wild-hunt", Some(ATT as u8)),
        mk(BARD, "war drummer", Some("Crossbow"), 2, "wild-hunt", None),
        mk(ARCHER, "seeker", Some("Crossbow"), 2, "wild-hunt", None),
        mk(ARCHER, "volley skirmisher", Some("Crossbow"), 1, "riftwalker", None),
    ];
    let mut bear = mk(DRUID, "bear guard (Bear Daze on)", Some("Staff"), 1, "iron-vanguard", None);
    bear.tune = vec![(BEAR_DAZE, 1)];
    v.push(bear);
    v
}

/// `LOTL_INV_THREADS=4 cargo test --release -p lw-kernel --features investigation --test combat_investigation dr12_builds_more -- --ignored --nocapture`
#[test]
#[ignore]
fn dr12_builds_more() {
    let t0 = std::time::Instant::now();
    let (content, small, big) = inv_content();
    let kits = extra_builds(&content);
    measure_builds(&content, small, big, &kits, "dr12_builds_more.csv");
    println!("{:.0} s", t0.elapsed().as_secs_f64());
}

/// DR-12 / CLASS-004 (REV-076 point 4): what each build adds to a group. The build plays with
/// Knight, Priest and Archer (tiered T10, mid build) through the four end dungeons, Convergence
/// included (route controller, human-like, 5 worlds each); the same three alone are the
/// baseline. Per build: clears, median clear seconds, and the damage the three **mates** take
/// a minute (so a build that heals, shields, slows, weakens or pulls fire for others shows as a
/// lower number, whatever its own damage). Writes `dr12_group_utility.csv`.
/// `LOTL_INV_THREADS=4 cargo test --release -p lw-kernel --features investigation --test combat_investigation dr12_group_utility -- --ignored --nocapture`
#[test]
#[ignore]
fn dr12_group_utility() {
    let t0 = std::time::Instant::now();
    let (content, _, _) = inv_content();
    let mut kits: Vec<Option<Kit>> = vec![None];
    for c in only_classes() {
        let mut sharp = Kit::tiered(c, item::MAX_TIER, true);
        sharp.equip[3] = item::ring(ATT as u8, item::RING_MAX_TIER);
        sharp.label = "damage: T10, attack ring".into();
        kits.push(Some(sharp));
        if let Some(mut set) = Kit::set(&content, c, true) {
            set.label = "class set".into();
            kits.push(Some(set));
        }
        kits.push(Some(designed_kit(&content, c)));
    }
    kits.extend(extra_builds(&content).into_iter().map(Some));
    let mut dungeons = vec!["convergence"];
    dungeons.extend(END_DUNGEONS);
    let mates: Vec<Kit> = [KNIGHT, PRIEST_CLASS, ARCHER].iter().map(|&c| Kit::tiered(c, item::MAX_TIER, false)).collect();
    let mut jobs = Vec::new();
    for ki in 0..kits.len() {
        for di in 0..dungeons.len() {
            for salt in 0..5u64 {
                jobs.push((ki, di, salt));
            }
        }
    }
    let res = par(jobs.len(), |j| {
        let (ki, di, salt) = jobs[j];
        let mut party = mates.clone();
        if let Some(k) = &kits[ki] {
            party.push(k.clone());
        }
        let classes: Vec<u8> = party.iter().map(|k| k.class).collect();
        enc_run_full(&content, dungeons[di], &classes, MAX_LEVEL, item::MAX_TIER, salt, Some(HUMANLIKE), None, 900, true, &[], &[], &party)
    });
    let stat = |ki: usize| {
        let rs: Vec<&EncRun> = jobs.iter().zip(&res).filter(|(j, _)| j.0 == ki).map(|(_, r)| r).collect();
        let mut cs: Vec<u32> = rs.iter().filter(|r| r.cleared).map(|r| r.secs).collect();
        cs.sort();
        let secs: u32 = rs.iter().map(|r| r.secs.max(1)).sum();
        let mates_taken: i64 = rs.iter().map(|r| r.member_taken.iter().take(3).sum::<i64>()).sum();
        let mean_secs = rs.iter().map(|r| r.secs as f64).sum::<f64>() / rs.len() as f64;
        (cs.len(), rs.len(), cs.get(cs.len() / 2).copied().unwrap_or(0), mean_secs, mates_taken as f64 * 60.0 / secs as f64, rs.iter().map(|r| r.deaths).sum::<u32>() as f64 / rs.len() as f64)
    };
    let base = stat(0);
    println!("\nBaseline Knight, Priest, Archer alone: {}/{} cleared, median {} s, mates take {:.0} a minute, {:.2} deaths a run\n", base.0, base.1, base.2, base.4, base.5);
    println!("| Class | Build | Cleared /20 | Median clear s | Mean run s | Mates' damage taken a minute | vs the three alone | Deaths/run |\n|---|---|---|---:|---:|---:|---:|---:|");
    let mut rows = Vec::new();
    for ki in 1..kits.len() {
        let k = kits[ki].as_ref().unwrap();
        let x = stat(ki);
        let d = 100.0 * (x.4 / base.4.max(1.0) - 1.0);
        println!("| {} | {} | {}/{} | {} | {:.0} | {:.0} | {:+.0}% | {:.2} |", class(k.class).name, k.label, x.0, x.1, x.2, x.3, x.4, d, x.5);
        rows.push(format!("{},{},{},{},{},{:.1},{:.1},{:.1},{:.2}", q(class(k.class).name), q(&k.label), x.0, x.1, x.2, x.3, x.4, d, x.5));
    }
    rows.push(format!("baseline,\"Knight, Priest, Archer alone\",{},{},{},{:.1},{:.1},0,{:.2}", base.0, base.1, base.2, base.3, base.4, base.5));
    write_csv("dr12_group_utility.csv", "class,build,cleared,runs,median_clear_s,mean_run_s,mates_damage_taken_per_min,mates_damage_vs_alone_pct,deaths_per_run", &rows);
    println!("{} runs, {:.0} s", jobs.len(), t0.elapsed().as_secs_f64());
}

/// DR-12 / CLASS-004 (REV-077): how much `dr12_group_utility` gaps move between repeat runs,
/// and why some builds raise the damage their mates take. The baseline (Knight, Priest,
/// Archer alone) and eight chosen builds play the four end dungeons with 20 worlds each,
/// split into four batches of 5 worlds (each batch is one `dr12_group_utility` sample). Per
/// build: the spread of the mates'-damage gap over the batches, a bootstrap 90% interval over
/// all 80 runs, and diagnostics: enemies on each mate and on the build at once, engaged enemies,
/// the build's own damage taken, and which enemies hit the mates more than in the baseline.
/// `LOTL_INV_THREADS=4 cargo test --release -p lw-kernel --features investigation --test combat_investigation dr12_group_spread -- --ignored --nocapture`
#[test]
#[ignore]
fn dr12_group_spread() {
    let t0 = std::time::Instant::now();
    let (content, _, _) = inv_content();
    let pick = |c: u8, label: &str| -> Kit {
        let mut all: Vec<Kit> = Vec::new();
        let mut sharp = Kit::tiered(c, item::MAX_TIER, true);
        sharp.equip[3] = item::ring(ATT as u8, item::RING_MAX_TIER);
        sharp.label = "damage: T10, attack ring".into();
        all.push(sharp);
        if let Some(mut set) = Kit::set(&content, c, true) {
            set.label = "class set".into();
            all.push(set);
        }
        all.push(designed_kit(&content, c));
        all.into_iter().find(|k| k.label.starts_with(label)).expect("build")
    };
    let kits: Vec<Option<Kit>> = vec![
        None,
        Some(pick(PALADIN, "aura")),
        Some(pick(WIZARD, "class set")),
        Some(pick(ROGUE, "class set")),
        Some(pick(SORCERER, "damage")),
        Some(pick(SORCERER, "class set")),
        Some(pick(SOLDIER, "damage")),
        Some(pick(SOLDIER, "class set")),
        Some(pick(SAMURAI, "berserker")),
    ];
    let mut dungeons = vec!["convergence"];
    dungeons.extend(END_DUNGEONS);
    let mates: Vec<Kit> = [KNIGHT, PRIEST_CLASS, ARCHER].iter().map(|&c| Kit::tiered(c, item::MAX_TIER, false)).collect();
    let mut jobs = Vec::new();
    for ki in 0..kits.len() {
        for di in 0..dungeons.len() {
            for salt in 0..20u64 {
                jobs.push((ki, di, salt));
            }
        }
    }
    let res = par(jobs.len(), |j| {
        let (ki, di, salt) = jobs[j];
        let mut party = mates.clone();
        if let Some(k) = &kits[ki] {
            party.push(k.clone());
        }
        let classes: Vec<u8> = party.iter().map(|k| k.class).collect();
        enc_run_full(&content, dungeons[di], &classes, MAX_LEVEL, item::MAX_TIER, salt, Some(HUMANLIKE), None, 900, true, &[], &[], &party)
    });
    let runs = |ki: usize, batch: Option<u64>| -> Vec<&EncRun> {
        jobs.iter().zip(&res).filter(|(j, _)| j.0 == ki && batch.map_or(true, |b| j.2 / 5 == b)).map(|(_, r)| r).collect()
    };
    let rate = |rs: &[&EncRun]| -> f64 {
        let secs: u32 = rs.iter().map(|r| r.secs.max(1)).sum();
        rs.iter().map(|r| r.member_taken.iter().take(3).sum::<i64>()).sum::<i64>() as f64 * 60.0 / secs as f64
    };
    let label = |ki: usize| kits[ki].as_ref().map_or("Knight, Priest, Archer alone".to_string(), |k| format!("{} {}", class(k.class).name, k.label));
    // Deterministic bootstrap (xorshift), resampling build and baseline runs.
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut rnd = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let base_all = runs(0, None);
    let base_rate = rate(&base_all);
    println!("\nBaseline over 80 runs: mates take {:.0} a minute; per batch of 20: {}", base_rate, (0..4).map(|b| format!("{:.0}", rate(&runs(0, Some(b))))).collect::<Vec<_>>().join(", "));
    println!("\n| Build | Gap per batch of 20 (vs that batch's baseline) | Gap over 80 runs | Bootstrap 90% | Cleared /80 | Mean run s | Enemies on each mate | Enemies on the build | Engaged enemies | Build's own damage a minute | Deaths/run |\n|---|---|---:|---|---|---:|---:|---:|---:|---:|---:|");
    let mut rows = Vec::new();
    let mut diag = Vec::new();
    for ki in 0..kits.len() {
        let all = runs(ki, None);
        let batches: Vec<f64> = (0..4).map(|b| 100.0 * (rate(&runs(ki, Some(b))) / rate(&runs(0, Some(b))) - 1.0)).collect();
        let gap = 100.0 * (rate(&all) / base_rate - 1.0);
        let mut boots: Vec<f64> = (0..2000)
            .map(|_| {
                let a: Vec<&EncRun> = (0..all.len()).map(|_| all[rnd(all.len())]).collect();
                let b: Vec<&EncRun> = (0..base_all.len()).map(|_| base_all[rnd(base_all.len())]).collect();
                100.0 * (rate(&a) / rate(&b) - 1.0)
            })
            .collect();
        boots.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let (lo, hi) = (boots[100], boots[1899]);
        let ticks: u64 = all.iter().map(|r| r.ticks.max(1)).sum();
        let on = |k: usize| all.iter().map(|r| r.member_aggro.get(k).copied().unwrap_or(0)).sum::<u64>() as f64 / ticks as f64;
        let on_mate = (on(0) + on(1) + on(2)) / 3.0;
        let on_build = if ki == 0 { 0.0 } else { on(3) };
        let engaged = all.iter().map(|r| r.engaged_ticks).sum::<u64>() as f64 / ticks as f64;
        let secs: u32 = all.iter().map(|r| r.secs.max(1)).sum();
        let own = if ki == 0 { 0.0 } else { all.iter().map(|r| r.member_taken.get(3).copied().unwrap_or(0)).sum::<i64>() as f64 * 60.0 / secs as f64 };
        let cleared = all.iter().filter(|r| r.cleared).count();
        let mean_s = all.iter().map(|r| r.secs as f64).sum::<f64>() / all.len() as f64;
        let deaths = all.iter().map(|r| r.deaths).sum::<u32>() as f64 / all.len() as f64;
        println!("| {} | {} | {:+.0}% | {:+.0}% to {:+.0}% | {}/{} | {:.0} | {:.2} | {:.2} | {:.2} | {:.0} | {:.2} |", label(ki), batches.iter().map(|x| format!("{x:+.0}%")).collect::<Vec<_>>().join(", "), gap, lo, hi, cleared, all.len(), mean_s, on_mate, on_build, engaged, own, deaths);
        rows.push(format!("{},{},{:.1},{:.1},{:.1},{},{},{:.1},{:.3},{:.3},{:.3},{:.1},{:.2}", q(&label(ki)), batches.iter().map(|x| format!("{x:.1}")).collect::<Vec<_>>().join(";"), gap, lo, hi, cleared, all.len(), mean_s, on_mate, on_build, engaged, own, deaths));
        // Which enemies hit the mates more than in the baseline (per minute).
        if ki > 0 {
            let per_min = |rs: &[&EncRun]| -> BTreeMap<String, f64> {
                let secs: u32 = rs.iter().map(|r| r.secs.max(1)).sum();
                let mut m: BTreeMap<String, f64> = BTreeMap::new();
                for r in rs {
                    for (e, v) in &r.first3_by_enemy {
                        *m.entry(e.clone()).or_default() += *v as f64 * 60.0 / secs as f64;
                    }
                }
                m
            };
            let (a, b) = (per_min(&all), per_min(&base_all));
            let mut d: Vec<(String, f64, f64)> = a.iter().map(|(e, x)| (e.clone(), *x, b.get(e).copied().unwrap_or(0.0))).collect();
            d.sort_by(|x, y| (y.1 - y.2).partial_cmp(&(x.1 - x.2)).unwrap());
            diag.push(format!("{}: {}", label(ki), d.iter().take(4).map(|(e, x, y)| format!("{e} {y:.0} -> {x:.0}")).collect::<Vec<_>>().join("; ")));
        }
    }
    println!("\nEnemies whose damage on the mates (a minute) rose most against the baseline:");
    for l in &diag {
        println!("- {l}");
    }
    write_csv("dr12_group_spread.csv", "build,gap_pct_per_batch_of_20,gap_pct_80_runs,boot_lo_pct,boot_hi_pct,cleared,runs,mean_run_s,enemies_on_each_mate,enemies_on_build,engaged_enemies,build_damage_taken_per_min,deaths_per_run", &rows);
    println!("{} runs, {:.0} s", jobs.len(), t0.elapsed().as_secs_f64());
}

/// REV-077: why some builds raise the mates' damage at The Last Astronomer. Per run in Dead
/// Observatory: cleared, run seconds, boss fight seconds (first target to the end; the boss
/// enrages at 240 s), the Astronomer's damage on the three mates, and deaths.
/// `LOTL_INV_THREADS=4 cargo test --release -p lw-kernel --features investigation --test combat_investigation dr12_astronomer_trace -- --ignored --nocapture`
#[test]
#[ignore]
fn dr12_astronomer_trace() {
    let (content, _, _) = inv_content();
    let dungeon = std::env::var("LOTL_TRACE_DUNGEON").unwrap_or_else(|_| "dead-observatory".into());
    let mut sharp = |c: u8| {
        let mut k = Kit::tiered(c, item::MAX_TIER, true);
        k.equip[3] = item::ring(ATT as u8, item::RING_MAX_TIER);
        k.label = format!("{} damage", class(c).name);
        Some(k)
    };
    let kits: Vec<Option<Kit>> = vec![None, sharp(SORCERER), sharp(SOLDIER), sharp(WIZARD)];
    let mates: Vec<Kit> = [KNIGHT, PRIEST_CLASS, ARCHER].iter().map(|&c| Kit::tiered(c, item::MAX_TIER, false)).collect();
    let mut jobs: Vec<(usize, u64)> = (0..kits.len()).flat_map(|k| (0..20u64).map(move |s| (k, s))).collect();
    // LOTL_TRACE_ONLY=ki,salt: one run (pair with LOTL_ROUTE_TRACE for the fight trace).
    if let Ok(only) = std::env::var("LOTL_TRACE_ONLY") {
        let v: Vec<u64> = only.split(',').map(|x| x.parse().unwrap()).collect();
        jobs.retain(|j| j.0 as u64 == v[0] && j.1 == v[1]);
    }
    let res = par(jobs.len(), |j| {
        let (ki, salt) = jobs[j];
        let mut party = mates.clone();
        if let Some(k) = &kits[ki] {
            party.push(k.clone());
        }
        let classes: Vec<u8> = party.iter().map(|k| k.class).collect();
        enc_run_full(&content, &dungeon, &classes, MAX_LEVEL, item::MAX_TIER, salt, Some(HUMANLIKE), None, 900, true, &[], &[], &party)
    });
    for ki in 0..kits.len() {
        let name = kits[ki].as_ref().map_or("alone".to_string(), |k| k.label.clone());
        let mut line = Vec::new();
        let (mut over, mut fights) = (0, Vec::new());
        for ((k, _), r) in jobs.iter().zip(&res) {
            if *k != ki {
                continue;
            }
            let fight = r.boss_engage_s.map(|e| r.secs.saturating_sub(e));
            if fight.map_or(false, |f| f > 240) {
                over += 1;
            }
            fights.extend(fight);
            let ast = r.first3_by_enemy.iter().filter(|(e, _)| e.starts_with("the-last-astronomer")).map(|(_, v)| *v).sum::<i64>();
            line.push(format!("{}{}s/f{}/{}k/{}d", if r.cleared { "" } else { "X" }, r.secs, fight.map_or("-".into(), |f| f.to_string()), ast / 1000, r.deaths));
        }
        fights.sort();
        if line.is_empty() {
            continue;
        }
        println!("{name}: fights median {} s, over 240 s in {over}/20 | {}", fights.get(fights.len() / 2).copied().unwrap_or(0), line.join(" "));
    }
}

/// DR-12 / CLASS-004 (Austin 2026-12-17 18:00 §5): a build is not viable just because three
/// others carry it. Per build (the 73 of `dr12_group_utility`): **solo progression**, the build
/// alone with the route controller through a ladder of dungeons (Witchmire D6, The Broken Vow
/// D9, Dead Observatory D12, Crownless Keep D13, Convergence D20; 3 worlds each), and its
/// **own contribution** in a Knight/Priest/Archer party in the four end dungeons (3 worlds
/// each): its share of the party's damage dealt and of the damage taken, and its deaths.
/// Writes `dr12_individual.csv`.
/// `LOTL_INV_THREADS=4 cargo test --release -p lw-kernel --features investigation --test combat_investigation dr12_individual -- --ignored --nocapture`
#[test]
#[ignore]
fn dr12_individual() {
    let t0 = std::time::Instant::now();
    let (content, _, _) = inv_content();
    let mut kits: Vec<Kit> = Vec::new();
    for c in only_classes() {
        let mut sharp = Kit::tiered(c, item::MAX_TIER, true);
        sharp.equip[3] = item::ring(ATT as u8, item::RING_MAX_TIER);
        sharp.label = "damage: T10, attack ring".into();
        kits.push(sharp);
        if let Some(mut set) = Kit::set(&content, c, true) {
            set.label = "class set".into();
            kits.push(set);
        }
        kits.push(designed_kit(&content, c));
    }
    kits.extend(extra_builds(&content));
    let ladder = ["witchmire", "the-broken-vow", "dead-observatory", "crownless-keep", "convergence"];
    let mut group = vec!["convergence"];
    group.extend(END_DUNGEONS);
    let mates: Vec<Kit> = [KNIGHT, PRIEST_CLASS, ARCHER].iter().map(|&c| Kit::tiered(c, item::MAX_TIER, false)).collect();
    // (kit, solo?, dungeon index, salt)
    let mut jobs = Vec::new();
    for ki in 0..kits.len() {
        for di in 0..ladder.len() {
            for salt in 0..3u64 {
                jobs.push((ki, true, di, salt));
            }
        }
        for di in 0..group.len() {
            for salt in 0..3u64 {
                jobs.push((ki, false, di, salt));
            }
        }
    }
    let res = par(jobs.len(), |j| {
        let (ki, solo, di, salt) = jobs[j];
        let mut party = if solo { Vec::new() } else { mates.clone() };
        party.push(kits[ki].clone());
        let classes: Vec<u8> = party.iter().map(|k| k.class).collect();
        let d = if solo { ladder[di] } else { group[di] };
        enc_run_full(&content, d, &classes, MAX_LEVEL, item::MAX_TIER, salt, Some(HUMANLIKE), None, 900, true, &[], &[], &party)
    });
    println!("\n| Class | Build | Solo: Witchmire D6 | Broken Vow D9 | Dead Observatory D12 | Crownless Keep D13 | Convergence D20 | Solo deaths/run | In a group: share of damage dealt | Share of damage taken | Party deaths/run |\n|---|---|---|---|---|---|---|---:|---:|---:|---:|");
    let mut rows = Vec::new();
    for (ki, k) in kits.iter().enumerate() {
        let mine = |solo: bool, di: Option<usize>| -> Vec<&EncRun> { jobs.iter().zip(&res).filter(|(j, _)| j.0 == ki && j.1 == solo && di.map_or(true, |d| j.2 == d)).map(|(_, r)| r).collect() };
        let solo_cells: Vec<String> = (0..ladder.len()).map(|d| { let rs = mine(true, Some(d)); format!("{}/{}", rs.iter().filter(|r| r.cleared).count(), rs.len()) }).collect();
        let solo_all = mine(true, None);
        let solo_deaths = solo_all.iter().map(|r| r.deaths).sum::<u32>() as f64 / solo_all.len() as f64;
        let g = mine(false, None);
        let dealt: i64 = g.iter().map(|r| r.member_dealt.get(3).copied().unwrap_or(0)).sum();
        let dealt_all: i64 = g.iter().map(|r| r.member_dealt.iter().sum::<i64>()).sum();
        let taken: i64 = g.iter().map(|r| r.member_taken.get(3).copied().unwrap_or(0)).sum();
        let taken_all: i64 = g.iter().map(|r| r.member_taken.iter().sum::<i64>()).sum();
        let share = 100.0 * dealt as f64 / dealt_all.max(1) as f64;
        let tshare = 100.0 * taken as f64 / taken_all.max(1) as f64;
        // Party deaths a run (EncRun does not split deaths by member).
        let gdeaths = g.iter().map(|r| r.deaths).sum::<u32>() as f64 / g.len() as f64;
        println!("| {} | {} | {} | {:.2} | {:.0}% | {:.0}% | {:.2} |", class(k.class).name, k.label, solo_cells.join(" | "), solo_deaths, share, tshare, gdeaths);
        rows.push(format!("{},{},{},{:.2},{:.1},{:.1},{:.2}", q(class(k.class).name), q(&k.label), solo_cells.join(","), solo_deaths, share, tshare, gdeaths));
    }
    write_csv("dr12_individual.csv", "class,build,solo_witchmire,solo_broken_vow,solo_dead_observatory,solo_crownless_keep,solo_convergence,solo_deaths_per_run,group_damage_dealt_share_pct,group_damage_taken_share_pct,group_party_deaths_per_run", &rows);
    println!("{} runs, {:.0} s", jobs.len(), t0.elapsed().as_secs_f64());
}

/// The 73 builds of `dr12_group_utility`, in the same order (damage, class set, designed third
/// per class, then `extra_builds`).
fn all_builds(content: &Arc<Content>) -> Vec<Kit> {
    let mut kits: Vec<Kit> = Vec::new();
    for c in only_classes() {
        let mut sharp = Kit::tiered(c, item::MAX_TIER, true);
        sharp.equip[3] = item::ring(ATT as u8, item::RING_MAX_TIER);
        sharp.label = "damage: T10, attack ring".into();
        kits.push(sharp);
        if let Some(mut set) = Kit::set(content, c, true) {
            set.label = "class set".into();
            kits.push(set);
        }
        kits.push(designed_kit(content, c));
    }
    kits.extend(extra_builds(content));
    kits
}

/// DR-12 / CLASS-004 (REV-084): group support beyond damage. Each build joins Knight, Priest
/// and Archer in the four end dungeons (5 worlds each; the three alone are the baseline). Per
/// build, against the baseline: health the three mates regain a minute (healing of every kind;
/// the difference is the build's healing, leech and sustain), the share of the mates' time
/// under each buff, and the statuses on enemies that are fighting (control and debuff uptime).
/// Writes `dr12_group_support.csv`.
/// `LOTL_INV_THREADS=4 cargo test --release -p lw-kernel --features investigation --test combat_investigation dr12_group_support -- --ignored --nocapture`
#[test]
#[ignore]
fn dr12_group_support() {
    let t0 = std::time::Instant::now();
    let (content, _, _) = inv_content();
    let mut kits: Vec<Option<Kit>> = vec![None];
    kits.extend(all_builds(&content).into_iter().map(Some));
    let mut dungeons = vec!["convergence"];
    dungeons.extend(END_DUNGEONS);
    let mates: Vec<Kit> = [KNIGHT, PRIEST_CLASS, ARCHER].iter().map(|&c| Kit::tiered(c, item::MAX_TIER, false)).collect();
    let mut jobs = Vec::new();
    for ki in 0..kits.len() {
        for di in 0..dungeons.len() {
            for salt in 0..5u64 {
                jobs.push((ki, di, salt));
            }
        }
    }
    let res = par(jobs.len(), |j| {
        let (ki, di, salt) = jobs[j];
        let mut party = mates.clone();
        if let Some(k) = &kits[ki] {
            party.push(k.clone());
        }
        let classes: Vec<u8> = party.iter().map(|k| k.class).collect();
        enc_run_full(&content, dungeons[di], &classes, MAX_LEVEL, item::MAX_TIER, salt, Some(HUMANLIKE), None, 900, true, &[], &[], &party)
    });
    struct S {
        healed: f64,
        buff: Vec<f64>,
        foe: Vec<f64>,
        control: f64,
    }
    let buffs = [status::ARMORED, status::BERSERK, status::DAMAGING, status::ENERGIZED, status::HEALING, status::SPEEDY, status::INSPIRED, status::INVINCIBLE, status::WARDED];
    let stat = |ki: usize| -> S {
        let rs: Vec<&EncRun> = jobs.iter().zip(&res).filter(|(j, _)| j.0 == ki).map(|(_, r)| r).collect();
        let secs: u32 = rs.iter().map(|r| r.secs.max(1)).sum();
        let ticks: u64 = rs.iter().map(|r| r.ticks.max(1)).sum();
        let engaged: u64 = rs.iter().map(|r| r.engaged_ticks).sum::<u64>().max(1);
        let sum = |f: &dyn Fn(&EncRun) -> &Vec<u64>, b: usize| rs.iter().map(|r| f(r).get(b).copied().unwrap_or(0)).sum::<u64>() as f64;
        let buff: Vec<f64> = (0..64).map(|b| 100.0 * sum(&|r| &r.mate_status, b) / (3 * ticks) as f64).collect();
        let foe: Vec<f64> = (0..64).map(|b| 100.0 * sum(&|r| &r.foe_status, b) / engaged as f64).collect();
        let control = (8..status::COUNT).filter(|&b| b != status::INVISIBLE as usize && b != status::INVULNERABLE as usize && b != status::WARDED as usize).map(|b| foe[b]).sum::<f64>();
        S { healed: rs.iter().map(|r| r.mate_healed).sum::<i64>() as f64 * 60.0 / secs as f64, buff, foe, control }
    };
    let base = stat(0);
    let name = |b: usize| if b < status::COUNT { status::NAMES[b] } else { "?" };
    println!("\nBaseline (Knight, Priest, Archer alone): mates regain {:.0} a minute; enemy statuses (per 100 enemy-seconds) {:.0}; mates' buffs: {}", base.healed, base.control, buffs.iter().map(|&b| format!("{} {:.0}%", name(b as usize), base.buff[b as usize])).collect::<Vec<_>>().join(", "));
    println!("\n| Class | Build | Mates' healing a minute vs alone | Buffs on mates added (share of their time) | Enemy statuses per 100 enemy-seconds vs alone | Statuses added on enemies |\n|---|---|---:|---|---:|---|");
    let mut rows = Vec::new();
    for ki in 1..kits.len() {
        let k = kits[ki].as_ref().unwrap();
        let x = stat(ki);
        let mut bd: Vec<(f64, usize)> = buffs.iter().map(|&b| (x.buff[b as usize] - base.buff[b as usize], b as usize)).filter(|d| d.0 >= 3.0).collect();
        bd.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        let mut fd: Vec<(f64, usize)> = (8..status::COUNT).filter(|&b| b != status::INVULNERABLE as usize && b != status::INVISIBLE as usize).map(|b| (x.foe[b] - base.foe[b], b)).filter(|d| d.0 >= 3.0).collect();
        fd.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        let fmt = |v: &[(f64, usize)]| if v.is_empty() { "-".to_string() } else { v.iter().take(3).map(|(d, b)| format!("{} +{:.0}", name(*b), d)).collect::<Vec<_>>().join(", ") };
        println!("| {} | {} | {:+.0} | {} | {:+.0} | {} |", class(k.class).name, k.label, x.healed - base.healed, fmt(&bd), x.control - base.control, fmt(&fd));
        rows.push(format!("{},{},{:.0},{},{:.1},{}", q(class(k.class).name), q(&k.label), x.healed - base.healed, q(&fmt(&bd)), x.control - base.control, q(&fmt(&fd))));
    }
    write_csv("dr12_group_support.csv", "class,build,mates_healing_per_min_vs_alone,buffs_added_pct_points,enemy_status_per_100s_vs_alone,enemy_statuses_added", &rows);
    println!("{} runs, {:.0} s", jobs.len(), t0.elapsed().as_secs_f64());
}

/// DR-12 (REV-084): enemy health grows +`PARTY_HP_PCT`% for each member past the first. How
/// does difficulty move with party size? Four builds (one of each kind: Rogue damage, Wizard
/// damage, Knight rallier, Bard war drummer) as 1, 2, 3 and 4 of the same build, in Crownless
/// Keep (D13) and Convergence (D20), 10 worlds each: clears, median clear seconds, deaths a run
/// and party damage dealt a minute per member. Writes `dr12_party_size.csv`.
#[test]
#[ignore]
fn dr12_party_size() {
    let t0 = std::time::Instant::now();
    let (content, _, _) = inv_content();
    let all = all_builds(&content);
    let pick = |c: u8, l: &str| all.iter().find(|k| k.class == c && k.label.starts_with(l)).unwrap().clone();
    let kits = vec![pick(ROGUE, "damage"), pick(WIZARD, "damage"), pick(KNIGHT, "rallier"), pick(BARD, "war drummer")];
    let dungeons = ["crownless-keep", "convergence"];
    let mut jobs = Vec::new();
    for ki in 0..kits.len() {
        for n in 1..=4usize {
            for di in 0..dungeons.len() {
                for salt in 0..10u64 {
                    jobs.push((ki, n, di, salt));
                }
            }
        }
    }
    let res = par(jobs.len(), |j| {
        let (ki, n, di, salt) = jobs[j];
        let party: Vec<Kit> = (0..n).map(|_| kits[ki].clone()).collect();
        let classes: Vec<u8> = party.iter().map(|k| k.class).collect();
        enc_run_full(&content, dungeons[di], &classes, MAX_LEVEL, item::MAX_TIER, salt, Some(HUMANLIKE), None, 900, true, &[], &[], &party)
    });
    println!("\n| Build | Dungeon | Party | Cleared /10 | Median clear s | Deaths/run | Damage dealt a minute per member | Damage taken a minute per member |\n|---|---|---:|---|---:|---:|---:|---:|");
    let mut rows = Vec::new();
    for ki in 0..kits.len() {
        for di in 0..dungeons.len() {
            for n in 1..=4usize {
                let rs: Vec<&EncRun> = jobs.iter().zip(&res).filter(|(j, _)| j.0 == ki && j.1 == n && j.2 == di).map(|(_, r)| r).collect();
                let mut cs: Vec<u32> = rs.iter().filter(|r| r.cleared).map(|r| r.secs).collect();
                cs.sort();
                let secs: u32 = rs.iter().map(|r| r.secs.max(1)).sum();
                let dealt = rs.iter().map(|r| r.member_dealt.iter().sum::<i64>()).sum::<i64>() as f64 * 60.0 / secs as f64 / n as f64;
                let taken = rs.iter().map(|r| r.member_taken.iter().sum::<i64>()).sum::<i64>() as f64 * 60.0 / secs as f64 / n as f64;
                let deaths = rs.iter().map(|r| r.deaths).sum::<u32>() as f64 / rs.len() as f64;
                let label = format!("{} {}", class(kits[ki].class).name, kits[ki].label.split(':').next().unwrap());
                println!("| {} | {} | {} | {}/{} | {} | {:.2} | {:.0} | {:.0} |", label, dungeons[di], n, cs.len(), rs.len(), cs.get(cs.len() / 2).copied().unwrap_or(0), deaths, dealt, taken);
                rows.push(format!("{},{},{},{},{},{},{:.2},{:.0},{:.0}", q(&label), dungeons[di], n, cs.len(), rs.len(), cs.get(cs.len() / 2).copied().unwrap_or(0), deaths, dealt, taken));
            }
        }
    }
    write_csv("dr12_party_size.csv", "build,dungeon,party_size,cleared,runs,median_clear_s,deaths_per_run,damage_dealt_per_min_per_member,damage_taken_per_min_per_member", &rows);
    println!("{} runs, {:.0} s", jobs.len(), t0.elapsed().as_secs_f64());
}

/// DR-12 (REV-084): the `inspired_dmg` candidate (Inspired also raises weapon damage) as one
/// option for Austin. Bard war drummer and Bard damage build, solo (Crownless Keep, Convergence)
/// and with Knight, Priest and Archer (four end dungeons), 10 worlds each, at 0 (live), 10 and
/// 20%. Party damage a minute, the Bard's own share, clears and median clear seconds.
/// Writes `dr12_inspired.csv`.
#[test]
#[ignore]
fn dr12_inspired() {
    let t0 = std::time::Instant::now();
    let (content, _, _) = inv_content();
    let all = all_builds(&content);
    let pick = |l: &str| all.iter().find(|k| k.class == BARD && k.label.starts_with(l)).unwrap().clone();
    let kits = vec![pick("war drummer"), pick("damage")];
    let levels = [0i32, 10, 20];
    let solo_d = ["crownless-keep", "convergence"];
    let mut group_d = vec!["convergence"];
    group_d.extend(END_DUNGEONS);
    let mates: Vec<Kit> = [KNIGHT, PRIEST_CLASS, ARCHER].iter().map(|&c| Kit::tiered(c, item::MAX_TIER, false)).collect();
    let mut jobs = Vec::new();
    for ki in 0..kits.len() {
        for li in 0..levels.len() {
            for (solo, n) in [(true, solo_d.len()), (false, group_d.len())] {
                for di in 0..n {
                    for salt in 0..10u64 {
                        jobs.push((ki, li, solo, di, salt));
                    }
                }
            }
        }
    }
    let res = par(jobs.len(), |j| {
        let (ki, li, solo, di, salt) = jobs[j];
        let mut party = if solo { Vec::new() } else { mates.clone() };
        party.push(kits[ki].clone());
        let classes: Vec<u8> = party.iter().map(|k| k.class).collect();
        let d = if solo { solo_d[di] } else { group_d[di] };
        enc_run_full(&content, d, &classes, MAX_LEVEL, item::MAX_TIER, salt, Some(HUMANLIKE), None, 900, true, &[], &[(lw_shared::tune::INSPIRED_DMG, levels[li])], &party)
    });
    println!("\n| Build | inspired_dmg | Solo clears /20 | Solo median s | Group clears /40 | Group median s | Party damage a minute | Bard's share | Mates' damage a minute |\n|---|---:|---|---:|---|---:|---:|---:|---:|");
    let mut rows = Vec::new();
    for ki in 0..kits.len() {
        for li in 0..levels.len() {
            let get = |solo: bool| -> Vec<&EncRun> { jobs.iter().zip(&res).filter(|(j, _)| j.0 == ki && j.1 == li && j.2 == solo).map(|(_, r)| r).collect() };
            let med = |rs: &[&EncRun]| { let mut c: Vec<u32> = rs.iter().filter(|r| r.cleared).map(|r| r.secs).collect(); c.sort(); (c.len(), c.get(c.len() / 2).copied().unwrap_or(0)) };
            let (s, g) = (get(true), get(false));
            let (sc, sm) = med(&s);
            let (gc, gm) = med(&g);
            let secs: u32 = g.iter().map(|r| r.secs.max(1)).sum();
            let party = g.iter().map(|r| r.member_dealt.iter().sum::<i64>()).sum::<i64>() as f64 * 60.0 / secs as f64;
            let bard = g.iter().map(|r| r.member_dealt.get(3).copied().unwrap_or(0)).sum::<i64>() as f64 * 60.0 / secs as f64;
            println!("| {} | {}% | {}/{} | {} | {}/{} | {} | {:.0} | {:.0}% | {:.0} |", kits[ki].label.split(':').next().unwrap(), levels[li], sc, s.len(), sm, gc, g.len(), gm, party, 100.0 * bard / party.max(1.0), party - bard);
            rows.push(format!("{},{},{},{},{},{},{},{},{:.0},{:.1},{:.0}", q(kits[ki].label.split(':').next().unwrap()), levels[li], sc, s.len(), sm, gc, g.len(), gm, party, 100.0 * bard / party.max(1.0), party - bard));
        }
    }
    write_csv("dr12_inspired.csv", "build,inspired_dmg_pct,solo_cleared,solo_runs,solo_median_s,group_cleared,group_runs,group_median_s,party_damage_per_min,bard_share_pct,mates_damage_per_min", &rows);
    println!("{} runs, {:.0} s", jobs.len(), t0.elapsed().as_secs_f64());
}

/// DR-12 / CLASS-002 (Austin 2026-12-17 18:12; reviewer's list): the checks before
/// `--inspired-dmg` goes live, off (live) against on. Every Bard ability style at Goblin Warren
/// (T3, level 7), The Broken Vow (D9, T7, level 14), Broken Hour (D16) and Convergence (D20):
/// - the Bard's own damage a second on one dummy, 120 s (ability on);
/// - solo dungeons at each stage (Wolf Den, Witchmire, Crownless Keep; 10 worlds);
/// - endgame parties in the four end dungeons (10 worlds): the three alone, with a Wizard (no
///   Bard), with a Ballad Bard, with two and with four Ballad Bards (stacking), and with a War
///   Song Bard: party damage a minute, the Bards' and the others' part.
/// Writes `dr12_bard_inspired.csv`.
#[test]
#[ignore]
fn dr12_bard_inspired() {
    let t0 = std::time::Instant::now();
    let (content, small, _) = inv_content();
    let levels = [0i32, 1];
    let stages: [(u8, u16, &str); 4] = [(3, 7, "goblin-warren"), (7, 14, "the-broken-vow"), (item::MAX_TIER, MAX_LEVEL, "broken-hour"), (item::MAX_TIER, MAX_LEVEL, "convergence")];
    let kit = |style: u8, si: usize, li: usize| -> Kit {
        let (t, lv, _) = stages[si];
        let mut k = Kit::tiered(BARD, t, true).style(style);
        k.level = lv;
        k.tune = vec![(INSPIRED_FLAG, levels[li])];
        k
    };
    let style_name = ["Ballad (Inspired)", "Song of Vigor", "War Song", "Discord"];
    // 1. Own damage on a dummy.
    let mut dj = Vec::new();
    for st in 0..4u8 {
        for si in 0..stages.len() {
            for li in 0..levels.len() {
                dj.push((st, si, li));
            }
        }
    }
    let one = [(25, 0)];
    let dres = par(dj.len(), |j| {
        let (st, si, li) = dj[j];
        dummy_run(&content, small, &kit(st, si, li), &one, 120, true, false).total
    });
    // 2. Solo dungeons.
    let mut sj = Vec::new();
    for st in 0..4u8 {
        for si in 0..stages.len() {
            for li in 0..2usize {
                for salt in 0..10u64 {
                    sj.push((st, si, li, salt));
                }
            }
        }
    }
    let sres = par(sj.len(), |j| {
        let (st, si, li, salt) = sj[j];
        let (t, lv, d) = stages[si];
        enc_run_full(&content, d, &[BARD], lv, t, salt, Some(HUMANLIKE), None, 900, true, &[], &[], &[kit(st, si, li)])
    });
    // 3. Groups (endgame): (label, party builder).
    let mates = |cs: &[u8]| -> Vec<Kit> { cs.iter().map(|&c| Kit::tiered(c, item::MAX_TIER, false)).collect() };
    let mut groups: Vec<(String, usize, Vec<Kit>)> = Vec::new();
    groups.push(("Knight, Priest, Archer (no fourth)".into(), 0, mates(&[KNIGHT, PRIEST_CLASS, ARCHER])));
    let mut wz = mates(&[KNIGHT, PRIEST_CLASS, ARCHER]);
    let mut w = Kit::tiered(WIZARD, item::MAX_TIER, true);
    w.equip[3] = item::ring(ATT as u8, item::RING_MAX_TIER);
    wz.push(w);
    groups.push(("Knight, Priest, Archer + Wizard damage (no Bard)".into(), 0, wz));
    for li in 0..2 {
        let on = if li == 1 { "on" } else { "off" };
        let mut p = mates(&[KNIGHT, PRIEST_CLASS, ARCHER]);
        p.push(kit(0, 2, li));
        groups.push((format!("Knight, Priest, Archer + Ballad Bard, {on}"), li, p));
        let mut p2 = mates(&[KNIGHT, PRIEST_CLASS]);
        p2.push(kit(0, 2, li));
        p2.push(kit(0, 2, li));
        groups.push((format!("Knight, Priest + two Ballad Bards, {on}"), li, p2));
        groups.push((format!("Four Ballad Bards, {on}"), li, (0..4).map(|_| kit(0, 2, li)).collect()));
        let mut p3 = mates(&[KNIGHT, PRIEST_CLASS, ARCHER]);
        p3.push(kit(2, 2, li));
        groups.push((format!("Knight, Priest, Archer + War Song Bard, {on}"), li, p3));
    }
    let mut gd = vec!["convergence"];
    gd.extend(END_DUNGEONS);
    let mut gj = Vec::new();
    for gi in 0..groups.len() {
        for di in 0..gd.len() {
            for salt in 0..10u64 {
                gj.push((gi, di, salt));
            }
        }
    }
    let gres = par(gj.len(), |j| {
        let (gi, di, salt) = gj[j];
        let p = &groups[gi].2;
        let classes: Vec<u8> = p.iter().map(|k| k.class).collect();
        enc_run_full(&content, gd[di], &classes, MAX_LEVEL, item::MAX_TIER, salt, Some(HUMANLIKE), None, 900, true, &[], &[], p)
    });
    let mut rows = Vec::new();
    println!("\n### Bard's own damage a second, one dummy, 120 s\n\n| Style | Stage | off (live) | --inspired-dmg |\n|---|---|---:|---:|");
    for st in 0..4u8 {
        for si in 0..stages.len() {
            let v: Vec<f64> = (0..2).map(|li| dres[dj.iter().position(|&x| x == (st, si, li)).unwrap()]).collect();
            println!("| {} | {} | {:.0} | {:.0} |", style_name[st as usize], stages[si].2, v[0], v[1]);
            rows.push(format!("dummy,{},{},{:.0},{:.0},", q(style_name[st as usize]), stages[si].2, v[0], v[1]));
        }
    }
    println!("\n### Bard solo, 10 worlds\n\n| Style | Stage dungeon | off: cleared, median s, deaths/run | on: cleared, median s, deaths/run |\n|---|---|---|---|");
    for st in 0..4u8 {
        for si in 0..stages.len() {
            let cell = |li: usize| {
                let rs: Vec<&EncRun> = sj.iter().zip(&sres).filter(|(j, _)| j.0 == st && j.1 == si && j.2 == li).map(|(_, r)| r).collect();
                let mut c: Vec<u32> = rs.iter().filter(|r| r.cleared).map(|r| r.secs).collect();
                c.sort();
                format!("{}/{}, {} s, {:.2}", c.len(), rs.len(), c.get(c.len() / 2).copied().unwrap_or(0), rs.iter().map(|r| r.deaths).sum::<u32>() as f64 / rs.len() as f64)
            };
            let (a, b) = (cell(0), cell(1));
            println!("| {} | {} | {} | {} |", style_name[st as usize], stages[si].2, a, b);
            rows.push(format!("solo,{},{},{},{}", q(style_name[st as usize]), stages[si].2, q(&a), q(&b)));
        }
    }
    println!("\n### Endgame groups, four end dungeons, 10 worlds each\n\n| Party | Cleared /40 | Median s | Party damage a minute | Bards' part | Others' part |\n|---|---|---:|---:|---:|---:|");
    for (gi, (label, _, p)) in groups.iter().enumerate() {
        let rs: Vec<&EncRun> = gj.iter().zip(&gres).filter(|(j, _)| j.0 == gi).map(|(_, r)| r).collect();
        let mut c: Vec<u32> = rs.iter().filter(|r| r.cleared).map(|r| r.secs).collect();
        c.sort();
        let secs: u32 = rs.iter().map(|r| r.secs.max(1)).sum();
        let per = |f: &dyn Fn(usize) -> bool| rs.iter().map(|r| r.member_dealt.iter().enumerate().filter(|(k, _)| f(*k)).map(|(_, v)| *v).sum::<i64>()).sum::<i64>() as f64 * 60.0 / secs as f64;
        let bard = per(&|k| p[k].class == BARD);
        let other = per(&|k| p[k].class != BARD);
        println!("| {} | {}/{} | {} | {:.0} | {:.0} | {:.0} |", label, c.len(), rs.len(), c.get(c.len() / 2).copied().unwrap_or(0), bard + other, bard, other);
        rows.push(format!("group,{},{},{},{:.0},{:.0},{:.0}", q(label), c.len(), c.get(c.len() / 2).copied().unwrap_or(0), bard + other, bard, other));
    }
    write_csv("dr12_bard_inspired.csv", "part,a,b,c,d,e,f", &rows);
    println!("{} s", t0.elapsed().as_secs_f64() as u32);
}

/// DR-12 (Austin 2026-12-17 18:12): why the Druid's Wolf and Bear fall off from danger 12.
/// Solo, T10 level 20, 10 worlds each in The Broken Vow (D9, where they still clear), Dead
/// Observatory (D12) and Crownless Keep (D13). Variants: Wolf (damage build), Bear guard with
/// live Daze, the same two under the `druid_forms_c` candidate rows (`wolf-c`, `bear-c`), and
/// Hawk caster as the ranged reference. Per variant: clears, deaths, damage dealt and taken a
/// minute, the share of damage taken from point-blank bullets (under 0.2 s old: melee
/// exposure), form uptime, time short of mana for a form, potions, and what kills it.
/// One-dummy damage a second in and out of form shows damage scaling. Writes `dr12_druid_diag.csv`.
#[test]
#[ignore]
fn dr12_druid_diag() {
    let t0 = std::time::Instant::now();
    let (content, small, _) = inv_content();
    let all = all_builds(&content);
    let pick = |l: &str| all.iter().find(|k| k.class == DRUID && k.label.starts_with(l)).unwrap().clone();
    let wolf = pick("damage");
    let bear = pick("bear guard");
    let hawk = pick("hawk caster");
    let with = |k: &Kit, tune: (usize, i32), label: &str| { let mut k = k.clone(); k.tune.retain(|t| t.0 != BEAR_DAZE); k.tune.push(tune); k.label = label.into(); k };
    let kits = vec![
        { let mut k = wolf.clone(); k.label = "Wolf (live)".into(); k },
        with(&wolf, (lw_shared::tune::DRUID_FORMS_C, 1), "Wolf, druid_forms_c 1 (wolf-c)"),
        { let mut k = bear.clone(); k.label = "Bear guard, live Daze".into(); k },
        with(&bear, (lw_shared::tune::DRUID_FORMS_C, 1), "Bear guard, druid_forms_c 1 (bear-c)"),
        { let mut k = hawk.clone(); k.label = "Hawk caster (reference)".into(); k },
    ];
    let dungeons = ["the-broken-vow", "dead-observatory", "crownless-keep"];
    let mut jobs = Vec::new();
    for ki in 0..kits.len() {
        for di in 0..dungeons.len() {
            for salt in 0..10u64 {
                jobs.push((ki, di, salt));
            }
        }
    }
    let res = par(jobs.len(), |j| {
        let (ki, di, salt) = jobs[j];
        enc_run_full(&content, dungeons[di], &[DRUID], MAX_LEVEL, item::MAX_TIER, salt, Some(HUMANLIKE), None, 900, true, &[], &[], &[kits[ki].clone()])
    });
    let one = [(25, 0)];
    let dps = par(kits.len() * 2, |j| dummy_run(&content, small, &kits[j / 2], &one, 60, j % 2 == 0, false).total);
    println!("\n| Variant | Dungeon | Cleared /10 | Deaths/run | Dealt a minute | Taken a minute | Point-blank share of damage taken | Form uptime | Short of mana | Potions/run | Top killing blows |\n|---|---|---|---:|---:|---:|---:|---:|---:|---:|---|");
    let mut rows = Vec::new();
    for ki in 0..kits.len() {
        for di in 0..dungeons.len() {
            let rs: Vec<&EncRun> = jobs.iter().zip(&res).filter(|(j, _)| j.0 == ki && j.1 == di).map(|(_, r)| r).collect();
            let secs: u32 = rs.iter().map(|r| r.secs.max(1)).sum();
            let cleared = rs.iter().filter(|r| r.cleared).count();
            let deaths = rs.iter().map(|r| r.deaths).sum::<u32>() as f64 / rs.len() as f64;
            let dealt = rs.iter().map(|r| r.member_dealt.first().copied().unwrap_or(0)).sum::<i64>() as f64 * 60.0 / secs as f64;
            let taken = rs.iter().map(|r| r.member_taken.first().copied().unwrap_or(0)).sum::<i64>() as f64 * 60.0 / secs as f64;
            let quick = 100.0 * rs.iter().map(|r| r.quick).sum::<i64>() as f64 / rs.iter().map(|r| r.total).sum::<i64>().max(1) as f64;
            let alive = rs.iter().map(|r| r.first_alive_ticks).sum::<u64>().max(1) as f64;
            let form = 100.0 * rs.iter().map(|r| r.first_form_ticks).sum::<u64>() as f64 / alive;
            let low = 100.0 * rs.iter().map(|r| r.first_low_mp_ticks).sum::<u64>() as f64 / alive;
            let pots = rs.iter().map(|r| r.potions).sum::<u32>() as f64 / rs.len() as f64;
            let mut killers: BTreeMap<String, u32> = BTreeMap::new();
            for r in &rs {
                for (a, n) in &r.kill_attack {
                    *killers.entry(a.clone()).or_default() += n;
                }
            }
            let mut kv: Vec<(String, u32)> = killers.into_iter().collect();
            kv.sort_by(|a, b| b.1.cmp(&a.1));
            let top = kv.iter().take(3).map(|(a, n)| format!("{a} x{n}")).collect::<Vec<_>>().join("; ");
            println!("| {} | {} | {}/{} | {:.2} | {:.0} | {:.0} | {:.0}% | {:.0}% | {:.0}% | {:.1} | {} |", kits[ki].label, dungeons[di], cleared, rs.len(), deaths, dealt, taken, quick, form, low, pots, if top.is_empty() { "-".into() } else { top.clone() });
            rows.push(format!("{},{},{},{},{:.2},{:.0},{:.0},{:.1},{:.1},{:.1},{:.1},{}", q(&kits[ki].label), dungeons[di], cleared, rs.len(), deaths, dealt, taken, quick, form, low, pots, q(&top)));
        }
    }
    println!("\n| Variant | One dummy DPS, ability on | Ability off (weapon only) |\n|---|---:|---:|");
    for ki in 0..kits.len() {
        println!("| {} | {:.0} | {:.0} |", kits[ki].label, dps[ki * 2], dps[ki * 2 + 1]);
        rows.push(format!("{},dummy,,,,{:.0},{:.0},,,,,", q(&kits[ki].label), dps[ki * 2], dps[ki * 2 + 1]));
    }
    write_csv("dr12_druid_diag.csv", "variant,dungeon,cleared,runs,deaths_per_run,dealt_per_min,taken_per_min,point_blank_pct,form_uptime_pct,short_of_mana_pct,potions_per_run,top_killing_blows", &rows);
    println!("{:.0} s", t0.elapsed().as_secs_f64());
}

/// DR-12 (REV-085): why groups of one melee build lose damage as they grow (four dagger Rogues
/// clear Convergence 1/10 against 9/10 alone). Rogue damage (dagger), Samurai damage
/// (Greatsword) and Wizard damage (ranged reference) as 1, 2 and 4 of the same build in
/// Crownless Keep and Convergence, 6 worlds each: damage a member a minute, the share of the
/// members' alive time spent firing, the share of damage taken point-blank, and the route
/// controller's time fighting, falling back and between fights.
#[test]
#[ignore]
fn dr12_melee_spacing() {
    let t0 = std::time::Instant::now();
    let (content, _, _) = inv_content();
    let all = all_builds(&content);
    let pick = |c: u8, l: &str| all.iter().find(|k| k.class == c && k.label.starts_with(l)).unwrap().clone();
    // Rogue damage casts Vanish (style 0); the same build with Ambush (style 1) separates
    // Vanish from being melee.
    let mut ambush = pick(ROGUE, "damage").style(1);
    ambush.label = "damage with Ambush: T10, attack ring".into();
    let kits = vec![pick(ROGUE, "damage"), ambush, pick(SAMURAI, "damage"), pick(WIZARD, "damage")];
    let dungeons = ["crownless-keep", "convergence"];
    let sizes = [1usize, 2, 4];
    let mut jobs = Vec::new();
    for ki in 0..kits.len() {
        for &n in &sizes {
            for di in 0..dungeons.len() {
                for salt in 0..6u64 {
                    jobs.push((ki, n, di, salt));
                }
            }
        }
    }
    let res = par(jobs.len(), |j| {
        let (ki, n, di, salt) = jobs[j];
        let party: Vec<Kit> = (0..n).map(|_| kits[ki].clone()).collect();
        let classes: Vec<u8> = party.iter().map(|k| k.class).collect();
        enc_run_full(&content, dungeons[di], &classes, MAX_LEVEL, item::MAX_TIER, salt, Some(HUMANLIKE), None, 900, true, &[], &[], &party)
    });
    println!("\n| Build | Dungeon | Party | Cleared | Median s | Dealt a member a minute | Firing (share of alive time) | Point-blank share taken | Fighting | Falling back | Between fights |\n|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|");
    let mut rows = Vec::new();
    for ki in 0..kits.len() {
        for di in 0..dungeons.len() {
            for &n in &sizes {
                let rs: Vec<&EncRun> = jobs.iter().zip(&res).filter(|(j, _)| j.0 == ki && j.1 == n && j.2 == di).map(|(_, r)| r).collect();
                let mut cs: Vec<u32> = rs.iter().filter(|r| r.cleared).map(|r| r.secs).collect();
                cs.sort();
                let secs: u32 = rs.iter().map(|r| r.secs.max(1)).sum();
                let dealt = rs.iter().map(|r| r.member_dealt.iter().sum::<i64>()).sum::<i64>() as f64 * 60.0 / secs as f64 / n as f64;
                let fire = 100.0 * rs.iter().map(|r| r.member_fire.iter().sum::<u64>()).sum::<u64>() as f64 / rs.iter().map(|r| r.member_alive.iter().sum::<u64>()).sum::<u64>().max(1) as f64;
                let quick = 100.0 * rs.iter().map(|r| r.quick).sum::<i64>() as f64 / rs.iter().map(|r| r.total).sum::<i64>().max(1) as f64;
                let all_t = rs.iter().map(|r| r.route_fight + r.route_between).sum::<u64>().max(1) as f64;
                let fight = 100.0 * rs.iter().map(|r| r.route_fight).sum::<u64>() as f64 / all_t;
                let back = 100.0 * rs.iter().map(|r| r.route_retreat).sum::<u64>() as f64 / all_t;
                let between = 100.0 * rs.iter().map(|r| r.route_between).sum::<u64>() as f64 / all_t;
                let label = format!("{} {}", class(kits[ki].class).name, kits[ki].label.split(':').next().unwrap());
                println!("| {} | {} | {} | {}/{} | {} | {:.0} | {:.0}% | {:.0}% | {:.0}% | {:.0}% | {:.0}% |", label, dungeons[di], n, cs.len(), rs.len(), cs.get(cs.len() / 2).copied().unwrap_or(0), dealt, fire, quick, fight, back, between);
                rows.push(format!("{},{},{},{},{},{},{:.0},{:.1},{:.1},{:.1},{:.1},{:.1}", q(&label), dungeons[di], n, cs.len(), rs.len(), cs.get(cs.len() / 2).copied().unwrap_or(0), dealt, fire, quick, fight, back, between));
            }
        }
    }
    write_csv("dr12_melee_spacing.csv", "build,dungeon,party,cleared,runs,median_s,dealt_per_member_per_min,firing_pct,point_blank_pct,fighting_pct,falling_back_pct,between_pct", &rows);
    println!("{:.0} s", t0.elapsed().as_secs_f64());
}

/// DR-12, Vanish regen candidate (reviewer, 2026-12-17 19:05 UTC): invisibility users with the route controller holding its fight
/// through a Vanish, with `--regen-after-hurt` off (live) and on. Rogue damage (Vanish), Rogue
/// shadow (Vanish), Witch decoy (Mirror Step, unseen) and Witch flyer (Flight, no
/// invisibility: control), alone, as four of the build, and with Knight, Priest and Archer, in
/// Crownless Keep and Convergence, 6 worlds each. Writes `dr12_vanish.csv`.
#[test]
#[ignore]
fn dr12_vanish() {
    let t0 = std::time::Instant::now();
    let (content, _, _) = inv_content();
    let all = all_builds(&content);
    let pick = |c: u8, l: &str| all.iter().find(|k| k.class == c && k.label.starts_with(l)).unwrap().clone();
    let kits = vec![pick(ROGUE, "damage"), pick(ROGUE, "shadow"), pick(WITCH, "decoy"), pick(WITCH, "flyer")];
    let dungeons = ["crownless-keep", "convergence"];
    let mates: Vec<Kit> = [KNIGHT, PRIEST_CLASS, ARCHER].iter().map(|&c| Kit::tiered(c, item::MAX_TIER, false)).collect();
    // party: 0 alone, 1 four of it, 2 with the three mates
    let mut jobs = Vec::new();
    for ki in 0..kits.len() {
        for on in 0..2i32 {
            for p in 0..3usize {
                for di in 0..dungeons.len() {
                    for salt in 0..6u64 {
                        jobs.push((ki, on, p, di, salt));
                    }
                }
            }
        }
    }
    let res = par(jobs.len(), |j| {
        let (ki, on, p, di, salt) = jobs[j];
        let party: Vec<Kit> = match p {
            0 => vec![kits[ki].clone()],
            1 => (0..4).map(|_| kits[ki].clone()).collect(),
            _ => mates.iter().cloned().chain(std::iter::once(kits[ki].clone())).collect(),
        };
        let classes: Vec<u8> = party.iter().map(|k| k.class).collect();
        enc_run_full(&content, dungeons[di], &classes, MAX_LEVEL, item::MAX_TIER, salt, Some(HUMANLIKE), None, 900, true, &[], &[(REGEN_FLAG, on)], &party)
    });
    let pname = ["alone", "four of it", "with Knight, Priest, Archer"];
    println!("\n| Build | Party | Switch | Cleared /12 | Median s | Party damage a minute | Firing share | Falling back |\n|---|---|---|---|---:|---:|---:|---:|");
    let mut rows = Vec::new();
    for ki in 0..kits.len() {
        for p in 0..3 {
            for on in 0..2 {
                let rs: Vec<&EncRun> = jobs.iter().zip(&res).filter(|(j, _)| j.0 == ki && j.1 == on && j.2 == p).map(|(_, r)| r).collect();
                let mut cs: Vec<u32> = rs.iter().filter(|r| r.cleared).map(|r| r.secs).collect();
                cs.sort();
                let secs: u32 = rs.iter().map(|r| r.secs.max(1)).sum();
                let dealt = rs.iter().map(|r| r.member_dealt.iter().sum::<i64>()).sum::<i64>() as f64 * 60.0 / secs as f64;
                let fire = 100.0 * rs.iter().map(|r| r.member_fire.iter().sum::<u64>()).sum::<u64>() as f64 / rs.iter().map(|r| r.member_alive.iter().sum::<u64>()).sum::<u64>().max(1) as f64;
                let all_t = rs.iter().map(|r| r.route_fight + r.route_between).sum::<u64>().max(1) as f64;
                let back = 100.0 * rs.iter().map(|r| r.route_retreat).sum::<u64>() as f64 / all_t;
                let sw = if on == 1 { "--regen-after-hurt" } else { "off (live)" };
                let label = format!("{} {}", class(kits[ki].class).name, kits[ki].label.split(':').next().unwrap());
                println!("| {} | {} | {} | {}/{} | {} | {:.0} | {:.0}% | {:.0}% |", label, pname[p], sw, cs.len(), rs.len(), cs.get(cs.len() / 2).copied().unwrap_or(0), dealt, fire, back);
                rows.push(format!("{},{},{},{},{},{},{:.0},{:.1},{:.1}", q(&label), q(pname[p]), sw, cs.len(), rs.len(), cs.get(cs.len() / 2).copied().unwrap_or(0), dealt, fire, back));
            }
        }
    }
    write_csv("dr12_vanish.csv", "build,party,switch,cleared,runs,median_s,party_damage_per_min,firing_pct,falling_back_pct", &rows);
    println!("{:.0} s", t0.elapsed().as_secs_f64());
}
