# Master content design (Austin, 2026-12-14)

Austin's "LotL_Master_Content_Design.docx", converted to text word for word (its four pictures
are left out: Herosmith sprite samples and three encounter schematics; the original file is in
project files `reference/`). Everything in it is a proposal to build toward, under the rules of
[directive-2026-12-13.md](directive-2026-12-13.md). Its own first rule: keep existing ids and
stat curves until tested. Its vertical slice: Quarantine Sector, Dead Observatory, Convergence.

## Master content overhaul

Development reference • 20 classes / 20 dungeons / equipment and encounter design

Original content proposals based on the preceding design discussion. Preserve existing identifiers and stat curves until tested. No production release without approval.

Primary visual direction: supplied Herosmith character frame samples. These are actual local reference assets, not newly approved production assignments.

The prior chat’s externally displayed mood images are not available as embedded files. This document substitutes supplied sprite references and original static encounter diagrams.

# Class equipment catalog

## Rogue

Identity: Stealth, precision, evasion

| Slot    | Special equipment concepts                                                                                      |
|---------|-----------------------------------------------------------------------------------------------------------------|
| Weapon  | Hollowfang: returning spectral blade; Widow’s Kiss: stacking poison; Last Whisper: narrow armor-piercing dagger |
| Ability | Cloak of the Unseen: invisibility then offense; Phantom Shroud: exit decoy                                      |
| Armor   | Nightweave Vest: mobility                                                                                       |
| Ring    | Ring of Silence: cloak efficiency                                                                               |

Set: The Unseen • Silence; Veil of Nothing; Shadowstitched Vest; The Missing Finger

Set mechanic: SPD/DEX; cloak efficiency; first post-cloak attack releases piercing blade. Source: Reflection.

## Wizard

Identity: Burst, elemental, sustained casting

| Slot    | Special equipment concepts                                                                  |
|---------|---------------------------------------------------------------------------------------------|
| Weapon  | Event Horizon: converging shots; Starfall: acceleration; Fractured Cosmos: parametric shots |
| Ability | Spell of Annihilation: delayed cursor blast; Unstable Singularity: pull then detonate       |
| Armor   | Astral Vestments: MP/ATT                                                                    |
| Ring    | Ring of Convergence: limited mana refund                                                    |

Set: The Last Astronomer • Dead Star; Celestial Collapse; Robes of the Observatory; Orbit of Eternity

Set mechanic: Every third successful spell creates delayed echo. Source: Dead Observatory.

# Class equipment catalog

## Priest

Identity: Healing, cleansing, protection

| Slot    | Special equipment concepts                                                                           |
|---------|------------------------------------------------------------------------------------------------------|
| Weapon  | Dawnlight: piercing wand; Mercy: healing pulse; Absolution: armor piercing                           |
| Ability | Testament of Renewal: area heal; Book of the Martyr: nonlethal HP cost; Scripture of Purity: cleanse |
| Armor   | Vestments of the Saint: WIS/MP                                                                       |
| Ring    | Ring of Communion: effective healing refunds mana                                                    |

Set: The Forgotten Saint • Benediction; Testament of Grace; Saint’s Vestments; Halo of Mercy

Set mechanic: Effective healing creates protective aura. Source: Cathedral of Ash.

## Warrior

Identity: Berserker, commander, melee

| Slot    | Special equipment concepts                                                             |
|---------|----------------------------------------------------------------------------------------|
| Weapon  | Bloodcleaver: broad arc; Iron Tempest: alternating strikes; Kingslayer: armor piercing |
| Ability | Helm of the Ravager: Berserk and speed; Warcall: wider group buff                      |
| Armor   | Dreadplate: ATT/DEF                                                                    |
| Ring    | Ring of Fury: capped combat bonus                                                      |

Set: The Iron Legion • Legionbreaker; Warlord’s Helm; Legionnaire Plate; Signet of Conquest

Set mechanic: War cry radial attack and reach bonus. Source: Cinderworks.

# Class equipment catalog

## Assassin

Identity: Toxin, contamination, mobility

| Slot    | Special equipment concepts                                                     |
|---------|--------------------------------------------------------------------------------|
| Weapon  | Serpent’s Tooth: piercing; Necrotoxin: poison; Scalpel: precision              |
| Ability | Vial of Black Rot: fixed poison; Pandemic: spread; Corrosive Compound: Exposed |
| Armor   | Plaguehide: DEX/MP                                                             |
| Ring    | Ring of Contagion: residual toxin                                              |

Set: The Black Plague • Patient Zero; Final Infection; Containment Suit; Carrier’s Seal

Set mechanic: Poisoned deaths create nonrecursive contamination. Source: Quarantine / Containment.

## Necromancer

Identity: Drain, sustain, curse

| Slot    | Special equipment concepts                                                                          |
|---------|-----------------------------------------------------------------------------------------------------|
| Weapon  | Gravekeeper: twin shots; Bone Harvester: piercing; Mourning Star: returning                         |
| Ability | Skull of the Hollow: target-scaled drain; Skull of the Damned: Curse; Soul Reliquary: single target |
| Armor   | Funeral Vestments: WIS/VIT/MP                                                                       |
| Ring    | Ring of Departed Souls: mana recovery                                                               |

Set: The Pale Shepherd • Shepherd’s Crook; Skull of the Nameless; Shroud of Mourning; Soulkeeper’s Band

Set mechanic: Drain creates capped healing zone. Source: Nameless Crypt.

# Class equipment catalog

## Mage

Identity: Temporal control

| Slot    | Special equipment concepts                                                          |
|---------|-------------------------------------------------------------------------------------|
| Weapon  | Paradox: reversal; Second Hand: delayed acceleration; Continuum: convergence        |
| Ability | Orb of Suspension: Stasis; Fractured Hourglass: Petrify; Orb of Entropy: Slow/Curse |
| Armor   | Chronoweave Robes: MP/WIS                                                           |
| Ring    | Ring of Borrowed Time: cooldown                                                     |

Set: The Timekeeper • Yesterday; The Final Second; Chronomancer’s Mantle; Tomorrow

Set mechanic: Delayed damaging echo. Source: Broken Hour.

## Witch

Identity: Deception, repositioning, hexes

| Slot    | Special equipment concepts                                                                        |
|---------|---------------------------------------------------------------------------------------------------|
| Weapon  | Hexwood: oscillation; Familiar’s Fang: homing; Malice: heavy shot                                 |
| Ability | Effigy of Deception: decoy; Mirror of the Coven: teleport/decoy; Cursed Doll: Weak on destruction |
| Armor   | Coven Vestments: SPD/MP                                                                           |
| Ring    | Ring of False Faces: mobility                                                                     |

Set: The Hollow Coven • Witching Hour; False Idol; Coven Mother’s Robe; Binding Circle

Set mechanic: Decoy expiration radial hex. Source: Witchmire.

# Class equipment catalog

## Sorcerer

Identity: Chain damage, electricity

| Slot    | Special equipment concepts                                                                                     |
|---------|----------------------------------------------------------------------------------------------------------------|
| Weapon  | Thunderhead: alternating; Arc Conductor: piercing; Static Discharge: fan                                       |
| Ability | Scepter of the Storm: chain falloff; Scepter of Overload: fewer stronger chains; Scepter of Interference: Weak |
| Armor   | Stormweave Robes: ATT/MP                                                                                       |
| Ring    | Ring of Conductivity: extra chain target                                                                       |

Set: The Living Storm • Thunderstrike; Eye of the Tempest; Stormcaller’s Mantle; Charged Halo

Set mechanic: Third chain creates delayed discharge. Source: Dead Observatory.

## Ninja

Identity: Speed, precision, burst

| Slot    | Special equipment concepts                                                       |
|---------|----------------------------------------------------------------------------------|
| Weapon  | Mooncutter: reach; Silent Horizon: piercing; Thousand Cuts: close spread         |
| Ability | Returning Star: boomerang; Crescent Shuriken: fan; Shadow Star: charged piercing |
| Armor   | Shinobi Garb: SPD/DEX                                                            |
| Ring    | Ring of Stillness: movement-based efficiency                                     |

Set: The Silent Moon • Moonless Blade; Falling Star; Nightwalker Garb; Eclipse Band

Set mechanic: Charged release adds returning slash. Source: Crimson Monastery.

# Class equipment catalog

## Bard

Identity: Range, offensive and defensive support

| Slot    | Special equipment concepts                                                    |
|---------|-------------------------------------------------------------------------------|
| Weapon  | Songbird: precision; Harmonic: wave; Echo String: returning                   |
| Ability | Lute of the Wanderer: Inspired; War Drum: offense; Hymn of Sanctuary: defense |
| Armor   | Minstrel’s Attire: WIS/MP/SPD                                                 |
| Ring    | Ring of Resonance: song duration                                              |

Set: The Last Ballad • Final Verse; Instrument of Echoes; Wandering Maestro’s Coat; Ring of Harmony

Set mechanic: Songs leave temporary aura. Source: Hamlet / Crownless Keep.

## Summoner

Identity: Swarm, guardian, ranged companions

| Slot    | Special equipment concepts                                                                                                     |
|---------|--------------------------------------------------------------------------------------------------------------------------------|
| Weapon  | Bone Scepter: piercing; Shepherd’s Staff: wide; Soulbinder: concentrated                                                       |
| Ability | Mace of the Brood: melee swarm; Mace of the Sentinel: guardian; Mace of the Hollow: support; Mace of the Bombardier: explosive |
| Armor   | Pactkeeper Robes: MP/Summon Power                                                                                              |
| Ring    | Ring of the Familiar: duration                                                                                                 |

Set: The Otherworldly Pact • Covenant; Mace of the Gatekeeper; Pactbound Robes; Otherworld Seal

Set mechanic: Archetype-specific summon enhancement. Source: Hollow Prison.

# Class equipment catalog

## Samurai

Identity: Dash, precision, Exposed

| Slot    | Special equipment concepts                                                                                        |
|---------|-------------------------------------------------------------------------------------------------------------------|
| Weapon  | Crimson Edge: wide; Severance: armor piercing; Broken Honor: alternating reach                                    |
| Ability | Sheath of the Ronin: Exposed dash; Sheath of Falling Leaves: path slashes; Sheath of Retribution: endpoint attack |
| Armor   | Shogun’s Plate: DEF/ATT                                                                                           |
| Ring    | Ring of Discipline: capped mana recovery                                                                          |

Set: The Exiled Shogun • Dishonor; Empty Sheath; Exile’s Armor; Broken Crest

Set mechanic: Delayed slash along dash path. Source: Crimson Monastery.

## Druid

Identity: One form per equipped charm

| Slot    | Special equipment concepts                                                                                         |
|---------|--------------------------------------------------------------------------------------------------------------------|
| Weapon  | Rootbound: piercing; Thornspeaker: spread; Wildwood: curve                                                         |
| Ability | Charm of the Wolf: fast melee; Charm of the Bear: defense; Charm of the Hawk: ranged; Charm of the Serpent: poison |
| Armor   | Wildhide: balanced stats                                                                                           |
| Ring    | Ring of the Wild: form efficiency                                                                                  |

Set: The First Wild • Ancient Root; Heart of the Wild; Primordial Hide; Circle of Life

Set mechanic: Form-specific passive. Source: Primordial Grove.

# Class equipment catalog

## Archer

Identity: Precision, penetration, control

| Slot    | Special equipment concepts                                                             |
|---------|----------------------------------------------------------------------------------------|
| Weapon  | Longwatch: single arrow; Splitwood: triple spread; Serpent String: oscillation         |
| Ability | Quiver of the Hunter: precision; Quiver of Binding: Paralyze; Quiver of Rupture: split |
| Armor   | Ranger’s Leather: DEX/SPD                                                              |
| Ring    | Ring of Precision: capped hit proc                                                     |

Set: The Last Hunt • Huntsman’s Oath; Endless Quiver; Stalker’s Hide; Hunter’s Mark

Set mechanic: Quiver marks enable limited follow-up. Source: Grove / Grimhollow.

## Knight

Identity: Defense, shield control

| Slot    | Special equipment concepts                                                                                      |
|---------|-----------------------------------------------------------------------------------------------------------------|
| Weapon  | Bastion: wide; Gatebreaker: armor piercing; Sentinel: piercing                                                  |
| Ability | Shield of the Bulwark: stun; Shield of Retaliation: defense then radial; Shield of the Gate: eligible knockback |
| Armor   | Fortress Plate: DEF/HP                                                                                          |
| Ring    | Ring of Resolve: control resistance                                                                             |

Set: The Eternal Bastion • Oathkeeper; Unbroken Wall; Eternal Plate; Guardian’s Signet

Set mechanic: Shield defense and retaliation. Source: Cinderworks / Keep.

# Class equipment catalog

## Paladin

Identity: Blessings, melee support

| Slot    | Special equipment concepts                                                      |
|---------|---------------------------------------------------------------------------------|
| Weapon  | Consecration: piercing; Dawnbringer: secondary radial; Sacred Oath: reach       |
| Ability | Seal of Renewal: Healing; Seal of Judgment: offense; Seal of Sanctuary: defense |
| Armor   | Crusader Plate: WIS/DEF/HP                                                      |
| Ring    | Ring of Devotion: duration                                                      |

Set: The Ashen Crusade • Sacred Flame; Seal of Redemption; Ashen Plate; Ring of Faith

Set mechanic: Seal creates allied support and enemy damage zone. Source: Cathedral of Ash.

## Death Knight

Identity: Personal sustain, curse

| Slot    | Special equipment concepts                                                                 |
|---------|--------------------------------------------------------------------------------------------|
| Weapon  | Graveblade: heavy; Soulreaver: piercing; Dreadmourne: returning                            |
| Ability | Relic of the Fallen: scaled drain; Relic of Torment: Curse; Relic of Hunger: single target |
| Armor   | Dreadlord Plate: ATT/DEF/VIT                                                               |
| Ring    | Ring of the Damned: drain efficiency                                                       |

Set: The Fallen King • Kingsbane; Heart of the Fallen; Usurper’s Plate; Crownless Signet

Set mechanic: Drain charges capped spectral attack. Source: Crownless Keep.

# Class equipment catalog

## Sheriff

Identity: Precision firearms, burst

| Slot    | Special equipment concepts                                                         |
|---------|------------------------------------------------------------------------------------|
| Weapon  | High Noon: heavy revolver; Dead Man’s Hand: paired shots; Outlaw: fast short range |
| Ability | Quickdraw: targeted burst; Final Warning: mag dump; Ricochet: secondary shots      |
| Armor   | Marshal’s Duster: SPD/DEX                                                          |
| Ring    | Ring of the Law: burst efficiency                                                  |

Set: The Last Lawman • Frontier Justice; Badge of the Marshal; Dustwalker Coat; Outlaw’s End

Set mechanic: Ability primes precision follow-up. Source: Deadman’s Crossing.

## Soldier

Identity: Explosives, chains, tactical support

| Slot    | Special equipment concepts                                                                                                     |
|---------|--------------------------------------------------------------------------------------------------------------------------------|
| Weapon  | Warpath: controlled spread; Iron Rain: high rate; Breachmaker: armor piercing                                                  |
| Ability | Fragmentation Grenade: shrapnel; Smart Grenade: chains; Incendiary Grenade: area; Tactical Beacon: buffs; Combat Drone: summon |
| Armor   | Vanguard Carrier: DEF/offense                                                                                                  |
| Ring    | Ring of Operations: efficiency                                                                                                 |

Set: The Black Division • Final Directive; Project Overkill; Black Division Carrier; Command Insignia

Set mechanic: Archetype-specific secondary support or explosion. Source: Blacksite / Bunker 17.

# Tiered equipment progression

T1–T10 naming ladders, in order. Preserve existing family compatibility and numeric curves.

## Sword

Rusted Sword; Iron Sword; Steel Sword; Knight’s Sword; Tempered Blade; Blacksteel Sword; Mithril Blade; Adamant Blade; Riftforged Sword; Ascendant Blade

## Dagger

Worn Knife; Iron Dagger; Steel Dirk; Stiletto; Assassin’s Dirk; Blacksteel Fang; Mithril Dirk; Adamant Fang; Riftforged Dagger; Ascendant Fang

## Bow

Wooden Bow; Hunting Bow; Reinforced Bow; War Bow; Composite Bow; Greatbow; Mithril Bow; Sovereign Bow; Riftstrung Bow; Ascendant Bow

## Staff

Wooden Staff; Apprentice Staff; Oak Staff; Runic Staff; Sorcerous Staff; Elder Staff; Astral Staff; Ethereal Staff; Riftbound Staff; Ascendant Staff

## Wand

Twig Wand; Initiate Wand; Channeling Wand; Runic Wand; Enchanted Wand; Elder Wand; Astral Wand; Ethereal Wand; Riftbound Wand; Ascendant Wand

## Katana

Worn Katana; Iron Katana; Steel Katana; Folded Blade; Warrior’s Katana; Blacksteel Katana; Mithril Katana; Adamant Katana; Riftforged Katana; Ascendant Katana

## Handgun

Worn Revolver; Service Revolver; Service Pistol; Heavy Pistol; Combat Pistol; Tactical Sidearm; Elite Sidearm; Prototype Pistol; Riftfire Pistol; Apex Sidearm

## Rifle

Makeshift Rifle; Hunting Rifle; Service Rifle; Infantry Rifle; Assault Rifle; Tactical Rifle; Vanguard Rifle; Prototype Rifle; Riftfire Rifle; Apex Rifle

## Heavy armor

Rusted Mail; Iron Mail; Steel Mail; Knight’s Plate; Tempered Plate; Blacksteel Plate; Mithril Plate; Adamant Plate; Riftforged Plate; Ascendant Plate

## Robe

Tattered Robe; Linen Robe; Apprentice Robe; Mystic Robe; Enchanted Robe; Elder Robe; Astral Robe; Ethereal Robe; Riftwoven Robe; Ascendant Robe

## Leather

Worn Vest; Leather Vest; Hardened Leather; Reinforced Vest; Hunter’s Armor; Shadowhide; Mithrilweave; Adamantweave; Riftbound Hide; Ascendant Leather

# Dungeon and enemy catalog

## 01 Forgotten Hamlet

Danger 1 \| Boss: The Hollow Bailiff. Abandoned medieval settlement. Mechanics: Aimed fans, rings.

Enemies: Hollow Peasant, Lost Militia, Grave Hound, Hollow Archer. Miniboss: The Constable.

## 02 Grimhollow Burrows

Danger 2 \| Boss: Grubnak, the Hoardkeeper. Goblin settlement. Mechanics: Bombs, charges, guards.

Enemies: Goblin Cutthroat, Scrap Thrower, Orc Bruiser, Burrow Rat. Miniboss: Muckjaw.

## 03 Nameless Crypt

Danger 3 \| Boss: The Nameless. Forgotten dead. Mechanics: Alternating rings, coffins, summons.

Enemies: Restless Dead, Bone Archer, Crypt Wraith, Grave Crawler. Miniboss: The Undertaker.

## 04 Quarantine Sector

Danger 4 \| Boss: Patient Zero. Failed containment zone. Mechanics: Infection pools, charges.

Enemies: Infected Survivor, Runner, Bloated Infected, Infected Soldier. Miniboss: The Carrier.

## 05 Cinderworks

Danger 5 \| Boss: Ferrum, the Ironheart. Corrupted forge. Mechanics: Furnace hazards, armor, cooling objects.

Enemies: Furnace Imp, Iron Construct, Slag Crawler, Forge Guard. Miniboss: The Smelter.

# Dungeon catalog • continued

## 06 Witchmire

Danger 6 \| Boss: Mother Malice. Poisonous coven wetland. Mechanics: Decoys, Curse, Hexed.

Enemies: Mire Witch, Hexling, Rot Spider, Bog Familiar. Miniboss: Sister Rot.

## 07 Bunker 17

Danger 7 \| Boss: Commander Voss. Military installation. Mechanics: Crossfire, grenades, reinforcements.

Enemies: Rifleman, Grenadier, Heavy Infantry, Combat Drone. Miniboss: Captain Mercer.

## 08 Crimson Monastery

Danger 8 \| Boss: Lord Akatsume. Endless disciple war. Mechanics: Dashes, delayed slashes, Exposed.

Enemies: Fallen Disciple, Ronin, Shadow Archer, Temple Guardian. Miniboss: The Head Disciple.

## 09 Containment Breach

Danger 9 \| Boss: Specimen IX. Assimilated research facility. Mechanics: Mutation, hazards, regenerating appendages.

Enemies: Lab Mutant, Spore Carrier, Acid Crawler, Failed Specimen. Miniboss: Specimen VII.

## 10 Cathedral of Ash

Danger 10 \| Boss: The Ashen Pontiff. Destructive religious order. Mechanics: Beams, safe zones, ritual shields.

Enemies: Ashen Cleric, Zealot, Crusader, Penitent. Miniboss: The Inquisitor.

# Dungeon catalog • continued

## 11 Primordial Grove

Danger 11 \| Boss: The First Beast. Nature without civilization. Mechanics: Wolf, bear, avian forms.

Enemies: Dire Wolf, Thornbeast, Wild Guardian, Sky Predator. Miniboss: The Ancient Stag.

## 12 Dead Observatory

Danger 12 \| Boss: The Last Astronomer. Astral discovery gone wrong. Mechanics: Orbit, gravity, convergence.

Enemies: Astral Wraith, Orbiting Eye, Starborn Construct, Void Scholar. Miniboss: The Stargazer.

## 13 Crownless Keep

Danger 13 \| Boss: The Fallen King. Assassinated monarch’s kingdom. Mechanics: Spectral army, drain, Curse.

Enemies: Fallen Knight, Royal Archer, Grave Mage, Executioner. Miniboss: The Usurper.

## 14 Deadman’s Crossing

Danger 14 \| Boss: Marshal Graves. Repeating frontier gunfight. Mechanics: Precision, ricochet, duels.

Enemies: Outlaw, Dead Gunslinger, Bounty Hunter, Spectral Deputy. Miniboss: The Hangman.

## 15 Blacksite

Danger 15 \| Boss: Director Zero. Weaponized incursion. Mechanics: Drones, bombardment, crossfire.

Enemies: Operative, Suppressor, Demolition Unit, Assault Drone. Miniboss: Project Cerberus.

# Dungeon catalog • continued

## 16 Broken Hour

Danger 16 \| Boss: The Timekeeper. Fractured time. Mechanics: Returning shots, echoes, Stasis.

Enemies: Temporal Echo, Clockwork Guard, Paradox Wraith, Time Fragment. Miniboss: The Second Hand.

## 17 Hollow Prison

Danger 17 \| Boss: The Gatekeeper. Impossible entity containment. Mechanics: Guardians, seals, barriers.

Enemies: Bound Horror, Chain Warden, Prison Construct, Escaped Entity. Miniboss: The Jailer.

## 18 Reflection

Danger 18 \| Boss: The False One. Imperfect reality copies. Mechanics: Mirrored attacks, decoys, reflection.

Enemies: False Knight, Mirror Mage, Hollow Copy, Fractured Beast. Miniboss: The Doppelganger.

## 19 Uncreation

Danger 19 \| Boss: The Unmaker. Reality being erased. Mechanics: Collapsing arena, survival.

Enemies: Nullborn, Erased Soul, Void Stalker, Reality Fragment. Miniboss: The Oblivion Herald.

## 20 Convergence

Danger 20 \| Boss: The Architect. Intersection of realities. Mechanics: Multi-stage pinnacle encounter.

Enemies: Rift Guardian, Convergent Entity, World Fragment, Architect’s Hand. Miniboss: The Arbiter.

# Patient Zero • encounter laboratory

Schematic only: purple = boss, blue = player, orange = projectile, gold = objective, red = hazard.

100–70%: aimed fans and charges

70–35%: infection pools and capped adds

35–0%: radial attacks and charges

Objective: restore two containment controls. Drops: Carrier’s Seal, Containment Suit, Vial of Black Rot. Mastery: avoid infection pools.

# The Last Astronomer • encounter laboratory

Schematic only: purple = boss, blue = player, orange = projectile, gold = objective, red = hazard.

100–75%: orbiting projectiles detach

75–45%: destroy three shield anchors

45–0%: spiral and rotating safe wedge

Objective: activate instruments; optional Stargazer treasure chamber. Drops: Dead Star, Celestial Collapse, Robes of the Observatory, Orbit of Eternity, Event Horizon. Mastery: damage-free survival.

# The Architect • encounter laboratory

Schematic only: purple = boss, blue = player, orange = projectile, gold = objective, red = hazard.

100–80%: alternating rings

80–60%: four dimensional anchors

60–40%: timed gap-wall survival

40–20%: collapsing arena

20–0%: combined patterns and bounded enrage

Drops: Architect’s Seal, Realitybreaker, The Origin, Mantle of Creation. Pinnacle mastery, titles and collection milestones. No untelegraphed lethal new mechanic.

# Shared equipment and seasonal content

Rings: Heart of the Mountain (HP/DEF); Band of the Berserker (ATT/DEX); Glass Halo (offense at defensive cost); Endless Circuit (mana refund); Ring of the Wanderer (SPD); Bloodstone (capped lifesteal); Soulstone (MP); Last Breath (emergency defense); Broken Compass (combat mobility); Crown of Thorns (retaliation); Riftwalker (movement ability proc); Ring of the Colossus (HP at speed cost); Ring of the Familiar (summons); Twin Soul (healing); Ring of the Hunt (elite damage); Nullstone (resistance); Black Sun (cursed target damage); Echo Chamber (secondary shot); Unbroken Promise (support); Ring of Equilibrium (capped stat conversion).

Shared sets: Riftwalker (mobility), Bloodbound (drain), Prospector (gathering), Survivor (regeneration), Nullguard (resistance), Astral Conductor (magic), Iron Vanguard (defense), Wild Hunt (precision), Soulbound (summons), Revenant (curse), Mechanist (deployables), Alchemist (consumables).

Seasonal bosses: Crimson Claus (explosive presents and elves), Headless Harvester (cursed equipment), Frostbound (ice), Rift Herald (dimensional materials), Plague Carrier (biological loot), Iron Commander (tactical equipment), Goblin King (treasure), Crimson Beast (drain). Prefer sidegrades and cosmetics.

# Balancing and progression

Expected eligible runs = 1/p; chance after n runs = 1 − (1 − p)^n. At 1% and eight minutes per run: 100 expected runs, 13.3 hours; 50 runs give 39.5% acquisition probability; 230 runs give at least 90%.

Community reference baseline: raw damage = average projectile damage × (0.5 + ATT/50). APS = (1.5 + 6.5 × DEX/75) × weapon ROF multiplier. Damage after defense = max(raw × 0.1, raw − DEF). Practical DPS = mitigated damage × projectile count × APS × hit fraction. Armor piercing bypasses defense. Verify actual implementation.

Permanent class mastery rewards meaningful encounter completion, effective healing/buffs, precision, control, summons or form-specific challenges. Preserve character prestige and account collections.

# Implementation and reference sources

Use reusable server-authoritative projectile, status, summon, transformation, trigger, encounter and loot systems. Stable IDs, schema validation, save migration, transactional rewards, anti-duplication, performance budgets and reproducible tests are mandatory.

Each item needs slot, family, compatibility, tier/rarity, stats, projectile/ability definitions, mana, cooldown, procs, set membership, sources, tradeability, artwork and implementation status. Each enemy needs archetype, movement, attacks, immunities, stats, spawn and loot. Each boss needs phase transitions, scaling, objectives, resets, rewards and mastery. Each dungeon needs room graph, entry/exit, enemy pools, objectives and reachability validation.

Vertical slice: Quarantine Sector, Dead Observatory, Convergence. Test all systems before mass content creation. Maintain original art provenance and animation metadata.

Local reference archive: rotmg_reference_expanded.zip. Relevant verified archive member names:

ENCOUNTER_DESIGN.md

DESIGN_GUIDE.md

data/status_effects.json

data/items_classified.json

data/classes.json

data/combat_formulas.json

data/enemy_reference.json

data/equipment_sets.json

data/enchantments.json

data/projectile_tag_counts.json

data/portal_reference.json

data/projectile_effect_counts.json

data/items.json

Reference does not establish exact server-side drop rates or complete boss scripts. All LotL names and mechanics here are proposals; no trademark clearance or repository verification has been performed.

# Visual asset reference

Supplied Herosmith animation sheet preview. Keep native frames and associated metadata; use nearest-neighbor rendering.
