//! Item definitions as content: `content/items.json`, the registry of every item design.
//!
//! ARCHITECTURE-SPEC section 3. A design has a number (`item::DefId`, never reused) and a
//! text id, and here its family, kind, tier, rarity class and definition version. The file is
//! the append-only record of which numbers are taken: the pack is refused if the game can
//! make a design the file does not list, if two rows share a number or a text id, or if a
//! row the game no longer makes is not marked `retired`. Names and kinds in the file win over
//! the code's (`item::Item::name`), so an item is renamed by editing its row.
//!
//! Statistics still come from the code (`item.rs`): they move here family by family in phase
//! 6. Instances (one owned copy, with an instance id) are not built yet.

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
}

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
    })
}

impl Registry {
    /// Every design the code can make, as rows.
    pub fn generated() -> Registry {
        Registry::of(item::all_defs().into_iter().filter_map(from_code).collect())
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
            d.retired = code.get(d.def).is_none();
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
            defs.push(ItemDef {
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
        if let Some(missing) = code.defs.iter().find(|d| self.get(d.def).is_none_or(|r| r.retired)) {
            return Err(format!("items.json: \"{}\" ({}) is in the game but not in the registry; run `lotl --item-registry <content folder>`", missing.key, missing.def));
        }
        if let Some(gone) = self.defs.iter().find(|d| !d.retired && code.get(d.def).is_none()) {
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

#[cfg(test)]
mod tests {
    use super::*;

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
