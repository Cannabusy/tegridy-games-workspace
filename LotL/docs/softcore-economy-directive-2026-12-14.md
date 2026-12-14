# Revised Softcore, Permadeath and Economy Directive (Austin, 2026-12-14 14:28 UTC)

Austin's words, in full, in answer to the refreshed master audit. This replaces the first
softcore reading (protected key-bound pack slots, a switch either way). What is built against
it is tracked in [roadmap.md](roadmap.md) "Register 3".

---

LotL - Revised Softcore, Permadeath and Economy Directive

1. Unified Economy

Do not introduce economic restrictions between Softcore and Permadeath characters.
Both character modes must participate in the same unified economy, including:

* Shared account banks.
* Shared Market listings.
* Unrestricted player-to-player trading.
* Shared crafting systems.
* Shared resources and currencies.
* Identical item definitions.
* Shared worlds, events and dungeons.

Do not introduce mode-bound equipment, separate currencies, separate Markets, trading taxes specific to character modes or artificial item transfer restrictions.
Items obtained through either character mode must have identical functionality and economic value.
I will personally rebuild Market prices, item valuations and drop rates for both character modes to establish an appropriate economic balance.
All relevant economic and reward parameters must be data-driven and configurable without requiring engine changes.

2. Character Mode Philosophy

Permadeath is the high-risk, high-reward experience.
Softcore is the lower-risk, higher-grind experience.
Softcore should provide accessibility to players who dislike permanent character loss without diminishing the accomplishments or rewards of Permadeath players.
The distinction should primarily come from death consequences and progression rates rather than restrictions on gameplay or economic participation.

3. Softcore Death Penalty

Replace the proposed protected inventory system with the following:
On death, a Softcore character retains:

* Equipped weapon.
* Equipped ability.
* Equipped armor.
* Equipped ring.
* Character level and experience.
* Consumed permanent stat upgrades.
* Character prestige.
* Account mastery and progression.

All unequipped items carried in the character's inventory are lost on death.
There are no protected inventory slots.
This includes equipment, consumables, resources, blueprints, rare drops and other carried items.
Banked items and account-level storage remain unaffected.
Death-lost items must not be recoverable through another character, another account, another player or reconnecting.
Return the character to the safezone and prevent death from being used to bypass dungeon restrictions or obtain additional encounter rewards.

4. Permadeath Death Penalty

Preserve the existing permanent character death system.
On death, the character, equipped equipment, carried inventory, character-specific stat upgrades, level and prestige are lost.
Account-bound progression, mastery, banked items, cosmetics and other permanent account unlocks remain unaffected.

5. Reward Multipliers

Retain the following provisional defaults:

* Permadeath experience: 100%.
* Permadeath rare loot: 100%.
* Softcore experience: 50%.
* Softcore rare loot: 25%.

These are initial testing values, not finalized balancing decisions.
Implement independently configurable reward multipliers for both character modes.
Allow individual reward categories to override global multipliers, including:

* Experience.
* Ordinary equipment.
* Rare equipment.
* Untiered equipment.
* Set equipment.
* Stat elixirs.
* Forge Plans.
* Gathering resources.
* Boss materials.
* Event rewards.
* Currency.
* Quest rewards.
* Seasonal rewards.

Guaranteed rewards and essential progression unlocks must not accidentally become probabilistic due to loot multipliers.
Avoid applying the same multiplier multiple times during reward calculation.

6. Economy Configuration

Prepare the economy for a comprehensive manual balancing pass.
Provide centralized configuration or administrative editing tools for:

* Item base values.
* NPC purchase prices.
* NPC sale prices.
* Market reference prices.
* Market fees.
* Individual enemy drop tables.
* Boss drop tables.
* Character mode reward multipliers.
* Resource production rates.
* Crafting costs.
* Blueprint acquisition rates.
* Currency sources and sinks.

Do not automatically finalize prices or drop rates.
Preserve the ability to adjust these values independently.

7. Economic Telemetry

Track economic activity by character mode without restricting participation.
Record:

* Currency generated per hour.
* Currency removed per hour.
* Items generated.
* Items destroyed through death.
* Items destroyed through crafting and scrapping.
* Rare equipment acquisition rates.
* Average dungeon completion times.
* Death frequency.
* Market transaction volume.
* Item supply.
* Resource production.
* Average character progression time.

Exclude administrative free-shop activity, god-mode testing and artificially generated items from legitimate economy statistics.
These statistics will be used to manually balance the unified economy.

8. Insurance Agent

Retain the one-time conversion from Permadeath to Softcore.
Conversion is irreversible.
Softcore characters cannot become Permadeath characters.
Record the conversion in character history and prevent converted characters from qualifying for future Permadeath-specific competitive records.
Do not restrict access to existing legitimately acquired items following conversion.

9. Validation

Test both death systems against:

* Simultaneous lethal damage.
* Equipment swapping during death.
* Inventory transfers during death.
* Disconnecting during death.
* Server interruption during death.
* Item duplication.
* Reward replay.
* Insurance conversion.
* Shared bank access.
* Cross-mode trading.
* Market transactions.
* Persistence and recovery.

All death-related item removal and character persistence must be server-authoritative and transactional.
Continue Phase 8 under these revised decisions. Do not introduce economic segregation between character modes.

---

## Clarification (Austin, 2026-12-14 14:29 UTC)

Clarification: The latest Revised Softcore, Permadeath and Economy Directive is an amendment to Integration Review 3, not a replacement for the entire review or previously approved roadmap.
Where the two documents conflict, the latest directive takes precedence, specifically regarding Softcore death penalties, experience and loot multipliers, unrestricted cross-mode trading, shared banking, the unified economy and my intention to manually rebalance all item prices and drop rates.
All other requirements from Integration Review 3 remain applicable, including:

* Potion of Recall validation and restrictions.
* Six unique boss reward mechanics.
* Forge Plan and blueprint expansion.
* Permanent mastery, feats, cosmetics and prestige.
* Convergence objectives and encounter balancing.
* Preservation and improvement of existing dungeons.
* Phase 8 world expansion across all twenty danger levels.
* Distinct regional and dungeon gameplay identities.
* World capacity and multiplayer load testing.
* Server-authoritative crafting and hatching timers.
* Aim assist and accessibility configuration.
* Complete artwork and animation requirements using the Herosmith visual direction.
* Comprehensive item integrity, duplicate detection and transaction recovery.
* Combined integration testing and multiplayer validation.
* Administrative testing exclusions from legitimate economic statistics.
* Documentation, implementation audits and outstanding-work tracking.
* No public production deployment without my explicit approval.

Merge both directives into one authoritative implementation document and outstanding-work register. Remove superseded decisions and resolve contradictions in favor of the latest directive.
Do not discard previously approved requirements, reset the roadmap, duplicate existing systems or unnecessarily rebuild completed functionality.
Continue Phase 8 development under the consolidated requirements.

(Integration Review 3 is in [integration-review-3-2026-12-14.md](integration-review-3-2026-12-14.md); the two are merged in [consolidated-requirements.md](consolidated-requirements.md).)
