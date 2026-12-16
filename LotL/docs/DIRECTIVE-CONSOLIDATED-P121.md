> **Note added 2026-12-16 (not part of Austin's text):** Austin's amendment of 2026-12-16 04:34 UTC,
> `docs/DIRECTIVE-AMENDMENT-P121-A.md`, supplements this directive and wins where priorities or
> requirements conflict. Its §9 replaces the phase order of §44 below with Priorities 0 to 4:
> P0 correctness, stability, transaction integrity, requirements reconciliation; P1 ability visual
> effects, loot rarity progression, gathering production, refining and crafting recipes, upgrade
> investment, approved resident economy corrections; P2 editor, equipment measurements, Druid and
> Bard, Convergence and Demon Pit, Abyss; P3 dungeon coins, recurring rewards, membership and pass,
> item valuations, simulations, market analytics; P4 integration, load tests, real-client
> validation, release preparation. The permanent register is `docs/requirements-register.md`.

# Land of the Lost - Consolidated Engineering, Economy and Market Development Directive

## 1. Instructions and authorization

This directive consolidates the outstanding engineering, economic and balancing discussions following Protocol 121.

Read the current repository handoff, consolidated requirements, unresolved decisions, audit documentation and relevant source code before beginning.

Where this directive conflicts with previous economic proposals, this directive takes precedence.

General requirements:

- Continue operating under the existing content freeze.
- Do not introduce unrelated features or new equipment.
- Preserve existing item identities and class design.
- Reuse valid benchmark results wherever possible.
- Avoid unnecessary full benchmark reruns and repeated audit exports.
- Conserve development credit.
- Complete related work in coherent phases.
- Maintain the handoff and consolidated requirements documentation.
- Private VPS deployments are authorized after successful regression testing, with save backups and rollback builds.
- Public Steam release is not authorized.
- Approved correctness fixes may go live.
- Experimental balancing configurations must remain disabled until reviewed.
- Economy infrastructure may be implemented, but final prices, currency issuance schedules, loot probabilities and monetization must remain provisional.
- Do not activate real payment processing.
- Do not pause for minor implementation decisions that can safely be resolved through existing architecture and requirements.
- Pause for irreversible changes, significant design conflicts, destructive migrations or decisions requiring substantial additional development credit.

The current private server baseline is Protocol 121, deployed from bc14a3f, with the later audit export identifying a3bdb64.

Verify the current repository state rather than assuming these remain the latest commits.

# PART I - ENGINEERING AND GAMEPLAY

## 2. Client and server stability

Continue investigating the remaining synchronous disk operations associated with account claims, world entry and world handovers.

The friends, whispers and clans persistence work has already been moved off the simulation thread. Apply the same architectural principles where appropriate without compromising account ownership or transactional durability.

Requirements:

- No blocking disk operations on the simulation thread during normal gameplay.
- Preserve atomic account claims and world transfers.
- Prevent duplicate sessions, duplicate inventories and stale account ownership.
- Prevent item or gold loss during interrupted transfers.
- Maintain recoverable persistence and orderly shutdown behavior.
- Test reconnects, interrupted transfers and concurrent account access.

The recent client memory and startup improvements must be preserved.

Implement bounded monster sprite caching and eviction.

Requirements:

- Asynchronous sprite preparation.
- No repeated expensive decoding of frequently encountered monsters.
- Configurable memory budget.
- Eviction of unused monster assets.
- Safe handling of active rendering references.
- No unnecessary main-thread stalls.
- Preloading of relevant dungeon monster types when practical.
- No invisible hostile entities while assets are being prepared.
- Appropriate fallback rendering until an asset becomes available.

Measure:

- Cold startup.
- Warm startup.
- Time to interactive menu.
- Login responsiveness.
- World selection.
- Character selection.
- World transitions.
- First entry into a dungeon with previously unloaded monster types.
- Frame-time spikes.
- Long-session memory growth.
- Shutdown time.

Collect actual Windows startup.log measurements when available. Do not block unrelated development while waiting for them.

## 3. Networking

Preserve the current server architecture and successful latency-test results.

The existing 200-bot tests across 30-300 ms simulated latency are encouraging but do not constitute complete real-client validation.

Do not undertake an unnecessary networking rewrite.

Investigate and document:

- Adaptive snapshot interpolation.
- Bounded extrapolation.
- Local movement prediction.
- Server reconciliation.
- Correction frequency and magnitude.
- Ability activation responsiveness.
- Projectile synchronization.
- Enemy visibility consistency.
- Packet loss and jitter behavior.
- TCP head-of-line blocking.
- Reliable transaction messages versus time-sensitive simulation snapshots.

Client prediction must never authorize damage, movement exploits, item creation, currency creation or other authoritative game state.

Before public testing, complete sustained validation covering:

- 30, 90, 150, 200 and 300 ms RTT.
- Realistic jitter.
- Packet loss.
- Temporary connection interruptions.
- Reconnects.
- World transfers.
- Dungeon transitions.
- Concurrent active combat.
- Simultaneous worlds.
- Real client behavior where available.
- A minimum 24-hour soak test on representative hardware.

Continue using the existing private VPS.

Do not purchase or require additional regional infrastructure at this stage.

## 4. Benchmark methodology

Use corrected S53 survival measurements as the primary benchmark.

Report the human-like dodge variant alongside them.

Retain the original measurements only for historical comparison and clearly identify the enemy-leash defect that invalidated their interpretation.

Future benchmarks should distinguish:

- Time actively engaged in combat.
- Time spent disengaged.
- Damage dealt.
- Damage received.
- Healing.
- Effective mitigation.
- Enemy targeting.
- Ability utilization.
- Mana consumption.
- Consumable expenditure.
- Encounter completion.
- Death attribution.
- Solo and group performance.

Use multiple seeds and realistic encounter compositions when making significant balancing recommendations.

Do not interpret scripted controller performance as equivalent to skilled human performance.

## 5. Convergence

Preserve Convergence as difficult pinnacle content.

Do not weaken the Architect simply because the existing resident controller struggles with ordinary enemies.

Improve benchmark behavior through:

- Route planning.
- Enemy prioritization.
- Avoidance of unnecessary engagements.
- Group coordination.
- Threat awareness.
- Appropriate use of class abilities.
- Human-like projectile avoidance.

Prepare a disabled-by-default configuration allowing ordinary enemy difficulty to be adjusted independently of the Architect.

Compare:

- Ordinary enemies at danger 20.
- Ordinary enemies at danger 18.
- Ordinary enemies at danger 16.

Preserve the Architect at danger 20 in all configurations.

Test identical seeds and representative solo, two-player, four-player and eight-player compositions.

Report clear rates, death attribution, time spent clearing ordinary enemies, boss engagement time and reward profitability.

Do not activate difficulty reductions without review.

## 6. Demon Pit

The current demon-spawn attack table appears excessive for ordinary danger-5 enemies.

Prepare two disabled-by-default experimental configurations targeting approximately:

- 235 nominal attack DPS.
- 350-400 nominal attack DPS.

For the lower-output configuration, begin with:

| Attack parameter | Candidate |
|---|---:|
| Fireball projectiles | 3 |
| Fireball damage | 65 |
| Fireball interval | 1.4 seconds |
| Ember-star projectiles | 8 |
| Ember-star damage | 60 |
| Ember-star interval | 5 seconds |

Preserve all twelve demon-spawn enemies.

Preserve the Demon Lord's existing stats and attacks.

Benchmark both configurations against the existing encounter using identical seeds and party compositions.

Report actual received damage, death attribution, clear rates and encounter duration.

These numbers are experimental starting points, not final approved balance values.

## 7. Druid

Investigate Druid independently rather than applying generic class-wide stat increases.

The transformation system must provide a meaningful reason to sacrifice ranged weapon safety.

Benchmark every existing Charm and transformation separately.

Measure:

- Attack damage.
- Effective attack range.
- Movement speed.
- Survivability.
- Damage mitigation.
- Recovery.
- Mana efficiency.
- Transformation uptime.
- Single-target performance.
- Group damage.
- Boss performance.
- Ordinary enemy clearing.
- Performance relative to remaining in ranged form.

Preserve distinct form identities.

Wolf-like forms should emphasize mobility and sustained damage.

Bear-like forms should emphasize durability and close-range control.

Other forms should provide their intended specialized utility.

Do not introduce new transformations or equipment.

Prepare targeted balancing recommendations and disabled experimental configurations where justified.

## 8. Bard

Bard must be a desirable support class without being unnecessarily miserable to play alone.

Measure:

- Personal DPS.
- Additional ally DPS attributable to Bard.
- Buff uptime.
- Buff range.
- Mana efficiency.
- Solo survivability.
- Party survivability.
- Effective contribution in two-, four- and eight-player groups.
- Performance across existing Lute abilities.

If party utility is insufficient, investigate improvements to existing support effects.

If party utility is already strong but solo performance is poor, investigate modest self-benefits through existing abilities.

Do not introduce new equipment or generic class-wide buffs.

## 9. Real effects and artwork

Continue the existing plan in docs/design-live-editor-and-fx.md.

Replace placeholder visual effects using appropriate existing repository artwork.

Include applicable:

- Grenades.
- Sentries.
- Drones.
- Devices.
- Projectiles.
- Ability effects.
- Special unique equipment effects.
- Boss telegraphs.
- Transformation effects.

Preserve combat readability and accessibility.

Visual effects must accurately communicate their authoritative gameplay behavior.

Avoid unnecessary sprite allocations, particle accumulation and excessive draw calls.

Player characters remain eight-directional, 64x64.

Enemies may use four-directional or eight-directional artwork where appropriate.

Preserve existing approved artwork substitutions and established asset conventions.

## 10. Administrative dungeon and world editor

Continue the planned live administrative editor.

The purpose is to allow content adjustments without repeatedly requiring source-code changes or development-agent involvement.

Follow the existing design documentation.

Where supported by the planned architecture, provide:

- Dungeon layout editing.
- Enemy placement.
- Spawn group configuration.
- Encounter composition.
- Boss placement.
- Portal placement.
- Environmental object placement.
- Collision visualization.
- Spawn density adjustment.
- Encounter difficulty configuration.
- Preview and validation.
- Save and reload.
- Export and import.
- Undo and redo where practical.

Administrative editing must remain permission-controlled.

Prevent malformed configurations, invalid references and destructive accidental changes.

Changes must be versioned and recoverable.

Do not allow ordinary players to invoke editor operations.

## 11. Equipment measurements

Complete S50.

Evaluate existing equipment using measurements appropriate to its actual intended function.

Do not evaluate support, gathering or economic equipment solely through combat DPS.

Include:

- Prospector.
- Alchemist.
- Echo Chamber.
- Equilibrium.
- Architect's Seal.
- Event Horizon.
- Vial of Black Rot.
- Realitybreaker.
- The Origin.
- Mantle of Creation.
- Legionbreaker.
- Other previously identified equipment requiring verification.

Preserve the approved unique identities.

Evaluate the proposed two-piece consolidation for Prospector and Alchemist without introducing new set pieces.

Prospector intended effects:

- Gathering yield.
- Gathering speed.
- Additional set-based resource yield.

Alchemist intended effects:

- Improved eligible potion effectiveness.
- Increased temporary consumable duration.
- Chance to conserve eligible consumables.

Exclude permanent stat consumables, currency rewards, reward containers and other inappropriate targets.

Prevent recursive effects, duplication, cooldown bypass and unintended reward multiplication.

Echo Chamber must be evaluated across all relevant weapon patterns and classes.

Architect's Seal must be evaluated across ability types rather than assumed to be universally best-in-slot.

Event Horizon must be evaluated in dense enemy groups and control scenarios, not solely against stationary single targets.

Vial of Black Rot must preserve bounded poison propagation, including legitimate pet-triggered kills where appropriate.

Do not activate unapproved equipment changes.

## 12. Abyss benchmark

Complete the remaining Abyss encounter measurements using an appropriate realm-collapse harness.

Do not alter the actual realm-collapse progression solely to make benchmarking easier.

Measure each stage, progression requirements, encounter difficulty, time investment, clear rates and economic rewards.

# PART II - ECONOMY DESIGN

## 13. Economic philosophy

LotL should have a long-term player-driven economy inspired by the economic depth of Old School RuneScape.

Do not directly copy OSRS or RS3 item prices, currency supply, population scale or trading restrictions.

The objective is an economy in which players can pursue wealth through:

- Combat.
- Bossing.
- Dungeon farming.
- Gathering.
- Fishing.
- Cooking.
- Alchemy.
- Crafting.
- Forging.
- Enchanting.
- Market trading.
- Flipping.
- Collecting rare and seasonal equipment.

Players should be able to specialize economically without being forced to participate in every gameplay system.

Preserve unrestricted legitimate trading.

No economic buy limits.

No artificial price floors.

No forced price bands.

No automatic correction of player-determined prices.

No artificial maximum economic price beyond unavoidable technical representation limits.

Do not treat profitable flipping or ordinary player-to-player trading as abuse.

Focus abuse prevention on duplication, exploits, fraudulent payments, unauthorized automation, account theft and transaction manipulation.

Do not implement blanket restrictions solely to prevent legitimate third-party trading.

## 14. Resident bot economy - approved design correction

Resident bots exist to populate the game, assist with gameplay and provide item availability during testing and periods of low human population.

They must not artificially create purchasing demand.

Implement the following:

- Remove starting gold grants from resident bots.
- Remove passive daily gold grants.
- Disable resident Market purchases completely.
- Disable resident-generated buy orders.
- Preserve resident Market selling.
- Residents may sell legitimately obtained items.
- Residents may obtain gold through legitimate loot.
- Residents may receive gold from completed Market sales.
- Residents must not receive mission, calendar, membership or battle pass currency.
- Residents must not receive artificially replenished purchasing budgets.
- Residents must not create fake transactions or simulated trade history.

Resident gold should naturally accumulate because residents do not purchase Market items.

Their selling functionality primarily exists to provide item stock for testing and low-population gameplay.

Track resident balances separately from human balances.

Distinguish:

- Resident currency obtained through loot.
- Resident currency obtained through Market sales.
- Previously granted resident currency.
- Resident item production.
- Resident item listings.
- Completed human-to-resident purchases.
- Unsold resident inventory.

Resident selling should remain configurable for future population growth.

Do not automatically delete existing balances unless their origin is established and a safe migration has been reviewed.

Do not wipe legitimate human balances or inventories.

Resident-held currency is not permanently destroyed. Report it as inactive or sequestered currency while residents are unable to spend it.

## 15. Currency issuance

Gold is the primary shared economic currency.

Use the proposed official purchase reference:

1,000,000 gold = approximately $1 USD.

This is an official purchase-equivalent reference, not a guaranteed resale value, redemption rate or cash-out entitlement.

Do not introduce an NPC item-selling system or High-Level Alchemy equivalent.

Selling an item to another player transfers existing currency. It does not generate currency.

Track currency creation separately from transfers.

Intended currency sources:

- Dungeon coin drops.
- Daily and weekly missions.
- Login calendars.
- Seasonal battle pass rewards.
- Membership reward enhancements.
- Approved one-time achievements or event rewards.
- Future direct gold purchases.

Ordinary overworld enemy farming should not become an unrestricted direct gold faucet.

## 16. Replace gold pouches with dungeon coin drops

Replace renewable ordinary gold pouch drops with dungeon-exclusive physical coin stacks.

Preserve compatibility for previously obtained gold pouches.

Do not destroy existing player-owned pouches.

The initial experimental configuration should use personal eligible-player coin rolls on dungeon boss completion.

| Dungeon danger | Drop chance | Minimum gold | Maximum gold |
|---|---:|---:|---:|
| 1-2 | 5% | 500 | 5,000 |
| 3-4 | 6% | 1,000 | 20,000 |
| 5-6 | 7% | 5,000 | 35,000 |
| 7-8 | 8% | 10,000 | 50,000 |
| 9-10 | 9% | 15,000 | 75,000 |
| 11-12 | 10% | 20,000 | 120,000 |
| 13-14 | 11% | 25,000 | 180,000 |
| 15-16 | 12% | 30,000 | 240,000 |
| 17-18 | 13% | 35,000 | 320,000 |
| 19 | 14% | 40,000 | 380,000 |
| 20 | 15% | 40,000 | 420,000 |

Use uniformly distributed integer quantities for the initial candidate.

The danger-20 configuration produces an expected 34,500 gold per eligible boss completion before applicable mode multipliers.

Do not apply these probabilities to every ordinary dungeon enemy.

Support optional independently configured ordinary dungeon enemy coin tables for future evaluation, but leave them disabled.

Coin stack requirements:

- Physical loot representation.
- Appropriate stack icons.
- Visible quantity.
- Server-authoritative ownership.
- Exactly-once collection.
- Atomic wallet credit.
- Checked 64-bit arithmetic.
- Reconnect safety.
- Instance destruction safety.
- Concurrent collection safety.
- Crash recovery.
- Replay protection.

Initially keep coin probabilities independent of:

- Fortunate.
- Elixir of Fortune.
- Pet Forager.
- Ordinary equipment loot multipliers.

Support independently configurable:

- Permadeath currency multiplier.
- Softcore currency multiplier.
- Dungeon overrides.
- Boss overrides.
- Eligibility rules.
- Coin quantity distribution.
- Server currency event multipliers.

Do not assume the existing 25% Softcore rare-item multiplier should automatically apply to currency.

Compare 25%, 50% and 100% Softcore currency configurations during simulation.

All new coin values remain experimental until approved.

## 17. Farming profitability targets

Use OSRS-inspired farming profitability as the economic reference.

The intended mature-economy targets are approximately:

| Activity | Net gold-equivalent value per active hour |
|---|---:|
| Beginner combat | 50K-150K |
| Early gathering | 100K-350K |
| Midgame gathering | 350K-800K |
| Midgame combat | 400K-1M |
| Advanced gathering | 750K-1.5M |
| Specialized crafting | 800K-2.5M |
| Late-game combat | 1M-2.5M |
| Endgame gathering | 1.25M-2.5M |
| Endgame bossing | 1.5M-4M |
| Pinnacle bossing | 2.5M-6M |

These are economic balancing targets, not guaranteed income.

Rare jackpot drops may substantially exceed these hourly averages.

Separate:

- Newly generated currency.
- Ordinary item value.
- Rare item expected value.
- Megarare expected value.
- Consumable costs.
- Equipment expenditure.
- Entry costs.
- Travel and preparation time.
- Failed attempts.
- Death losses.
- Market taxes.
- Actual completed sales.
- Unsold inventory.
- Net realized profit.

Do not equate estimated sellable loot value with newly created currency.

A boss producing 3M gold-equivalent loot per hour may generate only a small fraction of that amount as actual coins.

Market flipping has no fixed hourly profitability target.

## 18. Gathering, fishing and processing

Reevaluate the current projected 3.75M hourly fishing value following the corrected fish quantity and species behavior.

That figure is projected item value, not direct currency generation.

Do not immediately nerf fishing solely because its guide-price valuation appears high.

Measure:

- Actual catches per hour.
- Species distribution.
- Rod progression.
- Resource availability.
- Attention requirements.
- Travel time.
- Production capacity.
- Recipe consumption.
- Actual market demand.
- Resident production.
- Expected sell-through rate.

Low-attention activities may reasonably earn less than intensive endgame combat.

However, gathering must remain a worthwhile economic playstyle.

Apply equivalent analysis to mining, herbalism, cooking, refining, alchemy, forging and enchanting.

Preserve legitimate profitable processing opportunities.

## 19. Recurring rewards and membership

Prepare a configurable recurring reward model targeting:

- Free players: up to 15M gold.
- Paid members: up to 30M gold.

These totals cover combined recurring reward systems rather than each individual reward source.

The exact reward period remains unresolved.

Model both:

A. 15M/30M per month.

B. 15M/30M per complete 60-90-day season.

Do not silently choose one interpretation or activate either.

Compare resulting currency issuance, purchasing power, membership value and long-term economic sustainability.

For the monthly interpretation, the following is a candidate allocation:

| Reward source | Free | Member |
|---|---:|---:|
| Daily missions | 6M | 12M |
| Weekly missions | 3M | 6M |
| Login calendar | 4M | 8M |
| Prorated free battle pass | 2M | 2M |
| Additional member rewards | 0 | 2M |
| Total | 15M | 30M |

Membership should reward active participation rather than automatically issuing the entire reward budget on purchase.

Evaluate a monthly membership price between $5 and $10, with $7.99 as an initial modeling reference.

Potential membership benefits:

- Enhanced login calendar.
- Enhanced mission rewards.
- Cosmetic rewards.
- Member badge.
- Account conveniences.
- Collectibles.

Do not introduce exclusive best-in-slot equipment or paid combat power as membership requirements.

Avoid unnecessarily punitive missed-day mechanics.

## 20. Seasonal battle pass

Prepare a 60-90-day seasonal battle pass model.

Use approximately 50 reward levels as an initial design reference, subject to existing implementation.

The premium pass should return approximately 75% of its official purchase-price equivalent through earnable gold rewards.

Examples:

| Purchase price | Earnable premium gold |
|---|---:|
| $4.99 | 3.75M |
| $7.99 | 6M |
| $9.99 | 7.5M |
| $14.99 | 11.25M |
| $19.99 | 15M |

These values represent purchase equivalents, not monetary refunds.

Use $9.99 and 7.5M premium gold as an initial modeling configuration.

Premium pass gold rewards are separate from the proposed free/member recurring reward totals.

Unique equipment, normal equipment, consumables, cosmetics and other rewards do not count toward the 75% gold return.

Support retroactive premium reward unlocking when a player purchases the premium track after progressing through the season.

Do not require payment to access ordinary gameplay content.

Do not activate monetization yet.

## 21. Monetization principles

LotL should remain free to play.

Potential revenue sources:

- Optional monthly membership.
- Premium seasonal battle pass.
- Direct gold purchases.
- Guaranteed cosmetics.
- Account conveniences.
- Collectibles.

Avoid:

- Paid randomized loot boxes.
- Gambling-like reward presentation.
- Fake discounts.
- Artificial scarcity designed solely to pressure purchases.
- Exclusive paid best-in-slot equipment.
- Misleading monetary value claims.

The store may have an appealing rotating presentation while maintaining transparent guaranteed purchase contents.

Model payment processing fees, platform fees, refunds, chargebacks, infrastructure costs and sustainable revenue.

Do not assume that official gold purchase pricing establishes a guaranteed real-money resale market.

# PART III - ITEM VALUATION AND LOOT

## 22. Complete individual item valuation registry

Rebuild the complete item valuation registry using the latest integrated audit package and revised economy assumptions.

Do not rely on universal UT prices or broad tier multipliers alone.

Enumerate every obtainable item and relevant variant.

Account for:

- Weapons.
- Abilities.
- Armor.
- Rings.
- UT equipment.
- Set equipment.
- Pets and eggs.
- Plans and blueprints.
- Consumables.
- Food.
- Potions.
- Elixirs.
- Materials.
- Gathering tools.
- Crafting resources.
- Keys.
- Tokens.
- Seasonal rewards.
- Collectibles.
- Other tradeable items.

Retired, reserved, internal and unobtainable definitions must be identified separately.

Every valuation should include:

- Stable item identifier.
- Item name.
- Category.
- Tier.
- Applicable rarity.
- Class compatibility.
- Acquisition sources.
- Exact acquisition probability where available.
- Expected acquisition time.
- Permadeath acquisition time.
- Softcore acquisition time.
- Relevant luck configurations.
- Combat utility.
- Specialized utility.
- Recipe demand.
- Consumption.
- Replacement demand.
- Supply generation.
- Substitute equipment.
- Expected liquidity.
- Attention requirements.
- Seasonal availability.
- Resident supply contribution.
- Proposed guide price.
- Official purchase-equivalent value.
- Valuation rationale.
- Confidence level.

Do not present provisional guide prices as established Market prices.

## 23. Valuation methodology

Use acquisition time and economic opportunity cost as important inputs, but not the sole determinants of price.

A rare item that nobody wants is not necessarily valuable.

A frequently consumed item with substantial demand may be economically valuable despite being common.

For rare equipment, estimate acquisition time using:

Expected acquisition hours = attempt duration in hours / (successful completion probability x eligible drop probability).

Account for:

- Entry requirements.
- Travel.
- Dungeon preparation.
- Failed attempts.
- Group requirements.
- Other rewards earned during farming.
- Consumable costs.
- Death losses.
- Alternative profitable activities.

Use probability distributions rather than only average acquisition times.

Include median, 90th percentile, 95th percentile and 99th percentile acquisition estimates where practical.

Avoid presenting extremely rare items as guaranteed to appear after their average acquisition time.

## 24. Rare and megarare economic classifications

Use the following provisional economic classifications:

| Classification | Guide value target | Typical acquisition target |
|---|---:|---:|
| Ordinary UT | 1M-10M | 1-10 hours |
| Desirable UT | 10M-40M | 10-40 hours |
| Rare UT | 40M-100M | 30-100 hours |
| Exceptional UT | 100M-300M | 75-250 hours |
| Best-in-slot | 300M-750M | 150-500 hours |
| Megarare | 750M-1.5B | 400-1,000 hours |
| Mythical | 1.5B-5B+ | 1,000+ hours |
| Discontinued collectibles | Unrestricted | Nonrenewable |

These are design targets, not mandatory price floors or ceilings.

An item's actual Market value must be determined by players.

Identify suitable candidates among existing equipment.

Do not create additional megarare items during the content freeze.

Preserve the possibility of extremely valuable equipment that takes hundreds or thousands of hours to acquire.

The intended long-term economic appeal is similar to exceptionally rare RuneScape equipment, where rarity, utility, supply and demand combine to create significant jackpot rewards.

Avoid making every endgame UT a megarare.

Maintain meaningful ordinary rewards and progression between exceptional drops.

## 25. Loot simulation

Use the actual game loot implementation and rebuilt calculator rather than independently approximating loot tables where exact probabilities are available.

Evaluate:

- All relevant enemies.
- All bosses.
- All dungeons.
- All realm danger levels.
- All event encounters.
- All obtainable reward categories.
- Both character modes.
- Low, medium and high luck builds.
- Relevant Forager configurations.
- Live loot.
- Candidate loot.
- Formula C pet configuration.
- Proposed dungeon coin configuration.

Use exact probability calculations for extremely rare outcomes where supported.

Use sufficient simulation samples to validate the arithmetic.

Do not classify an item as unobtainable merely because it did not appear in a finite simulation.

Distinguish:

- Probability of receiving at least one item.
- Expected item quantity.
- Conditional rarity probability.
- Independent reward rolls.
- Multiple-copy reward behavior.
- Class-specific reward weighting.

Preserve event dungeon potion behavior in the current candidate.

Keep candidate loot and Formula C disabled until reviewed.

## 26. Pets

Retain Formula C as the primary experimental pet economy candidate.

Preserve the existing live baseline.

Evaluate:

- Egg frequency by danger.
- Conditional egg rarity.
- Unconditional rarity acquisition.
- Forager interaction.
- Incubator availability.
- Hatch upgrades.
- Duplicate pets.
- Resident egg supply.
- Pet lifecycle.
- Actual pet utility.
- Long-term pet population.

Do not automatically activate Formula C or change incubator inventory.

Investigate whether unlimited high-rarity NPC egg availability undermines rare pet acquisition.

Prepare recommendations supported by acquisition and utility measurements.

# PART IV - MARKET ARCHITECTURE

## 27. Market normalization

Preserve the existing intentional enchantment normalization behavior.

Listing equipment on the Market should remove enchantments according to the established design.

Rarity normalization remains unresolved.

The current implementation reportedly normalizes both rarity and enchantments.

Compare two configurations:

A. Preserve current behavior, removing rarity and enchantments.

B. Preserve rarity while removing enchantments.

Evaluate:

- Market simplicity.
- Number of distinct listings.
- Liquidity fragmentation.
- Player expectations.
- Item destruction through normalization.
- Guide price complexity.
- High-rarity equipment demand.
- Direct trade incentives.
- Migration compatibility.
- Existing escrow.
- Cancelled listings.
- Completed orders.
- Item variant identity.

Do not silently change live normalization behavior.

Ensure the listing confirmation accurately communicates what will be permanently removed.

Preserve direct trading functionality.

## 28. Pricing architecture

Maintain separate price layers:

- NPC purchase price.
- Initial guide price.
- Latest completed Market price.
- Historical Market price.
- Highest outstanding buy offer.
- Lowest outstanding sell offer.
- Estimated liquidation value.
- Crafting cost.
- Official purchase-equivalent reference.

These measurements must not be conflated.

Support individual item guide overrides.

Preserve unrestricted player-defined Market prices.

Use checked 64-bit arithmetic and safe transaction total calculations.

Retain technical request limits and transaction integrity protections.

Do not restore economic buy limits.

Do not enforce guide-price bands.

Do not automatically correct prices when players trade above or below guide values.

## 29. Grand Exchange-inspired transaction records

Maintain durable server-authoritative records of completed Market transactions.

Record:

- Unique transaction identifier.
- Timestamp.
- Stable item identity.
- Applicable Market variant.
- Quantity.
- Actual unit price.
- Gross transaction value.
- Tax collected.
- Net seller proceeds.
- Buy and sell offer identifiers.
- Order creation timestamp.
- Order completion timestamp.
- Initiating order side.
- Human, resident or administrative participant classification.
- World identifier.
- Game build.
- Economy configuration version.

Ensure transaction logging is idempotent and recoverable.

Do not create duplicate history records during replay or recovery.

Keep private account identifiers out of public analytics.

Do not fabricate transactions or historical prices.

## 30. Market statistics

Maintain separate statistics for:

- Highest outstanding buy offer.
- Lowest outstanding sell offer.
- Latest buyer-initiated completed transaction.
- Latest seller-initiated completed transaction.
- Volume-weighted average prices.
- Historical median prices.
- Transaction counts.
- Quantity traded.
- Gross gold turnover.
- Bid-ask spread.
- Order depth.
- Order fill times.
- Price volatility.
- Human trade volume.
- Resident trade volume.
- Administrative transactions.

Distinguish actual completed transactions from unfilled orders.

Do not allow a single unrealistic outstanding offer to establish a misleading historical price.

Display insufficient-data indicators for items without meaningful trading history.

## 31. Historical aggregation

Support efficient:

- Five-minute aggregates.
- Hourly aggregates.
- Daily aggregates.
- Long-term historical records.

Preserve history without requiring expensive full transaction-table scans during normal gameplay.

Analytics processing must not block the simulation thread.

Record important game updates alongside Market history, including:

- Loot changes.
- New dungeon availability.
- Class balancing.
- Equipment balancing.
- Seasonal events.
- Recipe changes.
- Resident configuration changes.
- Currency issuance changes.

Market shocks are normal economic behavior.

Do not automatically reverse price movements.

## 32. High-low spread and flipping reports

Prepare Market analytics inspired by the OSRS high-low spread reporting methodology.

Calculate:

- Potential purchase price.
- Potential resale price.
- Gross margin.
- Applicable tax.
- Net margin.
- Return on investment.
- Capital requirements.
- Available order depth.
- Historical volume.
- Estimated execution time.
- Realistic sellable quantity.

Do not estimate unlimited profit using historical volume alone.

Do not assume every outstanding order will execute.

Account for partial fills and changing prices.

Flipping is legitimate gameplay.

Do not introduce economic restrictions solely because a player is profitable at trading.

## 33. Market shocks and dip detection

Prepare analytical reports identifying unusual price and volume movements.

Compare:

- Recent completed prices.
- Historical median prices.
- Historical volatility.
- Trading volume.
- Outstanding order depth.
- Supply changes.
- Relevant game updates.

Distinguish potentially temporary market shocks from permanent supply or demand changes.

Reports must be informational.

Do not automatically change prices or drop rates in response to a detected price movement.

## 34. Crafting and processing profitability

Export a complete recipe dependency graph.

For every recipe, calculate:

- Required ingredients.
- Required quantities.
- Ingredient acquisition sources.
- Ingredient Market costs.
- Processing costs.
- Processing duration.
- Skill requirements.
- Output quantities.
- Output Market value.
- Applicable tax.
- Production capacity.
- Actual sellable volume.
- Net expected profit.

Support both:

- Immediate execution using available Market offers.
- Patient-order execution using realistic historical prices.

Detect:

- Circular recipes.
- Unintended item multiplication.
- Unintended currency generation.
- Invalid recipe references.
- Duplicate outputs.
- Processing loops.
- Unintended conversion exploits.

Legitimate profitable crafting and processing should remain possible.

Do not artificially force all recipes to have identical profitability.

## 35. Public Market API

Prepare an extensible read-only API architecture.

Potential endpoints:

- /market/mapping
- /market/latest
- /market/5m
- /market/1h
- /market/24h
- /market/history
- /market/depth
- /market/recipes
- /market/movers
- /market/spreads
- /market/processing

Use caching, pagination and technical request limits.

Never expose:

- Private account identifiers.
- Private balances.
- Individual order ownership.
- Authentication information.
- Administrative telemetry.
- Unnecessary personal information.

Public API activation and a complete public website are not immediate engineering priorities.

Prepare the data architecture so these can be implemented efficiently later.

# PART V - ECONOMIC MONITORING AND SIMULATION

## 36. Currency accounting

Track all currency creation, transfers and removal independently.

Maintain separate measurements for:

- Human wallets.
- Human bank balances.
- Market escrow.
- Resident wallets.
- Administrative currency.
- Dungeon coin issuance.
- Legacy pouch redemption.
- Daily mission rewards.
- Weekly mission rewards.
- Login calendar rewards.
- Free battle pass rewards.
- Premium battle pass rewards.
- Membership rewards.
- Direct paid currency.
- Refund-related adjustments.
- Market taxes.
- NPC purchases.
- Bank expansion.
- Other approved currency sinks.

Track total currency supply and actively circulating human currency separately.

Currency held by residents is not permanently destroyed unless explicitly removed.

Reconcile all currency accounting against authoritative persistence.

## 37. Item lifecycle accounting

Track:

- Items generated.
- Items held by humans.
- Items held by residents.
- Items held in banks.
- Items held in Market escrow.
- Items consumed.
- Items used in crafting.
- Items destroyed.
- Items lost through death.
- Items normalized through Market listings.
- Items introduced through administrative operations.
- Items recovered through approved restoration procedures.

Distinguish item sinks from currency sinks.

Permadeath equipment destruction removes items, not necessarily currency.

Market transactions transfer currency.

Market taxes remove currency.

NPC purchases remove currency when the NPC does not reintroduce that currency.

## 38. Economy simulation

Build a configurable economic simulation covering short-term and long-term behavior.

Include population scenarios such as:

- 10 active players.
- 50 active players.
- 100 active players.
- 500 active players.
- 1,000 active players.
- 5,000 active players.
- 10,000 active players.

Model:

- New player acquisition.
- Player retention.
- Active playtime.
- Progression distribution.
- Dungeon participation.
- Dungeon completion rates.
- Character mode distribution.
- Death frequency.
- Equipment destruction.
- Consumable use.
- Gathering activity.
- Crafting activity.
- Resident population.
- Resident selling activity.
- Market turnover.
- Reward completion.
- Membership participation.
- Premium pass participation.
- Direct gold purchases.
- Currency sinks.
- Wealth accumulation.
- Item supply.
- Liquidity.
- Unsold stock.

Compare time horizons:

- 30 days.
- 90 days.
- 180 days.
- One year.
- Three years.
- Five years.
- Ten years.

Compare both monthly and seasonal interpretations of the 15M/30M reward budgets.

Compare multiple dungeon currency configurations.

Include low, medium and high monetization participation assumptions.

Do not assume currency supply growth automatically causes proportional price inflation.

Where modeling prices, account for item supply, demand, wealth distribution, currency velocity and liquidity.

Clearly distinguish modeled results from measured live data.

## 39. Administrative economy dashboard

Prepare reporting infrastructure for:

- Total currency supply.
- Active human currency.
- Resident-held currency.
- Currency issuance by source.
- Currency removal by sink.
- Market turnover.
- Transaction volume.
- Wealth distribution.
- Median player wealth.
- Wealth percentiles.
- Wealth concentration.
- Item supply.
- Item destruction.
- Consumable usage.
- Resident stock.
- Farming profitability.
- Recipe profitability.
- Market spreads.
- Price shocks.
- Category-specific price indices.
- Rare item population.
- Seasonal item population.
- Abuse indicators.

Use configurable alerts for unusual behavior.

Alerts must not automatically modify economic values.

# PART VI - FINAL AUDIT DELIVERABLES

## 40. Comprehensive economic audit

Produce a complete audit from the latest integrated source and content.

Include:

1. Current build identity and configuration.
2. Approved versus experimental changes.
3. Remaining correctness findings.
4. Complete obtainable item registry.
5. Individual proposed guide prices.
6. Acquisition probabilities.
7. Acquisition-time distributions.
8. Equipment utility measurements.
9. Farming profitability by encounter.
10. Gathering profitability.
11. Crafting profitability.
12. Dungeon coin issuance.
13. Recurring reward issuance.
14. Membership scenarios.
15. Premium battle pass scenarios.
16. Resident economy impact.
17. Market liquidity.
18. Currency supply simulations.
19. Item supply simulations.
20. Long-term inflation scenarios.
21. Revenue and infrastructure scenarios.
22. Exploit and abuse review.
23. Unresolved decisions.
24. Recommended initial economy configuration.
25. Rollback and migration considerations.

Do not assign unsupported confidence to prices for which insufficient utility or acquisition data exists.

## 41. Interactive offline economy dashboard

Produce a self-contained, searchable offline HTML economy dashboard, preferably extending or complementing the existing calculator.

Include:

- Searchable complete item registry.
- Item icons where available.
- Category filters.
- Tier filters.
- Rarity filters.
- Class filters.
- Acquisition sources.
- Drop probabilities.
- Expected acquisition time.
- Acquisition-time percentiles.
- Editable guide prices.
- Gold purchase-equivalent values.
- Loot configuration comparison.
- Permadeath and Softcore comparison.
- Farming profitability calculator.
- Gathering profitability calculator.
- Recipe profitability calculator.
- Dungeon coin calculator.
- Currency issuance simulator.
- Membership simulator.
- Battle pass simulator.
- Resident economy simulator.
- Long-term supply projections.

Support export of revised configurations to CSV and JSON.

Exports must use stable item identifiers and clearly distinguish proposed values from live values.

Do not automatically apply dashboard edits to the live server.

The dashboard should allow economic decisions to be reviewed without repeatedly requesting new development-agent simulations.

## 42. Audit package consistency

Rebuild the audit package, calculator and relevant economic dashboard from the same integrated game-code and content revision.

Record:

- Source commit.
- Content hash.
- Protocol.
- Export commit if different.
- Live server commit.
- Active configuration.
- Disabled experimental configurations.
- Benchmark configuration.
- Regression results.
- Ignored tests.
- Known limitations.

Remove stale unresolved findings that have already been addressed.

Preserve historical records separately where useful.

Do not claim that an audit matches the deployed server unless game code, content and applicable configuration are verified.

## 43. Research references

Use the following references for Market architecture, economic analytics, price discovery, flipping, processing profitability and long-term economic design.

The intention is to learn from these systems, not directly copy their prices or economic restrictions.

OSRS price analytics:

https://prices.osrs.cloud/

OSRS money-making methods:

https://oldschool.runescape.wiki/w/Money_making_guide

OSRS Wiki real-time price API:

https://prices.runescape.wiki/api/v1/osrs/latest

Community analytics discussion:

https://www.reddit.com/r/OSRSflipping/comments/1bvvp65/data_analytics_and_ge_reporting_strategies_using/

Grand Exchange fundamentals:

https://poignanttech.com/2024/01/16/virtual-markets-part-one-an-introduction-to-the-grand-exchange/

High-low spreads:

https://poignanttech.com/2024/03/01/virtual-markets-part-two-market-fundamentals-and-the-high-low-spread/

Price floors:

https://poignanttech.com/2024/03/09/virtual-markets-part-three-price-floors/

Market shocks and dip detection:

https://poignanttech.com/2024/03/18/virtual-markets-part-four-shocks-and-dip-detection/

Low-effort processing:

https://poignanttech.com/2024/04/03/virtual-markets-part-five-low-effort-processing/

Spread report:

https://poignanttech.com/projects/osrs-high-low-spread-report/

Dip detection report:

https://poignanttech.com/projects/osrs-dippeditems/

Alchemy profitability report:

https://poignanttech.com/projects/osrs-alchableitems/

Processing profitability report:

https://poignanttech.com/projects/osrs-loweffortprocessing/

Do not introduce High-Level Alchemy or an NPC item-to-gold conversion mechanic simply because RuneScape uses one.

Do not adopt RuneScape's economic buy limits.

Use the research methodologies where appropriate.

# PART VII - EXECUTION ORDER

## 44. Work priorities

Execute in the following order, adjusting only where existing dependencies require it.

### Phase A - Stability

- Remaining synchronous persistence operations.
- World transition responsiveness.
- Sprite loading stutters.
- Bounded sprite caching.
- Regression testing.

### Phase B - Development tooling

- Real visual effects.
- Administrative dungeon and world editor.
- Configuration validation.
- Safe content editing.

### Phase C - Gameplay measurements

- Equipment utility measurements.
- Druid investigation.
- Bard investigation.
- Convergence candidate comparisons.
- Demon Pit candidate comparisons.
- Abyss benchmark.

### Phase D - Approved economy corrections

- Remove resident starting gold.
- Remove resident passive gold grants.
- Disable resident Market purchasing.
- Preserve legitimate resident selling.
- Separate resident accounting.
- Validate currency and item integrity.

### Phase E - Economy candidate infrastructure

- Dungeon coin drops.
- Recurring reward configuration.
- Membership configuration.
- Premium battle pass configuration.
- Individual price overrides.
- Market normalization comparison.
- Expanded economic telemetry.

Keep unapproved reward and balancing configurations disabled.

### Phase F - Economic audit

- Complete loot and acquisition analysis.
- Individual item valuations.
- Farming profitability.
- Gathering profitability.
- Recipe profitability.
- Currency issuance simulations.
- Long-term item and currency supply simulations.
- Recommended economy defaults.
- Offline economy dashboard.

### Phase G - Market analytics

- Durable completed transaction history.
- Efficient historical aggregates.
- Market spreads.
- Processing reports.
- Market shock detection.
- Administrative economic reporting.
- Public API architecture.

Reuse any existing implementation rather than rebuilding equivalent functionality.

### Phase H - Integration and validation

- Full regression.
- Transactional correctness.
- Crash recovery.
- Concurrent transaction testing.
- Private VPS deployment of approved changes.
- Backup and rollback verification.
- Consistent audit export.
- Updated calculator.
- Updated handoff.

Complete extended soak testing and real-client validation before public release.

## 45. Outstanding decisions

The following must remain configurable or explicitly unresolved until reviewed:

- Final individual item guide prices.
- Final loot probabilities.
- Final dungeon coin probabilities and quantities.
- Softcore currency multiplier.
- Monthly versus seasonal 15M/30M reward budgets.
- Final membership price and reward schedule.
- Final premium battle pass price and schedule.
- Rarity preservation on Market listings.
- Formula C activation.
- Incubator availability.
- Hatch upgrade probabilities.
- Forager adjustments.
- Resident listing strategy at higher human populations.
- Final Convergence ordinary enemy difficulty.
- Final Demon Pit ordinary enemy attack table.
- Druid adjustments.
- Bard adjustments.
- Equipment balance candidates.
- Seasonal availability decisions.
- Final tax and currency sink configuration.
- Public API activation.
- Payment processing activation.
- Public Steam release.

Do not repeatedly ask for decisions that can be evaluated through safe disabled configurations.

Prepare the evidence and recommended choices together.

## 46. Reporting

Maintain the repository handoff so another development session can resume without losing context.

Report:

- Completed work.
- Important findings.
- Approved live changes.
- Disabled experimental changes.
- Regression failures.
- Remaining risks.
- Decisions requiring approval.
- Development credit constraints.
- Relevant artifact locations.

Avoid unnecessary intermediate messages.

Do not consume substantial remaining credit repeating measurements that are already valid.

If available credit is insufficient to complete the entire directive, prioritize the earlier phases, commit and document completed work, preserve a clean repository state and leave a precise continuation plan.

The objective is not merely to pass automated tests. The objective is to establish a stable, enjoyable MMORPG with a sustainable, unrestricted, player-driven economy capable of supporting years of progression, trading, specialization and exceptionally rare rewards.

Continue development using this consolidated directive as the current source of truth.
