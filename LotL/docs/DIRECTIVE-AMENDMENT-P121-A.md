# LotL - Gameplay Progression, Resource Economy, Crafting and Requirements Reconciliation Amendment

This amendment supplements DIRECTIVE-CONSOLIDATED-P121.md and takes precedence wherever priorities or requirements conflict.

Recent private playtesting has identified significant unresolved gameplay progression problems.

Do not treat successful regression tests, audit validation or completed infrastructure as evidence that gameplay balance is acceptable.

The following issues must receive immediate attention before final economic valuations are established.

## 1. Requirements reconciliation

There is concern that previously communicated requirements are being overlooked, partially implemented or incorrectly marked complete.

Before continuing broad development, reconcile all available:

- Previous user directives.
- Consolidated requirements.
- HANDOFF.md files.
- Design documents.
- Audit findings.
- Unresolved decision registers.
- Playtest reports.
- Existing source implementations.

Create and maintain a permanent requirements traceability register.

Each requirement must contain:

- Stable requirement ID.
- Original source.
- Requirement description.
- Priority.
- Implementation status.
- Relevant source files.
- Implementation commit.
- Acceptance criteria.
- Verification method.
- Verification evidence.
- Remaining limitations.
- Dependencies.
- Whether it is active, experimental, deferred or superseded.

Use granular requirements rather than marking entire feature categories complete.

A partially implemented feature must remain partially complete.

Do not silently discard earlier requirements.

Where requirements conflict, document the conflict and applicable precedence.

Keep this register current during all subsequent development sessions.

## 2. Loot progression is a gameplay priority

Current private playtesting indicates that Legendary and Divine equipment remains excessively common, particularly in danger 1-10 content.

It is currently possible to acquire equipment with a combined guide valuation exceeding 200M within approximately five minutes of low-to-mid-danger gameplay.

This is inconsistent with the intended economic and progression design.

Danger 14-20 currently feels comparatively more realistic.

Investigate the entire equipment acquisition pipeline:

- Base equipment drop rates.
- Enemy kill frequency.
- Boss reward frequency.
- Elite reward frequency.
- Conditional rarity probabilities.
- Independent reward rolls.
- Class weighting.
- Luck modifiers.
- Fortunate equipment.
- Fortune consumables.
- Set rewards.
- UT rewards.
- Dungeon completion rewards.
- Resident-generated equipment.
- Equipment upgrading.
- Guide price multipliers.

Determine whether excessive perceived wealth comes from excessive supply, excessive guide valuations or both.

Do not resolve this solely by reducing guide prices.

Equipment rarity must represent meaningful acquisition difficulty.

## 3. Danger-dependent rarity tables

Evaluate danger-dependent ordinary equipment rarity distributions rather than applying nearly identical high-rarity probabilities throughout progression.

Initial experimental candidate:

| Danger | Common | Uncommon | Rare | Legendary | Divine |
|---|---:|---:|---:|---:|---:|
| 1-2 | 85% | 13% | 1.95% | 0.049% | 0.001% |
| 3-4 | 80% | 17% | 2.9% | 0.098% | 0.002% |
| 5-6 | 75% | 20% | 4.8% | 0.195% | 0.005% |
| 7-8 | 70% | 23% | 6.65% | 0.34% | 0.01% |
| 9-10 | 65% | 26% | 8.45% | 0.53% | 0.02% |
| 11-12 | 60% | 28% | 11.2% | 0.77% | 0.03% |
| 13-14 | 55% | 30% | 13.8% | 1.15% | 0.05% |
| 15-16 | 50% | 32% | 16.2% | 1.72% | 0.08% |
| 17-18 | 45% | 34% | 18.5% | 2.38% | 0.12% |
| 19 | 40% | 36% | 21% | 2.8% | 0.2% |
| 20 | 35% | 38% | 23.2% | 3.5% | 0.3% |

These probabilities are conditional on an ordinary equipment drop occurring.

They are experimental starting values, not approved final values.

Boss, elite, set and signature UT rarity tables must be evaluated independently.

Do not apply a universal rarity multiplier that unintentionally makes low-danger bosses superior to high-danger ordinary farming.

Measure actual equipment acquisition per active hour, not just probability per kill.

Include representative low-level characters and endgame characters farming lower-danger content.

Evaluate live and candidate configurations across all danger levels, character modes and relevant luck builds.

Report:

- Equipment drops per hour.
- Each rarity acquired per hour.
- Expected acquisition intervals.
- Median acquisition intervals.
- Acquisition-time percentiles.
- Estimated sellable item value.
- Actual direct currency generation.
- Progression-appropriate farming profitability.

Preserve ordinary equipment availability for new players.

Do not make early progression miserable by indiscriminately reducing every reward.

The objective is to make Legendary and Divine equipment genuinely rare while maintaining enjoyable ordinary loot progression.

## 4. Gathering and ore production

Current ore production is excessively fast.

A stack of 999 ore is a substantial quantity and should represent meaningful gathering investment.

The intended ordinary ore gathering target is approximately 333-500 ore per active hour, corresponding to approximately two to three hours for a full stack.

Higher-tier ores may require longer.

Audit every existing ore and gathering resource.

Evaluate:

- Node density.
- Node capacity.
- Respawn duration.
- Gathering action duration.
- Gathering success probability.
- Yield per action.
- Tool progression.
- Skill progression.
- Prospector bonuses.
- Other gathering modifiers.
- Travel time.
- Resident gathering.
- Sustainable farming routes.
- Resource availability by danger.

Initial ore production targets:

- Copper: 450-500/hour.
- Iron: 425-475/hour.
- Silver: 400-450/hour.
- Gold: 375-425/hour.
- Cobalt: 350-400/hour.
- Crimsonite: 275-350/hour.
- Riftstone: 200-300/hour.

Verify these resource names against the current implementation and include every newly added resource.

These are candidate targets for appropriately equipped miners.

Measure ordinary, advanced and optimized gathering configurations.

Do not allow optimized gathering bonuses to trivialize the intended acquisition investment.

Preserve meaningful tool and skill progression.

Apply equivalent economic analysis to herbalism, fishing and other gathering professions.

## 5. Complete refining and crafting recipe rework

New ores, refined materials and processing methods have been introduced, including smelting ores into bars.

Existing crafting and equipment upgrade recipes have not been adequately revised to use these systems.

Audit the entire crafting dependency graph.

Include every existing:

- Raw ore.
- Refined bar.
- Fuel.
- Secondary material.
- Processing recipe.
- Smelting recipe.
- Crafting recipe.
- Forging recipe.
- Equipment upgrade recipe.
- Enchanting recipe.
- Relevant hideout station.

Identify unused resources, obsolete recipes, missing dependencies and disproportionate material requirements.

Raw resources must have meaningful economic demand through refining and production.

Refined materials must have meaningful demand through equipment crafting and upgrading.

Equipment upgrades should consume refined materials in substantial quantities.

Do not retain trivial legacy upgrade recipes that bypass the newly implemented resource economy.

Preserve legitimate player-to-player trade of materials.

Players should be able to specialize in gathering, refining or combat and purchase resources from one another.

## 6. Equipment rarity upgrading

Current hideout upgrading allows players to reach Divine equipment too easily.

This undermines combat rarity progression and the entire equipment economy.

Evaluate all available upgrade paths.

Include:

- Common to Uncommon.
- Uncommon to Rare.
- Rare to Legendary.
- Legendary to Divine.
- Any direct rarity upgrades.
- Tier upgrades.
- Special equipment upgrades.
- Set equipment.
- UT equipment.
- Existing restrictions and exceptions.

Determine total material consumption and self-farmed acquisition time for each path.

As an illustrative middle-tier candidate, assuming three ore per refined bar:

- Common to Uncommon: 10 bars.
- Uncommon to Rare: 30 bars.
- Rare to Legendary: 120 bars.
- Legendary to Divine: 350 bars.

Additional appropriate secondary materials may be required.

Do not blindly apply these quantities to every item.

Use tier-specific and item-specific recipes.

Higher-tier equipment must require appropriately valuable refined resources.

Initial total Common-to-Divine self-farmed time targets:

- T1-T3: 2-4 hours.
- T4-T6: 4-8 hours.
- T7-T8: 8-15 hours.
- T9: 15-25 hours.
- T10: 25-50 hours.
- Exceptional eligible UT equipment: individually evaluated.

These targets include the intended total resource investment, not artificial waiting timers.

Do not introduce unnecessary upgrade failure gambling or paid upgrade shortcuts.

Material investment should provide predictable progression.

Players may accelerate progression by purchasing materials through legitimate trading.

Compare equipment acquired through combat against equipment manufactured through upgrading.

Neither path should universally invalidate the other.

Evaluate existing rarity effects and enchantment interactions.

Prevent profitable upgrade loops, unintended item multiplication, rarity bypasses and crafting arbitrage caused by implementation defects.

Legitimate player-driven processing profits are acceptable.

## 7. Integrate gathering, crafting and loot into one economy

Do not balance these systems independently.

A rare combat drop has little economic significance if an equivalent item can be upgraded cheaply.

A valuable refined material has little economic significance if it is generated excessively quickly.

A gathering profession has little economic significance if no recipes consume its products.

Produce a complete interconnected resource flow analysis.

For every resource and equipment category, identify:

- Production sources.
- Production quantities.
- Refining conversions.
- Crafting dependencies.
- Upgrade dependencies.
- Consumption.
- Destruction.
- Resident supply.
- Player demand.
- Expected sustainable supply.
- Expected acquisition time.
- Provisional guide value.

Complete this analysis before finalizing the individual item valuation registry.

Do not assume previously assigned guide prices remain appropriate after resource and rarity rebalancing.

## 8. Complete visual effects audit

The visual effects replacement remains incomplete.

Recent playtesting confirms that grenade explosions have artwork, but the physical grenade placed on the ground is still represented by a generic circle.

Other classes exhibit similar incomplete visual implementations.

Replacing an explosion does not constitute completing an ability's visual effects.

Audit every playable class and every applicable ability family individually.

For each ability, verify all applicable visual stages:

- Ability icon.
- Casting.
- Activation.
- Thrown object.
- Traveling projectile.
- Ground object.
- Deployed device.
- Summon.
- Persistent effect.
- Warning indicator.
- Impact.
- Explosion.
- Status effect.
- Expiration.
- Destruction.

Inspect existing repository artwork before creating or requesting new assets.

Use appropriate existing sprites for physical grenades, mines, drones, turrets, sentries, traps, devices and similar objects.

Where appropriate, use or adapt the existing ability icon artwork as the physical object sprite.

Do not use a generic circle as the physical object when suitable artwork exists.

Retain circles and other geometric effects where they intentionally communicate attack range, blast radius, area of effect or warning information.

Do not remove useful telegraphs.

Preserve the distinction between the physical object and its gameplay indicator.

Verify:

- Sprite scale.
- Position.
- Orientation.
- Animation.
- Transparency.
- Lifetime.
- Layering.
- Synchronization.
- Visibility.
- Performance.
- Combat readability.

Produce a per-ability visual coverage matrix.

Record every remaining placeholder explicitly.

Do not mark the effects work complete until every applicable visual stage has been inspected and verified.

## 9. Revised development priority

Update the consolidated directive execution order to reflect these playtest findings.

Priority 0:

- Critical gameplay correctness.
- Server and client stability.
- Transaction integrity.
- Requirements reconciliation.

Priority 1:

- Complete ability visual effects.
- Loot rarity progression.
- Gathering production balance.
- Refining and crafting recipe rework.
- Equipment upgrade investment.
- Approved resident economy corrections.

Priority 2:

- Administrative dungeon/world editor.
- Equipment utility measurements.
- Druid and Bard investigation.
- Convergence and Demon Pit comparisons.
- Abyss benchmarks.

Priority 3:

- Dungeon coin candidate.
- Recurring rewards.
- Membership and battle pass models.
- Complete item valuations.
- Economic simulations.
- Market analytics.

Priority 4:

- Final integration.
- Extended load testing.
- Real-client validation.
- Public release preparation.

Reuse existing completed work.

Do not unnecessarily restart completed development phases.

## 10. Acceptance criteria and deployment

Prepare the necessary candidate configurations and comparative measurements.

Keep unapproved balance changes disabled until reviewed.

Correctness and visual fixes may be deployed privately after successful regression testing.

Preserve backups and rollback builds.

Do not wipe existing player inventories or balances to accommodate revised progression.

Do not introduce new equipment or unrelated features.

Do not activate payments or public Steam release.

Update the audit calculator to include the revised rarity candidates, resource production and equipment upgrade costs.

The final economic dashboard must allow the relationship between gathering speed, refining ratios, upgrade costs, loot acquisition and item valuation to be evaluated interactively.

Do not report a requirement as complete without appropriate verification evidence.

The objective is meaningful long-term progression, not merely working systems.

Legendary and Divine equipment should feel valuable.

Gathering a full stack of resources should represent meaningful effort.

Upgrading equipment should require substantial investment.

Crafting and refining should support a genuine player-driven economy.

Every class ability should have appropriate visual representation.

Every previously approved requirement must remain accounted for.

Update the permanent requirements register, consolidated directive and handoff before continuing development.
