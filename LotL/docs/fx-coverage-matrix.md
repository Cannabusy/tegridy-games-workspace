# Visual effects coverage matrix (S58, amendment P121-A section 8)

Generated from the code and content by `crates/client/src/fx_matrix.rs`
(`LOTL_FX_MATRIX=docs/fx-coverage-matrix.md cargo test --release -p lw-client fx_matrix`).
Each ability (the base and its three styles) lists only the stages that apply to it.
PLACEHOLDER: nothing fitting is drawn. PROCEDURAL: shapes drawn in code stand in for art
(a cast ring, impact sparks, a status pulse). Telegraphs (reach, blast and warning rings)
are geometric on purpose and are kept (amendment section 8).

Totals: 88 abilities, 86 PLACEHOLDER stage entries, 96 PROCEDURAL.

## Remaining placeholders, most common first

| Count | Stage: what is missing |
|---|---|
| 12 | cast: nothing drawn when cast |
| 10 | expiry: vanishes |
| 7 | activation: the step has no trail |
| 6 | destruction: vanishes when destroyed |
| 6 | status: Slowed on enemies: (not shown on the enemy) |
| 5 | status: Cursed on enemies: (not shown on the enemy) |
| 5 | status: Speedy on self: (not shown in the world) |
| 5 | status: Weak on enemies: (not shown on the enemy) |
| 4 | icon: no item icon |
| 4 | status: Exposed on enemies: (not shown on the enemy) |
| 3 | form: no form skin |
| 3 | status: Armor Broken on enemies: (not shown on the enemy) |
| 3 | status: Bleeding on enemies: (not shown on the enemy) |
| 3 | status: Paralyzed on enemies: (not shown on the enemy) |
| 2 | status: Invisible on self: (not shown in the world) |
| 2 | status: Poisoned on enemies: (not shown on the enemy) |
| 1 | status: Inspired on allies: (not shown in the world) |
| 1 | status: Speedy on allies: (not shown in the world) |
| 1 | status: Stasis on enemies: (not shown on the enemy) |
| 1 | status: Temporal Slow on enemies: (not shown on the enemy) |
| 1 | status: Time Locked on enemies: (not shown on the enemy) |
| 1 | status: Warded: (shield not shown) |

## Paladin

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Mend (base) | Relic | icon | Relic item icons |
|  |  | cast | holy-nova and heal effects |
|  |  | status | Damaging on allies: PROCEDURAL colour pulse ring |
| Valor (Valor) | Relic | icon | Relic item icons |
|  |  | persistent effect | valor-aura: dv-valor-aura.png (fitted over its reach, see-through) |
|  |  | telegraph | geometric (kept): reach ring beating outward |
|  |  | expiry | PLACEHOLDER: vanishes |
| Swiftness (Swiftness) | Relic | icon | Relic item icons |
|  |  | cast | holy-nova and heal effects |
|  |  | status | Speedy on allies: PLACEHOLDER (not shown in the world) |
| Warding (Warding) | Relic | icon | Relic item icons |
|  |  | cast | holy-nova and heal effects |
|  |  | persistent effect | warding-aura: dv-warding-aura.png (upright, 0.88 tiles) |
|  |  | telegraph | geometric (kept): reach ring beating outward |
|  |  | expiry | PLACEHOLDER: vanishes |

## Knight

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Shield Bash (base) | Shield | icon | Shield item icons |
|  |  | cast | holy-shield effect |
|  |  | projectile | shield-wave (fx/SwordAoE.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Stunned on enemies: PROCEDURAL stun stars |
| Bulwark (the Bulwark) | Shield | icon | Shield item icons |
|  |  | cast | holy-nova and heal effects |
|  |  | status | Warded: PLACEHOLDER (shield not shown) |
| Rally (Rallying) | Shield | icon | Shield item icons |
|  |  | cast | holy-shield effect |
|  |  | projectile | shield-wave (fx/SwordAoE.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Berserk on self: PROCEDURAL colour pulse ring |
| Sunder (Sundering) | Shield | icon | Shield item icons |
|  |  | cast | holy-shield effect |
|  |  | projectile | shield-wave (fx/SwordAoE.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Armor Broken on enemies: PLACEHOLDER (not shown on the enemy) |

## Soldier

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Frag Grenade (base) | Grenade | icon | Grenade item icons |
|  |  | thrown object | frag-grenade: dv-frag-grenade.png (upright, 0.68 tiles) |
|  |  | telegraph | geometric (kept): blast reach ring filling as the fuse burns |
|  |  | explosion | grenade-blast effect; shards: frag-shard (fx/FragShard.png) |
|  |  | expiry | goes off (explosion above) |
| Cluster Bomb (Clusters) | Grenade | icon | Grenade item icons |
|  |  | thrown object | cluster-bomb: dv-cluster-bomb.png (upright, 0.68 tiles) |
|  |  | telegraph | geometric (kept): blast reach ring filling as the fuse burns |
|  |  | explosion | grenade-blast effect; shards: frag-shard (fx/FragShard.png) |
|  |  | ground object | bomblet: dv-bomblet.png (upright, 0.43 tiles) |
|  |  | expiry | goes off (explosion above) |
| Sentry (the Sentry) | Grenade | icon | Grenade item icons |
|  |  | deployed device | turret: dv-turret.png (upright, 0.96 tiles) |
|  |  | projectile | rifle-round (fx/RifleRound.png) |
|  |  | expiry | PLACEHOLDER: vanishes |
|  |  | destruction | PLACEHOLDER: vanishes when destroyed |
| Incendiary (Fire) | Grenade | icon | Grenade item icons |
|  |  | thrown object | fire-bomb: dv-fire-bomb.png (upright, 0.73 tiles) |
|  |  | telegraph | geometric (kept): blast reach ring filling as the fuse burns |
|  |  | explosion | grenade-blast effect; shards: frag-shard (fx/FragShard.png) |
|  |  | ground object | scorch: dv-scorch.png (fitted over its reach, see-through) |
|  |  | expiry | goes off (explosion above) |

## Archer

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Longshot (base) | Quiver | icon | Quiver item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | heavy-arrow (fx/FireArrow.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Paralyzed on enemies: PLACEHOLDER (not shown on the enemy) |
| Volley (Volleys) | Quiver | icon | Quiver item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | heavy-arrow (fx/FireArrow.png) |
|  |  | impact | PROCEDURAL: impact sparks |
| Seeker (Seeking) | Quiver | icon | Quiver item icons |
|  |  | deployed device | seeker: dv-seeker.png (upright, 0.66 tiles) |
|  |  | telegraph | geometric (kept): trigger ring once armed |
|  |  | expiry | PLACEHOLDER: vanishes |
| Snare (Snares) | Quiver | icon | Quiver item icons |
|  |  | deployed device | snare-trap: dv-snare-trap.png (upright, 0.27 tiles) |
|  |  | telegraph | geometric (kept): trigger ring once armed |
|  |  | expiry | PLACEHOLDER: vanishes |

## Sheriff

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Fan the Hammer (base) | Speedloader | icon | Speedloader item icons |
|  |  | cast | PROCEDURAL: muzzle flash |
|  |  | projectile | pistol-round (fx/RifleRound.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Berserk on self: PROCEDURAL colour pulse ring |
| Execution (Execution) | Speedloader | icon | Speedloader item icons |
|  |  | cast | PROCEDURAL: muzzle flash |
|  |  | projectile | pistol-round (fx/RifleRound.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Exposed on enemies: PLACEHOLDER (not shown on the enemy) |
| Quickdraw (Quickdraw) | Speedloader | icon | Speedloader item icons |
|  |  | cast | PROCEDURAL: muzzle flash |
|  |  | projectile | pistol-round (fx/RifleRound.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Speedy on self: PLACEHOLDER (not shown in the world) |
| Ricochet (Ricochets) | Speedloader | icon | Speedloader item icons |
|  |  | cast | PROCEDURAL: muzzle flash |
|  |  | projectile | pistol-round (fx/RifleRound.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Weak on enemies: PLACEHOLDER (not shown on the enemy) |

## Death Knight

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Soul Reap (base) | Skull | icon | Skull item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Cursed on enemies: PLACEHOLDER (not shown on the enemy) |
| Dread (Dread) | Skull | icon | Skull item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Weak on enemies: PLACEHOLDER (not shown on the enemy) |
| Blood Rite (Blood) | Skull | icon | Skull item icons |
|  |  | cast | PLACEHOLDER: nothing drawn when cast |
|  |  | status | Damaging on self: PROCEDURAL colour pulse ring |
| Grasp (Grasping) | Skull | icon | Skull item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Slowed on enemies: PLACEHOLDER (not shown on the enemy); Stunned on enemies: PROCEDURAL stun stars |

## Hunter

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Bolt Storm (base) | Bolt Case | icon | PLACEHOLDER: no item icon |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | crossbow-bolt (fx/MagicArrow.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Armor Broken on enemies: PLACEHOLDER (not shown on the enemy) |
| Siege Bolt (Siege) | Bolt Case | icon | PLACEHOLDER: no item icon |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | crossbow-bolt (fx/MagicArrow.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Exposed on enemies: PLACEHOLDER (not shown on the enemy) |
| Barbs (Barbs) | Bolt Case | icon | PLACEHOLDER: no item icon |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | crossbow-bolt (fx/MagicArrow.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Cursed on enemies: PLACEHOLDER (not shown on the enemy) |
| Pinning (Pinning) | Bolt Case | icon | PLACEHOLDER: no item icon |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | crossbow-bolt (fx/MagicArrow.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Paralyzed on enemies: PLACEHOLDER (not shown on the enemy) |

## Riot Officer

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Shield Charge (base) | Riot Shield | icon | Riot Shield item icons |
|  |  | cast | holy-shield effect |
|  |  | projectile | shield-wave (fx/SwordAoE.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Armored on self: PROCEDURAL colour pulse ring; Stunned on enemies: PROCEDURAL stun stars |
| Taser (Shock) | Riot Shield | icon | Riot Shield item icons |
|  |  | cast | PROCEDURAL: muzzle flash |
|  |  | projectile | pistol-round (fx/RifleRound.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Stunned on enemies: PROCEDURAL stun stars |
| Hold the Line (Holding) | Riot Shield | icon | Riot Shield item icons |
|  |  | cast | holy-nova and heal effects |
|  |  | status | Armored on allies: PROCEDURAL colour pulse ring |
| Tear Gas (Tear Gas) | Riot Shield | icon | Riot Shield item icons |
|  |  | cast | holy-shield effect |
|  |  | projectile | shield-wave (fx/SwordAoE.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Slowed on enemies: PLACEHOLDER (not shown on the enemy) |

## Wizard

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Arcane Burst (base) | Spellbook | icon | Spellbook item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
| Frost Burst (Frost) | Spellbook | icon | Spellbook item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Slowed on enemies: PLACEHOLDER (not shown on the enemy) |
| Hex (Hexes) | Spellbook | icon | Spellbook item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Cursed on enemies: PLACEHOLDER (not shown on the enemy) |
| Force Wave (Force) | Spellbook | icon | Spellbook item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Weak on enemies: PLACEHOLDER (not shown on the enemy) |

## Ninja

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Star Throw (base) | Shuriken | icon | Shuriken item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | shuriken (fx/PvShurikenFlight.png) |
|  |  | impact | PROCEDURAL: impact sparks |
| Shadow Stars (Shadows) | Shuriken | icon | Shuriken item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | shuriken (fx/PvShurikenFlight.png) |
|  |  | impact | PROCEDURAL: impact sparks |
| Venom Star (Venom) | Shuriken | icon | Shuriken item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | shuriken (fx/PvShurikenFlight.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Bleeding on enemies: PLACEHOLDER (not shown on the enemy) |
| Wind Step (the Wind) | Shuriken | icon | Shuriken item icons |
|  |  | cast | PLACEHOLDER: nothing drawn when cast |
|  |  | status | Berserk on self: PROCEDURAL colour pulse ring |

## Bard

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Ballad (base) | Lute | icon | Lute item icons |
|  |  | cast | holy-nova and heal effects |
|  |  | status | Inspired on allies: PLACEHOLDER (not shown in the world) |
| Song of Vigor (Vigor) | Lute | icon | Lute item icons |
|  |  | cast | holy-nova and heal effects |
| War Song (War) | Lute | icon | Lute item icons |
|  |  | cast | holy-nova and heal effects |
|  |  | status | Berserk on allies: PROCEDURAL colour pulse ring |
| Discord (Discord) | Lute | icon | Lute item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | lute-note (fx/PvMusicNotes.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Weak on enemies: PLACEHOLDER (not shown on the enemy) |

## Rogue

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Vanish (base) | Cloak | icon | Cloak item icons |
|  |  | cast | PLACEHOLDER: nothing drawn when cast |
|  |  | status | Invisible on self: PLACEHOLDER (not shown in the world) |
| Ambush (Ambush) | Cloak | icon | Cloak item icons |
|  |  | cast | PLACEHOLDER: nothing drawn when cast |
|  |  | status | Damaging on self: PROCEDURAL colour pulse ring |
| Smoke Bomb (Smoke) | Cloak | icon | Cloak item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | dagger-stab (fx/PvDaggerSlash.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Slowed on enemies: PLACEHOLDER (not shown on the enemy) |
| Haste (Haste) | Cloak | icon | Cloak item icons |
|  |  | cast | PLACEHOLDER: nothing drawn when cast |
|  |  | status | Speedy on self: PLACEHOLDER (not shown in the world) |

## Priest

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Prayer (base) | Tome | icon | Tome item icons |
|  |  | cast | holy-nova and heal effects |
|  |  | status | Healing on allies: PROCEDURAL colour pulse ring |
| Grace (Grace) | Tome | icon | Tome item icons |
|  |  | cast | holy-nova and heal effects |
| Zeal (Zeal) | Tome | icon | Tome item icons |
|  |  | cast | holy-nova and heal effects |
|  |  | status | Damaging on allies: PROCEDURAL colour pulse ring |
| Judgment (Judgment) | Tome | icon | Tome item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | wand-bolt (fx/HolySpell.png) |
|  |  | impact | smite effect |
|  |  | status | Weak on enemies: PLACEHOLDER (not shown on the enemy) |

## Warrior

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| War Cry (base) | Helm | icon | Helm item icons |
|  |  | cast | holy-nova and heal effects |
|  |  | status | Speedy on self: PLACEHOLDER (not shown in the world); Damaging on allies: PROCEDURAL colour pulse ring |
| Fury (Fury) | Helm | icon | Helm item icons |
|  |  | cast | holy-nova and heal effects |
|  |  | status | Berserk on allies: PROCEDURAL colour pulse ring |
| Iron Will (Iron) | Helm | icon | Helm item icons |
|  |  | cast | holy-nova and heal effects |
|  |  | status | Armored on allies: PROCEDURAL colour pulse ring |
| Thunderclap (Thunder) | Helm | icon | Helm item icons |
|  |  | cast | holy-shield effect |
|  |  | projectile | shield-wave (fx/SwordAoE.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Stunned on enemies: PROCEDURAL stun stars |

## Assassin

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Poison Vial (base) | Poison | icon | Poison item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | frag-shard (fx/FragShard.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Poisoned on enemies: PLACEHOLDER (not shown on the enemy) |
| Venom (Venom) | Poison | icon | Poison item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | frag-shard (fx/FragShard.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Bleeding on enemies: PLACEHOLDER (not shown on the enemy) |
| Nerve Toxin (Nerve Toxin) | Poison | icon | Poison item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | frag-shard (fx/FragShard.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Paralyzed on enemies: PLACEHOLDER (not shown on the enemy) |
| Rot (Rot) | Poison | icon | Poison item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | frag-shard (fx/FragShard.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Armor Broken on enemies: PLACEHOLDER (not shown on the enemy) |

## Necromancer

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Drain (base) | Skull | icon | Skull item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
| Dread (Dread) | Skull | icon | Skull item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Cursed on enemies: PLACEHOLDER (not shown on the enemy) |
| Blood Rite (Blood) | Skull | icon | Skull item icons |
|  |  | cast | holy-nova and heal effects |
| Grasp (Grasping) | Skull | icon | Skull item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Slowed on enemies: PLACEHOLDER (not shown on the enemy) |

## Mage

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Banish (base) | Orb | icon | Orb item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Stasis on enemies: PLACEHOLDER (not shown on the enemy) |
| Stillness (Stillness) | Orb | icon | Orb item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Time Locked on enemies: PLACEHOLDER (not shown on the enemy) |
| Slow Time (Slowing) | Orb | icon | Orb item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Temporal Slow on enemies: PLACEHOLDER (not shown on the enemy) |
| Curse (Curses) | Orb | icon | Orb item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Cursed on enemies: PLACEHOLDER (not shown on the enemy) |

## Witch

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Mirror Step (base) | Prism | icon | Prism item icons |
|  |  | activation | PLACEHOLDER: the step has no trail |
|  |  | summon | decoy: dv-decoy.png (upright, 1.58 tiles) |
|  |  | expiry | PLACEHOLDER: vanishes |
|  |  | destruction | PLACEHOLDER: vanishes when destroyed |
|  |  | status | Invisible on self: PLACEHOLDER (not shown in the world) |
| Shadow Step (Shadows) | Prism | icon | Prism item icons |
|  |  | cast | PLACEHOLDER: nothing drawn when cast |
|  |  | activation | PLACEHOLDER: the step has no trail |
|  |  | status | Damaging on self: PROCEDURAL colour pulse ring |
| Flight (Flight) | Prism | icon | Prism item icons |
|  |  | cast | PLACEHOLDER: nothing drawn when cast |
|  |  | activation | PLACEHOLDER: the step has no trail |
|  |  | status | Speedy on self: PLACEHOLDER (not shown in the world) |
| Trick (Trickery) | Prism | icon | Prism item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | dagger-stab (fx/PvDaggerSlash.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | activation | PLACEHOLDER: the step has no trail |
|  |  | status | Slowed on enemies: PLACEHOLDER (not shown on the enemy) |

## Sorcerer

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Lightning (base) | Scepter | icon | Scepter item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | chain-bolt (fx/PvLightningBoltFlight.png) |
|  |  | impact | PROCEDURAL: impact sparks |
| Storm (Storms) | Scepter | icon | Scepter item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | wand-bolt (fx/HolySpell.png) |
|  |  | impact | smite effect |
| Spark (Sparks) | Scepter | icon | Scepter item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | wand-bolt (fx/HolySpell.png) |
|  |  | impact | smite effect |
|  |  | status | Stunned on enemies: PROCEDURAL stun stars |
| Ruin (Ruin) | Scepter | icon | Scepter item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | wand-bolt (fx/HolySpell.png) |
|  |  | impact | smite effect |
|  |  | status | Exposed on enemies: PLACEHOLDER (not shown on the enemy) |

## Summoner

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Summon (base) | Mace | icon | Mace item icons |
|  |  | summon | wisp-minion: dv-wisp-minion.png (upright, 0.55 tiles) |
|  |  | projectile | wisp (fx/ShadowBall.png) |
|  |  | expiry | PLACEHOLDER: vanishes |
|  |  | destruction | PLACEHOLDER: vanishes when destroyed |
| Swarm (Swarms) | Mace | icon | Mace item icons |
|  |  | summon | swarmling: dv-swarmling.png (upright, 0.58 tiles) |
|  |  | projectile | wisp (fx/ShadowBall.png) |
|  |  | expiry | PLACEHOLDER: vanishes |
|  |  | destruction | PLACEHOLDER: vanishes when destroyed |
| Guardian (Guardians) | Mace | icon | Mace item icons |
|  |  | summon | guardian: dv-guardian.png (upright, 1.26 tiles) |
|  |  | telegraph | geometric (kept): reach ring beating outward |
|  |  | expiry | PLACEHOLDER: vanishes |
|  |  | destruction | PLACEHOLDER: vanishes when destroyed |
| Hunger (Hunger) | Mace | icon | Mace item icons |
|  |  | summon | leech-wisp: dv-leech-wisp.png (upright, 0.83 tiles) |
|  |  | telegraph | geometric (kept): reach ring beating outward |
|  |  | projectile | wisp (fx/ShadowBall.png) |
|  |  | expiry | PLACEHOLDER: vanishes |
|  |  | destruction | PLACEHOLDER: vanishes when destroyed |

## Samurai

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Dash (base) | Sheath | icon | Sheath item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | katana-slash (fx/PvQuickdrawSlash.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | activation | PLACEHOLDER: the step has no trail |
|  |  | status | Exposed on enemies: PLACEHOLDER (not shown on the enemy) |
| Gale (the Gale) | Sheath | icon | Sheath item icons |
|  |  | cast | PLACEHOLDER: nothing drawn when cast |
|  |  | activation | PLACEHOLDER: the step has no trail |
|  |  | status | Speedy on self: PLACEHOLDER (not shown in the world) |
| Focus (Focus) | Sheath | icon | Sheath item icons |
|  |  | cast | PLACEHOLDER: nothing drawn when cast |
|  |  | status | Berserk on self: PROCEDURAL colour pulse ring |
| Open Vein (Bleeding) | Sheath | icon | Sheath item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | katana-slash (fx/PvQuickdrawSlash.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | activation | PLACEHOLDER: the step has no trail |
|  |  | status | Bleeding on enemies: PLACEHOLDER (not shown on the enemy) |

## Druid

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Wolf Form (base) | Charm | icon | Charm item icons |
|  |  | cast | PLACEHOLDER: nothing drawn when cast |
|  |  | form | PLACEHOLDER: no form skin |
| Bear Form (the Bear) | Charm | icon | Charm item icons |
|  |  | cast | PLACEHOLDER: nothing drawn when cast |
|  |  | form | PLACEHOLDER: no form skin |
| Hawk Form (the Hawk) | Charm | icon | Charm item icons |
|  |  | cast | PLACEHOLDER: nothing drawn when cast |
|  |  | form | PLACEHOLDER: no form skin |
| Serpent Form (the Serpent) | Charm | icon | Charm item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | frag-shard (fx/FragShard.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Poisoned on enemies: PLACEHOLDER (not shown on the enemy) |

## Physical objects (part 1)

The things themselves, upright over their ground ring (`tools/import_vfx.py` `OBJECTS`):

| Device | Art | Source |
|---|---|---|
| frag-grenade | dv-frag-grenade.png, tumbles in flight | Grenade item icon (olive pineapple) |
| cluster-bomb, bomblet | dv-cluster-bomb.png, dv-bomblet.png | Grenade item icon (round bomb) |
| fire-bomb | dv-fire-bomb.png | Grenade item icon (fire grenade) |
| decoy | dv-decoy.png | the Witch's idle sheet, pale blue, see-through |
| swarmling, leech-wisp | dv-swarmling.png, dv-leech-wisp.png | ghost wisp effect, violet / crimson |
| guardian | dv-guardian.png | golem sheet, ally blue, see-through |
| sentinel-eye | dv-sentinel-eye.png | beholder sheet, gilded |
