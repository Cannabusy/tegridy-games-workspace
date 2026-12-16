# Visual effects coverage matrix (S58, amendment P121-A section 8)

Generated from the code and content by `crates/client/src/fx_matrix.rs`
(`LOTL_FX_MATRIX=docs/fx-coverage-matrix.md cargo test --release -p lw-client fx_matrix`).
Each ability (the base and its three styles) lists only the stages that apply to it.
PLACEHOLDER: nothing fitting is drawn. PROCEDURAL: shapes drawn in code stand in for art
(a cast ring, impact sparks, a status pulse). Telegraphs (reach, blast and warning rings)
are geometric on purpose and are kept (amendment section 8).

Totals: 88 abilities, 40 PLACEHOLDER stage entries, 90 PROCEDURAL.

## Remaining placeholders, most common first

| Count | Stage: what is missing |
|---|---|
| 6 | status: Slowed on enemies: (not shown on the enemy: not sent by protocol 121) |
| 5 | status: Cursed on enemies: (not shown on the enemy: not sent by protocol 121) |
| 5 | status: Weak on enemies: (not shown on the enemy: not sent by protocol 121) |
| 4 | icon: no item icon |
| 4 | status: Exposed on enemies: (not shown on the enemy: not sent by protocol 121) |
| 3 | status: Armor Broken on enemies: (not shown on the enemy: not sent by protocol 121) |
| 3 | status: Bleeding on enemies: (not shown on the enemy: not sent by protocol 121) |
| 3 | status: Paralyzed on enemies: (not shown on the enemy: not sent by protocol 121) |
| 2 | status: Poisoned on enemies: (not shown on the enemy: not sent by protocol 121) |
| 1 | status: Inspired on allies: (other players' statuses are not sent by protocol 121) |
| 1 | status: Speedy on allies: (other players' statuses are not sent by protocol 121) |
| 1 | status: Stasis on enemies: (not shown on the enemy: not sent by protocol 121) |
| 1 | status: Temporal Slow on enemies: (not shown on the enemy: not sent by protocol 121) |
| 1 | status: Time Locked on enemies: (not shown on the enemy: not sent by protocol 121) |

## Paladin

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Mend (base) | Relic | icon | Relic item icons |
|  |  | cast | holy-nova and heal effects |
|  |  | status | Damaging on allies: PROCEDURAL colour pulse ring |
| Valor (Valor) | Relic | icon | Relic item icons |
|  |  | persistent effect | valor-aura: dv-valor-aura.png (fitted over its reach, see-through) |
|  |  | telegraph | geometric (kept): reach ring beating outward |
|  |  | expiry | fx-dispel |
| Swiftness (Swiftness) | Relic | icon | Relic item icons |
|  |  | cast | holy-nova and heal effects |
|  |  | status | Speedy on allies: PLACEHOLDER (other players' statuses are not sent by protocol 121) |
| Warding (Warding) | Relic | icon | Relic item icons |
|  |  | cast | holy-nova and heal effects |
|  |  | persistent effect | warding-aura: dv-warding-aura.png (upright, 0.88 tiles) |
|  |  | telegraph | geometric (kept): reach ring beating outward |
|  |  | expiry | fx-dispel |

## Knight

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Shield Bash (base) | Shield | icon | Shield item icons |
|  |  | cast | holy-shield effect |
|  |  | projectile | shield-wave (fx/SwordAoE.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Stunned on enemies: sf-stun (status/stun-stars) |
| Bulwark (the Bulwark) | Shield | icon | Shield item icons |
|  |  | cast | holy-nova and heal effects |
|  |  | status | Warded: sf-ward (holy/shield-bubble) round you |
| Rally (Rallying) | Shield | icon | Shield item icons |
|  |  | cast | holy-shield effect |
|  |  | projectile | shield-wave (fx/SwordAoE.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Berserk on self: PROCEDURAL colour pulse ring |
| Sunder (Sundering) | Shield | icon | Shield item icons |
|  |  | cast | holy-shield effect |
|  |  | projectile | shield-wave (fx/SwordAoE.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Armor Broken on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |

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
|  |  | deployed device | turret: dv-turret.png (upright, 1.38 tiles) |
|  |  | projectile | rifle-round (fx/RifleRound.png) |
|  |  | expiry | fx-wreck |
|  |  | destruction | fx-wreck |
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
|  |  | status | Paralyzed on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |
| Volley (Volleys) | Quiver | icon | Quiver item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | heavy-arrow (fx/FireArrow.png) |
|  |  | impact | PROCEDURAL: impact sparks |
| Seeker (Seeking) | Quiver | icon | Quiver item icons |
|  |  | deployed device | seeker: dv-seeker.png (upright, 0.66 tiles) |
|  |  | telegraph | geometric (kept): trigger ring once armed |
|  |  | expiry | fx-wreck |
| Snare (Snares) | Quiver | icon | Quiver item icons |
|  |  | deployed device | snare-trap: dv-snare-trap.png (upright, 0.27 tiles) |
|  |  | telegraph | geometric (kept): trigger ring once armed |
|  |  | expiry | fx-poof |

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
|  |  | status | Exposed on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |
| Quickdraw (Quickdraw) | Speedloader | icon | Speedloader item icons |
|  |  | cast | PROCEDURAL: muzzle flash |
|  |  | projectile | pistol-round (fx/RifleRound.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Speedy on self: sf-haste (status/haste) at your feet, seen by you |
| Ricochet (Ricochets) | Speedloader | icon | Speedloader item icons |
|  |  | cast | PROCEDURAL: muzzle flash |
|  |  | projectile | pistol-round (fx/RifleRound.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Weak on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |

## Death Knight

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Soul Reap (base) | Skull | icon | Skull item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Cursed on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |
| Dread (Dread) | Skull | icon | Skull item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Weak on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |
| Blood Rite (Blood) | Skull | icon | Skull item icons |
|  |  | cast | fx-power (status/power-up-aura) |
|  |  | status | Damaging on self: PROCEDURAL colour pulse ring |
| Grasp (Grasping) | Skull | icon | Skull item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Slowed on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121); Stunned on enemies: sf-stun (status/stun-stars) |

## Hunter

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Bolt Storm (base) | Bolt Case | icon | PLACEHOLDER: no item icon |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | crossbow-bolt (fx/MagicArrow.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Armor Broken on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |
| Siege Bolt (Siege) | Bolt Case | icon | PLACEHOLDER: no item icon |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | crossbow-bolt (fx/MagicArrow.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Exposed on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |
| Barbs (Barbs) | Bolt Case | icon | PLACEHOLDER: no item icon |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | crossbow-bolt (fx/MagicArrow.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Cursed on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |
| Pinning (Pinning) | Bolt Case | icon | PLACEHOLDER: no item icon |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | crossbow-bolt (fx/MagicArrow.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Paralyzed on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |

## Riot Officer

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Shield Charge (base) | Riot Shield | icon | Riot Shield item icons |
|  |  | cast | holy-shield effect |
|  |  | projectile | shield-wave (fx/SwordAoE.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Armored on self: PROCEDURAL colour pulse ring; Stunned on enemies: sf-stun (status/stun-stars) |
| Taser (Shock) | Riot Shield | icon | Riot Shield item icons |
|  |  | cast | PROCEDURAL: muzzle flash |
|  |  | projectile | pistol-round (fx/RifleRound.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Stunned on enemies: sf-stun (status/stun-stars) |
| Hold the Line (Holding) | Riot Shield | icon | Riot Shield item icons |
|  |  | cast | holy-nova and heal effects |
|  |  | status | Armored on allies: PROCEDURAL colour pulse ring |
| Tear Gas (Tear Gas) | Riot Shield | icon | Riot Shield item icons |
|  |  | cast | holy-shield effect |
|  |  | projectile | shield-wave (fx/SwordAoE.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Slowed on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |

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
|  |  | status | Slowed on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |
| Hex (Hexes) | Spellbook | icon | Spellbook item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Cursed on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |
| Force Wave (Force) | Spellbook | icon | Spellbook item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Weak on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |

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
|  |  | status | Bleeding on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |
| Wind Step (the Wind) | Shuriken | icon | Shuriken item icons |
|  |  | cast | fx-berserk (status/berserk) |
|  |  | status | Berserk on self: PROCEDURAL colour pulse ring |

## Bard

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Ballad (base) | Lute | icon | Lute item icons |
|  |  | cast | holy-nova and heal effects |
|  |  | status | Inspired on allies: PLACEHOLDER (other players' statuses are not sent by protocol 121) |
| Song of Vigor (Vigor) | Lute | icon | Lute item icons |
|  |  | cast | holy-nova and heal effects |
| War Song (War) | Lute | icon | Lute item icons |
|  |  | cast | holy-nova and heal effects |
|  |  | status | Berserk on allies: PROCEDURAL colour pulse ring |
| Discord (Discord) | Lute | icon | Lute item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | lute-note (fx/PvMusicNotes.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Weak on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |

## Rogue

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Vanish (base) | Cloak | icon | Cloak item icons |
|  |  | cast | fx-vanish (smoke/smoke-bomb) |
|  |  | status | Invisible on self: sf-cloak (scifi/cloak-shimmer), seen by you only |
| Ambush (Ambush) | Cloak | icon | Cloak item icons |
|  |  | cast | fx-power (status/power-up-aura) |
|  |  | status | Damaging on self: PROCEDURAL colour pulse ring |
| Smoke Bomb (Smoke) | Cloak | icon | Cloak item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | dagger-stab (fx/PvDaggerSlash.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Slowed on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |
| Haste (Haste) | Cloak | icon | Cloak item icons |
|  |  | cast | fx-haste (wind/air-burst) |
|  |  | status | Speedy on self: sf-haste (status/haste) at your feet, seen by you |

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
|  |  | status | Weak on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |

## Warrior

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| War Cry (base) | Helm | icon | Helm item icons |
|  |  | cast | holy-nova and heal effects |
|  |  | status | Speedy on self: sf-haste (status/haste) at your feet, seen by you; Damaging on allies: PROCEDURAL colour pulse ring |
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
|  |  | status | Stunned on enemies: sf-stun (status/stun-stars) |

## Assassin

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Poison Vial (base) | Poison | icon | Poison item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | frag-shard (fx/FragShard.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Poisoned on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |
| Venom (Venom) | Poison | icon | Poison item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | frag-shard (fx/FragShard.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Bleeding on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |
| Nerve Toxin (Nerve Toxin) | Poison | icon | Poison item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | frag-shard (fx/FragShard.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Paralyzed on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |
| Rot (Rot) | Poison | icon | Poison item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | frag-shard (fx/FragShard.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Armor Broken on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |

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
|  |  | status | Cursed on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |
| Blood Rite (Blood) | Skull | icon | Skull item icons |
|  |  | cast | holy-nova and heal effects |
| Grasp (Grasping) | Skull | icon | Skull item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Slowed on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |

## Mage

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Banish (base) | Orb | icon | Orb item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Stasis on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |
| Stillness (Stillness) | Orb | icon | Orb item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Time Locked on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |
| Slow Time (Slowing) | Orb | icon | Orb item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Temporal Slow on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |
| Curse (Curses) | Orb | icon | Orb item icons |
|  |  | cast | dark-burst effect |
|  |  | projectile | spell-spark (fx/DeathSpell.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Cursed on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |

## Witch

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Mirror Step (base) | Prism | icon | Prism item icons |
|  |  | activation | fx-blink-out (arcane/blink-out) where it starts, fx-blink-in (arcane/teleport-in) where it ends |
|  |  | summon | decoy: dv-decoy.png (upright, 0.91 tiles) |
|  |  | expiry | fx-poof |
|  |  | destruction | fx-poof |
|  |  | status | Invisible on self: sf-cloak (scifi/cloak-shimmer), seen by you only |
| Shadow Step (Shadows) | Prism | icon | Prism item icons |
|  |  | cast | fx-power (status/power-up-aura) |
|  |  | activation | fx-blink-out (arcane/blink-out) where it starts, fx-blink-in (arcane/teleport-in) where it ends |
|  |  | status | Damaging on self: PROCEDURAL colour pulse ring |
| Flight (Flight) | Prism | icon | Prism item icons |
|  |  | cast | fx-haste (wind/air-burst) |
|  |  | activation | fx-blink-out (arcane/blink-out) where it starts, fx-blink-in (arcane/teleport-in) where it ends |
|  |  | status | Speedy on self: sf-haste (status/haste) at your feet, seen by you |
| Trick (Trickery) | Prism | icon | Prism item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | dagger-stab (fx/PvDaggerSlash.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | activation | fx-blink-out (arcane/blink-out) where it starts, fx-blink-in (arcane/teleport-in) where it ends |
|  |  | status | Slowed on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |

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
|  |  | status | Stunned on enemies: sf-stun (status/stun-stars) |
| Ruin (Ruin) | Scepter | icon | Scepter item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | wand-bolt (fx/HolySpell.png) |
|  |  | impact | smite effect |
|  |  | status | Exposed on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |

## Summoner

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Summon (base) | Mace | icon | Mace item icons |
|  |  | summon | wisp-minion: dv-wisp-minion.png (upright, 0.55 tiles) |
|  |  | projectile | wisp (fx/ShadowBall.png) |
|  |  | expiry | fx-poof |
|  |  | destruction | fx-poof |
| Swarm (Swarms) | Mace | icon | Mace item icons |
|  |  | summon | swarmling: dv-swarmling.png (upright, 0.58 tiles) |
|  |  | projectile | wisp (fx/ShadowBall.png) |
|  |  | expiry | fx-poof |
|  |  | destruction | fx-poof |
| Guardian (Guardians) | Mace | icon | Mace item icons |
|  |  | summon | guardian: dv-guardian.png (upright, 1.26 tiles) |
|  |  | telegraph | geometric (kept): reach ring beating outward |
|  |  | expiry | fx-poof |
|  |  | destruction | fx-poof |
| Hunger (Hunger) | Mace | icon | Mace item icons |
|  |  | summon | leech-wisp: dv-leech-wisp.png (upright, 0.83 tiles) |
|  |  | telegraph | geometric (kept): reach ring beating outward |
|  |  | projectile | wisp (fx/ShadowBall.png) |
|  |  | expiry | fx-poof |
|  |  | destruction | fx-poof |

## Samurai

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Dash (base) | Sheath | icon | Sheath item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | katana-slash (fx/PvQuickdrawSlash.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | activation | fx-dash (smoke/dash-dust) where it starts, fx-dash-in (movement/air-dash-burst) where it ends |
|  |  | status | Exposed on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |
| Gale (the Gale) | Sheath | icon | Sheath item icons |
|  |  | cast | fx-haste (wind/air-burst) |
|  |  | activation | fx-dash (smoke/dash-dust) where it starts, fx-dash-in (movement/air-dash-burst) where it ends |
|  |  | status | Speedy on self: sf-haste (status/haste) at your feet, seen by you |
| Focus (Focus) | Sheath | icon | Sheath item icons |
|  |  | cast | fx-berserk (status/berserk) |
|  |  | status | Berserk on self: PROCEDURAL colour pulse ring |
| Open Vein (Bleeding) | Sheath | icon | Sheath item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | katana-slash (fx/PvQuickdrawSlash.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | activation | fx-dash (smoke/dash-dust) where it starts, fx-dash-in (movement/air-dash-burst) where it ends |
|  |  | status | Bleeding on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |

## Druid

| Ability (style) | Item | Stage | Asset |
|---|---|---|---|
| Wolf Form (base) | Charm | icon | Charm item icons |
|  |  | cast | fx-shift (nature/nature-cast) |
|  |  | form | form wolf (skin 201) |
| Bear Form (the Bear) | Charm | icon | Charm item icons |
|  |  | cast | fx-shift (nature/nature-cast) |
|  |  | form | form bear (skin 202) |
| Hawk Form (the Hawk) | Charm | icon | Charm item icons |
|  |  | cast | fx-shift (nature/nature-cast) |
|  |  | form | form hawk (skin 125) |
| Serpent Form (the Serpent) | Charm | icon | Charm item icons |
|  |  | cast | PROCEDURAL: cast ring in the shot's colour |
|  |  | projectile | frag-shard (fx/FragShard.png) |
|  |  | impact | PROCEDURAL: impact sparks |
|  |  | status | Poisoned on enemies: PLACEHOLDER (not shown on the enemy: not sent by protocol 121) |

## Physical objects (part 1)

The things themselves, upright over their ground ring (`tools/import_vfx.py` `OBJECTS`):

| Device | Art | Source |
|---|---|---|
| frag-grenade | dv-frag-grenade.png, tumbles in flight | Grenade item icon (olive pineapple) |
| cluster-bomb, bomblet | dv-cluster-bomb.png, dv-bomblet.png | Grenade item icon (round bomb) |
| fire-bomb | dv-fire-bomb.png | Grenade item icon (fire grenade) |
| decoy | dv-decoy.png | the Hideout's training dummy (mannequin 1), small (Austin, 2026-12-16) |
| turret | dv-turret.png, 8 facings, turns to the nearest enemy in reach | SmallScaleInt 2D Fantasy Dungeon, Traps/Turret1 (Austin, 2026-12-16) |
| swarmling, leech-wisp | dv-swarmling.png, dv-leech-wisp.png | ghost wisp effect, violet / crimson |
| guardian | dv-guardian.png | golem sheet, ally blue, see-through |
| sentinel-eye | dv-sentinel-eye.png | beholder sheet, gilded |

## Effects (part 3)

PVFX Foundry (CC0), `tools/import_vfx.py` `BURST_FX`, `STATUS_FX`, `GONE`:

| Key | Effect | Played |
|---|---|---|
| fx-poof | impacts/death-poof | a summon, decoy or trap going |
| fx-wreck | explosions/small-explosion | a turret or drone going |
| fx-dispel | arcane/dispel | an aura running out |
| fx-blink-out, fx-blink-in | arcane/blink-out, arcane/teleport-in | a magic step's start and end (any player) |
| fx-dash, fx-dash-in | smoke/dash-dust, movement/air-dash-burst | a blade dash's start and end (any player) |
| fx-haste, fx-vanish, fx-power, fx-berserk | wind/air-burst, smoke/smoke-bomb, status/power-up-aura, status/berserk | Speedy, Invisible, Damaging, Berserk taking hold on you |
| fx-shift | nature/nature-cast | changing form |
| sf-stun | status/stun-stars | over a stunned enemy |
| sf-haste, sf-ward, sf-cloak | status/haste, holy/shield-bubble, scifi/cloak-shimmer | on you while Speedy, Warded, Invisible |
