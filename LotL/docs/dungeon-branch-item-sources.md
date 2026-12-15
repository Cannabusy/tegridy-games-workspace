# Dungeon branch item sources (for the section 4 source register)

> **Historical (2026-12-15).** Written on the branch before it was integrated into `main`. The
> generated [untiered-source-register.md](untiered-source-register.md) and the audit package's
> `untiered_source_register.*` and `loot_tables.json` now cover every row listed here.

Generated from `dungeons/resume` against main 9fbfd3e by the dungeon thread. Every loot row the
branch dungeons add, with every other place on the branch where the same item drops or is
crafted. Drop odds are the rows as written (per 1,000 boss kills); no existing row was changed.
Classification is a proposal for the audit thread's register, using its categories.

## New item definitions

| Def | Key | Name | Proposed class | Source |
|---|---|---|---|---|
| 659 | `plan-forge-plan-18` | Forge Plan 18 | dungeon | The Hollow Fields |
| 660 | `plan-forge-plan-19` | Forge Plan 19 | dungeon | Deadman's Crossing |
| 661 | `plan-forge-plan-20` | Forge Plan 20 | dungeon | Blacksite |
| 662 | `plan-forge-plan-21` | Forge Plan 21 | dungeon | Broken Hour |
| 663 | `plan-forge-plan-22` | Forge Plan 22 | dungeon | Hollow Prison |
| 664 | `plan-forge-plan-23` | Forge Plan 23 | dungeon | Reflection |
| 665 | `plan-forge-plan-24` | Forge Plan 24 | dungeon | Uncreation |
| 666 | `plan-forge-plan-25` | Forge Plan 25 | dungeon | Forgotten Hamlet |
| 667 | `plan-forge-plan-26` | Forge Plan 26 | dungeon | Witchmire |
| 668 | `plan-forge-plan-27` | Forge Plan 27 | dungeon | Bunker 17 |
| 669 | `plan-forge-plan-28` | Forge Plan 28 | dungeon | Crimson Monastery |

## Loot rows by dungeon

### The Hollow Fields (danger 9, tier 7)

| Item | Rate | From | Proposed class | Also from |
|---|---|---|---|---|
| Forge Plan 18 (`plan-forge-plan-18`) | 4 in 1,000 | any boss kill | dungeon (forge plan) | none |
| Witching Hour (`dagger-witching-hour`) | 5 in 1,000 | any boss kill | dungeon (shared) | Witchmire (4 in 1,000); forge blueprint (unlocked by 10 The Hollow Harvester, Lord of the Last Sheaf kills, forge tier 2) |
| False Idol (`prism-false-idol`) | 5 in 1,000 | any boss kill | dungeon (shared) | Witchmire (4 in 1,000) |
| Coven Mother's Robe (`leather-coven-mother-s-robe`) | 5 in 1,000 | any boss kill | dungeon (shared) | Witchmire (4 in 1,000) |
| Binding Circle (`ring-binding-circle`) | 6 in 1,000 | The Hollow Harvester, Lord of the Last Sheaf | dungeon (shared) | Witchmire (3 in 1,000) |
| Soulstone (`ring-soulstone`) | 6 in 1,000 | Thresh, the Last Reeve | boss-exclusive | none |

### Deadman's Crossing (danger 14, tier 10)

| Item | Rate | From | Proposed class | Also from |
|---|---|---|---|---|
| Forge Plan 19 (`plan-forge-plan-19`) | 4 in 1,000 | any boss kill | dungeon (forge plan) | none |
| Frontier Justice (`pistol-frontier-justice`) | 6 in 1,000 | any boss kill | dungeon (shared) | forge blueprint (unlocked by 10 Marshal Graves kills, forge tier 3) |
| Dustwalker Coat (`leather-dustwalker-coat`) | 6 in 1,000 | any boss kill | dungeon (shared) | The Last Noon (5 in 1,000) |
| Hand of Fate (`speedloader-hand-of-fate`) | 4 in 1,000 | any boss kill | dungeon | none |
| Badge of the Marshal (`speedloader-badge-of-the-marshal`) | 8 in 1,000 | The Hangman | boss-exclusive | none |
| Outlaw's End (`ring-outlaw-s-end`) | 8 in 1,000 | Marshal Graves | boss-exclusive | none |

### Blacksite (danger 15, tier 10)

| Item | Rate | From | Proposed class | Also from |
|---|---|---|---|---|
| Forge Plan 20 (`plan-forge-plan-20`) | 4 in 1,000 | any boss kill | dungeon (forge plan) | none |
| Final Directive (`rifle-final-directive`) | 6 in 1,000 | any boss kill | dungeon (shared) | Bunker 17 (4 in 1,000); forge blueprint (unlocked by 10 Director Zero kills, forge tier 3) |
| Project Overkill (`grenade-project-overkill`) | 6 in 1,000 | any boss kill | dungeon (shared) | Bunker 17 (4 in 1,000) |
| Black Division Carrier (`leather-black-division-carrier`) | 6 in 1,000 | any boss kill | dungeon (shared) | Bunker 17 (4 in 1,000) |
| Command Insignia (`ring-command-insignia`) | 8 in 1,000 | Director Zero | dungeon (shared) | The Prime Foundry (8 in 1,000, from The Overseer); Bunker 17 (6 in 1,000, from Captain Mercer) |
| Heart of the Incursion (`relic-heart-of-the-incursion`) | 8 in 1,000 | Project Cerberus | boss-exclusive | none |

### Broken Hour (danger 16, tier 10)

| Item | Rate | From | Proposed class | Also from |
|---|---|---|---|---|
| Forge Plan 21 (`plan-forge-plan-21`) | 4 in 1,000 | any boss kill | dungeon (forge plan) | none |
| Chronomancer's Mantle (`robe-chronomancer-s-mantle`) | 6 in 1,000 | any boss kill | dungeon | none |
| Yesterday (`staff-yesterday`) | 6 in 1,000 | any boss kill | dungeon (shared) | Rimefather's Hall (6 in 1,000, from Hoarfang, the Old Bear); forge blueprint (unlocked by 10 Rimefather, King of the Long Winter kills, forge tier 2) |
| Paradox (`pistol-paradox`) | 4 in 1,000 | any boss kill | dungeon | none |
| Tomorrow (`ring-tomorrow`) | 8 in 1,000 | The Timekeeper | dungeon (shared) | Rimefather's Hall (6 in 1,000, from Rimefather, King of the Long Winter) |
| The Final Second (`orb-the-final-second`) | 8 in 1,000 | The Second Hand | dungeon (shared) | forge blueprint (unlocked by 10 The Timekeeper kills, forge tier 3) |

### Hollow Prison (danger 17, tier 10)

| Item | Rate | From | Proposed class | Also from |
|---|---|---|---|---|
| Forge Plan 22 (`plan-forge-plan-22`) | 4 in 1,000 | any boss kill | dungeon (forge plan) | none |
| Covenant (`wand-covenant`) | 6 in 1,000 | any boss kill | dungeon (shared) | forge blueprint (unlocked by 10 The Gatekeeper kills, forge tier 3) |
| Pactbound Robes (`robe-pactbound-robes`) | 6 in 1,000 | any boss kill | dungeon | none |
| Ring of the Familiar (`ring-ring-of-the-familiar`) | 4 in 1,000 | any boss kill | dungeon | none |
| Mace of the Gatekeeper (`mace-mace-of-the-gatekeeper`) | 8 in 1,000 | The Gatekeeper | boss-exclusive | none |
| Otherworld Seal (`ring-otherworld-seal`) | 8 in 1,000 | The Jailer | boss-exclusive | none |

### Reflection (danger 18, tier 10)

| Item | Rate | From | Proposed class | Also from |
|---|---|---|---|---|
| Forge Plan 23 (`plan-forge-plan-23`) | 4 in 1,000 | any boss kill | dungeon (forge plan) | none |
| Silence (`dagger-silence`) | 6 in 1,000 | any boss kill | dungeon (shared) | forge blueprint (unlocked by 10 The False One kills, forge tier 3) |
| Shadowstitched Vest (`leather-shadowstitched-vest`) | 6 in 1,000 | any boss kill | dungeon | none |
| Widow's Tear (`poison-widow-s-tear`) | 4 in 1,000 | any boss kill | dungeon | none |
| Veil of Nothing (`cloak-veil-of-nothing`) | 8 in 1,000 | The False One | boss-exclusive | none |
| The Missing Finger (`ring-the-missing-finger`) | 8 in 1,000 | The Doppelganger | boss-exclusive | none |

### Uncreation (danger 19, tier 10)

| Item | Rate | From | Proposed class | Also from |
|---|---|---|---|---|
| Forge Plan 24 (`plan-forge-plan-24`) | 4 in 1,000 | any boss kill | dungeon (forge plan) | none |
| Eye of Nowhere (`orb-eye-of-nowhere`) | 6 in 1,000 | any boss kill | dungeon | none |
| Wand of the Last Word (`wand-wand-of-the-last-word`) | 6 in 1,000 | any boss kill | dungeon | none |
| Singularity (`grenade-singularity`) | 4 in 1,000 | any boss kill | dungeon | none |
| Book of Unwritten Names (`tome-book-of-unwritten-names`) | 8 in 1,000 | The Unmaker | dungeon (shared) | forge blueprint (unlocked by 10 The Unmaker kills, forge tier 3) |
| Mantle of Nobody (`cloak-mantle-of-nobody`) | 8 in 1,000 | The Oblivion Herald | boss-exclusive | none |

### Forgotten Hamlet (danger 1, tier 1)

| Item | Rate | From | Proposed class | Also from |
|---|---|---|---|---|
| Forge Plan 25 (`plan-forge-plan-25`) | 4 in 1,000 | any boss kill | dungeon (forge plan) | none |
| Final Verse (`bow-final-verse`) | 2 in 1,000 | any boss kill | dungeon (shared) | Crownless Keep (3 in 1,000) |
| Instrument of Echoes (`lute-instrument-of-echoes`) | 2 in 1,000 | any boss kill | dungeon (shared) | Crownless Keep (3 in 1,000) |
| Wandering Maestro's Coat (`robe-wandering-maestro-s-coat`) | 2 in 1,000 | any boss kill | dungeon (shared) | Crownless Keep (3 in 1,000) |
| Ring of Harmony (`ring-ring-of-harmony`) | 2 in 1,000 | any boss kill | dungeon (shared) | Crownless Keep (3 in 1,000) |
| Broken Compass (`ring-broken-compass`) | 6 in 1,000 | The Hollow Bailiff | dungeon (shared) | forge blueprint (unlocked by 10 The Hollow Bailiff kills, forge tier 2) |
| Wanderer's Shroud (`leather-wanderer-s-shroud`) | 6 in 1,000 | The Constable | boss-exclusive | none |

### Witchmire (danger 6, tier 5)

| Item | Rate | From | Proposed class | Also from |
|---|---|---|---|---|
| Forge Plan 26 (`plan-forge-plan-26`) | 4 in 1,000 | any boss kill | dungeon (forge plan) | none |
| Witching Hour (`dagger-witching-hour`) | 4 in 1,000 | any boss kill | dungeon (shared) | The Hollow Fields (5 in 1,000); forge blueprint (unlocked by 10 The Hollow Harvester, Lord of the Last Sheaf kills, forge tier 2) |
| False Idol (`prism-false-idol`) | 4 in 1,000 | any boss kill | dungeon (shared) | The Hollow Fields (5 in 1,000) |
| Coven Mother's Robe (`leather-coven-mother-s-robe`) | 4 in 1,000 | any boss kill | dungeon (shared) | The Hollow Fields (5 in 1,000) |
| Binding Circle (`ring-binding-circle`) | 3 in 1,000 | any boss kill | dungeon (shared) | The Hollow Fields (6 in 1,000, from The Hollow Harvester, Lord of the Last Sheaf) |
| The Liar's Facet (`prism-the-liar-s-facet`) | 8 in 1,000 | Mother Malice | dungeon (shared) | forge blueprint (unlocked by 10 Mother Malice kills, forge tier 2) |
| The Living Tome (`spellbook-the-living-tome`) | 8 in 1,000 | Sister Rot | boss-exclusive | none |

### Bunker 17 (danger 7, tier 6)

| Item | Rate | From | Proposed class | Also from |
|---|---|---|---|---|
| Forge Plan 27 (`plan-forge-plan-27`) | 4 in 1,000 | any boss kill | dungeon (forge plan) | none |
| Final Directive (`rifle-final-directive`) | 4 in 1,000 | any boss kill | dungeon (shared) | Blacksite (6 in 1,000); forge blueprint (unlocked by 10 Director Zero kills, forge tier 3) |
| Project Overkill (`grenade-project-overkill`) | 4 in 1,000 | any boss kill | dungeon (shared) | Blacksite (6 in 1,000) |
| Black Division Carrier (`leather-black-division-carrier`) | 4 in 1,000 | any boss kill | dungeon (shared) | Blacksite (6 in 1,000) |
| Command Insignia (`ring-command-insignia`) | 6 in 1,000 | Captain Mercer | dungeon (shared) | The Prime Foundry (8 in 1,000, from The Overseer); Blacksite (8 in 1,000, from Director Zero) |
| Legionbreaker (`sword-legionbreaker`) | 8 in 1,000 | Commander Voss | dungeon (shared) | forge blueprint (unlocked by 10 Commander Voss kills, forge tier 2) |

### Crimson Monastery (danger 8, tier 6)

| Item | Rate | From | Proposed class | Also from |
|---|---|---|---|---|
| Forge Plan 28 (`plan-forge-plan-28`) | 4 in 1,000 | any boss kill | dungeon (forge plan) | none |
| Moonless Blade (`katana-moonless-blade`) | 4 in 1,000 | any boss kill | dungeon | none |
| Falling Star (`shuriken-falling-star`) | 4 in 1,000 | any boss kill | dungeon | none |
| Nightwalker Garb (`leather-nightwalker-garb`) | 4 in 1,000 | any boss kill | dungeon | none |
| Empty Sheath (`sheath-empty-sheath`) | 4 in 1,000 | any boss kill | dungeon | none |
| Exile's Armor (`plate-exile-s-armor`) | 4 in 1,000 | any boss kill | dungeon | none |
| Dishonor (`katana-dishonor`) | 8 in 1,000 | Lord Akatsume | dungeon (shared) | forge blueprint (unlocked by 10 Lord Akatsume kills, forge tier 2) |
| Broken Crest (`ring-broken-crest`) | 6 in 1,000 | The Head Disciple | boss-exclusive | none |
| Eclipse Band (`ring-eclipse-band`) | 6 in 1,000 | The Head Disciple | boss-exclusive | none |

## Notes

- Portals: each dungeon's portal drops from its region enemies listed in `docs/world.md` and from
  realm elites from its danger ring (5 in 1,000); the event dungeon (The Hollow Fields) opens only
  from the Hollow Harvester.
- Items that also drop elsewhere are intentional shared sources (e.g. Yesterday and Tomorrow also
  drop in Rimefather's Hall); none is listed twice inside one dungeon.
- No signature unique (Vial of Black Rot, Event Horizon, Realitybreaker, The Origin, Mantle of
  Creation, Architect's Seal) is in any branch loot row.
