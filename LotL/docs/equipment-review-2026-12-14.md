# Equipment architecture review (Austin, 2026-12-14)

Austin's PDF answer to Claude's proposal "LotL equipment architecture: current and proposed"
(https://claude.ai/artifact/DMGwYrJPjM7xaFCFMKXe5H), as plain text (pictures left out; the PDF is
in project files `reference/`). It APPROVES all three changes with amendments. Section 6 is the
directive. Read with [directive-2026-12-13.md](directive-2026-12-13.md) and
[content-design-2026-12-14.md](content-design-2026-12-14.md).

Checked against the code by Claude the same day:

- **Ability families**: there are 21 in code, of which 2 are retired (Bolt Case, Riot Shield)
  and 19 are worn by the 20 classes: Necromancer and Death Knight share Skull, Paladin has
  Relic. So "one family per class" is 19 families for 20 classes; nothing to migrate. The
  content design's Death Knight "Relics" are item names inside Skull.
- **Item ids**: a tiered family takes 8 ids, not 11 or 44: T0-T6 have an id each, T7-T10 ride
  on the T6 id through the tier byte, and the 8th id carries the family's untiered items
  through the same byte. Four new families = 32 ids, as the proposal said. Ids in use are
  about 450 of 2,048 (the proposal's "about 560" was an overestimate). Capacity is still to be
  reviewed before the content expansion, as the review asks: every untiered and set item needs
  to become its own definition, which the tier-byte trick will not carry for hundreds of items.

```text
LotL | Equipment architecture review
 Decision brief and development directive • December 2026

 Review of the supplied nine-page LotL equipment architecture: current and proposed. Recommendation:
 approve all three major changes, with corrections and additional requirements before implementation.
 Preserve accessibility while increasing meaningful equipment choices.

 1. Proposed weapon families
   Family                      Decision                        Reason

   Axe                         Approve                         Heavy cleaving and crowd damage

   Hammer                      Approve                         Armor breaking and impact damage

   Scythe                      Approve                         Returning attacks and sweeping damage

   Shotgun                     Approve                         High-risk close-range burst

   Crossbow                    Approve revival                 Precision, penetration and slower attacks

   Greatsword                  Approve expansion               Heavy melee with extended reach

   Blade                       Keep retired                    Insufficient mechanical distinction

   Baton                       Keep retired                    No current class requires it

 Agree with the distinction on source page 4 between families and individual variants. Revolvers, machine guns
 and throwing knives can have distinct mechanics without separate equipment families.

 2. Class compatibility
 Approve the proposed table, with Rogue Crossbow and Assassin Katana as additional options to investigate.
 These could support ranged stealth infiltration and aggressive poisoned melee respectively.

   Class                                      Recommended weapons

   Rogue                                      Dagger, Crossbow

   Wizard                                     Staff, Wand

   Priest                                     Wand, Staff

   Warrior                                    Sword, Axe, Greatsword

   Assassin                                   Dagger, Katana

   Necromancer                                Staff, Scythe

   Mage                                       Staff, Wand

   Witch                                      Dagger, Wand

   Sorcerer                                   Wand, Staff

   Ninja                                      Katana, Dagger
   Class                               Recommended weapons

   Bard                                Bow, Crossbow

   Summoner                            Wand, Staff

   Samurai                             Katana, Greatsword

   Druid                               Wand, Staff

   Soldier                             Rifle, Shotgun

   Sheriff                             Pistol, Rifle, Shotgun

   Archer                              Bow, Crossbow

   Knight                              Sword, Hammer

   Paladin                             Sword, Hammer, Greatsword

   Death Knight                        Greatsword, Scythe, Sword

 Every class would have at least two compatible families if the two experimental additions pass testing.

 3. Ability architecture
 Retain class-specific ability families while allowing individual items to define fundamentally different behaviors.
 Separate five properties:

                                                        Equipment slot
                                                             Ability

                                                        Ability family
                                                        Soldier / Grenade

                                                          Item kind
                                                         Tactical beacon

                                                        Individual item
                                                 Vanguard Command Beacon

                                                 Behavior components
                                                 Area buff + timed deployment

 This prevents an ability from being restricted to grenade behavior simply because its internal family is called
 Grenade.

 4. Important issues overlooked
 Item ID capacity
 Source page 8 reports 11-bit IDs (2,048 possible identifiers), about 560 used, and estimates 32 IDs for four
 new families. Four complete T0-T10 ladders require 44 definitions before UTs and sets, assuming one ID per
 tier.

 Current utilization: 560 / 2,048 (27.3%)

 11-bit capacity: 2,048                                       16-bit capacity: 65,536

 Investigate expanding the identifier space while the protocol is already changing. The reference contains
 thousands of item definitions; equipment, consumables, resources, cosmetics and seasonal content could
 exceed the current limit.

 Ability compatibility discrepancy
 The proposal describes 21 class-specific ability families, but its current table shows Necromancer and Death
 Knight sharing Skull, and Paladin using Relic. Reconcile this against the actual code before migration.

 Equipment swapping exploits
 • Swapping equipment while abilities remain active.

 • Summons persisting after the originating item is removed.

 • Changing equipment to bypass cooldowns.

 • Transformation stats and equipment changes.

 • Stacking set bonuses through rapid swapping.

 • Weapon-dependent ability damage.

 • Maximum projectile and proc counts.

 Solve these at the engine level rather than individually for every item.

 Alternative weapons should appear earlier
 Source page 7 suggests midgame drops. Introduce alternative families around T2-T3 so players discover their
 preferred playstyle before investing heavily.

 Preserve the Abyss
 Source page 2 retains the Abyss as the realm-close finale. The Convergence and Architect should remain
 separate pinnacle dungeon content.

 5. Additional equipment progression requirements
   Content                                              Initial target            Long-term target

   Active weapon families                               14                        Expand as justified

   Tiered weapons                                       154                       154+

   Untiered weapons                                     42                        140+

   Untiered abilities                                   60                        200+
   Content                                           Initial target              Long-term target

   Untiered armor                                    30                          90+

   Untiered rings                                    20                          100+

   Class-specific sets                               20                          60+

   Shared equipment sets                             12                          40+

   Dungeons                                          20                          60+

   Viable builds per class                           3                           6+

 These are development-lifetime goals, not immediate release requirements or existing counts. The 154 tiered
 weapons assume 14 families with 11 tiers each.
 6. Development directive
 Equipment Architecture Proposal - Approval and Amendments

 I approve the overall proposed equipment architecture overhaul, including all three primary changes.

 Weapon families
 • Approved: Axe, Hammer, Scythe, Shotgun, Crossbow revival and expanded Greatsword compatibility.

 • Blade and Baton may remain retired, provided existing items and their value are preserved.

 • Dual daggers, throwing knives, revolvers, pistols, machine guns, lever-action rifles and other variants do not
 necessarily require separate families. Individual item definitions should provide their mechanical differences.

 Class compatibility
 • Approve the proposed table with Rogue: Dagger and Crossbow; Assassin: Dagger and Katana as additional
 changes to investigate.

 • Every class should have multiple meaningful playstyles. Test these additions rather than forcing them if they
 negatively affect identity or balance.

 • Paladin may start with Sword and retain Hammer and Greatsword. Sheriff may use Pistol, Rifle and
 Shotgun.

 • Preserve existing equipped items and saved character data.

 Ability architecture
 • Approve retaining existing ability families with multiple item kinds and independently defined behaviors.

 • Item names, kinds, families, class compatibility and runtime behavior must remain separate concepts. Do
 not restrict functionality because of a family name.

 • Soldier must support grenades, chained explosions, tactical beacons, group support, drones and other
 military equipment.

 • Summoner must support equipment-specific minion archetypes and behaviors.

 • Druid must support one animal transformation per equipped transformation ability, with additional
 non-transformation abilities where appropriate.

 • All other classes should receive meaningful variants from the master content catalogue.

 • Verify ability family count and resolve the Paladin Relic and shared Necromancer/Death Knight Skull
 discrepancy before migration.

 Armor and rings
 • Approve retaining Robe, Leather and Plate.

 • Introduce meaningful armor passives, stat distributions and synergies without unnecessary categories.

 • Rings remain universally compatible and provide build specialization.

 Item definitions and content tooling
 • Every item must have an independently configurable definition. Tiered items may inherit generated defaults;
 UT and set items must override them.

 • Support projectile count, spread, trajectory, speed, lifetime; attack cadence, damage, range; piercing and
 returning projectiles; area attacks and persistent hazards; status effects and immunities; conditional damage
 and healing; mana and cooldowns; summons, transformations and deployables; passive effects and proc
 conditions; internal cooldowns and stacking; set membership and thresholds; acquisition and recipes; class
 and equipment compatibility.

 • Build reusable mechanical components rather than hardcoding every unique item. The developer item editor
 should preview and test these mechanics.

 Identifier capacity
 • Review the 11-bit limitation before content expansion. Four new T0-T10 families require 44 definitions, not
 32, assuming individual IDs per tier.

 • Investigate at least 16-bit IDs or an alternative with sufficient capacity without unnecessary network traffic.

 • Audit serialization, packets, database storage, inventory encoding, Market offers, bank storage and save
 compatibility. Never renumber existing persistent IDs.

 Equipment swapping and exploit prevention
 • Define authoritative rules for equipment changes during active abilities, persistent summons and
 deployables, transformation interactions, cooldown preservation, set bonus activation/removal, passive
 snapshots, weapon-dependent scaling, recursive proc prevention and projectile/summon/effect limits.

 • Prevent swapping from bypassing costs, cooldowns, restrictions or damage budgets.

 Balance and progression
 • Do not make every UT a direct upgrade. Most should be sidegrades, specialized builds or situational
 advantages; exceptional rare upgrades are acceptable.

 • Balance practical damage using range, defense, accuracy, projectile count, cadence, status effects and
 ability uptime.

 • Evaluate support through meaningful contribution rather than damage alone.

 • Introduce alternative families around T2-T3 rather than exclusively midgame. Avoid excessive dilution of
 useful loot.

 • Maintain permanent class mastery and account progression.

 World and dungeon architecture
 • Preserve the Abyss as the realm-close finale. Convergence and Architect remain separate pinnacle content.

 • Maintain approved Danger 1-20 progression and procedural dimension settings. Use the master catalogue
 as inspiration and expand where beneficial.

 Artwork
 • Cross-reference organized asset archives before declaring artwork missing. Use Herosmith Unlimited as
 primary character art direction.

 • Maintain perspective, resolution, pixel density, shading and animation alignment. Track temporary tinted
 placeholders and replace before production approval.

 • Create a missing asset manifest for new weapon families, abilities, projectiles, animations, enemies and
 dungeons.

 Development approval
 • Proceed with approved architecture and supporting engine improvements, following the existing phased
 roadmap.

 • Challenge previous decisions when a demonstrably better solution exists and document significant changes.
 • Preserve player data, items, pets, banks and Market offers.

 • Validate through automated tests, multiplayer tests, representative old-save migrations and three
 vertical-slice encounters.

 • Do not release or deploy without explicit approval.

 Overall assessment
 The proposal is strong. The biggest architectural concern is limited item identifier capacity, followed by robust
 equipment swapping and passive-effect rules. Addressing these now could prevent substantial technical debt.
 This assessment is based on the supplied nine-page proposal and previous content designs, not direct
 inspection of the current source code. Verify the implementation before committing to migrations.
 Appendix | Artwork references
 Actual Herosmith previews from the supplied asset collection. These illustrate the established character art
 direction; they are not evidence that all new weapon or ability artwork exists.

 Representative Herosmith sprite sheets

 Individual frame samples
 Source references: LotL equipment architecture: current and proposed, pp. 2, 4-9; LotL Master Content
 Design; rotmg_reference_expanded.zip; organized Herosmith asset archives. Diagrams in this review are
 recreated static illustrations, not screenshots of the game.
```
