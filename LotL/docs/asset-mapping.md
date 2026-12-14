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

## World art

| Production file | Original file | Pack |
|---|---|---|
| `content/sprites/props/veins.png` (8 frames: copper, iron, silver, gold, cobalt, crimsonite, riftstone, coal) | `Rock4_1.png` (copy: `art-src/veins/rock.png`), plus the game's own ore icons `res/0`, `ore`, `res/1`..`res/6` | craftpix "Free Rocks and Stones" top-down (`Review/World/Props_and_locations/64x64/craftpix-net-974061-free-rocks-and-stones-top-down-pixel-art/PNG/Objects_separately`) |

## Still open (Austin's call)

- **T7-T10 / UT icons** still drawn as tinted T6 art: weapons Sword, Blade, Bow, Greatsword
  (T7-T10, UT), Katana (T10, UT), Pistol and Rifle (T8-T10, UT); abilities Relic, Speedloader,
  Grenade (T7, T8, UT); Robe UT. Choosing which picture is which tier is a judgment from looks,
  so it waits for his picks (item viewer) or his go-ahead for Claude's proposals.
- **Sheath** (Samurai ability): no sheath or scabbard art anywhere in the archive.
- Real class sprites (Austin's own Herosmith builds, ideally with layers on for run-and-shoot).
- The archive's fourteen nested RARs that failed to extract (`Metadata/errors.txt`).
