# Austin's development directive (2026-12-13)

Austin's answer to the master audit, copied word for word from the project chat (only headings
and blank lines added). It answers the audit's 13 questions and sets the 9-phase roadmap. It
stands until he replaces it; where it differs from older notes, this wins. Release stays on
hold until he approves. Tables in his message arrive here as one cell per line.

Below is the consolidated development directive for LotL. It answers all 13 audit questions, incorporates your seven confirmed design decisions, expands the engineering requirements, and establishes acceptance criteria for each development phase. It doesnt include sprite changes immediately so placeholders can be used if following specifications

I've treated RotMG as a mechanical reference, not a strict specification. The goal is to achieve comparable mechanical depth while preserving LotL's own identity, multiverse lore, economy, classes and progression systems.

LotL Master Audit Response & Development Directive

## 1. Overall development direction

Proceed with the mechanical expansion identified in the master audit, incorporating the decisions and requirements outlined below.

The objective is to develop LotL into a mechanically deep, content-rich, scalable MMORPG with the combat complexity, equipment variety, replayability and progression depth found in Realm of the Mad God, while maintaining its own identity.

LotL is not intended to be a direct clone. Its multiverse setting allows fantasy, medieval, modern, military, technological, supernatural and other themes to coexist naturally. Take advantage of this when designing classes, equipment, enemies, bosses, dimensions and encounters.

The supplied RotMG reference should remain a primary mechanical research resource throughout development. Consult the actual item definitions, class definitions, projectile properties, equipment sets, enchantments and enemy data when designing content, rather than relying exclusively on the summarized documentation.

Do not blindly copy reference values or mechanics where they conflict with LotL's existing systems or intended gameplay.

All previously established requirements remain in effect unless explicitly superseded by this directive.

The release remains on hold until I explicitly approve it. Development, testing and repository updates may continue.

## 2. Answers to all 13 audit questions

### Question 1: Soldier class identity

Soldier should combine all three proposed concepts:

Grenades and tactical military equipment.

Chained explosive attacks comparable to Sorcerer's chain lightning.

Military support abilities and offensive group buffs.

Soldier should have a distinct mechanical identity rather than being a simple modern reskin of Sorcerer.

Class identity

Primary role: Offensive area damage.

Secondary role: Tactical crowd control and group support.

Strengths: Area suppression, enemy groups, explosive damage and tactical utility.

Weaknesses: Mana management, cooldowns, positioning and reduced effectiveness against certain isolated targets depending on equipment.

Tiered abilities

Standard tiered Soldier abilities should primarily revolve around grenades and explosive equipment.

Higher tiers can introduce increased damage, explosion radius, shrapnel count, secondary detonations and additional effects.

Untiered and set-tier ability possibilities

Ability

Mechanical behavior

Fragmentation Grenade

Explosion followed by radial shrapnel

Cluster Grenade

Splits into multiple secondary explosives

Incendiary Grenade

Creates a persistent damaging area

Concussion Grenade

Inflicts Stunned or Dazed

EMP Grenade

Inflicts Weak, Exposed or other appropriate effects

Thermite Charge

Sustained armor-piercing damage

Smart Grenade

Chains explosive attacks between nearby enemies

Airstrike Beacon

Telegraphs and executes sequential area attacks

Mortar Beacon

Delayed area bombardment

Combat Drone

Temporary autonomous combat summon

Tactical Beacon

Provides offensive buffs to nearby allies

Suppression Device

Creates an area that weakens or slows enemies

These are potential content designs, not mandatory final item names or balancing values.

The smart grenade should provide the closest mechanical comparison to Sorcerer's chaining ability, but it should use distinct targeting, explosion and secondary-effect behavior.

Soldier should share reusable ability primitives with other classes rather than having an entirely separate combat implementation.

### Question 2: Crowd control and player debuffs

Adopt RotMG-like crowd control with configurable restrictions.

Remove the universal restriction that hard crowd control can only occur during final boss phases and last a maximum of one second.

Ordinary enemies, elite enemies, minibosses and bosses should all be capable of inflicting appropriate status effects based on their difficulty and mechanical identity.

However, players must not be indefinitely stun-locked or placed into unavoidable death situations.

Initial balancing recommendations

Effect

Suggested duration

Reapplication protection

Stunned

0.5–1.5 seconds

3 seconds

Paralyzed

1–3 seconds

3 seconds

Silenced

1–4 seconds

2 seconds

Dazed

2–5 seconds

Configurable

Slowed

2–6 seconds

Configurable

Weak

2–6 seconds

Configurable

Quiet

Instant MP removal

Configurable

Sick

2–5 seconds

Configurable

Bleeding

3–8 seconds

Refresh duration by default

Exposed

3–6 seconds

Refresh duration by default

Unstable

2–4 seconds

Configurable

Petrified

1–2 seconds

4 seconds

These values are initial LotL balancing recommendations, not verified RotMG constants. Adjust them through playtesting.

Required implementation

Every status effect must support configurable:

Duration.

Magnitude.

Tick interval.

Maximum stacks.

Stacking behavior.

Duration refresh behavior.

Reapplication resistance.

Immunity rules.

Cleansing rules.

Source attribution.

Visual indicators.

Player and enemy applicability.

Resistance windows must have clearly defined start and end conditions.

Implement protections against combinations of different control effects creating permanent control lock.

Enemy difficulty should determine the frequency, duration and complexity of debuffs.

Early-game enemies should introduce effects individually. Endgame encounters may combine effects, provided attacks remain readable and avoidable.

Replace blanket boss immunity rules with individual enemy and phase-specific immunity configurations.

### Question 3: Screen, movement and transformation debuffs

Support all relevant status effects, including visual and control-disrupting effects, with accessibility settings.

Implement or retain:

Unstable.

Darkness.

Blind.

Confused.

Hexed.

Drunk.

Hallucinating.

Petrified.

Stasis.

Mechanical distinctions

Unstable: Randomizes or modifies projectile firing direction.

Darkness: Reduces the player's visible surroundings.

Blind: Reduces vision or obscures relevant environmental information according to its configured behavior.

Confused: Temporarily changes movement input directions.

Hexed: Transforms the player into a different creature with altered combat capabilities.

Drunk: Applies an appropriate visual distortion effect.

Hallucinating: Alters the perceived appearance of entities or environmental elements.

These effects should be configurable and reusable.

Confused, Hexed and other highly disruptive effects should be used selectively, particularly in specialized encounters and higher-difficulty content.

Accessibility requirements

Provide settings for:

Reduced screen distortion.

Reduced camera movement.

Reduced flashing.

Reduced visual intensity.

Alternative status indicators.

Color-independent attack telegraphs.

Reduced particle intensity.

Accessibility settings must not remove server-authoritative mechanical consequences or provide an unintended competitive advantage.

For example, a visually simplified Darkness effect must still communicate the intended visibility restriction.

Do not make the game physically uncomfortable to play.

### Question 4: Mage Stasis

Approve the standard Stasis implementation.

A target affected by standard Stasis should:

Be unable to move.

Be unable to attack.

Be unable to execute ordinary actions.

Be immune to damage during the effect.

Receive a configurable resistance period afterward.

Retain the existing four-second post-Stasis resistance as an initial default.

Bosses should generally resist Stasis, but immunity must be configurable per enemy and phase.

Additional temporal mechanics

Support related effects that future Mage abilities may use:

Effect

Behavior

Stasis

Frozen and immune to damage

Petrified

Frozen with configurable damage reduction

Time Lock

Frozen but remains vulnerable

Temporal Slow

Reduced movement and attack frequency

Temporal Banish

Temporarily removed from active combat

These should remain mechanically distinct.

Tiered Mage abilities can use conventional Stasis. Untiered and set-tier abilities may introduce alternative temporal mechanics.

Avoid situations where repeated Mage abilities permanently prevent other players from damaging an enemy.

### Question 5: Summoner minions

Summoner minion types should depend on the equipped ability.

Do not restrict Summoner to three identical generic combat minions.

Three active minions and a twenty-second lifetime are acceptable initial defaults for appropriate tiered abilities, but neither should be hardcoded.

Supported summon archetypes

Melee attackers.

Ranged attackers.

Defensive guardians.

Healing summons.

Buffing summons.

Stationary turrets.

Explosive summons.

Debuffing summons.

Orbiting familiars.

Swarms of weaker creatures.

Single powerful creatures.

Specialized utility summons.

Summon configuration

Each summon definition should support:

Health and defense.

Movement speed.

Damage range.

Attack frequency.

Projectile definitions.

Attack patterns.

Targeting behavior.

Aggro behavior.

Owner-follow distance.

Maximum engagement distance.

Lifetime.

Maximum active count.

Collision behavior.

Status immunities.

Passive effects.

On-spawn effects.

On-hit effects.

On-death effects.

Expiration behavior.

Owner stat scaling.

Introduce Summon Power as a proper configurable equipment and character stat if needed by the scaling system.

Do not automatically apply the owner's full ATT and DEX scaling to every summon. Define scaling explicitly to prevent excessive multiplicative damage.

Summon damage and support contribution must be attributed to the owner for experience, loot eligibility and encounter participation.

Summons must be cleaned up correctly when:

Their lifetime expires.

Their owner dies.

Their owner disconnects.

Their owner changes instances.

Their owner changes equipment, where applicable.

Their encounter resets.

Their maximum active count is exceeded.

Reuse the same underlying entity ownership and summon systems for enemy minions, boss adds, Soldier drones and other appropriate mechanics.

### Question 6: Druid transformations

Druid should have one form per equipped ability.

The equipped charm or transformation ability determines which creature the Druid becomes.

Do not implement unrestricted switching between all available forms by default.

Initial forms

Form

Intended identity

Wolf

Fast melee offense and mobility

Bear

Defensive close-range combat

Hawk

Mobile ranged combat

Future untiered and set-tier abilities may introduce additional forms, including:

Serpent: Poison and damage over time.

Treant: Healing and group support.

Spider: Traps and crowd control.

Elemental: Element-themed projectile attacks.

Other creatures appropriate to the game's dimensions.

Transformation system

Each transformation definition must support configurable overrides for:

Character sprite.

Animation set.

Movement speed.

Hitbox.

Weapon behavior.

Projectile patterns.

Attack frequency.

Ability behavior.

Maximum HP and MP.

Attack and defense.

Other character stats.

Passive effects.

Status immunities.

Duration.

Mana consumption.

Cooldown.

Reversion conditions.

The transformation system must be reusable for Druid, Hexed, equipment set transformations and future mechanics.

Changing forms must not:

Restore health through repeated transformation exploits.

Duplicate stat bonuses.

Reset unrelated cooldowns.

Duplicate equipment effects.

Permanently alter saved character stats.

Allow invalid equipment combinations.

Define how current HP and MP are preserved or adjusted when maximum values change.

Use temporary placeholder sprites where necessary until final artwork is supplied.

### Question 7: Untiered equipment philosophy

Untiered equipment should primarily consist of meaningful sidegrades, with occasional genuinely powerful rare upgrades.

Approve redesigning the existing 35 untiered placeholders.

They should not remain stronger copies of standard tiered equipment.

Mechanical differentiation

Use combinations of:

Projectile count.

Projectile spread.

Effective range.

Projectile speed.

Projectile lifetime.

Acceleration.

Delayed acceleration.

Speed limits.

Wave movement.

Boomerang behavior.

Turning projectiles.

Homing.

Parametric trajectories.

Armor piercing.

Cover penetration.

Multi-hit behavior.

Secondary attacks.

Conditional damage.

Attack cadence.

Special activation effects.

Status effects.

Passive effects.

Stat conversions.

Conditional bonuses.

Direct stat penalties should be used selectively rather than being mandatory for every special item.

A close-range weapon may have exceptional theoretical DPS but require dangerous positioning. A long-range weapon may offer safety at the expense of damage. A multi-projectile weapon may require accuracy or proximity to reach its maximum potential.

Rare upgrades

Some particularly rare items may outperform ordinary tiered equipment in meaningful ways.

However:

Rare upgrades must not invalidate entire equipment families.

Power must correspond to acquisition difficulty.

Exceptional items must remain within reasonable balance limits.

Equipment should not become obsolete immediately when new content is introduced.

Avoid uncontrolled power creep.

The goal is to create desirable equipment with mechanical identities, not simply increasingly large damage numbers.

### Question 8: Equipment sets

Approve one initial four-piece set per class, for twenty initial sets.

However, implement a generalized equipment set system.

Supported set types

Class-specific sets.

Shared weapon-family sets.

Shared armor-type sets.

Dimension-themed sets.

Dungeon-themed sets.

Boss-themed sets.

Two-piece sets.

Three-piece sets.

Four-piece sets.

Other configurable set sizes where appropriate.

Set bonuses

Support configurable bonus thresholds, including:

Flat stat bonuses.

Percentage stat bonuses.

Damage modifiers.

Ability modifications.

Additional projectiles.

Conditional effects.

Passive effects.

Status resistance.

Summon modifications.

Transformation effects.

Appearance overrides.

Clearly define whether threshold bonuses are cumulative or replaced by higher thresholds.

Do not accidentally apply the same bonus multiple times when equipment is swapped.

Set pieces should have individual mechanical identities where appropriate.

Acquisition

Do not require every piece of every set to drop from the same boss.

Support:

Single-boss sets.

Multi-boss sets.

Dungeon-wide sets.

Dimension-wide sets.

Crafted set pieces.

Rare event pieces.

Other appropriate acquisition paths.

This should encourage exploration and provide long-term collection goals.

Character appearance transformations can remain disabled until suitable artwork is available, but the underlying system should support them.

### Question 9: Regeneration during combat

Approve the current implementation of half natural HP regeneration for seven seconds after taking damage.

Make both the duration and multiplier configurable.

Default behavior

Healing source

Combat regeneration penalty

Natural Vitality-based HP regeneration

50% reduction

Priest healing

None

Necromancer healing

None

Death Knight healing

None

Health potions

None

Life steal

None by default

Healing status effect

None by default

Pet healing

Configurable

Natural MP regeneration

Unchanged by default

Sick and other healing suppression effects must continue to apply according to their defined behavior.

The combat regeneration system should not inadvertently reduce active healing abilities unless specifically configured.

Define exactly what qualifies as entering combat and which events refresh the combat timer.

### Question 10: Healers and loot eligibility

Approve and expand the proposed support contribution system.

Damage should not be the only way to qualify for loot.

Valid encounter contributions

Damage dealt to the boss.

Damage dealt to relevant encounter enemies.

Effective healing of allies.

Buffing actively participating allies.

Debuffing encounter enemies.

Summon damage attributed to the owner.

Summon healing attributed to the owner.

Completing required encounter objectives.

Destroying required shield objects.

Participating in relevant cooperative mechanics.

Invalid or restricted contributions

Overhealing full-health players.

Repeatedly applying buffs without meaningful participation.

Healing unrelated damage outside the encounter.

Artificially generated damage and healing loops.

Standing AFK nearby.

Repeatedly interacting with already completed objectives.

Contributions generated after encounter completion.

Contribution tracking must be encounter-specific and server-authoritative.

Once a player meets the eligibility threshold, they should receive their appropriate independent personal loot rolls.

Do not automatically give support classes worse loot probabilities because their direct damage is lower.

Use configurable contribution weights and thresholds. Test these against actual party compositions before finalizing them.

Prevent contribution farming and reward duplication.

### Question 11: Gathering numbers

Provisionally approve the current gathering values:

Per-player resource veins.

Ten-minute resource respawn.

Approximately one vein per 600 eligible open tiles.

Two ore per ingot.

Existing proposed T7–T10 ingot requirements.

These are testing defaults, not permanent economic decisions.

Expose all relevant values through the development client or appropriate configuration files.

Track actual economic production

Collect statistics for:

Ore gathered per player per hour.

Ingots produced per hour.

Fish caught per hour.

Gathering time by resource tier.

Average travel time.

Resource availability.

Crafting material consumption.

Market supply.

Market demand.

Average market prices.

Gold entering the economy.

Gold leaving the economy.

Time required to craft equipment.

Per-player resource nodes prevent monopolization, but total resource production scales with the active player population.

Ensure the economy remains sustainable as the player population increases.

Reduce boss material showers where appropriate so gathering remains relevant.

Do not eliminate useful boss material rewards without considering their role in progression.

### Question 12: Market integration and cooking

Approve adding ores, ingots and fish to the player market.

Support other appropriate tradeable crafting materials and crafted consumables.

Separate recipe categories

Maintain distinct mechanical categories for:

Smelting.

Forging.

Cooking.

Alchemy.

Cooking and alchemy may temporarily share an interface, but their recipe definitions and progression should remain distinct.

Food

Fish should be usable in cooking recipes that produce consumable food with configurable timed effects.

Potential effects include:

Maximum HP.

Maximum MP.

Health regeneration.

Mana regeneration.

Defense.

Movement speed.

Gathering efficiency.

Other appropriate utility bonuses.

Food should generally provide longer-duration, modest benefits.

Potions and tinctures should generally provide shorter-duration, stronger or more specialized benefits.

Stacking

Implement exclusive or limited consumable buff categories.

Players should not be able to stack unlimited food, potion and tincture effects to achieve unintended stat values.

Define replacement, refresh and stacking behavior explicitly.

Crafting and blueprints

Support untiered equipment blueprints that consume ingots and other appropriate materials.

Crafting should complement dungeon and boss progression rather than completely replace it.

Some blueprints may require rare boss materials or equipment components to preserve the value of combat content.

### Question 13: Development phase order

Revise the development roadmap to prioritize shared mechanical foundations before producing large amounts of content.

The revised roadmap is specified in Section 8 of this directive.

Do not implement separate versions of the same mechanic for classes, enemies, bosses and equipment.

Shared systems should be completed and tested first.

A complete vertical slice must be developed before attempting to redesign every boss, dungeon and item.

## 3. Permanent progression

I approve adding permanent class mastery and account progression.

The existing prestige system should remain, but it should not be treated as a replacement for all permanent progression.

LotL should support three distinct progression layers.

Character progression

Progression associated with an individual character, subject to the existing death and character-loss rules.

Includes:

Character levels.

Natural stat growth.

Elixirs.

Equipment.

Character prestige.

Other character-specific progression.

Retain the existing prestige concept of selectable stat improvements, up to its configured limit.

Class mastery

Permanent progression associated with a specific class.

Potential progression sources:

Completing difficult dungeons.

Defeating designated bosses.

Completing class-specific challenges.

Reaching progression milestones.

Completing encounters while meeting eligibility requirements.

Demonstrating mastery of class mechanics.

Potential rewards:

Modest permanent class-specific bonuses.

Class cosmetics.

Class titles.

Mastery achievements.

Additional progression milestones.

Other non-disruptive rewards.

Study RotMG's exaltation system as a reference, but design an original LotL class mastery system.

Do not implement excessive permanent stat advantages that make new players permanently uncompetitive.

Account progression

Permanent progression shared across the account.

Potential features:

Collection log.

Achievements.

Boss completion records.

Dungeon completion records.

Discovered dimensions.

Item discovery records.

Titles.

Cosmetics.

Pet progression.

Account-wide unlocks.

Other long-term milestones.

The purpose is to ensure players retain meaningful accomplishments even after losing a valuable character.

Permanent progression should provide motivation to continue playing without undermining the importance of character death.

Exact mastery requirements, rewards and stat bonuses require a separate balancing pass before finalization.

## 4. Combat and mechanical engine requirements

### 4.1 Combat formulas

Use the reference's community-supported formulas as a starting point, not unquestionable official server formulas.

Retain the current LotL formulas where they have already been deliberately matched and tested.

Current reference baselines include:

Mechanic

Baseline

Attack multiplier

### 0.5 + ATT / 50

Attacks per second

(1.5 + 6.5 × DEX / 75) × weapon rate

Movement speed

4 + 5.6 × SPD / 75

Defense

Flat reduction per hit

Minimum damage

10% of applicable raw damage

Weak

ATT treated as zero

Dazed

DEX treated as zero

Damaging

×1.25 applicable weapon damage

Berserk

×1.25 applicable attack frequency

Armored

×1.5 applicable DEF

Armor Broken

DEF treated as zero

Exposed

DEF reduced by 20

Curse

×1.25 applicable post-defense damage

Verify the actual code against these intended behaviors.

Document:

Formula inputs.

Formula outputs.

Units.

Rounding behavior.

Minimum and maximum values.

Modifier application order.

Status effect precedence.

Stat cap behavior.

Equipment modifier behavior.

Damage type exceptions.

Do not allow undefined combinations of effects to produce inconsistent results.

Ability damage should not automatically scale with ATT unless explicitly configured.

Summon damage, poison damage, percentage-health damage, damage reflection and other special damage types should have independently defined scaling and mitigation rules.

Create deterministic automated tests for the complete damage calculation pipeline.

### 4.2 Projectile engine

Complete support for reusable projectile movement primitives.

Required capabilities:

Straight movement.

Sinusoidal movement.

Boomerang movement.

Acceleration.

Deceleration.

Delayed acceleration.

Minimum and maximum speed.

Constant turning.

Delayed turning.

Turning that stops after a configured duration.

Homing.

Parametric movement.

Looping trajectories.

Orbiting projectiles.

Returning projectiles.

Beams.

Area attacks.

Fused explosives.

Projectile definitions should also support:

Minimum and maximum damage.

Projectile lifetime.

Collision radius.

Visual size.

Armor piercing.

Cover penetration.

Target penetration.

Maximum targets hit.

Repeat-hit restrictions.

Status effects.

Life steal.

Mana leech.

Percentage-health damage.

Secondary projectile spawning.

On-hit effects.

On-expiration effects.

Clearly distinguish visual projectile size from collision size.

Clearly distinguish armor penetration, obstacle penetration and enemy penetration.

Prevent projectile tunneling at high movement speeds through swept collision or another suitable method.

### 4.3 Attack pattern engine

Separate individual projectile movement from volley and attack pattern generation.

Support:

Single aimed shots.

Aimed fans.

Shotgun spreads.

Radial rings.

Alternating rings.

Expanding rings.

Rotating spirals.

Sweeping attacks.

Bullet walls.

Walls with safe gaps.

Crossfire.

Multiple firing origins.

Orbiting attacks.

Rotating safe wedges.

Targeted bombs.

Delayed attacks.

Converging projectiles.

Sequential explosions.

Burst attacks.

Telegraph-based beams.

Attack patterns must be reusable by weapons, abilities, summons, enemies, bosses, traps and environmental hazards.

Each pattern should support configurable timing, orientation, projectile count, spread, offsets, targeting and projectile definitions.

### 4.4 Shared ability primitives

Implement reusable components for:

Area damage.

Area healing.

Damage over time.

Healing over time.

Chain attacks.

Thrown objects.

Fused explosives.

Traps.

Decoys.

Summons.

Transformations.

Dashes.

Teleports.

Mark-and-return teleportation.

Totems.

Auras.

Cleansing.

Buffs.

Debuffs.

Shields.

Hold-to-channel abilities.

Hold-and-release abilities.

Secondary attacks.

Conditional triggers.

Do not hardcode these systems to individual classes.

### 4.5 Class ability corrections

Proceed with the class ability changes identified in the audit, subject to the approved decisions.

Class

Required direction

Rogue

Invisibility with configurable additional effects

Wizard

Cursor-targeted projectile bursts

Priest

Group healing, tier-dependent buffs and cleansing

Warrior

Group offensive buffs and personal mobility

Assassin

True poison damage over time

Necromancer

Area damage and healing scaled by valid targets

Mage

Stasis and temporal mechanics

Witch

Teleportation and functional decoys

Sorcerer

Chained lightning with configurable damage falloff

Ninja

Hold-for-speed and release-to-throw mechanics

Bard

Range enhancement and group support

Summoner

Equipment-defined summon archetypes

Samurai

Dash attacks with appropriate Exposed effects

Druid

One transformation per equipped ability

Archer

Specialized arrows and status effects

Knight

Shield attacks and crowd control

Paladin

Healing and offensive auras

Death Knight

Scalable drain mechanics

Sheriff

Retain unique modern combat identity

Soldier

Explosives, chained attacks and tactical support

Necromancer and Death Knight healing must have configurable scaling and reasonable caps to prevent unlimited healing against large enemy groups.

All class abilities must remain compatible with tiered, untiered and set-tier equipment.

## 5. Enemy, boss and dungeon expansion

### 5.1 Enemy movement and behavior

Expand ordinary enemy behavior to support:

Standing still.

Chasing.

Wandering.

Circling.

Orbiting a point.

Fleeing.

Charging.

Retreating.

Teleporting.

Following a leader.

Returning to a designated position.

Maintaining preferred attack distance.

Guarding an area.

Flying or ignoring configured terrain restrictions.

Enemy movement and attack behavior should be independently configurable.

Support individual enemy immunities, rare spawn limits, elite variants, quest targets and appropriate experience contribution rules.

### 5.2 Boss encounter state machines

Replace the limitations of simple health-based phase lists with a generalized encounter state machine.

Support:

Intro states.

Active combat states.

Health-based transitions.

Time-based transitions.

Event-based transitions.

Randomized phase selection.

Conditional branching.

Repeating phases.

Invulnerability phases.

Survival phases.

Summoning phases.

Shield phases.

Stagger phases.

Enrage phases.

Victory states.

Reset states.

Transition conditions should support combinations of health, timers, destroyed objects, defeated adds, player actions and encounter objectives.

Prevent invalid transitions, infinite loops, skipped mandatory objectives and repeated reward execution.

### 5.3 Special boss mechanics

Implement reusable support for:

Destructible shields.

Linked invulnerability objects.

Summoned guardians.

Multiple attack origins.

Arena hazards.

Damage tiles.

Moving barriers.

Rotating safe zones.

Telegraph-based attacks.

Survival timers.

DPS checks.

Stagger meters.

Healing suppression.

Damage reflection.

Percentage-health attacks.

Cooperative objectives.

Conditional vulnerability.

Temporary arena transformations.

Phase-specific immunities.

Environmental hazards.

Escalating attack intensity.

Enrage timers.

Damage reflection and percentage-health attacks must have explicit limits and readable telegraphs.

Avoid unavoidable deaths caused by hidden mechanics.

Boss mechanics should be designed around player understanding, positioning, reaction, cooperation and mastery.

### 5.4 Difficulty progression

Use a deliberate encounter difficulty ladder.

Early game

Clearly readable attacks.

Limited projectile density.

Simple movement patterns.

Individual debuffs.

Generous reaction windows.

Midgame

Multiple attack patterns.

Basic phase transitions.

Combined movement and attacks.

Minion summons.

Environmental hazards.

More meaningful positioning.

Late game

Complex projectile trajectories.

Multiple firing origins.

Conditional vulnerabilities.

Advanced debuff combinations.

Survival phases.

Stagger and shield mechanics.

Cooperative objectives.

Endgame

Multi-stage encounters.

Advanced phase branching.

Coordinated survival sections.

Complex arena manipulation.

Carefully designed enrage mechanics.

High mechanical mastery requirements.

Difficulty should not rely exclusively on increasing enemy health and damage.

### 5.5 Boss scaling

Retain the current health scaling as an initial baseline, but test it thoroughly.

The existing scaling of approximately 70% additional health per additional player, up to its configured limit, should not be assumed optimal.

Test:

Solo players.

Small groups.

Full groups.

Damage-heavy groups.

Support-heavy groups.

Summoner-heavy groups.

Mixed equipment progression.

Players joining or leaving encounters.

Do not allow players to manipulate boss scaling by repeatedly entering and leaving an encounter.

Define when scaling is calculated, locked or recalculated.

### 5.6 Projectile performance budgets

Replace the universal forty-projectiles-per-second restriction with configurable encounter budgets.

Do not remove performance protections entirely.

Support limits based on:

Active projectiles.

Spawn rate.

Projectile lifetime.

Number of attack origins.

Collision complexity.

Player population.

Instance simulation cost.

Network bandwidth.

Client rendering capacity.

Profile actual performance before raising limits.

### 5.7 Dungeon architecture

Expand dungeons beyond procedurally generated traversal areas followed by a single boss room.

Support configurable room graphs containing:

Entry rooms.

Traversal rooms.

Enemy encounter rooms.

Objective rooms.

Miniboss rooms.

Treasure rooms.

Optional branches.

Secret rooms.

Checkpoints where appropriate.

Final boss rooms.

Reward areas.

Exit portals.

Support objectives such as:

Defeating designated enemies.

Destroying objects.

Activating switches.

Collecting encounter-specific items.

Surviving timed attacks.

Defending an objective.

Completing cooperative mechanics.

Every generated dungeon must be validated for reachability and completion.

Prevent impossible layouts, inaccessible objectives and disconnected required rooms.

### 5.8 Dimension and world expansion

Expand danger levels 11–20 and the associated T7–T10 progression.

Item availability should be configurable by:

Dimension.

Biome.

Danger level.

Enemy type.

Enemy rarity.

Boss.

Dungeon.

Event.

Difficulty modifier.

Use the multiverse setting to introduce distinct encounter identities and mechanics.

Dimensions should feel different through their gameplay, not merely through visual themes.

Support conditional portals, chained dungeon events, rare encounters and escalating dimensional events.

Preserve the existing realm collapse and Abyss systems unless a separate redesign is approved.

## 6. Equipment, enchantments, loot and economy

### 6.1 Equipment definitions

All equipment should support individual overrides rather than being permanently restricted to weapon-family defaults.

Equipment definitions should include:

Stable item identifier.

Display name.

Description.

Equipment slot.

Class compatibility.

Weapon or ability family.

Tier.

Rarity.

Stat bonuses.

Projectile definitions.

Attack patterns.

Ability effects.

Passive effects.

Set membership.

Enchantment compatibility.

Acquisition sources.

Trade restrictions.

Crafting properties.

Artwork references.

Content availability.

Keep tier, rarity, enchantment quality and acquisition difficulty mechanically distinct.

### 6.2 Rings

Expand rings beyond ordinary flat-stat tiered progression.

Support:

Untiered rings.

Set-tier rings.

Specialized stat combinations.

Conditional bonuses.

Class-oriented bonuses.

Summon modifiers.

Ability modifiers.

Defensive effects.

Offensive effects.

Utility effects.

Rings should contribute to meaningful character builds rather than simply providing progressively larger stat bonuses.

### 6.3 Enchantments

Retain the existing enchantment system and expand it with reusable triggers.

Required triggers include:

On shoot.

On projectile hit.

On ability use.

On enemy kill.

On receiving damage.

On healing.

On status application.

On status expiration.

On entering combat.

On leaving combat.

On equipment activation.

On summon creation.

Each proc must support configurable:

Activation probability.

Internal cooldown.

Duration.

Magnitude.

Target selection.

Compatibility.

Stacking.

Maximum simultaneous effects.

Trigger restrictions.

Prevent recursive proc chains and infinite effect loops.

Implement a defined maximum trigger depth or another suitable safeguard.

Support loot, experience and reward modifiers at the engine level, but keep them disabled in active content until the economy has been properly balanced.

### 6.4 Loot tables

The supplied reference does not contain complete verified RotMG drop tables or exact server-side probabilities.

Do not invent RotMG drop rates and present them as extracted facts.

Design original LotL loot tables using configurable acquisition sources and balancing targets.

Every loot definition should support:

Item identifier.

Source identifier.

Eligibility conditions.

Independent drop probability.

Weighted pool membership.

Guaranteed rewards.

Minimum and maximum quantities.

Difficulty restrictions.

Event restrictions.

Character or account restrictions where appropriate.

Loot bag classification.

Duplicate restrictions.

Contribution requirements.

Clearly distinguish independent probability rolls from weighted selection pools.

Use personal loot and encounter contribution tracking.

### 6.5 Loot balancing

Evaluate loot using expected acquisition time rather than arbitrary percentages alone.

For an independent drop probability p:

Expected completions per drop = 1 / p.

Probability of obtaining at least one drop after n completions = 1 - (1 - p)^n.

Account for:

Average encounter duration.

Dungeon access time.

Encounter failure rate.

Eligibility rate.

Player death risk.

Item usefulness.

Trading availability.

Crafting alternatives.

Economic demand.

Do not assume that a 1% drop is equally appropriate for a two-minute encounter and a thirty-minute encounter.

### 6.6 Collection log

Add a permanent collection log capable of tracking item discovery and acquisition.

Support:

Item discovery.

First acquisition.

Acquisition count.

Known drop sources.

Boss collections.

Dungeon collections.

Equipment set collections.

Dimension collections.

Collection milestones.

Avoid revealing hidden content where discovery is intended to be part of gameplay.

### 6.7 Pet systems

Retain LotL's existing pet identity, including eggs, leveling and its existing ability selection.

Do not replace it with RotMG's pet system simply because the reference contains one.

Audit:

Pet healing.

Mana recovery.

Damage output.

Ability variety.

Level scaling.

Acquisition difficulty.

Economic cost.

Combat regeneration interactions.

Account persistence.

Pets should be valuable without trivializing resource management or encounter difficulty.

## 7. Mandatory engineering requirements

### 7.1 Data-driven architecture

All new content should be data-driven wherever practical.

Do not require changes to core engine code simply to introduce a new weapon, projectile pattern, summon, status effect, enemy or boss phase.

Separate:

Content definitions.

Runtime simulation.

Network replication.

Persistence.

Rendering.

Audio.

Development tooling.

Use stable identifiers rather than display names as primary references.

Validate content definitions against explicit schemas.

Reject or report invalid content before it reaches production.

### 7.2 Server-authoritative gameplay

The server must remain authoritative over:

Character statistics.

Movement validation.

Damage.

Healing.

Ability activation.

Mana consumption.

Cooldowns.

Projectile collisions.

Status effects.

Enemy behavior.

Boss phase transitions.

Loot generation.

Inventory changes.

Crafting.

Gathering.

Market transactions.

Progression.

Rewards.

The client should submit player intent, not authoritative gameplay results.

Client-side prediction and visual simulation are acceptable where appropriate, but they must not determine authoritative outcomes.

### 7.3 Shared mechanical systems

Avoid duplicating equivalent systems.

Examples:

Summoner minions and boss adds should share ownership and lifecycle systems.

Soldier grenades and enemy bombs should share delayed area-attack primitives.

Druid transformations and Hexed should share transformation infrastructure.

Witch decoys and enemy targeting should share threat and targeting infrastructure.

Weapon projectiles and boss projectiles should share trajectory primitives.

Equipment passives and enchantments should share event-trigger infrastructure.

Specialized behavior should be composed from reusable primitives wherever possible.

### 7.4 Performance and scalability

Performance must remain a primary design requirement.

Use appropriate:

Spatial partitioning.

Area-of-interest management.

Broad-phase collision filtering.

Projectile batching.

Entity lifecycle management.

Network update prioritization.

Delta replication.

Compact network serialization.

Object pooling where profiling justifies it.

Instance-level simulation budgets.

Bounded AI processing.

Efficient target queries.

Avoid broadcasting every entity and projectile to every connected player.

Avoid unbounded player-versus-projectile collision checks.

Separate visual effects from authoritative simulation wherever practical.

Profile CPU usage, memory usage, garbage collection, bandwidth, tick duration and client frame time.

Do not claim a player-capacity target has been achieved without representative load testing.

### 7.5 Deterministic and reproducible testing

Where practical, support seeded random generation for:

Dungeon layouts.

Attack patterns.

Loot simulations.

Test encounters.

Enemy behavior tests.

Record sufficient information to reproduce problematic encounters.

Use authoritative simulation timing rather than relying on client frame rate.

Define units consistently for seconds, milliseconds, ticks, tiles, world units, angles and projectile speed.

### 7.6 Persistence and migration

New systems must remain compatible with existing saved data wherever possible.

Requirements:

Versioned data schemas.

Explicit migrations.

Backward compatibility checks.

Stable item identifiers.

Safe handling of removed content.

Safe handling of renamed content.

Transactional inventory changes.

Idempotent reward operations.

Rollback procedures.

Migration testing against representative saved data.

Do not silently wipe or invalidate player inventories, characters, pets, progression or market listings.

### 7.7 Exploit prevention

Audit all new systems for:

Item duplication.

Reward duplication.

Loot replay.

Contribution farming.

Cooldown bypass.

Mana bypass.

Stat stacking exploits.

Equipment swapping exploits.

Transformation healing exploits.

Summon duplication.

Infinite proc chains.

Boss reset exploitation.

Boss scaling manipulation.

Market transaction races.

Crafting duplication.

Resource respawn manipulation.

Disconnect and reconnect exploitation.

Rewards must be granted exactly once for each valid reward operation.

### 7.8 Development client requirements

Expand the development client into a comprehensive content creation and testing environment.

Required editors and tools should eventually include:

Class editor.

Character stat editor.

Weapon editor.

Ability editor.

Armor editor.

Ring editor.

Equipment set editor.

Enchantment editor.

Status effect editor.

Projectile editor.

Attack pattern editor.

Summon editor.

Transformation editor.

Enemy editor.

Boss phase editor.

Dungeon editor.

Loot table editor.

Crafting recipe editor.

Resource spawn editor.

Economy configuration editor.

Encounter testing tools.

Projectile laboratory

Provide live previews of:

Individual trajectories.

Projectile speed.

Acceleration.

Turning.

Lifetime.

Effective range.

Collision size.

Volley shapes.

Secondary attacks.

Repeated volleys.

Combined attack patterns.

Allow pausing, stepping, resetting and changing simulation speed.

Boss encounter laboratory

Allow developers to:

Spawn test bosses.

Select phases.

Force phase transitions.

Set boss health.

Spawn required objects.

Simulate encounter objectives.

Test immunity configurations.

Test debuffs.

Preview attack patterns.

Inspect active projectiles.

Inspect encounter contribution.

Reset encounters safely.

Development tools must be permission-restricted and unavailable to ordinary production players.

Live editing safety

Live editing should support validation, previews, revision history and rollback.

Do not allow unsafe live edits to corrupt active encounters or persisted player data.

## 8. Revised development roadmap

### Phase 1: Combat engine

Complete and validate:

Damage calculations.

Stat modifier ordering.

Status effects.

Individual enemy immunities.

Crowd control resistance.

Projectile movement.

Projectile collision.

Armor piercing.

Cover penetration.

Delayed acceleration.

Speed limits.

Turning.

Homing.

Parametric movement.

Beams.

Preserve already completed Phase 1 work where it satisfies these requirements.

Acceptance criteria: Deterministic combat tests pass, status interactions are documented, projectile behavior is frame-rate independent, and no known combat calculation regressions remain.

### Phase 2: Shared mechanical primitives

Implement:

Summons.

Decoys.

Traps.

Thrown explosives.

Transformations.

Auras.

Totems.

Chain attacks.

Cleansing.

Timed effects.

Conditional triggers.

Secondary attacks.

Hold-and-release abilities.

Acceptance criteria: Shared primitives can be reused across multiple classes and enemy definitions without duplicating core logic.

### Phase 3: Class abilities

Complete all twenty class ability implementations according to this directive.

Include Soldier, Summoner, Druid, Mage and all other identified class gaps.

Acceptance criteria: Every class has a distinct mechanical identity, functional tiered abilities and support for special equipment overrides.

### Phase 4: Enemy and boss toolkit

Implement:

Expanded enemy movement.

Advanced attack patterns.

Encounter state machines.

Phase transitions.

Shield mechanics.

Survival phases.

Boss adds.

Stagger.

Arena hazards.

Enrage.

Individual and phase-specific immunities.

Encounter contribution tracking.

Acceptance criteria: The toolkit can create substantially different encounters without requiring new core engine implementations for every boss.

### Phase 5: Vertical slice

Complete three representative dungeon experiences:

An early-game dungeon.

A midgame dungeon.

An endgame dungeon.

Each should include appropriate enemies, objectives, bosses, equipment rewards and progression incentives.

Use these encounters to test interactions between:

Classes.

Equipment.

Projectiles.

Debuffs.

Boss mechanics.

Summons.

Healing.

Loot eligibility.

Performance.

Difficulty progression.

Acceptance criteria: All three experiences are playable from entry through reward collection and demonstrate the intended difficulty ladder.

Do not begin mass boss and dungeon redesign until the vertical slice demonstrates that the shared systems work together.

### Phase 6: Equipment expansion

Implement:

Redesigned untiered equipment.

Twenty initial class sets.

Untiered rings.

Expanded enchantment triggers.

Conditional equipment effects.

Specialized projectile patterns.

T7–T10 equipment identities.

Summon Power where appropriate.

Acceptance criteria: Equipment has meaningful mechanical variety, valid compatibility, documented acquisition sources and reasonable progression balance.

### Phase 7: Economy, gathering and permanent progression

Implement:

Market integration.

Cooking.

Expanded crafting.

Untiered blueprints.

Resource balancing.

Gold source and sink balancing.

Support loot eligibility.

Collection log.

Class mastery infrastructure.

Account progression infrastructure.

Acceptance criteria: Economic transactions are safe, resource production is measurable, support classes qualify fairly for loot, and permanent progression does not undermine character progression.

### Phase 8: World and dungeon expansion

Implement:

Danger levels 11–20.

Remaining boss reworks.

Expanded dungeon objectives.

Minibosses.

Treasure rooms.

Optional encounters.

Rare enemy spawns.

Flying enemies.

Conditional portals.

Dimension-specific mechanics.

Advanced progression content.

Acceptance criteria: The expanded world provides a coherent progression path with meaningful difficulty, reward and encounter variety.

### Phase 9: Polish, optimization and release validation

Complete:

Final item names.

Final artwork integration.

Missing icons.

Class sprites.

Accessibility settings.

UI improvements.

Combined multiplayer testing.

Performance profiling.

Save migration testing.

Economy balancing.

Exploit testing.

Regression testing.

Acceptance criteria: All required systems are tested, documented and stable enough for release consideration.

Release still requires my explicit approval.

## 9. Mandatory testing checklist

At minimum, include automated or reproducible tests covering the following.

Combat

Minimum and maximum damage.

Defense reduction.

Damage floors.

Armor piercing.

Weak.

Dazed.

Curse.

Armored.

Armor Broken.

Exposed.

Modifier ordering.

Multiple simultaneous effects.

Effect stacking.

Effect expiration.

Effect cleansing.

Immunity.

Crowd control resistance.

Projectiles

High-speed collision.

Projectile lifetime.

Acceleration limits.

Turning behavior.

Homing.

Boomerang behavior.

Cover penetration.

Enemy penetration.

Repeat-hit prevention.

Secondary projectile spawning.

Projectile cleanup.

High-density attack patterns.

Classes and equipment

Every class ability.

Equipment swapping.

Set threshold changes.

Enchantment triggers.

Proc recursion prevention.

Summon ownership.

Summon expiration.

Transformation entry and exit.

Mana consumption.

Cooldowns.

Disconnect handling.

Character death cleanup.

Bosses and dungeons

Phase transitions.

Phase skipping prevention.

Simultaneous boss deaths.

Shield object destruction.

Required add deaths.

Survival timers.

Enrage.

Encounter resets.

Players joining late.

Players leaving early.

Disconnects during combat.

Solo scaling.

Group scaling.

Dungeon generation reachability.

Objective completion.

Reward execution.

Economy and persistence

Simultaneous market purchases.

Inventory transaction races.

Crafting failures.

Gathering respawns.

Reward replay.

Item duplication prevention.

Contribution farming.

Save migrations.

Reconnection.

Server restart recovery.

Progression persistence.

Performance

Full dungeon instances.

Multiple simultaneous boss encounters.

High projectile counts.

Large summon populations.

High latency.

Packet loss.

Client frame-rate variation.

Server tick stability.

Memory growth.

Network bandwidth.

Long-duration server operation.

Record the results rather than merely reporting that tests passed.

## 10. Documentation and development workflow

Maintain the master audit as a living document.

For every completed phase, record:

Implemented systems.

Modified files.

New content schemas.

Configuration changes.

Database migrations.

Tests added.

Tests executed.

Test results.

Performance results.

Known limitations.

Remaining work.

Decisions requiring approval.

Clearly distinguish:

Extracted RotMG data.

Publicly documented RotMG mechanics.

Community-supported calculations.

Existing LotL behavior.

Proposed LotL mechanics.

Unverified assumptions.

Do not present inferred mechanics as confirmed reference facts.

Keep the supplied reference toolkit accessible to development agents and consult the underlying JSON and XML-derived definitions when necessary.

Where the reference lacks exact boss behavior, loot tables or server-side formulas, design original LotL implementations and document them accordingly.

Do not introduce major unapproved gameplay changes outside the scope of this directive.

Continue implementation, testing and repository updates according to the established workflow.

Do not release or deploy the gameplay expansion to production until explicitly approved.

## 11. Final development philosophy

The goal is not simply to add more content.

The goal is to establish a sufficiently powerful and reusable mechanical foundation that allows LotL to grow for years without requiring constant engine rewrites.

New classes, weapons, abilities, rings, equipment sets, enchantments, enemies, bosses, dungeons and dimensions should primarily be created by combining existing mechanical primitives and defining new content.

Prioritize:

Mechanical depth.

Distinct class identities.

Meaningful equipment variety.

Satisfying progression.

Readable but challenging combat.

Fair support-class participation.

Replayable encounters.

Long-term collection goals.

Sustainable economy.

Server authority.

Performance.

Scalability.

Maintainability.

Development tooling.

Originality.

Use RotMG to understand why its systems work, not merely to reproduce what already exists.

Proceed with the revised development roadmap.

## Addendum, 2026-12-14 (Austin, after the master content design)

Austin's reply to the five open points on his content design, word for word.

use the documentation and references to answer ur other questions but:

3. abyss always stays in think of it like oryx's castle at the realm close in rotmg, its the same principle different lore. should lean into the lore and documentation to create dungeons/remake improve or add to world biomes and 20 levels of difficulty increase world size if needed to encompass whats described in documentation, we can even have realms (dimensions) have their procedural settings weighted based on dimension name selected to keep the lore even more intact and allowing diverse dimensions/fights/etc.

4. danger levels should scale from 1-20 smoothly and increase world size if needed.

5. Understood. Item names do not define equipment families.

- Death Knight: "Relic" is an item naming convention, not a new ability family.
- Summoner: Staff names are individual item names, not an indication that the Summoner's existing weapon family should change.
- Existing equipment families: Preserve all 12 weapon families, 21 ability families, 3 armor families and the ring slot.
- Class compatibility: Preserve existing equipment restrictions.
- Unique mechanics: Implement through individual item definitions using the existing equipment families.

The content proposal is intended to expand and improve your existing systems or change whatever is needed.

The existing equipment families and class restrictions should be treated as a baseline, not a permanent limitation. Gameplay quality, class identity and build diversity should take priority.

Changes worth exploring (class: potential expansion: gameplay benefit):

- Rogue: Dual daggers, throwing knives: Precision versus close-range burst builds
- Warrior: Axes, greatswords: Heavy strikes versus sustained melee
- Knight: Maces, warhammers: Defensive and armor-breaking builds
- Paladin: Holy maces, swords: Offensive versus supportive specialization
- Death Knight: Scythes, greatswords, relics: Stronger distinction from Paladin
- Summoner: Staves, scepters, summoning catalysts: Equipment-driven minion specialization
- Druid: Totems, nature staves, transformation charms: Distinct animal-form builds
- Sheriff: Revolvers, pistols, lever-action rifles: Precision versus rapid-fire builds
- Soldier: Assault rifles, shotguns, machine guns: Suppression, demolition and tactical builds
- Bard: Lutes, drums, horns: Mechanically distinct support abilities
- Witch: Effigies, grimoires, cursed artifacts: Decoys, curses and battlefield manipulation
- Mage: Orbs, hourglasses: Temporal control and delayed attacks

I would also consider cross-class equipment compatibility wherever it creates meaningful build choices without erasing class identity.

For example, a sword shared by Warrior, Knight, Paladin and Death Knight could interact differently with each class's abilities without requiring four separate versions of the same item.

The existing equipment families, class compatibility restrictions, ability categories and equipment architecture are not immutable requirements.
You are authorized to propose expansions, replacements and structural improvements when they meaningfully improve gameplay, class identity, equipment diversity, progression or long-term replayability.
Do not limit LotL to RotMG's equipment architecture simply because RotMG is being used as a mechanical reference. LotL should evolve into its own distinct MMORPG.

Consider: new weapon and ability families; expanded cross-class equipment compatibility; class-exclusive equipment; equipment-specific combat mechanics; alternative class builds and specializations; additional armor categories where mechanically justified; unique equipment passives and conditional effects; equipment and ability synergies; shared, class-specific and dimension-specific equipment sets; alternative attack patterns, ranges, projectile behaviors and firing modes; new status effects and reusable combat mechanics; equipment-driven transformations, summons and deployables.

Every class should have a recognizable identity, meaningful strengths and weaknesses, and multiple viable endgame builds.
Do not introduce new equipment categories solely for the sake of variety. A new category should provide a mechanically distinct gameplay experience that cannot be adequately achieved through existing item definitions.
Prioritize gameplay depth over rigid adherence to the existing architecture, while maintaining accessibility, balance, server performance and maintainability.
Review the supplied RotMG reference archive, LotL Master Content Design document, existing project implementation and organized artwork libraries collectively.
Use available artwork to inspire content, but do not allow artwork availability to permanently limit gameplay design. Document missing assets where necessary.
Produce a comprehensive comparison of the existing architecture and proposed improvements, including the gameplay benefits, implementation requirements, migration implications and balancing considerations.
You are encouraged to challenge previous design decisions when a demonstrably better alternative exists.
Preserve existing player data and functional systems through appropriate migrations. Do not release or deploy changes without explicit approval.

My preferred direction is to make LotL as approachable as RotMG, but with substantially more equipment-driven build diversity. More categories are welcome when they change how the game actually plays, not merely how an item is named.

**Claude's answer** (a proposal awaiting Austin's yes, nothing built): the Claude Doc "LotL
equipment architecture: current and proposed", https://claude.ai/artifact/DMGwYrJPjM7xaFCFMKXe5H .
In short: per-item definitions; classes may wield 2-3 weapon families; new families Axe, Hammer,
Scythe, Shotgun and Crossbow revived; ability families stay one per class but hold several
kinds (drum, horn, hourglass, effigy, totem, beacon, drone); armour stays at three. Settled by
Claude from the docs: his ten tier names go on T1-T10, T0 keeps its names; families without a
ladder keep theirs.
