# Austin's directive, 2026-12-19 18:08 UTC (word for word)

Register rows PRR-001..012. Phase report: [production-readiness-report.md](production-readiness-report.md).

---

LotL - Autonomous Pre-Alpha Production Readiness and Polish Phase

I will be working on other projects and may be unavailable for manual gameplay testing or frequent design decisions over the next several days.

I want development of LotL to continue independently during this period. We are transitioning into a comprehensive production readiness, quality assurance, mechanical consistency, infrastructure and polish phase.

1. Establish the baseline

* Review the entire current repository, documentation, previous audits, accepted directives, pending changes and existing development tools.
* Establish the exact current commit, protocol, deployment state and feature flag configuration.
* Verify all previously approved changes and identify anything awaiting review or deployment.
* Run the complete regression suite and establish reproducible baseline measurements.
* Create a prioritized development backlog with dependencies and acceptance criteria.
* Do not assume a feature is missing without inspecting its existing implementation.

2. Preserve established design decisions

The current economy, equipment valuations, UT rarity categories, loot distribution, forging requirements and progression philosophy must remain intact.
Do not make speculative balancing changes without human gameplay evidence or my explicit approval.
Preserve all existing approved decisions concerning Softcore, Permadeath, teleportation, PvP removal, Market freedom, gold acquisition, item rarity and production chains.
Do not introduce artificial economic restrictions, new currency faucets, NPC equipment buyback systems or monetization changes.
Do not deploy unapproved changes to the live private server.

3. Automated gameplay quality assurance

Develop or extend automated gameplay agents capable of exercising the same legitimate gameplay pathways as real players.
Implement behavioral profiles representing beginners, casual players, experienced players, hardcore players, gatherers, merchants, completionists and adversarial clients.
Test complete character lifecycles from account creation through progression, combat, equipment acquisition, dungeons, gathering, crafting, forging, trading, death and recovery.
All destructive, economic and adversarial simulations must occur in isolated test environments.
Existing restrictions on live-server bots remain in effect.
Generate measurable reports covering progression bottlenecks, deaths, resource consumption, equipment acquisition, failed interactions, inaccessible content and mechanical inconsistencies.

4. Server reliability and security

Perform a comprehensive audit of:

* Network protocol validation.
* Server-authoritative gameplay.
* Persistence and transaction atomicity.
* Character and item duplication.
* Currency creation and destruction.
* Crash recovery.
* Reconnection behavior.
* High latency, jitter and packet loss.
* Concurrent transactions.
* Malformed and unauthorized requests.
* Memory growth and resource cleanup.
* World and dungeon lifecycle management.
* Database integrity.
* Backup and restoration procedures.

Conduct sustained mixed-gameplay load and soak testing, including 24-hour and 72-hour tests where practical.
Compare results against established performance baselines and investigate regressions.
Prioritize reliability and correctness over arbitrary increases in simulated player counts.

5. Client and UI/UX polish

Audit every existing interface and gameplay interaction.
Improve consistency, responsiveness, readability, accessibility, error handling and visual feedback.
Review inventory management, equipment comparison, Market interfaces, trading, character selection, crafting, forging, storage, social features, settings, HUD elements and navigation.
Validate different resolutions, UI scales, long text, large currency values, empty states and full inventories.
Reuse existing assets and visual conventions. Do not undertake a complete artistic redesign without approval.
Profile client performance and address demonstrated bottlenecks.

6. Gameplay consistency

Perform a comprehensive mechanical audit of every class, ability, weapon family, equipment category, enemy, boss, dungeon and event encounter.
Identify:

* Mechanical defects.
* Inconsistent behavior.
* Redundant mechanics.
* Inaccessible content.
* Unintended exploits.
* Unavoidable damage.
* Poor telegraph readability.
* Invalid progression requirements.
* Broken or misleading tooltips.
* Missing or incorrect assets.
* Unnecessary mechanical overlap.

Fix reproducible implementation defects.
Document proposed balance adjustments, substantial class redesigns and encounter reworks separately for my approval.
Do not change established drop rates or item valuations simply because an automated simulation suggests a different result.

7. New player experience

Audit the complete experience of a player who has never played LotL.
Review character creation, class selection, death mode explanations, movement, combat, equipment, progression, missions, danger levels, gathering, storage, trading and crafting.
Identify unclear mechanics, missing explanations, confusing interfaces and progression blockers.
Improve onboarding using existing systems and nonintrusive guidance wherever possible.
Avoid mandatory lengthy tutorials or unnecessary restrictions on experienced players.

8. Production infrastructure

Audit and improve existing administrative, moderation, telemetry, diagnostic and live operations systems.
Ensure appropriate capabilities exist for account inspection, item tracking, economic investigation, server maintenance, announcements, event management, incident recovery and administrative auditing.
All privileged operations must be permission-controlled, validated and logged.
Improve operational visibility without introducing unnecessary restrictions on legitimate player activity.

9. Development tools

Review existing internal development tools and identify opportunities to reduce future development overhead.
Prioritize tools for item definitions, loot tables, enemy configuration, boss attack patterns, dungeon validation, quests, sprite validation, automated testing and build distribution.
Extend existing tools before creating replacements.
All tools must use the authoritative game data and avoid maintaining conflicting secondary definitions.

10. Distribution readiness

Prepare the project for eventual Steam distribution.
Review packaging, clean installation, dependency management, protocol compatibility, build versioning, crash reporting, configuration persistence and first-launch behavior.
Do not publish anything, activate payments or modify external production services without authorization.

11. Autonomous decision-making

You are authorized to independently:

* Fix reproducible bugs.
* Improve test coverage.
* Improve diagnostics and documentation.
* Refactor demonstrably problematic implementation details.
* Improve UI consistency without changing the established artistic direction.
* Optimize measured performance bottlenecks.
* Improve development and administrative tooling.
* Add missing validation and security protections.
* Implement noncontroversial quality-of-life improvements that preserve established mechanics.

You are not authorized to independently:

* Redesign the economy.
* Change fundamental gameplay mechanics.
* Rebalance classes, loot, equipment or progression based solely on assumptions.
* Remove existing content or legitimate player data.
* Activate monetization.
* Deploy unapproved changes to the live server.
* Introduce major new dependencies or architectural replacements without justification and approval.

If a task requires a subjective design decision, document the problem, provide alternatives and continue with unrelated work instead of blocking the entire development phase.

12. Reporting and acceptance criteria

Maintain a continuously updated production readiness report containing:

* Current commit and protocol.
* Completed tasks.
* Pending tasks.
* Reproducible defects discovered.
* Fixes implemented.
* Regression test results.
* Before-and-after performance measurements.
* Known limitations.
* Risks and unresolved issues.
* Changes requiring my approval.
* Changes requiring human gameplay validation.
* Deployment and rollback status.

Work in small, independently reviewable commits.
Preserve reproducible baselines and rollback capability.
Use evidence rather than assumptions. A passing automated test is not proof that a mechanic is enjoyable or economically balanced.
The objective of this phase is not to maximize the number of new features. The objective is to make LotL substantially more reliable, polished, maintainable, secure and ready for external human playtesting.
Continue working through independent tasks while I am unavailable. Consolidate nonurgent questions into a decision queue rather than repeatedly interrupting development.
At the conclusion of this phase, provide a comprehensive production readiness assessment and a prioritized human playtesting checklist.
