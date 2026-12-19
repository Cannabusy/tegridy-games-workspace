# Asset archive: what came in, from where

Austin consolidated his art on 2026-12-14 into these archives (project files folder, **never in
git**): `LotL_Icons_and_Audit.zip` (manifest, licences, candidate icons), the five
`LotL_Herosmith_*.zip` packs (primary character art), and the review packs
`LotL_Review_World/Characters/Effects/Icons/Unclassified.zip`. His rules for using them:

- Herosmith is the visual standard for characters, NPCs and enemies.
- Check `Metadata/manifest.csv` before importing; never import Candidate or Review folders
  wholesale.
- Compare before overwriting working art. Keep the native resolution and directional
  animation data.
- Name an icon only when what it shows is clear; never decide tiers, materials or magic from
  looks alone. Ambiguous picks go to Austin.
- Keep this file's mapping from original file to production file.
- Licences: the archive's `Source/Licenses` (craftpix packs link to
  https://craftpix.net/file-licenses/; Herosmith packs carry their own `LICENSE.txt`).

Import tools read the original pack zips or a folder made from them; the few loose source
pictures needed to rebuild are copied into `art-src/` under their pack names.

## Class stand-ins (2026-12-14)

Austin: any Herosmith character will do until he makes each class himself. Skins "hero-*",
`content::CLASS_SKINS`, built by `tools/import_art.py --skin hero-<class>` (the Knights and
Survivors zips as they were, the Ranger pack via `tools/compose_ranger.py`).

| Class | Skin | Herosmith source (pack / character) | Clips |
|---|---|---|---|
| Wizard | `hero-wizard` | Knights / `royal-guard` | TwoHanded (polearm as staff) |
| Ninja | `hero-ninja` | Survivors / `blade` | Sword, attack cut to 2 frames |
| Bard | `hero-bard` | Knights / `forester` | Bow |
| Rogue | `hero-rogue` | Ranger / look `no-cloak`, `one-handed`, weapon `paired-knives` | Sword_Light_A |
| Priest | `hero-priest` | Survivors / `medic` | OverhandThrow |
| Warrior | `hero-warrior` | Knights / `champion` | TwoHanded |
| Assassin | `hero-assassin` | Ranger / look `hood-up`, `one-handed`, weapon `long-knife` | Sword_Light_A |
| Necromancer | `hero-necromancer` | Ranger / look `hood-up`, `two-handed`, weapon `hunting-spear` (192 px cells) | TwoHanded |
| Mage | `hero-mage` | Knights / `castellan` | TwoHanded |
| Witch | `hero-witch` | Survivors / `skater` | TwoHanded |
| Sorcerer | `hero-sorcerer` | Knights / `herald` | Interact / Celebration (unarmed) |
| Summoner | `hero-summoner` | Knights / `squire` | Interact / Celebration (unarmed) |
| Samurai | `hero-samurai` | Knights / `blademaster` | Sword, attack cut to 2 frames |
| Druid | `hero-druid` | Ranger / look `hood-down`, `bow` body, no weapon | Interact / Drink (unarmed) |

Production files: `content/sprites/chars/hero-<class>/<Clip>.png` (Idle, Walk, Run, Attack,
Cast, Hurt, Die) from `<character>_iso_<Clip>.png`; the clip each comes from is the first name
found in the clip table named in `import_art.py`. The old enemy-skin stand-ins (renegade
caster, bowman, tribal shaman...) are unchanged and still used by enemies. `class-priest` and
`class-wizard` (old low-res skins) stay: the Shop keeper and a decoder test use them.

Ranger pack notes: 224 px cells with the same pixel density as the 128 px packs (figure ~70 px
tall), so `compose_ranger.py` crops to 128 px around the pivot (0.5, 0.75); layers stack as
weapon Shadow, Behind, body, weapon Front.

## Icons

| Production key | Original file | Pack (archive path) |
|---|---|---|
| `Cloak/0` .. `Cloak/8`, `Cloak/UT` | `icons_25_62, 76, 75, 52, 58, 56, 74, 85, 96, 69.png` (in tier order) | craftpix "Cloak and Belt" 32x32 (`Candidate/Icons/Armor/32x32/craftpix-net-441387-cloak-and-belt-pixel-art-32x32-icon-pack/Icons`), copies in `art-src/icons/cloak/` |

The cloak tier order (plain to ornate) is Claude's proposal, not Austin's: change the list in
`tools/import_cloak_icons.py`.

### Top-tier icons (T7-T10, UT), 2026-12-14

Families that showed their T6 picture tinted. Claude's picks, on Austin's go-ahead ("Claude
proposes, you swap later"); tier order is not his. `tools/import_tier_icons.py` (`PICKS`),
copies under `art-src/icons/tiers/<pack>/`. Every family now has its own picture for every
tier it can drop; the tint (`assets.rs` `HIGH_TINT`) remains only as a fallback.

| Production key | Original file | Archive folder |
|---|---|---|
| `Sword/7` | `Icon40.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-463078-sword-rpg-icons-pixel-art/PNG/Transperent |
| `Sword/8` | `Icon42.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-463078-sword-rpg-icons-pixel-art/PNG/Transperent |
| `Sword/9` | `Icon43.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-463078-sword-rpg-icons-pixel-art/PNG/Transperent |
| `Sword/10` | `Icon48.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-463078-sword-rpg-icons-pixel-art/PNG/Transperent |
| `Sword/UT` | `Icon46.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-463078-sword-rpg-icons-pixel-art/PNG/Transperent |
| `Blade/7` | `Icon18.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-463078-sword-rpg-icons-pixel-art/PNG/Transperent |
| `Blade/8` | `Icon35.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-463078-sword-rpg-icons-pixel-art/PNG/Transperent |
| `Blade/9` | `Icon14.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-463078-sword-rpg-icons-pixel-art/PNG/Transperent |
| `Blade/10` | `Icon23.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-463078-sword-rpg-icons-pixel-art/PNG/Transperent |
| `Blade/UT` | `Icon31.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-463078-sword-rpg-icons-pixel-art/PNG/Transperent |
| `Greatsword/7` | `Icon38.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-463078-sword-rpg-icons-pixel-art/PNG/Transperent |
| `Greatsword/8` | `Icon47.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-463078-sword-rpg-icons-pixel-art/PNG/Transperent |
| `Greatsword/9` | `Icon27.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-463078-sword-rpg-icons-pixel-art/PNG/Transperent |
| `Greatsword/10` | `Icon2.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-463078-sword-rpg-icons-pixel-art/PNG/Transperent |
| `Greatsword/UT` | `Icon34.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-463078-sword-rpg-icons-pixel-art/PNG/Transperent |
| `Bow/7` | `Icon1.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-996288-free-bow-and-crossbow-pixel-art-icons/PNG/Transperent |
| `Bow/8` | `Icon19.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-996288-free-bow-and-crossbow-pixel-art-icons/PNG/Transperent |
| `Bow/9` | `Icon15.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-996288-free-bow-and-crossbow-pixel-art-icons/PNG/Transperent |
| `Bow/10` | `Icon12.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-996288-free-bow-and-crossbow-pixel-art-icons/PNG/Transperent |
| `Bow/UT` | `Icon13.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-996288-free-bow-and-crossbow-pixel-art-icons/PNG/Transperent |
| `Katana/10` | `Icon_4_10.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-977974-100-pixel-art-weapon-icon-pack-4/Icons |
| `Katana/UT` | `icon_32_2_30.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-547388-32x32-pixel-art-weapons-free-collection/Icons |
| `Pistol/8` | `Pistol-2.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/free-guns-pixel-art/free-guns-pixel-art |
| `Pistol/9` | `Pistol-1.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/free-guns-pixel-art/free-guns-pixel-art |
| `Pistol/10` | `Pistol-5.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/free-guns-pixel-art/free-guns-pixel-art |
| `Pistol/UT` | `SMG-1.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/free-guns-pixel-art/free-guns-pixel-art |
| `Rifle/8` | `M4A1.png` | LotL_Review_Icons.zip: Review/Icons/Weapons/Deymoon_s_Pixel_Guns_Pack_Pixel_Art_Gun_Assets/Guns/Rifles/Png |
| `Rifle/9` | `M82_Barrett.png` | LotL_Review_Icons.zip: Review/Icons/Weapons/Deymoon_s_Pixel_Guns_Pack_Pixel_Art_Gun_Assets/Guns/Sniper_Rifles/Png |
| `Rifle/10` | `AWP.png` | LotL_Review_Icons.zip: Review/Icons/Weapons/Deymoon_s_Pixel_Guns_Pack_Pixel_Art_Gun_Assets/Guns/Sniper_Rifles/Png |
| `Rifle/UT` | `Gauss_Gun.png` | LotL_Review_Icons.zip: Review/Icons/Weapons/Deymoon_s_Pixel_Guns_Pack_Pixel_Art_Gun_Assets/Guns/Others/Png |
| `Relic/7` | `Icon25.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Abilities/32x32/craftpix-net-572657-magic-artifacts-pixel-art-icons/PNG/Transperent |
| `Relic/8` | `Icon28.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Abilities/32x32/craftpix-net-572657-magic-artifacts-pixel-art-icons/PNG/Transperent |
| `Relic/UT` | `Icon47.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Abilities/32x32/craftpix-net-572657-magic-artifacts-pixel-art-icons/PNG/Transperent |
| `Speedloader/7` | `Amo5.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/free-guns-pixel-art/free-guns-pixel-art |
| `Speedloader/8` | `Amo6.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/free-guns-pixel-art/free-guns-pixel-art |
| `Speedloader/UT` | `Amo3.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/free-guns-pixel-art/free-guns-pixel-art |
| `Grenade/7` | `Icon_5_66.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-196353-100-pixel-art-weapon-icons-pack-5/Icons |
| `Grenade/8` | `Icon_5_67.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-196353-100-pixel-art-weapon-icons-pack-5/Icons |
| `Grenade/UT` | `Icon_5_69.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-196353-100-pixel-art-weapon-icons-pack-5/Icons |
| `Robe/UT` | `Icon43.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Armor/32x32/craftpix-net-316145-cuirass-rpg-pixel-art-icons/PNG/Transperent |

### New weapon families (Axe, Hammer, Scythe, Shotgun) and Crossbow top tiers, 2026-12-14

Claimed by the class and gear thread in b3458dd (item::WEAPON_KINDS 12-15). Claude's picks,
tier order not Austin's; `tools/import_family_icons.py` (`PICKS`, `ALIASES`), copies under
`art-src/icons/families/<pack>/`. Crossbow T7-T10 and UT point at pictures already in the atlas
(`Crossbow/7` = `crossbow/0`, `/8` = `crossbow/21`, `/9` = `crossbow/1`, `/10` = `crossbow/20`,
`/UT` = `crossbow/18`, the bow pack 996288). Shotgun T9, T10 and UT have none yet (tinted T6
fallback): the archive's other shotguns (Gun pack 3/4) are drawn far finer than a slot. T9 and
T10 have recoloured pictures since 2026-12-14 (see "Items the economy audit found without an
icon").
The scythe sweep shot uses `fx/MeleeAoe.png` (the whirling blade's picture).

| Production key | Original file | Archive folder |
|---|---|---|
| `Axe/0` | `Icon6.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-761889-axe-rpg-icons-pixel-art/PNG/Transperent |
| `Axe/1` | `Icon7.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-761889-axe-rpg-icons-pixel-art/PNG/Transperent |
| `Axe/2` | `Icon25.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-761889-axe-rpg-icons-pixel-art/PNG/Transperent |
| `Axe/3` | `Icon20.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-761889-axe-rpg-icons-pixel-art/PNG/Transperent |
| `Axe/4` | `Icon17.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-761889-axe-rpg-icons-pixel-art/PNG/Transperent |
| `Axe/5` | `Icon13.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-761889-axe-rpg-icons-pixel-art/PNG/Transperent |
| `Axe/6` | `Icon14.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-761889-axe-rpg-icons-pixel-art/PNG/Transperent |
| `Axe/7` | `Icon9.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-761889-axe-rpg-icons-pixel-art/PNG/Transperent |
| `Axe/8` | `Icon43.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-761889-axe-rpg-icons-pixel-art/PNG/Transperent |
| `Axe/9` | `Icon40.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-761889-axe-rpg-icons-pixel-art/PNG/Transperent |
| `Axe/10` | `Icon24.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-761889-axe-rpg-icons-pixel-art/PNG/Transperent |
| `Axe/UT` | `Icon46.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-761889-axe-rpg-icons-pixel-art/PNG/Transperent |
| `Hammer/0` | `icon_51.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-204068-100-pixel-art-weapon-icons/Icons |
| `Hammer/1` | `icon_52.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-204068-100-pixel-art-weapon-icons/Icons |
| `Hammer/2` | `icon_53.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-204068-100-pixel-art-weapon-icons/Icons |
| `Hammer/3` | `icon_54.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-204068-100-pixel-art-weapon-icons/Icons |
| `Hammer/4` | `icon_55.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-204068-100-pixel-art-weapon-icons/Icons |
| `Hammer/5` | `icon_56.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-204068-100-pixel-art-weapon-icons/Icons |
| `Hammer/6` | `Icon33.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-368239-mace-pixel-art-game-icons/PNG/Transperent |
| `Hammer/7` | `Icon34.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-368239-mace-pixel-art-game-icons/PNG/Transperent |
| `Hammer/8` | `Icon35.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-368239-mace-pixel-art-game-icons/PNG/Transperent |
| `Hammer/9` | `Icon46.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-368239-mace-pixel-art-game-icons/PNG/Transperent |
| `Hammer/10` | `Icon41.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-368239-mace-pixel-art-game-icons/PNG/Transperent |
| `Hammer/UT` | `Icon36.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-368239-mace-pixel-art-game-icons/PNG/Transperent |
| `Scythe/0` | `icon_3_51.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/Icons |
| `Scythe/1` | `icon_3_52.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/Icons |
| `Scythe/2` | `icon_3_53.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/Icons |
| `Scythe/3` | `icon_3_54.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/Icons |
| `Scythe/4` | `icon_3_55.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/Icons |
| `Scythe/5` | `icon_3_56.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/Icons |
| `Scythe/6` | `icon_3_57.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/Icons |
| `Scythe/7` | `icon_3_58.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/Icons |
| `Scythe/8` | `icon_3_59.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/Icons |
| `Scythe/9` | `icon_3_60.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/Icons |
| `Scythe/10` | `icon_3_48.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/Icons |
| `Scythe/UT` | `icon_3_50.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Weapons/32x32/craftpix-net-288318-100-pixel-art-weapon-icons-pack-3/Icons |
| `Shotgun/0` | `Sawed_off_Shotgun.png` | LotL_Review_Icons.zip: Review/Icons/Weapons/Deymoon_s_Pixel_Guns_Pack_Pixel_Art_Gun_Assets/Guns/Shotguns/Png |
| `Shotgun/1` | `Combat_Shotgun.png` | LotL_Review_Icons.zip: Review/Icons/Weapons/Deymoon_s_Pixel_Guns_Pack_Pixel_Art_Gun_Assets/Guns/Shotguns/Png |
| `Shotgun/2` | `Shotgun-4.png` | LotL_Review_Icons.zip: Review/Icons/Weapons/free-guns-pixel-art/free-guns-pixel-art |
| `Shotgun/3` | `Shotgun-1.png` | LotL_Review_Icons.zip: Review/Icons/Weapons/free-guns-pixel-art/free-guns-pixel-art |
| `Shotgun/4` | `SPAS_12.png` | LotL_Review_Icons.zip: Review/Icons/Weapons/Deymoon_s_Pixel_Guns_Pack_Pixel_Art_Gun_Assets/Guns/Shotguns/Png |
| `Shotgun/5` | `Shotgun-3.png` | LotL_Review_Icons.zip: Review/Icons/Weapons/free-guns-pixel-art/free-guns-pixel-art |
| `Shotgun/6` | `Benelli_M4_Super_90.png` | LotL_Review_Icons.zip: Review/Icons/Weapons/Deymoon_s_Pixel_Guns_Pack_Pixel_Art_Gun_Assets/Guns/Shotguns/Png |
| `Shotgun/7` | `Shotgun-2.png` | LotL_Review_Icons.zip: Review/Icons/Weapons/free-guns-pixel-art/free-guns-pixel-art |
| `Shotgun/8` | `AA-12.png` | LotL_Review_Icons.zip: Review/Icons/Weapons/Deymoon_s_Pixel_Guns_Pack_Pixel_Art_Gun_Assets/Guns/Shotguns/Png |

## World art

| Production file | Original file | Pack |
|---|---|---|
| `content/sprites/props/veins.png` (8 frames: copper, iron, silver, gold, cobalt, crimsonite, riftstone, coal) | `Rock4_1.png` (copy: `art-src/veins/rock.png`), plus the game's own ore icons `res/0`, `ore`, `res/1`..`res/6` | craftpix "Free Rocks and Stones" top-down (`Review/World/Props_and_locations/64x64/craftpix-net-974061-free-rocks-and-stones-top-down-pixel-art/PNG/Objects_separately`) |

## Missing-asset manifest: equipment overhaul (2026-12-14)

For the families and ability kinds Austin approved on 2026-12-14 (equipment-review-2026-12-14.md),
checked against every icon in the archive by eye (contact sheets), not by file name: most packs
number their files. "Need" is a weapon family's T0-T10 + UT (12) or an ability kind's few
pictures. Nothing below is imported yet: the art thread imports a family when the class and
gear thread claims its ids (spec rule 3), as `<Family>/<tier>` keys, one script, one mapping
table each.

| Family / kind | Need | In the archive (candidates) | Verdict |
|---|---|---|---|
| Axe | 12 | craftpix "Axe RPG icons" 761889: 48 axes in the same glowing style as the Sword/Bow top tiers; also 100-weapon pack A81-A90 (plain), RPG Arsenal axes (white outline, other style) | **Imported** 2026-12-14 |
| Hammer | 12 | craftpix "Mace" 368239: unused hammer-shaped heads (HIcon 1, 7, 11, 25, 31, 33 and more; 1-8, 10-12 already Mace/Scepter); 100-weapon pack A51-A60 (10 hammers, plain); DarkFantasy SpikedWarhammer | **Imported** 2026-12-14 (T0-T5 plain, T6-UT glowing) |
| Scythe | 12 | 100-weapon pack 3 (288318) C41-C60: 10 sickles + 10 scythes, the Katana's style; DarkFantasy CrescentScythe | **Imported** 2026-12-14 |
| Shotgun | 12 | Deymoon guns (5: Combat, Benelli M4, SPAS-12, Sawed-off, AA-12; small, like the rifles), free-guns Shotgun-1..4, Gun pack 3/4 (AA-12, SPAS-12, Sawed-off) | **Imported** T0-T8 (2026-12-14); T9-UT missing |
| Crossbow (revived) | 12 | Already in the atlas: `crossbow/0`..`crossbow/23` (the bow pack 996288), unused since the Hunter retired | **Imported** 2026-12-14 (aliases; old keys stay) |
| Drum (kind) | 3+ | Instruments pack 177937 I41-I50 (drums, tambourines); Lute already uses I09-I15, I50, I54-I55 | **Enough** |
| Horn (kind) | 3+ | Instruments pack I32-I40 (horns, trumpets); DarkFantasy DemonHorn | **Enough** |
| Grimoire (kind) | 3+ | Magic books 198003: 24 unused books (Tome uses 1-6, 10, 19-21, 24) | **Enough** |
| Badge (kind) | 3+ | Sigils 186553 (48 emblems, unused), DarkFantasy LostBadge | **Candidates** (emblems, not police badges) |
| Catalyst (kind) | 3+ | Magic artifacts 572657 unused orbs/crystals, gem packs (craftpix 754441, 897691) | **Candidates** |
| Hourglass (kind) | 3+ | One: rpgiab `hourglass.png` (16/32 px, other style) | **Missing** |
| Effigy / Doll (kind) | 3+ | Nothing that reads as a doll; the artifacts pack's tribal mask (MIcon16) and skulls are the nearest | **Missing** |
| Totem (kind) | 3+ | Nothing | **Missing** |
| Beacon (kind) | 3+ | Nothing | **Missing** |
| Drone (kind) | 3+ | Nothing | **Missing** |

Character art for the new families: Herosmith has TwoHanded clips (axe, hammer, scythe swings
on any two-handed character) and Rifle clips (shotguns); no Herosmith character holds an axe,
hammer or scythe in its own art except the orc/knight two-handers, so the class sprites show
their own weapon until Austin builds layered characters. Shot pictures for the new families
come from `LotL_Review_Effects.zip`: axe and scythe have their own since 2026-12-14 (see
"Effects" below); hammer and shotgun still borrow.

## Still open (Austin's call)

- **Sheath** (Samurai ability): no sheath or scabbard art anywhere in the archive. Since
  2026-12-14 the Sheath icons are made from the Katana pictures (see "Items the economy audit
  found without an icon" below); real scabbard art would still be better.
- Real class sprites (Austin's own Herosmith builds, ideally with layers on for run-and-shoot).
- The archive's fourteen nested RARs that failed to extract (`Metadata/errors.txt`).


## Food icons (stand-ins, 2026-12-14)

`food/0`..`food/5` (Grilled Perch, Smoked Trout, Fisherman's Stew, Spiced Salmon, Abyssal Fish Fillet, Hunter's Feast) are made by `tools/make_food.py` from the fish icons already in the atlas (`res/14`, `res/16`, `res/15`, `res/18`, `res/21`, `res/20`), browned and put on a plate. Since 2026-12-14 (art thread) `tools/import_food_icons.py` paints real pictures over those cells (run it after `make_food.py`); Claude's picks:

| Production key | Original file | Archive folder |
|---|---|---|
| `food/0` Grilled Perch | `Icon13.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Consumables/32x32/craftpix-net-272220-food-icons-pixel-art-pack/PNG/Transperent |
| `food/1` Smoked Trout | `Icon_38_82.png` | LotL_Icons_and_Audit.zip: Candidate/Icons/Gathering/32x32/craftpix-net-912940-pixel-art-medieval-fishing-32x32-icon-pack/Icons |
| `food/2` Fisherman's Stew | `Icon43.png` | same food pack |
| `food/3` Spiced Salmon | `Icon_38_83.png` | same fishing pack |
| `food/4` Abyssal Fish Fillet | `Icon_38_81.png` | same fishing pack |
| `food/5` Hunter's Feast | `Icon46.png` | same food pack |

Copies under `art-src/icons/food/<pack>/`.

### Unique rewards without their own icon (2026-12-14, protocol 90)

Six Untiered rewards used their family's Untiered stand-in. Since 2026-12-14 (art thread) they
have their own pictures under per-definition keys `def/<items.json key>`, written by
`tools/import_unique_icons.py` (sources in `art-src/icons/unique/<pack>/`, all craftpix,
licence https://craftpix.net/file-licenses/). The client uses `def/<key>` for an Untiered item
when the atlas has it, else `<Family>/UT`. Claude's picks, Austin swaps any he dislikes:

| Item | Key | Source file |
|---|---|---|
| Vial of Black Rot | `def/poison-vial-of-black-rot` | craftpix-net-665232-100-potion-pixel-art-icons/Icons/9/Icons_12_9_12.png |
| Event Horizon | `def/staff-event-horizon` | craftpix-net-666382-staff-pixel-art-rpg-icons/PNG/Transperent/Icon28.png |
| Realitybreaker | `def/greatsword-realitybreaker` | craftpix-net-463078-sword-rpg-icons-pixel-art/PNG/Transperent/Icon22.png |
| The Origin | `def/orb-the-origin` | craftpix-net-572657-magic-artifacts-pixel-art-icons/PNG/Transperent/Icon7.png |
| Mantle of Creation | `def/robe-mantle-of-creation` | craftpix-net-316145-cuirass-rpg-pixel-art-icons/PNG/Transperent/Icon46.png |
| Architect's Seal | `def/ring-architect-s-seal` | craftpix-net-686386-ring-and-jewellery-pixel-art-icons/PNG/Transperent/Icon11.png |

The unlicensed "Staffs" set in the archive (no licence file) was skipped for Event Horizon.

### Items the economy audit found without an icon (2026-12-14, main chat, Austin's P2)

The economy audit package listed 59 items with no atlas cell. Austin: "Fix using appropriate
existing art". `tools/import_derived_icons.py` makes every picture from art already in the repo
or in Austin's 2d-art repo; Claude's picks, Austin swaps any he dislikes (change a line, run it
again; it repaints the same cells and only adds keys).

| Keys | Made from |
|---|---|
| `def/<key>` for the 40 Untiered rings, and `Ring/11` (their family picture) | Austin's 2d-art `rpg aresenal.zip`, `rings_and_necklaces/rpg_iconsN.png` (18 of its 24, the outlined "selected" copies left out), copies in `art-src/icons/unique/rpg-arsenal-rings/`. Gem hue or band tint changed per ring so no two match; which ring gets which picture and colour is the `RINGS` list. `Ring/11` is `rpg_icons13` |
| `Sheath/0`..`Sheath/8`, `Sheath/UT` (Sheath of the Empty Hand), `def/sheath-empty-sheath` | The atlas `Katana/<tier>` picture (`Katana/10` for Sheath/UT) with the blade cased in a lacquered scabbard, a lacquer and trim colour per tier (`SHEATHS`). Empty Sheath is the `Katana/UT` scabbard with no hilt |
| `Shotgun/9` (Pulse Scattergun), `Shotgun/10` (Rift Breaker) | `art-src/icons/families/free-guns-pixel-art/Shotgun-2.png` with energy-blue light parts; `.../Deymoon_s_Pixel_Guns_Pack_Pixel_Art_Gun_Assets/AA-12.png` tinted violet |

Not changed: the five pet eggs (the client draws them from `pets/eggs.png`, so the audit's
`icon_key` "egg" is a false positive) and the Architect's Seal (already `def/ring-architect-s-seal`;
the audit counts family keys only, which `Ring/11` now covers). With these, every non-retired
item has atlas art except the eggs, which have their own.

Forge plans (protocol 91) share one drawn stand-in icon, key `plan` (`tools/make_plan.py`).
Status: missing, stand-in in use.

## Effects: shots and devices (2026-12-14, art thread)

Austin asked for real VFX in place of the placeholder shapes. Source: PVFX Foundry
(`LotL_Review_Effects.zip`, `pvfx-foundry-thirteen-spritesheets`, CC0 1.0, "lit" tier, grid
layout), copied to `art-src/vfx/pvfx/<family>/<effect>/`. `tools/import_vfx.py` holds the picks
(SHOTS, DEVICES) and writes `content/sprites/fx/Pv*.png` + the shot rows' `"sprite"`, and
`content/sprites/props/dv-<device id>.png` + `dv-` entries in the props index (`tiles`, `fit`).
The client draws a `dv-` picture instead of a device's plain marker; `fit` stretches it to the
device's reach. Claude's picks, Austin swaps any he dislikes.

| Shot | Effect | Before |
|---|---|---|
| staff-wave | projectiles/water-bolt-flight | shape |
| katana-slash | melee/quickdraw-slash (frames 3-8) | shape |
| dagger-stab | melee/dagger-slash (1-5) | shape |
| shuriken | projectiles/shuriken-flight | shape |
| lute-note | emotes/music-notes | shape |
| chain-bolt | projectiles/lightning-bolt-flight | shape |
| ut-veil-wave | projectiles/arcane-bolt-flight | shape |
| ut-cut | melee/rapier-flurry (0-10) | shape |
| ut-fang | melee/spear-thrust (1-6) | shape |
| ut-event-horizon | arcane/gravity-well | shape |
| ut-void-bolt | projectiles/shadow-bolt-flight | fx/MagicArrow.png (borrowed from bows) |
| axe-cleave | melee/axe-smear (1-4) | fx/ClawArc.png (borrowed from Greatsword) |
| scythe-sweep | melee/scythe-reap (1-5) | fx/MeleeAoe.png (borrowed from whirling blade) |

| Device | Effect |
|---|---|
| mending-totem, mending-shrine | holy/regen-aura |
| war-banner | status/power-up-aura |
| cleansing-beacon | ui/waypoint-beacon |
| scorch, scorch-mark, fire-pool | fire/ground-flames (fit; `scorch-mark` reuses `dv-scorch.png`) |
| wisp-minion | shadow/ghost-wisp |
| valor-aura, set-sanctuary | holy/sanctuary (fit) |
| warding-aura | arcane/mana-shield (fit) |
| void-mine | shadow/doom-mark |
| rift-tear | shadow/void-rift |
| infection-pool, set-contamination | nature/poison-cloud (fit) |
| set-discharge | lightning/storm-field (fit) |
| set-refrain | emotes/music-notes |
| set-ashen-ground | smoke/ash-drift (fit) |
| set-pale-flock | holy/angel-feathers |
| set-hex-circle | shadow/hex-sigil (fit) |
| set-gatekeeper | arcane/portal-summon |
| set-wild-heart | nature/bloom-heal |
| set-spectral-king | shadow/necro-summon-circle (fit) |
| set-marshal | status/target-mark (fit) |
| ring-slipstream | wind/whirlwind |

Austin's uploads of 2026-12-14 (imported by `tools/import_small.py`, whole-pixel scale, anchor
at the bottom middle): snare-trap = the traps pack's large bear trap (still), turret = its rusty
gun (6 frames), mine = the mine drone idle (3 frames), seeker = the electric drone charging
(4 frames). Sources in `art-src/small/`.

S58 review round 1 (2026-12-16): PVFX Foundry (CC0, 2d-art `effects.zip`) sources copied to
`art-src/vfx/pvfx/<family>/<effect>/` for `fx-hit-*`, `fx-cast-*`, `fx-muzzle`
(scifi/muzzle-flash), the self loops and the protocol 122 marks (status/slowed, shadow/doom-mark,
ui/debuff-arrow, status/target-mark, ui/guard-break, status/bleeding, status/electrified,
status/poisoned, status/frozen-chill, arcane/time-stop, status/petrified, status/blessed);
`holy-nova`, `dark-burst`, `heavens-fury` now from holy/holy-nova, shadow/shadow-burst,
holy/divine-beam (was the older Holy Nova / Dark Spell / Heaven's Fury sheets). Bolt Case
icons 0-6 = craftpix-net-912769 arrow-and-bolt icons Icon26, 28, 30, 35, 37, 39, 42.

Untiered icons, plan, recall (2026-12-16, FX-014; Austin: "pick something that hasn't been
used yet", he swaps later): `tools/import_ut_icons.py --icons DIR` (DIR = the craftpix zips
from 2d-art, unpacked). FAMILY lists candidate icons per family by pack and index (chosen by
eye); each item gets the first one not already in the atlas. The pick per `def/<key>` is
in `art-src/icons/ut/picked.json`, with sources copied beside it. The plan is a craftpix
scroll and the recall is a craftpix magic potion. Every pick must be the item's own kind
(Austin): armour is chest pieces only, and a `(index, hue)` candidate is a recoloured copy; run this tool after `make_plan.py`. Guns
use the free-guns pack, already the tier gun source. Rot Spider -> Rot Crawler:
`import_art.py` rot-spider = 2D Zombie pack 2 Decay 03, crawl clips (`--skin rot-spider`
with a folder holding `2D Zombie pack 2/Zombie Decay 03` from the v1.1 zip).

UT icon correction (2026-12-16, CD-07, Austin's Post-Protocol 127 §7: "every icon must
accurately represent the item's actual equipment family, type and slot"): all 174 Untiered
icons were checked one by one; 55 were re-chosen. Leather = jerkins and tunics from
craftpix-339915 (the clothing armour pack), never plate or robes; Plate = metal breastplates
(316145, 553509 11-19, and 856004 made cool steel with the `(index, "steel")` candidate,
because that pack draws plate in beige); Robe drops the figure with legs; Ring = craftpix-539335
rings 0-39 (seven were amulets or pendants); Rifle = free-guns long guns (two were pistols);
Prism = real crystals; Poison = a bottle; Sheath = `tools/make_sheath_icons.py` (katana 523267
weapon_2_51-53 with the blade recoloured as a lacquered scabbard, gold collar, band and chape,
in `art-src/icons/ut/derived/`; copy that folder to `DIR/derived` before `--icons DIR`).

Bleeding (2026-12-16, FX-010): `sf-bleeding` = `tools/compose_bleeding.py` (PVFX status/bleeding
drips 1.5x + impacts/blood-splat spurt twice a loop) -> art-src/vfx/pvfx/status/bleeding-pulse.

Sentry turrets (2026-12-16): `art-src/turrets/austin-ai-turrets.png` (Austin's AI sheet, 36
types x 8 views) -> `tools/slice_turrets.py` (PICKS: which view is which facing; the sheet's
labels are wrong) -> `art-src/turrets/<name>/f0-7.png` -> `import_vfx.py` OBJECTS ->
`props/dv-turret-<name>.png`. Grenade -> turret: T0-T2 ballista (kept), Mills/Pineapple MG,
Frag autocannon, Thermite flame, Rift Charge laser, Plasma Charge plasma, Singularity (UT)
beam, Project Overkill (UT) missile.

FX-008/009 (2026-12-16): gun rounds = PVFX scifi/bullet-tracer tinted (ROUNDS in
`tools/import_vfx.py`); warp = scifi/teleport-beam, sparkle = holy/holy-heal (whitened); the
special uniques' shots = UNIQUES in `tools/import_vfx.py` (item, effect, tint), files
`fx/Ut*.png`. All PVFX Foundry, CC0. Full gap list: [missing-art-register.md](missing-art-register.md).

Status icons (2026-12-16, for the HUD buff row): `content/sprites/ui/status.png`, one 32 x 32
cell per `lw_shared::status` id in id order, with `status.json` (`cell`, `ids`). Each is the
fullest frame of a PVFX (CC0) effect; the mapping is the ICONS list in
`tools/import_status_icons.py` (Weak, Sick, Drunk, Temporal Slow tinted).

REV-005 (2026-12-16): `sf-cursed` = shadow/hex-sigil (was shadow/doom-mark), `sf-weak` =
ui/debuff-arrow tinted amber #F0A030, `fx-dust` = smoke/dust-puff (Invisible trail), all PVFX CC0.

S58 (2026-12-16): physical objects, see [fx-coverage-matrix.md](fx-coverage-matrix.md). Austin
asked for the decoy as a small training dummy and a real turret: decoy = `props/dummies/
mannequin1-idle.png` (ours); turret = SmallScaleInt "2D Fantasy Dungeon" `Animations/Traps/
Turret1/CB1-8.png` (8 facings, licence: use in games allowed, no redistribution as assets;
copied to `art-src/small/turret/`), replacing the traps pack's rusty gun. Effects added from
PVFX Foundry (CC0, Austin's 2d-art `effects.zip`, same pack): impacts/death-poof,
explosions/small-explosion, arcane/dispel, arcane/blink-out, arcane/teleport-in,
smoke/dash-dust, movement/air-dash-burst, wind/air-burst, smoke/smoke-bomb, status/berserk,
nature/nature-cast, status/stun-stars, status/haste, scifi/cloak-shimmer (plus
status/power-up-aura and holy/shield-bubble again) as `props/fx-*.png` and `props/sf-*.png`.
The list below is from 2026-12-14 and is out of date: every device now has art.

Still drawn as markers (no fitting art picked yet): decoy, frag-grenade, bomblet, cluster-bomb, fire-bomb, swarmling, guardian, leech-wisp,
sentinel-eye, containment-control, observatory-instrument, set-phantom-blades, set-echo,
set-war-cry, set-retaliation, set-moon-slash, set-exile-cut, set-overkill, secondary-*.
Telegraphs (warn-*) stay drawn shapes on purpose: they must match the attack's exact area.
Other effect packs in the archive without a licence file (DarkSpells, Dark_VFX, Fires,
Thunder/Ice/Smoke/Fire/Hit_Effect, Holy_VFX, Acid_VFX, GameFX) were not used.


Potion of Recall (protocol 94): drawn stand-in icon, key `recall` (`tools/make_plan.py`). Status: missing, stand-in in use.

## Primordial Grove and Crownless Keep art (2026-12-14, main chat)

Austin (2026-12-14): no stand-ins; use the art already uploaded. The Grove's beasts now use the
animal and dinosaur sheets that pets already ship (`sprites/pets/<name>-{idle,walk,run,attack}.png`,
eight frames a row, eight facings from facing right, clockwise). `tools/beast_skins.py` adds one
rig and skin per sheet; nothing is copied. Those packs have no hurt, cast or death clips: a hurt
beast keeps its idle, a casting one its attack, and the corpse fades on its idle frame.
`crates/draw/tests/enemy_art.rs` checks that every enemy skin draws.

| What | Art now | Status |
|---|---|---|
| Dire Wolf | skin `dire-wolf` | real art |
| The First Beast, wolf form | `grove-first-beast-wolf`: the Dire Wolf art, 1.45x, darker | real art |
| The First Beast, bear form | `grove-first-beast-bear`: pet sheet `beast-grizzly`, 3 tiles tall | real art |
| The Ancient Stag | `grove-ancient-stag`: pet sheet `beast-stag`, 1.25x | real art |
| Thornbeast | `grove-thornbeast`: pet sheet `dino-stegosaurus` | real art |
| Wild Guardian | `grove-wild-guardian`: pet sheet `beast-mammoth` | real art |
| Sky Predator | `sky-predator` | the black grouse from Austin's top-down hunt animals upload (2026-12-14), its flight cycle as every role, 4 facings, `tools/import_small.py` |
| The First Beast (bird form) | `imp` | the winged Imp 1, on purpose: Austin's lore, the shapeshifter "had a hiccup" (2026-12-14) |
| Shots `thorn`, `feather` | PVFX `projectiles/thorn-shot-flight`; `wind/wind-blade` (fit: no feather in any pack), from Austin's 2d-art repo `effects.zip` | real art since stage D2 (2026-12-14) |
| Devices `bramble-thicket`, `elder-root` | PVFX `nature/poison-cloud` (fitted), `nature/bloom-heal` (`tools/import_vfx.py`) | real art since 2026-12-14 |
| Fallen Knight, Royal Archer, Grave Mage, Executioner, Spectral Soldier, The Usurper, The Fallen King | black-knight, shade-archer, skeleton-mage, skeleton-berserker, grave-knight, dread-knight, death-lord | real undead knight and skeleton art that fits the Keep; kept |
| Devices `grave-mist`, `royal-banner` | PVFX `shadow/necro-summon-circle` (fitted), `status/power-up-aura` | real art since 2026-12-14 |
| Devices `observatory-instrument`, `containment-control` (older objectives) | PVFX `arcane/mana-shield`, `ui/waypoint-beacon` | real art since 2026-12-14 |

The asset archives (Herosmith and 2D packs) sit in Austin's "Land of the Lost" project
library, hundreds of MB each, too large to open from the main chat. Austin's other GitHub
repositories were searched too (2026-12-14): no bird art there. Bird sheets and the two shot
pictures need those archives, or Austin uploading the few files. Device pictures reuse the
PVFX effects already in `art-src/vfx/pvfx` (every effect there is now in use at least once).

## World event bosses' dungeons art (2026-12-14, main chat, Register 3 M5)

Everything is real art already in the pack. Enemies reuse shipped skins (ogre, hobgoblin,
demon-lord, dread-knight, golem, iron-warden, arcane-elemental, winter-walker) and two new pet
sheet skins from `tools/beast_skins.py`: `snowpelt-tiger` (`beast-white-tiger`, 1.7 tiles) and
`hoarfang` (`beast-polar-bear`, 2.8 tiles, 1.15x). Devices from `tools/import_vfx.py`:
`breach-anchor` arcane/portal-summon, `sovereign-seal` shadow/hex-sigil, `forge-core`
lightning/storm-field, `frozen-hearth` fire/ground-flames, `black-ice` smoke/ash-drift (fitted).
Hazards reuse `rift-tear`, `fire-pool`, `scorch`. Shots are all existing ones.

The Broken Vow (Vaela the Heartrender's own, 2026-12-14): five skins from Austin's 2d-art
`demons.zip` (zip key `demons2` in `tools/import_art.py`, folders under `Demons/`):
`oathsworn-knight` (Demon Elite 5, Caddric), `heart-fiend` (Demon Beast 2), `banner-imp`
(Imp 3), `crimson-votary` (Demon Spawn 5), `kindled-imp` (Imp 5). Vaela keeps the
`flame-knight` skin of the event boss. Device `vow-candle` is PVFX ambient/candle-flame.

The Everspring (the Thornmother's own, 2026-12-14): Austin's 4-facing 2d-art packs through
`tools/import_small.py` (sources in `art-src/small/plants` and `art-src/small/golems`):
`snapjaw-bloom` (Plant1), `bulbspitter` (Plant2), `thornmaw` (Plant3), `rootbound-golem`
(Golem1), `bramblewarden` (Golem2, the miniboss). The Thornmother keeps the event boss's
`tribal-shaman` skin. Devices `unwilting-bloom` nature/sprout-burst, `pollen-haze`
nature/pollen-drift (fitted, the hazard).

The Last Noon (Solgarath's own, 2026-12-14): dinosaur pet sheets through `tools/beast_skins.py`
(nothing copied): `noon-raptor` (red raptor), `sunstalker` (velociraptor), `spitfang`
(dilophosaurus), `sunhorn` (armoured triceratops), `ashjaw` (armoured T-rex, the miniboss).
Solgarath keeps the event boss's `dragon-knight` skin. Device `stilled-sundial` is PVFX
holy/divine-beam; the hazard reuses `scorch`.

The Hollow Fields (the Hollow Harvester's own, 2026-12-15, `dungeons/resume` branch): Herosmith
art from Austin's 2d-art repo through `tools/import_art.py` (`--zip hs_zombies="Herosmith Zombies
sprites.zip" --zip hs_knights="Herosmith Knights sprites.zip"`), all five unused until now:
`reaped-villager` (zombie `elder-1`), `hollow-priest` (zombie `priest`), `sown-dead` (zombie
`sleeper`, its crawl clips; new clip map `HS_CRAWLER`), `harvest-yeoman` (knight `yeoman`, bow),
`thresh-reeve` (knight `gate-warden`, two-handed glaive; the miniboss). The Harvester keeps the
event boss's `death-lord` skin. Device `harvest-lantern` is PVFX ambient/lantern-glow; the
hazard reuses `grave-mist`.

Deadman's Crossing (danger 14, 2026-12-15, `dungeons/resume` branch): six skins of its own, all
unused Herosmith art until now (`--zip hs_survivors="Herosmith Survivors sprites.zip"` as well):
`deadman-outlaw` (survivor `drifter`, rifle), `bounty-hunter` (survivor `hunter`, rifle),
`spectral-deputy` (survivor `farmer`, rifle), `marshal-graves` (survivor `marksman`, rifle, the
boss), `dead-gunslinger` (zombie `bouncer`), `the-hangman` (knight `free-lance`, the hooded
miniboss). This replaces the plan's stand-ins (bandit-shooter, class-gunslinger, renegade-sniper,
zombie-officer, renegade-hammer, class-arbalest). Devices: `noon-bell` (the objective) is PVFX
ui/checkpoint-lit, `dust-devil` (the boss's hazard) PVFX ambient/sandstorm. The new
`ricochet-round` shot reuses the Magnum round's sprite.

Blacksite (danger 15, 2026-12-15, `dungeons/resume` branch): six skins of its own, all unused
art until now: `blacksite-operative` (survivor `soldier`, rifle), `blacksite-suppressor`
(survivor `prepper`, rifle), `demolition-unit` (survivor `scavenger`, throw clips),
`director-zero` (survivor `office-worker`, two-handed; the boss), `project-cerberus` (Demons
`Demon Beast 3`, the miniboss; `--zip demons2=demons.zip`), and `assault-drone` from the small
drone art (`tools/import_small.py`: the electric drone's idle, attack and death sheets, Austin's
uploads now kept in `art-src/small/drones/`; the importer now reflows a 16-wide strip into 32 px
cells and replaces its rows in place instead of appending them again). This replaces the plan's
stand-ins (class-soldier, class-riot, zombie-hazmat, arcane-elemental, hellbeast,
renegade-commander). Devices: `override-terminal` (the objective) is PVFX scifi/hologram-glitch,
`artillery-mark` (the shelling) PVFX telegraphs/meteor-shadow. The new `railgun` shot reuses the
rifle round's sprite, drawn longer.

Broken Hour (danger 16, 2026-12-15, `dungeons/resume` branch): six skins of its own, all unused
art until now: `temporal-echo` (knight `knight-errant`), `the-second-hand` (knight
`seraph-guard`, the long-spear miniboss), `the-timekeeper` (knight `white-knight`, the boss),
and from Austin's 2d-art small packs through `tools/import_small.py` (sources now in
`art-src/small/`): `clockwork-guard` (Golem2's third golem, `Golem3`), `time-fragment`
(Beholder1's pale eye ringed by its hours, `Beholder1`) and `paradox-wraith` (its dark violet
eye, `Beholder3`); 4 facings, as Austin allows for enemies. This replaces the plan's stand-ins
(hero skins, iron-warden, abyssal-shade, arcane-elemental, seraph-knight, void-herald).
Devices: `hour-seal` (the objective) is PVFX arcane/magic-circle, `stilled-moment` (the boss's
hazard) PVFX arcane/time-stop. New shots reuse sprites: `hour-hand` the spear thrust,
`second-surge` the arcane bolt.

Hollow Prison (danger 17, 2026-12-15, `dungeons/resume` branch): six skins of its own from the
unused Demons (`demons2`): `bound-horror` (Demon Beast 4), `chain-warden` (Demon Elite 6),
`prison-construct` (Demon Elite 1), `escaped-entity` (Demon Elite 3), `the-jailer` (Demon Elite
4, the miniboss), `the-gatekeeper` (Demon Beast 5, the boss, drawn 3 tiles tall). This replaces
the plan's stand-ins (pit-fiend, abyssal-knight, brimstone-colossus, void-herald, ogre).
Devices: `prison-seal` (the objective) is PVFX ui/lock-unlock, `binding-sigil` (the hazard)
PVFX arcane/rune-trap.

Reflection (danger 18, 2026-12-15, `dungeons/resume` branch): six skins of unused art, each
drawn through a glassy layer tint (the copies that came out wrong; `tools/import_art.py` rows
now take an optional `tint`): `false-knight` (knight `knight-commander`, #C8DCFF),
`mirror-mage` (Demons `Demon Spawn 8`, #D0E4FF; its clips are `Idle 1` and `Attack Run`),
`hollow-copy` (survivor `archer`, #A8B8D8), `fractured-beast` (Animals `Jak`, from Austin's
2d-art copy of the pack, `Individual sprites`, #B8D0F0), `the-doppelganger` (knight `banneret`,
violet #9890D0, the miniboss), `the-false-one` (Demons `Demon Spawn 13`, near-white #E8F0FF,
the boss, 3 tiles tall). This replaces the plan's stand-ins (class-knight, hero-mage, hero
skins, frost-bear, hero-samurai). Devices: `true-mirror` (the objective) is PVFX
holy/shield-bubble, `glass-storm` (the hazard) PVFX ice/ice-shatter. The new `mirror-shard`
shot reuses the ice ball sprite.

Lower dungeons (danger 1, 6, 7 and 8, 2026-12-15, `dungeons/resume` branch): 23 skins from four
packs nothing used before, all in `tools/import_art.py` (new clip maps `Z2`, `Z2_CRAWL`, `FD`,
`CP2`; skins may now carry a layer `gain` to lift dark art). Forgotten Hamlet: `hollow-peasant`
(2D Fantasy Dungeon NPC2, greyed #C8C0B0), `lost-militia` (Fantasy Enemy 3), `grave-hound` (2D HD
Enemy pack 1 Shepard dog, #9890A0), `hollow-archer` (Fantasy NPC3, #C0B8B0), `the-constable`
(Fantasy NPC1, #C8C0B0, miniboss), `the-hollow-bailiff` (Fantasy Enemy 1, the boss). Devices:
`cold-hearth` (the objective) is PVFX fire/campfire, `bailiff-writ` (the hazard) PVFX
shadow/doom-mark. Witchmire: `mire-witch` (Fantasy Enemy 2, its Attack4 as the cast, #B8D8A0),
`hexling` (2D Zombie pack 2 Swamp 08), `rot-spider` (Swamp 09 on its crawl clips, #C8C898; no
spider exists in the packs, so a crawling swamp body stands in), `bog-familiar` (Swamp 04),
`sister-rot` (Swamp 06, miniboss), `mother-malice` (Swamp 07, the boss; her decoys
`malice-shade` wear the same skin). Devices: `hag-totem` PVFX shadow/ghost-wisp, `hex-circle`
PVFX shadow/curse. Bunker 17: `bunker-rifleman`, `bunker-grenadier`, `heavy-infantry`,
`captain-mercer` and `commander-voss` (2D Zombie pack 2 Soldier 01, 04, 03, 05 and 02; Voss
tinted #E0C890), `combat-drone` (Austin's mine drone, one facing, `tools/import_small.py`,
olive #D0C8A0; the electric drone is Blacksite's). Devices: `signal-relay` PVFX
scifi/scanner-sweep, `frag-mark` (a grenade) PVFX explosions/cluster-bomb. Crimson Monastery:
CharacterPack2 heroes as the disciples, `fallen-disciple` (Sentinel, gain 2.2), `ronin`
(Broadsword, gain 2.0), `shadow-archer` (Ninja, its QuickShot as the attack, gain 1.8),
`temple-guardian` (Spearman), `the-head-disciple` (DayWalker, gain 2.2, miniboss),
`lord-akatsume` (Krotos, #F0B8B8, the boss). The pack's figures are near-black, so the layer gain
lifts them off a dark floor. Devices: `incense-altar` PVFX smoke/chimney-smoke, `crimson-petals`
PVFX shadow/crimson-mist.

Uncreation (danger 19, 2026-12-15, `dungeons/resume` branch): six skins of unused Demons art in
the Abyss's violets, each through a layer tint: `nullborn` (Demon Spawn 7, #9C88D0; its idle is
`Idle 16`), `erased-soul` (Imp 6, near-white #E4E0F0, as if half rubbed out), `void-stalker`
(Demon Spawn 9, #8070B8), `reality-fragment` (Demon Spawn 6, #B8A8F0; idle `Idle 12`),
`the-oblivion-herald` (Demon Spawn 11, #C8B8F0, the miniboss; clips `Idle 1`, `Attack Run`),
`the-unmaker` (Demon Spawn 4, #B0A0E8, the boss, 3 tiles tall). This replaces the plan's
stand-ins (abyssal-shade, zombie-shambler, hellbeast, arcane-elemental, void-herald, malgrath).
Devices: `reality-anchor` (the objective) is PVFX arcane/gravity-well, `unmade-ground` (the
hazard) PVFX shadow/void-rift. The new `unmaking` shot reuses the shadow ball sprite.

Austin's 2d-art GitHub repository (2026-12-14): catalogued in `art-catalogue-2d-art.md`, with
what is used, what is unused and fits the planned dungeons, and what is still missing.

Divine Catalyst (REV-010, 2026-12-16): `res/28` in `content/sprites/items/icons.png` is
`PNG/Transperent/Icon27.png` (amber crystal; REV-014 swapped out Icon20, golden shards that read as a flaming weapon) from 2d-art `craftpix-754441-magic-gems-pixel-art-icons.zip`
(Craftpix licence in the zip), placed by `tools/import_catalyst_icon.py`.

Older-dungeon props (DUNG-007, 2026-12-17), placed by `tools/import_dungeon_props.py --art <2d-art clone>`
(trimmed, native size, one frame). Objectives (`content/sprites/props/dv-<device>.png`):

| Device | Original file | Pack (2d-art zip) |
|---|---|---|
| `skull-cairn` (Wolf Den) | `PNG/Assets_no_shadow/Witch_totem3.png` | `craftpix-net-646446-swamp-objects-top-down-pixel-art.zip` |
| `goblin-stewpot` (Goblin Warren) | `PNG/Assets_no_shadow/Cauldron_element2.png` | same |
| `warband-totem` (Orc Stronghold) | `PNG/Assets_no_shadow/Witch_totem1.png` | same |
| `arms-rack` (Renegade Keep) | `Tiled_files/Objects.png` box 63,148-113,186 | `craftpix-net-626036-pixel-art-training-arena-tileset-for-rpg-games.zip` |
| `hellfire-idol` (Demon Pit) | `PNG/Objects_separately/128/Dark_totem_dark_shadow2.png` | `Free-Top-Down-Pixel-Art-Cave-Objects.zip` |
| `grave-shrine` (The Overgrown Crypt) | `PNG/Assets_no_shadow/Statue2.png` | `craftpix-net-646446-swamp-objects-top-down-pixel-art.zip` |
| `rift-bloom` (Riftbloom Hollow) | `PNG/Assets_no_shadow/Predator_plant2-1.png` | `craftpix-net-646446-swamp-objects-top-down-pixel-art.zip` |

Scenery (`content/sprites/decor/arena_*.png`, themes `dungeon-stronghold` and `dungeon-bastion`): banners,
sword/spear/empty/shield racks, crates, crates with sacks and a bench cut from the training-arena
`Tiled_files/Objects.png` (boxes in the script's `SCENERY`). Craftpix licence (in the zip).
