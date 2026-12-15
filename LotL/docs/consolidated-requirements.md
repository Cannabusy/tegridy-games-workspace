# Consolidated requirements and outstanding-work register (from 2026-12-14)

This is the one implementation document Austin asked for on 2026-12-14 14:29 UTC. It merges

- [Integration Review 3](integration-review-3-2026-12-14.md) (phase 8 authorization and design decisions), and
- the [Revised Softcore, Permadeath and Economy Directive](softcore-economy-directive-2026-12-14.md), which amends it,

on top of everything approved before (the nine-phase directive, integration reviews 1 and 2,
[ARCHITECTURE-SPEC.md](ARCHITECTURE-SPEC.md), [vision-and-rules.md](vision-and-rules.md)).
Nothing approved earlier is dropped. Where the two documents differ the directive wins, and
the losing text is listed under "Superseded" so nobody builds it again. Statuses use the
ladder: not implemented, engine foundation, content configured, automated tests passed,
client rendering verified, multiplayer verified, human playtested, production ready.

Register 2 in [roadmap.md](roadmap.md) stays as the history of what was built up to protocol
94. **This register (Register 3) is the open-work list from here on.** Update it with every commit.

## Superseded decisions (do not build)

| Was | Now | Source |
|---|---|---|
| Softcore death keeps the 12 key-bound pack slots and drops the other 8 in bags (protocol 94; Review 3 §1) | Softcore death keeps the four worn pieces only. The whole pack is lost and destroyed: nobody can pick it up | Directive §3 |
| Softcore experience 75%, rare loot 50% (Review 3 §1) | Softcore experience 50%, rare loot 25%; permadeath 100% and 100%. Provisional | Directive §5 |
| Softcore loot penalty on every non-potion drop (protocol 94) | One multiplier per mode and reward category, as data; guaranteed rewards never scaled into chance; applied once | Directive §5, Review 3 §1 |
| The mode switch works either way, once per account (protocol 94) | Permadeath to softcore only, never back, recorded on the character | Both |
| "Do not introduce unrestricted economic interactions between modes without evaluating" (Review 3 §1) | One economy: shared bank, Market, trading, crafting, resources, items, worlds. No mode-bound gear, currency, Market, tax or transfer limit. The evaluation becomes telemetry by mode | Directive §1, §7 |
| Claude's provisional prices and drop rates treated as tuning to finish | Austin rebuilds prices, values and drop rates himself. Everything is exposed as configuration and nothing is finalized automatically | Directive §1, §6 |
| A private deployment apart from the test server (Review 2 §14) | Not needed now. The test server serves development and playtests | Review 3 §14 |

## Requirements in force

### A. Character modes and death
1. Two modes, chosen at creation. Permadeath: the character, worn gear, pack, elixirs, level and prestige are lost; account progress, mastery, bank and unlocks stay. Softcore: worn weapon, ability, armour and ring, level, experience, elixirs, prestige and account progress stay; **everything else carried is lost for good**, with no protected slots.
2. Lost items are not recoverable by another character, account or player, or by reconnecting. The character returns to the safe zone. Death never bypasses dungeon restrictions or earns extra encounter rewards.
3. Conversion at the Fatekeeper (the Insurance Agent, renamed 2026-12-15): permadeath to softcore, once, irreversible, recorded in the character's history. A converted character never qualifies for permadeath-only records. Its items stay usable.
4. Mode indicators at character selection, player inspection, nameplates, records and leaderboards. Competitive records and achievements are separate where the mode changes difficulty.
5. One unified economy (see Superseded). Shared worlds, events and dungeons.
6. All death item removal and persistence is decided by the server and is transactional.

### B. Reward multipliers
1. Per mode: one multiplier for everything, and an override per category: experience, ordinary equipment, rare equipment, untiered equipment, set equipment, stat elixirs, forge plans, gathering resources, boss materials, event rewards, currency, quest rewards, seasonal rewards.
2. Defaults (provisional): permadeath all 100%; softcore experience 50%, rare loot 25%.
3. A reward is in one category and is scaled once. Guaranteed rewards and progression unlocks are never turned into chances.

### C. Economy configuration and telemetry
1. Central configuration or admin editing for: item base values, shop buy and sell prices, Market reference prices and fees, enemy and boss drop tables, mode multipliers, resource production rates, crafting costs, blueprint rates, currency sources and sinks. Each adjustable on its own; none finalized by Claude.
2. Telemetry by mode: currency generated and removed per hour, items generated, items destroyed by death and by crafting or scrapping, rare equipment rates, dungeon completion times, death frequency, Market volume, item supply, resource production, progression time.
3. Admin free shop, god mode and generated items are excluded from statistics, competitive records and progression, and are limited to authorized development accounts.
4. Measure gold production, sinks, resource production, recipe costs and acquisition times (also per mode) before any price or rate is called final.

### D. Potion of Recall
25K provisional. The server validates the destination. No recall into an expired, completed, full or inaccessible instance. No bypass of encounter restrictions, objectives, combat restrictions or reward eligibility. No extra boss reward rolls and no unlimited retries.

### E. Unique rewards
Classifications approved: Vial of Black Rot (Assassin poison), Event Horizon (staff), Realitybreaker (greatsword), The Origin (Mage orb), Mantle of Creation (robe), Architect's Seal (universal ring). Review each against its identity: contagious poison that spreads a limited number of times when an infected enemy dies; converging celestial shots and a singularity near maximum range; heavy sweeps with delayed dimensional fractures; temporal anomaly, control and boss vulnerability; mana spent builds to a protective pulse; weaker ability echoes with a strict cooldown and no recursion. Keep an existing mechanic where it is the stronger identity. Document mechanics, statistics, classes, sources and budgets. 0.6% is a testing default; work out expected time to obtain in both modes; consider crafting, rare materials, boss tokens and dismantling duplicates as slower routes.

### F. Forge plans
Physical drops, tradeable, exclusive recipes: approved. 0.4% and 60M provisional. More plan-only recipes than Event Horizon. Plans should give reasons to gather, craft, trade and run dungeons.

### G. Mastery, feats, prestige
The five mastery stat rewards are approved; mastery stays permanent, per account and per class; prestige stays per character (+5 HP/MP per matching pick, provisional). Grow mastery through class combat challenges, support challenges, boss and dungeon accomplishments, collection milestones, survival accomplishments, titles, cosmetic appearances and cosmetic ability effects. No large permanent stat advantages.

### H. Convergence
No numerical cuts because testers fail; wait for a human run. A distinctive objective: dimensional anchors that change the final fight (suppress hazards, steady areas, give short safe zones); leaving anchors unstable on purpose may be a harder, better-paid variant. Mechanics over numbers. Testers learn stagger-window burst and consumables.

### I. Existing dungeons and phase 8
1. Nothing is retired. Fill the twelve missing danger levels first, then raise older dungeons one by one. Early dungeons stay simple, readable and quick; complexity grows with danger. The Abyss stays the realm-close finale. Twenty dungeons is a target, not a cap.
2. Each region and its dungeon is one unit: terrain identity, enemy populations with distinct behaviours, rare enemies, spawn caps, world events, conditional portals, resource nodes, dungeon sources, unique rewards, minibosses and bosses, optional encounters, hazards. No reskins of existing encounters.
3. Every region and dungeon goes through the content report, simulated runs and its difficulty standard, inside performance budgets for projectiles, enemies, devices, effects and replication.

### J. World capacity
No arbitrary permanent cap. Load tests measure tick time, CPU, memory, bandwidth per player, interest management, entity and projectile replication, large boss fights, many dungeon instances, persistence throughput, connect and disconnect bursts. Limits come from the results; total world population and players in one fight are separate numbers; all configurable.

### K. Timers and accessibility
Hatch and crafting-station timers are real, run on the server, are saved as completion times and progress while offline. Aim assist is optional, configurable, off by default for mouse and keyboard. Visual and control accessibility settings stay.

### L. Artwork
The missing-art register covers all twenty classes, directional and equipment-dependent attack animations, enemies, bosses, Druid forms, summons and devices, Sheath icons, projectile and status effects, terrain, dungeon props, food icons, portals. Herosmith direction; no mismatched stand-ins; real character sprites first.

### M. Item integrity
Duplicate scan over every stored item location (Graveyard and mail where they hold real instances). Instance ids on the client where needed. Server interruption tested during Market purchase and cancellation, crafting, inventory and bank transfers, death, conversion, reward distribution, multi-account saves; recovery without duplication, loss or wrong owner. Quarantine keeps evidence.

### N. Combined integration tests
One suite: high latency, disconnects, simultaneous boss deaths, full instances, effect stacking, equipment swapping, reward replay, projectile stress, softcore deaths, Recall, item transfers, crash recovery. Keep the ladder's distinctions.

### O. Deployment and documentation
Test server only; compatible saves and a rollback procedure; **no public release without Austin's explicit approval**; each test-server release still needs his yes. Keep this register, the phase summaries, commit hashes, protocol rows, test results, provisional values and limits current; label history and superseded decisions. Do not stop for minor naming or balance decisions: pick a provisional default and write it down.

## Register 3: outstanding work

Order follows Austin's priorities: death and economy rules first (they change live behaviour),
then validation, then phase 8 content, with art and integration alongside.

| # | Work | Requirement | Status |
|---|---|---|---|
| 1 | Softcore death loses the whole pack for good; conversion one way, recorded | A1-A3, A6 | Automated tests passed (protocol 95); Insurance window seen on screen; not played |
| 2 | Reward multipliers per mode and category as knobs | B | Automated tests passed (protocol 95; gameplay.md table says where each applies); the two knob pages not seen on screen |
| 3 | Death validation tests: simultaneous lethal damage, swap, transfer and disconnect during death, replay, conversion, shared bank, cross-mode trade, Market, persistence | A6, Directive §9 | Automated tests passed for all but three: server stopped mid-death, Market trades across modes, save and reload of a converted character through the server |
| 4 | Mode indicators (selection, inspection, nameplates, records); separate records by mode | A4 | Client rendering verified for character cards; nameplate mode built, unseen; Record window and separate records not implemented |
| 5 | Economy telemetry by mode, admin activity excluded | C2, C3 | Automated tests passed (protocol 96; `econ.rs`, `economy.tsv`, columns in [economy-config.md](economy-config.md)). Not done: a page that shows it in the dev client; made items traded on from a tester are not traced |
| 6 | Central economy configuration and editing | C1 | Engine foundation: [economy-config.md](economy-config.md) lists where every number is set. Data today: item values (`items.json` `value`, protocol 96), dungeon and boss loot rows, blueprints, mode multipliers, Market tax and limits, drop-rate and gold knobs. Still code: ordinary drop odds by ring, untiered odds, shop fixed prices, crafting and station costs, gather amounts, fees. No editing screen for item values yet (the dev client's item page belongs to its own thread) |
| 7 | Admin free shop and god mode limited to listed accounts and kept out of records, statistics and progression | C3, O | Automated tests passed (protocol 96: `Character.tester`; kills, clears and finds stay off the record). Feats already earned are not taken back |
| 8 | Recall rules: completed or full instance, combat, objectives, no second reward roll, retry limit | D | Automated tests passed for expired instances only |
| 9 | Unique rewards reviewed against their identities; documented budgets; acquisition time per mode; slower routes | E | Automated tests passed for the first definitions |
| 10 | More plan-only recipes; measured costs | F, C4 | Automated tests passed for one recipe |
| 11 | Mastery challenges, survival feats, cosmetics, cosmetic ability effects | G | Client rendering verified for feats and titles; cosmetics not implemented |
| 12 | Convergence objective with anchors that change the final fight; optional harder variant | H | Not implemented (a plain four-seal objective was tried and withdrawn: testers died at the seals) |
| 13 | Testers: stagger-window burst, consumables | H | Not implemented |
| 14 | Phase 8: the twelve missing danger levels from the master catalogue, region and dungeon together (1 Forgotten Hamlet, 6 Witchmire, 7 Bunker 17, 8 Crimson Monastery, 11 Primordial Grove, 13 Crownless Keep, 14 Deadman's Crossing, 15 Blacksite, 16 Broken Hour, 17 Hollow Prison, 18 Reflection, 19 Uncreation) | I | 11 Primordial Grove, 13 Crownless Keep, 14 Deadman's Crossing, 15 Blacksite, 16 Broken Hour, 17 Hollow Prison, 18 Reflection and 19 Uncreation (2026-12-15, `dungeons/resume` branch): automated tests passed (dungeons only; their regions wait for the danger 11+ world; see main-chat-work-log.md). 1 Forgotten Hamlet, 6 Witchmire, 7 Bunker 17 and 8 Crimson Monastery (2026-12-15, same branch): automated tests passed. All twelve are built on the branch; none merged or released. Art, biome and story picks per level: lore-and-progression-plan.md (proposal) |
| 15 | Older dungeons raised to their standard one by one, after 14 | I1 | Not implemented |
| 16 | Load tests and capacity limits from results | J | Engine foundation (kernel load scenes; no network or persistence measurements) |
| 17 | Server-side hatch and station timers with offline progress | K | To audit: timers exist; confirm they are saved as completion times |
| 18 | Aim assist optional, off by default | K | To audit |
| 19 | Missing-art register for everything in L | L | Items only (asset-mapping.md); art thread |
| 20 | Integrity: Graveyard and mail in the scan, ids to the client, interruption tests per transaction type | M | Automated tests passed for saves; rest open |
| 21 | Integration suite: add softcore deaths, Recall, equipment swapping, crash recovery, real sockets | N | Automated tests passed for eight scenes |
| 22 | Rollback procedure written and tried | O | Not implemented |
| 23 | Convergence, slice dungeons and the new systems played by a person | all | Waiting on a playtest |

## Provisional values (Claude's picks unless marked)

- Mode multipliers: permadeath everything 100%. Softcore: experience 50% and rare equipment 25% (Austin); untiered, set, stat elixirs and forge plans also 25% (Claude: they are the rare loot); ordinary equipment, gathering, boss materials, event, currency, quest and seasonal 100%.
- "Rare equipment" means tiered gear of T7 and above. A set piece counts as set, an untiered piece that is in no set as untiered. A world event boss's drops all count as event rewards.
- Coins carried in the pack are carried items: a softcore death destroys them, as a permadeath drops them. Banked coins are safe in both modes.
- Quick-slot potions are carried consumables and are lost too.

### Austin's directions, 2026-12-14 16:24 UTC (main chat)

Word for word in `main-chat-work-log.md` section 5. Open work they add:

| # | Requirement | Status |
|---|---|---|
| M1 | No release (test or live) until everything that can be finished is finished | In force |
| M2 | No placeholder sprites: use unused art from the uploaded asset archives and the repo; replace the Grove and Keep stand-ins | In progress: Grove beasts on the pet animal sheets (2026-12-14); birds, shots and device pictures still missing (docs/asset-mapping.md) |
| M3 | Open world regions up to danger 20 (realms are their own instances, so size is free; cap at 20); every dungeon gets a region and portal source there | Built 2026-12-14 (stage D2, protocol 101): twenty rings, islands twice as wide, regions reused across 11-20; new regions of their own for 11-20 and a portal source for every dungeon there still to come with the story plan |
| M4 | Higher-tier dungeons at high danger may also drop from elites at those danger levels | Implemented, automated test (2026-12-14): dungeon field `realm_elites`; Grove from ring 11, Observatory 12, Keep 13 (each its danger, set at stage D2) |
| M5 | Each seasonal or world event boss opens its own dungeon, themed to its season or enemy type | Done (2026-12-15; rule since protocol 97): the rule (`"event": true`, opens only where the event boss falls) and all eight dungeons, automated tests passed: Titan's Breach, The Dread Court, The Prime Foundry, Rimefather's Hall, The Broken Vow (Vaela, protocol 104), The Everspring (the Thornmother, protocol 105), The Last Noon (Solgarath, protocol 106), The Hollow Fields (the Hollow Harvester, protocol 108, on the `dungeons/resume` branch 2026-12-15, after the stability pass) |
| M6 | Story basis: the Abyss boss is the demon behind the dimensional incursions; the mage of the voiced intro keeps players safe in her pocket dimension (Pocket Dim). The Architect plan (lore-and-progression-plan.md) is approved to continue | In force |

### Austin's directions, 2026-12-14 17:29 UTC (main chat)

Word for word in `main-chat-work-log.md` section 10. Design: ARCHITECTURE-SPEC.md section 4b.

| # | Requirement | Status |
|---|---|---|
| M7 | Every realm, Pocket Dim and dungeon its own instance with its own coordinates, not one flat map per world; scale to 20,000+ players (instances able to move to other threads, then other processes or machines); network efficiency and reliable connections first | In progress: designed (ARCHITECTURE-SPEC.md 4b); stage B built (protocol 98, positions read nearest the viewer, automated test); stages A, C-G next |
| M8 | Realms fully procedurally generated, harder outward from the entrance up to danger 20, as large as needed; lore names for realms that weight their biomes, modifiers and procgen seed | Designed (4b.8); twenty rings built (stage D2, 2026-12-14); whole-realm generation was already true; `realm_names` at stage E |

### Austin's directions, 2026-12-14 18:07 UTC (main chat)

Word for word in `main-chat-work-log.md` section 12. Design: ARCHITECTURE-SPEC.md 4b.7, 4b.8.

| # | Requirement | Status |
|---|---|---|
| M9 | Waystones across each realm as tiny minimap icons; hover shows name and difficulty; click teleports | Done 2026-12-14 (stage D3, protocol 103): 53 per full realm from ring 2 out, named, unlocked by walking up, kept per realm and gone with it, minimap click teleports with the 10 s cooldown |
| M10 | Friends' icons on the map: the same hover and click to teleport | Done 2026-12-14 (stage T, protocol 99): friends and clan members anywhere in your realm; waystones too since stage D3 |
| M11 | After any teleport, a 10 second cooldown before the next (no teleport spam) | Done for friend and clan teleports (stage T) and R home (2026-12-14: Wilderness removed, one cooldown kept in the kernel, protocol 102); waystones share it (stage D3, built 2026-12-14) |
| M12 | The server generates every tile of a realm up front; nothing generated on demand as players move, never on a client's request | Designed (4b.8); stage D. Replaces the on-demand chunks of the first draft |
| M13 | Up to 2,000 players per machine (two worlds per VPS), scale by adding machines; load-test one machine once mechanics and networking are done | Designed (4b.7, stage L) |

### Stability and economic integrity pass (Austin, 2026-12-14 21:46-22:03 UTC, main chat)

Austin's priority list, his integrity spec and his rulings of 22:03 UTC. Each item is
reproduced by a failing test before code changes (`crates/kernel/tests/economic_integrity.rs`,
server tests in `store.rs`, `game.rs`); findings by number are in
`tools/audit-export/manual/FINDINGS.md`. No deploy, no loot, price or store changes.

| # | Item | Status |
|---|---|---|
| S1 | P0 Softcore death undone by a crash in the 20 s save window (finding 6) | Fixed: the world asks for a save in the same step (`World::save_soon`); test |
| S2 | P0 Market escrow lost when saved offers are restored (finding 10) | Fixed: taken or bad slot goes to a free slot, unlistable thing comes back closed, no slot pays out, past-limit offers read back closed; tests |
| S3 | P0 Duplication: a hand-over to another world wrote one account alone while its trade partners were only in memory | Fixed: hand-over goes through the saver in one journaled batch with everyone's newest state, after earlier saves; test reproduced 600 gold in two files |
| S4 | P0 Taking over a crashed world's account read its half-written batch | Fixed: `Store::take_over_read` finishes that world's journal first; test |
| S5 | P0 Save files durable against power loss | Done: flushed before rename, folder flushed after (no test: needs a power cut) |
| S6 | P1 Barter substitution after accept (finding 5) | Fixed: a moved offered item comes off the offer at the final accept too; test reproduced the swap |
| S7 | Ruling: Permadeath destroys worn and carried gear, no 5-minute public bags, destroyed items in telemetry (findings 8) | Done: `fall_for_good` destroys and counts; tests |
| S8 | Ruling: insurance removed; Softcore keeps worn gear, loses the rest (findings 7) | Done: `Command::Insure` does nothing, old cover paid back on load, agent window only converts mode; test |
| S9 | Ruling: no equipment buy limit on the Market; abuse protection without economic limits | Limit removed (test); abuse guards come with the P1 work |
| S10 | Ruling: NPC shop sells tiered gear T0 to T3 only, prices unchanged | Done: `town::SHOP_GEAR_MAX_TIER`; test |
| S11 | P1 Admin gold and items in player statistics (finding 3) | Fixed: admin gold marks the receiver a tester; admin gold and items counted apart (`admin` line in economy.tsv); test |
| S12 | P1 Calendar gold missing from issuance statistics (finding 1) | Fixed: counted in `gold_made` and its own `calendar_gold` column; test reproduced 0 vs 15,000 |
| S13 | P1 Market tax not burned when offers move with the purse (finding 4) | Fixed: `move_purse` burns the tax; test reproduced a 1,200 gold gap |
| S14 | P1 Market transaction and price history (finding 10) | Done: `Exchange::trades`, `market-trades.tsv` per trade, `market-prices.tsv` hourly; tests |
| S15 | P1 64-bit Market prices across wire and UI | Done: protocol 107 (prices u64 on the wire, client fields u64); kernel, saves and gold already 64-bit; cap `MAX_PRICE` unchanged |
| S16 | Ruling: Market abuse protection without economic limits | Verified by test: repeated and malformed offers take nothing; existing per-tick input cap and flood disconnect stay; no new limit |
| S17 | P2 Item descriptions vs mechanics | Fixed the text: 39 Untiered ring and armour tooltips showed another item's stats; kill procs now name the status they need; device renamed Hex Circle; gameplay.md numbers; tests. Six unique rewards differ from their approved identities: Austin's decision ([stability-pass-p2-investigation.md](stability-pass-p2-investigation.md) 3b) |
| S18 | P2 Danger 11-20 loot scaling (finding 15) | Investigated, nothing changed: gear and potion chance stop at ring 10; tier, materials and eggs still scale. Report 1a-1b |
| S19 | P2 Exclusive Untiered items in other pools | Investigated, nothing changed: 174 of 177 also drop from the generic event and Abyss pool; 15 effect rings count twice. Report Q2 |
| S20 | P2 "Key for your level" gave unusable keys at 15-20 (finding 14) | Fixed: only keyed dungeons; test reproduced a Riftbloom Hollow key |
| S21 | Phase 2 asset paths under abuse (disconnects, deaths, replays, malformed and extreme requests) | Tested, nothing broke: `asset_paths.rs` fuzzes every gold and item path; books and copies checked each step |
| S22 | Phase 5 stress and load | Extremes pass (largest balances and prices, save and reload). Load: 500 players fit the tick, 1,000 take 53 ms a step (budget 33). docs/stability-pass-load-report.md |
| S23 | Phase 3 cross-world Market architecture requirements | Written, design only: docs/cross-world-market-requirements.md |
| S24 | Phase 6 audit package and calculator rebuilt from one commit | Package tooling updated for the rulings and new files (tools/audit-export); rebuilt from the commit after this one |
| S25 | Protocol 107 review, priority 1: 1,000 players a world | Profiled, then two changes: sleeping monsters cost nothing a step; snapshot frames built in parts. Networked 100 to 1,000 players all within 20/25/30 ms; 60 minute soak. docs/performance-1000-report.md |
| S26 | Protocol 107 §2 loot architecture | Done: explicit ring table 1-20 (no clamp; effective odds unchanged), steps kept apart, per-dungeon quality, enchantment eligibility and fixed quality (default Plain), pool types, Untiered pool deduplicated (the one probability change, as asked). Impact and five decisions in [loot-config.md](loot-config.md) |
| S27 | Protocol 107 §3 unique identities | Done: Vial of Black Rot, Event Horizon, Realitybreaker, The Origin, Mantle of Creation, Architect's Seal do what their approved designs say; server-side, cooldowns, no chaining, tooltips, 8 tests. Numbers provisional. Correction register for the others in [unique-rewards.md](unique-rewards.md) |
| S28 | Protocol 107 §5 names: Insurance Agent to Fatekeeper, Budas Blessing to Buda's Blessing, firearm product names | Done for the two renames (names only; ids, keys and saves unchanged). Firearm names: register only, nothing applied ([firearm-names-register.md](firearm-names-register.md)) |
| S29 | Protocol 107 §5 egg icon validator failures (ids 210-214) | The client draws eggs from the pet art on purpose (`assets.rs` `egg_icon`); the package now exports that art and says where each icon comes from (atlas, pet art, painted); no new art made |
| S30 | Protocol 107 §6 package corrections | Telemetry text says the admin and calendar fixes are in (with their tests); residents' daily gold explained; battle pass and calendar tables were one tier off in the package (exporter fixed); boss forms and called-in enemies now count as placed (2 truly unplaced, not 7); item_availability.json (every Bank Expansion path, multi-source, seasonal, retired, unused, unobtainable); ignored_tests.md |
| S31 | Protocol 107 §4 global Market design | Design written, not built ([cross-world-market-requirements.md](cross-world-market-requirements.md)): one Market for all machines, fencing, settlement recovery, fail closed, standby and backups, reconciliation, migration, cross-machine tests |
| S32 | Protocol 107 §7 measurement | Built and run: `crates/kernel/tests/class_bench.rs` measures all 20 classes in the kernel with a fixed scripted controller (220 loadouts: early/mid/end gear, min/mid/max builds, set and untiered kits), bosses (5 seeds), group scaling 1/3/5, nine dungeons (resident brain), loot measured vs exact at rings 1/10/20, residents-only economy per hour; every row labelled measured; no kernel change ([class-benchmarks.md](class-benchmarks.md)); `build_package.py --bench` |
| S33 | Firearm display names (Austin's "Firearm Naming and Equipment Identity Decisions", 2026-12-15) | Done: 21 guns renamed as approved (Longshot, Hand Cannon, Infantry Rifle, Hand Cannon Mk II, Magnum Revolver...; Martini-Henry kept); 5 shot names that carried product names renamed. Ids, keys (`item::KEPT_KEY_NAMES`), art, stats and saves unchanged. [firearm-names-register.md](firearm-names-register.md) |
| S34 | Protocol 107 completion review §9: remove the remaining Market purchase limits | Done: `town::buy_limit` is no limit for every category (eggs, stacks, tokens, keys, food, elixirs, plans...). Rate limits, escrow checks, checked arithmetic and atomic matching unchanged; no price ceilings. Test: `economic_integrity` |
| S35 | Protocol 107 equipment work: poison chain safeguards | Done on branch `bal/equipment`: chains (`devices::Chain`) for The Black Plague 4 pieces and Widow's Tear (depth 5, 4 new targets a poisoned death, 64 a chain, 85% a generation, no enemy twice, no reset by secondary kills, players' chains separate, forgotten 30 s after the last infection), configurable per proc; the Vial of Black Rot keeps 3 spreads at full strength with the same limits. Provisional. Tests: `equipment_chains.rs` |
| S36 | Protocol 107 equipment work: five item corrections, Echo Chamber, Prospector, Alchemist | Done on branch `bal/equipment`, provisional numbers: Nullguard 2 pieces debuffs 15% shorter; Ring of the Hunt +8% to elites and bosses (own effect); Riftwalker on movement abilities only (`"on": "move"`); Black Sun +10% to Cursed enemies; Ring of Equilibrium a capped conversion (25% of the gap, 12 at most); Echo Chamber every 4th weapon attack again 5 ticks later at 60% (no mana, no recursion, no secondary procs, swap-safe, every class); Prospector 2 pieces +15% gathering yield (unbiased rolls; speed built); Alchemist 2 pieces +15% potion effect (duration and potion saving built, with exclusions). 3- and 4-piece bonuses cannot be worn (two wearable pieces): tested on test sets, decision for Austin. Tests: `equipment_rings.rs`, `equipment_echo.rs`, `equipment_utility.rs` |
| S37 | Protocol 107 equipment work: Staff of the Shattered Veil and bugs B1-B3 | Done on branch `bal/equipment`: (B1) a piercing bullet strikes each monster once (`Monster::struck_by`, 8 remembered) and every bullet of a piercing volley pierces; (B2) a pattern that lowers the shot count scales its damage by the wielder's shots (Riftreaver 330% a blade for the Death Knight, 109% of its T10 greatsword); (B3) refuted by test, every Architect anchor on 12 seeds can be shot from open floor, placement not changed; Shattered Veil bolts staggered 120 degrees and 0.5 tiles wide, so a lone target is struck at every distance (0.63-0.94 of a T10 staff). `crates/kernel/tests/equipment_fixes.rs`. Shared rule change: needs a protocol bump at merge |
| S38 | Protocol 107 completion review §3-4: loot architecture, quality profiles, acquisition classes, the six signature uniques out of the general pool | Done (2026-12-15, branch `bal/loot`): `loot::LootConfig` (gear and potion chances in basis points, selection input by tier or danger, gear finish per realm, dungeon and boss, row profiles by what the item is), per-dungeon and per-boss `LootRule` overrides, per-row `Finish`, every field optional with today's default; acquisition classes as data (`shared::acquisition`); the six uniques assigned boss-exclusive and out of `item::drop_untiered`, **the only live change**, every changed probability old against new in [loot-config.md](loot-config.md) §6; generated register of all 177 Untiered items with every source and exact chance ([untiered-source-register.md](untiered-source-register.md)): 168 general, 6 boss-exclusive, 3 legacy (retired), no duplicates; 75 flagged with a proposed class (61 boss-exclusive, 14 dungeon), proposals for Austin. No PROTOCOL bump |
| S39 | Protocol 107 equipment work: measurements | Done on branch `bal/equipment`: `crates/kernel/tests/equipment_measure.rs` (five `#[ignore]` seeded runs, run commands in its header) and [equipment-measurements.md](equipment-measurements.md), measured and projected numbers kept apart. Echo Chamber's echo +13.4% weapon damage (every class +11.6% to +14.3%), ahead of Architect's Seal on 18 of 20 ability builds; Hunt +8.7%, Black Sun +11.0% (upper bound), Equilibrium -4% to -11% weapon damage for 13 classes, Riftwalker on Witch and Samurai only, Nullguard 2 pieces with Nullstone 4.5 s of a 10 s debuff; Prospector 2 pieces +15% (3 and 4 projected +34% and +63% an hour); Alchemist 2 pieces no measurable farming change, 4 pieces projected about 21,500 gold an hour at T10; chains reach 64 consistently, the Vial 4-24 in dense fields (was 141-159), events a tick no higher. Fixed with tests: an echo's bullet key (a same-tick echo cancelled a piercing attack), a chain keeps its own infections poisoned |
| S40 | Protocol 107 completion review §10: The Architect, Convergence and eight class flags investigated before any nerf | Measured, nothing rebalanced: `crates/kernel/tests/combat_investigation.rs` (hit attribution by attack and phase, a dodging scripted controller at 0-333 ms reaction, endgame builds, dungeon consistency runs). The Architect is cleared 86-99 of 100 alone by dodging controllers (0 of 200 was the benchmark controller); Convergence fails on danger 20 trash; Druid melee forms, Bard's Ballad and Summoner wisps are real; Assassin is a controller artifact; bugs: piercing re-hit, Riftreaver shot count for the Death Knight, guarded adds placed out of reach (suspected). Not fixed ([combat-investigation.md](combat-investigation.md)) |
| S41 | Protocol 107 completion review §11: pet economy (only Divine eggs at danger 19-20) | Investigated, nothing changed: one `tier` drives egg chance and rarity; the rarity roll `0-999 + 60 x tier` passes the Divine threshold (1,100) at every value from tier 19 (bosses 14). Measured 940,000 real kills against the exact tables and a residents-only hour (848 eggs, 115 Divine per 100 residents); costs, duplicates, economic effects; three provisional formulas that split frequency from quality (Divine at most 2% of eggs, 4% from bosses) for the balancing audit ([pet-economy-investigation.md](pet-economy-investigation.md), `crates/kernel/tests/pet_economy.rs`) |
| S42 | Protocol 107 completion review §2, §5: candidate loot configuration and comparison | Built, not live: `loot::CANDIDATE` (danger 11-20 gear 11-15% in basis points, potions 6%; dungeon rows by encounter danger; dungeon monsters on the boss profile; Untiered and set rows rolled), selectable in tests, the drop calculator (live, candidate, side by side) and the server flag `--loot-candidate` (off by default). Measured against live over 40.4 million kernel kills (dangers 1-20, every non-legendary dungeon, both modes, plain and max loot builds, four classes' kill and clear rates) in [loot-candidate-comparison.md](loot-candidate-comparison.md): exact, measured and projected kept apart. Open: whether to adopt it; the potion chance it lowers in danger 9 event dungeons; Q_SET provisional; a small boss Divine excess in the game today |
| S43 | Protocol 107 completion review §5: the six signature uniques measured (Vial of Black Rot, Event Horizon, Realitybreaker, The Origin, Mantle of Creation, Architect's Seal) | Measured, nothing rebalanced (2026-12-15, branch `bal/uniques`): `crates/kernel/tests/unique_utility.rs` (12 fast interaction tests: cooldowns, recursion, attribution with two wearers, Echo Chamber, ability procs stacked, poison chains, pets, enchantments, group effects; `#[ignore]` seeded measurements, run commands in its header) and [unique-utility.md](unique-utility.md). Every unique against the T10 item, itself with the effect off, the other Untiered items and the sets. Vial 70% faster dense clears; Event Horizon's pull 40% faster loose clears but 0-1% on one target; Realitybreaker +17.5% and +22-29% to an ally; The Origin +12.6%; Mantle 9-11% of an ally's health a minute, 0 beside a healer; the Seal's Echo +5.2%, 12% behind Echo Chamber. Open lead: Event Horizon wearers take 42-71% more damage in the controller's survival runs (pull and Slowed together), kept as a failing `#[ignore]` expectation. Proposals only, for the balancing audit. PROTOCOL not bumped. |
| S44 | Protocol 107 completion: integration, regression, audit package, content freeze | Done (2026-12-15): the dungeon branch (danger 1-20, the Hollow Fields, Forge Plans 18-28) merged with the main corrections (S33-S43) at protocol 119; every dungeon's clears measured (`dungeon_runs.rs` `encounter_benchmarks_every_dungeon`, docs/encounter-benchmarks.md, 30 of 33; the Abyss stages open only on realm collapse); classes, loot and equipment re-measured on the integrated commit; stale docs marked historical (docs/README.md); package and calculator built from one commit with `reports/` and `unresolved_decisions.md`; content frozen for the consolidated audit (roadmap.md). |
| S45 | Protocol 119 directive §1 Loot: candidate potions, boss Divine discrepancy, acquisition review | Done (2026-12-15, branch `p119/loot2`), live unchanged: the candidate keeps potions on the tier row (`potions_by`, also a dungeon and boss rule), so five danger 9 event dungeons keep 10.5% and Witchmire 12% (every dungeon's candidate potion chance now equals live; gear chances as S42); the boss Divine 0.758% is sampling noise (all 58 boss cells 0.7447% against 0.7350%, z 1.67; 96 million audited pieces z 0.67 and -0.84, no correlation between rolls, `kernel/tests/loot_rng.rs`); the 119 flagged items reviewed in [acquisition-review.md](acquisition-review.md) (seven batches, each batch's exact share), nothing applied. Found, not changed: fishing always lands the first fish and more shifted `below` draws (FINDINGS 31). Open for Austin: Witchmire's restore, which batches to apply and with or without redistribution, the fish fix |
| S46 | Austin's directive 2026-12-15 13:39 §3: pets (Formula C by danger, incubator, Forager, hatching up, duplicate sinks, egg telemetry) | Built as options, off by default; telemetry live (2026-12-15, branch `p119/pets2`): `pet::EggConfig` with server flags `--egg-formula-c` (Formula C by encounter danger, bosses +4), `--egg-incubator-top` (Legendary and Divine off the Pet Sitter) and `--egg-hatch-up=no-divine|off`; the live roll unchanged (tested). Exact danger 1-20 tables live vs C, 3.68M measured kills, Forager max x3.39, hatching up 33-56% of Divine pets under C, the incubator evaluated (6M ceiling, projected sink), residents and stand-in players measured apart (Divine eggs per 100 residents an hour: live 106-121, C 0-2); duplicate sinks documented only. Egg and pet lifecycle telemetry (`kernel/src/pet_econ.rs`, `Ledger::eggs`, 31 columns appended to `economy.tsv`, resident and tester rows); no protocol change ([pet-economy-investigation.md](pet-economy-investigation.md) §11, [economy-config.md](economy-config.md), `crates/kernel/tests/pet_config.rs`) |
| S47 | Directives of 2026-12-15 §5: remaining correctness issues (fishing roll, mode conversion, cross-mode trading, seasonal availability) | Done (2026-12-15, branch `p119/correct`). Live, approved: fishing gives 1-3 fish a third each (was always 1; FINDINGS 26) and a rod lands its tier's fish (was always Perch; same defect, own commit), measured in [fishing-rng-correction.md](fishing-rng-correction.md); the Fatekeeper conversion is validated on the server with a dated per-character history (`modes=`, admin log; FINDINGS 9). Tests only: cross-mode Market, barter, bank/purse and Shop (`cross_mode.rs`; FINDINGS 11 intentional). Doc only: [seasonal-availability-review.md](seasonal-availability-review.md) (FINDINGS 13). No protocol bump. Open for Austin: fish prices; whether the fish-draw correction stays; a seasonal option |
| S48 | Economy Architecture directive (2026-12-15): pricing layers, price limit, normalization review, gold model, residents' economy, abuse telemetry, monetization architecture | Done on branch `p119/econ` (protocol 120): `shared/src/pricing.rs` separates base value, equipment value, initial guide (per-item `"guide"` override in items.json, none set), NPC purchase price, NPC sell value (none) and trade history (`Exchange::history`); no guide clamp exists on player prices (tested); `MAX_PRICE` raised from 2B to `i64::MAX / MAX_QTY` (technical; default worths keep the 2B cap as `VALUE_CAP`); guide band unchanged, `--guide-unbounded` candidate off. Residents' counters moved to `kernel/src/watch.rs` with `economy-residents.tsv`; abuse telemetry (`abuse.tsv`, 9 signals, logging only). Reports: [market-normalization-review.md](market-normalization-review.md) (nothing changed), [gold-generation-model.md](gold-generation-model.md) (exact, projected, measured), [monetization-architecture.md](monetization-architecture.md) (proposal only). Open for Austin: `VALUE_CAP`, guide band, plain-listing proposal, resident buying, gold issuance by stage, thresholds (unresolved_decisions.md E1-E6) |
| S53 | Austin's directive 2026-12-15 19:33 §2: benchmark method (leashing, dodging, ability use, target selection, survival), Convergence ordinary encounters, Demon Pit | Done on branch `p119/bench`, harness only (no game change): class_bench survival/kill rows rerun with a leash bound, engaged-time rows, threat target, Stasis rule and a human-like dodge variant (old method kept, reruns identically); `encounters_s53` instruments Convergence and Demon Pit by enemy. Findings: the old survival ranking was mostly the leash; Convergence trash fails mostly on the controller (perfect dodge 19/30) plus danger 20 (danger 13 counterfactual 18/30); Demon Pit's demon-spawn fires its boss's attacks (178 of 212 killing blows). No nerf, no rebalance. Report: [benchmark-method-and-encounters.md](benchmark-method-and-encounters.md). Abyss stages not measured |
| S54 | Austin's live playtest report (2026-12-15): enemies invisible in dungeons (died to them), Potion of Recall unusable and not slottable, double-click starts a drag | Done on branch `p119/livefix` (protocol 121), not deployed: server files snapshot rows by real position (dungeons and realms 3-4 lie past the 4,096-tile wire wrap; the deaths were real server damage); Potion of Recall is quick-slot kind 4 and used by double-click/right-click (also food and plans); `ui::Grab` drag threshold (5 px or 0.25 s). Tests `enemies_in_a_dungeon_are_sent`, `a_potion_of_recall_sits_in_a_quick_slot`, `a_potion_of_recall_is_used_and_slotted_like_a_consumable`, `a_double_click_uses_and_only_a_move_or_a_hold_drags`. Report: [live-bugfixes-2026-12-15.md](live-bugfixes-2026-12-15.md) |
| S55 | Austin's report 2026-12-15: 10-25 s before the window opens with no loading screen; lag on log in, log out and quit; client feels chunkier | Done on branch `p119/client`, protocol 121 unchanged, not deployed: client measured (`boot.rs`, `startup.log`, `--relog`). Window 16.4 s to 0.02 s (loading card), menu 0.47 s; memory 7.7 GB to 0.6-0.75 GB (every skin was built at start, `f22b704`; now built ahead as monsters appear); connect and world map off the screen's thread (log in never freezes; switch character 2-3 s frozen to 0.1-0.2 s with the kept map); quit 0.35 s+ to 0.03 s. Server fsync on the tick thread at account claim/hand-over noted, not changed. Report: [client-smoothness-2026-12-15.md](client-smoothness-2026-12-15.md) |
