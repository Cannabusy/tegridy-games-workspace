//! Phase 4: the enemy and boss toolkit. Every encounter here is made of data alone (an
//! enemy row's phases), on the shipped pack: shields and stagger, survival phases, adds that
//! guard, hazards, enrage, the new ways of moving and aiming, and bullet budgets.

use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::monster::*;
use lw_kernel::status;
use lw_kernel::world::{Kind, World};
use lw_kernel::terrain;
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
    let m = w.spawn_monster(kind as u16, 3, at) as usize;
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
        let add = c.monsters.iter().position(|m| !m.boss && m.phases.iter().all(|p| p.adds.is_none())).unwrap() as u16;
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
        let add = c.monsters.iter().position(|m| !m.boss && m.phases.iter().all(|p| p.adds.is_none())).unwrap() as u16;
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
        d.phases[0].attacks.push(Attack { period: 30, ..Attack::new(c.shots.iter().position(|s| s.id == "claw").unwrap() as u16) });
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
        let claw = c.shots.iter().position(|s| s.id == "claw").unwrap() as u16;
        d.phases[0].attacks.push(Attack { period: 10, aim: Aim::Fixed(900), ..Attack::new(claw) });
    });
    f.run(30);
    assert!(f.w.volleys.iter().filter(|v| v.hostile).all(|v| v.base == deg_x10(900)));
    let mut f = fight(5, |d, c| {
        let claw = c.shots.iter().position(|s| s.id == "claw").unwrap() as u16;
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
    let tight = lw_kernel::content::Files { items: String::new(), shots: read(0), enemies: read(1).replacen("\"id\": \"the-bruiser\",", "\"id\": \"the-bruiser\", \"bullet_budget\": 2,", 1), skins: read(2), world: read(3), layouts: Vec::new() };
    let err = Content::parse(&tight).err().expect("a budget of 2 is refused");
    println!("bullet budgets: {err}");
    assert!(err.contains("bullet_budget"));
}

/// What a scripted fight with a shipped boss showed.
struct Run {
    max: i32,
    /// The second each phase began.
    began: Vec<f32>,
    dead_at: f32,
    adds: usize,
    pools: usize,
    bullets: u32,
    untouchable: u32,
    staggered: bool,
    hits: u32,
    cleaned_up: bool,
}

/// A shipped boss at `danger`, fought to the end by a player who cannot be hurt and never
/// moves, hitting for `dmg` a tick: its guarding adds first, then the boss.
fn run_boss(id: &str, danger: u8, dmg: i32) -> Run {
    let content = Arc::new(Content::shipped());
    let kind = content.monsters.iter().position(|m| m.id == id).unwrap() as u16;
    let def = content.monster(kind);
    let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
    w.sites.clear();
    let id = w.add_character(Kind::Visitor, 1, 1);
    w.set_online(id, true);
    w.chars[id as usize].pos = w.terrain.realm();
    let m = w.spawn_monster(kind, danger.min(10), V2::new(w.terrain.realm().x, w.terrain.realm().y - tiles(5))) as usize;
    w.monsters[m].danger = danger;
    let max = w.monsters[m].max_hp(&content);
    w.monsters[m].hp = max;
    let mut r = Run { max, began: vec![-1.0; def.phases.len()], dead_at: 0.0, adds: 0, pools: 0, bullets: 0, untouchable: 0, staggered: false, hits: 0, cleaned_up: false };
    let mut t = 0u32;
    while w.monsters[m].respawn_at == 0 && t < 30 * 600 {
        w.step();
        t += 1;
        let c = &mut w.chars[id as usize];
        c.status[status::INVINCIBLE as usize] = 30;
        r.hits = c.hits_taken as u32;
        let b = w.monsters[m];
        let state = b.state(&content, w.tick);
        let adds: Vec<u32> = (0..w.monsters.len() as u32).filter(|&a| w.monsters[a as usize].master == m as u32 && w.monsters[a as usize].respawn_at == 0).collect();
        if t > 20 {
            // What guards it falls first.
            match adds.first().filter(|_| state == 2) {
                Some(&a) => w.strike(a, id, dmg),
                None => w.strike(m as u32, id, dmg),
            }
        }
        if w.monsters[m].respawn_at != 0 {
            break;
        }
        if r.began[b.phase as usize] < 0.0 {
            r.began[b.phase as usize] = t as f32 / 30.0;
        }
        r.adds = r.adds.max(adds.len());
        r.pools = r.pools.max(w.devices.iter().filter(|d| d.live && d.foe == m as u32).count());
        r.bullets = r.bullets.max(w.volleys.iter().filter(|v| v.hostile).map(|v| v.live.count_ones()).sum());
        r.staggered |= state == 4;
        r.untouchable += (state == 2) as u32;
    }
    r.dead_at = t as f32 / 30.0;
    w.step();
    w.step();
    r.cleaned_up = w.monsters[m].respawn_at != 0 && w.monsters.iter().all(|a| a.master != m as u32 || a.respawn_at != 0) && w.devices.iter().all(|d| !d.live || d.foe != m as u32);
    println!("{} (danger {danger}, {max} health, {dmg} a tick): phases began at {:?} s, dead at {:.1} s", def.name, r.began.iter().map(|b| (b * 10.0).round() / 10.0).collect::<Vec<_>>(), r.dead_at);
    println!("  most adds out {}, most hazards {}, most hostile bullets in the air {} (schedule peak {}, budget {}), untouchable {} ticks, staggered {}, hits on a player who never moved {}", r.adds, r.pools, r.bullets, def.peak_bullets(|s| content.shot(s).life), def.budget, r.untouchable, r.staggered, r.hits);
    r
}

fn in_order(r: &Run) -> bool {
    r.cleaned_up && r.began[0] >= 0.0 && r.began.windows(2).all(|w| w[1] > w[0])
}

/// The three slice bosses from the shipped pack, each through all of its phases.
#[test]
fn the_slice_bosses_play_their_phases() {
    let r = run_boss("patient-zero", 4, 60);
    assert!(in_order(&r) && r.adds == 4 && r.pools >= 3 && r.untouchable == 0);
    // The Astronomer hides behind three anchors; the fight goes on once they fall.
    let r = run_boss("the-last-astronomer", 12, 150);
    assert!(in_order(&r) && r.adds == 3 && r.untouchable > 30 && r.bullets <= 320);
    // The Architect: four anchors, twenty seconds nobody can shorten, an arena that fills.
    let r = run_boss("the-architect", 20, 300);
    assert!(in_order(&r) && r.began.len() == 5 && r.adds == 4 && r.untouchable >= 600 && r.pools >= 2 && r.bullets <= 420);
}

/// The slice's dungeons, opened and looked over: their own enemies, a miniboss on the way,
/// the boss in its hall, at the danger the row gives.
#[test]
fn the_slice_dungeons_open_with_their_casts() {
    let content = Arc::new(Content::shipped());
    for (id, names) in [
        ("quarantine-sector", ["infected-survivor", "infected-runner", "bloated-infected", "infected-soldier", "the-carrier", "patient-zero"]),
        ("dead-observatory", ["astral-wraith", "orbiting-eye", "starborn-construct", "void-scholar", "the-stargazer", "the-last-astronomer"]),
        ("convergence", ["rift-guardian", "convergent-entity", "world-fragment", "architects-hand", "the-arbiter", "the-architect"]),
        ("primordial-grove", ["dire-wolf", "thornbeast", "wild-guardian", "sky-predator", "the-ancient-stag", "the-first-beast"]),
        ("crownless-keep", ["fallen-knight", "royal-archer", "grave-mage", "executioner", "the-usurper", "the-fallen-king"]),
        ("titans-breach", ["orc-skullcrusher", "hobgoblin-brute", "goblin-quillshot", "orc-bonecaller", "gharak-the-riftborn", "korrgath"]),
        ("dread-court", ["demon-spawn", "infernal-knight", "abyssal-shade", "hellbeast", "herald-of-ash", "dread-sovereign-enthroned"]),
        ("prime-foundry", ["foundry-sentinel", "spark-wisp", "bloodrock-golem", "renegade-hammer", "the-overseer", "golem-prime-forge"]),
        ("rimefathers-hall", ["zombie-frostbitten", "rimeclaw-bear", "frostbite-hound", "snowpelt-tiger", "hoarfang", "rimefather-enthroned"]),
        ("the-broken-vow", ["kindled-imp", "crimson-votary", "vowbanner-imp", "heartthorn-fiend", "caddric-oathsworn", "vaela-unwed"]),
        ("the-everspring", ["snapjaw-bloom", "bulbspitter", "thornmaw", "rootbound-golem", "bramblewarden", "thornmother-everspring"]),
        ("the-last-noon", ["noon-raptor", "sunstalker", "spitfang", "sunhorn", "ashjaw", "solgarath-last-noon"]),
        ("the-hollow-fields", ["reaped-villager", "hollow-priest", "sown-dead", "harvest-yeoman", "thresh-reeve", "hollow-harvester-fields"]),
        ("deadmans-crossing", ["deadman-outlaw", "dead-gunslinger", "bounty-hunter", "spectral-deputy", "the-hangman", "marshal-graves"]),
        ("blacksite", ["blacksite-operative", "blacksite-suppressor", "demolition-unit", "assault-drone", "project-cerberus", "director-zero"]),
        ("broken-hour", ["temporal-echo", "clockwork-guard", "paradox-wraith", "time-fragment", "the-second-hand", "the-timekeeper"]),
        ("hollow-prison", ["bound-horror", "chain-warden", "prison-construct", "escaped-entity", "the-jailer", "the-gatekeeper"]),
        ("reflection", ["false-knight", "mirror-mage", "hollow-copy", "fractured-beast", "the-doppelganger", "the-false-one"]),
        ("uncreation", ["nullborn", "erased-soul", "void-stalker", "reality-fragment", "the-oblivion-herald", "the-unmaker"]),
        ("forgotten-hamlet", ["hollow-peasant", "lost-militia", "grave-hound", "hollow-archer", "the-constable", "the-hollow-bailiff"]),
        ("witchmire", ["mire-witch", "hexling", "rot-spider", "bog-familiar", "sister-rot", "mother-malice"]),
        ("bunker-17", ["bunker-rifleman", "bunker-grenadier", "heavy-infantry", "combat-drone", "captain-mercer", "commander-voss"]),
        ("crimson-monastery", ["fallen-disciple", "ronin", "shadow-archer", "temple-guardian", "the-head-disciple", "lord-akatsume"]),
    ] {
        let kind = content.dungeons.iter().position(|d| d.id == id).unwrap() as u8;
        let d = content.dungeon(kind);
        let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
        let at = w.terrain.realm();
        assert!(w.open_instance(kind, at, 600, 0));
        let inst = w.instances.iter().find(|i| i.open && i.dungeon == kind).copied().unwrap();
        let cast = &w.monsters[inst.first as usize..(inst.first + inst.count) as usize];
        let counts: Vec<usize> = names.iter().map(|n| cast.iter().filter(|m| content.monster(m.kind).id == *n).count()).collect();
        let boss = cast.last().unwrap();
        println!("{} (tier {}, danger {}): {:?}; boss health {}, a minion's {}, a boss bullet {} before Defence", d.name, d.tier, d.danger, names.iter().zip(&counts).collect::<Vec<_>>(), boss.max_hp(&content), cast[0].max_hp(&content), monster_dmg(boss.danger));
        assert!(counts[..4].iter().all(|&n| n > 0) && counts[4] == 1 && counts[5] == 1 && counts.iter().sum::<usize>() == cast.len());
        assert!(cast.iter().all(|m| m.danger == d.danger && m.tier == d.tier));
        for n in names {
            let m = content.monsters.iter().find(|m| m.id == n).unwrap();
            assert!(m.budget == 0 || m.peak_bullets(|s| content.shot(s).life) <= m.budget as u32);
        }
    }
}

/// A dungeon's objective: the boss is sealed until every control is set right, each by
/// standing at it with the interact key for its three seconds.
#[test]
fn quarantine_sector_boss_is_sealed_until_both_controls_are_restored() {
    use lw_kernel::world::Command;
    let content = Arc::new(Content::shipped());
    let kind = content.dungeons.iter().position(|d| d.id == "quarantine-sector").unwrap() as u8;
    let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
    let at = w.terrain.realm();
    assert!(w.open_instance(kind, at, 600, 0));
    let inst = w.instances.iter().find(|i| i.open && i.dungeon == kind).copied().unwrap();
    let boss = inst.first + inst.count - 1;
    let id = w.add_character(Kind::Visitor, 1, 1);
    w.set_online(id, true);
    let controls = |w: &World| w.devices.iter().filter(|d| d.live && d.foe == boss).map(|d| d.pos).collect::<Vec<_>>();
    assert_eq!(controls(&w).len(), 2);
    let full = w.monsters[boss as usize].hp;
    let mut restored = 0;
    while let Some(&spot) = controls(&w).first() {
        // Sealed: a hit does nothing.
        w.step();
        w.strike(boss, id, 5000);
        assert_eq!((w.monsters[boss as usize].hp, w.monsters[boss as usize].state(&content, w.tick)), (full, 2));
        // Walking off halfway through undoes the work; staying the three seconds does it.
        let c = &mut w.chars[id as usize];
        (c.pos, c.status) = (V2::new(spot.x + ONE, spot.y), [0; status::COUNT]);
        c.status[status::INVINCIBLE as usize] = 600;
        w.command(id, Command::Gather);
        for _ in 0..45 {
            w.step();
        }
        if restored == 0 {
            w.chars[id as usize].pos = V2::new(spot.x + tiles(6), spot.y);
            for _ in 0..60 {
                w.step();
            }
            assert_eq!(controls(&w).len(), 2, "left early: nothing restored");
            w.chars[id as usize].pos = V2::new(spot.x + ONE, spot.y);
            w.command(id, Command::Gather);
            for _ in 0..45 {
                w.step();
            }
        }
        for _ in 0..50 {
            w.step();
        }
        restored += 1;
        assert_eq!(controls(&w).len(), 2 - restored);
    }
    for _ in 0..5 {
        w.step();
    }
    w.strike(boss, id, 5000);
    println!("objective: 2 Containment Controls, 3 s each; Patient Zero sealed until both were restored, then a 5000 hit took {}", full - w.monsters[boss as usize].hp);
    assert!(w.monsters[boss as usize].hp < full);
}

/// DUNG-015 (Austin 2026-12-18): every dungeon with objectives keeps its boss hall shut by a
/// gate until they are all set right, so the boss cannot reach anyone before it can be hurt;
/// the objectives stand on the way in, never in the hall; and a dungeon without objectives
/// opens with its gate open. The Frozen Hearths of Rimefather's Hall were in its boss room.
#[test]
fn boss_halls_stay_gated_until_their_objectives_are_set_right() {
    let content = Arc::new(Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
    let at = w.terrain.realm();
    for (kind, d) in content.dungeons.iter().enumerate().filter(|(_, d)| !d.legendary) {
        if !w.open_instance(kind as u8, at, 600, 0) {
            continue;
        }
        let slot = w.portals.last().unwrap().pocket as usize;
        let inst = w.instances[slot];
        let boss = inst.first + inst.count - 1;
        let p = w.terrain.pockets[slot].clone();
        assert_eq!(p.gates.len(), 1, "{}: one hall gate", d.name);
        let (gx0, gy, gx1, _) = p.gates[0];
        let shut = w.terrain.gate_shut(slot, 0);
        assert_eq!(shut, d.objective.is_some(), "{}: gate shut exactly when it has objectives", d.name);
        if !shut {
            continue;
        }
        // Every tile across the gate's row is wall: no way round it into the hall.
        for x in p.corner.0..p.corner.0 + p.size.0 {
            assert!(terrain::blocked(w.terrain.tile(x, gy)), "{}: row {gy} open at {x} (gate {gx0}..{gx1})", d.name);
        }
        let controls: Vec<V2> = w.devices.iter().filter(|v| v.live && v.foe == boss).map(|v| v.pos).collect();
        assert!(!controls.is_empty());
        for c in &controls {
            assert!((c.y >> FX_SHIFT) > gy, "{}: an objective stands in the hall at {:?}", d.name, ((c.x >> FX_SHIFT) - p.corner.0, (c.y >> FX_SHIFT) - p.corner.1));
        }
        assert!((w.monsters[boss as usize].home.y >> FX_SHIFT) < gy, "{}: the boss is in its hall", d.name);
        // Objectives done (here: struck off), the gate opens on the next tick, and stays open.
        for v in w.devices.iter_mut().filter(|v| v.foe == boss) {
            v.live = false;
        }
        w.step();
        w.step();
        assert!(!w.terrain.gate_shut(slot, 0), "{}: gate still shut after its objectives", d.name);
        assert!(!terrain::blocked(w.terrain.tile((gx0 + gx1) / 2, gy)), "{}: gate tile", d.name);
        assert_eq!(w.hall_bits().get(slot / 8).map_or(0, |b| b >> (slot % 8) & 1), 0);
        println!("{}: hall gated by {} objective(s), opened once they were set right", d.name, controls.len());
    }
}

/// A telegraphed attack: its mark lies on the ground for the mark's life first, pointing
/// where the attack will go; the enemy stands still meanwhile; the attack keeps that aim
/// even if its target walks away; and it never fires without its mark.
#[test]
fn a_telegraphed_attack_shows_its_mark_first_and_keeps_its_aim() {
    let mut f = fight(6, |d, c| {
        let claw = c.shots.iter().position(|s| s.id == "claw").unwrap() as u16;
        d.phases[0].movement = Move::Chase(2);
        d.phases[0].attacks.push(Attack { period: 60, warn: c.device_id("warn-line").unwrap() + 1, ..Attack::new(claw) });
    });
    let line = f.w.content.device_id("warn-line").unwrap();
    let life = f.w.content.device(line).life as u32;
    let marks = |f: &Fight| f.w.devices.iter().filter(|d| d.live && d.kind == line).map(|d| (d.pos, d.heading)).collect::<Vec<_>>();
    let (mut shown_at, mut aim, mut stood, mut fired) = (0, 0, V2::new(0, 0), 0);
    for _ in 0..200 {
        f.run(1);
        let hostile = f.w.volleys.iter().filter(|v| v.hostile && v.start + 1 >= f.w.tick).map(|v| v.base).next();
        if shown_at == 0 {
            assert!(hostile.is_none(), "no attack before its mark");
            if let Some(&(pos, heading)) = marks(&f).first() {
                (shown_at, aim, stood) = (f.w.tick, heading, f.mon().pos);
                assert_eq!(pos, stood, "the mark lies where the enemy stands");
                assert_eq!(aim, stood.angle_to(f.w.chars[f.id as usize].pos), "and points at its target");
                // The target steps well aside: the attack must not follow.
                f.w.chars[f.id as usize].pos.x += tiles(5);
            }
        } else if let Some(base) = hostile {
            fired = f.w.tick;
            assert_eq!(base, aim, "fired where the mark pointed, not at where the target went");
            assert_eq!(f.mon().pos, stood, "it stood still while winding up");
            break;
        }
    }
    println!("telegraph: mark shown {} ticks ({:.1} s) before the attack; aim kept after the target moved 5 tiles", fired - shown_at, (fired - shown_at) as f32 / 30.0);
    assert!(shown_at > 0 && fired - shown_at == life);
    f.run(2);
    assert!(marks(&f).is_empty(), "the mark is gone once the attack has fired");
    let before = f.mon().pos;
    f.run(10);
    assert!(f.mon().pos != before, "and it moves again");
}

/// A hazard with a warning does nothing until its warning is over.
#[test]
fn a_delayed_hazard_warns_before_it_hurts() {
    let mut f = fight(5, |d, c| {
        d.phases[0].hazard = Some(Hazard { device: c.device_id("infection-pool").unwrap(), count: 1, radius_x10: 0, period: 0, on_target: true, dmg_pct: 100 });
    });
    // `fight` has run 15 ticks with the pool down; a fresh one is easier to time.
    let pool = f.w.content.device_id("infection-pool").unwrap();
    let delay = f.w.content.device(pool).delay as u32;
    assert!(delay >= 20, "the shipped pool gives at least two thirds of a second");
    let d = *f.w.devices.iter().find(|d| d.live && d.kind == pool).unwrap();
    let age = f.w.tick - d.born;
    let full = f.w.chars[f.id as usize].max_hp();
    let mut first_hurt = 0;
    for t in age..delay + 20 {
        f.w.chars[f.id as usize].pos = d.pos;
        f.w.step();
        if f.w.chars[f.id as usize].hp < full && first_hurt == 0 {
            first_hurt = t + 1;
        }
    }
    println!("delayed hazard: stood in an infection pool from tick {age}; first hurt at its tick {first_hurt} (warning {delay} ticks)");
    assert!(first_hurt > delay, "nothing before the warning is over");
}

/// Audit GPL-03 (2026-12-19): every ground hazard an enemy drops on its target waits before it
/// harms, as the infection pool does: the shipped rows each wait 30-45 ticks (a trap arms in
/// 30). Each is laid on a player who then stands in it; nothing harms them (health or a
/// status) before the row's warning is over. The bosses' scorch is `scorch-mark`, a copy of
/// the Incendiary's `scorch` that waits 30 ticks; the players' `scorch` is unchanged.
#[test]
fn every_hazard_dropped_on_a_target_warns_before_it_hurts() {
    use lw_kernel::report;
    let content = Content::shipped();
    let mut kinds: Vec<u16> = content.monsters.iter().flat_map(|m| m.phases.iter()).filter_map(|p| p.hazard).filter(|h| h.on_target).map(|h| h.device).collect();
    kinds.sort_unstable();
    kinds.dedup();
    assert!(kinds.len() >= 10, "the pack's targeted hazards: {kinds:?}");
    for (id, m) in [("golem-prime-forge", 1), ("solgarath-last-noon", 1)] {
        let k = content.monsters.iter().position(|x| x.id == id).unwrap();
        assert_eq!(content.devices[content.monsters[k].phases[m].hazard.unwrap().device as usize].id, "scorch-mark", "{id}");
    }
    assert_eq!(content.device(content.device_id("scorch").unwrap()).delay, 0, "the players' own scorch burns at once");
    let mut seen = Vec::new();
    for kind in kinds {
        let def = content.device(kind).clone();
        let warn = report::warning_ticks(&def) as u32;
        assert!(report::is_ground_hazard(&def) && warn >= 20, "{}: harms after {warn} ticks", def.id);
        let mut f = fight(5, |d, _| {
            d.phases[0].hazard = Some(Hazard { device: kind, count: 1, radius_x10: 0, period: 0, on_target: true, dmg_pct: 100 });
        });
        let d = *f.w.devices.iter().find(|d| d.live && d.kind == kind).unwrap();
        let age = f.w.tick - d.born;
        // A fresh start: whole, nothing on, standing in it.
        let c = &mut f.w.chars[f.id as usize];
        c.hp = c.max_hp();
        c.status = [0; status::COUNT];
        let (full, clean) = (c.hp, c.status);
        let mut first = 0;
        for t in age..warn + 40 {
            f.w.chars[f.id as usize].pos = d.pos;
            f.w.step();
            let c = &f.w.chars[f.id as usize];
            if first == 0 && (c.hp < full || c.status != clean) {
                first = t + 1;
            }
        }
        // A pulse harms whoever stands in it; a trap's burst flies outward and may miss the
        // one standing on it, so for a trap only "not early" is checked.
        assert!(first > 0 || def.pulse.is_none(), "{}: never harmed whoever stood in it", def.id);
        assert!(first == 0 || first > warn, "{}: harmed at its tick {first}, warning {warn}", def.id);
        seen.push(format!("{} {warn}/{first}", def.id));
    }
    println!("targeted hazards (warning ticks / first harm): {}", seen.join(", "));
}

/// Audit GPL-04/GPL-12 (2026-12-19): no boss row, in a dungeon or out of one, gives hard crowd
/// control (stun, paralysis, silence and the like: `report::HARD_CC`) without a mark first,
/// as Malgrath's paralysing cleave always did, or lays a ground hazard that harms without a
/// delay (GPL-03). Taking a mark or a delay off one is caught.
#[test]
fn every_boss_attack_with_hard_cc_is_telegraphed() {
    use lw_kernel::report;
    let content = Content::shipped();
    let mut bad = Vec::new();
    for (k, m) in content.monsters.iter().enumerate().filter(|(_, m)| m.boss) {
        for what in report::unwarned(&content, k as u16) {
            bad.push(format!("{}: {what}", m.id));
        }
    }
    assert!(bad.is_empty(), "boss attacks with no warning: {bad:#?}");
    let mut bare = content.clone();
    let k = bare.monsters.iter().position(|m| m.id == "malgrath").unwrap();
    bare.monsters[k].phases.iter_mut().flat_map(|p| p.attacks.iter_mut()).for_each(|a| a.warn = 0);
    assert_eq!(report::unwarned(&bare, k as u16), vec!["phase 4 attack 2: Paralyzed without a mark".to_string()]);
    // GPL-03: a boss hazard that harms the moment it lands (the players' own scorch) is caught too.
    let k = bare.monsters.iter().position(|m| m.id == "golem-prime-forge").unwrap();
    bare.monsters[k].phases[1].hazard.as_mut().unwrap().device = bare.device_id("scorch").unwrap();
    assert_eq!(report::unwarned(&bare, k as u16), vec!["phase 2 hazard scorch: harms with no delay".to_string()]);
}

/// Audit GPL-02 (2026-12-19): a mark's shape fits the volley it announces. A line is one shot
/// down the aim, never a fan whose shots part either side of it (the marked lane was the safe
/// one); a fan marked with a cone covers the four split great orbs that had a line.
#[test]
fn a_line_mark_announces_one_shot_and_split_orbs_get_a_cone() {
    use lw_kernel::device::{MARK_CONE, MARK_LINE};
    let content = Content::shipped();
    let mut bad = Vec::new();
    let mut wide = 0;
    for m in &content.monsters {
        for (p, a) in m.phases.iter().enumerate().flat_map(|(p, ph)| ph.attacks.iter().map(move |a| (p, a))) {
            let Some(mark) = (a.warn > 0).then(|| content.device(a.warn - 1).mark.unwrap()) else { continue };
            if mark.shape == MARK_LINE && a.count != 1 {
                bad.push(format!("{} phase {}: a line mark on {} shots", m.id, p + 1, a.count));
            }
            // A fan's whole spread (tenths of a degree) against the cone's arc (degrees).
            if mark.shape == MARK_CONE && a.count > 1 && a.spread_x10 > 0 && a.spread_x10 * (a.count as i32 - 1) > mark.width as i32 * 10 {
                wide += 1;
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
    for id in ["sir-mordrake", "drakhar", "tomb-king", "the-gatekeeper"] {
        let m = &content.monsters[content.monsters.iter().position(|m| m.id == id).unwrap()];
        let split: Vec<_> = m.phases.iter().flat_map(|p| p.attacks.iter()).filter(|a| a.count == 2 && a.spread_x10 >= 300 && a.warn > 0).collect();
        assert!(!split.is_empty() && split.iter().all(|a| {
            let mark = content.device(a.warn - 1).mark.unwrap();
            mark.shape == MARK_CONE && a.spread_x10 <= mark.width as i32 * 10
        }), "{id}: its two parting great orbs are marked with a cone that covers both");
    }
    println!("telegraph shapes: no line mark on a fan; {wide} cone marks narrower than their fan (outer shots outside the cone; follow-up)");
}

/// Audit GPL-08 (2026-12-19): the bosses no dungeon standard measured (dungeon elites, region
/// and lair bosses, world event and season bosses) telegraph like the dungeon bosses they share
/// attacks with: each shows at least one mark, and none fires a hard-hitting attack (150% of
/// the tier's damage or more, at most once a second) without one. Fast streams stay unmarked:
/// they are the bullet field. `docs/content-status.md` lists them ("Bosses outside dungeons").
#[test]
fn bosses_outside_dungeons_telegraph_their_heavy_attacks() {
    use lw_kernel::world::journeys::{EVENT_BOSSES, SEASON_BOSSES};
    let content = Content::shipped();
    let kind = |id: &str| content.monsters.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("{id}")) as u16;
    let mut rows: Vec<u16> = content.dungeons.iter().flat_map(|d| d.elites.iter().copied()).collect();
    rows.extend(content.regions.iter().filter_map(|r| r.boss));
    rows.extend(content.lairs.iter().copied());
    rows.extend(EVENT_BOSSES.iter().chain(SEASON_BOSSES.iter()).filter(|id| !id.is_empty()).map(|id| kind(id)));
    rows.retain(|&k| content.monster(k).boss && !content.dungeons.iter().any(|d| d.boss == k));
    rows.sort_unstable();
    rows.dedup();
    for id in ["rift-titan", "dread-sovereign", "golem-prime", "frost-tyrant", "heartrender", "bloom-warden", "sun-wyrm", "hollow-harvester", "zombie-general", "iron-warden", "king-grubnak", "old-tuskfrost", "pit-fiend", "brimstone-colossus", "void-herald", "cinder-matriarch"] {
        assert!(rows.contains(&kind(id)), "{id} is one of them");
    }
    let mut bad = Vec::new();
    for &k in &rows {
        let m = content.monster(k);
        let attacks: Vec<&Attack> = m.phases.iter().flat_map(|p| p.attacks.iter()).collect();
        if attacks.iter().all(|a| a.warn == 0) {
            bad.push(format!("{}: no telegraph at all", m.id));
        }
        for a in attacks.iter().filter(|a| a.warn == 0 && a.dmg_pct >= 150 && a.period >= 30) {
            bad.push(format!("{}: {} x{} at {}% every {} ticks without a mark", m.id, content.shot(a.shot).id, a.count, a.dmg_pct, a.period));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
    println!("bosses outside dungeons: {} rows, all telegraphed", rows.len());
}

/// DUNG-007's minibosses (parts 1 and 2) are loot-neutral (reviewer, economy observation 2026-12-17): they
/// fight as bosses but their death rolls an ordinary kill's rewards, so a clear of an older
/// dungeon still makes exactly one boss roll, as it did on 64c3e4a. Only those seven rows opt
/// out; every other boss row keeps its boss rewards.
#[test]
fn older_dungeon_minibosses_roll_no_boss_loot() {
    use lw_kernel::world::{LOOT_SRC_DUNGEON_BOSS, LOOT_SRC_NAMES, LOOT_SRC_ORDINARY};
    let content = Arc::new(Content::shipped());
    let minis = ["gloomfang-packmother", "grubhex-the-elder", "bloodtusk-the-champion", "lieutenant-varro", "brimmaw-the-pit-warden", "ossuary-warden", "the-bloomwarden"];
    let opted: Vec<&str> = content.monsters.iter().filter(|m| m.boss && !m.boss_loot).map(|m| m.id.as_str()).collect();
    assert_eq!(opted, minis, "only DUNG-007's seven minibosses opt out of boss rewards");
    assert!(content.monsters.iter().all(|m| m.boss_loot == (m.boss && !minis.contains(&m.id.as_str()))));
    for id in ["wolf-den", "goblin-warren", "orc-stronghold", "renegade-keep", "demon-pit", "overgrown-crypt", "riftbloom-hollow"] {
        let kind = content.dungeons.iter().position(|d| d.id == id).unwrap();
        let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
        let me = w.add_character(Kind::Visitor, 1, 1);
        w.set_online(me, true);
        let at = w.terrain.realm();
        assert!(w.open_instance(kind as u8, at, 600, 0));
        let inst = w.instances.iter().find(|i| i.open && i.dungeon == kind as u8).copied().unwrap();
        w.loot_log = Some(Vec::new());
        let (mut boss_rolls, mut mini_kills) = (0, 0);
        let last = inst.first + inst.count - 1;
        for m in inst.first..=last {
            let mkind = w.monsters[m as usize].kind;
            w.devices.iter_mut().for_each(|d| d.live = false);
            w.step();
            w.loot_log.as_mut().unwrap().clear();
            w.chars[me as usize].pos = w.monsters[m as usize].pos;
            w.strike(m, me, 2_000_000_000);
            w.step();
            assert!(w.monsters[m as usize].respawn_at != 0, "{id}: enemy {m} fell");
            let srcs: Vec<u8> = w.loot_log.as_ref().unwrap().iter().map(|e| e.0).collect();
            if srcs.contains(&LOOT_SRC_DUNGEON_BOSS) {
                boss_rolls += 1;
                assert_eq!(m, last, "{id}: only the dungeon's boss rolls boss rewards");
            }
            if minis.contains(&content.monster(mkind).id.as_str()) {
                mini_kills += 1;
                assert!(srcs.iter().all(|&s| s == LOOT_SRC_ORDINARY), "{id}: the miniboss left {:?}", srcs.iter().map(|&s| LOOT_SRC_NAMES[s as usize]).collect::<Vec<_>>());
            }
        }
        assert_eq!((boss_rolls, mini_kills), (1, 1), "{id}: one boss roll per clear, one miniboss");
        println!("{}: {} enemies, one boss roll per clear; the miniboss loots as an ordinary kill", content.dungeons[kind].name, inst.count);
    }
}

/// The slice dungeons' own loot tables: every row names a real item and an enemy of that
/// dungeon; with the odds turned up to certain, the boss leaves exactly its rows and the
/// miniboss its own, in the bag of whoever fought, and nothing of the table drops elsewhere.
#[test]
fn slice_dungeons_drop_their_own_tables() {
    use lw_kernel::item;
    let shipped = Content::shipped();
    for id in ["quarantine-sector", "dead-observatory", "convergence", "primordial-grove", "crownless-keep", "titans-breach", "dread-court", "prime-foundry", "rimefathers-hall", "the-broken-vow", "the-everspring", "the-last-noon", "the-hollow-fields", "deadmans-crossing", "blacksite", "broken-hour", "hollow-prison", "reflection", "uncreation", "forgotten-hamlet", "witchmire", "bunker-17", "crimson-monastery"] {
        let kind = shipped.dungeons.iter().position(|d| d.id == id).unwrap();
        let d = &shipped.dungeons[kind];
        assert!(d.loot.len() >= 6, "{id} has a table");
        let chance: u32 = d.loot.iter().map(|l| l.per_1000 as u32).sum();
        let names: Vec<String> = d.loot.iter().map(|l| format!("{} ({}/1000 from {})", item::item(item::def_gear(l.def)).unwrap().name(), l.per_1000, shipped.monster(l.from).name)).collect();
        println!("{}: {} rows, {:.1}% a clear for some piece: {}", d.name, d.loot.len(), chance as f32 / 10.0, names.join(", "));
        assert!(d.loot.iter().all(|l| item::item(item::def_gear(l.def)).is_some_and(|i| i.tier == item::UT_TIER || i.slot == item::PLAN || i.slot == item::ELIXIR)), "every row is an Untiered piece, a forge plan or a stat elixir (ECON-BASE-15)");

        let mut sure = shipped.clone();
        sure.dungeons[kind].loot.iter_mut().for_each(|l| l.per_1000 = 1000);
        let mut w = World::new(WorldConfig::for_seats(5, 16), Arc::new(sure));
        let me = w.add_character(Kind::Visitor, 1, 1);
        w.set_online(me, true);
        let at = w.terrain.realm();
        assert!(w.open_instance(kind as u8, at, 600, 0));
        let inst = w.instances.iter().find(|i| i.open && i.dungeon == kind as u8).copied().unwrap();
        let table = w.content.dungeon(kind as u8).loot.clone();
        let mut found = |w: &mut World, m: u32| -> Vec<item::DefId> {
            w.bags.clear();
            w.devices.iter_mut().for_each(|d| d.live = false);
            w.step();
            w.chars[me as usize].pos = w.monsters[m as usize].pos;
            w.strike(m, me, 2_000_000_000);
            w.step();
            w.step();
            w.bags.iter().filter(|b| b.owner == me).flat_map(|b| b.items).filter(|&g| g != 0).map(item::def_id).filter(|d| table.iter().any(|l| l.def == *d)).collect()
        };
        let cast: Vec<u32> = (inst.first..inst.first + inst.count).collect();
        let boss = *cast.last().unwrap();
        let mini = cast.iter().copied().find(|&m| w.content.monster(w.monsters[m as usize].kind).boss && m != boss).unwrap();
        let minion = cast[0];
        assert!(found(&mut w, minion).is_empty(), "a minion leaves nothing of the table");
        let (mini_kind, boss_kind) = (w.monsters[mini as usize].kind, w.monsters[boss as usize].kind);
        let mut got = found(&mut w, mini);
        let mut want: Vec<_> = table.iter().filter(|l| l.from == mini_kind).map(|l| l.def).collect();
        (got.sort(), want.sort());
        assert_eq!(got, want, "{id}: the miniboss leaves its rows");
        let mut got = found(&mut w, boss);
        let mut want: Vec<_> = table.iter().filter(|l| l.from == boss_kind).map(|l| l.def).collect();
        (got.sort(), want.sort());
        assert_eq!(got, want, "{id}: the boss leaves its rows");
    }
}

/// A stagger meter (`"stagger"` on an enemy row): enough damage inside its window staggers
/// the enemy; too slowly, or during its rest, nothing happens.
#[test]
fn a_stagger_meter_fills_with_damage_and_rests_after() {
    let meter = Stagger { hp_pct: 10, window_x10: 30, secs_x10: 20, rest_x10: 50 };
    let mut f = fight(5, |d, _| d.stagger = Some(meter));
    let max = f.max();
    // Just short of a tenth of its health: not yet. A little more inside three seconds: staggered.
    f.w.strike(f.m as u32, f.id, max * 8 / 100);
    assert!(f.state() != 4 && f.mon().stagger > 0);
    f.run(30);
    f.w.strike(f.m as u32, f.id, max * 4 / 100);
    let stagger = f.mon().stun_until - f.w.tick;
    assert!(f.state() == 4 && status::has(status::mask(&f.mon().status), status::EXPOSED), "filled inside the window");
    assert!((55..=60).contains(&stagger), "{stagger} ticks");
    // During the stagger and the five seconds after, the meter does not fill.
    f.run(70);
    f.w.strike(f.m as u32, f.id, max * 15 / 100);
    assert!(f.state() != 4 && f.mon().stagger == 0, "resting");
    // Too slowly: the window passes and the meter starts again.
    f.run(160);
    f.w.strike(f.m as u32, f.id, max * 6 / 100);
    f.run(100);
    f.w.strike(f.m as u32, f.id, max * 6 / 100);
    assert!(f.state() != 4, "two hits more than three seconds apart do not add up");
    f.w.strike(f.m as u32, f.id, max * 6 / 100);
    assert_eq!(f.state(), 4);
    println!("stagger meter: 10% of health inside 3 s staggers for {stagger} ticks, then rests 5 s");
}

/// A hazard with health can be destroyed: the player's own shots take the shrine down, and
/// the enemy stops healing.
#[test]
fn a_hazard_with_health_falls_to_the_players_shots() {
    let mut f = fight(8, |_, _| {});
    let shrine = f.w.content.device_id("mending-shrine").unwrap();
    f.w.grant_maturity(f.id, 20, 6);
    let me = f.w.chars[f.id as usize].pos;
    let slot = f.w.place_hazard(f.m as u32, shrine, V2::new(me.x + tiles(2), me.y), 100).unwrap();
    let full = f.w.device(slot).unwrap().hp;
    assert_eq!((full, f.hazards()), (300, 1));
    // Shots that miss it leave it standing.
    for _ in 0..30 {
        let c = &mut f.w.chars[f.id as usize];
        (c.input.fire, c.input.aim) = (true, 32768);
        f.run(1);
    }
    assert_eq!(f.w.device(slot).unwrap().hp, full);
    let mut ticks = 0;
    while f.hazards() == 1 && ticks < 200 {
        let c = &mut f.w.chars[f.id as usize];
        (c.input.fire, c.input.aim) = (true, 0);
        f.run(1);
        ticks += 1;
    }
    assert!(f.hazards() == 0 && ticks < 200, "destroyed before its ten seconds were up");
    println!("destructible hazard: a shrine of {full} health fell to a level-20 Knight in {ticks} ticks");
}

/// Primordial Grove's miniboss and boss (phase 8, danger 11). The First Beast is the first
/// boss with forms: a wolf, a bear below 70%, a great bird below 40%. Each form plays its
/// own phases, stays inside its bullet budget, and the fight cleans up after it; the Ancient
/// Stag plays its two phases with its pack and brambles.
#[test]
fn the_primordial_grove_bosses_play_their_phases_and_forms() {
    let r = run_boss("the-ancient-stag", 11, 60);
    assert!(in_order(&r) && r.adds == 3 && r.pools >= 1 && r.untouchable == 0);
    assert!(r.bullets <= 140);

    let content = Arc::new(Content::shipped());
    let row = |id: &str| content.monsters.iter().position(|m| m.id == id).unwrap() as u16;
    let (wolf, bear, bird) = (row("the-first-beast"), row("the-first-beast-bear"), row("the-first-beast-avian"));
    let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
    w.sites.clear();
    let me = w.add_character(Kind::Visitor, 1, 1);
    w.set_online(me, true);
    w.chars[me as usize].pos = w.terrain.realm();
    let m = w.spawn_monster(wolf, 10, V2::new(w.terrain.realm().x, w.terrain.realm().y - tiles(5))) as usize;
    w.monsters[m].danger = 11;
    w.monsters[m].hp = w.monsters[m].max_hp(&content);
    let (mut seen, mut t, mut bullets, mut pools, mut adds) = (vec![wolf], 0u32, 0u32, 0usize, 0usize);
    while w.monsters[m].respawn_at == 0 && t < 30 * 600 {
        w.step();
        t += 1;
        w.chars[me as usize].status[status::INVINCIBLE as usize] = 30;
        let b = w.monsters[m];
        if b.kind != *seen.last().unwrap() {
            seen.push(b.kind);
        }
        bullets = bullets.max(w.volleys.iter().filter(|v| v.hostile).map(|v| v.live.count_ones()).sum());
        pools = pools.max(w.devices.iter().filter(|d| d.live && d.foe == m as u32).count());
        adds = adds.max((0..w.monsters.len()).filter(|&a| w.monsters[a].master == m as u32 && w.monsters[a].respawn_at == 0).count());
        if t > 20 && t % 10 == 0 {
            w.strike(m as u32, me, 60);
        }
    }
    w.step();
    w.step();
    let budget = [wolf, bear, bird].iter().map(|&k| content.monster(k).budget as u32).max().unwrap();
    println!("The First Beast (danger 11): forms {:?}, dead after {:.1} s, most bullets {bullets} (budget {budget}), most hazards {pools}, most adds {adds}", seen.iter().map(|&k| content.monster(k).id.as_str()).collect::<Vec<_>>(), t as f32 / 30.0);
    assert_eq!(seen, vec![wolf, bear, bird], "wolf, then bear, then bird");
    assert!(w.monsters[m].respawn_at != 0, "it fell");
    assert!(bullets <= budget && pools >= 1 && adds >= 2);
    assert!(w.monsters.iter().all(|a| a.master != m as u32 || a.respawn_at != 0) && w.devices.iter().all(|d| !d.live || d.foe != m as u32), "the fight cleans up");
}

/// Crownless Keep (phase 8, danger 13): the Usurper and the Fallen King. The King hides
/// behind his spectral army at 75%, drains behind a healing shield at 45%, and raises the
/// army again at 20%; his Grave Mist curses whoever stands in it.
#[test]
fn the_crownless_keep_bosses_play_their_phases() {
    let r = run_boss("the-usurper", 13, 60);
    assert!(in_order(&r) && r.adds == 2 && r.pools >= 1 && r.untouchable == 0 && r.bullets <= 150);
    let r = run_boss("the-fallen-king", 13, 150);
    assert!(in_order(&r) && r.began.len() == 4 && r.adds >= 4 && r.untouchable > 30 && r.pools >= 1 && r.bullets <= 340);
}

/// Deadman's Crossing (danger 14): the Hangman reels in and calls the outlaws; Marshal Graves
/// stands for the duel with his deputies, shields, then fans the hammer with bounty hunters.
#[test]
fn the_deadmans_crossing_bosses_play_their_phases() {
    let r = run_boss("the-hangman", 14, 60);
    assert!(in_order(&r) && r.began.len() == 2 && r.adds == 2 && r.untouchable == 0 && r.bullets <= 160, "{:?}", r.began);
    let r = run_boss("marshal-graves", 14, 150);
    println!("marshal-graves: phases {:?}, adds {}, pools {}, shielded {}, bullets {}", r.began, r.adds, r.pools, r.untouchable, r.bullets);
    assert!(in_order(&r) && r.began.len() == 4 && r.adds >= 3 && r.untouchable > 30 && r.pools >= 1 && r.bullets <= 340);
}

/// Blacksite (danger 15): Project Cerberus charges, then calls drones over burning ground;
/// Director Zero runs crossfire, holds still under shelling behind guarded drones, shields and
/// blinks, then calls the last operatives in.
#[test]
fn the_blacksite_bosses_play_their_phases() {
    let r = run_boss("project-cerberus", 15, 60);
    println!("project-cerberus: phases {:?}, adds {}, pools {}, bullets {}", r.began, r.adds, r.pools, r.bullets);
    assert!(in_order(&r) && r.began.len() == 2 && r.adds == 2 && r.pools >= 1 && r.untouchable == 0 && r.bullets <= 170, "{:?}", r.began);
    let r = run_boss("director-zero", 15, 150);
    println!("director-zero: phases {:?}, adds {}, pools {}, shielded {}, bullets {}", r.began, r.adds, r.pools, r.untouchable, r.bullets);
    assert!(in_order(&r) && r.began.len() == 4 && r.adds >= 3 && r.untouchable > 30 && r.pools >= 3 && r.bullets <= 360);
}

/// Broken Hour (danger 16): the Second Hand charges, then blinks among echoes and stilled
/// moments; the Timekeeper's hands sweep out and come back, he stands still behind guarded time
/// fragments, shields and blinks, then calls the paradox wraiths.
#[test]
fn the_broken_hour_bosses_play_their_phases() {
    let r = run_boss("the-second-hand", 16, 60);
    println!("the-second-hand: phases {:?}, adds {}, pools {}, bullets {}", r.began, r.adds, r.pools, r.bullets);
    assert!(in_order(&r) && r.began.len() == 2 && r.adds == 2 && r.pools >= 1 && r.untouchable == 0 && r.bullets <= 180, "{:?}", r.began);
    let r = run_boss("the-timekeeper", 16, 150);
    println!("the-timekeeper: phases {:?}, adds {}, pools {}, shielded {}, bullets {}", r.began, r.adds, r.pools, r.untouchable, r.bullets);
    assert!(in_order(&r) && r.began.len() == 4 && r.adds >= 3 && r.untouchable > 30 && r.pools >= 3 && r.bullets <= 360);
}

/// Hollow Prison (danger 17): the Jailer hooks and cleaves, then stands among his Chain
/// Wardens on binding sigils; the Gatekeeper burns, holds still behind guarded Bound Horrors,
/// charges under a barrier, then lets the Escaped Entities out.
#[test]
fn the_hollow_prison_bosses_play_their_phases() {
    let r = run_boss("the-jailer", 17, 60);
    println!("the-jailer: phases {:?}, adds {}, pools {}, bullets {}", r.began, r.adds, r.pools, r.bullets);
    assert!(in_order(&r) && r.began.len() == 2 && r.adds == 2 && r.pools >= 1 && r.untouchable == 0 && r.bullets <= 180, "{:?}", r.began);
    let r = run_boss("the-gatekeeper", 17, 150);
    println!("the-gatekeeper: phases {:?}, adds {}, pools {}, shielded {}, bullets {}", r.began, r.adds, r.pools, r.untouchable, r.bullets);
    assert!(in_order(&r) && r.began.len() == 4 && r.adds >= 3 && r.untouchable > 30 && r.pools >= 3 && r.bullets <= 370);
}

/// Reflection (danger 18): the Doppelganger mirrors its own slashes, then blinks among Hollow
/// Copies in the glass; the False One fires mirrored rings, holds still behind guarded False
/// Knights, shields and blinks, then calls the Mirror Mages.
#[test]
fn the_reflection_bosses_play_their_phases() {
    let r = run_boss("the-doppelganger", 18, 60);
    println!("the-doppelganger: phases {:?}, adds {}, pools {}, bullets {}", r.began, r.adds, r.pools, r.bullets);
    assert!(in_order(&r) && r.began.len() == 2 && r.adds == 2 && r.pools >= 1 && r.untouchable == 0 && r.bullets <= 190, "{:?}", r.began);
    let r = run_boss("the-false-one", 18, 150);
    println!("the-false-one: phases {:?}, adds {}, pools {}, shielded {}, bullets {}", r.began, r.adds, r.pools, r.untouchable, r.bullets);
    assert!(in_order(&r) && r.began.len() == 4 && r.adds >= 3 && r.untouchable > 30 && r.pools >= 3 && r.bullets <= 380);
}

/// Uncreation (danger 19): the Oblivion Herald circles, then stands over unmade ground with
/// two Erased Souls; the Unmaker spins its unmaking, holds still behind guarded Nullborn while
/// the floor around it is erased, shields and blinks, then chases with Void Stalkers.
#[test]
fn the_uncreation_bosses_play_their_phases() {
    let r = run_boss("the-oblivion-herald", 19, 60);
    println!("the-oblivion-herald: phases {:?}, adds {}, pools {}, bullets {}", r.began, r.adds, r.pools, r.bullets);
    assert!(in_order(&r) && r.began.len() == 2 && r.adds == 2 && r.pools >= 1 && r.untouchable == 0 && r.bullets <= 200, "{:?}", r.began);
    let r = run_boss("the-unmaker", 19, 150);
    println!("the-unmaker: phases {:?}, adds {}, pools {}, shielded {}, bullets {}", r.began, r.adds, r.pools, r.untouchable, r.bullets);
    assert!(in_order(&r) && r.began.len() == 4 && r.adds >= 3 && r.untouchable > 30 && r.pools >= 3 && r.bullets <= 420);
}

/// Forgotten Hamlet (danger 1): the Constable circles with sword fans and bone rings, then stands
/// with two Lost Militia over the Bailiff's writs; the Hollow Bailiff chases with cleaving fans,
/// holds still behind guarded Hollow Peasants, shields inside counter-turning rings, then
/// charges with Grave Hounds.
#[test]
fn the_forgotten_hamlet_bosses_play_their_phases() {
    let r = run_boss("the-constable", 1, 1);
    println!("the-constable: phases {:?}, adds {}, pools {}, bullets {}", r.began, r.adds, r.pools, r.bullets);
    assert!(in_order(&r) && r.began.len() == 2 && r.adds == 2 && r.pools >= 1 && r.untouchable == 0 && r.bullets <= 120, "{:?}", r.began);
    let r = run_boss("the-hollow-bailiff", 1, 1);
    println!("the-hollow-bailiff: phases {:?}, adds {}, pools {}, shielded {}, bullets {}", r.began, r.adds, r.pools, r.untouchable, r.bullets);
    assert!(in_order(&r) && r.began.len() == 4 && r.adds >= 3 && r.untouchable > 30 && r.pools >= 3 && r.bullets <= 240);
}

/// Witchmire (danger 6): Sister Rot circles with bile fans and spore rings, then stands with two
/// Bog Familiars over hex circles; Mother Malice curses with hex bolts, blinks among three decoy
/// shades of herself, shields behind a telegraphed hex that turns the target into a creature,
/// then chases with Rot Crawlers (id rot-spider).
#[test]
fn the_witchmire_bosses_play_their_phases() {
    let r = run_boss("sister-rot", 6, 20);
    println!("sister-rot: phases {:?}, adds {}, pools {}, bullets {}", r.began, r.adds, r.pools, r.bullets);
    assert!(in_order(&r) && r.began.len() == 2 && r.adds == 2 && r.pools >= 1 && r.untouchable == 0 && r.bullets <= 160, "{:?}", r.began);
    let r = run_boss("mother-malice", 6, 40);
    println!("mother-malice: phases {:?}, adds {}, pools {}, shielded {}, bullets {}", r.began, r.adds, r.pools, r.untouchable, r.bullets);
    assert!(in_order(&r) && r.began.len() == 4 && r.adds >= 3 && r.pools >= 3 && r.bullets <= 300);
}

/// Bunker 17 (danger 7): Captain Mercer turns a four-way crossfire, then stands with two
/// Rifleman reinforcements, counter-turning crossfires and grenades; Commander Voss fires magnum
/// fans over a crossfire, holds still behind guarded Riflemen, charges behind a shield, then
/// brings Heavy Infantry.
#[test]
fn the_bunker_17_bosses_play_their_phases() {
    let r = run_boss("captain-mercer", 7, 20);
    println!("captain-mercer: phases {:?}, adds {}, pools {}, bullets {}", r.began, r.adds, r.pools, r.bullets);
    assert!(in_order(&r) && r.began.len() == 2 && r.adds == 2 && r.pools >= 1 && r.untouchable == 0 && r.bullets <= 170, "{:?}", r.began);
    let r = run_boss("commander-voss", 7, 40);
    println!("commander-voss: phases {:?}, adds {}, pools {}, shielded {}, bullets {}", r.began, r.adds, r.pools, r.untouchable, r.bullets);
    assert!(in_order(&r) && r.began.len() == 4 && r.adds >= 3 && r.untouchable > 30 && r.pools >= 3 && r.bullets <= 320);
}

/// The Crimson Monastery (danger 8): the Head Disciple charges, then blinks between two Fallen
/// Disciples and blood petals; Lord Akatsume charges, stands still behind three guarded Ronin,
/// blinks behind a shield, then charges with Shadow Archers.
#[test]
fn the_crimson_monastery_bosses_play_their_phases() {
    let r = run_boss("the-head-disciple", 8, 20);
    println!("the-head-disciple: phases {:?}, adds {}, pools {}, bullets {}", r.began, r.adds, r.pools, r.bullets);
    assert!(in_order(&r) && r.began.len() == 2 && r.adds == 2 && r.pools >= 1 && r.untouchable == 0 && r.bullets <= 170, "{:?}", r.began);
    let r = run_boss("lord-akatsume", 8, 40);
    println!("lord-akatsume: phases {:?}, adds {}, pools {}, shielded {}, bullets {}", r.began, r.adds, r.pools, r.untouchable, r.bullets);
    assert!(in_order(&r) && r.began.len() == 4 && r.adds >= 3 && r.untouchable > 30 && r.pools >= 3 && r.bullets <= 320);
}

/// The world event bosses' own dungeons (Register 3 M5): every miniboss plays both phases and
/// calls its adds; every boss plays its four, calls adds and shields itself.
#[test]
fn the_event_dungeon_bosses_play_their_phases() {
    for (mini, boss, danger) in [("gharak-the-riftborn", "korrgath", 8), ("herald-of-ash", "dread-sovereign-enthroned", 8), ("the-overseer", "golem-prime-forge", 8), ("hoarfang", "rimefather-enthroned", 9), ("caddric-oathsworn", "vaela-unwed", 9), ("bramblewarden", "thornmother-everspring", 9), ("ashjaw", "solgarath-last-noon", 9), ("thresh-reeve", "hollow-harvester-fields", 9)] {
        let r = run_boss(mini, danger, 40);
        assert!(in_order(&r) && r.began.len() == 2, "{mini}: {:?}", r.began);
        let r = run_boss(boss, danger, 30);
        println!("{boss}: phases {:?}, adds {}, pools {}, shielded {}, bullets {}", r.began, r.adds, r.pools, r.untouchable, r.bullets);
        assert!(in_order(&r) && r.began.len() == 4 && r.adds >= 3 && r.untouchable > 0, "{boss}");
    }
}

/// A boss that changed form is credited as the row it began as: the First Beast falls as a
/// bird and still leaves the Grove's rows that name the First Beast, and none of the Stag's.
#[test]
fn a_boss_that_changed_form_leaves_its_own_rows() {
    use lw_kernel::item;
    let mut sure = Content::shipped();
    let kind = sure.dungeons.iter().position(|d| d.id == "primordial-grove").unwrap();
    sure.dungeons[kind].loot.iter_mut().for_each(|l| l.per_1000 = 1000);
    let content = Arc::new(sure);
    let first = content.monsters.iter().position(|m| m.id == "the-first-beast").unwrap() as u16;
    let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
    let me = w.add_character(Kind::Visitor, 1, 1);
    w.set_online(me, true);
    let at = w.terrain.realm();
    assert!(w.open_instance(kind as u8, at, 600, 0));
    let inst = w.instances.iter().find(|i| i.open && i.dungeon == kind as u8).copied().unwrap();
    let boss = inst.first + inst.count - 1;
    w.chars[me as usize].pos = w.monsters[boss as usize].pos;
    let mut t = 0;
    while w.monsters[boss as usize].forms < 2 && t < 30 * 300 {
        w.chars[me as usize].status[status::INVINCIBLE as usize] = 30;
        w.step();
        t += 1;
        if t % 10 == 0 {
            // The elder roots set right (the objective), so the boss can be hurt.
            w.devices.iter_mut().filter(|d| content.device(d.kind).objective > 0).for_each(|d| d.live = false);
            let max = w.monsters[boss as usize].max_hp(&content);
            w.strike(boss, me, max / 12);
        }
    }
    assert_eq!((w.monsters[boss as usize].forms, w.monsters[boss as usize].first_kind), (2, first), "it is the bird now");
    w.bags.clear();
    w.strike(boss, me, 2_000_000_000);
    w.step();
    w.step();
    let table = content.dungeon(kind as u8).loot.clone();
    let mut got: Vec<_> = w.bags.iter().filter(|b| b.owner == me).flat_map(|b| b.items).filter(|&g| g != 0).map(item::def_id).filter(|d| table.iter().any(|l| l.def == *d)).collect();
    let mut want: Vec<_> = table.iter().filter(|l| l.from == first).map(|l| l.def).collect();
    (got.sort(), want.sort());
    assert!(!want.is_empty());
    assert_eq!(got, want, "credited as the First Beast");
}

/// An enemy form (`"becomes"` on a phase): at half health it turns into another enemy row,
/// as hurt as it was, and turns back when the fight starts over.
#[test]
fn an_enemy_changes_form_at_a_phase_and_turns_back_when_the_fight_ends() {
    let mut other = 0;
    let mut f = fight(5, |d, c| {
        other = c.monsters.iter().position(|m| m.id == "the-carrier").unwrap() as u16;
        let mut second = d.phases[0].clone();
        (second.below_pct, second.becomes) = (50, Some(other));
        d.phases.push(second);
    });
    let (first, max) = (f.mon().kind, f.max());
    assert!(first != other);
    f.w.strike(f.m as u32, f.id, max * 60 / 100);
    f.run(3);
    let m = *f.mon();
    let share = m.hp as i64 * 100 / f.max() as i64;
    assert_eq!((m.kind, m.forms, m.first_kind), (other, 1, first), "it is the other enemy now");
    assert!((36..=41).contains(&share), "as hurt as it was: {share}% of its new health");
    println!("enemy form: at 40% the Mangler became {} with {share}% of {} health (was {max})", f.w.content.monster(other).name, f.max());
    // The player leaves; once it has rested it is itself again.
    f.w.chars[f.id as usize].pos = V2::new(f.w.terrain.realm().x + tiles(60), f.w.terrain.realm().y + tiles(60));
    f.run(30);
    assert_eq!((f.mon().kind, f.mon().forms), (first, 0), "out of sight: back in its first form");

    // Still in sight but out of its reach, it turns back once it has rested.
    let mut f = fight(5, |d, c| {
        let mut second = d.phases[0].clone();
        (second.below_pct, second.becomes) = (50, Some(c.monsters.iter().position(|m| m.id == "the-carrier").unwrap() as u16));
        d.phases.push(second);
    });
    let max = f.max();
    f.w.strike(f.m as u32, f.id, max * 60 / 100);
    f.run(3);
    assert_eq!(f.mon().forms, 1);
    f.w.chars[f.id as usize].pos = V2::new(f.w.terrain.realm().x + tiles(30), f.w.terrain.realm().y);
    f.run(30 * (BOSS_CALM_SECS + 6));
    assert_eq!((f.mon().kind, f.mon().forms), (first, 0), "rested: back in its first form");
}

/// Protocol 89: enemy, device and shot kinds are sixteen bits in memory. A pack with far
/// more than a byte's worth of each loads, links, and the high-numbered ones work: the enemy
/// is spawned, fires its high-numbered shot, lays its high-numbered hazard and is killed.
#[test]
fn kinds_past_a_byte_work_like_any_other() {
    let mut content = Content::shipped();
    let (enemies, shots, devices) = (content.monsters.len(), content.shots.len(), content.devices.len());
    let bruiser = content.monsters.iter().position(|m| m.id == "the-bruiser").unwrap();
    let claw = content.monsters[bruiser].phases[0].attacks[0].shot;
    let pool = content.device_id("fire-pool").unwrap();
    while content.shots.len() < 700 {
        let mut s = content.shot(claw).clone();
        s.id = format!("wide-shot-{}", content.shots.len());
        content.shots.push(s);
    }
    while content.devices.len() < 400 {
        let mut d = content.device(pool).clone();
        d.id = format!("wide-device-{}", content.devices.len());
        content.devices.push(d);
    }
    while content.monsters.len() < 900 {
        let mut m = content.monsters[bruiser].clone();
        m.id = format!("wide-enemy-{}", content.monsters.len());
        m.phases.truncate(1);
        m.phases[0].attacks.truncate(1);
        m.phases[0].attacks[0].shot = 699;
        m.phases[0].hazard = Some(Hazard { device: 399, count: 1, radius_x10: 0, period: 0, on_target: true, dmg_pct: 100 });
        content.monsters.push(m);
    }
    content.link().expect("a pack this size is allowed");
    assert!(enemies < 256 && shots < 256 && devices < 128, "the shipped pack still fits the old limits");
    let mut w = World::new(WorldConfig::for_seats(5, 16), Arc::new(content));
    w.sites.clear();
    let id = w.add_character(Kind::Visitor, 1, 1);
    w.set_online(id, true);
    w.chars[id as usize].pos = w.terrain.realm();
    let at = V2::new(w.terrain.realm().x, w.terrain.realm().y - tiles(4));
    let m = w.spawn_monster(899, 3, at) as usize;
    assert_eq!((w.monsters[m].kind, w.content.monster(899).id.as_str()), (899, "wide-enemy-899"));
    let (mut fired, mut laid) = (false, false);
    for _ in 0..300 {
        w.chars[id as usize].hp = w.chars[id as usize].max_hp();
        w.step();
        fired |= w.volleys.iter().any(|v| v.hostile && v.shot == 699);
        laid |= w.devices.iter().any(|d| d.live && d.kind == 399 && d.foe == m as u32);
    }
    assert!(fired, "it fired shot 699");
    assert!(laid, "it laid device 399");
}

/// The content report (integration review 2, phase 8 tooling): every dungeon measured against
/// the phase 8 standard, and docs/content-status.md kept equal to what the pack says.
/// After changing content: `server --content-report --content content > docs/content-status.md`.
#[test]
fn the_content_report_is_current_and_the_slice_meets_the_standard() {
    use lw_kernel::report;
    let content = Content::shipped();
    let written = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/content-status.md")).expect("docs/content-status.md");
    assert!(written == report::markdown(&content), "docs/content-status.md is out of date: run `server --content-report --content content > docs/content-status.md`");
    let of = |id: &str| report::check(&content, content.dungeons.iter().position(|d| d.id == id).unwrap());
    // The two finished slice dungeons lack nothing; Convergence has no objective by design.
    assert!(of("quarantine-sector").missing().is_empty() && of("dead-observatory").missing().is_empty());
    assert_eq!(of("convergence").missing(), vec!["an objective"]);
    // DUNG-007 (2026-12-17): the old den now has three kinds, a miniboss, telegraphs, a boss
    // mechanic, an objective and a feat; it is still counted honestly as having no table of
    // its own and no forge plan (economy items wait on Austin's review of the economy).
    let den = of("wolf-den");
    assert_eq!((den.cast, den.minibosses, den.telegraphed, den.loot_rows, den.way_in), (3, 1, 3, 0, true));
    assert_eq!(den.missing(), vec!["its own loot table", "a forge plan"]);
    // DUNG-007 part 2: the Abyss stages telegraph and have a mechanic; they keep their gates
    // instead of an objective, and a stage is not a clear of its own (no feat for the first two).
    assert_eq!(of("abyss-gate").missing(), vec!["an objective", "its own loot table", "a forge plan", "a feat"]);
    assert_eq!(of("abyss-throne").missing(), vec!["an objective", "its own loot table", "a forge plan"]);
    // A dungeon not raised yet is counted as lacking it: the den with its boss's marks taken off.
    let mut bare = content.clone();
    let boss = bare.dungeons.iter().find(|d| d.id == "wolf-den").unwrap().boss as usize;
    bare.monsters[boss].phases.iter_mut().flat_map(|p| p.attacks.iter_mut()).for_each(|a| a.warn = 0);
    let elite = bare.dungeons.iter().find(|d| d.id == "wolf-den").unwrap().elites[0] as usize;
    bare.monsters[elite].phases.iter_mut().flat_map(|p| p.attacks.iter_mut()).for_each(|a| a.warn = 0);
    assert!(report::check(&bare, bare.dungeons.iter().position(|d| d.id == "wolf-den").unwrap()).missing().contains(&"a telegraphed attack"));
    // GPL-12 (2026-12-19): the bosses outside dungeons are listed too, and no boss is unwarned.
    assert!(written.contains("## Bosses outside dungeons") && written.contains("| The Rift Titan | event, season or unspawned |"));
    assert!(written.contains("Dungeon bosses with an unwarned attack or hazard: none."));
    // A status is only what a person wrote: the ladder's ids, and the default.
    assert_eq!(report::STATUS.len(), report::STATUS_IDS.len());
    assert!(content.dungeons.iter().all(|d| (d.status as usize) < report::STATUS.len()));
    assert_eq!(content.dungeons.iter().find(|d| d.id == "wolf-den").unwrap().status, report::CONFIGURED);
}

/// Register 3 M4 (Austin, 2026-12-14): the higher dungeons may also drop from the realm's
/// elites at those levels. A lair boss from the row's ring out leaves a portal; one nearer the
/// middle does not.
#[test]
fn realm_elites_far_out_leave_portals_to_higher_dungeons() {
    let mut sure = Content::shipped();
    let grove = sure.dungeons.iter().position(|d| d.id == "primordial-grove").unwrap();
    let (ring, _) = sure.dungeons[grove].realm_elites.expect("the Grove names the realm's elites");
    sure.dungeons[grove].realm_elites = Some((ring, 1000));
    sure.dungeons[grove].dropped_by.clear();
    let mut w = World::new(WorldConfig::for_seats(5, 16), Arc::new(sure));
    let me = w.add_character(Kind::Visitor, 1, 1);
    w.set_online(me, true);
    let elite = |w: &World, far: bool| {
        (0..w.monsters.len() as u32).find(|&m| {
            let mon = &w.monsters[m as usize];
            mon.pocket == 255 && mon.respawn_at == 0 && mon.camp != u32::MAX && (mon.camp as usize) < w.camps.len() && w.camps[mon.camp as usize].boss && w.content.monster(mon.kind).boss && (mon.tier >= ring) == far
        })
    };
    let opened = |w: &World| w.instances.iter().filter(|i| i.open && i.dungeon == grove as u8).count();
    let near = elite(&w, false).expect("an elite nearer the middle");
    w.chars[me as usize].pos = w.monsters[near as usize].pos;
    w.strike(near, me, 2_000_000_000);
    w.step();
    assert_eq!(opened(&w), 0, "an elite inside ring {ring} opens nothing");
    let far = elite(&w, true).expect("an elite far out");
    w.chars[me as usize].pos = w.monsters[far as usize].pos;
    w.strike(far, me, 2_000_000_000);
    w.step();
    assert_eq!(opened(&w), 1, "an elite from ring {ring} out opens the Primordial Grove");
}
