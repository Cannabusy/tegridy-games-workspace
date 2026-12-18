//! Phase 3: class abilities built from the shared primitives. One test per mechanic the
//! directive names (section 4.5), run through a real cast: the key goes down, the server acts.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::fx::*;
use lw_kernel::status;
use lw_kernel::world::{Kind, World};
use std::sync::Arc;

struct Scene {
    w: World,
    id: u32,
    mon: u32,
    at: V2,
}

/// A character of `class` standing `back` tiles west of a lone monster, held still, on open
/// ground, with mana and no cooldown.
fn scene(class: u8, back: i32) -> Scene {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
    let id = w.add_character(Kind::Visitor, 22, class);
    w.set_online(id, true);
    let mon = (0..w.monsters.len())
        .find(|&i| {
            let m = &w.monsters[i];
            let (west, east) = (V2::new(m.pos.x - tiles(10), m.pos.y), V2::new(m.pos.x + tiles(8), m.pos.y));
            let alone = w.monsters.iter().filter(|o| o.respawn_at == 0 && o.pos.dist2(m.pos) < (tiles(14) as i64).pow(2)).count() == 1;
            m.respawn_at == 0 && !content.monster(m.kind).boss && alone && w.terrain.line_open(west, east, tenths(5), true) && !w.in_town(west)
        })
        .expect("a lone monster with open ground beside it") as u32;
    let at = w.monsters[mon as usize].pos;
    w.monsters[mon as usize].stun_until = u32::MAX;
    // Nothing else comes near while the test runs (2026-12-14: with twenty rings a roamer
    // could wander into the test's ground and fight the character).
    for (i, m) in w.monsters.iter_mut().enumerate() {
        if i != mon as usize && m.respawn_at == 0 && m.pos.dist2(at) < (tiles(48) as i64).pow(2) {
            m.respawn_at = u32::MAX;
        }
    }
    let c = &mut w.chars[id as usize];
    // The ability item's standard style: the class's own ability.
    c.equip[1] = lw_kernel::item::def_gear(lw_kernel::item::def_id(c.equip[1]));
    c.pos = V2::new(at.x - tiles(back), at.y);
    c.input.aim = 0;
    c.input.reach = (back * 4) as u8;
    Scene { w, id, mon, at }
}

impl Scene {
    fn me(&mut self) -> &mut lw_kernel::world::Character {
        &mut self.w.chars[self.id as usize]
    }
    /// Hold the ability key for `hold` ticks, let go, and run `after` more.
    fn cast(&mut self, hold: u32, after: u32) {
        for t in 0..hold + after {
            let c = self.me();
            c.input.ability = t < hold;
            c.mp = c.max_mp();
            self.w.step();
        }
    }
    fn mon_hp(&self) -> i32 {
        self.w.monsters[self.mon as usize].hp
    }
    fn mon_has(&self, s: u8) -> bool {
        status::has(status::mask(&self.w.monsters[self.mon as usize].status), s)
    }
    /// The character's own live devices (DUNG-007 part 2: the static Overgrown dungeons now
    /// hold objective devices from the world's start, so a count of every device is not this
    /// ability's).
    fn devices(&self) -> usize {
        self.w.devices.iter().filter(|d| d.live && d.owner == self.id).count()
    }
}

#[test]
fn soldier_throws_a_grenade_that_bursts_where_it_lands() {
    let mut s = scene(SOLDIER, 6);
    let full = s.mon_hp();
    s.cast(1, 10);
    assert_eq!((s.devices(), s.mon_hp()), (1, full), "in the air, nothing hurt yet");
    s.cast(0, 30);
    assert!(s.mon_hp() < full && s.mon_has(status::EXPOSED) && s.devices() == 0);
    println!("soldier: grenade thrown 6 tiles, {} damage and Exposed after the fuse", full - s.mon_hp());
}

#[test]
fn assassin_poison_keeps_hurting_after_the_burst() {
    let mut s = scene(ASSASSIN, 6);
    let full = s.mon_hp();
    s.cast(1, 20);
    let burst = full - s.mon_hp();
    assert!(burst > 0 && s.mon_has(status::POISONED));
    s.cast(0, secs(4));
    let later = full - s.mon_hp();
    assert!(later > burst, "poison ticked: {burst} then {later}");
    s.cast(0, secs(4));
    let end = full - s.mon_hp();
    assert!(!s.mon_has(status::POISONED));
    s.cast(0, secs(2));
    assert_eq!(full - s.mon_hp(), end, "and stops when it wears off");
    println!("assassin: burst {burst}, then poison to {end} over 6 s (ignores Defence)");
}

#[test]
fn necromancer_drain_heals_by_enemies_struck_up_to_its_cap() {
    // What the cast has left to give once its souls have landed: four at first, one less for
    // each different enemy struck, however many souls struck it.
    let left = |extra: i32, back: i32| {
        let mut s = scene(NECROMANCER, back);
        let (kind, tier) = (s.w.monsters[s.mon as usize].kind, s.w.monsters[s.mon as usize].tier);
        // The ring of souls opens two tiles short of the first enemy; more enemies stand round
        // that point, where the souls fly out to.
        let open = V2::new(s.at.x - tiles(2), s.at.y);
        for k in 0..extra {
            let a = ((2 * k as u32 + 1) * 65536 / (2 * extra.max(1) as u32 + 2)) as Angle;
            let m = s.w.spawn_monster(kind, tier, open.step(a, (tiles(2)) as i64));
            s.w.monsters[m as usize].stun_until = u32::MAX;
        }
        s.me().hp = 10;
        s.me().input.reach = ((back.abs() - 2) * 4) as u8;
        let mut seen = 4;
        for t in 0..25 {
            let c = s.me();
            c.input.ability = t == 0;
            c.mp = c.max_mp();
            s.w.step();
            if let Some(v) = s.w.volleys.iter().find(|v| v.owner == s.id) {
                seen = v.leech.1;
            }
        }
        (4 - seen, s.me().hp - 10)
    };
    let (none, healed_none) = left(0, -6);
    let (one, healed_one) = left(0, 6);
    let (many, healed_many) = left(8, 6);
    assert_eq!((none, one), (0, 1), "nothing struck gives nothing; one enemy counts once however many souls strike it");
    assert_eq!(many, 4, "nine enemies in reach, the cap of four");
    assert!(healed_one > healed_none && healed_many >= healed_one, "{healed_none} {healed_one} {healed_many}");
    println!("necromancer: enemies counted {none} / {one} / {many} (cap 4); health back {healed_none} / {healed_one} / {healed_many} in 0.8 s (the healing cap applies)");
}

#[test]
fn priest_prayer_cleanses_and_warrior_cry_makes_allies_damaging() {
    let mut s = scene(PRIEST_CLASS, 8);
    status::give(&mut s.me().status, status::SLOWED, 300);
    status::give(&mut s.me().status, status::BLEEDING, 300);
    s.cast(1, 2);
    let m = s.me().smask();
    assert!(!status::has(m, status::SLOWED) && !status::has(m, status::BLEEDING) && status::has(m, status::HEALING));
    let mut s = scene(WARRIOR, 8);
    s.cast(1, 2);
    let m = s.me().smask();
    assert!(status::has(m, status::DAMAGING) && status::has(m, status::SPEEDY));
}

#[test]
fn witch_leaves_a_decoy_where_she_stood() {
    let mut s = scene(WITCH, 8);
    let stood = s.me().pos;
    s.me().input.aim = HALF;
    s.me().input.reach = 28;
    s.cast(1, 2);
    let d = s.w.devices.iter().find(|d| d.live).copied().expect("a decoy");
    assert!(d.pos.dist2(stood) < (ONE as i64).pow(2), "left behind");
    assert!(s.me().pos.dist2(stood) > (tiles(5) as i64).pow(2), "and she is gone");
    assert!(s.w.content.device(d.kind).taunt);
}

#[test]
fn sorcerer_lightning_jumps_between_enemies() {
    let mut s = scene(SORCERER, 5);
    let (kind, tier) = (s.w.monsters[s.mon as usize].kind, s.w.monsters[s.mon as usize].tier);
    // A second enemy three tiles behind the first, out of the bolts' own reach past it.
    // On open ground in plain sight of the first (the realm's ground is the seed's, so the
    // first offset that is clear: 2026-12-14, a wall stood at the old fixed spot once the
    // island grew for twenty rings).
    let spot = [(3, 2), (3, -2), (3, 0), (2, 3), (2, -3)].iter().map(|&(dx, dy)| V2::new(s.at.x + tiles(dx), s.at.y + tiles(dy))).find(|&p| s.w.terrain.line_open(s.at, p, tenths(5), true)).expect("open ground behind the first enemy");
    let behind = s.w.spawn_monster(kind, tier, spot);
    s.w.monsters[behind as usize].stun_until = u32::MAX;
    let full = (s.mon_hp(), s.w.monsters[behind as usize].hp);
    s.cast(1, 40);
    let lost = (full.0 - s.mon_hp(), full.1 - s.w.monsters[behind as usize].hp);
    assert!(lost.0 > 0 && lost.1 > 0, "{lost:?}");
    println!("sorcerer: bolts hit for {} and jumped on for {}", lost.0, lost.1);
}

#[test]
fn ninja_holds_for_speed_and_throws_harder_for_it() {
    let thrown = |hold: u32| {
        let mut s = scene(NINJA, 5);
        let full = s.mon_hp();
        let mut speedy = false;
        for t in 0..hold {
            let c = s.me();
            c.input.ability = true;
            c.mp = c.max_mp();
            s.w.step();
            speedy |= t > 2 && status::has(s.me().smask(), status::SPEEDY);
            assert_eq!(s.mon_hp(), full, "nothing is thrown while the key is held");
        }
        s.cast(0, 30);
        (full - s.mon_hp(), speedy)
    };
    let (tap, _) = thrown(1);
    let (full, speedy) = thrown(45);
    assert!(speedy, "Speedy while holding");
    assert!(tap > 0 && full > tap * 3 / 2, "a tap does {tap}, a full hold {full}");
    println!("ninja: a tap throws for {tap}, a full 1.5 s hold for {full}, Speedy while held");
}

#[test]
fn summoner_calls_wisps_that_fight_and_druid_becomes_a_wolf() {
    let mut s = scene(SUMMONER, 5);
    let full = s.mon_hp();
    s.cast(1, secs(3));
    assert_eq!(s.devices(), 1);
    assert!(s.mon_hp() < full, "the wisp shot it");
    let mut s = scene(DRUID, 8);
    let wolf = s.w.content.form_id("wolf");
    s.cast(1, 2);
    assert_eq!(s.me().form, wolf);
    s.cast(0, secs(8) + 2);
    assert_eq!(s.me().form, 0, "eight seconds");
}

#[test]
fn samurai_dash_exposes_and_death_knight_reap_heals_per_enemy() {
    let mut s = scene(SAMURAI, 4);
    s.me().input.reach = 12;
    s.cast(1, 20);
    assert!(s.mon_has(status::EXPOSED));
    let mut s = scene(DEATH_KNIGHT, 2);
    s.me().hp = 10;
    s.cast(1, 20);
    let with = s.me().hp;
    let mut q = scene(DEATH_KNIGHT, -9);
    q.me().hp = 10;
    q.cast(1, 20);
    assert!(with > q.me().hp, "struck {with}, missed {}", q.me().hp);
}

/// The same scene with the ability item in one of its other styles (1-3).
fn styled(class: u8, style: u8, back: i32) -> Scene {
    let mut s = scene(class, back);
    let c = s.me();
    c.equip[1] |= lw_kernel::item::Mods { variant: style, ..Default::default() }.pack();
    assert_eq!(c.ability().name, ability_style(class, style).name);
    s
}

#[test]
fn soldier_cluster_bomb_scatters_bomblets_and_fire_bomb_leaves_fire() {
    let mut s = styled(SOLDIER, 1, 6);
    let full = s.mon_hp();
    s.cast(1, 26);
    let first = full - s.mon_hp();
    assert!(first > 0 && s.devices() == 3, "the bomb has burst and three bomblets are in the air: {} devices", s.devices());
    s.cast(0, 20);
    let all = full - s.mon_hp();
    assert!(all > first && s.devices() == 0);
    println!("soldier cluster bomb: {first} from the first burst, {all} once the three bomblets went off");

    let mut s = styled(SOLDIER, 3, 6);
    let full = s.mon_hp();
    s.cast(1, 26);
    let burst = full - s.mon_hp();
    assert!(burst > 0 && s.mon_has(status::CURSED) && s.devices() == 1, "burst, Cursed, and fire on the ground");
    s.cast(0, 60);
    println!("soldier incendiary: {burst} from the blast, {} more from two seconds of fire", full - s.mon_hp() - burst);
    assert!(full - s.mon_hp() > burst);
}

#[test]
fn soldier_sentry_and_archer_seeker_and_snare() {
    let mut s = styled(SOLDIER, 2, 5);
    let full = s.mon_hp();
    s.cast(1, 90);
    assert!(s.devices() == 1 && s.mon_hp() < full);
    println!("soldier sentry: {} damage in three seconds", full - s.mon_hp());

    // Aimed away from the enemy: the arrow turns round and finds it.
    // A quarter turn off to one side or the other: the seed's walls may stand on one side
    // (2026-12-14: south of this enemy once the island grew for twenty rings).
    let found = [16384u16, 49152].iter().map(|&aim| {
        let mut s = styled(ARCHER, 2, 5);
        let full = s.mon_hp();
        s.me().input.aim = aim;
        s.cast(1, 90);
        full - s.mon_hp()
    });
    let lost = found.max().unwrap();
    assert!(lost > 0, "the seeker found it");
    println!("archer seeker: {lost} damage, fired a quarter turn off target");

    let mut s = styled(ARCHER, 3, 6);
    let full = s.mon_hp();
    s.cast(1, 40);
    assert!(s.mon_hp() < full && s.mon_has(status::SLOWED));
    println!("archer snare: {} damage and Slowed", full - s.mon_hp());
}

#[test]
fn mage_weapon_builds_hex_and_the_orb_detonates_it() {
    // The staff builds Hex on what it hits, and only a Mage's does.
    let mut s = scene(MAGE, 5);
    for _ in 0..60 {
        let c = s.me();
        c.input.fire = true;
        c.input.aim = 0;
        s.w.step();
    }
    let tick = s.w.tick;
    let built = s.w.monsters[s.mon as usize].hex(tick);
    assert!(built >= HEX_PER_HIT, "staff hits built Hex ({built})");
    let mut n = scene(NECROMANCER, 5);
    for _ in 0..60 {
        n.me().input.fire = true;
        n.w.step();
    }
    assert_eq!(n.w.monsters[n.mon as usize].hex(n.w.tick), 0, "another staff builds none");

    // Hex holds, then fades.
    assert_eq!(hex_now(80, HEX_HOLD_SECS * TICK_HZ), 80);
    assert_eq!(hex_now(80, (HEX_HOLD_SECS + 2) * TICK_HZ), 80 - 2 * HEX_FADE_PER_SEC as u8);
    assert_eq!(hex_now(80, 3600), 0);

    // The orb: no Hex, plain damage and nothing else; full Hex, four times the damage,
    // Cursed and Petrified, and the Hex is spent.
    let hit = |hex: u8| {
        let mut s = scene(MAGE, 6);
        let t = s.w.tick;
        let m = &mut s.w.monsters[s.mon as usize];
        // Tough enough that no detonation kills it, so the whole blow is counted.
        (m.hex, m.hex_at, m.hp) = (hex, t, 1_000_000);
        let full = s.mon_hp();
        s.cast(1, 12);
        (full - s.mon_hp(), s.mon_has(status::CURSED), s.mon_has(status::PETRIFIED), s.w.monsters[s.mon as usize].hex(s.w.tick))
    };
    let (plain, c0, p0, _) = hit(0);
    let (half, c50, p50, _) = hit(50);
    let (full, c100, p100, left) = hit(100);
    assert!(plain > 0 && !c0 && !p0, "no Hex: damage only");
    assert!(half > plain && c50 && !p50, "50 Hex: more damage and Cursed");
    assert!(full > half && c100 && p100 && left == 0, "100 Hex: most damage, Cursed, Petrified, spent");
    println!("mage detonate: {plain} at 0 Hex, {half} at 50 (Cursed), {full} at 100 (Cursed + Petrified)");
}

#[test]
fn mage_orb_styles_detonate_hex_with_their_rider() {
    let mut s = styled(MAGE, 1, 6);
    s.cast(1, 12);
    assert!(s.mon_has(status::EXPOSED));
    let mut s = styled(MAGE, 2, 6);
    s.cast(1, 12);
    assert!(s.mon_has(status::TEMPORAL_SLOW));
    for style in 0..=STYLES as u8 {
        assert!(ability_style(MAGE, style).hex, "every orb detonates Hex");
    }
    println!("mage: Unravel gives Exposed, Slow Time gives Temporal Slow; all four orbs detonate Hex");
}

#[test]
fn paladin_auras_follow_and_summoner_styles_call_other_minions() {
    let mut s = styled(PALADIN, 1, 16);
    s.cast(1, 3);
    assert!(s.devices() == 1 && status::has(s.me().smask(), status::BERSERK));
    // Walk off for two seconds: the aura comes along and still beats.
    let start = s.me().pos;
    for _ in 0..60 {
        s.me().input.mv = Some(0);
        s.w.step();
    }
    let (me, aura) = (s.me().pos, s.w.devices.iter().find(|d| d.live).unwrap().pos);
    assert!(me.dist2(start) > (tiles(3) as i64).pow(2) && aura.dist2(me) < (tiles(2) as i64).pow(2));
    assert!(status::has(s.me().smask(), status::BERSERK));
    println!("paladin: Valor aura followed {} tenths of a tile and kept Berserk up", ((me.dist2(start) as f64).sqrt() / (tiles(1) as f64) * 10.0) as i32);

    let mut s = styled(PALADIN, 3, 12);
    let c = s.me();
    c.hp = c.max_hp() / 2;
    let low = c.hp;
    s.cast(1, 62);
    assert!(s.me().hp > low && status::has(s.me().smask(), status::ARMORED));
    println!("paladin: Warding aura mended {} in two seconds, Armored", s.me().hp - low);

    for (style, limit) in [(1u8, 5usize), (2, 1), (3, 2)] {
        let mut s = styled(SUMMONER, style, 5);
        let full = s.mon_hp();
        for _ in 0..limit + 1 {
            s.me().ability_cd = 0;
            s.cast(1, 2);
        }
        assert_eq!(s.devices(), limit, "style {style}");
        s.cast(0, 90);
        println!("summoner style {style} ({}): {limit} out at most, {} damage in three seconds", ability_style(SUMMONER, style).name, full - s.mon_hp());
    }
}

/// Absorb shields (`Ability::ward`): Bulwark puts a shield in front of health. Damage empties
/// the shield first, what is left over reaches health, and the effect ends with the shield.
#[test]
fn knight_bulwark_is_a_shield_that_soaks_damage_first() {
    let mut s = styled(KNIGHT, 1, 12);
    // Placed by hand, the scene's character is untouchable for two seconds, as after a portal.
    s.cast(0, 70);
    s.cast(1, 2);
    let (hp, ward) = (s.me().hp, s.me().ward);
    assert!(ward > 0 && status::has(s.me().smask(), status::WARDED), "shield {ward}");
    assert_eq!(hp, s.me().max_hp(), "a shield heals nothing");
    let def = s.me().stats[lw_kernel::class::DEF] as i32;
    // A hit smaller than the shield: health untouched.
    let small = ward / 2 + def;
    s.w.wound(s.id, small);
    let left = s.me().ward;
    assert!(left > 0 && left < ward && s.me().hp == hp, "{ward} -> {left}");
    // A hit larger than what is left: the rest reaches health and the effect is gone.
    s.w.wound(s.id, left + 50 + def);
    assert!(s.me().hp < hp && s.me().ward == 0 && !status::has(s.me().smask(), status::WARDED));
    println!("knight Bulwark: a shield of {ward}; {} health lost to a hit {} over it", hp - s.me().hp, 50);

    // Shields do not add up, and time ends one that was never hit.
    let mut s = styled(KNIGHT, 1, 12);
    s.cast(1, 2);
    let one = s.me().ward;
    s.me().ability_cd = 0;
    s.cast(1, 2);
    assert_eq!(s.me().ward, one);
    s.cast(0, 30 * 7);
    assert!(!status::has(s.me().smask(), status::WARDED));
    let hp = s.me().hp;
    s.w.wound(s.id, 60);
    let c = s.me();
    assert!(c.hp < hp, "an ended shield soaks nothing: {hp} -> {}, ward {}, mask {:b}", c.hp, c.ward, c.smask());
}

/// Hold to channel (`Ability::channel`): Storm strikes again and again while the key is
/// down, paying each time, and the cooldown starts when the key is let go.
#[test]
fn sorcerer_storm_and_bard_song_last_as_long_as_the_key_is_held() {
    let a = ability_style(SORCERER, 1);
    let mut s = styled(SORCERER, 1, 6);
    let full = s.mon_hp();
    s.cast(1, 20);
    let tap = full - s.mon_hp();
    assert!(tap > 0 && s.me().ability_cd > 0, "a tap strikes once and the cooldown runs");

    let mut s = styled(SORCERER, 1, 6);
    let mut spent = 0;
    for _ in 0..90 {
        let c = s.me();
        c.input.ability = true;
        let before = c.mp;
        s.w.step();
        spent += (before - s.me().mp).max(0);
    }
    let held = full - s.mon_hp();
    assert!(status::has(s.me().smask(), status::SLOWED), "channelling slows the caster");
    assert!(held > tap * 6, "three seconds held: {held} against {tap} for a tap");
    assert!(spent >= a.cost as i32 * 6, "each strike is paid for: {spent} mana");
    assert!(s.me().ability_cd <= a.channel);
    s.me().input.ability = false;
    s.w.step();
    assert!(s.me().ability_cd > a.channel, "letting go starts the cooldown: {}", s.me().ability_cd);
    println!("sorcerer Storm: {tap} for a tap, {held} for three seconds held, {spent} mana");

    // Out of mana, the channel stops by itself.
    let mut s = styled(SORCERER, 1, 6);
    s.me().mp = a.cost as i32 * 2;
    let mut casts = 0;
    for _ in 0..60 {
        let before = s.me().mp;
        s.me().input.ability = true;
        s.w.step();
        casts += (s.me().mp < before) as u32;
    }
    assert!(casts <= 3, "{casts} casts on mana for two");

    let mut s = styled(BARD, 1, 12);
    let c = s.me();
    c.hp = c.max_hp() / 4;
    let low = c.hp;
    for _ in 0..90 {
        let c = s.me();
        c.input.ability = true;
        c.mp = c.max_mp();
        s.w.step();
    }
    assert!(s.me().hp > low);
    println!("bard Song of Vigor: {} health over three seconds held", s.me().hp - low);
}

/// Mark and return (`Ability::recall`): a step leaves a mark; a fresh press while it lasts
/// steps back, free; held down it does not; and after its time the press is a new cast.
#[test]
fn witch_shadow_step_and_samurai_gale_return_to_their_mark() {
    for class in [WITCH, SAMURAI] {
        let a = ability_style(class, 1);
        let mut s = styled(class, 1, 12);
        s.me().input.reach = 24;
        s.cast(0, 70);
        let start = s.me().pos;
        s.cast(3, 0);
        let there = s.me().pos;
        assert!(there.dist2(start) >= (tiles(5) as i64).pow(2), "held for three ticks: one step, no return");
        s.cast(0, 5);
        // A step of one's own is not an arrival through a portal: no two seconds untouchable.
        assert!(!status::has(s.me().smask(), status::INVINCIBLE), "{}", a.name);
        let mp = s.me().mp;
        assert!(s.me().ability_cd > 0);
        s.me().input.ability = true;
        s.w.step();
        assert_eq!((s.me().pos, s.me().mp >= mp), (start, true), "{}: back at the mark, free, during the cooldown", a.name);
        // The mark is spent: another press during the cooldown does nothing.
        s.cast(0, 2);
        s.cast(1, 1);
        assert_eq!(s.me().pos, start);

        // After the mark's time, a press is a new step.
        let mut s = styled(class, 1, 12);
        s.me().input.reach = 24;
        s.cast(1, a.recall as u32 * 3 + 5);
        let there = s.me().pos;
        s.me().ability_cd = 0;
        s.cast(1, 1);
        assert!(s.me().pos.x > there.x, "{}: a second step, not a return", a.name);
        println!("{}: steps {} tiles, returns within {} s", a.name, a.blink / tiles(1), a.recall / 10);
    }
}

