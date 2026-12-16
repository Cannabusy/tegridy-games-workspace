//! The audit exporter: writes the game's own tables as JSON for the economy audit package.
//!
//!     cargo run --release -- <out-dir>        (from LotL/tools/audit-export/exporter)
//!
//! Everything here is read from the game's code (`lw-shared`, `lw-kernel`, `lw-protocol`) and
//! the shipped content pack, at whatever commit is checked out. Nothing is typed in by hand,
//! nothing is tuned, and nothing in the game is changed. `../build_package.py` runs this and
//! adds the content files, the hand-checked sections, schemas, the validation report and the
//! drop calculator.
//!
//! "exact" probabilities below assume the game's hash (`rng::mix`, `rng::below`) behaves as a
//! uniform draw, which is what the code relies on; "sampled" ones are counted over a fixed,
//! seeded run of the game's own functions and say how many draws.

use lw_kernel::config::{self as cfg, boss_materials, monster_def, monster_dmg, monster_fire_cd, monster_hp, xp_need, xp_per_kill, DROPS};
use lw_kernel::world::loot_category;
use lw_shared::class::{self, CLASS_COUNT, STAT_COUNT, STAT_NAMES, TICK_HZ};
use lw_shared::content::Content;
use lw_shared::fx::ONE;
use lw_shared::item;
use lw_shared::rng::mix;
use lw_shared::tune::{self as tn};
use lw_shared::{itemdef, journey, pet, set, status, town, workshop};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;

// ---- A small JSON writer (the game uses no third-party crates; neither does this) ----------

#[derive(Clone, Debug)]
enum J {
    Null,
    B(bool),
    I(i64),
    F(f64),
    S(String),
    A(Vec<J>),
    O(Vec<(String, J)>),
}

impl J {
    fn write(&self, out: &mut String, ind: usize) {
        let pad = |n: usize| "  ".repeat(n);
        match self {
            J::Null => out.push_str("null"),
            J::B(b) => out.push_str(if *b { "true" } else { "false" }),
            J::I(i) => {
                let _ = write!(out, "{i}");
            }
            J::F(f) => {
                if f.is_finite() {
                    let s = format!("{:.10}", f);
                    let s = s.trim_end_matches('0').trim_end_matches('.');
                    out.push_str(if s.is_empty() || s == "-" { "0" } else { s });
                } else {
                    out.push_str("null");
                }
            }
            J::S(s) => esc(out, s),
            J::A(v) => {
                if v.is_empty() {
                    out.push_str("[]");
                    return;
                }
                // Short arrays of scalars on one line.
                if v.len() <= 24 && v.iter().all(|x| matches!(x, J::I(_) | J::F(_) | J::B(_) | J::Null | J::S(_))) {
                    out.push('[');
                    for (i, x) in v.iter().enumerate() {
                        if i > 0 {
                            out.push_str(", ");
                        }
                        x.write(out, ind);
                    }
                    out.push(']');
                    return;
                }
                out.push_str("[\n");
                for (i, x) in v.iter().enumerate() {
                    out.push_str(&pad(ind + 1));
                    x.write(out, ind + 1);
                    if i + 1 < v.len() {
                        out.push(',');
                    }
                    out.push('\n');
                }
                out.push_str(&pad(ind));
                out.push(']');
            }
            J::O(kv) => {
                if kv.is_empty() {
                    out.push_str("{}");
                    return;
                }
                out.push_str("{\n");
                for (i, (k, x)) in kv.iter().enumerate() {
                    out.push_str(&pad(ind + 1));
                    esc(out, k);
                    out.push_str(": ");
                    x.write(out, ind + 1);
                    if i + 1 < kv.len() {
                        out.push(',');
                    }
                    out.push('\n');
                }
                out.push_str(&pad(ind));
                out.push('}');
            }
        }
    }
}

fn esc(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

macro_rules! obj {
    ($($k:expr => $v:expr),* $(,)?) => { J::O(vec![$(($k.to_string(), J::from($v))),*]) };
}

impl From<bool> for J {
    fn from(b: bool) -> J {
        J::B(b)
    }
}
macro_rules! from_int {
    ($($t:ty),*) => {$(impl From<$t> for J { fn from(i: $t) -> J { J::I(i as i64) } })*};
}
from_int!(i8, i16, i32, i64, u8, u16, u32, u64, usize);
impl From<f64> for J {
    fn from(f: f64) -> J {
        J::F(f)
    }
}
impl From<&str> for J {
    fn from(s: &str) -> J {
        J::S(s.to_string())
    }
}
impl From<String> for J {
    fn from(s: String) -> J {
        J::S(s)
    }
}
impl<T: Into<J>> From<Option<T>> for J {
    fn from(o: Option<T>) -> J {
        o.map_or(J::Null, Into::into)
    }
}
impl<T: Into<J>> From<Vec<T>> for J {
    fn from(v: Vec<T>) -> J {
        J::A(v.into_iter().map(Into::into).collect())
    }
}

fn arr<T: Copy + Into<J>>(v: &[T]) -> J {
    J::A(v.iter().map(|&x| x.into()).collect())
}

fn stats_obj(s: &[i16]) -> J {
    J::O(STAT_NAMES.iter().zip(s).map(|(n, &v)| (n.to_string(), J::I(v as i64))).collect())
}

fn stats_obj_u(s: &[u16]) -> J {
    J::O(STAT_NAMES.iter().zip(s).map(|(n, &v)| (n.to_string(), J::I(v as i64))).collect())
}

struct Out {
    dir: PathBuf,
}

impl Out {
    fn put(&self, name: &str, j: J) {
        let mut s = String::new();
        j.write(&mut s, 0);
        s.push('\n');
        std::fs::write(self.dir.join(name), s).expect("write");
        eprintln!("wrote {name}");
    }
    fn put_text(&self, name: &str, s: String) {
        std::fs::write(self.dir.join(name), s).expect("write");
        eprintln!("wrote {name}");
    }
}

const SLOT_KEYS: [&str; 15] = ["weapon", "ability", "armor", "ring", "key", "potion", "token", "material", "elixir", "coin", "resource", "tool", "food", "plan", "recall"];

fn slot_key(s: u8) -> &'static str {
    SLOT_KEYS.get(s as usize).copied().unwrap_or("unknown")
}

fn category_key(c: Option<usize>) -> J {
    J::from(c.map(|c| match c {
        tn::M_GEAR => "ordinary_gear",
        tn::M_RARE => "rare_gear_t7_plus",
        tn::M_UT => "untiered",
        tn::M_SET => "set_piece",
        tn::M_ELIXIR => "stat_elixir",
        tn::M_PLAN => "forge_plan",
        tn::M_EVENT => "event_gear",
        tn::M_GOLD => "currency",
        _ => "other",
    }))
}

/// The key of an item's picture in `content/sprites/items/index.json`, as the client picks it
/// (`crates/client/src/assets.rs::icon_key`, copied here: the client is not a dependency).
fn icon_key(it: &item::Item, content: &Content) -> String {
    match it.slot {
        item::RING => format!("Ring/{}", it.tier),
        _ if it.untiered() => format!("{}/UT", it.kind_name()),
        item::KEY => {
            let grade = match content.dungeons.get(it.kind as usize).map_or(0, |d| d.tier) {
                0..=2 => 0,
                3..=4 => 1,
                _ => 2,
            };
            format!("Key/{grade}")
        }
        item::COIN => "coin".to_string(),
        item::TOKEN => match it.kind {
            0 => "scroll",
            1 => "pouch",
            _ => "egg",
        }
        .to_string(),
        item::POTION => ["potion-hp", "potion-mp", "potion-yellow", "potion-purple"][it.kind as usize & 3].to_string(),
        item::MATERIAL => ["herb", "ore", "gem"][(it.kind as usize).min(2)].to_string(),
        item::ELIXIR => format!("elixir/{}", it.kind),
        item::RESOURCE => format!("res/{}", it.kind),
        item::FOOD => format!("food/{}", it.kind),
        item::PLAN => "plan".to_string(),
        item::RECALL => "recall".to_string(),
        item::TOOL => format!("{}/{}", if it.kind == item::ROD { "rod" } else { "pick" }, it.tier),
        item::WEAPON if it.mods.variant > 0 => match item::variant_def(it.kind, it.mods.variant) {
            Some(d) => d.3.to_string(),
            None => format!("{}/{}", it.kind_name(), it.tier),
        },
        _ => format!("{}/{}", it.kind_name(), it.tier),
    }
}

fn effect_key(e: item::Effect) -> String {
    format!("{e:?}")
}

fn status_name(s: u8) -> J {
    if s == class::NO_STATUS {
        J::Null
    } else {
        J::from(status::NAMES.get(s as usize).copied().unwrap_or("?"))
    }
}

fn tiles(fx: i64) -> f64 {
    fx as f64 / ONE as f64
}

/// A dungeon table row's finish as configuration `c` resolves it (`LootConfig::row_finish`); a
/// row with a pool resolves per item drawn, so its words say so.
fn row_finish(c: &lw_shared::loot::LootConfig, pools: &[lw_shared::loot::Pool], d: &lw_shared::dungeon::DungeonDef, l: &lw_shared::dungeon::Loot) -> String {
    match l.pool {
        Some(p) => format!("per item drawn from the pool (pool finish {})", lw_shared::loot::finish_words(pools[p as usize].finish)),
        None => lw_shared::loot::finish_words(c.row_finish(d, l, None, l.def)),
    }
}

/// A dungeon's or boss's own loot rule (`loot::LootRule`): each field null when not set.
fn rule_j(r: &lw_shared::loot::LootRule) -> J {
    obj! {
        "chances_by" => r.chances_by.map(|s| s.name()),
        "gear_tier_by" => r.gear_tier_by.map(|s| s.name()),
        "potions_by" => r.potions_by.map(|s| s.name()),
        "gear_finish" => r.gear.map(|g| lw_shared::loot::finish_words(lw_shared::loot::Finish::Rolled(g.q, g.e))),
        "loot_finish" => r.rows.map(lw_shared::loot::finish_words),
    }
}

/// The level-20 stats a class reaches on an average roll (its caps), as the benchmark's
/// reference character: no gear stats, no prestige, no elixirs.
fn ref_stats(c: u8) -> [u16; STAT_COUNT] {
    let mut s = [0u16; STAT_COUNT];
    for (i, v) in s.iter_mut().enumerate() {
        *v = class::base_cap(c, i);
    }
    s
}

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "audit-out".into()));
    std::fs::create_dir_all(&dir).expect("out dir");
    let out = Out { dir };
    let content = Content::shipped();
    let dungeons = &content.dungeons;

    // ---- build ------------------------------------------------------------------------
    out.put(
        "code_versions.json",
        obj! {
            "protocol" => lw_protocol::PROTOCOL,
            "content_hash" => format!("{:016x}", content.hash),
            "item_registry_version" => 1u8,
            "class_count_defined" => CLASS_COUNT,
            "classes_playable" => class::PLAYABLE.len(),
            "max_level" => class::MAX_LEVEL,
            "danger_rings" => cfg::MAX_TIER,
            "gear_max_tier" => item::MAX_TIER,
            "ability_max_tier" => item::ABILITY_MAX_TIER,
            "ring_max_tier" => item::RING_MAX_TIER,
            "tick_hz" => TICK_HZ,
            "pvp_enabled" => class::PVP_ENABLED,
            "teleport_cooldown_secs" => class::TELEPORT_COOLDOWN_SECS,
            "knob_count" => tn::KNOBS.len(),
            "enchantment_count" => item::ENCHANTS.len() - 1,
            "untiered_count" => item::UT_ITEMS.len(),
            "pet_species" => pet::SPECIES.len(),
            "monsters_in_pack" => content.monsters.len(),
            "dungeons_in_pack" => content.dungeons.len(),
            "sets_in_pack" => content.sets.len(),
            "blueprints_in_pack" => content.blueprints.len(),
            "feats_in_pack" => content.feats.len(),
        },
    );

    // ---- items ------------------------------------------------------------------------
    let registry = &content.items;
    let mut defs: Vec<u32> = item::all_defs();
    let retired = item::retired_defs();
    for &d in &retired {
        if !defs.contains(&d) {
            defs.push(d);
        }
    }
    // Registry rows the code lists nowhere else (kept so nothing is missed).
    for row in &registry.defs {
        if !defs.contains(&row.def) {
            defs.push(row.def);
        }
    }
    let shop_set: std::collections::HashSet<u64> = town::shop_catalogue(dungeons).into_iter().collect();
    let mut items_j = Vec::new();
    let mut variants_csv = String::from("def_id,key,name,slot,family,tier,rarity,rarity_name,enchant_slots,max_enchant_grade,reference_price,shop_price,price_multiplier_pct,awakened_signature,loot_category\n");
    for &d in &defs {
        let g = item::def_gear(d);
        let Some(it) = item::item(g) else {
            items_j.push(obj! {"def_id" => d, "error" => "def does not resolve to an item"});
            continue;
        };
        let row = registry.get(d);
        let key = item::def_key(d);
        let set_of = set::of(d);
        let market_code = town::plain(g);
        let is_gear = it.slot <= item::RING;
        let wearers = if is_gear { it.wearers() } else { Vec::new() };
        let ext = (g >> item::EXT_AT & 0x1F) as u8;
        let mut o: Vec<(String, J)> = vec![
            ("def_id".into(), J::from(d)),
            ("key".into(), J::from(key)),
            ("base_id".into(), J::from(it.id)),
            ("id_page".into(), J::from(it.id >> 8)),
            ("tier_byte".into(), J::from(ext)),
            ("weapon_variant".into(), J::from(d >> 16 & 15)),
            ("name".into(), J::from(it.name())),
            ("code_name".into(), J::from(it.code_name())),
            ("slot".into(), J::from(slot_key(it.slot))),
            ("slot_code".into(), J::from(it.slot)),
            ("equipment_slot".into(), if is_gear { J::from(item::SLOT_NAMES[it.slot as usize]) } else { J::Null }),
            ("family".into(), J::from(it.kind_name())),
            ("kind".into(), J::from(it.kind)),
            ("tier".into(), if is_gear { J::from(it.tier) } else { J::from(it.tier) }),
            ("tier_label".into(), J::from(it.tier_label())),
            ("untiered".into(), J::from(it.untiered())),
            ("power".into(), J::from(it.power())),
            ("compatible_classes".into(), J::A(wearers.iter().map(|&c| J::from(c)).collect())),
            ("compatible_class_names".into(), J::A(wearers.iter().map(|&c| J::from(class::class(c).name)).collect())),
            ("base_stats".into(), if is_gear { stats_obj(&it.bonus()) } else { J::Null }),
            ("description".into(), J::from(it.describe())),
            ("registry_row".into(), match row {
                Some(r) => obj! {"version" => r.version, "retired" => r.retired, "value" => r.value, "class" => r.class, "kind" => r.kind.clone(), "family" => r.family.clone(), "has_pattern" => r.pattern.is_some()},
                None => J::Null,
            }),
            ("retired".into(), J::from(retired.contains(&d) || row.is_some_and(|r| r.retired))),
            ("set".into(), match &set_of {
                Some((idx, name, pieces)) => obj! {"index" => *idx, "name" => name.clone(), "pieces_in_set" => *pieces},
                None => J::Null,
            }),
            ("reference_price".into(), J::from(town::price_in(g, dungeons))),
            ("reference_price_source".into(), J::from(if itemdef::value_of(d).is_some() { "items.json value" } else { "code price table (town::code_price)" })),
            ("in_shop_catalogue".into(), J::from(shop_set.contains(&g))),
            ("shop_price".into(), if shop_set.contains(&g) { J::from(town::shop_cost(g, dungeons)) } else { J::Null }),
            ("opens_dungeon".into(), if it.slot == item::KEY { J::from(content.dungeons.get(it.kind as usize).map(|d| d.id.clone())) } else { J::Null }),
            ("market_code".into(), J::from(format!("{market_code:#x}"))),
            ("tradeable_market".into(), J::from(town::tradeable(market_code))),
            ("market_buy_limit_4h".into(), J::from(town::buy_limit(market_code))),
            ("insurable".into(), J::from(town::insurable(g))),
            ("insurance_cost".into(), J::from(town::insurance_cost(g, dungeons))),
            ("pack_stackable".into(), J::from(item::pack_stack(g).is_some())),
            ("bank_stackable".into(), J::from(item::bank_stack(g).is_some())),
            ("stack_max".into(), J::from(if it.slot == item::COIN { item::COIN_MAX } else if item::bank_stack(g).is_some() || item::pack_stack(g).is_some() { item::STACK_MAX as i64 } else { 1 })),
            ("enchantable".into(), J::from(is_gear)),
            ("max_enchant_grade".into(), if is_gear { J::from(item::max_grade(it.tier)) } else { J::Null }),
            ("loot_category".into(), category_key(loot_category(g, false))),
            ("loot_category_from_event_boss".into(), category_key(loot_category(g, true))),
            ("icon_key".into(), J::from(icon_key(&it, &content))),
            ("bag_color".into(), J::from(item::BAG_NAMES[item::bag_color_of(&it) as usize % item::BAG_NAMES.len()])),
        ];
        // Weapons: how they fire.
        if it.slot == item::WEAPON {
            let fam = &class::FAMILY_WEAPONS[it.kind as usize % class::FAMILY_WEAPONS.len()];
            let pat = itemdef::pattern_of(g);
            let shot = content.shot(fam.shot_in(&content));
            o.push((
                "weapon".into(),
                obj! {
                    "family_pattern" => fam.name,
                    "shots_per_volley" => fam.shots,
                    "spread_deg" => fam.spread as f64 * 360.0 / 65536.0,
                    "base_damage_roll_t0" => arr(&[fam.dmg.0, fam.dmg.1]),
                    "rate_of_fire_pct" => fam.rate_pct,
                    "damage_formula" => "roll(lo..hi) * (100 + 35 * tier) / 100 * (50 + 2 * ATT) / 100, min 1 (class::weapon_roll)",
                    "tier_used_for_damage" => it.tier,
                    "avg_volley_damage_att0" => class::weapon_avg(fam, it.tier, 0),
                    "avg_volley_damage_att50" => class::weapon_avg(fam, it.tier, 50),
                    "range_tiles" => tiles(fam.range(&content) as i64),
                    "pierce" => shot.pierce,
                    "armor_pierce" => shot.armor_pierce,
                    "content_shot_id" => shot.id.clone(),
                    "unique_pattern" => match pat {
                        Some(p) => obj! {"shot" => p.shot.map(|s| content.shot(s).id.clone()), "shots" => p.shots, "rate_pct" => p.rate_pct, "damage_pct" => p.damage_pct, "range_pct" => p.range_pct, "pierce" => p.pierce},
                        None => J::Null,
                    },
                    "classes_firing_own_way" => J::A(wearers.iter().filter(|&&c| item::WEAPON_FAMILY[c as usize] == it.kind).map(|&c| J::from(class::class(c).name)).collect()),
                },
            ));
        }
        if it.slot == item::ABILITY {
            let users: Vec<J> = wearers.iter().map(|&c| {
                let a = item::worn_ability(c, g);
                let (cost, cd) = item::ability_cost(c, g);
                obj! {"class" => class::class(c).name, "ability" => a.name, "mana_cost" => cost, "cooldown_ticks" => cd, "cooldown_secs" => cd as f64 / TICK_HZ as f64}
            }).collect();
            o.push(("ability_by_wearer".into(), J::A(users)));
        }
        items_j.push(J::O(o));
        // Rarity variants.
        if is_gear {
            for r in 0..=item::MAX_RARITY {
                let gm = g | (item::Mods { rarity: r, ..item::Mods::unpack(g) }).pack();
                let ref_p = town::default_price(gm);
                let plain_p = town::default_price(g).max(1);
                let awaken = r == item::MAX_RARITY && it.slot == item::WEAPON && it.kind < 8;
                let _ = writeln!(
                    variants_csv,
                    "{d},{},\"{}\",{},{},{},{r},{},{r},{},{ref_p},{},{},{awaken},{}",
                    item::def_key(d).unwrap_or_default(),
                    it.name().replace('"', "'"),
                    slot_key(it.slot),
                    it.kind_name(),
                    it.tier_label(),
                    item::RARITY_NAMES[r as usize],
                    item::max_grade(it.tier),
                    if r == 0 { town::shop_cost(g, dungeons).map_or(String::new(), |v| v.to_string()) } else { String::new() },
                    ref_p * 100 / plain_p,
                    match loot_category(g, false) {
                        Some(c) => format!("{c}"),
                        None => String::new(),
                    }
                );
            }
        }
    }
    out.put("items_code.json", J::A(items_j));
    out.put_text("item_variants.csv", variants_csv);

    // ---- enchantments ------------------------------------------------------------------
    let ench: Vec<J> = item::ENCHANTS
        .iter()
        .enumerate()
        .skip(1)
        .map(|(k, e)| {
            let slots: Vec<J> = (0..4u8).filter(|s| e.slots & (1 << s) != 0).map(|s| J::from(slot_key(s))).collect();
            let effects: Vec<J> = (1..=4u8)
                .map(|g| {
                    let en = item::Ench { kind: k as u8, grade: g };
                    obj! {"grade" => g, "text" => en.describe(), "effects" => J::A(en.effects().map(|(ef, v)| obj!{"effect" => effect_key(ef), "value" => v, "cap" => item::effect_cap(ef)}).collect())}
                })
                .collect();
            obj! {
                "kind" => k, "name" => e.name, "effect" => effect_key(e.effect), "values_by_grade" => arr(&e.values),
                "slots" => J::A(slots), "category" => format!("{:?}", e.cat), "unique" => e.unique(),
                "rollable" => e.slots != 0 && !matches!(e.cat, item::Cat::Awakened),
                "grades" => J::A(effects),
            }
        })
        .collect();
    let rarity: Vec<J> = (0..=item::MAX_RARITY)
        .map(|r| obj! {"rarity" => r, "name" => item::RARITY_NAMES[r as usize], "enchant_slots" => r, "price_pct" => town::RARITY_PRICE_PCT[r as usize]})
        .collect();
    let grades: Vec<J> = (0..=item::UT_TIER).map(|t| obj! {"tier" => t, "max_grade" => item::max_grade(t)}).collect();
    out.put(
        "enchantments.json",
        obj! {
            "enchantments" => J::A(ench),
            "rarities" => J::A(rarity),
            "max_grade_by_tier" => J::A(grades),
            "max_enchants_per_item" => item::MAX_ENCHANTS,
            "awakened_base_kind" => item::AWAKENED_BASE,
            "rarity_roll_odds_pct" => obj!{
                "ordinary_drop" => arr(&[40u32, 35, 25, 2]),
                "boss_drop" => arr(&[70u32, 50, 35, 6]),
                "final_boss_pieces" => J::A(vec![arr(&[100u32, 100, 50, 25]), arr(&[100u32, 50, 35, 10]), arr(&[100u32, 50, 35, 10])]),
                "untiered" => arr(&[100u32, 100, 40, 10]),
                "meaning" => "Chance in percent to climb from Common to Uncommon, Uncommon to Rare, Rare to Legendary, Legendary to Divine; each step rolls only if the previous succeeded (item::roll_mods_for)",
            },
            "unique_draw" => "On a Legendary or Divine, each enchantment draw picks from the unique pool 1 time in 4 (item::new_enchant_luck)",
            "grade_roll" => "Grade = 1 + min of two uniform draws below the tier's max grade (luck 0); enchanting table luck 1: one draw, luck 2: max of two",
            "loot_effect_cap_pct" => item::capped(item::Effect::Loot, 10_000),
            "when_hit_rest_secs" => item::WHEN_HIT_REST_SECS,
            "second_wind_rest_ticks" => item::SECOND_WIND_REST,
        },
    );

    // ---- classes, weapons, abilities --------------------------------------------------
    let ability_j = |a: &class::Ability| -> J {
        obj! {
            "name" => a.name, "item" => a.item, "what" => a.what, "mana_cost" => a.cost, "cooldown_ticks" => a.cooldown,
            "cooldown_secs" => a.cooldown as f64 / TICK_HZ as f64, "heal" => a.heal, "heal_radius_tiles" => tiles(a.heal_radius as i64),
            "shots" => a.shots, "damage" => a.dmg, "damage_per_level" => a.dmg_per_level, "stun_ticks" => a.stun,
            "reach_tiles" => tiles(a.reach as i64), "blink_tiles" => tiles(a.blink as i64),
            "on_self" => obj!{"status" => status_name(a.on_self.0), "tenths" => a.on_self.1},
            "on_allies" => obj!{"status" => status_name(a.on_allies.0), "tenths" => a.on_allies.1},
            "on_hit" => obj!{"status" => status_name(a.on_hit.0), "tenths" => a.on_hit.1},
            "device" => a.device, "form" => a.form.0, "form_tenths" => a.form.1,
            "charge_ticks" => a.charge.0, "charge_power_pct" => a.charge.1, "on_hold" => status_name(a.on_hold),
            "cleanse" => a.cleanse, "leech_targets" => a.leech, "ward_tenths" => a.ward, "channel_ticks" => a.channel, "recall_tenths" => a.recall,
        }
    };
    let mut classes_j = Vec::new();
    for c in 0..CLASS_COUNT as u8 {
        let d = class::class(c);
        let gains: Vec<J> = d.gain.iter().map(|&(lo, hi)| arr(&[lo, hi])).collect();
        let caps: Vec<u16> = (0..STAT_COUNT).map(|s| class::base_cap(c, s)).collect();
        let ecaps: Vec<u8> = (0..STAT_COUNT).map(|s| class::elixir_cap(c, s)).collect();
        let styles: Vec<J> = (0..class::STYLES as u8)
            .map(|s| {
                let mut a = ability_j(class::ability_style(c, s + 1));
                if let J::O(kv) = &mut a {
                    kv.insert(0, ("style".into(), J::from(s + 1)));
                    kv.insert(1, ("style_name".into(), J::from(class::STYLE_NAMES[c as usize][s as usize])));
                }
                a
            })
            .collect();
        classes_j.push(obj! {
            "class_id" => c,
            "name" => d.name,
            "playable" => class::playable(c),
            "status" => if class::playable(c) { "implemented" } else { "retired" },
            "blurb" => d.blurb,
            "base_stats_level1" => stats_obj_u(&d.base),
            "gain_per_level_range" => J::O(STAT_NAMES.iter().zip(gains).map(|(n, g)| (n.to_string(), g)).collect()),
            "stat_caps_from_levels" => stats_obj_u(&caps),
            "elixir_caps" => J::O(STAT_NAMES.iter().zip(&ecaps).map(|(n, &v)| (n.to_string(), J::from(v))).collect()),
            "heal_cap_pct" => class::heal_cap_pct(c),
            "own_weapon_family" => item::WEAPON_KINDS[item::WEAPON_FAMILY[c as usize] as usize],
            "weapon_families" => J::A(item::weapon_families(c).into_iter().map(|f| J::from(item::WEAPON_KINDS[f as usize])).collect()),
            "ability_family" => item::ABILITY_FAMILY[c as usize],
            "armor_family" => item::ARMOR_FAMILY[c as usize],
            "starter_gear" => J::A(item::starter(c).iter().filter(|&&g| g != 0).map(|&g| J::from(item::item(g).map(|i| i.name()))).collect()),
            "own_weapon" => obj!{"name" => d.weapon.name, "shots" => d.weapon.shots, "spread_deg" => d.weapon.spread as f64 * 360.0 / 65536.0, "damage_roll_t0" => arr(&[d.weapon.dmg.0, d.weapon.dmg.1]), "rate_of_fire_pct" => d.weapon.rate_pct, "range_tiles" => tiles(d.weapon.range(&content) as i64), "content_shot_id" => content.shot(d.weapon.shot_in(&content)).id.clone()},
            "ability" => ability_j(&d.ability),
            "ability_styles" => J::A(styles),
            "untiered_items_for_class" => item::ut_for(c).len(),
            "general_untiered_pool_size" => item::ut_pool(c).len(),
        });
    }
    out.put(
        "classes.json",
        obj! {
            "classes" => J::A(classes_j),
            "playable_ids" => arr(&class::PLAYABLE),
            "stat_names" => J::A(STAT_NAMES.iter().map(|&s| J::from(s)).collect()),
            "formulas" => obj!{
                "attack_pct" => "50 + 2 * ATT (class::attack_pct)",
                "fire_rate" => "attacks/s = (1.5 + 6.5 * DEX / 75) * rate_pct / 100 (class::fire_period_q8)",
                "move_speed" => "tiles/tick = (3000 + 56 * SPD) / (750 * 30) (class::move_speed)",
                "after_defense" => "class::after_defense(dmg, def)",
                "ability_damage" => "(dmg + dmg_per_level * level) * wis_pct(WIS) / 100 * (100 + 20 * tier) / 100 (class::ability_damage)",
                "ability_heal" => "class::ability_heal(a, WIS, tier), capped per class by heal_cap_pct",
            },
            "prestige" => obj!{"max" => class::PRESTIGE_MAX, "gain_per_prestige" => stats_obj_u(&class::PRESTIGE_GAIN)},
            "elixir_gain" => stats_obj_u(&class::ELIXIR_GAIN),
        },
    );
    let fams: Vec<J> = class::FAMILY_WEAPONS
        .iter()
        .enumerate()
        .map(|(f, w)| {
            let per_tier: Vec<J> = (0..=item::MAX_TIER).chain([item::UT_TIER]).map(|t| obj! {"tier" => t, "avg_volley_att0" => class::weapon_avg(w, t, 0), "avg_volley_att75" => class::weapon_avg(w, t, 75)}).collect();
            obj! {
                "family" => f, "name" => w.name, "drops" => f != 0, "shots" => w.shots, "spread_deg" => w.spread as f64 * 360.0 / 65536.0,
                "damage_roll_t0" => arr(&[w.dmg.0, w.dmg.1]), "rate_of_fire_pct" => w.rate_pct,
                "range_tiles" => tiles(w.range(&content) as i64), "pierce" => content.shot(w.shot_in(&content)).pierce,
                "armor_pierce" => content.shot(w.shot_in(&content)).armor_pierce,
                "wielders" => J::A(class::PLAYABLE.iter().filter(|&&c| item::wields(c, f as u8)).map(|&c| J::from(class::class(c).name)).collect()),
                "per_tier" => J::A(per_tier),
                "variants" => J::A(item::WEAPON_VARIANTS.iter().filter(|v| v.0 as usize == f).map(|v| obj!{"tier" => v.1, "name" => v.2}).collect()),
            }
        })
        .collect();
    out.put("weapons.json", obj! {"families" => J::A(fams), "variant_odds_one_in" => item::VARIANT_ODDS, "also_from_tier" => item::ALSO_FROM_TIER, "also_odds" => item::ALSO_ODDS});

    // ---- combat benchmarks (theoretical, from the formulas) ----------------------------
    let mut bench = String::from("kind,class,item_family,tier,attack_stat,dexterity,wisdom,shots_per_volley,avg_volley_damage,attacks_per_sec,single_target_dps,vs_def_0_dps,vs_def_danger10_dps,vs_def_danger20_dps,range_tiles,pierce,armor_pierce,mana_cost,cooldown_secs,ability_damage,ability_heal,damage_per_mana,measurement\n");
    for &c in class::PLAYABLE.iter() {
        let s = ref_stats(c);
        for f in item::weapon_families(c) {
            let w = if f == item::WEAPON_FAMILY[c as usize] { &class::class(c).weapon } else { &class::FAMILY_WEAPONS[f as usize] };
            let shot = content.shot(w.shot_in(&content));
            for t in 0..=item::MAX_TIER {
                let avg = class::weapon_avg(w, t, s[class::ATT]) as f64;
                let per_q8 = class::fire_period_q8(s[class::DEX], w.rate_pct) as f64;
                let aps = TICK_HZ as f64 * 256.0 / per_q8;
                let per_shot = avg;
                let dps = |def: i32| {
                    let after = if shot.armor_pierce { per_shot } else { class::after_defense(per_shot as i32, def) as f64 };
                    after * w.shots as f64 * aps
                };
                let _ = writeln!(
                    bench,
                    "weapon,{},{},{t},{},{},{},{},{avg},{aps:.4},{:.2},{:.2},{:.2},{:.2},{:.2},{},{},,,,,,theoretical_formula",
                    class::class(c).name,
                    item::WEAPON_KINDS[f as usize],
                    s[class::ATT],
                    s[class::DEX],
                    s[class::WIS],
                    w.shots,
                    avg * w.shots as f64 * aps,
                    dps(0),
                    dps(monster_def(10)),
                    dps(monster_def(20)),
                    tiles(w.range(&content) as i64),
                    shot.pierce,
                    shot.armor_pierce
                );
            }
        }
        for t in 0..=item::ABILITY_MAX_TIER {
            let a = &class::class(c).ability;
            let dmg = class::ability_damage(a, class::MAX_LEVEL, s[class::WIS], t);
            let heal = if a.heal != 0 { class::ability_heal(a, s[class::WIS], t) } else { 0 };
            let total = dmg as f64 * a.shots.max(1) as f64;
            let _ = writeln!(
                bench,
                "ability,{},{},{t},{},{},{},{},,,,,,,,,,{},{:.2},{dmg},{heal},{},theoretical_formula",
                class::class(c).name,
                a.name,
                s[class::ATT],
                s[class::DEX],
                s[class::WIS],
                a.shots,
                a.cost,
                a.cooldown as f64 / TICK_HZ as f64,
                if a.cost > 0 { format!("{:.3}", total / a.cost as f64) } else { String::new() }
            );
        }
    }
    out.put_text("combat_benchmarks.csv", bench);

    // ---- sets --------------------------------------------------------------------------
    let sets_j: Vec<J> = content
        .sets
        .iter()
        .map(|s| {
            let th: Vec<J> = s
                .thresholds
                .iter()
                .map(|t| {
                    let fx: Vec<(String, J)> = set::FX_NAMES.iter().zip(t.fx.iter()).filter(|(_, &v)| v != 0).map(|(n, &v)| (n.to_string(), J::from(v))).collect();
                    obj! {
                        "pieces" => t.pieces, "stats" => stats_obj(&t.stats), "damage_pct" => t.dmg_pct, "effects" => J::O(fx),
                        "proc" => match &t.proc { Some(p) => obj!{"on" => set::ON_NAMES[p.on as usize % 4], "every" => p.every, "status" => status_name(p.status), "device" => p.device.clone(), "power_pct" => p.power_pct}, None => J::Null },
                    }
                })
                .collect();
            obj! {
                "id" => s.id.clone(), "name" => s.name.clone(),
                "pieces" => J::A(s.pieces.iter().map(|&d| obj!{"def_id" => d, "key" => item::def_key(d), "name" => item::item(item::def_gear(d)).map(|i| i.name()), "resolves" => item::item(item::def_gear(d)).is_some()}).collect()),
                "thresholds" => J::A(th),
            }
        })
        .collect();
    out.put("sets.json", obj! {"sets" => J::A(sets_j), "resist_max_pct" => set::RESIST_MAX, "equalize_max" => set::EQUALIZE_MAX, "stacking" => "Thresholds of one set add up as more pieces are worn; effects with caps are capped by item::effect_cap (set::bonus_in)"});

    // ---- pets --------------------------------------------------------------------------
    let species: Vec<J> = pet::SPECIES.iter().enumerate().map(|(i, s)| obj! {"id" => i, "name" => s.name, "min_rarity" => pet::RARITY_NAMES[s.rarity as usize % 5], "retired" => matches!(s.look, pet::Look::Retired)}).collect();
    let abil: Vec<J> = pet::ABILITIES.iter().enumerate().skip(1).map(|(k, a)| obj! {"kind" => k, "name" => a.name, "text" => a.text, "base" => a.base, "period_ticks" => a.period, "retired" => a.text == "Retired"}).collect();
    let mut eggs = Vec::new();
    for t in 1..=cfg::MAX_TIER {
        eggs.push(obj! {"tier" => t, "egg_chance_per_10000_normal" => pet::egg_chance(t, false), "egg_chance_per_10000_boss" => pet::egg_chance(t, true)});
    }
    let mut found = Vec::new();
    for t in [1u8, 5, 10, 15, 20] {
        for boss in [false, true] {
            let mut n = [0u64; 5];
            for i in 0..200_000u64 {
                n[pet::found_rarity(t, boss, mix(i ^ 0xFEED)) as usize % 5] += 1;
            }
            found.push(obj! {"tier" => t, "boss" => boss, "rarity_share_sampled" => J::A(n.iter().map(|&x| J::F(x as f64 / 200_000.0)).collect()), "samples" => 200_000u32});
        }
    }
    let mut prices = Vec::new();
    for r in 0..pet::RARITIES as u8 {
        let ups: Vec<i64> = (1..pet::MAX_LEVEL).map(|l| pet::upgrade_price(r, l)).collect();
        prices.push(obj! {"rarity" => pet::RARITY_NAMES[r as usize], "egg_price" => pet::EGG_PRICE[r as usize], "skill_slots" => pet::RARITY_SLOTS[r as usize], "power_pct" => pet::RARITY_PCT[r as usize], "upgrade_price_level_1_to_9" => arr(&ups), "reroll_price" => pet::reroll_price(r)});
    }
    out.put(
        "pets.json",
        obj! {
            "species" => J::A(species), "abilities" => J::A(abil), "rarities" => J::A(prices),
            "max_level" => pet::MAX_LEVEL, "max_pets" => pet::MAX_PETS, "max_eggs" => pet::MAX_EGGS, "hatch_secs" => pet::HATCH_SECS,
            "max_abilities" => pet::MAX_ABILITIES, "guard_cap_pct" => pet::GUARD_CAP,
            "egg_chance_by_tier" => J::A(eggs), "egg_chance_unit" => "per 10,000 kills, before the Forager bonus (x (100 + forager%) / 100)",
            "found_egg_rarity" => J::A(found),
        },
    );

    // ---- knobs -------------------------------------------------------------------------
    let knobs: Vec<J> = tn::KNOBS.iter().enumerate().map(|(i, k)| obj! {"index" => i, "key" => k.key, "tab" => tn::TABS[k.tab], "label" => k.label, "default" => k.def, "min" => k.min, "max" => k.max, "step" => k.step, "unit" => format!("{:?}", k.unit)}).collect();
    out.put("tuning_knobs.json", obj! {"knobs" => J::A(knobs), "boosts" => J::A(tn::BOOST_KEYS.iter().map(|&k| J::from(k)).collect()), "boost_max_pct" => tn::BOOST_MAX, "mode_fields" => tn::MODE_FIELDS, "mode_base_index" => tn::MODE_BASE, "source" => "crates/shared/src/tune.rs::KNOBS (live values in a server's tuning.cfg may differ)"});

    // ---- realm dangers -----------------------------------------------------------------
    let tier_dist = |danger: u8, boss: bool| -> Vec<(u8, f64)> {
        // drop_for's tier roll, exactly.
        let base_t = item::gear_tier_for(danger);
        let mut m: BTreeMap<u8, f64> = BTreeMap::new();
        for roll in 0..100u32 {
            let t = match roll {
                0..=59 if danger > 10 && boss => base_t,
                _ if danger > 10 && boss => base_t + 1,
                0..=24 => base_t.saturating_sub(1),
                25..=89 => base_t,
                _ => base_t + 1,
            };
            let cap = if danger <= 10 { item::WILD_TOP_TIER + 2 * boss as u8 } else { item::MAX_TIER };
            let t = (t + (boss && danger <= 10) as u8).min(cap);
            *m.entry(t).or_default() += 0.01;
        }
        m.into_iter().collect()
    };
    let rarity_dist = |odds: [u32; 4]| -> Vec<f64> {
        let mut p = vec![0.0; 5];
        let mut reach = 1.0;
        for (r, &o) in odds.iter().enumerate() {
            p[r] = reach * (1.0 - o as f64 / 1_000_000.0);
            reach *= o as f64 / 1_000_000.0;
        }
        p[4] = reach;
        p
    };
    let mut dangers = Vec::new();
    for d in 1..=cfg::MAX_TIER {
        let ring = d as usize - 1;
        let (h, o, e) = DROPS[d as usize - 1];
        let mut bm = [0u64; 3];
        for i in 0..20_000u64 {
            let x = boss_materials(d, 0, false, mix(i ^ 0xB055));
            for m in 0..3 {
                bm[m] += x[m] as u64;
            }
        }
        let td = |boss| J::A(tier_dist(d, boss).into_iter().map(|(t, p)| obj! {"tier" => t, "p" => p}).collect());
        // Sampled check of drop_for (the game's own function) for the tier spread.
        let mut sampled: BTreeMap<u8, u64> = BTreeMap::new();
        let mut slots = [0u64; 4];
        let n = 50_000u64;
        for i in 0..n {
            let g = item::drop_for(d, false, None, item::LOOT_ANY, mix(i ^ ((d as u64) << 32)));
            if let Some(it) = item::item(g) {
                let t = if it.slot == item::WEAPON || it.slot == item::ARMOR { it.tier } else { 255 };
                if t != 255 {
                    *sampled.entry(t).or_default() += 1;
                }
                slots[it.slot as usize % 4] += 1;
            }
        }
        let wa: u64 = sampled.values().sum();
        dangers.push(obj! {
            "danger" => d,
            "realm_ring_exists" => true,
            "monster_hp_base" => monster_hp(d), "monster_bullet_damage" => monster_dmg(d), "monster_defense" => monster_def(d), "monster_fire_cooldown_ticks" => monster_fire_cd(d),
            "xp_per_kill_base" => xp_per_kill(d),
            "gear_tier_for" => item::gear_tier_for(d), "ability_tier_for_that" => item::ability_tier_for(item::gear_tier_for(d)), "ring_tier_for_that" => item::ring_tier_for(item::gear_tier_for(d)),
            "max_enchant_grade_at_that_tier" => item::max_grade(item::gear_tier_for(d)),
            "ordinary_gear_drop_pct" => item::GEAR_DROP_PCT[ring], "ordinary_potion_drop_pct" => item::POTION_DROP_PCT[ring],
            "drop_pct_note" => if d > 10 { "loot::RINGS row (explicit since 2026-12-15); rings 11-20 carry ring 10's chances, as the old clamp gave them, until Austin sets them" } else { "loot::RINGS row" },
            "material_drop_pct" => obj!{"herb" => h, "ore" => o, "essence" => e},
            "boss_material_mean_sampled" => obj!{"herb" => bm[0] as f64 / 20_000.0, "ore" => bm[1] as f64 / 20_000.0, "essence" => bm[2] as f64 / 20_000.0, "samples" => 20_000u32},
            "egg_chance_per_10000" => obj!{"normal" => pet::egg_chance(d, false), "boss" => pet::egg_chance(d, true)},
            "stat_elixirs_possible" => d >= item::ELIXIR_TIER,
            "bank_expansion_possible_from_bosses" => d >= item::BANK_EXPANSION_TIER,
            "gear_tier_distribution_exact" => obj!{"ordinary" => td(false), "boss" => td(true), "note" => "tier of the gear piece; abilities use ability_tier_for and rings ring_tier_for of it"},
            "weapon_armor_tier_distribution_sampled" => J::A(sampled.iter().map(|(&t, &c)| obj!{"tier" => t, "p" => c as f64 / wa.max(1) as f64}).collect()),
            "slot_share_sampled_theme_any" => obj!{"weapon" => slots[0] as f64 / n as f64, "ability" => slots[1] as f64 / n as f64, "armor" => slots[2] as f64 / n as f64, "ring" => slots[3] as f64 / n as f64, "samples" => n},
        });
    }
    out.put(
        "realm_dangers.json",
        obj! {
            "dangers" => J::A(dangers),
            "rarity_distribution_exact" => obj!{
                "ordinary" => J::A(rarity_dist(lw_shared::loot::Q_ORDINARY.odds).into_iter().map(J::F).collect()),
                "boss" => J::A(rarity_dist(lw_shared::loot::Q_BOSS.odds).into_iter().map(J::F).collect()),
                "untiered" => "at least Rare: Rare 60%, Legendary 36%, Divine 4% (odds [100,100,40,10] from Rare)",
                "order" => "Common, Uncommon, Rare, Legendary, Divine",
            },
            "loot_themes" => J::A(item::LOOT_THEMES.iter().zip(item::LOOT_BIAS.iter()).map(|(n, b)| obj!{"theme" => *n, "slot_weights_weapon_armor_ability_ring" => arr(&b.slots), "favoured_classes" => J::A(b.classes.iter().map(|&c| J::from(class::class(c).name)).collect())}).collect()),
            "class_pick" => "40% the looter's own class; else 2 in 3 one of the theme's classes (if any); else any playable class (item::themed_class)",
            "xp_need_by_level" => J::A((1..class::MAX_LEVEL).map(|l| obj!{"level" => l, "xp_to_next" => xp_need(l)}).collect()),
        },
    );

    // ---- crafting ----------------------------------------------------------------------
    let bp: Vec<J> = content
        .blueprints
        .iter()
        .enumerate()
        .map(|(i, b)| {
            obj! {
                "row" => i, "makes_def_id" => b.def, "makes_key" => item::def_key(b.def), "makes_name" => item::item(item::def_gear(b.def)).map(|x| x.name()),
                "metal" => item::METAL_NAMES[b.metal as usize % item::METALS], "ingots" => b.ingots, "essence" => b.essence,
                "component_def_id" => b.component, "component_key" => b.component.and_then(item::def_key),
                "learned_from_enemy" => if b.boss as usize >= content.monsters.len() { J::Null } else { J::from(content.monsters[b.boss as usize].id.clone()) },
                "kills_needed" => b.kills, "plan_only" => b.plan_only(), "forge_tier" => b.tier,
                "plan_item" => item::plan(i as u8).map(|g| item::def_key(item::def_id(g))),
            }
        })
        .collect();
    let stations: Vec<J> = (0..workshop::STATIONS as u8)
        .map(|s| obj! {"station" => workshop::NAMES[s as usize], "upgrade_to_2_cost_herb_ore_essence" => arr(&workshop::upgrade_cost(s, 2)), "upgrade_to_3_cost_herb_ore_essence" => arr(&workshop::upgrade_cost(s, 3)), "upgrade_secs" => arr(&[workshop::upgrade_secs(2), workshop::upgrade_secs(3)])})
        .collect();
    let forge: Vec<J> = (0..=item::UT_TIER)
        .map(|t| {
            obj! {
                "item_tier" => t,
                "forge_ore_to_rarity_1_4" => J::A((1..=4u8).map(|r| J::from(workshop::forge_ore(t, r))).collect()),
                "enchant_reroll_gold" => workshop::enchant_gold(t),
                "enchant_essence_by_rarity_0_4" => J::A((0..=4u8).map(|r| J::from(workshop::enchant_essence(t, r))).collect()),
                "item_forge_cost_gold" => item::forge_cost(t, false), "item_reroll_cost_gold" => item::forge_cost(t, true),
                "bench_cost_herb_ore_essence" => arr(&workshop::bench_cost(t)),
                "bench_ingots" => workshop::bench_ingots(t).map(|(m, n)| obj!{"metal" => item::METAL_NAMES[m as usize], "count" => n}),
                "scrap_yield_common_herb_ore_essence" => item::item(item::weapon(class::KNIGHT, t.min(item::MAX_TIER))).and_then(|_| workshop::scrap_yield(item::weapon(class::KNIGHT, t.min(6)))).map(|c| arr(&c)),
            }
        })
        .collect();
    let brews: Vec<J> = workshop::BREWS.iter().map(|b| obj! {"makes" => item::POTION_NAMES[b.kind as usize], "herbs" => b.herbs, "essence" => b.essence, "alchemy_tier" => b.tier}).collect();
    let cooks: Vec<J> = workshop::COOKS.iter().map(|c| obj! {"makes" => item::FOODS[c.food as usize].label(), "takes" => c.text(), "workbench_tier" => c.tier}).collect();
    let tools: Vec<J> = (0..item::TOOL_TIERS)
        .flat_map(|t| {
            [item::PICKAXE, item::ROD].into_iter().map(move |k| {
                let (cost, ing) = workshop::tool_cost(k, t);
                obj! {"tool" => if k == item::PICKAXE { item::PICKAXE_NAMES[t as usize] } else { item::ROD_NAMES[t as usize] }, "tier" => t, "cost_herb_ore_essence" => arr(&cost), "ingots" => ing.map(|(m, n)| obj!{"metal" => item::METAL_NAMES[m as usize], "count" => n})}
            })
        })
        .collect();
    let smelt: Vec<J> = (0..item::METALS as u8).map(|m| obj! {"metal" => item::METAL_NAMES[m as usize], "ore_per_ingot" => workshop::SMELT_ORE, "coal_per_ingot" => workshop::smelt_coal(m), "forge_tier" => workshop::metal_tier(m)}).collect();
    out.put(
        "crafting_code.json",
        obj! {
            "blueprints" => J::A(bp), "stations" => J::A(stations), "station_max_tier" => workshop::MAX_TIER,
            "forge_and_enchant_by_item_tier" => J::A(forge), "forge_rarity_cap_by_forge_tier" => J::A((1..=3u8).map(|t| obj!{"forge_tier" => t, "max_rarity" => item::RARITY_NAMES[workshop::forge_cap(t) as usize]}).collect()),
            "bench_item_tier_cap_by_bench_tier" => J::A((1..=3u8).map(|t| obj!{"bench_tier" => t, "max_item_tier" => workshop::bench_cap(t)}).collect()),
            "brews" => J::A(brews), "cooking" => J::A(cooks), "tools" => J::A(tools), "smelting" => J::A(smelt),
            "scrap_return_pct" => workshop::SCRAP_PCT, "job_secs" => workshop::JOB_SECS as f64,
        },
    );

    // ---- resources (gathering) ---------------------------------------------------------
    let mut nodes = Vec::new();
    for kind in 0..lw_shared::gather::KINDS as u8 {
        let mut counts: BTreeMap<String, (u64, u64)> = BTreeMap::new();
        let tools_to_try: Vec<u8> = (0..item::TOOL_TIERS).collect();
        for &tool in &tools_to_try {
            let mut per: BTreeMap<String, (u64, u64)> = BTreeMap::new();
            for i in 0..20_000u64 {
                let (g, n) = lw_shared::gather::roll(kind, tool, mix(i ^ 0x6A7E));
                let name = item::item(g).map_or("?".into(), |x| x.name());
                let e = per.entry(name).or_default();
                e.0 += 1;
                e.1 += n as u64;
            }
            if kind == lw_shared::gather::FISHING_SPOT || tool == 0 {
                let key = format!("tool tier {tool}");
                for (name, (c, n)) in per {
                    counts.insert(format!("{key}: {name}"), (c, n));
                }
            }
        }
        let name = match kind {
            k if k == lw_shared::gather::FISHING_SPOT => "Fishing Spot".to_string(),
            k if k == lw_shared::gather::COAL_SEAM => "Coal Seam".to_string(),
            m => format!("{} Vein", item::METAL_NAMES[m as usize % item::METALS]),
        };
        nodes.push(obj! {
            "node_kind" => kind, "name" => name,
            "yield_sampled" => J::A(counts.into_iter().map(|(k, (c, n))| obj!{"tool_and_item" => k, "share" => c as f64 / 20_000.0, "mean_count" => n as f64 / c.max(1) as f64}).collect()),
        });
    }
    let res_prices: Vec<J> = (0..item::RESOURCES as u8).map(|k| obj! {"resource" => item::RESOURCE_NAMES[k as usize], "reference_price" => town::resource_price(k)}).collect();
    out.put(
        "resources_code.json",
        obj! {
            "nodes" => J::A(nodes), "ore_yield_range" => arr(&[lw_shared::gather::ORE_YIELD.0, lw_shared::gather::ORE_YIELD.1]), "fish_yield_range" => arr(&[lw_shared::gather::FISH_YIELD.0, lw_shared::gather::FISH_YIELD.1]),
            "gather_secs" => lw_shared::gather::GATHER_SECS, "node_respawn_secs" => lw_shared::gather::RESPAWN_SECS,
            "vein_every_tiles_hash" => lw_shared::gather::VEIN_EVERY, "fish_every_tiles_hash" => lw_shared::gather::FISH_EVERY,
            "best_metal_by_ring" => J::A((1..=cfg::MAX_TIER).map(|r| obj!{"ring" => r, "metal" => item::METAL_NAMES[lw_shared::gather::ring_metal(r) as usize % item::METALS]}).collect()),
            "resource_reference_prices" => J::A(res_prices),
            "material_items" => J::A(item::MATERIAL_NAMES.iter().zip(town::STACK_PRICES).map(|(n, p)| obj!{"name" => *n, "reference_price" => p}).collect()),
        },
    );

    // ---- prices and store tables (code) --------------------------------------------------
    out.put(
        "price_tables_code.json",
        obj! {
            "weapon_prices_t0_t10_ut" => arr(&town::WEAPON_PRICES), "ring_prices_t0_t5" => arr(&town::RING_PRICES), "rarity_price_pct" => arr(&town::RARITY_PRICE_PCT),
            "abilities_and_armor" => "4/5 of the weapon price of their tier", "unique_enchant_multiplier" => 3u8,
            "stack_prices_herb_ore_essence_potion" => arr(&town::STACK_PRICES), "fortune_elixir" => town::FORTUNE_PRICE, "stat_elixir" => 250_000u32,
            "key_price_unit_x_tier_squared" => town::KEY_PRICE_UNIT, "plan_price" => town::PLAN_PRICE, "food_prices" => arr(&town::FOOD_PRICES),
            "shop" => obj!{"potion" => town::SHOP_POTION_PRICE, "tincture" => town::SHOP_TINCTURE_PRICE, "recall" => town::SHOP_RECALL_PRICE, "gear" => "2x reference price rounded up to 100, never untiered", "keys" => "1.5x key price rounded up to 50", "bank_expansion" => town::VAULT_UPGRADE_PRICE * 3 / 2, "never_buys" => true},
            "gold_packs" => J::A(town::GOLD_PACKS.iter().map(|p| obj!{"name" => p.name, "price_usd_cents" => p.cents, "gold" => p.gold, "gold_per_usd" => p.gold as f64 * 100.0 / p.cents as f64, "badge" => p.badge}).collect()),
            "bank" => obj!{"start_slots" => town::VAULT_START, "step" => town::VAULT_STEP, "max" => town::VAULT_MAX, "upgrade_price" => town::VAULT_UPGRADE_PRICE},
            "market" => obj!{"offer_slots" => town::OFFER_SLOTS, "tax_pct" => town::EXCHANGE_TAX_PCT, "tax_cap_per_item" => town::EXCHANGE_TAX_CAP, "max_price" => town::MAX_PRICE, "value_cap_default_worths" => town::VALUE_CAP, "max_qty" => town::MAX_QTY},
            "insurance_pct" => town::INSURANCE_PCT, "gold_scale_old_saves" => town::GOLD_SCALE,
            "battle_pass" => obj!{"tiers" => journey::PASS_TIERS, "points_per_tier" => journey::PASS_STEP, "premium_price_gold" => journey::PASS_PRICE},
            "gold_pouch" => obj!{"odds_one_in" => item::GOLD_POUCH_ODDS, "min" => item::GOLD_POUCH_MIN, "max" => item::GOLD_POUCH_MAX},
            "coin_max_stack" => item::COIN_MAX,
            "shop_catalogue_size" => town::shop_catalogue(dungeons).len(), "market_catalogue_size" => town::catalogue().len(),
        },
    );

    // ---- loot rules (the reward logic of World::roll_loot as data) -------------------------
    let fortune_cap = item::capped(item::Effect::Loot, 10_000);
    out.put(
        "loot_rules_code.json",
        obj! {
            "source" => "crates/kernel/src/world.rs::World::roll_loot (one roll per looter: killer salt 0, each helper its own salt), World::kill, World::pets_on_kill (crates/kernel/src/pets.rs)",
            "looters" => "Everyone who dealt at least the share of the enemy's health set by knob loot_share (see loot_share_default_pct) or earned support points, and stood near; each rolls the whole table for themselves. The Abyss's last boss: only the killer rolls here, the room is rewarded by World::legendary_stage_cleared.",
            "loot_share_default_pct" => tn::KNOBS[tn::LOOT_SHARE].def,
            "luck" => obj!{
                "loot_pct" => "100 + worn Loot (Fortunate) enchantments, capped + 15 while an Elixir of Fortune is active (Character::loot_pct)",
                "fortunate_cap_pct" => fortune_cap, "fortune_elixir_pct" => item::LOOT_BOOST_PCT, "fortune_elixir_secs" => item::LOOT_BOOST_SECS,
                "applies_to" => "ordinary gear chance, ordinary potion chance, a boss's second piece chance (50% x luck, max 100%), every dungeon table row; NOT pouches, elixirs, bank expansions, untiered, eggs, materials",
                "pet_forager" => "egg chance x (100 + Forager%) / 100 (World::pets_on_kill)",
            },
            "rolls" => J::A(vec![
                obj!{"id" => "materials", "kind" => "independent", "applies" => "every kill", "rule" => "herb, ore, essence each: chance DROPS[tier]% (x Materials knob x Materials boost) of 1", "mode_scaled" => false},
                obj!{"id" => "boss_materials", "kind" => "guaranteed_range", "applies" => "boss or final boss", "rule" => "config::boss_materials(tier, event, final): about pct x (tier+2)/15 each, 50-150%, plus a jackpot stack now and then; x Materials knob x mode boss_mats%", "mode_scaled" => "M_BOSS_MATS"},
                obj!{"id" => "gold_pouch", "kind" => "independent", "applies" => "every kill", "rule" => "1 in GOLD_POUCH_ODDS x 100 / Gold Pouch knob; opens for 1,000-100,000 coins", "odds_one_in" => item::GOLD_POUCH_ODDS, "mode_scaled" => "M_GOLD"},
                obj!{"id" => "stat_elixir", "kind" => "independent", "applies" => "tier >= ELIXIR_TIER", "rule" => "1 in ELIXIR_ODDS (bosses /10, dungeon: x100/Dungeon loot knob) x 100 / Elixirs knob; stat uniform of 8", "odds_one_in" => item::ELIXIR_ODDS, "min_tier" => item::ELIXIR_TIER, "mode_scaled" => "M_ELIXIR"},
                obj!{"id" => "bank_expansion", "kind" => "independent", "applies" => "boss, tier >= BANK_EXPANSION_TIER", "odds_one_in" => item::BANK_EXPANSION_ODDS, "min_tier" => item::BANK_EXPANSION_TIER, "mode_scaled" => false},
                obj!{"id" => "final_boss_pieces", "kind" => "guaranteed", "applies" => "the Abyss's last boss (killer)", "rule" => "item::drop_final_boss: three T8 pieces (own class Rare+, any class Uncommon+, own class Uncommon+); untiered 1 in UT_FINAL_ODDS", "ut_odds_one_in" => item::UT_FINAL_ODDS},
                obj!{"id" => "boss_gear", "kind" => "guaranteed_plus_conditional", "applies" => "boss (not final)", "rule" => "1 piece always (item::drop_for(danger, boss)); a 2nd with 50% x luck; a potion always (Elixir of Fortune instead 1 in 25, 1 in 4 for world event bosses)", "fortune_boss_odds_one_in" => item::FORTUNE_BOSS_ODDS, "fortune_event_odds_one_in" => item::FORTUNE_EVENT_ODDS},
                obj!{"id" => "event_boss_extra", "kind" => "guaranteed_plus_independent", "applies" => "world event boss (event 1) or holiday season boss (event 2)", "rule" => "always two pieces; season boss: both pieces one rarity better (forge_rarity); untiered 1 in UT_EVENT_ODDS/event; egg 35% (season 60%): Legendary 5%, Rare 25%, Uncommon 70%", "ut_odds_one_in" => item::UT_EVENT_ODDS},
                obj!{"id" => "ordinary_gear", "kind" => "independent", "applies" => "non-boss", "rule" => "chance per 1000 = GEAR_DROP_PCT[ring]*10 x dungeon boost/100 x luck/100 x Gear knob/100 x Loot boost/100 (integer arithmetic, in that order)"},
                obj!{"id" => "ordinary_potion", "kind" => "independent", "applies" => "non-boss", "rule" => "chance per 1000 = POTION_DROP_PCT[ring]*10 x same factors x Potions knob; item::potion_drop: 11/20 health, 6/20 mana, 1/20 Fury, 1/20 Warding (from tier 4, else health)"},
                obj!{"id" => "dungeon_table", "kind" => "independent_per_row", "applies" => "inside a dungeon, rows whose 'from' is the enemy", "rule" => "each row: chance per 1000 = per_1000 x luck/100 x Loot boost/100 (loot::table_per_1000); the item, or one drawn from the row's pool, is finished as the row says (loot::Finish): plain (Common, unenchanted) unless the row gives a quality or a rarity; every row in the pack is plain today", "mode_scaled" => "by loot_category of the item"},
                obj!{"id" => "pet_egg", "kind" => "independent", "applies" => "killer only", "rule" => "chance per 10,000 = pet::egg_chance(tier, boss) x (100+Forager)/100; rarity pet::found_rarity", "mode_scaled" => false},
                obj!{"id" => "realm_portal", "kind" => "independent_per_dungeon", "applies" => "realm kills of an enemy in a dungeon's dropped_by; realm elites (lair bosses) far enough out for dungeons with realm_elites", "rule" => "per 1000 = drop_per_1000 x Portals knob (realm_elites: its own per-1000 from its ring)", "mode_scaled" => false},
            ]),
            "character_mode_scaling" => "After all rolls, each dropped thing with a loot category is scaled once by the looter's mode percentage for it (tune.mode_pct(soft, category)): pct/100 copies plus one more with chance pct%100; at most 4 copies. Potions, keys, eggs, tokens, the Elixir of Fortune are never scaled (World::roll_loot, world::loot_category).",
            "dungeon_loot_boost" => "Inside a dungeon, ordinary gear/potion chances x Dungeon loot knob/100 (see dungeon_loot_knob_default_pct) and the stat-elixir odds divided by it",
            "dungeon_loot_knob_default_pct" => tn::KNOBS[tn::DUNGEON_LOOT].def,
            "rounding" => "All chances are integer arithmetic on 'per 1000' (or per 100/10,000) values; each multiplication truncates toward zero in the order written in the code.",
            "caps" => obj!{"copies_per_thing" => 4u8, "boss_second_piece_pct_max" => 100u8, "boss_materials_per_kind" => item::STACK_MAX as i64 * 4, "fortunate_pct" => fortune_cap},
        },
    );

    // ---- dungeons, as the game parsed them ------------------------------------------------
    let mid = |k: u16| content.monsters.get(k as usize).map_or(format!("#{k}"), |m| m.id.clone());
    let dj: Vec<J> = content
        .dungeons
        .iter()
        .enumerate()
        .map(|(i, d)| {
            obj! {
                "index" => i, "id" => d.id.clone(), "name" => d.name.clone(), "tier" => d.tier, "danger" => d.danger, "effective_danger" => d.danger.max(d.tier),
                "minion" => mid(d.minion), "boss" => mid(d.boss), "minions" => J::A(d.minions.iter().map(|&k| J::from(mid(k))).collect()), "elites" => J::A(d.elites.iter().map(|&k| J::from(mid(k))).collect()),
                "dropped_by" => J::A(d.dropped_by.iter().map(|&k| J::from(mid(k))).collect()), "drop_per_1000" => d.drop_per_1000,
                "realm_elites" => d.realm_elites.map(|(r, p)| obj!{"from_ring" => r, "per_1000" => p}), "event" => d.event, "in_world" => d.in_world,
                "legendary" => d.legendary, "next" => d.next.map(|n| content.dungeons[n as usize].id.clone()), "status_code" => d.status, "proof_status" => lw_shared::report::STATUS[(d.status as usize).min(7)],
                "loot" => J::A(d.loot.iter().map(|l| obj!{"from" => mid(l.from), "def_id" => l.def, "key" => item::def_key(l.def), "name" => item::item(item::def_gear(l.def)).map(|x| x.name()), "per_1000" => l.per_1000, "finish" => lw_shared::loot::finish_words(l.finish), "finish_live" => row_finish(&lw_shared::loot::LIVE, &content.pools, d, l), "finish_candidate" => row_finish(&lw_shared::loot::CANDIDATE, &content.pools, d, l), "pool" => l.pool.map(|p| content.pools[p as usize].id.clone())}).collect()),
                "loot_rule" => rule_j(&d.rule),
                "boss_loot_rules" => J::A(d.boss_rules.iter().map(|(k, r)| obj!{"enemy" => mid(*k), "rule" => rule_j(r)}).collect()),
                "rewards_by_config" => J::A(lw_shared::loot::CONFIGS.iter().map(|c| {
                    let one = |kind: u16, boss: bool| {
                        let r = c.kill_rules(Some(d), kind, boss, d.tier, d.danger.max(d.tier));
                        let (g, p) = c.kill_bp(&r);
                        obj!{"ring_row" => r.ring, "potion_ring_row" => r.potion_ring, "gear_tier_by_danger" => r.gear_danger, "ordinary_gear_bp" => if boss { J::Null } else { J::from(g) }, "ordinary_potion_bp" => if boss { J::Null } else { J::from(p) }, "gear_finish" => lw_shared::loot::finish_words(lw_shared::loot::Finish::Rolled(r.gear.q, r.gear.e))}
                    };
                    obj!{"config" => c.id, "monsters" => one(d.minion, false), "boss" => one(d.boss, true)}
                }).collect()),
            }
        })
        .collect();
    out.put("dungeons_code.json", J::A(dj));

    // ---- what the loot rolls can give (sampled from the game's own functions) -------------
    // Every design each roll function can produce, found by drawing it many times with fixed
    // seeds. A design reached here is obtainable by that roll; one not reached may still come
    // from a table, the shop, crafting or a reward (see items.json acquisition in the package).
    let mut reach: BTreeMap<u32, BTreeMap<&'static str, u64>> = BTreeMap::new();
    let mut note = |g: u64, src: &'static str| {
        if g != 0 {
            *reach.entry(item::def_id(g)).or_default().entry(src).or_default() += 1;
        }
    };
    let mut draws: BTreeMap<&'static str, u64> = BTreeMap::new();
    let mut n = 0u64;
    for danger in 1..=cfg::MAX_TIER {
        for boss in [false, true] {
            for cl in class::PLAYABLE.iter().map(|&c| Some(c)).chain([None]) {
                for theme in 0..item::LOOT_THEMES.len() as u8 {
                    for _ in 0..300 {
                        n += 1;
                        note(item::drop_for(danger, boss, cl, theme, mix(n ^ 0xD20F)), if boss { "drop_for (boss gear roll)" } else { "drop_for (ordinary gear roll)" });
                    }
                }
            }
        }
    }
    draws.insert("drop_for", n);
    for i in 0..400_000u64 {
        let cl = if i % 2 == 0 { Some(class::PLAYABLE[(i / 2) as usize % class::PLAYABLE.len()]) } else { None };
        note(item::drop_untiered(cl, mix(i ^ 0x07A0)), "drop_untiered (event/final boss untiered roll)");
    }
    draws.insert("drop_untiered", 400_000);
    for i in 0..60_000u64 {
        let cl = Some(class::PLAYABLE[i as usize % class::PLAYABLE.len()]);
        for g in item::drop_final_boss(cl, mix(i ^ 0xF1A1)) {
            note(g, "drop_final_boss (the Abyss's last boss)");
        }
    }
    draws.insert("drop_final_boss", 60_000);
    for t in 1..=cfg::MAX_TIER {
        for i in 0..2_000u64 {
            note(item::potion_drop(t, mix(i ^ ((t as u64) << 40))), "potion_drop");
        }
    }
    for r in 1..=3u8 {
        note(item::egg_item(r), "egg (event boss / pet find)");
    }
    for r in 0..pet::RARITIES as u8 {
        note(item::egg_item(r), "egg (pet find, any rarity)");
    }
    for s in 0..STAT_COUNT {
        note(item::elixir(s), "stat elixir roll (tier 6+)");
    }
    note(item::GOLD_POUCH as u64, "gold pouch roll");
    note(item::BANK_EXPANSION as u64, "bank expansion roll (bosses tier 9+)");
    note(item::FORTUNE_ELIXIR as u64, "boss Elixir of Fortune roll");
    for kind in 0..lw_shared::gather::KINDS as u8 {
        for tool in 0..item::TOOL_TIERS {
            for i in 0..5_000u64 {
                note(lw_shared::gather::roll(kind, tool, mix(i ^ 0x6A7E ^ (kind as u64) << 32)).0, "gathering (veins, coal, fishing)");
            }
        }
    }
    out.put(
        "reachable_by_rolls.json",
        obj! {
            "method" => "Each roll function drawn many times with fixed seeds (draw counts below). Counts are hits, not probabilities across sources.",
            "draws" => J::O(draws.into_iter().map(|(k, v)| (k.to_string(), J::from(v))).collect()),
            "defs" => J::A(reach.into_iter().map(|(d, m)| obj!{"def_id" => d, "key" => item::def_key(d), "sources" => J::O(m.into_iter().map(|(k, v)| (k.to_string(), J::from(v))).collect())}).collect()),
        },
    );

    // ---- battle pass and calendar, computed --------------------------------------------
    let reward = |r: &journey::Reward| obj! {"gold" => r.gold, "materials_herb_ore_essence" => arr(&r.mats), "item" => if r.item == journey::KEY_FOR_LEVEL { J::from("key for the character's level") } else if r.item == 0 { J::Null } else { J::from(item::item(r.item).map(|i| i.name())) }, "count" => r.count, "xp_pct" => r.xp_pct, "pass_points" => r.points, "text" => journey::describe(r)};
    out.put(
        "battlepass_code.json",
        obj! {
            // Tiers and days are counted from 1 in the game (`pass_reward(1..=PASS_TIERS)`, `calendar_reward(1..=CALENDAR_DAYS)`).
            "tiers" => J::A((1..=journey::PASS_TIERS).map(|t| obj!{"tier" => t, "free" => reward(&journey::pass_reward(t, false)), "premium" => reward(&journey::pass_reward(t, true))}).collect()),
            "calendar" => J::A((1..=journey::CALENDAR_DAYS).map(|d| obj!{"day" => d, "reward" => reward(&journey::calendar_reward(d))}).collect()),
            "points" => obj!{"mission" => journey::PASS_MISSION, "all_missions_bonus" => journey::PASS_BONUS, "login" => journey::PASS_LOGIN, "dungeon_clear" => journey::PASS_CLEAR, "elite" => journey::PASS_ELITE, "world_event" => journey::PASS_EVENT, "kill" => journey::PASS_KILL, "kill_cap_per_day" => journey::PASS_KILL_CAP},
            "premium_price_gold" => journey::PASS_PRICE, "points_per_tier" => journey::PASS_STEP,
            "mission_gold" => journey::MISSION_GOLD, "missions_gold_month_cap" => journey::MISSIONS_GOLD_MONTH, "login_gold" => journey::LOGIN_GOLD, "calendar_gold_month" => journey::CALENDAR_GOLD_MONTH, "pass_gold_month" => journey::PASS_GOLD_MONTH,
            "bonus_reward" => reward(&journey::BONUS),
        },
    );

    // ---- loot configuration (Protocol 107 directive §2) ---------------------------------
    // The explicit table, the profiles, the pools, and the one probability change this work
    // made (the Untiered pool listing each item once), with its impact per item.
    let rings_j: Vec<J> = (1..=lw_shared::loot::RING_COUNT as u8)
        .map(|t| {
            let r = lw_shared::loot::ring(t);
            obj! {"ring" => t, "ordinary_gear_pct" => r.gear_pct, "ordinary_potion_pct" => r.potion_pct, "herb_pct" => r.herb_pct, "ore_pct" => r.ore_pct, "essence_pct" => r.essence_pct, "gear_and_potion_chance_set_by" => if t > 10 { "ring 10's value, carried over from the old clamp (decision for Austin)" } else { "unchanged" }}
        })
        .collect();
    let quality_j: Vec<J> = lw_shared::loot::QUALITIES.iter().map(|(n, q)| obj! {"name" => *n, "step_up_odds_pct" => J::A(q.odds.iter().map(|&x| J::from(x as f64 / 10_000.0)).collect()), "least_rarity" => q.least, "rarity_distribution_exact" => J::A(rarity_dist(q.odds).iter().map(|&p| J::from(p)).collect())}).collect();
    // The pool as listed before the correction: the same steps without the de-duplication
    // (item.rs `ut_for` before 2026-12-15).
    let before = |class: u8| -> Vec<item::Gear> {
        let c = class as usize % CLASS_COUNT;
        let mut out = Vec::new();
        let weapons = item::weapon_families(class).into_iter().map(|f| (item::WEAPON, f));
        for (slot, fam) in weapons.chain([(item::ABILITY, item::ABILITY_FAMILY[c]), (item::ARMOR, item::ARMOR_FAMILY[c])]) {
            let mut n = 0;
            while let Some(g) = item::ut(slot, fam, n) {
                out.push(g);
                n += 1;
            }
        }
        let sets = set::all();
        let is_ring = |g: item::Gear| item::item(g).is_some_and(|it| it.slot == item::RING);
        let rings: Vec<item::Gear> = sets.iter().filter(|s| s.pieces.iter().all(|&d| is_ring(item::def_gear(d)) || out.contains(&item::def_gear(d)))).flat_map(|s| s.pieces.iter().map(|&d| item::def_gear(d))).filter(|&g| is_ring(g)).collect();
        out.extend(rings);
        out.extend((item::UT_RINGS_PER_ID..).map_while(|n| item::ut(item::RING, item::UT_RING_KIND, n)));
        out
    };
    // Share of all Untiered drops, over a player of every class equally likely: the killer's
    // class 3 times in 5, else a random playable class (item::drop_untiered).
    let share = |pool_of: &dyn Fn(u8) -> Vec<item::Gear>| -> BTreeMap<u32, f64> {
        let classes = lw_shared::class::PLAYABLE;
        let mut m: BTreeMap<u32, f64> = BTreeMap::new();
        for &killer in classes.iter() {
            for (&k, w) in classes.iter().map(|k| (k, 0.4 / classes.len() as f64)).chain([(&killer, 0.6)]) {
                let pool = pool_of(k);
                for g in &pool {
                    *m.entry(item::def_id(*g)).or_default() += w / pool.len() as f64 / classes.len() as f64;
                }
            }
        }
        m
    };
    let old = share(&before);
    let new = share(&|k| item::ut_for(k));
    let mut changed: Vec<(u32, f64, f64)> = old.iter().map(|(&d, &a)| (d, a, new.get(&d).copied().unwrap_or(0.0))).collect();
    changed.sort_by(|a, b| (b.1 - b.2).abs().partial_cmp(&(a.1 - a.2).abs()).unwrap());
    let doubled: Vec<J> = lw_shared::class::PLAYABLE.iter().take(1).flat_map(|&k| {
        let b = before(k);
        let mut seen = std::collections::BTreeMap::<u32, u32>::new();
        for g in &b {
            *seen.entry(item::def_id(*g)).or_default() += 1;
        }
        seen.into_iter().filter(|(_, n)| *n > 1).map(|(d, n)| obj! {"def_id" => d, "key" => item::def_key(d), "name" => item::item(item::def_gear(d)).map(|x| x.name()), "times_listed_before" => n}).collect::<Vec<_>>()
    }).collect();
    // The six signature uniques out of the general pool (S38): the de-duplicated pool before
    // (`item::ut_for`) against the pool now (`item::ut_pool`).
    let now = share(&|k| item::ut_pool(k).into_iter().map(|(g, _)| g).collect());
    let mut moved: Vec<(u32, f64, f64)> = new.iter().map(|(&d, &a)| (d, a, now.get(&d).copied().unwrap_or(0.0))).filter(|c| (c.1 - c.2).abs() > 1e-12).collect();
    moved.sort_by(|a, b| (b.1 - b.2).abs().partial_cmp(&(a.1 - a.2).abs()).unwrap().then(a.0.cmp(&b.0)));
    let odds = lw_kernel::sources::general_pool_odds();
    let configs_j: Vec<J> = lw_shared::loot::CONFIGS.iter().map(|c| {
        let gf = |g: lw_shared::loot::GearFinish| lw_shared::loot::finish_words(lw_shared::loot::Finish::Rolled(g.q, g.e));
        let r = &c.rows;
        obj! {
            "id" => c.id, "name" => c.name,
            "in_the_game" => if c.id == "live" { "yes: every world runs it" } else { "no: only a server started with --loot-candidate (off by default); for tests, the drop calculator and comparison" },
            "rings" => J::A((1..=lw_shared::loot::RING_COUNT as u8).map(|t| { let (g, p) = c.ring_bp(t); obj!{"ring" => t, "ordinary_gear_bp" => g, "ordinary_potion_bp" => p} }).collect()),
            "chances_by" => c.chances_by.name(), "potions_by" => c.potions_by.map_or("same row as the gear chance (chances_by)", |s| s.name()), "gear_tier_by" => c.gear_tier_by.name(),
            "realm_gear" => gf(c.realm_gear), "dungeon_gear" => gf(c.dungeon_gear), "boss_gear" => gf(c.boss_gear),
            "table_rows_by_kind" => obj!{"tiered" => lw_shared::loot::finish_words(r.tiered), "untiered" => lw_shared::loot::finish_words(r.untiered), "set" => lw_shared::loot::finish_words(r.set), "signature" => lw_shared::loot::finish_words(r.signature), "megarare" => lw_shared::loot::finish_words(r.megarare), "seasonal" => lw_shared::loot::finish_words(r.seasonal), "consumable" => lw_shared::loot::finish_words(r.consumable)},
            "items_set_one_by_one" => J::A(c.items.iter().map(|(k, f)| obj!{"key" => *k, "finish" => lw_shared::loot::finish_words(*f)}).collect()),
        }
    }).collect();
    let pools_j: Vec<J> = content.pools.iter().map(|p| obj! {"id" => p.id.clone(), "kind" => lw_shared::loot::pool_kind_name(p.kind), "finish" => lw_shared::loot::finish_words(p.finish), "entries" => J::A(p.entries.iter().map(|&(d, w)| obj!{"key" => item::def_key(d), "weight" => w, "p" => w as f64 / p.total_weight().max(1) as f64}).collect())}).collect();
    // The Untiered source register (S38), generated from code and content.
    let reg = lw_kernel::sources::untiered_register(&content);
    out.put_text("untiered_source_register.csv", lw_kernel::sources::register_csv(&reg));
    out.put_text("untiered_source_register.json", lw_kernel::sources::register_json(&reg));
    out.put_text("untiered_source_register.md", lw_kernel::sources::register_markdown(&reg));
    out.put(
        "loot_config.json",
        obj! {
            "source" => "crates/shared/src/loot.rs (explicit since 2026-12-15, Protocol 107 directive §2)",
            "steps" => "probability (rings, fixed odds, table rows) -> selection (drop_for, potion_drop, pools) -> quantity -> quality (profiles, Finish) -> enchantment eligibility (Enchants) -> character mode (loot_category, mode_copies) -> bonuses (luck, Loot boost, Dungeon loot knob)",
            "tier_and_danger" => "A monster's tier (realm ring, or its dungeon's tier) picks its row of the ring table; its danger (ring, or its dungeon's danger when higher) picks the gear tier it drops (item::gear_tier_for). Independent.",
            "rings" => J::A(rings_j),
            "quality_profiles" => J::A(quality_j),
            "enchant_eligibility" => J::A(lw_shared::loot::ENCHANTS.iter().map(|(n, _)| J::from(*n)).collect()),
            "dungeon_row_finish_default" => "auto: a row that says nothing is finished by the boss's rule, the dungeon's rule, its pool, then the running configuration's profile for what the item is (loot::LootConfig::row_finish); live: plain (Common, no enchantments), as every row always was",
            "configurations" => J::A(configs_j),
            "signature_uniques_out_of_general_pool" => obj!{
                "what" => "S38 (2026-12-15): the six signature uniques are assigned boss-exclusive (acquisition::ASSIGNED) and no longer drawn from the general Untiered pool; their own boss table rows (and Event Horizon's plan recipe) are unchanged. Every other item's share of a general-pool draw rises by the same factor within its class pool.",
                "uniques" => J::A(lw_shared::acquisition::ASSIGNED.iter().map(|a| obj!{"key" => a.key, "class" => lw_shared::acquisition::acq_name(a.class), "why" => a.why}).collect()),
                "general_pool_draw_chances" => J::A(odds.iter().map(|(n, p)| obj!{"where" => *n, "per_kill" => *p}).collect()),
                "share_of_general_pool_draws_before_and_after" => J::A(moved.iter().map(|&(d, a, b)| obj!{"def_id" => d, "key" => item::def_key(d), "name" => item::item(item::def_gear(d)).map(|x| x.name()), "before" => a, "after" => b, "per_kill_before_and_after" => J::A(odds.iter().map(|(n, p)| obj!{"where" => *n, "before" => a * p, "after" => b * p}).collect())}).collect()),
                "method" => "exact: each class equally likely as the killer; the killer's class 3 times in 5, else any playable class; uniform within the class's pool (item::drop_untiered)",
            },
            "pool_kinds" => J::A(lw_shared::loot::POOL_KINDS.iter().map(|(n, _)| J::from(*n)).collect()),
            "general_untiered_pool" => obj!{"source" => "item::ut_pool (code)", "weights" => "every item weight 1", "sizes_by_class" => J::A(lw_shared::class::PLAYABLE.iter().map(|&k| obj!{"class" => lw_shared::class::class(k).name, "items" => item::ut_pool(k).len(), "items_before_correction" => before(k).len()}).collect())},
            "content_pools" => J::A(pools_j),
            "content_pool_rolls" => content.pool_rolls.len(),
            "applied_correction" => obj!{
                "what" => "The general Untiered pool listed 15 shared effect rings twice (once as a shared ring, once as a one-piece set), so each was drawn twice as often as any other Untiered item. The directive asked for duplicated entries to be corrected; each item is now listed once, weight 1.",
                "items_listed_twice_before" => J::A(doubled),
                "share_of_untiered_drops_before_and_after" => J::A(changed.iter().filter(|c| (c.1 - c.2).abs() > 1e-12).map(|&(d, a, b)| obj!{"key" => item::def_key(d), "name" => item::item(item::def_gear(d)).map(|x| x.name()), "before" => a, "after" => b}).collect()),
                "method" => "exact: each class equally likely as the killer; the killer's class 3 times in 5, else any playable class; uniform within the class's pool",
            },
        },
    );
    // Live against candidate, exact (S42): what each configuration gives a kill where the
    // chance is closed-form. The measured comparison is class_benchmarks/loot_live_vs_candidate*.csv
    // (crates/kernel/tests/class_bench.rs loot_live_vs_candidate) and docs/loot-candidate-comparison.md.
    let dungeon_knob = tn::KNOBS[tn::DUNGEON_LOOT].def as u32;
    let rarity = |q: lw_shared::loot::Quality| -> J {
        let mut p = [0.0f64; 5];
        let mut reach = 1.0;
        for r in q.least as usize..4 {
            p[r] = reach * (1.0 - q.odds[r] as f64 / 1_000_000.0);
            reach *= q.odds[r] as f64 / 1_000_000.0;
        }
        p[4] = reach;
        J::A(p.iter().map(|&x| J::from(x)).collect())
    };
    let cmp_j: Vec<J> = lw_shared::loot::CONFIGS.iter().map(|c| {
        let realm: Vec<J> = (1..=cfg::MAX_TIER).map(|d| {
            let r = c.kill_rules(None, 0, false, d, d);
            let (g, p) = c.kill_bp(&r);
            obj!{"danger" => d, "ring_row" => r.ring, "potion_ring_row" => r.potion_ring, "gear_per_10000" => lw_shared::loot::chance_per_10000(g, 100, 100, 100, 100).min(10_000), "gear_per_10000_max_loot_build" => lw_shared::loot::chance_per_10000(g, 100, 100 + 4 * item::LOOT_ENCHANT_MAX as u32 + item::LOOT_BOOST_PCT, 100, 100).min(10_000), "potion_per_10000" => lw_shared::loot::chance_per_10000(p, 100, 100, 100, 100).min(10_000), "gear_tier_by_danger" => r.gear_danger, "gear_profile" => lw_shared::loot::finish_words(lw_shared::loot::Finish::Rolled(r.gear.q, r.gear.e)), "rarity_distribution" => rarity(r.gear.q)}
        }).collect();
        let dungeons: Vec<J> = content.dungeons.iter().filter(|d| !d.legendary).map(|d| {
            let r = c.kill_rules(Some(d), d.minion, false, d.tier, d.danger.max(d.tier));
            let b = c.kill_rules(Some(d), d.boss, true, d.tier, d.danger.max(d.tier));
            let (g, p) = c.kill_bp(&r);
            obj!{"dungeon" => d.id.clone(), "tier" => d.tier, "danger" => d.danger.max(d.tier), "ring_row" => r.ring, "potion_ring_row" => r.potion_ring, "monster_gear_per_10000" => lw_shared::loot::chance_per_10000(g, dungeon_knob, 100, 100, 100).min(10_000), "monster_potion_per_10000" => lw_shared::loot::chance_per_10000(p, dungeon_knob, 100, 100, 100).min(10_000), "monster_gear_profile" => lw_shared::loot::finish_words(lw_shared::loot::Finish::Rolled(r.gear.q, r.gear.e)), "monster_rarity_distribution" => rarity(r.gear.q), "boss_gear_profile" => lw_shared::loot::finish_words(lw_shared::loot::Finish::Rolled(b.gear.q, b.gear.e)), "boss_rarity_distribution" => rarity(b.gear.q),
                "table_rows" => J::A(d.loot.iter().map(|l| obj!{"from" => content.monsters.get(l.from as usize).map(|m| m.id.clone()), "key" => item::def_key(l.def), "per_1000" => l.per_1000, "finish" => row_finish(c, &content.pools, d, l)}).collect())}
        }).collect();
        obj!{"config" => c.id, "realm" => J::A(realm), "dungeons" => J::A(dungeons)}
    }).collect();
    out.put(
        "loot_live_vs_candidate_exact.json",
        obj! {
            "what" => "Exact per-kill chances under each loot configuration (loot::CONFIGS): realm danger 1-20 (an ordinary monster) and every non-legendary dungeon (its ordinary monsters, with the Dungeon loot knob at its default, and its boss's gear profile). Per 10,000 kills, before the character mode; no Fortunate and no Elixir of Fortune unless the field says max_loot_build (Fortunate IV on four items, 40%, and an Elixir of Fortune, 15%). Table rows' chances are the same under every configuration; only their finish differs.",
            "dungeon_loot_knob_pct" => dungeon_knob,
            "configs" => J::A(cmp_j),
            "measured" => "class_benchmarks/loot_live_vs_candidate.csv and _hourly.csv when the package is built with --bench; docs/loot-candidate-comparison.md",
        },
    );
}
