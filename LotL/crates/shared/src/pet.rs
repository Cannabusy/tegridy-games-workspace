//! Pets: eggs, the incubator, and the companions that hatch from them.
//!
//! Rules both ends need live here: the species and their looks, the five rarities, the eight
//! abilities a pet can roll and how strong each is, what the Pet Sitter charges, and the two
//! encodings of a character's pets (the save line and the wire message). The kernel owns the
//! rolls and the effects (`lw_kernel::pets`); the client draws and explains.
//!
//! A pet is a species (only its look), a rarity (how many abilities and how strong), a level
//! (raised at the Pet Sitter) and up to three abilities, each a kind and a quality roll. Eggs
//! drop from monsters (more often from strong ones and bosses) or are bought from the Pet
//! Sitter, and hatch in the incubator beside her.

use crate::fx::{sq, tiles, tenths, Fx, ONE, V2};
use crate::rng::{below, mix};

// ---- Rarity ------------------------------------------------------------------------------------

pub const RARITIES: usize = 5;
pub const RARITY_NAMES: [&str; RARITIES] = ["Common", "Uncommon", "Rare", "Legendary", "Divine"];
pub const RARITY_COLOR: [u32; RARITIES] = [0xC9CED6, 0x7FE07A, 0x5FB4FF, 0xC48BFF, 0xFFC93A];
/// Abilities a pet of each rarity hatches with: the second opens at Uncommon, the third at
/// Legendary.
pub const RARITY_SLOTS: [usize; RARITIES] = [1, 2, 2, 3, 3];
/// Strength of every ability, in percent, by rarity.
pub const RARITY_PCT: [i32; RARITIES] = [100, 120, 145, 175, 210];
/// What the Pet Sitter asks for an egg of each rarity.
pub const EGG_PRICE: [i64; RARITIES] = [30_000, 100_000, 400_000, 1_500_000, 6_000_000];
/// Egg looks (rows of the egg sheet) for each rarity, by family (`EGG_FAMILIES`): a scaly
/// dinosaur egg, a soft cat egg, a plain animal egg, and a bright mystery egg that can hatch
/// any of them (Austin 2026-12-18). Eggs saved with any other picture count as mystery eggs.
pub const EGG_LOOKS: [[u8; 4]; RARITIES] = [[11, 1, 21, 3], [8, 23, 22, 2], [29, 25, 15, 17], [16, 13, 9, 24], [14, 30, 12, 18]];

// ---- Species -----------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    /// One of the pet cat sheets (`pets/cat-N-<clip>.png`): side-on, animated.
    Cat(u8),
    /// An eight-facing animal (`pets/<BEASTS[n]>-<clip>.png`): the dinosaurs and the animals
    /// of the mega pack. Clips idle, walk, run, attack.
    Beast(u8),
    /// A side-on animal (`pets/side-<SIDES[n].0>-<clip>.png`), facing right, flipped for left:
    /// bunnies and the otter. Clips idle and run, sometimes sleep.
    Side(u8),
    /// A species no longer hatched (the old low-resolution birds). Saved pets of it are
    /// turned into a live species of the same rarity when they load (`live`).
    Retired,
}

pub struct Species {
    pub name: &'static str,
    /// The lowest rarity it hatches at. Eggs of that rarity or one above can hold it.
    pub rarity: u8,
    pub look: Look,
}

const fn retired(name: &'static str, rarity: u8) -> Species {
    Species { name, rarity, look: Look::Retired }
}

const fn cat(name: &'static str, rarity: u8, n: u8) -> Species {
    Species { name, rarity, look: Look::Cat(n) }
}

const fn beast(name: &'static str, rarity: u8, n: u8) -> Species {
    Species { name, rarity, look: Look::Beast(n) }
}

const fn side(name: &'static str, rarity: u8, n: u8) -> Species {
    Species { name, rarity, look: Look::Side(n) }
}

/// Side-on sheets by `Look::Side` number: name, and whether it has a sleep clip.
pub const SIDES: [(&str, bool); 8] = [
    ("brown-bunny", false), ("grey-bunny", false), ("white-bunny", false), ("black-bunny", false),
    ("patchy-bunny", false), ("fae-bunny", false), ("demon-bunny", false), ("otter", true),
];

/// The eight-facing sheets, by `Look::Beast` number: `pets/<name>-idle|walk|run|attack.png`.
/// Add at the end.
pub const BEASTS: [&str; 44] = [
    "dino-gallimimus", "dino-green-raptor", "dino-velociraptor", "dino-crocodile", "dino-parasaurolophus", "dino-blue-raptor",
    "dino-dilophosaurus", "dino-stegosaurus", "dino-red-raptor", "dino-triceratops", "dino-brachiosaurus", "dino-t-rex",
    "dino-armored-t-rex", "dino-armored-triceratops",
    // 14 on: the mega pack.
    "beast-pig", "beast-sheep", "beast-penguin", "beast-turtle", "beast-monkey", "beast-husky",
    "beast-golden-retriever", "beast-shepherd-dog", "beast-boar", "beast-deer", "beast-alpaca", "beast-ram", "beast-ostrich",
    "beast-grey-wolf", "beast-brown-bear", "beast-chimp", "beast-stag", "beast-lioness", "beast-jaguar", "beast-zebra",
    "beast-tiger", "beast-lion", "beast-polar-bear", "beast-grizzly", "beast-rhino", "beast-arabian-horse", "beast-white-tiger",
    "beast-dire-wolf", "beast-mammoth", "beast-elephant",
];

/// Every species, by id. Ids are saved: add new ones at the end, never reorder. The first
/// thirty were mostly birds, now retired.
pub const SPECIES: [Species; 82] = [
    retired("Chick", 0),
    retired("Sparrow", 0),
    retired("Pigeon", 0),
    retired("Duck", 0),
    retired("Robin", 0),
    cat("Ginger Cat", 0, 1),
    cat("Tabby Cat", 0, 6),
    retired("Blue Jay", 1),
    retired("Cardinal", 1),
    retired("Parakeet", 1),
    retired("Gosling", 1),
    cat("Shadow Cat", 1, 2),
    retired("Red Hen", 1),
    retired("Toucan", 2),
    retired("Cockatiel", 2),
    retired("Lovebird", 2),
    retired("Baby Penguin", 2),
    retired("Barn Owl", 2),
    cat("Siamese Cat", 2, 3),
    retired("Hawk", 3),
    retired("Crow", 3),
    retired("Peacock", 3),
    retired("Flamingo", 3),
    cat("Snowpuff Cat", 3, 5),
    retired("Bald Eagle", 4),
    retired("Shoebill", 4),
    retired("Cassowary", 4),
    retired("Swan", 4),
    cat("Sphynx Cat", 4, 4),
    retired("Woodpecker", 3),
    beast("Gallimimus", 0, 0),
    beast("Green Raptor", 0, 1),
    beast("Velociraptor", 1, 2),
    beast("Crocodile", 1, 3),
    beast("Parasaurolophus", 1, 4),
    beast("Blue Raptor", 2, 5),
    beast("Dilophosaurus", 2, 6),
    beast("Stegosaurus", 2, 7),
    beast("Red Raptor", 3, 8),
    beast("Triceratops", 3, 9),
    beast("Brachiosaurus", 3, 10),
    beast("T-Rex", 4, 11),
    beast("Armored T-Rex", 4, 12),
    beast("Armored Triceratops", 4, 13),
    beast("Piglet", 0, 14),
    beast("Lamb", 0, 15),
    beast("Penguin", 0, 16),
    beast("Turtle", 0, 17),
    beast("Monkey", 0, 18),
    side("Brown Bunny", 0, 0),
    side("Grey Bunny", 0, 1),
    side("White Bunny", 0, 2),
    side("Black Bunny", 0, 3),
    beast("Husky", 1, 19),
    beast("Golden Retriever", 1, 20),
    beast("Shepherd Dog", 1, 21),
    beast("Boar", 1, 22),
    beast("Deer", 1, 23),
    beast("Alpaca", 1, 24),
    beast("Ram", 1, 25),
    beast("Ostrich", 1, 26),
    side("Otter", 1, 7),
    side("Patchy Bunny", 1, 4),
    beast("Grey Wolf", 2, 27),
    beast("Brown Bear", 2, 28),
    beast("Chimp", 2, 29),
    beast("Stag", 2, 30),
    beast("Lioness", 2, 31),
    beast("Jaguar", 2, 32),
    beast("Zebra", 2, 33),
    side("Fae Bunny", 2, 5),
    beast("Tiger", 3, 34),
    beast("Lion", 3, 35),
    beast("Polar Bear", 3, 36),
    beast("Grizzly", 3, 37),
    beast("Rhino", 3, 38),
    beast("Arabian Horse", 3, 39),
    side("Demon Bunny", 3, 6),
    beast("White Tiger", 4, 40),
    beast("Dire Wolf", 4, 41),
    beast("Mammoth", 4, 42),
    beast("Elephant", 4, 43),
];

/// A species that still hatches in place of `id`: itself, or for a retired one a live
/// species of the same rarity (always the same one for the same id).
pub fn live(id: u8) -> u8 {
    let s = species(id);
    if s.look != Look::Retired {
        return id % SPECIES.len() as u8;
    }
    let pool: Vec<u8> = (0..SPECIES.len() as u8).filter(|&i| species(i).rarity == s.rarity && species(i).look != Look::Retired).collect();
    pool[id as usize % pool.len()]
}

pub fn species(id: u8) -> &'static Species {
    &SPECIES[id as usize % SPECIES.len()]
}

// ---- Abilities ---------------------------------------------------------------------------------

pub const NO_ABILITY: u8 = 0;
pub const MEND: u8 = 1;
pub const FOCUS: u8 = 2;
pub const POUNCE: u8 = 3;
pub const VOLLEY: u8 = 4;
pub const GUARD: u8 = 5;
/// Retired: kills give no gold any more. A saved Fortune loads as Static (`Book::load`).
pub const FORTUNE: u8 = 6;
pub const INSIGHT: u8 = 7;
pub const FORAGER: u8 = 8;
pub const BARRAGE: u8 = 9;
pub const STATIC: u8 = 10;
pub const FURY: u8 = 11;
pub const ABILITY_KINDS: u8 = 11;

pub struct AbilityDef {
    pub name: &'static str,
    /// What it does, with `{}` where its strength goes.
    pub text: &'static str,
    /// Base strength before quality, rarity and level.
    pub base: i32,
    /// Ticks between uses (0: always on).
    pub period: u16,
    pub color: u32,
}

pub const ABILITIES: [AbilityDef; ABILITY_KINDS as usize + 1] = [
    AbilityDef { name: "", text: "", base: 0, period: 0, color: 0 },
    AbilityDef { name: "Mend", text: "Heals you {}% of your health every 5 s when hurt", base: 40, period: 150, color: 0x9DFF7A },
    AbilityDef { name: "Focus", text: "Restores {}% of your mana every 5 s", base: 50, period: 150, color: 0x5FB4FF },
    AbilityDef { name: "Pounce", text: "Strikes a close enemy for {} every second", base: 100, period: 30, color: 0xFF9A3A },
    AbilityDef { name: "Volley", text: "Shoots an enemy up to 8 tiles away for {} every 1.5 s", base: 80, period: 45, color: 0xFFE066 },
    AbilityDef { name: "Guard", text: "Takes {}% off every hit you take", base: 50, period: 0, color: 0xB6CAD8 },
    AbilityDef { name: "Fortune", text: "Retired", base: 0, period: 0, color: 0xFFC93A },
    AbilityDef { name: "Insight", text: "Kills give {}% more experience", base: 100, period: 0, color: 0xC48BFF },
    AbilityDef { name: "Forager", text: "Eggs drop {}% more often", base: 400, period: 0, color: 0xFF8FC8 },
    AbilityDef { name: "Barrage", text: "Fires three shots at an enemy up to 5 tiles away for {} each every 1.2 s", base: 55, period: 36, color: 0xFF6A4A },
    AbilityDef { name: "Static", text: "Zaps every enemy within 2 tiles for {} every 2 s, with a chance to stun", base: 70, period: 60, color: 0x7FE8FF },
    AbilityDef { name: "Rising Fury", text: "Charges while you stand still; moving again releases a blast for up to {} on enemies within 3 tiles", base: 320, period: 0, color: 0xFF4AA0 },
];

pub fn ability(kind: u8) -> &'static AbilityDef {
    &ABILITIES[(kind as usize).min(ABILITY_KINDS as usize)]
}

pub const MAX_ABILITIES: usize = 3;
pub const MAX_LEVEL: u8 = 10;
pub const MAX_PETS: usize = 30;
pub const MAX_EGGS: usize = 30;
/// Seconds an egg takes in the incubator. 60 while the feature is being tried out.
pub const HATCH_SECS: u32 = 60;
/// A close enemy for Pounce, and how far Volley reaches, from the owner.
pub const POUNCE_REACH: Fx = tenths(30);
pub const VOLLEY_REACH: Fx = tiles(8);
pub const BARRAGE_REACH: Fx = tiles(5);
pub const STATIC_REACH: Fx = tiles(2);
pub const FURY_REACH: Fx = tiles(3);
/// Ticks of standing still for a full Rising Fury charge, and the least that releases one.
pub const FURY_FULL: u16 = 150;
pub const FURY_MIN: u16 = 30;
/// How near the Pet Sitter one must stand to deal with her.
pub const SITTER_REACH: Fx = tenths(35);

/// The Pet Sitter and her incubator stand in every player's hideout, east of the concrete
/// square, in tiles from the hideout pocket's corner (see `town::ROOM`).
pub const SITTER_SPOT: (i32, i32) = (25, 23);
pub const INCUBATOR_SPOT: (i32, i32) = (28, 23);

fn hideout_spot(t: &crate::terrain::Terrain, (x, y): (i32, i32)) -> V2 {
    let (px, py) = t.pockets[t.hideout_slot()].corner;
    V2::new(tiles(px + x) + ONE / 2, tiles(py + y) + ONE / 2)
}

/// Where the Pet Sitter stands.
pub fn sitter(t: &crate::terrain::Terrain) -> V2 {
    hideout_spot(t, SITTER_SPOT)
}

/// Where her incubator stands.
pub fn incubator(t: &crate::terrain::Terrain) -> V2 {
    hideout_spot(t, INCUBATOR_SPOT)
}

/// Is `p` in the hideout and in reach of the incubator? (The Pet Sitter herself is retired:
/// the incubator does all she did.)
pub fn at_pets(t: &crate::terrain::Terrain, p: V2) -> bool {
    t.in_hideout(p) && p.dist2(incubator(t)) <= sq(SITTER_REACH)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Egg {
    pub rarity: u8,
    /// Which picture: a row of the egg sheet, one of its rarity's `EGG_LOOKS`. Its place in
    /// that row is the egg's family (`Egg::family`).
    pub look: u8,
}

// ---- Egg families (Austin 2026-12-18: each egg's picture hints at what it hatches) ----------

/// What an egg can hatch, by the place of its picture in `EGG_LOOKS`: dinosaurs, cats, other
/// animals, or any of them (a mystery egg: the Pet Sitter's, the Market's, rewards, and every
/// egg from before families).
pub const EGG_FAMILIES: usize = 4;
pub const FAMILY_DINO: u8 = 0;
pub const FAMILY_CAT: u8 = 1;
pub const FAMILY_ANIMAL: u8 = 2;
pub const FAMILY_ANY: u8 = 3;
/// For tooltips: "Hatches a dinosaur" and so on.
pub const FAMILY_HATCHES: [&str; EGG_FAMILIES] = ["Hatches a dinosaur", "Hatches a cat", "Hatches an animal", "Hatches any pet"];

impl Egg {
    /// An egg of `rarity` and `family`, drawn with that family's picture.
    pub fn of(rarity: u8, family: u8) -> Egg {
        Egg { rarity, look: family_look(rarity, family) }
    }

    /// Its family: where its picture sits in its rarity's `EGG_LOOKS` (any other: any).
    pub fn family(&self) -> u8 {
        EGG_LOOKS[(self.rarity as usize).min(RARITIES - 1)].iter().position(|&l| l == self.look).map_or(FAMILY_ANY, |f| f as u8)
    }
}

/// The picture of an egg of `rarity` and `family`.
pub fn family_look(rarity: u8, family: u8) -> u8 {
    EGG_LOOKS[(rarity as usize).min(RARITIES - 1)][(family as usize).min(EGG_FAMILIES - 1)]
}

/// A species' family, for eggs: the dinosaurs, the cats, and every other animal.
pub fn species_family(id: u8) -> u8 {
    match species(id).look {
        Look::Cat(_) => FAMILY_CAT,
        Look::Beast(n) if n < 14 => FAMILY_DINO,
        _ => FAMILY_ANIMAL,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Skill {
    pub kind: u8,
    /// Quality, 0..=100: how good this roll of the ability is.
    pub quality: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Pet {
    pub species: u8,
    pub rarity: u8,
    pub level: u8,
    pub skills: [Skill; MAX_ABILITIES],
}

impl Pet {
    pub fn name(&self) -> &'static str {
        species(self.species).name
    }

    /// How strong ability `kind` is on this pet: the sum over its skills of that kind (a pet
    /// never rolls a kind twice, so it is one skill or none), as `base x quality x rarity x
    /// level`, in the ability's own units (tenths of a percent, or damage before the owner's
    /// level is added). 0 when it does not have it.
    pub fn power(&self, kind: u8) -> i32 {
        self.skills.iter().filter(|s| s.kind == kind && kind != NO_ABILITY).map(|s| skill_power(s, self.rarity, self.level)).sum()
    }

    pub fn skill_count(&self) -> usize {
        self.skills.iter().filter(|s| s.kind != NO_ABILITY).count()
    }
}

/// `base x (50 + quality)% x rarity% x (100 + 10 per level above 1)%`.
pub fn skill_power(s: &Skill, rarity: u8, level: u8) -> i32 {
    let base = ability(s.kind).base as i64;
    let q = 50 + s.quality.min(100) as i64;
    let r = RARITY_PCT[(rarity as usize).min(RARITIES - 1)] as i64;
    let l = 100 + 10 * (level.max(1) as i64 - 1);
    (base * q * r * l / 1_000_000) as i32
}

/// The damage of an attacking ability (Pounce, Volley, Barrage, Static, Rising Fury) for an
/// owner of this level.
pub fn strike_damage(power: i32, owner_level: u16) -> i32 {
    // Power is in tenths; the owner's level adds a little so a pet keeps up with its hunter.
    (power / 10 + owner_level as i32).max(1)
}

/// A percentage ability (Mend, Focus, Guard, Insight, Forager) in whole percent.
pub fn percent(power: i32) -> i32 {
    power / 10
}

/// The words for one skill, with its number in, for a pet of this rarity and level.
pub fn describe(s: &Skill, rarity: u8, level: u8, owner_level: u16) -> String {
    let def = ability(s.kind);
    let p = skill_power(s, rarity, level);
    let n = match s.kind {
        POUNCE | VOLLEY | BARRAGE | STATIC | FURY => strike_damage(p, owner_level).to_string(),
        GUARD => percent(p).min(GUARD_CAP).to_string(),
        _ => percent(p).to_string(),
    };
    def.text.replacen("{}", &n, 1)
}

/// Guard never takes off more than this, in percent.
pub const GUARD_CAP: i32 = 30;

/// Gold to raise a pet from `level` to the next.
pub fn upgrade_price(rarity: u8, level: u8) -> i64 {
    40 * crate::town::GOLD_SCALE * (level as i64 * level as i64) * (rarity as i64 + 1)
}

/// Gold to roll all of a pet's abilities again.
pub fn reroll_price(rarity: u8) -> i64 {
    150 * crate::town::GOLD_SCALE * (rarity as i64 + 1) * (rarity as i64 + 1)
}

/// Hatch an egg: which species, at which rarity, with which abilities. A pure function of
/// the egg and a roll, so the kernel can hatch deterministically.
pub fn hatch(egg: Egg, r: u64) -> Pet {
    hatch_with(egg, r, HatchUp::Live)
}

/// `hatch` under a hatching-up rule (`EggConfig::hatch_up`). The same roll in every case, so
/// `HatchUp::Live` hatches exactly what `hatch` always did.
pub fn hatch_with(egg: Egg, r: u64, up: HatchUp) -> Pet {
    // One in twelve hatch a rarity better than their egg (live).
    let rarity = hatched_rarity(egg.rarity, r, up);
    let pool: Vec<u8> = (0..SPECIES.len() as u8).filter(|&i| species(i).look != Look::Retired && (species(i).rarity == rarity || species(i).rarity + 1 == rarity)).collect();
    // A family egg hatches one of its family (any, if its family has none at this rarity).
    let family = egg.family();
    let kin: Vec<u8> = pool.iter().copied().filter(|&i| family == FAMILY_ANY || species_family(i) == family).collect();
    let pool = if !kin.is_empty() { kin } else if pool.is_empty() { vec![0] } else { pool };
    let species = pool[below(mix(r ^ 0x5EED), pool.len() as u32) as usize];
    let mut pet = Pet { species, rarity, level: 1, skills: [Skill::default(); MAX_ABILITIES] };
    roll_skills(&mut pet, mix(r ^ 0xAB1));
    pet
}

/// The rarity an egg of `egg` hatches at under rule `up`, for roll `r` (`hatch_with`).
pub fn hatched_rarity(egg: u8, r: u64, up: HatchUp) -> u8 {
    let lucky = below(r, 12) == 0;
    let top = match up {
        HatchUp::Live => RARITIES as u8 - 1,
        HatchUp::NoDivine => RARITIES as u8 - 2,
        HatchUp::Off => 0,
    };
    let rarity = egg.min(RARITIES as u8 - 1);
    if lucky && rarity < top { rarity + 1 } else { rarity }
}

/// Roll a pet's abilities afresh: as many as its rarity gives, all different kinds.
pub fn roll_skills(pet: &mut Pet, mut r: u64) {
    let n = RARITY_SLOTS[(pet.rarity as usize).min(RARITIES - 1)];
    pet.skills = [Skill::default(); MAX_ABILITIES];
    for i in 0..n {
        loop {
            r = mix(r);
            let kind = 1 + below(r, ABILITY_KINDS as u32) as u8;
            if kind != FORTUNE && pet.skills[..i].iter().all(|s| s.kind != kind) {
                pet.skills[i] = Skill { kind, quality: below(mix(r ^ 0x9A), 101) as u8 };
                break;
            }
        }
    }
}

/// The rarity of an egg found on a kill: stronger monsters, and bosses, find better eggs.
pub fn found_rarity(tier: u8, boss: bool, r: u64) -> u8 {
    let x = below(r, 1000) + 60 * tier as u32 + if boss { 300 } else { 0 };
    match x {
        0..=699 => 0,
        700..=899 => 1,
        900..=1019 => 2,
        1020..=1099 => 3,
        _ => 4,
    }
}

/// Chance of an egg on a kill, per 10,000, before Forager.
pub fn egg_chance(tier: u8, boss: bool) -> u32 {
    if boss { 2500 } else { 40 + 30 * tier as u32 }
}

// ---- Egg configurations (Register 3 S46, experimental, off by default) -------------------------
//
// Austin's directive of 2026-12-15 §3: Formula C as an experimental egg configuration, scaled
// by encounter danger; Legendary and Divine eggs out of the incubator as an option; hatching up
// capped or off as an option. A world runs `EGG_LIVE` (today's rules, every roll as before)
// unless the server is started with `--egg-formula-c`, `--egg-incubator-top=<rarity>` or
// `--egg-hatch-up=<live|no-divine|off>` (`World::egg_cfg`). Each is its own switch so its impact
// can be measured on its own. None is approved for production.

/// Which egg formula a kill rolls.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EggFormula {
    /// Today's: `egg_chance(tier)` and `found_rarity(tier)`, by the monster's tier.
    Live,
    /// Formula C (docs/pet-economy-investigation.md §8): a weighted tilt by encounter danger,
    /// Divine possible everywhere and never above 1.74% of ordinary eggs (2.86% of a boss's);
    /// the egg chance grows to danger 10 and then stays (`c_egg_chance`, `c_quality`).
    C,
    /// Formula D (Austin 2026-12-16: "divine and legendary eggs should be incredibly rare
    /// too"): Formula C's chance and Uncommon/Rare shares, with Legendary and Divine cut to
    /// `D_QUALITY` (Legendary 0.01% to 0.2%, Divine 0.0001% to 0.03% of eggs, danger 1 to 20;
    /// bosses `C_BOSS_LEAD` dangers up). Candidate, off (`--egg-formula-d`).
    D,
}

/// How hatching up (one egg in twelve hatches a rarity higher) works.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HatchUp {
    /// Today's: any egg below Divine may hatch one rarity higher.
    Live,
    /// Capped: never up into Divine (a Legendary egg always hatches Legendary).
    NoDivine,
    /// Off: every egg hatches at its own rarity.
    Off,
}

pub const HATCH_UPS: [(&str, HatchUp); 3] = [("live", HatchUp::Live), ("no-divine", HatchUp::NoDivine), ("off", HatchUp::Off)];

/// An egg configuration. Three switches, each measured on its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EggConfig {
    pub formula: EggFormula,
    /// The rarest egg the Pet Sitter sells (4: Divine, today). 2 takes Legendary and Divine
    /// out of the incubator.
    pub incubator_top: u8,
    pub hatch_up: HatchUp,
    /// The rarest egg a guaranteed reward gives (battle pass, login calendar; REV-011,
    /// `--egg-guaranteed-top=<rarity>`): rarer eggs there come as this rarity. 4 today.
    pub guaranteed_top: u8,
}

/// Today's rules.
pub const EGG_LIVE: EggConfig = EggConfig { formula: EggFormula::Live, incubator_top: RARITIES as u8 - 1, hatch_up: HatchUp::Live, guaranteed_top: RARITIES as u8 - 1 };

impl Default for EggConfig {
    fn default() -> Self {
        EGG_LIVE
    }
}

impl EggConfig {
    /// Whether the Pet Sitter sells an egg of `rarity`.
    pub fn sells(&self, rarity: u8) -> bool {
        (rarity as usize) < RARITIES && rarity <= self.incubator_top
    }

    pub fn is_live(&self) -> bool {
        *self == EGG_LIVE
    }

    /// For logs and the audit package.
    pub fn describe(&self) -> String {
        let f = match self.formula {
            EggFormula::Live => "live formula (by tier)",
            EggFormula::C => "Formula C (by danger, experimental)",
            EggFormula::D => "Formula D (by danger, Legendary and Divine incredibly rare, experimental)",
        };
        let up = HATCH_UPS.iter().find(|(_, h)| *h == self.hatch_up).map_or("?", |(n, _)| n);
        format!(
            "{f}; incubator sells up to {}; hatch up {up}; guaranteed eggs up to {}",
            RARITY_NAMES[(self.incubator_top as usize).min(RARITIES - 1)],
            RARITY_NAMES[(self.guaranteed_top as usize).min(RARITIES - 1)]
        )
    }

    /// What the client is told (appended to `S_PETBOOK`): the incubator's top rarity in the low
    /// nibble, the guaranteed rewards' top in the high one. An old server sends none: live.
    pub fn client_byte(&self) -> u8 {
        self.incubator_top.min(15) | self.guaranteed_top.min(15) << 4
    }

    /// The other side of `client_byte` (only the two tops; the client rolls nothing).
    pub fn from_client_byte(b: Option<u8>) -> EggConfig {
        match b {
            Some(b) => EggConfig { incubator_top: (b & 15).min(RARITIES as u8 - 1), guaranteed_top: (b >> 4).min(RARITIES as u8 - 1), ..EGG_LIVE },
            None => EGG_LIVE,
        }
    }

    /// A kill's egg, if any: `tier` and `danger` are the monster's (`Monster::tier`, and
    /// `Monster::danger` or its tier when higher), `forager` the killer's active pet's Forager
    /// bonus in percent. One roll `r` decides whether (`below(r, 10_000)`), and `mix(r)` which
    /// rarity, under either formula.
    pub fn kill_egg(&self, tier: u8, danger: u8, boss: bool, forager: u32, r: u64) -> Option<u8> {
        match self.formula {
            EggFormula::Live => (below(r, 10_000) < egg_chance(tier, boss) * (100 + forager) / 100).then(|| found_rarity(tier, boss, mix(r))),
            EggFormula::C => (below(r, 10_000) < c_egg_chance(danger, boss) * (100 + forager) / 100).then(|| c_found_rarity(danger, boss, mix(r))),
            EggFormula::D => (below(r, 10_000) < c_egg_chance(danger, boss) * (100 + forager) / 100).then(|| d_found_rarity(danger, boss, mix(r))),
        }
    }

    /// `kill_egg` under `--fewer-drops` (ECON-BASE, off): `keep` percent of the eggs, each
    /// 100/`keep` times likelier Legendary or Divine, so those per kill stay. Formula D only
    /// (what the private server runs); other formulas and `keep` 100 are `kill_egg` exactly.
    pub fn kill_egg_thinned(&self, tier: u8, danger: u8, boss: bool, forager: u32, keep: u32, r: u64) -> Option<u8> {
        if keep >= 100 || keep == 0 || self.formula != EggFormula::D {
            return self.kill_egg(tier, danger, boss, forager, r);
        }
        let row = crate::progression::thin_top(d_quality(danger, boss), keep);
        (below(r, 1_000_000) < c_egg_chance(danger, boss) * (100 + forager) / 100 * keep).then(|| {
            let mut x = below(mix(r), 1_000_000);
            for (rarity, p) in row.into_iter().enumerate() {
                if x < p {
                    return rarity as u8;
                }
                x -= p;
            }
            RARITIES as u8 - 1
        })
    }

    /// Chance of an egg on a kill, per 10,000, before Forager.
    pub fn chance(&self, tier: u8, danger: u8, boss: bool) -> u32 {
        match self.formula {
            EggFormula::Live => egg_chance(tier, boss),
            EggFormula::C | EggFormula::D => c_egg_chance(danger, boss),
        }
    }
}

/// Formula C's weights: Common 10,000 flat; Uncommon 3,000 x1.08, Rare 800 x1.15, Legendary 150
/// x1.20, Divine 10 x1.25 a danger (integer thousandths, compounded from danger 1).
const C_BASE: [u64; RARITIES] = [10_000_000, 3_000_000, 800_000, 150_000, 10_000];
const C_GROWTH: [u64; RARITIES] = [1000, 1080, 1150, 1200, 1250];
/// A boss rolls Formula C's quality this many dangers up.
pub const C_BOSS_LEAD: u8 = 4;
/// Formula C's top danger (and a boss's row is at most this plus `C_BOSS_LEAD`).
pub const C_TOP: u8 = 20;

fn c_weights(d: u8) -> [u64; RARITIES] {
    let mut w = C_BASE;
    for _ in 1..d {
        for r in 0..RARITIES {
            w[r] = w[r] * C_GROWTH[r] / 1000;
        }
    }
    w
}

/// Formula C's egg rarities at `danger` (1-20; bosses four dangers up), per 10,000 eggs:
/// Uncommon and up rounded down, Common the remainder.
pub fn c_quality(danger: u8, boss: bool) -> [u32; RARITIES] {
    let d = danger.clamp(1, C_TOP) + if boss { C_BOSS_LEAD } else { 0 };
    let w = c_weights(d);
    let total: u64 = w.iter().sum();
    let mut row = [0u32; RARITIES];
    for r in 1..RARITIES {
        row[r] = (w[r] * 10_000 / total) as u32;
    }
    row[0] = 10_000 - row[1..].iter().sum::<u32>();
    row
}

/// Formula C's egg chance per 10,000 kills, before Forager: today's curve up to danger 10, then
/// flat (danger 11-20 pay in quality alone); bosses 25% everywhere.
pub fn c_egg_chance(danger: u8, boss: bool) -> u32 {
    egg_chance(danger.clamp(1, 10), boss)
}

/// Formula C's rarity for roll `r`: `below(r, 10_000)` against `c_quality`.
pub fn c_found_rarity(danger: u8, boss: bool, r: u64) -> u8 {
    let mut x = below(r, 10_000);
    for (rarity, p) in c_quality(danger, boss).into_iter().enumerate() {
        if x < p {
            return rarity as u8;
        }
        x -= p;
    }
    RARITIES as u8 - 1
}

/// Formula D's egg rarities by danger 1-24 (a boss reads `C_BOSS_LEAD` rows down), parts per
/// million of eggs: Common, Uncommon, Rare as Formula C (rounded to its 1/10,000), Legendary
/// 100 to 2,000 ppm and Divine 1 to 300 ppm over danger 1-20, geometric, continued to 24.
pub const D_QUALITY: [[u32; RARITIES]; 24] = [
    [727_799, 214_800, 57_300, 100, 1],
    [710_082, 225_700, 64_100, 117, 1],
    [691_761, 236_600, 71_500, 137, 2],
    [672_838, 247_400, 79_600, 160, 2],
    [653_409, 258_000, 88_400, 188, 3],
    [633_476, 268_400, 97_900, 220, 4],
    [613_136, 278_400, 108_200, 258, 6],
    [592_690, 287_900, 119_100, 302, 8],
    [572_036, 296_800, 130_800, 353, 11],
    [551_472, 305_000, 143_100, 413, 15],
    [531_196, 312_300, 156_000, 484, 20],
    [511_206, 318_700, 169_500, 567, 27],
    [491_900, 323_900, 183_500, 663, 37],
    [473_273, 328_000, 197_900, 777, 50],
    [455_524, 330_900, 212_600, 909, 67],
    [439_046, 332_400, 227_400, 1_064, 90],
    [423_732, 332_600, 242_300, 1_246, 122],
    [409_776, 331_500, 257_100, 1_459, 165],
    [397_370, 329_000, 271_700, 1_708, 222],
    [386_700, 325_100, 285_900, 2_000, 300],
    [377_653, 320_000, 299_600, 2_342, 405],
    [370_412, 313_600, 312_700, 2_741, 547],
    [364_752, 306_200, 325_100, 3_210, 738],
    [360_945, 297_700, 336_600, 3_758, 997],
];

/// Formula D's egg rarities at `danger` (1-20; bosses four dangers up), parts per million.
pub fn d_quality(danger: u8, boss: bool) -> [u32; RARITIES] {
    let d = danger.clamp(1, C_TOP) + if boss { C_BOSS_LEAD } else { 0 };
    D_QUALITY[d as usize - 1]
}

/// Formula D's rarity for roll `r`: `below(r, 1_000_000)` against `d_quality`.
pub fn d_found_rarity(danger: u8, boss: bool, r: u64) -> u8 {
    let mut x = below(r, 1_000_000);
    for (rarity, p) in d_quality(danger, boss).into_iter().enumerate() {
        if x < p {
            return rarity as u8;
        }
        x -= p;
    }
    RARITIES as u8 - 1
}

pub fn egg_look(rarity: u8, r: u64) -> u8 {
    let looks = &EGG_LOOKS[(rarity as usize).min(RARITIES - 1)];
    looks[below(r, looks.len() as u32) as usize]
}

// ---- A character's pets ------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Book {
    pub eggs: Vec<Egg>,
    /// The egg in the incubator, and the tick it hatches on.
    pub incubating: Option<Egg>,
    pub hatch_at: u32,
    pub pets: Vec<Pet>,
    /// Which pet follows its owner, if any.
    pub active: Option<u8>,
    /// Goes up whenever anything here changes: the client is sent the book again.
    pub rev: u32,
    /// Ticks until each of the active pet's abilities can act again (not saved).
    pub cd: [u16; MAX_ABILITIES],
    /// Rising Fury: ticks its owner has stood still, and where (not saved).
    pub charge: u16,
    pub still_at: V2,
}

impl Book {
    pub fn active_pet(&self) -> Option<&Pet> {
        self.active.and_then(|i| self.pets.get(i as usize))
    }

    pub fn is_empty(&self) -> bool {
        self.eggs.is_empty() && self.incubating.is_none() && self.pets.is_empty()
    }

    /// The save field's value: `active;incubator;eggs;pets`, nothing but digits and
    /// punctuation. `secs_left` is how long the incubating egg still needs.
    pub fn save(&self, secs_left: u32) -> String {
        let active = self.active.map_or(String::new(), |a| a.to_string());
        let inc = self.incubating.map_or(String::new(), |e| format!("{}.{}.{}", e.rarity, e.look, secs_left));
        let eggs: Vec<String> = self.eggs.iter().map(|e| format!("{}.{}", e.rarity, e.look)).collect();
        let pets: Vec<String> = self
            .pets
            .iter()
            .map(|p| {
                let mut s = format!("{}.{}.{}", p.species, p.rarity, p.level);
                for k in &p.skills {
                    s += &format!(".{}.{}", k.kind, k.quality);
                }
                s
            })
            .collect();
        format!("1;{active};{inc};{};{}", eggs.join(","), pets.join(","))
    }

    /// Read a save field back; returns the book and the seconds its incubating egg still
    /// needs. Anything that does not make sense is dropped rather than trusted.
    pub fn load(v: &str) -> (Book, u32) {
        let mut b = Book::default();
        let mut secs = 0;
        let parts: Vec<&str> = v.split(';').collect();
        if parts.len() < 5 || parts[0] != "1" {
            return (b, 0);
        }
        let nums = |s: &str| -> Vec<u32> { s.split('.').map(|x| x.parse().unwrap_or(0)).collect() };
        let egg = |n: &[u32]| Egg { rarity: (n[0] as u8).min(RARITIES as u8 - 1), look: (n[1] as u8).min(31) };
        if !parts[2].is_empty() {
            let n = nums(parts[2]);
            if n.len() >= 3 {
                b.incubating = Some(egg(&n));
                secs = n[2].min(HATCH_SECS);
            }
        }
        for e in parts[3].split(',').filter(|s| !s.is_empty()).take(MAX_EGGS) {
            let n = nums(e);
            if n.len() >= 2 {
                b.eggs.push(egg(&n));
            }
        }
        for p in parts[4].split(',').filter(|s| !s.is_empty()).take(MAX_PETS) {
            let n = nums(p);
            if n.len() < 3 + 2 * MAX_ABILITIES {
                continue;
            }
            let mut pet = Pet { species: live((n[0] as usize % SPECIES.len()) as u8), rarity: (n[1] as u8).min(RARITIES as u8 - 1), level: (n[2] as u8).clamp(1, MAX_LEVEL), skills: [Skill::default(); MAX_ABILITIES] };
            for (i, s) in pet.skills.iter_mut().enumerate() {
                let kind = n[3 + 2 * i] as u8;
                if kind <= ABILITY_KINDS {
                    let kind = if kind == FORTUNE { STATIC } else { kind };
                    *s = Skill { kind, quality: (n[4 + 2 * i] as u8).min(100) };
                }
            }
            b.pets.push(pet);
        }
        b.active = parts[1].parse::<u8>().ok().filter(|&a| (a as usize) < b.pets.len());
        (b, secs)
    }

    /// The owner's pet message: `op, active (255 none), incubating rarity (255 none), its
    /// look, seconds left (u16), egg count, eggs (rarity, look), pet count, pets (species,
    /// rarity, level, then kind and quality of three abilities)`.
    pub fn encode(&self, op: u8, secs_left: u16, out: &mut Vec<u8>) {
        out.push(op);
        out.push(self.active.unwrap_or(255));
        let inc = self.incubating.map_or([255, 0], |e| [e.rarity, e.look]);
        out.extend_from_slice(&inc);
        out.extend_from_slice(&secs_left.to_le_bytes());
        out.push(self.eggs.len() as u8);
        for e in &self.eggs {
            out.extend_from_slice(&[e.rarity, e.look]);
        }
        out.push(self.pets.len() as u8);
        for p in &self.pets {
            out.extend_from_slice(&[p.species, p.rarity, p.level]);
            for s in &p.skills {
                out.extend_from_slice(&[s.kind, s.quality]);
            }
        }
    }

    /// Read the owner's pet message. Returns the book and the seconds its egg still needs.
    pub fn decode(b: &[u8]) -> Option<(Book, u16)> {
        let mut book = Book::default();
        let get = |i: usize| b.get(i).copied();
        book.active = Some(get(1)?).filter(|&a| a != 255);
        let (r, look) = (get(2)?, get(3)?);
        if r != 255 {
            book.incubating = Some(Egg { rarity: r, look });
        }
        let secs = u16::from_le_bytes([get(4)?, get(5)?]);
        let mut at = 6;
        for _ in 0..get(at)? {
            book.eggs.push(Egg { rarity: get(at + 1)?, look: get(at + 2)? });
            at += 2;
        }
        at += 1;
        for _ in 0..get(at)? {
            let mut pet = Pet { species: get(at + 1)?, rarity: get(at + 2)?, level: get(at + 3)?, skills: Default::default() };
            for i in 0..MAX_ABILITIES {
                pet.skills[i] = Skill { kind: get(at + 4 + 2 * i)?, quality: get(at + 5 + 2 * i)? };
            }
            book.pets.push(pet);
            at += 3 + 2 * MAX_ABILITIES;
        }
        Some((book, secs))
    }

    /// The bytes `encode` writes for this book (what a reader finds appended after it).
    pub fn encoded_len(&self) -> usize {
        6 + 1 + 2 * self.eggs.len() + 1 + self.pets.len() * (3 + 2 * MAX_ABILITIES)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formula_d_rows_sum_and_are_far_rarer_than_c() {
        for d in 1..=20u8 {
            for boss in [false, true] {
                let row = d_quality(d, boss);
                assert_eq!(row.iter().sum::<u32>(), 1_000_000, "danger {d} boss {boss}");
                let c = c_quality(d, boss);
                // Legendary at least 10x and Divine at least 5x rarer than Formula C.
                assert!(row[3] * 10 <= c[3] as u32 * 100 && row[4] * 5 <= c[4] as u32 * 100, "danger {d} boss {boss}");
            }
        }
        let mut n = [0u32; RARITIES];
        for i in 0..1_000_000u64 {
            n[d_found_rarity(20, false, mix(i)) as usize] += 1;
        }
        assert!(n[4] < 600 && n[3] > 1_500 && n[3] < 2_500, "{n:?}");
    }

    #[test]
    fn species_cover_every_rarity_and_hatching_is_sane() {
        for r in 0..RARITIES as u8 {
            assert!(SPECIES.iter().any(|s| s.rarity == r), "no species at rarity {r}");
        }
        for seed in 0..2000u64 {
            let egg = Egg { rarity: (seed % 5) as u8, look: 0 };
            let pet = hatch(egg, mix(seed));
            assert!(pet.rarity >= egg.rarity && pet.rarity <= egg.rarity + 1);
            assert_eq!(pet.skill_count(), RARITY_SLOTS[pet.rarity as usize]);
            let kinds: Vec<u8> = pet.skills.iter().map(|s| s.kind).filter(|&k| k != 0).collect();
            let mut d = kinds.clone();
            d.dedup();
            assert_eq!(kinds.len(), d.len());
            assert!(species(pet.species).rarity <= pet.rarity);
            assert_ne!(species(pet.species).look, Look::Retired, "a retired species hatched");
            assert!(pet.skills.iter().all(|s| s.kind != FORTUNE), "Fortune is retired");
        }
    }

    #[test]
    fn family_eggs_hatch_their_family_and_keep_their_picture() {
        for rarity in 0..RARITIES as u8 {
            let looks: std::collections::HashSet<u8> = (0..EGG_FAMILIES as u8).map(|f| family_look(rarity, f)).collect();
            assert_eq!(looks.len(), EGG_FAMILIES, "each family of rarity {rarity} has its own picture");
            for family in 0..EGG_FAMILIES as u8 {
                let egg = Egg::of(rarity, family);
                assert_eq!(egg.family(), family);
                let g = crate::item::egg_item_of(rarity, family);
                assert_eq!((crate::item::item(g).and_then(|it| it.egg_rarity()), crate::item::egg_family(g)), (Some(rarity), family));
                for seed in 0..200u64 {
                    let p = hatch(egg, mix(seed));
                    if family != FAMILY_ANY {
                        assert_eq!(species_family(p.species), family, "rarity {rarity} family {family} seed {seed}");
                    }
                }
            }
        }
        // Eggs from before families: mystery eggs.
        assert_eq!(crate::item::egg_family(crate::item::egg_item(2)), FAMILY_ANY);
        assert_eq!(Egg { rarity: 0, look: 31 }.family(), FAMILY_ANY);
    }

    #[test]
    fn every_look_has_its_sheet_and_every_sheet_is_used() {
        let mut beasts = vec![false; BEASTS.len()];
        let mut sides = vec![false; SIDES.len()];
        for s in &SPECIES {
            match s.look {
                Look::Beast(n) => beasts[n as usize] = true,
                Look::Side(n) => sides[n as usize] = true,
                _ => {}
            }
        }
        assert!(beasts.iter().all(|&b| b) && sides.iter().all(|&b| b));
    }

    #[test]
    fn retired_birds_load_as_a_live_species_of_their_rarity() {
        for id in 0..SPECIES.len() as u8 {
            let l = live(id);
            assert_ne!(species(l).look, Look::Retired);
            assert_eq!(species(l).rarity, species(id).rarity);
            if species(id).look != Look::Retired {
                assert_eq!(l, id);
            }
        }
        let (b, _) = Book::load("1;0;;;0.0.3.1.50.6.40.0.0");
        assert_eq!(b.pets[0].skills[1], Skill { kind: STATIC, quality: 40 });
        assert_eq!(b.pets[0].species, live(0));
        assert!(matches!(species(b.pets[0].species).look, Look::Cat(_) | Look::Beast(_) | Look::Side(_)));
    }

    #[test]
    fn books_round_trip_through_the_save_and_the_wire() {
        let mut b = Book::default();
        b.eggs = vec![Egg { rarity: 2, look: 9 }, Egg { rarity: 0, look: 1 }];
        b.incubating = Some(Egg { rarity: 4, look: 18 });
        b.pets = vec![hatch(Egg { rarity: 3, look: 16 }, 77), hatch(Egg { rarity: 0, look: 1 }, 5)];
        b.pets[1].level = 7;
        b.active = Some(1);
        let (back, secs) = Book::load(&b.save(42));
        assert_eq!((back.eggs.clone(), back.incubating, back.pets.clone(), back.active, secs), (b.eggs.clone(), b.incubating, b.pets.clone(), b.active, 42));
        let mut wire = Vec::new();
        b.encode(33, 17, &mut wire);
        let (w, s) = Book::decode(&wire).unwrap();
        assert_eq!((w.eggs, w.incubating, w.pets, w.active, s), (b.eggs, b.incubating, b.pets, b.active, 17));
        // Junk loads as nothing rather than as nonsense.
        assert!(Book::load("garbage").0.is_empty());
        assert!(Book::load("1;9;;;").0.active.is_none());
    }

    #[test]
    fn strength_grows_with_quality_rarity_and_level() {
        let s = Skill { kind: POUNCE, quality: 50 };
        let base = skill_power(&s, 0, 1);
        assert_eq!(base, 100);
        assert!(skill_power(&s, 4, 1) > base && skill_power(&s, 0, 10) > base);
        assert!(skill_power(&Skill { kind: POUNCE, quality: 100 }, 0, 1) > base);
        assert!(describe(&Skill { kind: MEND, quality: 50 }, 0, 1, 1).contains("4%"));
    }
}
