# Integration review 2: transition to phase 8 (Austin, 2026-12-14 11:32 UTC)

Austin's words, in full. This is the current mandate; it follows
[integration-review-2026-12-14.md](integration-review-2026-12-14.md). The work it asks for
is tracked in [roadmap.md](roadmap.md) "Register 2".

---

LotL Integration Review 2 — Transition to Phase 8

The progress through protocol 84 is accepted. Continue the existing architecture and approved roadmap.

The following decisions and requirements address the remaining outstanding work.

## 1. Equipment progression

Approve the following general identities:

* T7: Elite.
* T8: Ascendant.
* T9: Relic.
* T10: Transcendent.

These describe progression and equipment strength, not mandatory prefixes or item names. Each weapon and equipment family should retain its own naming conventions, visual identity and lore.

Proposed acquisition ranges:

* T7: Danger 11–13.
* T8: Danger 14–16.
* T9: Danger 17–19.
* T10: Danger 20 and endgame encounters.

Allow overlapping drop opportunities where appropriate.

Tier, rarity, enchantments and item identity must remain independent.

Do not make all Untiered items equivalent to T8. Assign individual power budgets based on acquisition difficulty, utility, specialization and mechanical trade-offs.

Class sets must remain viable in endgame content. Evaluate their complete effective power rather than simply their damage output. Include survivability, support, mobility, crowd control, area damage and resource efficiency.

Do not automatically increase every set to T10 strength. Balance each individually.

## 2. Build balancing

Investigate the reported Druid Staff and Bear Form interaction, Death Knight Scythe performance and Knight Hammer performance.

Measure each weapon family against:

* Single targets.
* Groups of enemies.
* High-DEF targets.
* Moving targets.
* Boss encounters.
* Short and long combat distances.
* Effective survivability.
* Ability and equipment synergy.

A slower or weaker single-target weapon is acceptable if it provides meaningful advantages elsewhere.

Three viable builds per class is a minimum initial target, not a permanent limitation.

## 3. Content identifier capacity

The increase to 250 enemy kinds and 64 dungeon kinds is accepted as an interim improvement.

Before mass content expansion, evaluate a permanent scalable identifier architecture.

Prefer at least 16-bit content identifiers with compact runtime representations where necessary.

Audit enemy, dungeon, device, projectile, effect and other extensible content registries.

Preserve existing persistent identifiers and save compatibility. Measure the network bandwidth implications rather than unnecessarily increasing every replicated field.

## 4. Convergence

Continue balancing Convergence, but do not reduce its difficulty solely to accommodate bots that cannot properly dodge telegraphs.

Improve the automated testers' ability to:

* Recognize and avoid telegraphed attacks.
* Move out of damaging ground effects.
* Maintain appropriate weapon distance.
* Prioritize objectives and vulnerable enemies.
* Coordinate healing and support.
* Use abilities and consumables intelligently.

Distinguish mechanical difficulty from excessive numerical damage.

Convergence should remain a challenging endgame dungeon with meaningful coordination requirements.

Complete the missing unique rewards using the master content catalogue as the foundation. Define their equipment slots, compatible classes, acquisition sources and unique mechanics before implementation.

## 5. Item integrity and economy

Persistent item IDs must support prevention and investigation of duplication, not merely duplicate logging.

Implement or verify:

* Globally unique item instance IDs.
* Atomic ownership transfers.
* Transaction recovery after server interruption.
* Duplicate detection across offline and online inventories.
* Market escrow consistency.
* Crafting and dismantling consistency.
* Protection against reward replay.
* Administrative audit and recovery tools.

Do not automatically destroy legitimate player items when a duplicate is detected. Quarantine suspicious instances and preserve evidence for investigation.

Blueprint unlocks through boss kills are accepted as one acquisition method. Add support for physical blueprint drops, rare recipe unlocks and tradeable blueprints where appropriate.

Keep food separate from potions and tinctures.

## 6. Permanent progression

The initial mastery bonuses are accepted as testing defaults.

Expand mastery to include meaningful class-specific challenges, achievements, titles, cosmetic rewards and collection milestones.

Preserve prestige as a separate system.

Avoid excessive permanent statistical advantages that make new players irrelevant in group content.

## 7. Phase 8 world expansion

Proceed with preparation and content tooling for Phase 8.

Implement the danger 11–20 world expansion using the approved master content catalogue.

Twenty dungeons is a target, not a maximum.

Retain existing dungeons unless there is a specific gameplay or quality reason to retire or replace them.

Preserve the Abyss as the realm-close finale.

Use reusable content definitions and existing mechanical primitives. Avoid introducing hardcoded behavior for individual enemies or equipment when the shared architecture can express it.

Include:

* Distinct regional identities.
* Appropriate enemy populations.
* Rare enemies and spawn limits.
* Flying enemies.
* Conditional portals.
* World events.
* Dungeon room graphs.
* Miniboss encounters.
* Optional objectives.
* Treasure rooms.
* Unique personal loot tables.
* Difficulty-appropriate encounter mechanics.
* Meaningful equipment and resource acquisition.

Validate each dungeon individually before considering it complete.

## 8. Artwork

Use the organized asset library and Herosmith visual direction.

Maintain consistent pixel density, perspective, character proportions, shading and icon readability.

Do not substitute mismatched artwork merely to eliminate a placeholder.

Maintain an explicit missing-art register for every unresolved sprite, animation, item icon, projectile and effect.

## 9. Testing and documentation

Update the master audit's status tables and outstanding-work register to reflect the latest commits.

Do not retain outdated "missing" classifications without clearly marking them as historical findings.

Maintain the implementation ladder:

1. Not implemented.
2. Engine foundation.
3. Content configured.
4. Automated tests passed.
5. Client rendering verified.
6. Multiplayer verified.
7. Human playtested.
8. Production ready.

Add combined integration tests covering high latency, disconnects, simultaneous boss deaths, reward replay, full instances, item transactions, effect stacking and projectile stress.

Provide a private development build for human playtesting, separate from public deployment.

Do not release publicly without my explicit approval.

Continue development without unnecessarily stopping for minor balancing decisions. Record provisional numbers and assumptions so they can be adjusted during playtesting.
