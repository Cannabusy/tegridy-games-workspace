//! The hideout's crafting stations (Austin, 2026-12-11): the Forge with its anvil, the
//! Workbench, the Enchanting Table and the Alchemy Table. Each has three tiers; going up a
//! tier costs materials and takes real time, like the incubator (one upgrade at a time,
//! and the clock keeps running while you are away). Stations are the account's, like pets.
//!
//! What each does (walk up and press Space):
//! - **Forge** (at the forge or the anvil): raises a worn item's rarity, which adds an
//!   enchantment slot with a new enchantment and grows one it has a grade. It stays the same
//!   item. Paid in ore, more for higher tiers and rarities. The forge's tier caps the rarity.
//! - **Workbench**: makes plain (Common) gear for your class from materials, up to a tier the
//!   bench's tier allows.
//! - **Enchanting Table**: rerolls a worn item's enchantments for gold or a lot of essence.
//!   A better table rolls better grades.
//! - **Scrap** (at the forge): destroys a piece of gear from the pack for `SCRAP_PCT` of the
//!   materials it took to make (`scrap_yield`).
//! - **Alchemy Table**: brews potions from herbs (and essence); a better table knows more.
//!
//! Both sides read this: the server for the rules, the client to draw and price things.

use crate::fx::*;
use crate::item::{self, Gear};

pub const FORGE: u8 = 0;
pub const BENCH: u8 = 1;
pub const ENCHANT: u8 = 2;
pub const ALCHEMY: u8 = 3;
pub const STATIONS: usize = 4;
pub const NAMES: [&str; STATIONS] = ["Forge", "Workbench", "Enchanting Table", "Alchemy Table"];
pub const MAX_TIER: u8 = 3;

/// Requests (`ACT_WORKSHOP`, op then two arguments).
/// Take station `a` up a tier.
pub const OP_UPGRADE: u8 = 1;
/// Raise the rarity of worn slot `a` at the forge.
pub const OP_FORGE: u8 = 2;
/// Reroll worn slot `a`'s enchantments; `b` 0 pays gold, 1 essence.
pub const OP_ENCHANT: u8 = 3;
/// Make worn slot kind `a` (weapon, ability, armour) of tier `b` at the workbench.
pub const OP_CRAFT: u8 = 4;
/// Brew `b` (1-10) of `BREWS[a]`.
pub const OP_BREW: u8 = 5;
/// Scrap the gear in pack slot `a` at the forge, for `SCRAP_PCT` of what it took to make.
pub const OP_SCRAP: u8 = 6;
/// The highest op: the server passes `ACT_WORKSHOP + 1..=OP_LAST` on. Keep it the last.
/// Smelt `b` ingots (255: as many as there is ore for) of metal `a` at the forge.
pub const OP_SMELT: u8 = 7;
/// Make a gathering tool at the workbench: `a` its kind (`item::PICKAXE`, `item::ROD`), `b` its tier.
pub const OP_TOOL: u8 = 8;
/// The alchemy table: cook food `a` (`COOKS`), `b` of it (1-10).
pub const OP_COOK: u8 = 9;
/// Forge an Untiered piece from its blueprint (`Blueprint`, world.json "blueprints"): `a`
/// is the blueprint's row.
pub const OP_BLUEPRINT: u8 = 10;
pub const OP_LAST: u8 = OP_BLUEPRINT;

/// A blueprint (Austin's directive, section "Crafting and blueprints"): a sure way to one
/// Untiered piece for those who have beaten its boss often enough. It is known to an account
/// once its record (`legacy.rs`) holds `kills` of `boss`; forging it at the Forge burns ingots
/// and essence, and a `component`: a piece of gear from the pack, so combat loot keeps its worth.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Blueprint {
    /// What it makes (`items.json` design).
    pub def: crate::item::DefId,
    /// Ingots: which metal (`item::METAL_NAMES`) and how many.
    pub metal: u8,
    pub ingots: u16,
    pub essence: u16,
    /// A design that is used up from the pack (any rarity or enchantment), if any.
    pub component: Option<crate::item::DefId>,
    /// The enemy to have slain, and how many times, before the blueprint is known. 0 kills:
    /// a rare recipe, known only from its plan (`plan_only`).
    pub boss: u16,
    pub kills: u16,
    /// The Forge tier it needs.
    pub tier: u8,
    /// The row as written, so a pack saved by a tool keeps it word for word.
    pub src: String,
}

impl Blueprint {
    /// Does this record know it yet? By the kills, or by a plan it read (`item::PLAN`).
    pub fn known(&self, l: &crate::legacy::Legacy) -> bool {
        l.plans.contains(&self.def) || !self.plan_only() && l.bosses.get(&self.boss).copied().unwrap_or(0) >= self.kills as u32
    }

    /// A rare recipe: `kills` 0 in the row. No number of kills teaches it, only its plan.
    pub fn plan_only(&self) -> bool {
        self.kills == 0
    }
}

/// What the plans of the loaded pack are called ("Plan: Dead Star"), by blueprint row. Set by
/// `Content::parse`, like the item names; the last pack parsed wins.
static PLAN_NAMES: std::sync::RwLock<Vec<String>> = std::sync::RwLock::new(Vec::new());

pub fn use_plan_names(names: Vec<String>) {
    *PLAN_NAMES.write().unwrap() = names;
}

pub fn plan_name(row: u8) -> Option<String> {
    PLAN_NAMES.read().unwrap().get(row as usize).cloned()
}

/// Where each station stands, in tiles from the hideout pocket's corner (see `town::ROOM`):
/// the forge and the enchanting table either side of the bank chest, the workbench west of
/// the square (the incubator is east), the alchemy table by the door.
pub const SPOTS: [(i32, i32); STATIONS] = [(12, 14), (11, 23), (27, 14), (28, 30)];
/// The forge's anvil, beside it: Space there opens the forge too.
pub const ANVIL_SPOT: (i32, i32) = (15, 15);
/// How near one must stand to use a station.
pub const REACH: Fx = tenths(25);

/// Seconds to go up to tier 2 and to tier 3. Testing values, like the incubator's.
pub const UPGRADE_SECS: [u32; 2] = [120, 600];
/// How long a station shows its working animation after a job (seconds, client side).
pub const JOB_SECS: f32 = 3.0;

/// Herb, ore, essence: the kernel's `inv` indices and the material kinds.
pub type Cost = [u32; 3];
pub const MATERIALS: [&str; 3] = item::MATERIAL_NAMES;

fn hideout_spot(t: &crate::terrain::Terrain, (x, y): (i32, i32)) -> V2 {
    let (px, py) = t.pockets[t.hideout_slot()].corner;
    V2::new(tiles(px + x) + ONE / 2, tiles(py + y) + ONE / 2)
}

/// Where a station stands in the hideout.
pub fn spot(t: &crate::terrain::Terrain, station: u8) -> V2 {
    hideout_spot(t, SPOTS[station as usize % STATIONS])
}

/// Where the forge's anvil stands.
pub fn anvil(t: &crate::terrain::Terrain) -> V2 {
    hideout_spot(t, ANVIL_SPOT)
}

/// The station someone at `p` can use, if any (the anvil counts as the forge).
pub fn near(t: &crate::terrain::Terrain, p: V2) -> Option<u8> {
    if !t.in_hideout(p) {
        return None;
    }
    if p.dist2(anvil(t)) <= sq(REACH) {
        return Some(FORGE);
    }
    (0..STATIONS as u8).find(|&s| p.dist2(spot(t, s)) <= sq(REACH))
}

/// What it costs to take a station up to tier `to` (2 or 3): herb, ore, essence.
pub fn upgrade_cost(station: u8, to: u8) -> Cost {
    let k = if to >= 3 { 3 } else { 1 };
    match station {
        FORGE => [0, 60 * k, 15 * k],
        BENCH => [30 * k, 50 * k, 0],
        ENCHANT => [0, 20 * k, 40 * k],
        _ => [60 * k, 0, 15 * k],
    }
}

/// How long going up to tier `to` takes, in seconds.
pub fn upgrade_secs(to: u8) -> u32 {
    UPGRADE_SECS[(to.clamp(2, 3) - 2) as usize]
}

// ---- The forge ------------------------------------------------------------------------------

/// The highest rarity a forge of this tier can raise an item to: Rare, Legendary, Divine.
pub fn forge_cap(tier: u8) -> u8 {
    (tier + 1).min(item::MAX_RARITY)
}

/// The forge tier needed to reach rarity `to`.
pub fn forge_tier_for(to: u8) -> u8 {
    to.saturating_sub(1).max(1)
}

/// Ore to raise an item of `item_tier` to rarity `to` (1-4): lots, and more for better items.
pub fn forge_ore(item_tier: u8, to: u8) -> u32 {
    let r = to as u32;
    10 * r * r * (item_tier as u32 + 2)
}

/// What the forge would do to `g` with a forge of `tier`: the rarity it goes to and the ore,
/// or why not.
pub fn forge_plan(g: Gear, tier: u8) -> Result<(u8, u32), &'static str> {
    let Some(it) = item::item(g) else { return Err("Wear something to work on it") };
    if it.slot > item::RING {
        return Err("Only gear can be forged");
    }
    if it.mods.rarity >= item::MAX_RARITY {
        return Err("Already Divine");
    }
    let to = it.mods.rarity + 1;
    if to > forge_cap(tier) {
        return Err("Upgrade the forge for a higher rarity");
    }
    Ok((to, forge_ore(it.tier, to)))
}

/// How the forge prices a rarity step and how smelting converts ore. Data, so Amendment A
/// §5-§6 (2026-12-16) candidates can be compared and switched without code.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ForgeConfig {
    pub id: &'static str,
    pub name: &'static str,
    /// Ore for one ingot.
    pub smelt_ore: u32,
    /// None: a rarity step costs the old Iron Ore material (`forge_ore`), as live. Some: it
    /// costs ingots of the item tier's metal (`forge_metal`), `[tier][step]` for the steps to
    /// Uncommon, Rare, Legendary and Divine.
    pub step_ingots: Option<[[u32; 4]; item::MAX_TIER as usize + 1]>,
}

/// Today's forge: rarity steps paid in Iron Ore (`forge_ore`), 2 ore an ingot. Common to Divine
/// is 300 x (tier + 2) Iron Ore: 3,600 at T10, under two hours of live mining.
pub const FORGE_LIVE: ForgeConfig = ForgeConfig { id: "live", name: "Live", smelt_ore: SMELT_ORE, step_ingots: None };

/// Amendment A §5-§6 candidate, **experimental, off** (`--forge-config=bars-a`): every rarity
/// step is paid in ingots of the item tier's metal (T0-T2 copper, T3 iron, T4 silver, T5 gold,
/// T6 cobalt, T7-T8 crimsonite, T9-T10 riftsteel; cobalt and up burn coal too), 3 ore an
/// ingot, split 10:30:120:350 between the steps as in Austin's illustration. Totals fitted to
/// self-farmed Common-to-Divine time at the `gather::GATHER_ORE_A` advanced rates: T0 2 h, T1
/// 2.5, T2 3, T3 3.5, T4 5, T5 6, T6 7, T7 10, T8 13, T9 20, T10 37.5 (Austin's bands 2-4,
/// 4-8, 8-15, 15-25, 25-50). Claude's fit, for review. No failure chance, no timer.
pub const FORGE_BARS_A: ForgeConfig = ForgeConfig {
    id: "bars-a",
    name: "Rarity steps in ingots (Amendment A §5-§6, experimental)",
    smelt_ore: 3,
    step_ingots: Some([
        [6, 19, 74, 217],
        [8, 23, 93, 272],
        [9, 28, 112, 326],
        [10, 31, 124, 361],
        [14, 42, 166, 485],
        [16, 47, 188, 549],
        [13, 38, 151, 441],
        [16, 47, 188, 550],
        [20, 61, 245, 714],
        [26, 79, 315, 919],
        [49, 148, 591, 1723],
    ]),
};

pub const FORGE_CONFIGS: [&ForgeConfig; 2] = [&FORGE_LIVE, &FORGE_BARS_A];

pub fn forge_config(id: &str) -> Option<&'static ForgeConfig> {
    FORGE_CONFIGS.iter().copied().find(|c| c.id == id)
}

/// The metal whose ingots a rarity step of an item of `item_tier` takes under an ingot config.
pub fn forge_metal(item_tier: u8) -> u8 {
    [0, 0, 0, 1, 2, 3, 4, 5, 5, 6, 6][(item_tier as usize).min(10)]
}

/// What raising `g` one rarity costs under `cfg`: (Iron Ore, ingots (metal, how many)).
/// Errors as `forge_plan`.
pub fn forge_cost(cfg: &ForgeConfig, g: Gear, tier: u8) -> Result<(u8, u32, Option<(u8, u32)>), &'static str> {
    let (to, ore) = forge_plan(g, tier)?;
    match cfg.step_ingots {
        None => Ok((to, ore, None)),
        Some(t) => {
            let it = item::item(g).expect("forge_plan checked it");
            let n = t[(it.tier as usize).min(item::MAX_TIER as usize)][(to as usize - 1).min(3)];
            Ok((to, 0, Some((forge_metal(it.tier), n))))
        }
    }
}

/// Scrapping gives back this percent of an item's making cost (Austin, 2026-12-13).
pub const SCRAP_PCT: u32 = 15;

/// What scrapping `g` at the forge gives back: `SCRAP_PCT` of its workbench cost plus the ore
/// its rarity took at the forge (rounded, at least 1 ore). None for anything but gear.
pub fn scrap_yield(g: Gear) -> Option<Cost> {
    let it = item::item(g).filter(|it| it.slot <= item::RING)?;
    let mut made = bench_cost(it.tier);
    made[1] += (1..=it.mods.rarity).map(|r| forge_ore(it.tier, r)).sum::<u32>();
    let mut back = made.map(|n| (n * SCRAP_PCT + 50) / 100);
    back[1] = back[1].max(1);
    Some(back)
}

// ---- Smelting, at the forge -------------------------------------------------------------------

/// Ore for one ingot (Austin's first numbers, by way of the item viewer: two).
pub const SMELT_ORE: u32 = 2;

/// The forge or bench tier a metal takes: copper and iron 1, silver and gold 2, the rest 3.
pub fn metal_tier(metal: u8) -> u8 {
    [1, 1, 2, 2, 3, 3, 3][(metal as usize).min(item::METALS - 1)]
}

/// Coal for one ingot: the three best metals burn one each.
pub fn smelt_coal(metal: u8) -> u32 {
    (metal >= 4) as u32
}

/// How many ingots of `metal` these slots have the ore (and coal) for.
pub fn smelt_most(pack: &[Gear], metal: u8) -> u32 {
    smelt_most_with(&FORGE_LIVE, pack, metal)
}

/// `smelt_most` under a forge configuration's ore-per-ingot.
pub fn smelt_most_with(cfg: &ForgeConfig, pack: &[Gear], metal: u8) -> u32 {
    let ore = item::bank_stack(item::ore(metal, 1)).map_or(0, |id| item::id_total(pack, id)) / cfg.smelt_ore.max(1);
    if smelt_coal(metal) > 0 { ore.min(item::id_total(pack, item::base(item::resource(item::RES_COAL, 1)))) } else { ore }
}

// ---- Ingots at the workbench ----------------------------------------------------------------

/// The ingots a piece of gear of `item_tier` takes beside its materials: (metal, how many).
/// Nothing for the first three tiers; steep from tier 7, which no monster outside a boss
/// room drops (Claude's first pass).
pub fn bench_ingots(item_tier: u8) -> Option<(u8, u32)> {
    match item_tier {
        0..=2 => None,
        3 => Some((1, 4)),
        4 => Some((2, 5)),
        5 => Some((3, 6)),
        6 => Some((4, 8)),
        7 => Some((5, 40)),
        8 => Some((5, 80)),
        9 => Some((6, 60)),
        _ => Some((6, 150)),
    }
}

/// What a gathering tool costs: materials, and ingots (metal, how many). The first pickaxe
/// and rod take only what monsters drop; every other one five (a rod three) ingots of its
/// own metal. A pickaxe works veins up to one metal past its own, so each is made from what
/// the one before it can mine.
pub fn tool_cost(kind: u8, tier: u8) -> (Cost, Option<(u8, u32)>) {
    match (kind, tier) {
        (item::ROD, 0) => ([10, 0, 0], None),
        (item::ROD, t) => ([10, 0, 0], Some((t, 3))),
        (_, 0) => ([5, 5, 0], None),
        (_, t) => ([0, 0, 0], Some((t, 5))),
    }
}

// ---- The enchanting table -------------------------------------------------------------------

/// Gold to reroll an item of `item_tier`.
pub fn enchant_gold(item_tier: u8) -> i64 {
    item::forge_cost(item_tier, true)
}

/// Or essence instead: a lot of it.
pub fn enchant_essence(item_tier: u8, rarity: u8) -> u32 {
    12 * (item_tier as u32 + 1) * (rarity as u32 + 1)
}

/// How a table of this tier rolls grades: 0 leans low (two rolls, the lesser), 1 even, 2
/// leans high (two rolls, the greater).
pub fn enchant_luck(tier: u8) -> u8 {
    tier.clamp(1, 3) - 1
}

// ---- The workbench --------------------------------------------------------------------------

/// The best gear tier a bench of this tier makes.
pub fn bench_cap(tier: u8) -> u8 {
    [2, 4, item::MAX_TIER][(tier.clamp(1, 3) - 1) as usize]
}

/// What making a piece of gear of `item_tier` costs: herb, ore, essence.
pub fn bench_cost(item_tier: u8) -> Cost {
    let t = item_tier as u32 + 1;
    [4 * t * t, 12 * t * t, 3 * t * t]
}

/// What the bench makes: worn slot `slot` (weapon, ability, armour) of tier `tier`, for a class.
pub fn bench_item(class: u8, slot: u8, tier: u8) -> Option<Gear> {
    match slot {
        item::WEAPON => Some(item::weapon(class, tier)),
        item::ABILITY => Some(item::ability(class, tier)),
        item::ARMOR => Some(item::armor(class, tier)),
        _ => None,
    }
}

// ---- The alchemy table ----------------------------------------------------------------------

pub struct Brew {
    /// The consumable kind (`item::POTION_NAMES`).
    pub kind: u8,
    pub herbs: u32,
    pub essence: u32,
    /// The table tier that knows it.
    pub tier: u8,
}

/// Potions and tinctures: short and strong. Append only: a row's index is what the client sends.
pub const BREWS: [Brew; 4] = [
    Brew { kind: 0, herbs: 5, essence: 0, tier: 1 },
    Brew { kind: 1, herbs: 5, essence: 1, tier: 1 },
    Brew { kind: 2, herbs: 12, essence: 4, tier: 2 },
    Brew { kind: 3, herbs: 12, essence: 4, tier: 3 },
];

/// Cooking (Austin, 2026-12-14): fish become food, a category of its own (`item::FOODS`):
/// long, mild bonuses, one at a time. Better food needs a better table.
pub struct Cook {
    /// The food made (`item::FOODS`).
    pub food: u8,
    /// Fish taken: (kind among the fish, how many); a count of 0 is nothing.
    pub fish: [(u8, u32); 2],
    pub herbs: u32,
    pub essence: u32,
    pub coal: u32,
    pub tier: u8,
}

/// Recipes are Claude's first picks. Append only: a row's index is what the client sends.
pub const COOKS: [Cook; item::FOOD_KINDS] = [
    Cook { food: 0, fish: [(0, 2), (0, 0)], herbs: 0, essence: 0, coal: 0, tier: 1 },
    Cook { food: 1, fish: [(2, 2), (0, 0)], herbs: 0, essence: 0, coal: 1, tier: 1 },
    Cook { food: 2, fish: [(1, 1), (3, 1)], herbs: 2, essence: 0, coal: 0, tier: 2 },
    Cook { food: 3, fish: [(4, 2), (0, 0)], herbs: 3, essence: 0, coal: 0, tier: 2 },
    Cook { food: 4, fish: [(7, 2), (0, 0)], herbs: 0, essence: 1, coal: 0, tier: 3 },
    Cook { food: 5, fish: [(6, 1), (5, 1)], herbs: 4, essence: 1, coal: 0, tier: 3 },
];

impl Cook {
    /// What it takes from the pack: (resource kind, how many) for one.
    pub fn takes(&self) -> impl Iterator<Item = (u8, u32)> + '_ {
        self.fish.iter().filter(|f| f.1 > 0).map(|&(k, n)| (item::RES_FISH + k, n)).chain((self.coal > 0).then_some((item::RES_COAL, self.coal)))
    }

    /// "2 Trout, 1 Coal, 2 herbs".
    pub fn text(&self) -> String {
        let mut parts: Vec<String> = self.takes().map(|(k, n)| format!("{n} {}", item::RESOURCE_NAMES[k as usize])).collect();
        parts.extend([(self.herbs, MATERIALS[0]), (self.essence, MATERIALS[2])].into_iter().filter(|p| p.0 > 0).map(|(n, m)| format!("{n} {m}")));
        parts.join(", ")
    }

    /// Whether a pack holds the fish and coal for `n`.
    pub fn held(&self, pack: &[Gear], n: u32) -> bool {
        self.takes().all(|(k, each)| item::id_total(pack, item::base(item::resource(k, 1))) >= each * n)
    }

    /// Take the fish and coal for `n` out of a pack.
    pub fn take(&self, pack: &mut [Gear], n: u32) {
        for (k, each) in self.takes() {
            item::id_out(pack, item::base(item::resource(k, 1)), each * n);
        }
    }
}

// ---- A character's stations -----------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Workshop {
    /// Each station's tier, 1-3.
    pub tiers: [u8; STATIONS],
    /// The station going up a tier now, if any.
    pub upgrading: Option<u8>,
    /// The kernel tick the upgrade is done at (the server's own).
    pub done_at: u32,
    pub rev: u32,
}

impl Default for Workshop {
    fn default() -> Self {
        Workshop { tiers: [1; STATIONS], upgrading: None, done_at: 0, rev: 0 }
    }
}

impl Workshop {
    pub fn tier(&self, station: u8) -> u8 {
        self.tiers.get(station as usize).copied().unwrap_or(1).clamp(1, MAX_TIER)
    }

    /// Nothing worth saving: every station at tier 1, nothing upgrading.
    pub fn is_plain(&self) -> bool {
        self.tiers == [1; STATIONS] && self.upgrading.is_none()
    }

    /// The wire message: op, the four tiers, the station upgrading (255: none), seconds left (u32).
    pub fn encode(&self, op: u8, secs_left: u32, out: &mut Vec<u8>) {
        out.push(op);
        out.extend_from_slice(&self.tiers);
        out.push(self.upgrading.unwrap_or(255));
        out.extend_from_slice(&secs_left.to_le_bytes());
    }

    /// The other side of `encode` (without the op byte): the stations and seconds left.
    pub fn decode(b: &[u8]) -> Option<(Workshop, u32)> {
        if b.len() < STATIONS + 5 {
            return None;
        }
        let mut w = Workshop::default();
        for (i, t) in w.tiers.iter_mut().enumerate() {
            *t = b[i].clamp(1, MAX_TIER);
        }
        w.upgrading = (b[STATIONS] < STATIONS as u8).then_some(b[STATIONS]);
        let secs = u32::from_le_bytes(b[STATIONS + 1..STATIONS + 5].try_into().ok()?);
        Some((w, secs))
    }

    /// A save field's text: the tiers, the station upgrading (or -), seconds left.
    pub fn save(&self, secs_left: u32) -> String {
        let up = self.upgrading.map_or("-".to_string(), |s| s.to_string());
        format!("{},{up},{secs_left}", self.tiers.map(|t| t.to_string()).join(","))
    }

    /// Read `save`'s text leniently: anything odd is tier 1 and nothing upgrading.
    pub fn load(s: &str) -> (Workshop, u32) {
        let parts: Vec<&str> = s.split(',').collect();
        let mut w = Workshop::default();
        for (i, t) in w.tiers.iter_mut().enumerate() {
            *t = parts.get(i).and_then(|p| p.parse().ok()).unwrap_or(1u8).clamp(1, MAX_TIER);
        }
        w.upgrading = parts.get(STATIONS).and_then(|p| p.parse::<u8>().ok()).filter(|&s| (s as usize) < STATIONS && w.tiers[s as usize] < MAX_TIER);
        let secs = parts.get(STATIONS + 1).and_then(|p| p.parse().ok()).unwrap_or(0u32);
        (w, if w.upgrading.is_some() { secs.min(upgrade_secs(MAX_TIER)) } else { 0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_wire_round_trip() {
        let w = Workshop { tiers: [2, 1, 3, 1], upgrading: Some(1), done_at: 0, rev: 0 };
        let (back, secs) = Workshop::load(&w.save(77));
        assert_eq!((back.tiers, back.upgrading, secs), (w.tiers, w.upgrading, 77));
        let mut b = Vec::new();
        w.encode(9, 77, &mut b);
        let (got, s) = Workshop::decode(&b[1..]).unwrap();
        assert_eq!((got.tiers, got.upgrading, s), (w.tiers, w.upgrading, 77));
        let (junk, s) = Workshop::load("x,9");
        assert_eq!((junk.tiers, junk.upgrading, s), ([1, 3, 1, 1], None, 0));
    }

    #[test]
    fn the_forge_tier_caps_rarity() {
        let common = item::weapon(0, 3);
        assert_eq!(forge_plan(common, 1).map(|p| p.0), Ok(1));
        let rare = common | item::Mods { rarity: 2, ..Default::default() }.pack();
        assert!(forge_plan(rare, 1).is_err());
        assert_eq!(forge_plan(rare, 2).map(|p| p.0), Ok(3));
        assert!(forge_ore(6, 4) > forge_ore(0, 1) * 20);
    }
}
