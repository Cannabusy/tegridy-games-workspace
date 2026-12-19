//! `lotl --item-catalogue <dir>`: write every item in the game, as the client shows it, for
//! the item viewer in the dev client (`crates/dev/src/viewer.rs`). No server, no window.
//!
//! Writes `<dir>/items.json` (every item's data, read straight from `lw_shared`) and
//! `<dir>/icons/<n>.rgba` (each icon exactly as a slot draws it: 4-byte width, 4-byte height,
//! then RGBA rows). Icons are drawn through `Art::icon`, so placeholders (tinted top-tier
//! art, painted shapes) show as they do in the game.

use crate::assets::{icon_key, Art};
use lw_draw::gfx::{Canvas, Look};
use lw_shared::class::{self, PLAYABLE, STAT_NAMES};
use lw_shared::content::Content;
use lw_shared::item::{self, Gear, Item};
use lw_shared::{pet, town};
use std::fmt::Write as _;
use std::path::Path;

const CELL: usize = 48;
const PET_CELL: usize = 64;

fn q(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => {
                let _ = write!(o, "\\u{:04x}", c as u32);
            }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn list(v: impl IntoIterator<Item = String>) -> String {
    format!("[{}]", v.into_iter().collect::<Vec<_>>().join(","))
}

/// Draw `f` on black and on white and recover the colour and opacity of each pixel.
fn matte(w: usize, h: usize, f: impl Fn(&mut Canvas)) -> Vec<u8> {
    let mut b = Canvas::new(w, h);
    let mut wh = Canvas::new(w, h);
    wh.px.iter_mut().for_each(|p| *p = 0xFFFFFF);
    f(&mut b);
    f(&mut wh);
    let mut out = Vec::with_capacity(w * h * 4);
    for (&pb, &pw) in b.px.iter().zip(&wh.px) {
        let ch = |p: u32, s: u32| (p >> s & 255) as i32;
        let diff = [16, 8, 0].iter().map(|&s| ch(pw, s) - ch(pb, s)).sum::<i32>() / 3;
        let a = (255 - diff).clamp(0, 255);
        let un = |s: u32| if a == 0 { 0 } else { (ch(pb, s) * 255 / a).min(255) as u8 };
        out.extend_from_slice(&[un(16), un(8), un(0), a as u8]);
    }
    out
}

fn save_rgba(dir: &Path, n: usize, w: usize, h: usize, px: &[u8]) -> std::io::Result<()> {
    let mut b = Vec::with_capacity(8 + px.len());
    b.extend_from_slice(&(w as u32).to_le_bytes());
    b.extend_from_slice(&(h as u32).to_le_bytes());
    b.extend_from_slice(px);
    std::fs::write(dir.join(format!("{n}.rgba")), b)
}

/// Where a tier of worn gear comes from today, read from the loot rules in `item.rs`.
fn gear_sources(it: &Item) -> Vec<String> {
    if it.untiered() {
        return vec![
            format!("World event bosses: 1 in {} per looter (holiday events 2x)", item::UT_EVENT_ODDS),
            format!("Abyss last boss: 1 in {}", item::UT_FINAL_ODDS),
        ];
    }
    let map = |t: u8| match it.slot {
        item::ABILITY => item::ability_tier_for(t),
        item::RING => item::ring_tier_for(t),
        _ => t,
    };
    let (mut wild, mut boss) = (Vec::new(), Vec::new());
    for danger in 1..=10u8 {
        let b = item::gear_tier_for(danger);
        let near = [b.saturating_sub(1), b, b + 1];
        if near.iter().any(|&t| map(t.min(item::WILD_TOP_TIER)) == it.tier) {
            wild.push(danger);
        }
        if near.iter().any(|&t| map((t + 1).min(item::WILD_TOP_TIER + 2)) == it.tier) {
            boss.push(danger);
        }
    }
    let span = |v: &[u8]| match (v.first(), v.last()) {
        (Some(a), Some(b)) if a == b => format!("ring {a}"),
        (Some(a), Some(b)) => format!("rings {a}-{b}"),
        _ => String::new(),
    };
    let mut out = Vec::new();
    if !wild.is_empty() {
        out.push(format!("Monsters, {}", span(&wild)));
    }
    if !boss.is_empty() {
        out.push(format!("Bosses, {}", span(&boss)));
    }
    if map(item::FINAL_TIER) == it.tier {
        out.push("Abyss last boss (3 pieces)".into());
    }
    if it.slot != item::RING && it.tier <= item::WILD_TOP_TIER {
        let bench = (1..=3u8).find(|&b| lw_shared::workshop::bench_cap(b) >= it.tier).unwrap_or(3);
        out.push(format!("Workbench T{bench}+ (Common)"));
    }
    if wild.is_empty() && boss.is_empty() && map(item::FINAL_TIER) != it.tier {
        out.push("Not dropped yet (needs danger 11-20)".into());
    }
    out
}

fn other_sources(it: &Item, content: &Content) -> Vec<String> {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    match it.slot {
        item::KEY => {
            let d = content.dungeons.get(it.kind as usize);
            match d {
                Some(d) if d.legendary => s(&["None (legendary stage: reached by closing a realm)"]),
                Some(d) if d.overgrown() => s(&["Overgrown dungeon key (not sold)"]),
                Some(_) => s(&["Shop", "Market"]),
                None => s(&["No dungeon uses this id"]),
            }
        }
        item::POTION => match it.kind {
            0 => s(&["Monster drops (11/20 potion drops)", "Alchemy table T1 (5 herb)", "Market"]),
            1 => s(&["Monster drops (6/20)", "Alchemy table T1 (5 herb, 1 essence)", "Shop"]),
            2 => s(&["Monster drops (1/20)", "Alchemy table T2", "Shop"]),
            _ => s(&["Monster drops, ring 4+ (1/20)", "Alchemy table T3", "Shop"]),
        },
        item::TOKEN => match it.kind {
            0 => vec![format!("Bosses of danger {}+: 1 in {}", item::BANK_EXPANSION_TIER, item::BANK_EXPANSION_ODDS), "Shop".into()],
            1 => vec![format!("Any monster: 1 in {}", item::GOLD_POUCH_ODDS)],
            _ => s(&["World event bosses (35%, holiday 60%)", "Pet Sitter", "Market"]),
        },
        item::MATERIAL => s(&["Monster kills", "Forge scrap", "Market"]),
        item::ELIXIR if it.kind == item::FORTUNE_KIND => vec![format!("Bosses 1 in {}, event bosses 1 in {}", item::FORTUNE_BOSS_ODDS, item::FORTUNE_EVENT_ODDS), "Market".into()],
        item::ELIXIR => vec![format!("Monsters danger {}+: 1 in {} (bosses 10x)", item::ELIXIR_TIER, item::ELIXIR_ODDS), "Market".into()],
        item::COIN => s(&["Market sales", "Login calendar, battle pass", "Gold Pouch", "Payments (later)"]),
        _ => Vec::new(),
    }
}

/// Damage line of a weapon for each class that wields it, at this tier.
fn weapon_lines(it: &Item, wearers: &[u8]) -> Vec<String> {
    let t = it.power() as i32;
    wearers
        .iter()
        .map(|&c| {
            let w = class::wielded(c, item::gear_of(it.id));
            let k = 100 + 35 * t;
            let spread = if w.shots > 1 { format!(" x{} shots", w.shots) } else { String::new() };
            format!("{}: {}-{} dmg{spread}, rate {}%", class::class(c).name, w.dmg.0 * k / 100, w.dmg.1 * k / 100, w.rate_pct)
        })
        .collect()
}

fn ability_lines(it: &Item, wearers: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let t = it.power();
    for &c in wearers {
        for style in 0..=class::STYLES as u8 {
            let a = class::ability_style(c, style);
            let mut bits = vec![format!("{} MP, {:.1} s", a.cost, a.cooldown as f32 / class::TICK_HZ as f32)];
            if a.dmg > 0 {
                bits.push(format!("{} dmg x{}", class::ability_damage(a, 0, 0, t), a.shots.max(1)));
            }
            if a.heal > 0 {
                // Before Wisdom (GPL-06: 15% a tier, `class::ability_heal`).
                bits.push(format!("heal {}", class::ability_heal(a, 0, t)));
            }
            let label = if style == 0 { format!("{} (standard)", a.name) } else { format!("of {}", class::STYLE_NAMES[c as usize][style as usize - 1]) };
            out.push(format!("{}: {label}: {}. {}", class::class(c).name, a.what, bits.join(", ")));
        }
    }
    out
}

pub fn write(art: &Art, content: &Content, dir: &Path) -> std::io::Result<usize> {
    let icons = dir.join("icons");
    std::fs::create_dir_all(&icons)?;
    // Every thing to list: the gear, weapon reskins, then every other id, then coin piles.
    let mut codes: Vec<(Gear, Option<i64>)> = item::all_gear().into_iter().map(|g| (g, None)).collect();
    for (i, v) in item::WEAPON_VARIANTS.iter().enumerate() {
        let n = item::WEAPON_VARIANTS[..i].iter().filter(|e| e.0 == v.0).count() as u8 + 1;
        let base = item::all_gear().into_iter().find(|&g| item::item(g).is_some_and(|it| it.slot == item::WEAPON && it.kind == v.0 && it.tier == v.1 && it.mods.variant == 0));
        if let Some(b) = base {
            codes.push((b | (n as Gear) << 52, None));
        }
    }
    for id in item::other_items() {
        if let Some(it) = item::item(id) {
            let unused_key = it.slot == item::KEY && content.dungeons.get(it.kind as usize).is_none();
            if it.slot > item::RING && it.slot != item::COIN && !unused_key {
                codes.push((id, None));
            }
        }
    }
    for n in [1i64, 100, 10_000, 100_000, 1_000_001] {
        codes.push((item::coins(n), Some(n)));
    }

    let mut rows = Vec::new();
    for (n, &(g, coin_n)) in codes.iter().enumerate() {
        let Some(it) = item::item(g) else { continue };
        let wearers: Vec<u8> = if it.slot <= item::RING { it.wearers() } else { Vec::new() };
        let key = match coin_n {
            Some(c) => match item::coin_look(c) {
                0 => "coin".to_string(),
                k => format!("coins/{k}"),
            },
            None => art.def_icon_key(g).unwrap_or_else(|| icon_key(&it, content)),
        };
        let source = if art.has_raw_icon(&key) || key.starts_with("elixir/") {
            "art"
        } else if art.has_icon(&key) {
            "tinted placeholder"
        } else if it.egg_rarity().is_some() {
            "pet egg art"
        } else {
            "painted placeholder"
        };
        let px = matte(CELL, CELL, |c| {
            if let Some(s) = art.icon(g) {
                c.blit(s, CELL as i32 / 2, CELL as i32 / 2, &Look::PLAIN);
            }
        });
        save_rgba(&icons, n, CELL, CELL, &px)?;
        let mut name = it.name();
        let mut extra: Vec<String> = Vec::new();
        if it.slot == item::KEY {
            if let Some(d) = content.dungeons.get(it.kind as usize) {
                name = format!("{} Key", d.name);
                extra.push(format!("Opens {} (danger {})", d.name, d.tier));
            }
        }
        if let Some(c) = coin_n {
            name = format!("Coins ({})", item::short_gold(c));
        }
        let plain = Item { mods: item::Mods { variant: it.mods.variant, ext: it.mods.ext, ..Default::default() }, ..it };
        let bonus = plain.bonus();
        let stats: Vec<String> = bonus.iter().enumerate().filter(|(_, &v)| v != 0).map(|(i, v)| format!("+{v} {}", STAT_NAMES[i])).collect();
        let lines = match it.slot {
            item::WEAPON => weapon_lines(&it, &wearers),
            item::ABILITY => ability_lines(&it, &wearers),
            _ => Vec::new(),
        };
        let sources = if it.slot <= item::RING { gear_sources(&it) } else { other_sources(&it, content) };
        // What the Market's guide starts at (the day-zero baseline table, ECON-BASE).
        let price = lw_shared::pricing::initial_guide(item::plain_gear(g), &content.dungeons);
        let shop = town::shop_cost(item::plain_gear(g), &content.dungeons);
        let variant = if it.slot == item::WEAPON { item::variant_def(it.kind, it.mods.variant).map(|v| v.2) } else { None };
        let grade = if it.slot <= item::RING { item::max_grade(it.tier) } else { 0 };
        let family = match it.slot {
            item::RING => "Ring".to_string(),
            item::KEY => "Key".to_string(),
            item::TOKEN => match it.kind {
                0 => "Token",
                1 => "Token",
                _ => "Egg",
            }
            .to_string(),
            item::MATERIAL => "Material".to_string(),
            item::ELIXIR => "Elixir".to_string(),
            item::POTION => "Potion".to_string(),
            item::COIN => "Coins".to_string(),
            _ => it.kind_name().to_string(),
        };
        let slot = match it.slot {
            0..=3 => item::SLOT_NAMES[it.slot as usize],
            item::KEY => "Key",
            item::POTION => "Consumable",
            item::TOKEN if it.kind >= 2 => "Egg",
            item::TOKEN => "Token",
            item::MATERIAL => "Material",
            item::ELIXIR => "Elixir",
            _ => "Coins",
        };
        let ring_stat = (it.slot == item::RING).then(|| STAT_NAMES.get(it.kind as usize).copied().unwrap_or("Untiered"));
        rows.push(format!(
            "{{\"n\":{n},\"def\":{},\"key\":{},\"code\":{},\"id\":{},\"ext\":{},\"variant\":{},\"name\":{},\"slot\":{},\"family\":{},\"tier\":{},\"tierNum\":{},\"untiered\":{},\"wearers\":{},\"describe\":{},\"stats\":{},\"lines\":{},\"extra\":{},\"sources\":{},\"price\":{price},\"shop\":{},\"maxGrade\":{grade},\"rarities\":{},\"variantOf\":{},\"ringStat\":{},\"iconKey\":{},\"iconSource\":{}}}",
            item::def_id(g),
            q(&item::def_key(item::def_id(g)).unwrap_or_default()),
            q(&g.to_string()),
            it.id,
            it.mods.ext,
            it.mods.variant,
            q(&name),
            q(slot),
            q(&family),
            q(&if it.slot <= item::RING { it.tier_label() } else { "-".into() }),
            if it.slot <= item::RING { it.tier as i32 } else { -1 },
            it.untiered(),
            list(wearers.iter().map(|&c| q(class::class(c).name))),
            q(&it.describe()),
            list(stats.iter().map(|s| q(s))),
            list(lines.iter().map(|s| q(s))),
            list(extra.iter().map(|s| q(s))),
            list(sources.iter().map(|s| q(s))),
            shop.map_or("null".into(), |v| v.to_string()),
            if it.slot <= item::RING { if it.untiered() { q("Rare-Divine (at least Rare)") } else { q("Common-Divine") } } else { q("-") },
            variant.map_or("null".into(), q),
            ring_stat.map_or("null".into(), q),
            q(&key),
            q(source),
        ));
    }

    // Enchantments: every kind and grade.
    let slot_names = ["Weapon", "Ability", "Armour", "Ring"];
    let ench: Vec<String> = item::ENCHANTS
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(_, e)| !e.name.is_empty())
        .map(|(k, e)| {
            let grades: Vec<String> = (1..=4u8).map(|gr| q(&item::Ench { kind: k as u8, grade: gr }.describe())).collect();
            let slots: Vec<String> = (0..4).filter(|s| e.slots & (1 << s) != 0).map(|s| q(slot_names[s])).collect();
            format!("{{\"kind\":{k},\"name\":{},\"cat\":{},\"slots\":{},\"grades\":{}}}", q(e.name), q(&format!("{:?}", e.cat)), list(slots), list(grades))
        })
        .collect();

    // Pets: every live species, as the pets window draws it.
    let mut pets = Vec::new();
    for (sid, sp) in pet::SPECIES.iter().enumerate() {
        if matches!(sp.look, pet::Look::Retired) {
            continue;
        }
        let px = matte(PET_CELL, PET_CELL, |c| crate::pets::catalogue_portrait(c, art, sid as u8, PET_CELL as i32 / 2));
        save_rgba(&icons, 10_000 + sid, PET_CELL, PET_CELL, &px)?;
        let look = match sp.look {
            pet::Look::Cat(n) => format!("cat-{n}"),
            pet::Look::Beast(n) => pet::BEASTS[n as usize % pet::BEASTS.len()].to_string(),
            pet::Look::Side(n) => format!("side-{}", pet::SIDES[n as usize % pet::SIDES.len()].0),
            pet::Look::Retired => String::new(),
        };
        pets.push(format!("{{\"n\":{},\"species\":{sid},\"name\":{},\"rarity\":{},\"sheet\":{}}}", 10_000 + sid, q(sp.name), q(pet::RARITY_NAMES[sp.rarity as usize % pet::RARITIES]), q(&look)));
    }

    let classes: Vec<String> = PLAYABLE
        .iter()
        .map(|&c| {
            let cd = class::class(c);
            let w = &cd.weapon;
            let shot = content.shot(w.shot_in(content));
            let range = shot.range() as f64 / lw_shared::fx::ONE as f64;
            let a = &cd.ability;
            format!(
                "{{\"name\":{},\"blurb\":{},\"base\":{},\"weapon\":{},\"ability\":{},\"armor\":{},\"w\":{{\"dmg\":{},\"rate\":{},\"shots\":{},\"spread\":{},\"shot\":{},\"range\":{:.1},\"pierce\":{},\"path\":{}}},\"a\":{{\"name\":{},\"what\":{},\"cost\":{},\"cooldown\":{:.1}}}}}",
                q(cd.name),
                q(cd.blurb),
                list(cd.base.iter().map(|v| v.to_string())),
                q(item::WEAPON_KINDS[item::WEAPON_FAMILY[c as usize] as usize]),
                q(a.item),
                q(item::item(item::armor(c, 0)).map_or("", |i| i.kind_name())),
                q(&format!("{}-{}", w.dmg.0, w.dmg.1)),
                w.rate_pct,
                w.shots,
                w.spread as i64 * 360 / 65536,
                q(&shot.name),
                range,
                shot.pierce,
                q(&format!("{:?}", shot.path)),
                q(a.name),
                q(a.what),
                a.cost,
                a.cooldown as f32 / class::TICK_HZ as f32
            )
        })
        .collect();

    let json = format!(
        "{{\"protocol\":{},\"maxTier\":{},\"abilityMaxTier\":{},\"ringMaxTier\":{},\"classes\":{},\"items\":[\n{}\n],\"enchants\":[\n{}\n],\"pets\":[\n{}\n]}}\n",
        lw_protocol::PROTOCOL,
        item::MAX_TIER,
        item::ABILITY_MAX_TIER,
        item::RING_MAX_TIER,
        list(classes),
        rows.join(",\n"),
        ench.join(",\n"),
        pets.join(",\n")
    );
    std::fs::write(dir.join("items.json"), json)?;
    Ok(rows.len())
}
