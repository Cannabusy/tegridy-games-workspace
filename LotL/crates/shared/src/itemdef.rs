//! Item definitions as content: `content/items.json`, the registry of every item design.
//!
//! ARCHITECTURE-SPEC section 3. A design has a number (`item::DefId`, never reused) and a
//! text id, and here its family, kind, tier, rarity class and definition version. The file is
//! the append-only record of which numbers are taken: the pack is refused if the game can
//! make a design the file does not list, if two rows share a number or a text id, or if a
//! row the game no longer makes is not marked `retired`. Names and kinds in the file win over
//! the code's (`item::Item::name`), so an item is renamed by editing its row.
//!
//! Statistics are in the file too (protocol 80): a gear row's `stats` (what the base adds to
//! each stat while worn) and `power` (the tier a weapon or ability counts as for damage) win
//! over the code's, which only supplies the defaults a new row is written with. Shot patterns
//! still come from the class and the family. Instances (one owned copy, with an instance id)
//! are not built yet.

use crate::class::{STAT_COUNT, STAT_NAMES};
use crate::item::{self, DefId};
use crate::json::Json;
use std::collections::HashMap;
use std::sync::RwLock;

/// What kind of design it is (spec 3.2 "rarity class"). The rolled quality (Common to
/// Divine) is on the copy, not here.
pub const CLASS_NAMES: [&str; 4] = ["tiered", "untiered", "set", "other"];
pub const TIERED: u8 = 0;
pub const UNTIERED: u8 = 1;
pub const SET: u8 = 2;
pub const OTHER: u8 = 3;

pub const SLOT_IDS: [&str; 13] = ["weapon", "ability", "armor", "ring", "key", "potion", "token", "material", "elixir", "coin", "resource", "tool", "food"];

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ItemDef {
    pub def: DefId,
    /// The text id: what content files, tools and logs call it. Unique; kept when the item is
    /// renamed.
    pub key: String,
    pub name: String,
    /// The equipment family (Sword, Skull, Plate, Ring...): what decides who can wear it.
    pub family: String,
    /// The sub-kind players are shown (Drum, Hourglass...). The family's name unless set.
    pub kind: String,
    /// A slot id (`SLOT_IDS`), or "other".
    pub slot: String,
    /// T0-T10, or none (untiered items, and everything that is not gear).
    pub tier: Option<u8>,
    pub class: u8,
    /// Bumped when the definition changes shape, not for number tuning.
    pub version: u16,
    /// The game no longer makes it. The number stays taken for good.
    pub retired: bool,
    /// Weapons and abilities: the tier it counts as where a tier means strength (35% weapon
    /// damage, 20% ability power a step). A row may differ from its `tier`.
    pub power: Option<u8>,
    /// What the base adds to each stat while worn (`class::STAT_NAMES` order).
    pub stats: [i16; STAT_COUNT],
    /// Weapons: how this one fires, where that is not its wielder's usual way.
    pub pattern: Option<PatternRow>,
    /// Its base value in gold, where the row sets one (`"value"`): what the Market's guide
    /// price starts from, what insurance is reckoned on, and half of what the shop asks.
    /// None: the code's price table (`town::default_price`).
    pub value: Option<i64>,
    /// Its own initial Market guide price, where the row sets one (`"guide"`, gold for a
    /// plain, Common piece): only what the Market's guide starts from and drifts back toward
    /// (`pricing::initial_guide`). Unlike `value` it changes no shop price, insurance or stock
    /// value, and it never limits what players ask or pay. None (every shipped row today):
    /// the guide starts from the base value, as before. Economy Architecture directive,
    /// 2026-12-15, "Item valuation": an individual guide price for every item definition.
    pub guide: Option<i64>,
    /// An Untiered design's acquisition category (`"ut_category"`, `UT_CATEGORIES` index):
    /// Austin's six (2026-12-16 SB-01, renamed in his 2026-12-18 valuation correction). Read by
    /// the forge under `--ut-forge-categories` (D-BASE-3); None on every other row.
    pub ut_category: Option<u8>,
}

/// Austin's Untiered acquisition categories (2026-12-18 "Exceptional Equipment Valuation
/// Correction"), least to most scarce: what an Untiered row's `"ut_category"` may say.
pub const UT_CATEGORIES: [&str; 6] = ["accessible", "desirable", "rare-endgame", "exceptional", "mega-rare", "mythical"];

/// A weapon's own fire pattern, as its row writes it (`"pattern": {...}`). Every key is
/// optional; one left out keeps what the wielder's class or the weapon's family does.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct PatternRow {
    /// A `shots.json` id: the projectile (its speed, reach, path, piercing and look).
    pub shot: Option<String>,
    pub shots: Option<u8>,
    /// Degrees between neighbouring shots.
    pub spread_deg: Option<u16>,
    /// Percent of the usual: rate of fire, damage of each shot, reach (100 to 170: a shorter
    /// reach is a shot row with a shorter life).
    pub rate_pct: u16,
    pub damage_pct: u16,
    pub range_pct: u16,
    pub pierce: bool,
}

/// A pattern ready for use: the shot as its place in the loaded pack.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pattern {
    pub shot: Option<u16>,
    pub shots: Option<u8>,
    pub spread: Option<crate::fx::Angle>,
    pub rate_pct: u16,
    pub damage_pct: u16,
    pub range_pct: u16,
    pub pierce: bool,
}

fn read_pattern(o: &Json, at: &dyn Fn(&str) -> String) -> Result<PatternRow, String> {
    let Json::Obj(fields) = o else { return Err(at("pattern: an object such as {\"shots\": 3, \"spread_deg\": 12}")) };
    let mut p = PatternRow { rate_pct: 100, damage_pct: 100, range_pct: 100, ..PatternRow::default() };
    for (k, v) in fields {
        let whole = |lo: f64, hi: f64| v.num().filter(|n| n.fract() == 0.0 && (lo..=hi).contains(n)).ok_or_else(|| at(&format!("pattern: {k} needs a whole number from {lo} to {hi}")));
        match k.as_str() {
            "shot" => p.shot = Some(v.str().ok_or_else(|| at("pattern: shot is a shots.json id"))?.to_string()),
            "shots" => p.shots = Some(whole(1.0, 12.0)? as u8),
            "spread_deg" => p.spread_deg = Some(whole(0.0, 180.0)? as u16),
            "rate_pct" => p.rate_pct = whole(10.0, 400.0)? as u16,
            "damage_pct" => p.damage_pct = whole(5.0, 500.0)? as u16,
            "range_pct" => p.range_pct = whole(100.0, 170.0)? as u16,
            "pierce" => p.pierce = v.bool().ok_or_else(|| at("pattern: pierce is true or false"))?,
            _ => return Err(at(&format!("pattern: unknown \"{k}\" (shot, shots, spread_deg, rate_pct, damage_pct, range_pct, pierce)"))),
        }
    }
    Ok(p)
}

impl PatternRow {
    fn write(&self) -> String {
        let mut parts = Vec::new();
        if let Some(s) = &self.shot {
            parts.push(format!("\"shot\": {}", Json::Str(s.clone()).write().trim()));
        }
        if let Some(n) = self.shots {
            parts.push(format!("\"shots\": {n}"));
        }
        if let Some(d) = self.spread_deg {
            parts.push(format!("\"spread_deg\": {d}"));
        }
        for (k, v) in [("rate_pct", self.rate_pct), ("damage_pct", self.damage_pct), ("range_pct", self.range_pct)] {
            if v != 100 {
                parts.push(format!("\"{k}\": {v}"));
            }
        }
        if self.pierce {
            parts.push("\"pierce\": true".to_string());
        }
        format!("{{{}}}", parts.join(", "))
    }
}

/// The highest `power` a row may give.
pub const POWER_MAX: u8 = 15;

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Registry {
    pub defs: Vec<ItemDef>,
    by_def: HashMap<DefId, usize>,
}

/// The row the code alone would give a design.
fn from_code(d: DefId) -> Option<ItemDef> {
    let it = item::item(item::def_gear(d))?;
    let family = it.kind_name().to_string();
    let gear = it.slot <= item::RING;
    Some(ItemDef {
        value: None,
        guide: None,
        ut_category: None,
        def: d,
        key: item::def_key(d)?,
        name: it.code_name(),
        kind: family.clone(),
        family,
        slot: SLOT_IDS.get(it.slot as usize).copied().unwrap_or("other").to_string(),
        tier: (gear && it.tier != item::UT_TIER).then_some(it.tier),
        class: if !gear { OTHER } else if it.tier == item::UT_TIER { UNTIERED } else { TIERED },
        version: 1,
        retired: false,
        power: (it.slot == item::WEAPON || it.slot == item::ABILITY).then(|| it.code_power()),
        stats: if gear { it.code_stats() } else { [0; STAT_COUNT] },
        pattern: None,
    })
}

impl Registry {
    /// Every design the code can make, as rows, and the retired families' gear (which old
    /// saves may still hold) as `retired` rows.
    pub fn generated() -> Registry {
        let retired = item::retired_defs().into_iter().filter_map(from_code).map(|d| ItemDef { retired: true, ..d });
        Registry::of(item::all_defs().into_iter().filter_map(from_code).chain(retired).collect())
    }

    fn of(mut defs: Vec<ItemDef>) -> Registry {
        defs.sort_by_key(|d| d.def);
        let by_def = defs.iter().enumerate().map(|(i, d)| (d.def, i)).collect();
        Registry { defs, by_def }
    }

    pub fn get(&self, d: DefId) -> Option<&ItemDef> {
        self.by_def.get(&d).map(|&i| &self.defs[i])
    }

    pub fn by_key(&self, key: &str) -> Option<&ItemDef> {
        self.defs.iter().find(|d| d.key == key)
    }

    /// This registry brought up to date with the code: rows it has are kept as written
    /// (names, kinds, versions), designs it lacks are added, rows the code no longer makes
    /// are marked retired. Nothing is ever removed or renumbered.
    pub fn merged(&self) -> Registry {
        let code = Registry::generated();
        let mut defs = self.defs.clone();
        for d in &mut defs {
            d.retired = code.get(d.def).is_none_or(|c| c.retired);
        }
        defs.extend(code.defs.iter().filter(|d| self.get(d.def).is_none()).cloned());
        Registry::of(defs)
    }

    pub fn parse(text: &str) -> Result<Registry, String> {
        let doc = Json::parse(text).map_err(|e| format!("items.json: {e}"))?;
        let mut defs = Vec::new();
        for (i, o) in doc.get("items").map(Json::items).unwrap_or(&[]).iter().enumerate() {
            let at = |what: &str| format!("items.json: item {}: {what}", i + 1);
            let text = |k: &str| o.get(k).and_then(Json::str).map(str::to_string).ok_or_else(|| at(&format!("needs \"{k}\"")));
            let def = o.get("def").and_then(Json::num).filter(|n| *n >= 1.0 && n.fract() == 0.0 && *n < (1u64 << 32) as f64).ok_or_else(|| at("needs a whole \"def\" number"))? as DefId;
            let (key, family) = (text("key")?, text("family")?);
            let class = o.get("class").and_then(Json::str).map_or(Ok(OTHER as usize), |c| CLASS_NAMES.iter().position(|n| *n == c).ok_or_else(|| at(&format!("class: unknown \"{c}\" (one of {CLASS_NAMES:?})"))))? as u8;
            let slot = text("slot")?;
            if slot != "other" && !SLOT_IDS.contains(&slot.as_str()) {
                return Err(at(&format!("slot: unknown \"{slot}\"")));
            }
            // A row written before protocol 80 has neither: the code's, as it was then.
            let code = from_code(def);
            let power = match o.get("power").map(|p| p.num().filter(|n| n.fract() == 0.0 && (0.0..=POWER_MAX as f64).contains(n))) {
                Some(Some(n)) => Some(n as u8),
                Some(None) => return Err(at(&format!("power: a whole number from 0 to {POWER_MAX}"))),
                None => code.as_ref().and_then(|c| c.power),
            };
            let mut stats = code.as_ref().map_or([0; STAT_COUNT], |c| c.stats);
            if let Some(Json::Obj(fields)) = o.get("stats") {
                stats = [0; STAT_COUNT];
                for (k, v) in fields {
                    let st = STAT_NAMES.iter().position(|n| n == k).ok_or_else(|| at(&format!("stats: unknown \"{k}\" (one of {STAT_NAMES:?})")))?;
                    stats[st] = v.num().filter(|n| n.fract() == 0.0 && n.abs() <= 2000.0).ok_or_else(|| at(&format!("stats: {k} needs a whole number")))? as i16;
                }
            } else if o.get("stats").is_some() {
                return Err(at("stats: an object such as {\"DEF\": 5}"));
            }
            let value = match o.get("value").map(|p| p.num().filter(|n| n.fract() == 0.0 && (0.0..=crate::town::VALUE_CAP as f64).contains(n))) {
                Some(Some(n)) => Some(n as i64),
                Some(None) => return Err(at(&format!("value: a whole number of gold from 0 to {}", crate::town::VALUE_CAP))),
                None => None,
            };
            // A guide price: 1 to the Market's technical limit (exact in a JSON number: the
            // limit is under 2^53).
            let guide = match o.get("guide").map(|p| p.num().filter(|n| n.fract() == 0.0 && (1.0..=crate::town::MAX_PRICE as f64).contains(n))) {
                Some(Some(n)) => Some(n as i64),
                Some(None) => return Err(at(&format!("guide: a whole number of gold from 1 to {}", crate::town::MAX_PRICE))),
                None => None,
            };
            let ut_category = match o.get("ut_category") {
                None => None,
                Some(_) if class != UNTIERED => return Err(at("ut_category: only an untiered row has one")),
                Some(v) => Some(v.str().and_then(|c| UT_CATEGORIES.iter().position(|n| *n == c)).ok_or_else(|| at(&format!("ut_category: one of {UT_CATEGORIES:?}")))? as u8),
            };
            let pattern = match o.get("pattern") {
                Some(_) if slot != "weapon" => return Err(at("pattern: only a weapon has one")),
                Some(p) => Some(read_pattern(p, &at)?),
                None => None,
            };
            defs.push(ItemDef {
                value,
                guide,
                ut_category,
                pattern,
                power,
                stats,
                def,
                name: text("name")?,
                kind: o.get("kind").and_then(Json::str).unwrap_or(&family).to_string(),
                family,
                slot,
                tier: o.get("tier").and_then(Json::num).map(|t| t as u8),
                class,
                version: o.get("version").and_then(Json::num).unwrap_or(1.0) as u16,
                retired: o.get("retired").and_then(Json::bool).unwrap_or(false),
                key,
            });
        }
        let r = Registry::of(defs);
        r.check()?;
        Ok(r)
    }

    /// The rules the file must keep, whatever the code says.
    fn check(&self) -> Result<(), String> {
        let mut keys: HashMap<&str, DefId> = HashMap::new();
        for w in self.defs.windows(2) {
            if w[0].def == w[1].def {
                return Err(format!("items.json: \"{}\" and \"{}\" share the number {}", w[0].key, w[1].key, w[0].def));
            }
        }
        for d in &self.defs {
            if d.key.is_empty() || d.name.is_empty() || d.version == 0 {
                return Err(format!("items.json: item {} needs a key, a name and a version of 1 or more", d.def));
            }
            if let Some(other) = keys.insert(&d.key, d.def) {
                return Err(format!("items.json: the text id \"{}\" is used by {} and {}", d.key, other, d.def));
            }
        }
        Ok(())
    }

    /// Does the file cover the game? Every design the code makes must have a live row, and a
    /// row the code no longer makes must say `retired`.
    pub fn check_against_code(&self) -> Result<(), String> {
        let code = Registry::generated();
        if let Some(missing) = code.defs.iter().find(|d| self.get(d.def).is_none_or(|r| r.retired && !d.retired)) {
            return Err(format!("items.json: \"{}\" ({}) is in the game but not in the registry; run `lotl --item-registry <content folder>`", missing.key, missing.def));
        }
        if let Some(gone) = self.defs.iter().find(|d| !d.retired && code.get(d.def).is_none_or(|c| c.retired)) {
            return Err(format!("items.json: \"{}\" ({}) is no longer in the game; mark it \"retired\": true (its number is never reused)", gone.key, gone.def));
        }
        Ok(())
    }

    pub fn write(&self) -> String {
        let esc = |s: &str| Json::Str(s.to_string()).write().trim().to_string();
        let mut out = String::from("{\n  \"registry_version\": 1,\n  \"items\": [\n");
        for (i, d) in self.defs.iter().enumerate() {
            out.push_str(&format!("    {{\"def\": {}, \"key\": {}, \"name\": {}, \"family\": {}", d.def, esc(&d.key), esc(&d.name), esc(&d.family)));
            if d.kind != d.family {
                out.push_str(&format!(", \"kind\": {}", esc(&d.kind)));
            }
            out.push_str(&format!(", \"slot\": {}", esc(&d.slot)));
            if let Some(t) = d.tier {
                out.push_str(&format!(", \"tier\": {t}"));
            }
            out.push_str(&format!(", \"class\": {}, \"version\": {}", esc(CLASS_NAMES[d.class as usize % 4]), d.version));
            if let Some(p) = d.power {
                out.push_str(&format!(", \"power\": {p}"));
            }
            if d.slot == "armor" || d.slot == "ring" || d.stats.iter().any(|&v| v != 0) {
                let parts: Vec<String> = d.stats.iter().enumerate().filter(|(_, &v)| v != 0).map(|(k, v)| format!("\"{}\": {v}", STAT_NAMES[k])).collect();
                out.push_str(&format!(", \"stats\": {{{}}}", parts.join(", ")));
            }
            if let Some(p) = &d.pattern {
                out.push_str(&format!(", \"pattern\": {}", p.write()));
            }
            if let Some(v) = d.value {
                out.push_str(&format!(", \"value\": {v}"));
            }
            if let Some(v) = d.guide {
                out.push_str(&format!(", \"guide\": {v}"));
            }
            if let Some(c) = d.ut_category {
                out.push_str(&format!(", \"ut_category\": {}", esc(UT_CATEGORIES[c as usize % UT_CATEGORIES.len()])));
            }
            if d.retired {
                out.push_str(", \"retired\": true");
            }
            out.push_str(if i + 1 < self.defs.len() { "},\n" } else { "}\n" });
        }
        out.push_str("  ]\n}\n");
        out
    }
}

/// Names the loaded pack gives designs, where they differ from the code's: what
/// `item::Item::name` shows. Set when a pack is loaded (`use_names`); empty until then.
static NAMES: RwLock<Option<HashMap<DefId, String>>> = RwLock::new(None);

/// Make this registry's names the ones every item shows from now on.
pub fn use_names(r: &Registry) {
    let code = Registry::generated();
    let renamed: HashMap<DefId, String> = r.defs.iter().filter(|d| code.get(d.def).is_some_and(|c| c.name != d.name)).map(|d| (d.def, d.name.clone())).collect();
    *NAMES.write().unwrap_or_else(|e| e.into_inner()) = (!renamed.is_empty()).then_some(renamed);
}

/// The pack's own name for a design, if it has one.
pub fn renamed(d: DefId) -> Option<String> {
    NAMES.read().unwrap_or_else(|e| e.into_inner()).as_ref()?.get(&d).cloned()
}

/// A design's `power` and base stat block as its row has them.
pub type RowStats = (Option<u8>, [i16; STAT_COUNT]);

/// The rows whose statistics differ from the code's defaults. Set when a pack is loaded
/// (`use_stats`); empty until then, and while every row agrees with the code.
static STATS: RwLock<Option<HashMap<DefId, RowStats>>> = RwLock::new(None);

/// The rows of a registry that differ from the code's defaults.
pub fn changed_stats(r: &Registry) -> HashMap<DefId, RowStats> {
    r.defs.iter().filter(|d| !d.retired).filter(|d| from_code(d.def).is_some_and(|c| c.power != d.power || c.stats != d.stats)).map(|d| (d.def, (d.power, d.stats))).collect()
}

/// Make this registry's statistics the ones every item has from now on.
pub fn use_stats(r: &Registry) {
    let changed = changed_stats(r);
    *STATS.write().unwrap_or_else(|e| e.into_inner()) = (!changed.is_empty()).then_some(changed);
}

/// The base values the loaded pack's rows set (`use_values`); empty until then.
static VALUES: RwLock<Option<HashMap<DefId, i64>>> = RwLock::new(None);

/// Make this registry's base values the ones in force.
pub fn use_values(r: &Registry) {
    let held: HashMap<DefId, i64> = r.defs.iter().filter(|d| !d.retired).filter_map(|d| d.value.map(|v| (d.def, v))).collect();
    *VALUES.write().unwrap_or_else(|e| e.into_inner()) = (!held.is_empty()).then_some(held);
}

/// The base value a design's row sets, if it sets one.
pub fn value_of(d: DefId) -> Option<i64> {
    VALUES.read().unwrap_or_else(|e| e.into_inner()).as_ref()?.get(&d).copied()
}

/// The guide-price overrides the loaded pack's rows set (`use_guides`); empty until then, and
/// while no row sets one (as shipped).
static GUIDES: RwLock<Option<HashMap<DefId, i64>>> = RwLock::new(None);

/// Make this registry's guide-price overrides the ones in force.
pub fn use_guides(r: &Registry) {
    let held: HashMap<DefId, i64> = r.defs.iter().filter(|d| !d.retired).filter_map(|d| d.guide.map(|v| (d.def, v))).collect();
    *GUIDES.write().unwrap_or_else(|e| e.into_inner()) = (!held.is_empty()).then_some(held);
}

/// The initial guide price a design's row sets, if it sets one.
pub fn guide_of(d: DefId) -> Option<i64> {
    GUIDES.read().unwrap_or_else(|e| e.into_inner()).as_ref()?.get(&d).copied()
}

/// The Untiered categories the loaded pack's rows set (`use_categories`); empty until then.
static CATEGORIES: RwLock<Option<HashMap<DefId, u8>>> = RwLock::new(None);

/// Make this registry's Untiered categories the ones in force.
pub fn use_categories(r: &Registry) {
    let held: HashMap<DefId, u8> = r.defs.iter().filter(|d| !d.retired).filter_map(|d| d.ut_category.map(|c| (d.def, c))).collect();
    *CATEGORIES.write().unwrap_or_else(|e| e.into_inner()) = (!held.is_empty()).then_some(held);
}

/// An Untiered design's acquisition category (`UT_CATEGORIES` index), if its row sets one.
pub fn ut_category_of(d: DefId) -> Option<u8> {
    CATEGORIES.read().unwrap_or_else(|e| e.into_inner()).as_ref()?.get(&d).copied()
}

/// How many rows set a guide price (0 as shipped), for reports.
pub fn guides_set() -> usize {
    GUIDES.read().unwrap_or_else(|e| e.into_inner()).as_ref().map_or(0, |m| m.len())
}

/// The weapons of the loaded pack that fire their own way (`use_patterns`).
static PATTERNS: RwLock<Option<HashMap<DefId, Pattern>>> = RwLock::new(None);

/// Make this registry's fire patterns the ones in force. `shots` are the pack's shot ids in
/// order; a pattern naming a shot that is not among them is refused.
pub fn use_patterns(r: &Registry, shots: &[&str]) -> Result<(), String> {
    let mut held = HashMap::new();
    for d in r.defs.iter().filter(|d| !d.retired) {
        let Some(p) = &d.pattern else { continue };
        let shot = match &p.shot {
            Some(id) => Some(shots.iter().position(|s| s == id).ok_or_else(|| format!("items.json: \"{}\": pattern: no shot \"{id}\" in shots.json", d.key))? as u16),
            None => None,
        };
        held.insert(d.def, Pattern { shot, shots: p.shots, spread: p.spread_deg.map(|d| (d as u32 * 65536 / 360) as crate::fx::Angle), rate_pct: p.rate_pct, damage_pct: p.damage_pct, range_pct: p.range_pct, pierce: p.pierce });
    }
    *PATTERNS.write().unwrap_or_else(|e| e.into_inner()) = (!held.is_empty()).then_some(held);
    Ok(())
}

/// How this weapon fires, if its row gives it a pattern of its own.
pub fn pattern_of(g: item::Gear) -> Option<Pattern> {
    let held = PATTERNS.read().unwrap_or_else(|e| e.into_inner());
    let held = held.as_ref()?;
    let it = item::item(g).filter(|it| it.slot == item::WEAPON)?;
    held.get(&it.design()).copied()
}

/// The loaded pack's statistics for this item's design, where they differ from the code's.
pub fn stats_of(it: &item::Item) -> Option<RowStats> {
    if it.slot > item::RING {
        return None;
    }
    let held = STATS.read().unwrap_or_else(|e| e.into_inner());
    held.as_ref()?.get(&it.design()).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_holds_its_items_statistics_and_wins_over_the_code() {
        let r = Registry::generated();
        // Every weapon and ability row carries its power, every armour and ring its stats.
        assert!(r.defs.iter().filter(|d| d.slot == "weapon" || d.slot == "ability").all(|d| d.power.is_some()));
        assert!(r.defs.iter().filter(|d| d.slot == "armor").all(|d| d.stats[crate::class::DEF] > 0));
        assert!(changed_stats(&r).is_empty());
        // Edit one armour and one weapon in the text, as a designer would.
        let armor = r.defs.iter().find(|d| d.slot == "armor" && d.tier == Some(4)).unwrap();
        let sword = r.defs.iter().find(|d| d.slot == "weapon" && d.tier == Some(9)).unwrap();
        let one = |d: &ItemDef| Registry::of(vec![d.clone()]).write();
        let was = one(armor);
        let text = r.write();
        let line = was.lines().find(|l| l.contains("\"def\"")).unwrap().trim_end_matches(',');
        let stats_at = line.find(", \"stats\"").unwrap();
        let new_line = format!("{}, \"stats\": {{\"DEF\": 40, \"SPD\": -3}}}}", &line[..stats_at]);
        assert!(text.contains(line));
        let text = text.replace(line, &new_line).replace(&format!("\"key\": \"{}\", ", sword.key), &format!("\"key\": \"{}\", \"power\": 7, ", sword.key));
        // The sword row now has two "power" fields; the first one read wins.
        let edited = Registry::parse(&text).unwrap();
        let changed = changed_stats(&edited);
        assert_eq!(changed.len(), 2);
        let it = item::item(item::def_gear(armor.def)).unwrap();
        let b = it.bonus_over(changed.get(&it.design()).map(|s| s.1));
        assert_eq!((b[crate::class::DEF], b[crate::class::SPD], b[crate::class::HP]), (40, -3, 0));
        assert_eq!(changed[&sword.def].0, Some(7));
        // It reads back as written, and bad rows are refused.
        assert_eq!(Registry::parse(&edited.write()).unwrap(), edited);
        assert!(Registry::parse(&text.replace("\"SPD\": -3", "\"LUCK\": 3")).unwrap_err().contains("LUCK"));
        assert!(Registry::parse(&text.replace("\"power\": 7", "\"power\": 99")).unwrap_err().contains("power"));
    }

    #[test]
    fn the_registry_round_trips_and_keeps_its_rules() {
        let r = Registry::generated();
        assert!(r.defs.len() > 400 && r.check().is_ok() && r.check_against_code().is_ok());
        let again = Registry::parse(&r.write()).unwrap();
        assert_eq!(again, r);
        // A row the game does not make must be retired; a missing one is refused; two rows
        // never share a number or a text id.
        let mut extra = r.clone();
        extra.defs.push(ItemDef { def: 0xF_FFFF, key: "old-thing".into(), name: "Old Thing".into(), ..r.defs[0].clone() });
        let extra = Registry::of(extra.defs);
        assert!(extra.check_against_code().unwrap_err().contains("retired"));
        assert!(extra.merged().get(0xF_FFFF).unwrap().retired && extra.merged().check_against_code().is_ok());
        let short = Registry::of(r.defs[1..].to_vec());
        assert!(short.check_against_code().unwrap_err().contains("not in the registry"));
        assert_eq!(short.merged(), r);
        let twice = r.write().replacen(&format!("\"key\": \"{}\"", r.defs[1].key), &format!("\"key\": \"{}\"", r.defs[0].key), 1);
        assert!(Registry::parse(&twice).unwrap_err().contains("text id"));
    }

    #[test]
    fn a_row_renames_its_item_and_keeps_its_text_id() {
        let r = Registry::generated();
        let d = r.defs.iter().find(|d| d.slot == "ability" && d.tier == Some(3)).unwrap().clone();
        let own = |x: DefId| (x == d.def).then(|| "Test Relic of Renaming".to_string());
        let it = item::item(item::def_gear(d.def)).unwrap();
        assert_eq!((it.name_from(own), item::def_key(d.def).unwrap()), ("Test Relic of Renaming".to_string(), d.key.clone()));
        // A style and a unique enchantment still wrap the new name; other designs keep theirs.
        let styled = item::item(item::def_gear(d.def) | item::Mods { variant: 1, ..Default::default() }.pack()).unwrap();
        assert!(styled.name_from(own).starts_with("Test Relic of Renaming of "));
        let other = r.defs.iter().find(|x| x.def != d.def && x.slot == "ability").unwrap();
        assert_eq!(item::item(item::def_gear(other.def)).unwrap().name_from(own), other.name);
    }
}
