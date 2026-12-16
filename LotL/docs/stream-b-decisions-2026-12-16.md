# Austin: Stream B economy decisions (2026-12-16 22:19 UTC)

Word for word. Register rows SB-01 to SB-08 track it. Approval = implement and test; activation only after combined validation and reviewer review.

---

LotL - Stream B Economy Decisions and Integration Approval
I have reviewed the CD-02 through CD-05 report, including the updated DR-12 dungeon measurements.
I approve the following design directions for implementation and testing.
1. Apply UT acquisition categories to all 174 items
Yes. Apply the acquisition-time categories to both the 49 newly assigned items and the 125 existing home-source items.
Use the following provisional mean acquisition-time targets for specific Rare-quality UT items:

* Accessible: 5-20 active hours.
* Uncommon: 20-50 active hours.
* Rare: 50-150 active hours.
* Exceptional: 150-350 active hours.
* Mega-rare: 350-1,000 active hours.
* Mythical: 1,000-3,000+ active hours.

Do not assign categories uniformly or randomly.
Evaluate every item's actual utility, standalone effectiveness, set bonuses, class compatibility, competing equipment, source difficulty and alternative acquisition methods.
Equipment set components should have reasonably consistent acquisition difficulty unless a meaningful difference is justified.
Calculate complete-set acquisition times, including duplicate drops and overlapping loot pools.
Distinguish mean, median, p90 and p99 acquisition times. Do not mix mean target categories with median measurements without explicitly identifying the difference.
Preserve existing equipment identities and the content freeze.
Use the updated measured dungeon clear rates, including different group sizes, failed attempts, preparation, travel and realistic group availability.
Preserve additional scarcity for Legendary and Divine UT variants.
2. Boss loot redistribution
Approve option B+C as the preferred candidate.
Dungeons should provide approximately 1.25x the generic Legendary and Divine equipment rewards per active hour compared with open-world farming at equivalent danger.
Exclusive dungeon loot, plans and coin stacks should remain additional incentives.
Implement the proposed danger-specific boss rarity multipliers and corresponding open-world rarity reductions behind a reversible candidate flag.
However, supply neutrality must not be assumed solely from a 50/50 activity distribution.
Model at least the following open-world/dungeon activity distributions:

* 100/0.
* 75/25.
* 50/50.
* 25/75.
* 0/100.

Evaluate different group sizes, class compositions, clear rates and player progression stages.
Account for the increased attractiveness of dungeon farming after the changes.
Verify that event bosses, Abyss finale rewards, exclusive UT rows and other special reward tables are not unintentionally multiplied.
Do not make ordinary open-world farming irrelevant.
3. Forge rarity progression
Approve F1 as the preferred candidate.

* Rare to Legendary requires one Divine Catalyst.
* Legendary to Divine requires three Divine Catalysts.
* Upgrade success remains guaranteed.
* Catalysts remain generic and tradeable.
* Existing gathering rates, station costs and lower rarity upgrade requirements remain unchanged.

Target the reported endgame median acquisition times of approximately 18-27 hours for Legendary and 91-114 hours for Divine equipment.
Do not introduce upgrade failure chances, equipment destruction or gambling-style crafting mechanics.
Account for the interaction between the boss rarity redistribution and Divine Catalyst probabilities.
The proposed compensation from CATALYST_X 3 to 6 is acceptable if it preserves the intended acquisition rate.
Prefer independently configurable catalyst probabilities so future equipment rarity adjustments cannot accidentally change forging progression.
Evaluate combined catalyst supply and demand across all tiers, player progression stages and legitimate Market trading.
Confirm that catalysts do not become disproportionately restrictive for intermediate players or eliminate the meaningful progression difference between equipment tiers.
Preserve the existing deployed gathering and crafting requirements unless evidence identifies a specific problem.
4. Combined economy validation
Evaluate CD-02, F1 and B+C together rather than treating them as independent changes.
Include:

* Direct equipment drops.
* Exclusive UT acquisition.
* Forged equipment.
* Catalyst supply and consumption.
* Item destruction and consumption.
* Permadeath and Softcore differences.
* Legitimate player trading.
* Resident item supply.
* Complete equipment-set acquisition.
* Group and solo farming efficiency.

Recalculate total equipment supply and rarity distribution after combining the candidates.
Verify that alternate acquisition paths do not undermine the intended scarcity.
5. Item valuation registry
Recalculate the entire item valuation registry after all 174 UT items have been categorized and the combined loot and forge candidates have been evaluated.
Keep the revised guide values and uncapped-value candidate inactive pending review.
Do not calculate prices solely from acquisition time.
Consider actual utility, substitute equipment, crafting alternatives, liquidity, player purchasing power, circulating gold and expected demand.
Review the remaining Beyond Mythical valuations individually, including Divine Riftreaver.
Do not introduce artificial Market price floors, ceilings or buy limits.
Maintain the distinction between estimated guide prices and actual completed player transactions.
Update the existing dashboard, acquisition calculator and valuation CSV rather than creating redundant tools.
6. Dungeon coin telemetry
The new telemetry is approved.
Have the reviewer pull the actual live economy and currency logs when sufficient representative gameplay exists.
Report actual versus expected coin issuance, by danger and mode.
Distinguish rolled gold, collected gold, expired or abandoned stacks and actual minted currency after mode multipliers.
Confirm residents and administrative testing remain excluded from human economy measurements.
Keep Table B active unless a verified integrity or issuance problem requires intervention.
Do not rebalance it based on a statistically insignificant number of clears.
7. Dungeon gameplay and DR-12
Investigate the inability of the modeled four-player group to complete Convergence.
Determine whether this reflects intended encounter difficulty, group-size requirements, class composition, benchmark-controller limitations or excessive encounter damage.
Do not automatically nerf Convergence.
Continue the outstanding Druid and Bard investigations, endgame build evaluations, dungeon quality improvements and existing gameplay requirements.
The piercing re-hit correction must be included in all subsequent relevant combat and encounter measurements.
8. Implementation and release
These decisions approve the design direction and implementation of the candidates.
Complete the combined validation and independent review before activating the revised UT rates, boss rarity redistribution and F1 forge requirements.
Consolidate compatible protocol changes into one release where practical.
Continue approved UI, technical art and gameplay work concurrently.
Do not activate revised guide prices, seasonal gold rewards or monetization.
Preserve existing saves, legitimately acquired items and progression.
No public release is authorized.
At the next review, provide the combined candidate results, updated valuation registry, specific-item acquisition analysis, complete-set acquisition estimates, catalyst supply analysis and any remaining decisions that genuinely require my input.
Do not repeat unrelated audits or regenerate unchanged documentation.
Proceed.
