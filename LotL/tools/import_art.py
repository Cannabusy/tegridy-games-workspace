#!/usr/bin/env python3
"""Turn the purchased art packs into this engine's content pack art.

    python tools/import_art.py --packs "D:/art"                 # folder holding the pack zips
    python tools/import_art.py --packs D:/art --zip 2classes=D:/other/2classes.zip
    python tools/import_art.py --packs D:/art --skin class-soldier     # rebuild one skin, keep the rest

A "zip" may also be a folder (the Soldier is read from the sprite-viewer's export folder).

Reads the zips directly (nothing to unpack) and writes:

    content/sprites/chars/<skin>/<Clip>.png   one sheet per clip: a row per facing, a column per frame
    content/sprites/fx/<Name>.png             a projectile: its frames side by side, pointing right
    content/tiles/ground.png                  (only with --only ground; the game no longer reads it)
    content/skins.json                        rigs and skins for every character below

It does not touch enemies.json, shots.json or world.json, which say which skin and which
projectile each thing uses. Needs Python 3.9+, Pillow and numpy.

The tables below are the whole mapping from pack art to game art. To try another creature,
change its source here and run again.
"""

import argparse
import io
import json
import os
import re
import sys
import zipfile

import numpy as np
from PIL import Image

# Zip files, by a short name. Override any with --zip name=path.
ZIPS = {
    "2classes": "2classes.zip",
    # A folder, not a zip: the Herosmith "Layers" export of the Soldier (sprite-viewer project).
    "soldier": "sprite-viewer/assets/Soldier",
    "cp1": "2D Character pack 1.zip",
    "hdenemy": "2D HD Enemy pack 1.zip",
    "zombies": "2D HD Zombie pack 1 V1.1.zip",
    "orcs": "2D Orcs and Goblins - TopDown - V1.0.zip",
    "demons": "2D Demons - TopDown assetpack v1.1.zip",
    # Austin's 2d-art repo copy of the same demon pack: folders under "Demons/" instead of "Combined/".
    "demons2": "demons.zip",
    "animals": "2D Animals mega Pack 1 V2.zip",
    "tiles": "Fantasy tileset - 2D Isometric V1.1.zip",
    "fx_barb": "Projectiles - Barbarian pack HD.zip",
    "fx_ssi1": "SmallScaleInt 2D Projectiles Character Pack 1.zip",
    "fx_hd1": "Projectiles - 2D HD Character pack 1.zip",
    "fx_ssi2": "Projectiles Character Pack 2.zip",
    "hs_knights": "herosmith-unlimited-knights-sprites.zip",
    "hs_survivors": "herosmith-unlimited-survivors-sprites.zip",
    "hs_zombies": "herosmith-unlimited-zombies-sprites.zip",
    "hs_orcs": "herosmith-unlimited-orcs-goblins-sprites.zip",
    # A folder: the layered Ranger pack stacked into flat sheets by tools/compose_ranger.py.
    "hs_ranger": "hs-ranger",
    # Two packs that both unpack to "Spritesheets/": the undead (skeletons, death lord,
    # necromancer) and the tribes (ogre, golem, barbarians, witchdoctor).
    "undead": "Spritesheets.zip",
    "tribes": "Spritesheets 2.zip",
    # Austin's 2d-art repo (2026-12-15, the lower dungeons): zombie pack 2 (swamp dead, hazmat
    # soldiers), the fantasy dungeon pack (skeletons, villagers) and CharacterPack2 (64 px heroes).
    "zombies2": "2D Zombie pack 2.zip",
    "fantasy": "2D Fantasy Dungeon.zip",
    "cp2": "CharacterPack2.zip",
}

# The game's clip names, and the role each plays (see ROLES in crates/shared/src/content.rs).
ROLE_OF = {"Idle": "idle", "Walk": "walk", "Run": "run", "Back": "back", "Left": "left", "Right": "right",
           "Attack": "attack", "AttackRun": "attack_run", "Cast": "cast", "Hurt": "hurt", "Die": "die"}
FPS = {"Idle": 12, "Walk": 15, "Run": 20, "Back": 20, "Left": 20, "Right": 20,
       "Attack": 22, "AttackRun": 22, "Cast": 20, "Hurt": 22, "Die": 15}
LOOPS = {"Idle", "Walk", "Run", "Back", "Left", "Right"}

# Source clip names for each kind of pack. The first name that exists wins.
SSI_CHAR = {"Idle": ["Idle"], "Walk": ["Walk"], "Run": ["Run"], "Back": ["RunBackwards"], "Left": ["StrafeLeft"],
            "Right": ["StrafeRight"], "Hurt": ["TakeDamage"], "Die": ["Die"]}
# Creatures turn to face where they go rather than strafe: their strafe clips would cost a
# third more memory for little.
TOPDOWN = {"Idle": ["Idle"], "Walk": ["Walk"], "Run": ["Run"], "Attack": ["Attack 1"],
           "AttackRun": ["Run Attack"], "Cast": ["Attack 2"], "Hurt": ["TakeDamage 1", "TakeDamage"], "Die": ["Die 1", "Die"]}
SIMPLE = {"Idle": ["Idle"], "Walk": ["Walk", "Run"], "Run": ["Run"], "Attack": ["Attack1"], "Cast": ["Attack2"],
          "Hurt": ["TakeDamage"], "Die": ["Die"]}
# Herosmith "Unlimited" packs (knights, survivors, zombies): <name>/<name>_iso_<Clip>.png.
# Their Sword_Idle shuffles the feet and sways (Austin: "rocking"); Idle_Loop stands still.
# Sword_Regular_A and Sword_Heavy_A spin the whole body round: only Regular_A's first two
# frames (ready, strike) face one way, so tools/trim_clip.py keeps those after import.
HS_SWORD = {"Idle": ["Idle_Loop", "Sword_Idle"], "Walk": ["Walk_Loop"], "Run": ["Jog_Fwd_Loop"], "Attack": ["Sword_Regular_A"],
            "Cast": ["Sword_Block", "Sword_Heavy_A"], "Hurt": ["Hit_Chest"], "Die": ["Death01"]}
HS_TWOHAND = {"Idle": ["TwoHanded_Idle_Loop"], "Walk": ["TwoHanded_Walk_Loop"], "Run": ["TwoHanded_Run_Loop"], "Attack": ["TwoHanded_Swing"],
              "Cast": ["TwoHanded_Overhead"], "Hurt": ["TwoHanded_Hit", "Hit_Chest"], "Die": ["Death01"]}
HS_RIFLE = {"Idle": ["Rifle_Idle_Loop"], "Walk": ["Rifle_Walk_Loop"], "Run": ["Rifle_Run_Loop"], "Attack": ["Rifle_Shoot"],
            "Cast": ["Rifle_Reload"], "Hurt": ["Rifle_Hit"], "Die": ["Rifle_Death"]}
HS_PISTOL = {"Idle": ["Pistol_Idle_Loop"], "Walk": ["Pistol_Walk_Loop"], "Run": ["Pistol_Run_Loop"], "Attack": ["Pistol_Shoot"],
             "Cast": ["Pistol_Reload"], "Hurt": ["Hit_Chest"], "Die": ["Death01"]}
# Shamblers walk and slam; runners sprint and lunge.
HS_SHAMBLER = {"Idle": ["Zombie_Idle_Loop"], "Walk": ["Zombie_Walk_Fwd_Loop"], "Run": ["Zombie_Walk_Fwd_Loop"], "Attack": ["Zombie_Scratch"],
               "Cast": ["Zombie_Slam", "Zombie_Bite"], "Hurt": ["Hit_Chest"], "Die": ["Death02", "Death01"]}
HS_RUNNER = {"Idle": ["Zombie_Idle_Loop"], "Walk": ["Zombie_Run_Fwd_Loop"], "Run": ["Zombie_Run_Fwd_Loop"], "Attack": ["Zombie_Scratch"],
             "Cast": ["Zombie_Lunge"], "Hurt": ["Hit_Chest"], "Die": ["Death01", "Death02"]}
# The dead that crawl up out of the ground (the sleeper): no strike of its own, it rises and sinks.
HS_CRAWLER = {"Idle": ["Crawl_Idle_Loop"], "Walk": ["Crawl_Fwd_Loop"], "Run": ["Crawl_Fwd_Loop"], "Attack": ["Crawl_Exit", "Crawl_Enter"],
              "Cast": ["Crawl_Enter"], "Hurt": ["Hit_Chest"], "Die": ["Death02", "Death01"]}
# Casters with no weapon clips (shamans, kings): they gesture to cast.
HS_CASTER = {"Idle": ["Idle_Loop"], "Walk": ["Walk_Loop"], "Run": ["Jog_Fwd_Loop"], "Attack": ["Interact", "Yes"],
             "Cast": ["Celebration", "Idle_Talking_Loop"], "Hurt": ["Hit_Chest"], "Die": ["Death01"]}
HS_BOW = {"Idle": ["Bow_Aim_Neutral", "Idle_Loop"], "Walk": ["Walk_Loop"], "Run": ["Jog_Fwd_Loop"], "Attack": ["Bow_Shoot"],
          "Cast": ["Bow_Notch"], "Hurt": ["Hit_Chest"], "Die": ["Death01"]}
# The Ranger pack (composed): its Sword_Light_A strikes facing one way, no spin.
HS_KNIFE = {**HS_SWORD, "Attack": ["Sword_Light_A", "Sword_Regular_A"], "Cast": ["Sword_Attack_Standing", "Sword_Heavy_A"]}
# Unarmed figures that cast by gesture (medic throws, the Ranger's bare body reaches out).
HS_THROW = {"Idle": ["Idle_Loop"], "Walk": ["Walk_Loop"], "Run": ["Jog_Fwd_Loop"], "Attack": ["OverhandThrow"],
            "Cast": ["Flashlight_Idle_Loop", "OverhandThrow"], "Hurt": ["Hit_Chest"], "Die": ["Death01"]}
HS_BARE = {"Idle": ["Idle_Loop"], "Walk": ["Walk_Loop"], "Run": ["Jog_Fwd_Loop"], "Attack": ["Interact"],
           "Cast": ["Drink", "Interact"], "Hurt": ["Hit_Chest"], "Die": ["Death01"]}
HS_O = "Herosmith Orcs & Goblins sprites/"
HS_K = "Herosmith Knights sprites/"
HS_S = "Herosmith Survivors sprites/"
HS_Z = "Herosmith Zombies sprites/"
# Zombie pack 2 sheets; its crawlers move on hands and knees.
Z2 = {"Idle": ["Idle 1"], "Walk": ["Walk"], "Run": ["Run"], "Attack": ["Attack 1"], "AttackRun": ["Attack Run 1"],
      "Cast": ["Attack 2"], "Hurt": ["TakeDamage"], "Die": ["Die"]}
Z2_CRAWL = {**Z2, "Idle": ["Crawl"], "Walk": ["Crawl"], "Run": ["Crawl"], "Attack": ["Crouch bite"], "AttackRun": ["Crawl"]}
# The fantasy dungeon pack's sheets.
FD = {"Idle": ["Idle"], "Walk": ["Walk"], "Run": ["Run"], "Attack": ["Attack1"], "AttackRun": ["AttackRun"],
      "Cast": ["Attack2"], "Hurt": ["TakeDamage"], "Die": ["Die"]}
# CharacterPack2 heroes: swordsmen strike with Attack1 or Melee, the ninja throws (QuickShot).
CP2 = {"Idle": ["Idle"], "Walk": ["Walk"], "Run": ["Run"], "Attack": ["Attack1", "Melee"], "AttackRun": ["AttackRun", "MeleeRun"],
       "Cast": ["CastSpell", "Special1"], "Hurt": ["TakeDamage"], "Die": ["Die"]}
HERO = {"Idle": ["Idle_Loop"], "Walk": ["Walk_Fwd_Loop"], "Run": ["Jog_Fwd_Loop"], "Hurt": ["Hit_Chest"], "Die": ["Death01"]}

# Every skin: where its art is, and how tall it stands, in tiles, facing the viewer at rest.
# Each pack draws its figures at a different size in its cells, so the script measures the
# figure and sizes it to this height: a Knight and an orc look the same scale whatever the pack.
#   kind "sheet":  a folder of grid sheets, rows E, SE, S, SW, W, NW, N, NE (SmallScaleInt)
#   kind "frames": a folder of clips, each a folder per facing of single frames (HD Enemy pack)
#   kind "hero":   HeroSmith exports: <prefix>_<Clip>.png + .json, rows S, SW, W, NW, N, NE, E, SE
CHARS = [
    # Player classes, in class order: Priest, Knight, Wizard, Archer.
    dict(id="class-priest", zip="cp1", kind="sheet", src="2D Character pack 1/Spritesheets/Shadowless/4Paladin", suffix="_Shadowless",
         clips={**SSI_CHAR, "Attack": ["Melee"], "AttackRun": ["MeleeRun"], "Cast": ["CastSpell"]}, tall=1.6),
    dict(id="class-knight", zip="2classes", kind="hero", src="Knight/Knight_Isometric_",
         clips={**HERO, "Attack": ["Sword_Regular_A"], "Cast": ["Shield_OneShot"]}, tall=1.6),
    dict(id="class-wizard", zip="cp1", kind="sheet", src="2D Character pack 1/Spritesheets/Shadowless/3Wizard", suffix="_Shadowless",
         clips={**SSI_CHAR, "Attack": ["QuickShot"], "AttackRun": ["AttackRun"], "Cast": ["CastSpell"]}, tall=1.6),
    dict(id="class-archer", zip="2classes", kind="hero", src="Archer/Yeoman_Isometric_",
         clips={**HERO, "Attack": ["Bow_RapidShoot_Loop"], "Cast": ["Bow_Shoot"]}, tall=1.6),
    # The Soldier takes the Wizard's class slot (class id 2). Its upper/lower split for
    # shooting on the run is made from the layer images by tools/make_split.py.
    dict(id="class-soldier", zip="soldier", kind="hero", src="Soldier_Isometric_",
         clips={"Idle": ["Rifle_Idle_Loop"], "Walk": ["Rifle_Walk_Loop"], "Run": ["Rifle_Run_Loop"], "Attack": ["Rifle_Shoot"],
                "Cast": ["Rifle_Pump"], "Hurt": ["Rifle_Hit"], "Die": ["Rifle_Death"]}, tall=1.6),
    # Realm tier 1: beasts.
    dict(id="grey-wolf", zip="animals", kind="sheet", src="2D Animals mega Pack 1/Spritesheets/Shadowless/Grey Wolf", suffix="_Shadowless", clips=SIMPLE, tall=1.1),
    dict(id="hyena", zip="animals", kind="sheet", src="2D Animals mega Pack 1/Spritesheets/Shadowless/Hayena", suffix="_Shadowless",
         clips={"Idle": ["Hyena idle"], "Walk": ["Hyena Fast walk"], "Run": ["Hyena run"], "Attack": ["Hyena Attacking"],
                "Cast": ["Hyena Jump attack"], "Hurt": ["Hyena TakeDamage"], "Die": ["Hyena Die"]}, tall=1.1),
    # Tier 2: goblins.
    dict(id="goblin-scout", zip="orcs", kind="sheet", src="2D Orcs and Goblins - TopDown - V1.0/Combined/Goblin 01", clips=TOPDOWN, tall=1.3),
    dict(id="goblin-lancer", zip="orcs", kind="sheet", src="2D Orcs and Goblins - TopDown - V1.0/Combined/Goblin 05", clips=TOPDOWN, tall=1.3),
    # Tier 3: orcs.
    dict(id="orc-warrior", zip="orcs", kind="sheet", src="2D Orcs and Goblins - TopDown - V1.0/Combined/Orc 01", clips=TOPDOWN, tall=1.7),
    dict(id="orc-berserker", zip="orcs", kind="sheet", src="2D Orcs and Goblins - TopDown - V1.0/Combined/Orc 06", clips=TOPDOWN, tall=1.7),
    # Tier 4: renegades.
    dict(id="renegade-soldier", zip="hdenemy", kind="frames", src="2D HD Enemy pack 1/3Footsoldier", clips=SIMPLE, tall=1.6),
    dict(id="renegade-caster", zip="hdenemy", kind="frames", src="2D HD Enemy pack 1/10Caster", clips=SIMPLE, tall=1.6),
    # Tier 5: demons.
    dict(id="demon-spawn", zip="demons", kind="sheet", src="Combined/Demon Spawn 3", clips=TOPDOWN, tall=1.7),
    dict(id="hellbeast", zip="demons", kind="sheet", src="Combined/Demon Beast 1", clips=TOPDOWN, tall=2.0),
    # Lair and dungeon bosses.
    dict(id="old-grizzly", zip="animals", kind="sheet", src="2D Animals mega Pack 1/Spritesheets/Shadowless/Grizzly", suffix="_Shadowless", clips=SIMPLE, tall=2.8),
    dict(id="orc-warlord", zip="orcs", kind="sheet", src="2D Orcs and Goblins - TopDown - V1.0/Combined/Orc 12", clips=TOPDOWN, tall=3.0),
    dict(id="renegade-commander", zip="hdenemy", kind="frames", src="2D HD Enemy pack 1/9Commander", clips=SIMPLE, tall=2.8),
    dict(id="demon-lord", zip="demons", kind="sheet", src="Combined/Demon Elite 2", clips=TOPDOWN, tall=3.2),
    # In the pack for the editor, not spawned yet.
    dict(id="imp", zip="demons", kind="sheet", src="Combined/Imp 1", clips=TOPDOWN, tall=1.2),
    # The Broken Vow, Vaela the Heartrender's own dungeon (2026-12-14, from Austin's 2d-art repo).
    dict(id="oathsworn-knight", zip="demons2", kind="sheet", src="Demons/Demon Elite 5", clips=TOPDOWN, tall=2.7),
    dict(id="heart-fiend", zip="demons2", kind="sheet", src="Demons/Demon Beast 2", clips=TOPDOWN, tall=1.9),
    dict(id="banner-imp", zip="demons2", kind="sheet", src="Demons/Imp 3", clips=TOPDOWN, tall=1.25),
    dict(id="crimson-votary", zip="demons2", kind="sheet", src="Demons/Demon Spawn 5", clips=TOPDOWN, tall=1.7),
    dict(id="kindled-imp", zip="demons2", kind="sheet", src="Demons/Imp 5", clips=TOPDOWN, tall=1.2),
    # The Hollow Fields, the Hollow Harvester's own dungeon (2026-12-15, Austin's 2d-art repo:
    # "Herosmith Zombies sprites.zip" and "Herosmith Knights sprites.zip" as hs_zombies/hs_knights).
    dict(id="reaped-villager", zip="hs_zombies", kind="hero", src=HS_Z + "elder-1/elder-1_iso_", clips=HS_SHAMBLER, tall=1.55),
    dict(id="hollow-priest", zip="hs_zombies", kind="hero", src=HS_Z + "priest/priest_iso_", clips=HS_SHAMBLER, tall=1.6),
    dict(id="sown-dead", zip="hs_zombies", kind="hero", src=HS_Z + "sleeper/sleeper_iso_", clips=HS_CRAWLER, tall=1.5),
    dict(id="harvest-yeoman", zip="hs_knights", kind="hero", src=HS_K + "yeoman/yeoman_iso_", clips=HS_BOW, tall=1.6),
    dict(id="thresh-reeve", zip="hs_knights", kind="hero", src=HS_K + "gate-warden/gate-warden_iso_", clips=HS_TWOHAND, tall=2.4),
    # Deadman's Crossing (danger 14, 2026-12-15): the duel at noon, from unused Herosmith art.
    dict(id="deadman-outlaw", zip="hs_survivors", kind="hero", src=HS_S + "drifter/drifter_iso_", clips=HS_RIFLE, tall=1.6),
    dict(id="dead-gunslinger", zip="hs_zombies", kind="hero", src=HS_Z + "bouncer/bouncer_iso_", clips=HS_SHAMBLER, tall=1.65),
    dict(id="bounty-hunter", zip="hs_survivors", kind="hero", src=HS_S + "hunter/hunter_iso_", clips=HS_RIFLE, tall=1.6),
    dict(id="spectral-deputy", zip="hs_survivors", kind="hero", src=HS_S + "farmer/farmer_iso_", clips=HS_RIFLE, tall=1.6),
    dict(id="the-hangman", zip="hs_knights", kind="hero", src=HS_K + "free-lance/free-lance_iso_", clips=HS_SWORD, tall=2.3),
    dict(id="marshal-graves", zip="hs_survivors", kind="hero", src=HS_S + "marksman/marksman_iso_", clips=HS_RIFLE, tall=2.5),
    # Blacksite (danger 15, 2026-12-15): the war machine nobody turned off.
    dict(id="blacksite-operative", zip="hs_survivors", kind="hero", src=HS_S + "soldier/soldier_iso_", clips=HS_RIFLE, tall=1.6),
    dict(id="blacksite-suppressor", zip="hs_survivors", kind="hero", src=HS_S + "prepper/prepper_iso_", clips=HS_RIFLE, tall=1.7),
    dict(id="demolition-unit", zip="hs_survivors", kind="hero", src=HS_S + "scavenger/scavenger_iso_", clips=HS_THROW, tall=1.6),
    dict(id="project-cerberus", zip="demons2", kind="sheet", src="Demons/Demon Beast 3", clips=TOPDOWN, tall=2.4),
    dict(id="director-zero", zip="hs_survivors", kind="hero", src=HS_S + "office-worker/office-worker_iso_", clips=HS_TWOHAND, tall=2.4),
    # Broken Hour (danger 16, 2026-12-15): a town stopped mid-tick, and those who keep it so.
    dict(id="temporal-echo", zip="hs_knights", kind="hero", src=HS_K + "knight-errant/knight-errant_iso_", clips=HS_SWORD, tall=1.7),
    dict(id="the-second-hand", zip="hs_knights", kind="hero", src=HS_K + "seraph-guard/seraph-guard_iso_", clips=HS_SWORD, tall=2.3),
    dict(id="the-timekeeper", zip="hs_knights", kind="hero", src=HS_K + "white-knight/white-knight_iso_", clips=HS_SWORD, tall=2.5),
    # Hollow Prison (danger 17, 2026-12-15): what was locked away, and its keepers.
    dict(id="bound-horror", zip="demons2", kind="sheet", src="Demons/Demon Beast 4", clips=TOPDOWN, tall=2.1),
    dict(id="chain-warden", zip="demons2", kind="sheet", src="Demons/Demon Elite 6", clips=TOPDOWN, tall=2.1),
    dict(id="prison-construct", zip="demons2", kind="sheet", src="Demons/Demon Elite 1", clips=TOPDOWN, tall=2.3),
    dict(id="escaped-entity", zip="demons2", kind="sheet", src="Demons/Demon Elite 3", clips=TOPDOWN, tall=1.9),
    dict(id="the-jailer", zip="demons2", kind="sheet", src="Demons/Demon Elite 4", clips=TOPDOWN, tall=2.6),
    dict(id="the-gatekeeper", zip="demons2", kind="sheet", src="Demons/Demon Beast 5", clips=TOPDOWN, tall=3.0),
    # Reflection (danger 18, 2026-12-15): the copies that came out wrong, drawn in a glassy tint
    # ("tint" is the skin layer's colour; pale blues for the copies, violet for the Doppelganger).
    dict(id="false-knight", zip="hs_knights", kind="hero", src=HS_K + "knight-commander/knight-commander_iso_", clips=HS_SWORD, tall=1.8, tint="#C8DCFF"),
    dict(id="mirror-mage", zip="demons2", kind="sheet", src="Demons/Demon Spawn 8", clips={**TOPDOWN, "Idle": ["Idle 1", "Idle"], "AttackRun": ["Attack Run", "Run Attack"]}, tall=1.8, tint="#D0E4FF"),
    dict(id="hollow-copy", zip="hs_survivors", kind="hero", src=HS_S + "archer/archer_iso_", clips=HS_BOW, tall=1.6, tint="#A8B8D8"),
    dict(id="fractured-beast", zip="animals", kind="frames", src="2D Animals mega Pack 1/Individual sprites/Jak", clips=SIMPLE, tall=1.7, tint="#B8D0F0"),
    dict(id="the-doppelganger", zip="hs_knights", kind="hero", src=HS_K + "banneret/banneret_iso_", clips=HS_SWORD, tall=2.4, tint="#9890D0"),
    dict(id="the-false-one", zip="demons2", kind="sheet", src="Demons/Demon Spawn 13", clips=TOPDOWN, tall=3.0, tint="#E8F0FF"),
    # Uncreation (danger 19, 2026-12-15): a world being erased to make room, in the Abyss's
    # violets; the Erased Soul is drawn almost white, as if half rubbed out.
    dict(id="nullborn", zip="demons2", kind="sheet", src="Demons/Demon Spawn 7", clips={**TOPDOWN, "Idle": ["Idle 16", "Idle"]}, tall=1.8, tint="#9C88D0"),
    dict(id="erased-soul", zip="demons2", kind="sheet", src="Demons/Imp 6", clips=TOPDOWN, tall=1.5, tint="#E4E0F0"),
    dict(id="void-stalker", zip="demons2", kind="sheet", src="Demons/Demon Spawn 9", clips=TOPDOWN, tall=1.8, tint="#8070B8"),
    dict(id="reality-fragment", zip="demons2", kind="sheet", src="Demons/Demon Spawn 6", clips={**TOPDOWN, "Idle": ["Idle 12", "Idle"]}, tall=1.6, tint="#B8A8F0"),
    dict(id="the-oblivion-herald", zip="demons2", kind="sheet", src="Demons/Demon Spawn 11", clips={**TOPDOWN, "Idle": ["Idle 1", "Idle"], "AttackRun": ["Attack Run", "Run Attack"]}, tall=2.4, tint="#C8B8F0"),
    dict(id="the-unmaker", zip="demons2", kind="sheet", src="Demons/Demon Spawn 4", clips=TOPDOWN, tall=3.0, tint="#B0A0E8"),
    # Forgotten Hamlet (danger 1, 2026-12-15): an abandoned village whose people stayed on, hollow.
    dict(id="hollow-peasant", zip="fantasy", kind="sheet", src="2D Fantasy Dungeon/Characters/NPCs/NPC2", clips=FD, tall=1.6, tint="#C8C0B0"),
    dict(id="lost-militia", zip="fantasy", kind="sheet", src="2D Fantasy Dungeon/Characters/Enemies/Enemy 3", clips=FD, tall=1.65),
    dict(id="grave-hound", zip="hdenemy", kind="frames", src="2D HD Enemy pack 1/13Shepard", clips=SIMPLE, tall=1.2, tint="#9890A0"),
    dict(id="hollow-archer", zip="fantasy", kind="sheet", src="2D Fantasy Dungeon/Characters/NPCs/NPC3", clips=FD, tall=1.6, tint="#C0B8B0"),
    dict(id="the-constable", zip="fantasy", kind="sheet", src="2D Fantasy Dungeon/Characters/NPCs/NPC1", clips=FD, tall=2.1, tint="#C8C0B0"),
    dict(id="the-hollow-bailiff", zip="fantasy", kind="sheet", src="2D Fantasy Dungeon/Characters/Enemies/Enemy 1", clips=FD, tall=2.6),
    # Witchmire (danger 6): the coven's drowned, from zombie pack 2's swamp dead; the Mire Witch
    # is the fantasy pack's caster in a bog-green tint. No spider art exists in the packs: the Rot
    # Spider is a swamp body that crawls.
    dict(id="mire-witch", zip="fantasy", kind="sheet", src="2D Fantasy Dungeon/Characters/Enemies/Enemy 2", clips={**FD, "Attack": ["Attack2"], "Cast": ["Attack4"]}, tall=1.6, tint="#B8D8A0"),
    dict(id="hexling", zip="zombies2", kind="sheet", src="2D Zombie pack 2/Zombie Swamp 08", clips=Z2, tall=1.3),
    # Rot Spider -> Rot Crawler (Austin 2026-12-16: no spider art; pick something unused): the
    # pack's Decay 03 zombie on its crawl clips. The id stays rot-spider.
    dict(id="rot-spider", zip="zombies2", kind="sheet", src="2D Zombie pack 2/Zombie Decay 03", clips=Z2_CRAWL, tall=1.0),
    dict(id="bog-familiar", zip="zombies2", kind="sheet", src="2D Zombie pack 2/Zombie Swamp 04", clips=Z2, tall=1.3),
    dict(id="sister-rot", zip="zombies2", kind="sheet", src="2D Zombie pack 2/Zombie Swamp 06", clips=Z2, tall=2.2),
    dict(id="mother-malice", zip="zombies2", kind="sheet", src="2D Zombie pack 2/Zombie Swamp 07", clips=Z2, tall=2.8),
    # Bunker 17 (danger 7): the garrison in its hazard suits, still at its post (zombie pack 2's
    # soldiers); the mine drone of the small drones.
    dict(id="bunker-rifleman", zip="zombies2", kind="sheet", src="2D Zombie pack 2/Zombie Soldier 01", clips=Z2, tall=1.65),
    dict(id="bunker-grenadier", zip="zombies2", kind="sheet", src="2D Zombie pack 2/Zombie Soldier 04", clips=Z2, tall=1.65),
    dict(id="heavy-infantry", zip="zombies2", kind="sheet", src="2D Zombie pack 2/Zombie Soldier 03", clips=Z2, tall=1.9),
    dict(id="captain-mercer", zip="zombies2", kind="sheet", src="2D Zombie pack 2/Zombie Soldier 05", clips=Z2, tall=2.2),
    dict(id="commander-voss", zip="zombies2", kind="sheet", src="2D Zombie pack 2/Zombie Soldier 02", clips=Z2, tall=2.6, tint="#E0C890"),
    # Crimson Monastery (danger 8): CharacterPack2's swordsmen and spearman; Lord Akatsume is
    # Krotos in a crimson tint.
    dict(id="fallen-disciple", zip="cp2", kind="frames", src="CharacterPack2/7Sentinel", clips=CP2, tall=1.6, gain=2.2),
    dict(id="ronin", zip="cp2", kind="frames", src="CharacterPack2/9Broadsword", clips=CP2, tall=1.6, gain=2.0),
    dict(id="shadow-archer", zip="cp2", kind="frames", src="CharacterPack2/5Ninja", clips={**CP2, "Attack": ["QuickShot"]}, tall=1.6, gain=1.8),
    dict(id="temple-guardian", zip="cp2", kind="frames", src="CharacterPack2/1Spearman", clips=CP2, tall=1.7),
    dict(id="the-head-disciple", zip="cp2", kind="frames", src="CharacterPack2/2DayWalker", clips=CP2, tall=2.2, gain=2.2),
    dict(id="lord-akatsume", zip="cp2", kind="frames", src="CharacterPack2/4Krotos", clips=CP2, tall=2.7, tint="#F0B8B8"),
    dict(id="arcane-elemental", zip="hdenemy", kind="frames", src="2D HD Enemy pack 1/11Arcane elemental", clips=SIMPLE, tall=1.7),
    dict(id="bandit-shooter", zip="hdenemy", kind="frames", src="2D HD Enemy pack 1/2Shooter", clips=SIMPLE, tall=1.6),
    dict(id="the-bruiser", zip="hdenemy", kind="frames", src="2D HD Enemy pack 1/5Bruiser", clips=SIMPLE, tall=2.6),
    # New player classes (Herosmith Unlimited): fantasy and modern.
    dict(id="class-paladin", zip="hs_knights", kind="hero", src=HS_K + "sun-knight/sun-knight_iso_", clips=HS_SWORD, tall=1.6),
    dict(id="class-deathknight", zip="hs_knights", kind="hero", src=HS_K + "death-knight/death-knight_iso_", clips=HS_TWOHAND, tall=1.65),
    dict(id="class-arbalest", zip="hs_knights", kind="hero", src=HS_K + "arbalester/arbalester_iso_", clips=HS_RIFLE, tall=1.6),
    dict(id="class-gunslinger", zip="hs_survivors", kind="hero", src=HS_S + "sheriff/sheriff_iso_", clips=HS_PISTOL, tall=1.6),
    dict(id="class-riot", zip="hs_survivors", kind="hero", src=HS_S + "riot-cop/riot-cop_iso_", clips=HS_SWORD, tall=1.6),
    # The fourteen classes of 2026-12-13, in class order (Wizard .. Druid): Herosmith stand-ins
    # until Austin makes each one himself (he said any Herosmith character will do for now).
    # trim: keep only the first frames of a clip whose later frames spin the body round.
    dict(id="hero-wizard", zip="hs_knights", kind="hero", src=HS_K + "royal-guard/royal-guard_iso_", clips=HS_TWOHAND, tall=1.65),
    dict(id="hero-ninja", zip="hs_survivors", kind="hero", src=HS_S + "blade/blade_iso_", clips=HS_SWORD, tall=1.6, trim={"Attack": 2}),
    dict(id="hero-bard", zip="hs_knights", kind="hero", src=HS_K + "forester/forester_iso_", clips=HS_BOW, tall=1.6),
    dict(id="hero-rogue", zip="hs_ranger", kind="hero", src="ranger-rogue/ranger-rogue_iso_", clips=HS_KNIFE, tall=1.6),
    dict(id="hero-priest", zip="hs_survivors", kind="hero", src=HS_S + "medic/medic_iso_", clips=HS_THROW, tall=1.6),
    dict(id="hero-warrior", zip="hs_knights", kind="hero", src=HS_K + "champion/champion_iso_", clips=HS_TWOHAND, tall=1.7),
    dict(id="hero-assassin", zip="hs_ranger", kind="hero", src="ranger-assassin/ranger-assassin_iso_", clips=HS_KNIFE, tall=1.6),
    dict(id="hero-necromancer", zip="hs_ranger", kind="hero", src="ranger-necromancer/ranger-necromancer_iso_", clips=HS_TWOHAND, tall=1.6),
    dict(id="hero-mage", zip="hs_knights", kind="hero", src=HS_K + "castellan/castellan_iso_", clips=HS_TWOHAND, tall=1.65),
    dict(id="hero-witch", zip="hs_survivors", kind="hero", src=HS_S + "skater/skater_iso_", clips=HS_TWOHAND, tall=1.55),
    dict(id="hero-sorcerer", zip="hs_knights", kind="hero", src=HS_K + "herald/herald_iso_", clips=HS_CASTER, tall=1.6),
    dict(id="hero-summoner", zip="hs_knights", kind="hero", src=HS_K + "squire/squire_iso_", clips=HS_CASTER, tall=1.55),
    dict(id="hero-samurai", zip="hs_knights", kind="hero", src=HS_K + "blademaster/blademaster_iso_", clips=HS_SWORD, tall=1.65, trim={"Attack": 2}),
    dict(id="hero-druid", zip="hs_ranger", kind="hero", src="ranger-druid/ranger-druid_iso_", clips=HS_BARE, tall=1.6),
    # The undead, for the modern-ruin rings (Herosmith Zombies).
    dict(id="zombie-shambler", zip="hs_zombies", kind="hero", src=HS_Z + "neighbour/neighbour_iso_", clips=HS_SHAMBLER, tall=1.55),
    dict(id="zombie-nurse", zip="hs_zombies", kind="hero", src=HS_Z + "nurse/nurse_iso_", clips=HS_RUNNER, tall=1.55),
    dict(id="zombie-officer", zip="hs_zombies", kind="hero", src=HS_Z + "patrol-officer/patrol-officer_iso_", clips=HS_RUNNER, tall=1.6),
    dict(id="zombie-jogger", zip="hs_zombies", kind="hero", src=HS_Z + "jogger/jogger_iso_", clips=HS_RUNNER, tall=1.55),
    dict(id="zombie-hazmat", zip="hs_zombies", kind="hero", src=HS_Z + "hazmat-worker/hazmat-worker_iso_", clips=HS_SHAMBLER, tall=1.6),
    dict(id="zombie-bloater", zip="hs_zombies", kind="hero", src=HS_Z + "bloater/bloater_iso_", clips=HS_SHAMBLER, tall=1.8),
    dict(id="zombie-clown", zip="hs_zombies", kind="hero", src=HS_Z + "clown/clown_iso_", clips=HS_SHAMBLER, tall=1.55),
    dict(id="zombie-butcher", zip="hs_zombies", kind="hero", src=HS_Z + "butcher/butcher_iso_", clips=HS_SHAMBLER, tall=1.8),
    dict(id="zombie-brute", zip="hs_zombies", kind="hero", src=HS_Z + "prison-brute/prison-brute_iso_", clips=HS_SHAMBLER, tall=2.0),
    dict(id="zombie-hulk", zip="hs_zombies", kind="hero", src=HS_Z + "construction-hulk/construction-hulk_iso_", clips=HS_SHAMBLER, tall=2.1),
    # The outer danger rings, 6-10: the dead walk, and the renegades' elite.
    dict(id="zombie-soldier", zip="zombies", kind="sheet", src="Spritesheets/Shadowless/ZombieSoldier1", suffix="_Shadowless", clips=SIMPLE, tall=1.6),
    dict(id="renegade-hammer", zip="hdenemy", kind="frames", src="2D HD Enemy pack 1/1Hammer", clips=SIMPLE, tall=1.7),
    dict(id="renegade-assassin", zip="hdenemy", kind="frames", src="2D HD Enemy pack 1/4Assassin", clips=SIMPLE, tall=1.6),
    dict(id="renegade-crusader", zip="hdenemy", kind="frames", src="2D HD Enemy pack 1/6Crusader", clips=SIMPLE, tall=1.7),
    dict(id="renegade-sniper", zip="hdenemy", kind="frames", src="2D HD Enemy pack 1/7Sniper", clips=SIMPLE, tall=1.6),
    # Their lair bosses: big, but not so big the art blurs.
    dict(id="zombie-general", zip="zombies", kind="sheet", src="Spritesheets/Shadowless/ZombieGeneral1", suffix="_Shadowless", clips=SIMPLE, tall=2.3),
    dict(id="iron-warden", zip="hdenemy", kind="frames", src="2D HD Enemy pack 1/12Guard", clips=SIMPLE, tall=2.3),
]

# Biomes and the Abyss (2026-12-10): beasts of the wilds, snow and sand; goblin and orc
# warbands; dark knights for the cursed lands, the hellscape and the Abyssal Throne.
AN = "2D Animals mega Pack 1/Spritesheets/Shadowless/"
CHARS += [
    dict(id="beast-boar", zip="animals", kind="sheet", src=AN + "Boar", suffix="_Shadowless", clips=SIMPLE, tall=1.1),
    dict(id="beast-brown-bear", zip="animals", kind="sheet", src=AN + "Brown Bear", suffix="_Shadowless", clips=SIMPLE, tall=1.5),
    dict(id="dire-wolf", zip="animals", kind="sheet", src=AN + "ELITE Wolf", suffix="_Shadowless", clips=SIMPLE, tall=1.3),
    dict(id="war-rhino", zip="animals", kind="sheet", src=AN + "Rhino", suffix="_Shadowless", clips=SIMPLE, tall=1.6),
    dict(id="dune-lion", zip="animals", kind="sheet", src=AN + "Lion", suffix="_Shadowless", clips=SIMPLE, tall=1.3),
    dict(id="oasis-croc", zip="animals", kind="sheet", src=AN + "Crocodile", suffix="_Shadowless", clips=SIMPLE, tall=0.9),
    dict(id="frost-bear", zip="animals", kind="sheet", src=AN + "Polar Bear", suffix="_Shadowless", clips=SIMPLE, tall=1.6),
    dict(id="frost-hound", zip="animals", kind="sheet", src=AN + "Husky", suffix="_Shadowless", clips=SIMPLE, tall=1.1),
    dict(id="tuskfrost", zip="animals", kind="sheet", src=AN + "Mammoth", suffix="_Shadowless", clips=SIMPLE, tall=3.0),
    dict(id="goblin-archer", zip="hs_orcs", kind="hero", src=HS_O + "goblin-archer/goblin-archer_iso_", clips=HS_BOW, tall=1.3),
    dict(id="goblin-shaman", zip="hs_orcs", kind="hero", src=HS_O + "goblin-shaman/goblin-shaman_iso_", clips=HS_CASTER, tall=1.3),
    dict(id="hobgoblin", zip="hs_orcs", kind="hero", src=HS_O + "hobgoblin/hobgoblin_iso_", clips=HS_SWORD, tall=1.75),
    dict(id="goblin-king", zip="hs_orcs", kind="hero", src=HS_O + "goblin-king/goblin-king_iso_", clips=HS_CASTER, tall=2.2),
    dict(id="orc-shaman", zip="hs_orcs", kind="hero", src=HS_O + "orc-shaman/orc-shaman_iso_", clips=HS_CASTER, tall=1.75),
    dict(id="orc-brute", zip="hs_orcs", kind="hero", src=HS_O + "orc-brute-2/orc-brute-2_iso_", clips=HS_TWOHAND, tall=1.95),
    dict(id="seraph-knight", zip="hs_knights", kind="hero", src=HS_K + "seraph-knight/seraph-knight_iso_", clips=HS_SWORD, tall=1.75),
    dict(id="grave-knight", zip="hs_knights", kind="hero", src=HS_K + "grave-knight/grave-knight_iso_", clips=HS_SWORD, tall=1.7),
    dict(id="black-knight", zip="hs_knights", kind="hero", src=HS_K + "black-knight/black-knight_iso_", clips=HS_TWOHAND, tall=1.75),
    dict(id="flame-knight", zip="hs_knights", kind="hero", src=HS_K + "flame-knight/flame-knight_iso_", clips=HS_TWOHAND, tall=1.75),
    dict(id="dragon-knight", zip="hs_knights", kind="hero", src=HS_K + "dragon-knight/dragon-knight_iso_", clips=HS_TWOHAND, tall=2.4),
    dict(id="winter-walker", zip="hs_zombies", kind="hero", src=HS_Z + "winter-walker/winter-walker_iso_", clips=HS_SHAMBLER, tall=1.6),
    dict(id="dust-raider", zip="hs_survivors", kind="hero", src=HS_S + "biker/biker_iso_", clips=HS_RIFLE, tall=1.6),
]

# Skeletons, a death lord, an ogre for the trolls, a golem and the northern and desert tribes.
SS = "Spritesheets/Shadowless/"
SS_FIGHT = {"Idle": ["Idle"], "Walk": ["Walk"], "Run": ["Run"], "Attack": ["Attack1"], "AttackRun": ["AttackRun"],
            "Cast": ["CastSpell", "Attack2"], "Hurt": ["TakeDamage"], "Die": ["Die"]}
SS_SHOOT = {**SS_FIGHT, "Attack": ["QuickShot", "Attack1"]}
CHARS += [
    dict(id="skeleton-warrior", zip="undead", kind="sheet", src=SS + "6Warrior", suffix="_Shadowless", clips=SS_FIGHT, tall=1.6),
    dict(id="skeleton-archer", zip="undead", kind="sheet", src=SS + "5Archer", suffix="_Shadowless", clips=SS_SHOOT, tall=1.6),
    dict(id="skeleton-berserker", zip="undead", kind="sheet", src=SS + "4Berserker", suffix="_Shadowless", clips=SS_FIGHT, tall=1.65),
    dict(id="skeleton-mage", zip="undead", kind="sheet", src=SS + "9Wizard", suffix="_Shadowless", clips=SS_FIGHT, tall=1.6),
    dict(id="bone-brute", zip="undead", kind="sheet", src=SS + "1Brute", suffix="_Shadowless", clips=SS_FIGHT, tall=2.2),
    dict(id="death-lord", zip="undead", kind="sheet", src=SS + "2DeathLord", suffix="_Shadowless", clips=SS_FIGHT, tall=2.7),
    dict(id="dread-knight", zip="undead", kind="sheet", src=SS + "3DarkKnight", suffix="_Shadowless", clips=SS_FIGHT, tall=1.7),
    dict(id="shade-archer", zip="undead", kind="sheet", src=SS + "7DarkArcher", suffix="_Shadowless", clips=SS_SHOOT, tall=1.6),
    dict(id="necromancer", zip="undead", kind="sheet", src=SS + "8Necromancer", suffix="_Shadowless", clips=SS_FIGHT, tall=1.65),
    dict(id="ogre", zip="tribes", kind="sheet", src=SS + "1Ogre", suffix="_Shadowless", clips=SS_FIGHT, tall=2.3),
    dict(id="golem", zip="tribes", kind="sheet", src=SS + "2Golem", suffix="_Shadowless", clips=SS_FIGHT, tall=2.2),
    dict(id="sand-nomad", zip="tribes", kind="sheet", src=SS + "3Nomad", suffix="_Shadowless", clips=SS_FIGHT, tall=1.65),
    dict(id="tribal-berserker", zip="tribes", kind="sheet", src=SS + "4Berserker", suffix="_Shadowless", clips=SS_FIGHT, tall=1.7),
    dict(id="tribal-archer", zip="tribes", kind="sheet", src=SS + "5BarbArcher", suffix="_Shadowless", clips=SS_SHOOT, tall=1.6),
    dict(id="barbarian", zip="tribes", kind="sheet", src=SS + "6Barbarian", suffix="_Shadowless", clips=SS_FIGHT, tall=1.75),
    dict(id="bowman", zip="tribes", kind="sheet", src=SS + "7BowMan", suffix="_Shadowless", clips=SS_SHOOT, tall=1.6),
    dict(id="witchdoctor", zip="tribes", kind="sheet", src=SS + "8Witchdoctor", suffix="_Shadowless", clips=SS_FIGHT, tall=1.6),
    dict(id="tribal-shaman", zip="tribes", kind="sheet", src=SS + "9Shaman", suffix="_Shadowless", clips=SS_FIGHT, tall=1.6),
]

# Projectiles: (output name, zip, folder of frames). Art points right.
FX = [
    # (name, zip, folder, first frame, last frame, anchor). Frames first..last loop while it
    # flies. Anchor "head": the shot's position is the front of a streak; "center": its middle.
    ("HolySpell", "fx_ssi1", "Projectiles Character Pack 1/Spell Sprites/HolySpell", 4, 10, "head"),
    ("LightArcSpell", "fx_ssi1", "Projectiles Character Pack 1/Spell Sprites/LightArcSpell", 5, 12, "head"),
    ("FireSpell", "fx_hd1", "Projectiles - 2D HD Character pack 1/Spells/FireSpell", 4, 14, "head"),
    ("Arrow", "fx_barb", "Arrows/Arrow", 3, 14, "head"),
    ("FireArrow", "fx_barb", "Arrows/FireArrow", 3, 14, "head"),
    ("SwordAoE", "fx_barb", "AoE/SwordAoE", 3, 9, "center"),
    ("DeathSpell", "fx_ssi1", "Projectiles Character Pack 1/Spell Sprites/DeathSpell", 2, 12, "center"),
    ("MagicArrow", "fx_ssi1", "Projectiles Character Pack 1/Arrow Sprites/MagicArrow", 3, 14, "head"),
    ("PoisonSpell", "fx_barb", "Spells/PoisonSpell", 4, 14, "head"),
    ("DeathBolt", "fx_hd1", "Projectiles - 2D HD Character pack 1/Spells/DeathSpell", 4, 14, "head"),
    ("Fireball", "fx_barb", "Spells/FireSpell", 3, 11, "head"),
    ("IceSpell", "fx_barb", "Spells/IceSpell", 3, 14, "head"),
    ("MeleeAoe", "fx_ssi1", "Projectiles Character Pack 1/AoE Sprites/MeleeAoe", 8, 12, "center"),
    ("SphereAoe", "fx_ssi1", "Projectiles Character Pack 1/AoE Sprites/SphereAoe", 9, 12, "center"),
    ("SunAoE", "fx_hd1", "Projectiles - 2D HD Character pack 1/AoE/FireAoE", 5, 9, "center"),
    ("SmallFire", "fx_ssi1", "Projectiles Character Pack 1/Spell Sprites/FireSpell", 3, 14, "head"),
    ("ClawArc", "fx_hd1", "Projectiles - 2D HD Character pack 1/AoE/SwordAoE", 3, 10, "center"),
    ("NatureSpell", "fx_ssi2", "Projectiles Character Pack 2/Spells/NatureSpell", 3, 14, "head"),
    ("PoisonAoE", "fx_barb", "AoE/PoisonAoE", 4, 8, "center"),
    ("ArcSpell", "fx_barb", "Spells/ArcSpell", 3, 14, "head"),
]
FX_MAX = 160  # longest side of a projectile frame, in pixels, after cropping

# Ground: for each tile kind (in the order of TILE_NAMES in crates/shared/src/terrain.rs),
# four variants, each a list of tileset tiles laid on top of each other, and a colour pass.
# Tiles are the "_S" views from Environment/; only their flat top is used.
G = "Fantasy tileset - 2D Isometric/Environment/Ground "
GROUND = [
    ("Ocean", [["water"]] * 4, "ocean"),
    ("Shallows", [["water"]] * 4, "shallow"),
    ("Sand", [["A1"], ["A1", "E14"], ["A1", "E12"], ["A1", "E15"]], "sand"),
    ("Grassland", [["A2"], ["A2", "A8"], ["A2", "A9"], ["A2", "A7"]], None),
    ("Forest", [["A2", "A18", "A10"], ["A2", "A18", "A11"], ["A2", "A18", "A12"], ["A2", "A18", "A11", "A12"]], None),
    ("Swamp", [["A2", "A18", "A10"], ["A2", "A18", "A11"], ["A2", "A18", "A12"], ["A2", "A18", "A11", "A12"]], "swamp"),
    ("Snowfield", [["A1"], ["A1", "E10"], ["A1", "E13"], ["A1", "E11"]], "snow"),
    ("Stone", [["D2"], ["D3"], ["D2", "E10"], ["D3", "E13"]], None),
    ("Lobby", [["H1"], ["H4"], ["H1"], ["H4"]], None),
    ("Landing glade", [["A2", "J8"], ["A2", "A6"], ["A2", "J7"], ["A2"]], "glade"),
    ("Rock", [["D2"], ["D3"], ["D2"], ["D3"]], "wall"),
    ("Dungeon floor", [["A1", "E1"], ["A1", "E4"], ["A1", "E7"], ["A1", "B1"]], "floor"),
]
TEX = 64

DIRS_E_FIRST = ["E", "SE", "S", "SW", "W", "NW", "N", "NE"]


class Packs:
    def __init__(self, folder, overrides):
        self.paths = {k: overrides.get(k, os.path.join(folder, v)) for k, v in ZIPS.items()}
        self.open = {}

    def zip(self, name):
        if name not in self.open:
            path = self.paths[name]
            if not os.path.exists(path):
                sys.exit(f"missing pack '{name}': {path} (pass --zip {name}=PATH)")
            if os.path.isdir(path):
                names = {os.path.relpath(os.path.join(d, f), path).replace(os.sep, "/") for d, _, fs in os.walk(path) for f in fs}
                self.open[name] = (path, names)
            else:
                z = zipfile.ZipFile(path)
                self.open[name] = (z, set(z.namelist()))
        return self.open[name]

    def read(self, name, member):
        z, _ = self.zip(name)
        if isinstance(z, str):
            with open(os.path.join(z, member), "rb") as f:
                return f.read()
        return z.read(member)

    def image(self, name, member):
        return Image.open(io.BytesIO(self.read(name, member))).convert("RGBA")

    def text(self, name, member):
        return self.read(name, member).decode("utf-8")

    def names(self, name):
        return self.zip(name)[1]


def pick(available, wanted):
    for w in wanted:
        if w in available:
            return w
    return None


def load_clip(packs, ch, src_clip):
    """One clip as frames[dir][frame] (Images, all one cell size), dirs in the source's order."""
    z, kind = ch["zip"], ch["kind"]
    if kind == "sheet":
        sheet = packs.image(z, f"{ch['src']}/{src_clip}{ch.get('suffix', '')}.png")
        cell = sheet.height // 8
        n = sheet.width // cell
        return [[sheet.crop((f * cell, d * cell, (f + 1) * cell, (d + 1) * cell)) for f in range(n)] for d in range(8)]
    if kind == "frames":
        names = packs.names(z)
        out = []
        for d in DIRS_E_FIRST:
            pre = f"{ch['src']}/{src_clip}/{d}/"
            files = sorted(n for n in names if n.startswith(pre) and n.endswith(".png"))
            out.append([packs.image(z, f) for f in files])
        n = min(len(r) for r in out)
        return [r[:n] for r in out]
    if kind == "hero":
        sheet = packs.image(z, f"{ch['src']}{src_clip}.png")
        meta = json.loads(packs.text(z, f"{ch['src']}{src_clip}.json"))
        n = int(meta["clips"][src_clip]["frames"]) if src_clip in meta.get("clips", {}) else sheet.width // 128
        cell = sheet.height // 8
        return [[sheet.crop((f * cell, d * cell, (f + 1) * cell, (d + 1) * cell)) for f in range(n)] for d in range(8)]
    raise ValueError(kind)


def available_clips(packs, ch):
    names = packs.names(ch["zip"])
    if ch["kind"] == "sheet":
        pre, suf = ch["src"] + "/", ch.get("suffix", "") + ".png"
        return {n[len(pre):-len(suf)] for n in names if n.startswith(pre) and n.endswith(suf) and "/" not in n[len(pre):]}
    if ch["kind"] == "frames":
        pre = ch["src"] + "/"
        return {n[len(pre):].split("/")[0] for n in names if n.startswith(pre) and n.count("/") > pre.count("/")}
    pre = ch["src"]
    return {n[len(pre):-4] for n in names if n.startswith(pre) and n.endswith(".png")}


# A figure's size is the square root of its solid area (a Knight standing 1.6 tiles tall has
# about 0.6 x 1.6 tiles of it): unlike its height, that compares a figure drawn from above with
# one drawn from the side.
MASS_PER_TALL = 0.6


def mass(frames):
    """Square root of the solid area of the idle clip, averaged over every facing."""
    areas = [(np.asarray(f)[:, :, 3] >= 160).sum() for row in frames for f in row[::3]]
    return float(np.sqrt(np.mean(areas)))


def feet(frames, south):
    """Where the feet are in a cell, and how tall the figure stands above them: from the idle
    clip facing the viewer (row `south`)."""
    cell = frames[0][0].width
    top, bottom = cell, 0
    for f in frames[south][:: max(1, len(frames[south]) // 5)]:
        a = np.asarray(f)[:, :, 3]
        rows = np.where((a >= 200).any(axis=1))[0]
        if len(rows):
            top, bottom = min(top, int(rows[0])), max(bottom, int(rows[-1]))
    foot = max(cell // 2, bottom - cell // 40)
    return (cell // 2, foot), max(1, foot - top)


def build_chars(packs, out_dir, only=None):
    rigs, skins = [], []
    for ch in CHARS:
        if only and ch["id"] not in only:
            continue
        have = available_clips(packs, ch)
        folder = f"chars/{ch['id']}"
        os.makedirs(os.path.join(out_dir, "sprites", folder), exist_ok=True)
        clips, anchor, cell, height = [], None, None, None
        south = 0 if ch["kind"] == "hero" else 2
        for name, wanted in ch["clips"].items():
            src = pick(have, wanted)
            if src is None:
                print(f"  {ch['id']}: no {name} clip (looked for {wanted})")
                continue
            frames = load_clip(packs, ch, src)
            keep = ch.get("trim", {}).get(name)
            if keep:
                frames = [row[:keep] for row in frames]
            cell = frames[0][0].width
            n = len(frames[0])
            sheet = Image.new("RGBA", (cell * n, cell * 8))
            for d in range(8):
                for f in range(n):
                    sheet.paste(frames[d][f], (f * cell, d * cell))
            # Some packs leave nearly invisible specks all over the cell (alpha under 8): they
            # make every frame as big as its cell for nothing. Clear them.
            px = np.array(sheet)
            px[px[:, :, 3] < 8] = 0
            sheet = Image.fromarray(px, "RGBA")
            sheet.save(os.path.join(out_dir, "sprites", folder, name + ".png"), optimize=True)
            if name == "Idle":
                anchor, height = feet(frames, south)
                size = mass(frames)
            clips.append({"name": name, "file": name + ".png", "frames": n, "fps": FPS[name], "loop": name in LOOPS})
        if cell is None:
            sys.exit(f"{ch['id']}: found none of its clips in {ch['src']}")
        hero = ch["kind"] == "hero"
        # How many sheet pixels make a tile, so the figure is the size of a `tall` Knight.
        # Height alone makes figures drawn from above too big, area alone makes slim ones too
        # big: take the middle of the two.
        tile_px = max(1, round(np.sqrt(size / (MASS_PER_TALL * ch["tall"]) * height / ch["tall"])))
        rigs.append({
            "id": ch["id"], "cell": [cell, cell], "anchor": list(anchor), "dirs": 8,
            "first_faces_deg": 90 if hero else 0, "clockwise": True, "tile_px": tile_px,
            # HeroSmith art is pixel art: resize it by whole pixels, never blur it.
            "smooth": cell >= 96 and not hero,
            "roles": {ROLE_OF[c["name"]]: c["name"] for c in clips},
            "clips": clips,
        })
        skins.append({"id": ch["id"], "rig": ch["id"], "scale": 1,
                      "layers": [{"folder": folder, "tint": ch.get("tint", "#FFFFFF"), "gain": ch.get("gain", 1)}]})
        print(f"  {ch['id']}: {len(clips)} clips, {cell}px cells, feet at {anchor}, {height}px tall, {tile_px}px a tile")
    if only:
        # Rebuild only these: keep every other rig and skin as it is, in its place.
        with open(os.path.join(out_dir, "skins.json")) as f:
            old = json.load(f)
        for key, new in (("rigs", rigs), ("skins", skins)):
            for item in new:
                at = next((i for i, o in enumerate(old[key]) if o["id"] == item["id"]), None)
                if at is None:
                    old[key].append(item)
                else:
                    old[key][at] = item
        rigs, skins = old["rigs"], old["skins"]
    with open(os.path.join(out_dir, "skins.json"), "w") as f:
        json.dump({"rigs": rigs, "skins": skins}, f, indent=2)
        f.write("\n")


def build_fx(packs, out_dir):
    os.makedirs(os.path.join(out_dir, "sprites", "fx"), exist_ok=True)
    report = {}
    for name, z, folder, first, last, anchor in FX:
        files = sorted(n for n in packs.names(z) if n.startswith(folder + "/") and n.endswith(".png") and n.count("/") == folder.count("/") + 1)
        frames = [packs.image(z, f) for f in files[first:last + 1]]
        boxes = [f.getbbox() for f in frames if f.getbbox()]
        size = frames[0].size
        frames = [f.resize(size) if f.size != size else f for f in frames]
        x0, y0 = min(b[0] for b in boxes), min(b[1] for b in boxes)
        x1, y1 = max(b[2] for b in boxes), max(b[3] for b in boxes)
        # Keep the crop centred vertically on the source's middle line, so the flight line stays put.
        mid = size[1] / 2
        half = max(mid - y0, y1 - mid)
        y0, y1 = int(max(0, mid - half)), int(min(size[1], mid + half + 0.5))
        crops = [f.crop((x0, y0, x1, y1)) for f in frames]
        w, h = crops[0].size
        k = min(1.0, FX_MAX / max(w, h))
        w2, h2 = max(1, round(w * k)), max(1, round(h * k))
        strip = Image.new("RGBA", (w2 * len(crops), h2))
        for i, c in enumerate(crops):
            strip.paste(c.resize((w2, h2), Image.LANCZOS), (i * w2, 0))
        strip.save(os.path.join(out_dir, "sprites", "fx", name + ".png"), optimize=True)
        ax = w2 / 2 if anchor == "center" else max(w2 / 2, w2 - h2 / 2)
        report[name] = {"file": f"fx/{name}.png", "frames": len(crops), "w": w2, "h": h2, "anchor": [round(ax), round(h2 / 2)]}
        print(f"  fx {name}: {len(crops)} frames of {w2} x {h2}")
    with open(os.path.join(out_dir, "sprites", "fx", "index.json"), "w") as f:
        json.dump(report, f, indent=1)
        f.write("\n")
    return report


def unproject_top(im, n=TEX):
    """The flat top of an isometric ground tile (a 128 x 64 diamond at y 176 in a 256 cell) as a square."""
    a = np.asarray(im).astype(np.float32)
    u = (np.arange(n) + 0.5) / n
    U, V = np.meshgrid(u, u)
    # Stay a little inside the diamond: its rim is an outline and the block's sides.
    k = 0.93
    x = 128 + (U - V) * 64 * k - 0.5
    y = 208 + (U + V - 1) * 32 * k - 0.5
    x0, y0 = np.floor(x).astype(int), np.floor(y).astype(int)
    fx, fy = (x - x0)[..., None], (y - y0)[..., None]
    H, W = a.shape[:2]
    g = lambda yy, xx: a[np.clip(yy, 0, H - 1), np.clip(xx, 0, W - 1)]
    out = g(y0, x0) * (1 - fx) * (1 - fy) + g(y0, x0 + 1) * fx * (1 - fy) + g(y0 + 1, x0) * (1 - fx) * fy + g(y0 + 1, x0 + 1) * fx * fy
    return out


def water(variant, deep):
    """There is no water ground in the tileset: paint one in its palette, with soft ripples."""
    rng = np.random.default_rng(17 + variant * 7 + deep)
    base = np.array([28, 74, 110] if deep else [56, 132, 150], np.float32)
    y, x = np.mgrid[0:TEX, 0:TEX].astype(np.float32)
    waves = np.sin((x * 2 + y) / TEX * np.pi * 4 + variant) * 0.5 + np.sin((x - y * 2) / TEX * np.pi * 2 + variant * 2) * 0.5
    noise = rng.normal(0, 1, (TEX, TEX))
    shade = waves * 7 + noise * 3
    crest = (waves > 0.85).astype(np.float32) * 26
    rgb = base[None, None, :] + (shade + crest)[..., None]
    return np.concatenate([rgb, np.full((TEX, TEX, 1), 255, np.float32)], axis=2)


def grade(rgba, how):
    """Recolour a texture: tileset dirt into sand, snow, mud and so on."""
    rgb = rgba[..., :3]
    lum = rgb @ np.array([0.299, 0.587, 0.114], np.float32)
    lum_n = (lum - lum.mean()) / max(1.0, lum.std())
    def ramp(color, spread):
        return np.array(color, np.float32)[None, None, :] + lum_n[..., None] * spread
    if how == "sand":
        rgb = ramp([214, 190, 128], 14)
    elif how == "snow":
        rgb = ramp([222, 232, 240], 9)
    elif how == "swamp":
        rgb = rgb * np.array([0.62, 0.72, 0.62], np.float32) + np.array([8, 14, 10], np.float32)
    elif how == "glade":
        rgb = rgb * 1.12 + np.array([6, 10, 0], np.float32)
    elif how == "wall":
        rgb = rgb * 0.42
    elif how == "floor":
        rgb = rgb * 0.78
    return np.concatenate([np.clip(rgb, 0, 255), rgba[..., 3:]], axis=2)


def build_ground(packs, out_dir):
    os.makedirs(os.path.join(out_dir, "tiles"), exist_ok=True)
    sheet = np.zeros((TEX * len(GROUND), TEX * 4, 4), np.float32)
    for k, (kind, variants, how) in enumerate(GROUND):
        for v, layers in enumerate(variants):
            if layers == ["water"]:
                tex = water(v, how == "ocean")
            else:
                tex = np.zeros((TEX, TEX, 4), np.float32)
                for t in layers:
                    top = unproject_top(packs.image("tiles", G + t + "_S.png"))
                    al = top[..., 3:] / 255.0
                    tex[..., :3] = tex[..., :3] * (1 - al) + top[..., :3] * al
                    tex[..., 3:] = np.maximum(tex[..., 3:], top[..., 3:])
                tex[..., 3] = 255
                if how:
                    tex = grade(tex, how)
            sheet[k * TEX:(k + 1) * TEX, v * TEX:(v + 1) * TEX] = tex
    Image.fromarray(np.clip(sheet, 0, 255).astype(np.uint8), "RGBA").save(os.path.join(out_dir, "tiles", "ground.png"), optimize=True)
    print(f"  ground: {len(GROUND)} kinds x 4 variants of {TEX} x {TEX}")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--packs", required=True, help="folder holding the pack zips")
    ap.add_argument("--zip", action="append", default=[], help="name=path for a zip kept elsewhere or renamed")
    ap.add_argument("--out", default=os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "content"))
    ap.add_argument("--only", choices=["chars", "fx", "ground"], help="build one part")
    ap.add_argument("--skin", action="append", default=[], help="rebuild only this character skin (repeatable); others are kept")
    a = ap.parse_args()
    overrides = dict(z.split("=", 1) for z in a.zip)
    packs = Packs(a.packs, overrides)
    if a.skin:
        print("characters: " + ", ".join(a.skin))
        build_chars(packs, a.out, set(a.skin))
        print("now run tools/make_split.py for these skins: a rebuilt skin loses its legs/torso split")
        return
    if a.only in (None, "chars"):
        print("characters")
        build_chars(packs, a.out)
    if a.only in (None, "fx"):
        print("projectiles")
        build_fx(packs, a.out)
    # The game paints its ground in code now (crates/draw/src/ground.rs); ground.png is only
    # built when asked for by name, for reference.
    if a.only == "ground":
        print("ground")
        build_ground(packs, a.out)


if __name__ == "__main__":
    main()
