//! Phase 4: the enemy and boss toolkit. Every encounter here is made of data alone (an
//! enemy row's phases), on the shipped pack: shields and stagger, survival phases, adds that
//! guard, hazards, enrage, the new ways of moving and aiming, and bullet budgets.

use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::monster::*;
use lw_kernel::status;
use lw_kernel::world::{Kind, World};
use std::sync::Arc;

struct Fight {
    w: World,
    id: u32,
    m: usize,
}

/// One player in the open realm and one enemy `back` tiles north of them, built from the
/// Mangler's row by `edit`. The player is kept alive unless `mortal`.
fn fight(back: i32, edit: impl FnOnce(&mut MonsterDef, &Content)) -> Fight {
    let mut content = Content::shipped();
    let kind = content.monsters.iter().position(|m| m.id == "the-bruiser").unwrap();
    let mut def = content.monsters[kind].clone();
    def.phases.truncate(1);
    def.phases[0].attacks.clear();
    def.phases[0].movement = Move::Still;
    edit(&mut def, &content);
    content.monsters[kind] = def;
    content.link().unwrap();
    let mut w = World::new(WorldConfig::for_seats(5, 16), Arc::new(content));
    w.sites.clear();
    let id = w.add_character(Kind::Visitor, 1, 1);
    w.set_online(id, true);
    w.chars[id as usize].pos = w.terrain.realm();
    let at = V2::new(w.terrain.realm().x, w.terrain.realm().y - tiles(back));
    let m = w.spawn_monster(kind as u8, 3, at) as usize;
    let mut f = Fight { w, id, m };
    f.run(15);
    assert_eq!(f.w.monsters[m].target, id, "it noticed the player");
    f
}

impl Fight {
    fn run(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.w.step();
            let c = &mut self.w.chars[self.id as usize];
            c.hp = c.max_hp();
        }
    }
    fn mon(&self) -> &lw_kernel::world::Monster {
        &self.w.monsters[self.m]
    }
    fn max(&self) -> i32 {
        self.mon().max_hp(&self.w.content)
    }
    fn state(&self) -> u8 {
        self.mon().state(&self.w.content, self.w.tick)
    }
    fn dist(&self) -> i32 {
        ((self.mon().pos.dist2(self.w.chars[self.id as usize].pos) as f64).sqrt() / ONE as f64 * 10.0) as i32
    }
    /// The hardest hostile volley fired over `ticks`.
    fn peak_dmg(&mut self, ticks: u32) -> i32 {
        let mut peak = 0;
        for _ in 0..ticks {
            self.run(1);
            peak = peak.max(self.w.volleys.iter().filter(|v| v.hostile && v.start + 1 >= self.w.tick).map(|v| v.dmg).max().unwrap_or(0));
        }
        peak
    }
    fn adds(&self) -> Vec<u32> {
        (0..self.w.monsters.len() as u32).filter(|&i| self.w.monsters[i as usize].master == self.m as u32 && self.w.monsters[i as usize].respawn_at == 0).collect()
    }
    fn hazards(&self) -> usize {
        self.w.devices.iter().filter(|d| d.live && d.foe == self.m as u32).count()
    }
}

#[test]
fn a_shield_broken_in_time_staggers_and_one_left_standing_heals() {
    let shield = Shield { hp_pct: 20, secs_x10: 50, stagger_x10: 40, heal_pct: 30 };
    let mut f = fight(5, |d, _| d.phases[0].shield = Some(shield));
    let max = f.max();
    assert_eq!((f.mon().shield, f.state()), (max / 5, 1), "the phase opens with a shield of a fifth of its health");
    // Half the shield: no health lost. The rest: broken, staggered, and hits land again.
    f.w.strike(f.m as u32, f.id, max / 10 + 20);
    assert!(f.mon().hp == max && f.mon().shield > 0);
    f.w.strike(f.m as u32, f.id, max / 5);
    let lost = max - f.mon().hp;
    assert!(f.mon().shield == 0 && f.state() == 4 && status::has(status::mask(&f.mon().status), status::EXPOSED));
    let stagger = f.mon().stun_until - f.w.tick;
    f.w.strike(f.m as u32, f.id, 1000);
    println!("shield: {} absorbed, {lost} spilled past it, staggered {stagger} ticks, the next 1000 hit took {} (Exposed)", max / 5, max - lost - f.mon().hp);
    assert!(stagger >= 115 && max - lost - f.mon().hp >= 1000);

    // Left alone, the shield runs out and the enemy heals 30%.
    let mut f = fight(5, |d, _| d.phases[0].shield = Some(shield));
    let half = f.max() / 2;
    f.w.monsters[f.m].hp = half;
    f.run(160);
    println!("shield kept 5 s: healed from {half} to {} of {}", f.mon().hp, f.max());
    assert!(f.mon().shield == 0 && f.mon().hp == half + f.max() * 30 / 100 && f.state() == 0);
}

#[test]
fn a_survival_phase_and_adds_that_guard() {
    let mut f = fight(5, |d, c| {
        let add = c.monsters.iter().position(|m| !m.boss && m.phases.iter().all(|p| p.adds.is_none())).unwrap() as u8;
        let mut second = d.phases[0].clone();
        (second.below_pct, second.guard_x10) = (50, 30);
        second.adds = Some(Adds { kind: add, count: 3, radius_x10: 30, guarded: true });
        d.phases.push(second);
    });
    let max = f.max();
    f.w.strike(f.m as u32, f.id, max * 6 / 10);
    let hp = f.mon().hp;
    f.run(2);
    assert_eq!((f.mon().phase, f.state(), f.adds().len()), (1, 2, 3), "second phase: untouchable, three adds out");
    // Three seconds of survival, then still guarded while an add lives.
    for _ in 0..4 {
        f.run(30);
        f.w.strike(f.m as u32, f.id, 500);
    }
    assert_eq!((f.mon().hp, f.state()), (hp, 2), "four seconds on: the adds still guard it");
    let adds = f.adds();
    for (n, &a) in adds.iter().enumerate() {
        f.w.strike(a, f.id, 1_000_000);
        f.run(8);
        f.w.strike(f.m as u32, f.id, 500);
        assert_eq!(f.mon().hp < hp, n == 2, "only the last add's fall opens it");
    }
    println!("adds: 3 called at 50%, untouchable for 3 s and while any lived; after the last fell a 500 hit took {}", hp - f.mon().hp);

    // Adds do not outlive the one that called them.
    let mut f = fight(5, |d, c| {
        let add = c.monsters.iter().position(|m| !m.boss && m.phases.iter().all(|p| p.adds.is_none())).unwrap() as u8;
        d.phases[0].adds = Some(Adds { kind: add, count: 4, radius_x10: 30, guarded: false });
    });
    assert_eq!(f.adds().len(), 4);
    f.w.strike(f.m as u32, f.id, 100_000_000);
    f.run(2);
    assert!(f.mon().respawn_at != 0 && f.adds().is_empty());
}

#[test]
fn enrage_and_the_new_ways_of_moving() {
    let mut f = fight(5, |d, c| {
        d.enrage = Some(Enrage { secs: 5, dmg_pct: 200, speed_pct: 150 });
        d.phases[0].attacks.push(Attack { period: 30, ..Attack::new(c.shots.iter().position(|s| s.id == "claw").unwrap() as u8) });
    });
    let calm = f.peak_dmg(60);
    assert_eq!(f.state(), 0);
    f.run(90);
    let angry = f.peak_dmg(60);
    println!("enrage after 5 s: a volley's damage {calm} -> {angry}");
    assert!(angry == calm * 2 && f.state() == 3);

    let mut f = fight(3, |d, _| d.phases[0].movement = Move::Flee(8));
    let near = f.dist();
    f.run(240);
    println!("flee: from {near} to {} tenths of a tile in 8 s (keeps 8 tiles)", f.dist());
    assert!(f.dist() >= 75);

    let mut f = fight(7, |d, _| d.phases[0].movement = Move::Charge(6));
    f.run(40);
    let held = f.dist();
    let mut closest = held;
    for _ in 0..60 {
        f.run(1);
        closest = closest.min(f.dist());
    }
    println!("charge: holds at {held} tenths of a tile, then rushes to {closest}");
    assert!(held >= 55 && closest <= 30);

    let mut f = fight(9, |d, _| d.phases[0].movement = Move::Blink(4));
    let start = f.mon().pos;
    f.run(100);
    println!("blink: from 9 tiles to {} tenths of a tile from its target", f.dist());
    assert!(f.mon().pos != start && (35..=45).contains(&f.dist()));
}

#[test]
fn hazards_work_against_players_and_go_with_their_monster() {
    let mut f = fight(5, |d, c| {
        let pool = c.device_id("fire-pool").unwrap();
        d.phases[0].hazard = Some(Hazard { device: pool, count: 2, radius_x10: 30, period: 60, on_target: true, dmg_pct: 100 });
    });
    assert_eq!(f.hazards(), 2, "placed when the phase opens");
    // Standing in it hurts; nothing of the player's is involved.
    let full = f.w.chars[f.id as usize].max_hp();
    f.w.chars[f.id as usize].status = [0; status::COUNT];
    for _ in 0..40 {
        f.w.step();
    }
    let lost = full - f.w.chars[f.id as usize].hp;
    f.run(150);
    println!("hazard: 2 fire pools on the player took {lost} of {full} in 1.3 s; {} out after 6 s (the row allows 6)", f.hazards());
    assert!(lost > 0 && f.hazards() == 6);
    f.w.strike(f.m as u32, f.id, 100_000_000);
    f.run(2);
    assert_eq!(f.hazards(), 0, "gone with the monster");

    // A turret of the enemy's shoots the player; a shrine heals the enemy.
    let mut f = fight(5, |d, c| d.phases[0].hazard = Some(Hazard { device: c.device_id("sentinel-eye").unwrap(), count: 1, radius_x10: 20, period: 0, on_target: false, dmg_pct: 100 }));
    let shot = f.peak_dmg(60);
    println!("enemy turret: its shots at the player are worth {shot}");
    assert!(shot > 0 && f.hazards() == 1);
    let mut f = fight(5, |d, c| d.phases[0].hazard = Some(Hazard { device: c.device_id("mending-shrine").unwrap(), count: 1, radius_x10: 0, period: 0, on_target: false, dmg_pct: 100 }));
    let max = f.max();
    f.w.strike(f.m as u32, f.id, max / 2);
    let low = f.mon().hp;
    f.run(70);
    println!("shrine: the enemy healed {} in 2 s", f.mon().hp - low);
    assert!(f.mon().hp > low);
}

#[test]
fn fixed_and_random_aim_and_bullet_budgets() {
    let mut f = fight(5, |d, c| {
        let claw = c.shots.iter().position(|s| s.id == "claw").unwrap() as u8;
        d.phases[0].attacks.push(Attack { period: 10, aim: Aim::Fixed(900), ..Attack::new(claw) });
    });
    f.run(30);
    assert!(f.w.volleys.iter().filter(|v| v.hostile).all(|v| v.base == deg_x10(900)));
    let mut f = fight(5, |d, c| {
        let claw = c.shots.iter().position(|s| s.id == "claw").unwrap() as u8;
        d.phases[0].attacks.push(Attack { period: 3, aim: Aim::Random(600), ..Attack::new(claw) });
    });
    let aim = f.mon().pos.angle_to(f.w.chars[f.id as usize].pos);
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..90 {
        f.run(1);
        seen.extend(f.w.volleys.iter().filter(|v| v.hostile).map(|v| v.base.wrapping_sub(aim) as i16));
    }
    let arc = deg_x10(300) as i16;
    println!("random aim: {} different directions in 3 s, all within 30 degrees of the target", seen.len());
    assert!(seen.len() > 10 && seen.iter().all(|&d| d.abs() <= arc + 8));

    // The budget: the pack's own count of an enemy's bullets in the air, checked on load.
    let content = Content::shipped();
    let mut peaks: Vec<(u32, &str)> = content.monsters.iter().map(|m| (m.peak_bullets(|s| content.shot(s).life), m.id.as_str())).collect();
    peaks.sort();
    peaks.reverse();
    println!("bullet budgets: the heaviest shipped enemies are {:?}", &peaks[..5]);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let read = |n: usize| std::fs::read_to_string(dir.join(lw_kernel::content::FILE_NAMES[n])).unwrap();
    let tight = lw_kernel::content::Files { shots: read(0), enemies: read(1).replacen("\"id\": \"the-bruiser\",", "\"id\": \"the-bruiser\", \"bullet_budget\": 2,", 1), skins: read(2), world: read(3) };
    let err = Content::parse(&tight).err().expect("a budget of 2 is refused");
    println!("bullet budgets: {err}");
    assert!(err.contains("bullet_budget"));
}

/// The vertical slice's first dungeon, opened and looked over: its own enemies, a miniboss
/// on the way, the boss in its hall, and every one of them inside its bullet budget.
#[test]
fn quarantine_sector_opens_with_its_cast() {
    let content = Arc::new(Content::shipped());
    let kind = content.dungeons.iter().position(|d| d.id == "quarantine-sector").unwrap() as u8;
    let d = content.dungeon(kind);
    let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
    let at = w.terrain.realm();
    assert!(w.open_instance(kind, at, 600, 0));
    let inst = w.instances.iter().find(|i| i.open && i.dungeon == kind).copied().unwrap();
    let cast = &w.monsters[inst.first as usize..(inst.first + inst.count) as usize];
    let count = |id: &str| cast.iter().filter(|m| content.monster(m.kind).id == id).count();
    let names = ["infected-survivor", "infected-runner", "bloated-infected", "infected-soldier", "the-carrier", "patient-zero"];
    let counts: Vec<usize> = names.iter().map(|n| count(n)).collect();
    println!("quarantine sector (tier {}): {:?}", d.tier, names.iter().zip(&counts).collect::<Vec<_>>());
    assert!(counts[..4].iter().all(|&n| n > 0) && counts[4] == 1 && counts[5] == 1 && counts.iter().sum::<usize>() == cast.len());
    for n in names {
        let m = content.monsters.iter().find(|m| m.id == n).unwrap();
        println!("  {n}: up to {} bullets in the air (budget {})", m.peak_bullets(|s| content.shot(s).life), m.budget);
    }
}

/// Patient Zero from the shipped pack, fought to the end by a player who cannot be hurt and
/// hits for a steady 60 a tick: the phases come in order, each with what its row promises.
#[test]
fn patient_zero_plays_its_three_phases() {
    let content = Arc::new(Content::shipped());
    let kind = content.monsters.iter().position(|m| m.id == "patient-zero").unwrap() as u8;
    let def = content.monster(kind);
    let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
    w.sites.clear();
    let id = w.add_character(Kind::Visitor, 1, 1);
    w.set_online(id, true);
    w.chars[id as usize].pos = w.terrain.realm();
    let m = w.spawn_monster(kind, 4, V2::new(w.terrain.realm().x, w.terrain.realm().y - tiles(5))) as usize;
    let max = w.monsters[m].max_hp(&content);
    let (mut seen, mut adds, mut pools, mut bullets, mut staggered, mut guarded, mut hurt) = (vec![0u32; 3], 0, 0, 0u32, false, 0u32, 0i32);
    let mut t = 0u32;
    while w.monsters[m].respawn_at == 0 && t < 30 * 240 {
        w.step();
        t += 1;
        // The player stands there and cannot be hurt: every hit is counted instead.
        let c = &mut w.chars[id as usize];
        c.status[status::INVINCIBLE as usize] = 30;
        hurt = c.hits_taken as i32;
        if t > 20 {
            w.strike(m as u32, id, 60);
        }
        let b = w.monsters[m];
        if b.respawn_at != 0 {
            break;
        }
        if seen[b.phase as usize] == 0 {
            seen[b.phase as usize] = t;
        }
        adds = adds.max(w.monsters.iter().filter(|a| a.master == m as u32 && a.respawn_at == 0).count());
        pools = pools.max(w.devices.iter().filter(|d| d.live && d.foe == m as u32).count());
        bullets = bullets.max(w.volleys.iter().filter(|v| v.hostile).map(|v| v.live.count_ones()).sum());
        staggered |= b.state(&content, w.tick) == 4;
        guarded += (b.state(&content, w.tick) == 2) as u32;
    }
    println!("patient zero (tier 4, {max} health): phases began at {:.1} s / {:.1} s / {:.1} s, dead at {:.1} s", seen[0] as f32 / 30.0, seen[1] as f32 / 30.0, seen[2] as f32 / 30.0, t as f32 / 30.0);
    println!("  most adds out {adds}, most pools {pools}, most hostile bullets in the air {bullets} (its own budget {}), untouchable {guarded} ticks, staggered {staggered}, hits on a player who never moved {hurt}", def.budget);
    assert!(w.monsters[m].respawn_at != 0 && seen[1] > seen[0] && seen[2] > seen[1]);
    assert!(adds == 4 && pools >= 3 && staggered && (55..=70).contains(&guarded));
    w.step();
    w.step();
    assert!(w.monsters.iter().all(|a| a.master != m as u32 || a.respawn_at != 0), "its runners went with it");
    assert_eq!(w.devices.iter().filter(|d| d.live && d.foe == m as u32).count(), 0);
}
