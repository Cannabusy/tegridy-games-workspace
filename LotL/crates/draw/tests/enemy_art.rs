//! Every enemy in the pack draws: each skin an enemy row names cuts cleanly from its sheets
//! and has an idle and an attack picture. A sheet that is simply missing draws nothing and
//! reports nothing, so this test is what catches a wrong folder or file name (2026-12-14,
//! when the Primordial Grove moved to the animal sheets in `sprites/pets`).

use lw_draw::atlas::Atlas;
use lw_shared::content::{Content, IDLE};
use std::path::Path;
use std::sync::Arc;

#[test]
fn every_enemy_skin_draws() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let content = Arc::new(Content::load(&dir).unwrap());
    let atlas = Atlas::new(dir.join("sprites"), content.clone(), 32);
    let attack = lw_shared::content::ROLES.iter().position(|&r| r == "attack").unwrap();
    let mut blank = Vec::new();
    let mut skins: Vec<usize> = content.monsters.iter().map(|m| m.skin as usize).collect();
    skins.sort_unstable();
    skins.dedup();
    for &s in &skins {
        for role in [IDLE, attack] {
            if atlas.has(s, role) && atlas.bounds(s, role, 0, 32).is_none() {
                blank.push(format!("{} {}", content.skins[s].id, lw_shared::content::ROLES[role]));
            }
        }
        if atlas.bounds(s, IDLE, 0, 32).is_none() && !blank.iter().any(|b| b.starts_with(&content.skins[s].id)) {
            blank.push(format!("{} idle", content.skins[s].id));
        }
    }
    assert!(blank.is_empty(), "skins that draw nothing: {blank:?}");
    assert!(atlas.problems().is_empty(), "sheets that could not be cut: {:?}", atlas.problems());
}
