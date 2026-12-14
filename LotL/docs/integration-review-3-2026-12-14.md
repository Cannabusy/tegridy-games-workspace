# LotL Integration Review 3 - Phase 8 Authorization and Design Decisions (Austin, 2026-12-14)

Austin's words, in full. He posted them to the development thread at 14:31 UTC as "the
earlier notes", after the [Revised Softcore, Permadeath and Economy Directive](softcore-economy-directive-2026-12-14.md)
(14:28 UTC), which **amends** this review: where the two differ, the directive wins (softcore
death penalty, experience and loot multipliers, unrestricted cross-mode trading, shared
banking, the unified economy, his own rebalance of prices and drop rates). The merged
requirements and the register are in [consolidated-requirements.md](consolidated-requirements.md).

---

The progress recorded through protocol 94 is accepted. Continue the approved roadmap and begin Phase 8 content expansion.
The following decisions address the outstanding questions in the latest master audit.

1. Softcore and Permadeath

Approve both character modes.
Retain the proposed equipped gear protection, 12 protected inventory slots and 8 unprotected inventory slots for Softcore.
Use the following provisional testing multipliers:

* Softcore experience: 75% of Permadeath.
* Softcore rare loot: 50% of Permadeath.

These are balancing defaults, not permanent values.
Do not automatically apply the rare loot penalty to every quest reward, resource, guaranteed reward or progression unlock. Define the affected reward categories explicitly.
The one-time Insurance Agent conversion is approved from Permadeath to Softcore only.
Softcore characters must never convert back to Permadeath.
Add clear character mode indicators to character selection, player inspection, nameplates, records and relevant leaderboards.
Separate competitive records and achievements where character mode materially affects difficulty.
Investigate the economic consequences of shared trading, banking, Market access and account progression between the two modes.
Do not introduce unrestricted economic interactions between modes without evaluating whether they undermine Permadeath risk and item value.
Preserve shared multiplayer worlds where practical.
Test inventory protection, death, disconnects, simultaneous damage, conversion and transaction recovery.

2. Potion of Recall

Approve 25K as a provisional shop price.
Recall must validate its destination on the server.
Prevent recall into expired, completed, full or otherwise inaccessible instances.
Prevent bypassing encounter restrictions, dungeon objectives, combat restrictions and reward eligibility.
Recall must not create additional boss reward rolls or permit unlimited retries that invalidate encounter difficulty.

3. Unique rewards

Approve the equipment classifications:

* Vial of Black Rot: Assassin poison.
* Event Horizon: Staff.
* Realitybreaker: Greatsword.
* The Origin: Mage orb.
* Mantle of Creation: Robe.
* Architect's Seal: Universal ring.

Review their existing mechanical definitions against these proposed identities:
Vial of Black Rot: contagious poison with limited propagation on infected enemy deaths.
Event Horizon: converging celestial projectiles and a singularity near maximum range.
Realitybreaker: heavy sweeping attacks with delayed dimensional fractures.
The Origin: temporal anomaly, enemy control and appropriate boss vulnerability effects.
Mantle of Creation: accumulated mana expenditure triggers a protective pulse.
Architect's Seal: reduced-strength ability echoes with strict internal cooldowns and recursion prevention.
Retain existing implementations where they already provide a stronger mechanical identity.
Document the final mechanics, statistics, compatible classes, acquisition sources and balance budgets.
The current 0.6% individual drop rates are accepted only as testing defaults.
Evaluate expected acquisition time in both character modes.
Consider alternative long-term acquisition methods through crafting, rare materials, boss tokens and duplicate dismantling without making direct drops irrelevant.

4. Forge Plans

Approve physical blueprint drops, tradeable plans and exclusive recipe unlocks.
The 0.4% drop rate and 60M stock price are provisional.
Measure actual gold production, gold sinks, resource production, recipe costs and acquisition time before finalizing these values.
Expand the blueprint-exclusive recipe catalogue beyond Event Horizon.
Blueprints should provide meaningful reasons to participate in gathering, crafting, trading and dungeon progression.

5. Mastery and prestige

Approve the current five mastery stat rewards.
Keep mastery permanent, account-bound and class-specific.
Preserve prestige as a separate character-specific system.
Use +5 HP/MP per corresponding prestige investment as a provisional testing value.
Expand mastery beyond statistics through:

* Class-specific combat challenges.
* Support challenges.
* Boss and dungeon accomplishments.
* Collection milestones.
* Survival accomplishments.
* Titles.
* Cosmetic appearances.
* Cosmetic ability effects.

The existing 47 feats and 31 titles are accepted as an initial foundation.
Avoid excessive permanent statistical advantages.

6. Convergence

Do not reduce Convergence difficulty solely because automated testers struggle with it.
Wait for human playtesting before major numerical reductions.
Implement a distinctive dungeon objective.
Investigate dimensional anchors that influence the final encounter by suppressing hazards, stabilizing areas or providing temporary safe zones.
Optional harder encounter variants may reward parties that deliberately leave selected anchors unstable.
Ensure the encounter remains mechanically challenging rather than merely a numerical damage and health check.
Continue improving automated testers, including stagger-window burst damage and consumable usage.

7. Existing dungeons

Do not automatically retire existing dungeons.
Fill the missing danger levels first, then bring existing dungeons up to an appropriate standard individually.
Do not force complicated objectives into every beginner dungeon.
Early dungeons should be accessible, readable and relatively quick.
Increase encounter complexity throughout the danger progression.
Preserve the Abyss as the realm-close finale.
Twenty dungeons remains an initial content target, not a maximum.

8. Phase 8 authorization

Proceed with the twelve missing danger levels using the master content catalogue.
Build each region and its dungeon as a coherent gameplay unit.
Each region should include appropriate:

* Terrain and environmental identity.
* Enemy populations.
* Distinct enemy behaviors.
* Rare enemies.
* Spawn caps.
* World events.
* Conditional portals.
* Resource nodes.
* Dungeon acquisition sources.
* Unique rewards.
* Minibosses and bosses.
* Optional encounters.
* Appropriate environmental hazards.

Avoid creating reskinned copies of existing encounters.
Use the content validation report, automated gameplay simulations and appropriate difficulty standards for every region and dungeon.
Maintain performance budgets for projectiles, enemies, devices, effects and network replication.

9. World capacity

Do not select an arbitrary permanent world population cap.
Build representative load tests measuring:

* Server tick duration.
* CPU and memory usage.
* Network bandwidth per player.
* Interest management.
* Entity replication.
* Projectile replication.
* Large boss encounters.
* Simultaneous dungeon instances.
* Database and persistence throughput.
* Connection and disconnection bursts.

Use the results to establish safe world population limits.
Distinguish total connected world population from the number of players occupying one active combat area.
Keep capacity configurable.

10. Timers and accessibility

Implement actual server-authoritative hatch and crafting station timers where appropriate.
Persist their completion timestamps and handle offline progression consistently.
Avoid requiring players to remain online simply to wait for timers.
Keep aim assist optional and configurable. Default it off for conventional mouse-and-keyboard aiming unless accessibility or input-device testing establishes a better default.
Preserve accessibility settings for visual and control effects.

11. Artwork

Expand the missing-art register beyond equipment items.
Include:

* All twenty playable classes.
* Directional animations.
* Equipment-dependent attack animations.
* Enemy sprites.
* Boss sprites.
* Druid transformations.
* Summons and devices.
* Sheath icons.
* Projectile effects.
* Status effects.
* Terrain.
* Dungeon props.
* Food icons.
* Portal artwork.

Use the organized asset archives and Herosmith visual direction.
Do not substitute visually incompatible artwork merely to eliminate missing assets.
Prioritize real character sprites and coherent animations.

12. Item integrity

Complete duplicate scanning across every persistent item location, including Graveyard and mail where they store actual item instances.
Complete client instance identifier support where required.
Test server interruption during:

* Market purchases.
* Market cancellation.
* Crafting.
* Inventory transfers.
* Bank transfers.
* Death.
* Insurance conversion.
* Reward distribution.
* Multi-account save transactions.

Verify recovery without item duplication, item loss or incorrect ownership.
Preserve suspicious items in quarantine with sufficient evidence for investigation.

13. Combined integration testing

Complete the combined integration suite.
Include high latency, disconnects, simultaneous boss deaths, full instances, effect stacking, equipment swapping, reward replay, projectile stress, Softcore deaths, Recall, item transfers and server crash recovery.
Continue distinguishing automated tests, client rendering, multiplayer verification, human playtesting and production readiness.

14. Deployment

Continue using the existing test server for development and human playtesting.
A separate deployment is not required immediately unless the existing test environment becomes unsuitable.
Maintain compatible saves and rollback procedures.
Restrict admin free shop and god mode to authorized development accounts and exclude their activity from legitimate economy statistics, competitive records and progression where appropriate.
Do not publicly release the overhaul without explicit approval.

15. Documentation

Maintain the outstanding-work register.
Update current phase summaries to match the latest implementation entries.
Clearly label historical findings and superseded decisions.
Continue documenting commit hashes, protocol changes, test results, provisional balancing values and unresolved limitations.
Do not stop development unnecessarily for minor naming or balancing decisions. Use reasonable provisional defaults and document them.
Proceed with Phase 8 while continuing integration, artwork and gameplay validation in parallel.
