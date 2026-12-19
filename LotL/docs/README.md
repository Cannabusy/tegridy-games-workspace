# LotL documentation

The reference for **Land of the Lost (LotL)**: what the game is, how every part works, how it is
built, shipped and run, which rules Austin has set, and what is done, in progress and planned.
Read this folder before starting any work on the game, so nothing gets missed, forgotten or done
twice.

**Review and team: [REVIEW-CHARTER.md](REVIEW-CHARTER.md) is the standing reviewer's rulebook (what passes, what goes to Austin); [TEAM.md](TEAM.md) lists the role agents in `.claude/agents/`. Finished work counts only after a REV verdict in the register.**

**Pre-alpha readiness phase (2026-12-19): [readiness/production-readiness-report.md](readiness/production-readiness-report.md) is the phase report, backlog and decision queue.**

**Requirements: [requirements-register.md](requirements-register.md) is the permanent register (2026-12-16, Amendment A); keep it current with every commit.**

**Current state (2026-12-15): content frozen** for the consolidated balancing and economic
audit, at protocol 119, after the Protocol 107 completion review work and the dungeon branch
(danger 1-20) were integrated into `main`. What is built and measured is listed in
[consolidated-requirements.md](consolidated-requirements.md) Register 3 (rows up to S44) and
[roadmap.md](roadmap.md); the audit package and drop calculator are built from that commit
(`tools/audit-export`, `tools/drop-calc`). No price, drop rate or monetization is final.

Last full audit: **2026-12-12**, against commit `8fd6b42` (protocol 36), with a final pass after
the five features of that day landed (protocol 39: coins and repricing, instances, permadeath
and elixirs, clans and mute, missions/events/battle pass). Each of those threads updated its
own docs; the final pass checked them for consistency.

| File | What it covers | Read it before |
|---|---|---|
| [ARCHITECTURE-SPEC.md](ARCHITECTURE-SPEC.md) | **The authoritative spec for every thread**: one implementation and one owner per shared system, append-only registries, the item identity model, merge and review rules, decision log | **any work at all** |
- [consolidated-requirements.md](consolidated-requirements.md): the merged requirements from Integration Review 3 and the softcore and economy directive, the superseded decisions, and Register 3 (the open-work list). [economy-config.md](economy-config.md): where every price, rate and multiplier is set, and the telemetry columns.
| [vision-and-rules.md](vision-and-rules.md) | The pitch, the core game loop, and **every standing rule Austin has set** (economy, design, art, UI, naming, process) | any work at all |
| [architecture.md](architecture.md) | Crates, processes, the tick, determinism, prediction, the map layout and instances, accounts, worlds, saving, files on disk | touching code |
| [protocol.md](protocol.md) | Every message on the wire, bit layouts, the `Gear` u64 layout, version rules and the limits that need a bump (classes, enemy kinds) | changing anything sent between client and server |
| [gameplay.md](gameplay.md) | Classes, stats, status effects, combat, items, rarity and enchantments, loot and XP, death, prestige, pets, hideout stations | gameplay work |
| [lore-and-progression-plan.md](lore-and-progression-plan.md) | Proposal: story thread, art, biomes, lore dungeons and hidden touches for danger 11-20 (no UI text) | building phase 8 content |
| [main-chat-work-log.md](main-chat-work-log.md) | Phase 8 work done from Austin's main chat: every change, test and open item, to audit before building on it | resuming phase 8 work |
| [content-status.md](content-status.md) | Generated: every dungeon against the phase 8 standard, dungeons by danger level (`server --content-report`) | content work |
| [world.md](world.md) | Realms, rings, regions, elites, collapse and the Abyss, dungeons, Overgrown dungeons, Pocket Dim, the hideout, residents (bots) | world, enemy, dungeon or bot work |
| [economy.md](economy.md) | Gold, bank, Shop, Market, player trading, prices, the ledger | anything that moves gold or items |
| [social-and-admin.md](social-and-admin.md) | Chat, friends, whispers, ignore, names, admin panel, bans, bug reports | chat, social or moderation work |
| [client.md](client.md) | The client's screens, HUD, settings, rendering, art pipeline, audio | UI, art or sound work |
| [ui/UI_HANDOFF.md](ui/UI_HANDOFF.md) | The UI/UX overhaul: inventory of every screen, issue ledger (UX-nnn), design system, test matrix, Austin's structural references; [UI-DIRECTIVE.md](UI-DIRECTIVE.md) is his directive | any UI change |
| [operations.md](operations.md) | Building, packaging, the release workflow, the VPS, the launcher, `content.pak`, logs and backups | releasing or server work |
| [testing-and-tools.md](testing-and-tools.md) | Tests, headless client flags, env vars, examples, `tools/*.py` | verifying a change |
| [pet-economy-investigation.md](pet-economy-investigation.md) | Pet economy (Protocol 107 completion review §11, S41): the exact egg formula, why danger 19-20 give only Divine, measured drops and residents' eggs, costs, duplicates, three provisional alternatives; second pass (S46): Formula C, incubator and hatching-up options built off by default, Forager, residents vs players, duplicate sinks, egg telemetry | any egg, pet or pet-price change |
| [unique-utility.md](unique-utility.md) | The six signature uniques measured (Protocol 107 completion review §5, S43): against T10, effect off, other Untiered items and sets; interaction tests; the Event Horizon survival lead (the harness's leash) and the survival-harness flaw; proposals for the balancing audit | any change to the six uniques, their devices or procs |
| [loot-config.md](loot-config.md) | The loot configuration: ring table, rules and their overrides, quality profiles, acquisition classes (§8), the live and candidate configurations (§9), decisions | any drop chance, dungeon reward or Untiered source change |
| [untiered-source-register.md](untiered-source-register.md) | Generated: every Untiered item's acquisition class, every source with its exact chance, proposed classes (S38) | any Untiered item, table row or pool change |
| [fishing-rng-correction.md](fishing-rng-correction.md) | The fishing roll correction (S47, 2026-12-15): the defect, the bit layout of a working's rolls, fish and value per hour before and after, Prospector interplay, economic impact | any gathering roll or fish price change |
| [seasonal-availability-review.md](seasonal-availability-review.md) | Seasonal event availability (S47, 2026-12-15, review only): days a year each event dungeon and its rewards can be had, event upper bounds, options that keep every reward | any world event, season or event-dungeon change |
| [loot-candidate-comparison.md](loot-candidate-comparison.md) | Live against candidate loot (S42): exact, measured and projected figures by danger, dungeon, mode, class and loot build | before approving or quoting the candidate |
| [acquisition-review.md](acquisition-review.md) | Generated: the 119 flagged Untiered items reviewed one by one in seven batches, each batch's exact effect on the general pool (S45); recommendations only | before moving any Untiered item between acquisition classes |
| [class-benchmarks.md](class-benchmarks.md) | Measured class benchmarks (Protocol 107 section 7): the scripted controller, the matrix, how to run it, its limits and the first run's results | reading or quoting any class, boss, dungeon, loot or economy figure as measured |
| [combat-investigation.md](combat-investigation.md) | Protocol 107 section 10: The Architect, Convergence and the eight class flags investigated before any rebalance; failures classified, bugs found, skilled controller | any Architect, Convergence or class-balance change; before quoting a class flag |
| [class-druid-bard-dr12-2026-12-16.md](class-druid-bard-dr12-2026-12-16.md) | DR-12: every Druid Charm and Bard Lute measured live against the off-by-default candidates (`druid_forms_c`, `inspired_dmg`); the piercing re-hit bug (STAB-013) | any Druid, Bard, form or piercing change |
| [dungeon-progression-dr12-2026-12-16.md](dungeon-progression-dr12-2026-12-16.md) | DR-12: danger 10-20 dungeons cleared and timed by four and eight, loot an hour against open-world farming | danger 11-20 loot scaling, dungeon rewards, Convergence difficulty |
| [class-builds-dr12-2026-12-16.md](class-builds-dr12-2026-12-16.md) | DR-12: three endgame builds per class measured on damage, survival, mobility, control, mana, bosses and dungeons | any class balance or build claim |
| [benchmark-method-and-encounters.md](benchmark-method-and-encounters.md) | S53: corrected survival and kill-time method (leash bound, dodge, target and Stasis rules), old against new per class; Convergence trash and Demon Pit investigated by enemy | before quoting a class survival figure or judging Convergence or Demon Pit |
| [equipment-measurements.md](equipment-measurements.md) | Equipment corrections measured (S35-S39): poison chain safeguards, Echo Chamber, Prospector, Alchemist, the five corrections, faults found | judging any equipment change |
| [firearm-names-register.md](firearm-names-register.md) | The applied firearm name register (S33): every gun's name, its old name and its kept item key | naming or renaming any weapon |
| [performance-1000-report.md](performance-1000-report.md) | 1,000 players a world (S25): what was profiled and changed, the measured hour, limits, and Austin's acceptance (24 h soak deferred, future tests) | server or kernel performance work |
| [performance-low-end-2026-12-18.md](performance-low-end-2026-12-18.md) | PERF-001: client frame time on 1-2 cores and idle server tick overhead; PERF-002: hitches when entities appear and the incubator's first open; before/after, how to rerun | client frame time or server tick overhead work |
| [gold-generation-model.md](gold-generation-model.md) | Gold faucets exactly, per active hour projected and by stage measured (residents as proxy) against Austin's targets; residents' economy and purchase budgets (S48) | any gold faucet, sink or target |
| [market-normalization-review.md](market-normalization-review.md) | Plain Market listings: current behaviour with code paths, a proposal to keep rarity, save and UI implications; nothing changed (S48) | any Market listing or guide change |
| [monetization-architecture.md](monetization-architecture.md) | Proposal only (S48): entitlements, server authority, fraud and chargebacks, audit trail; what exists today | any paid offer |
| [economy-config.md](economy-config.md) | Where every price, value and drop rate lives, so one can change without another | changing any economic number |
| [cross-world-market-requirements.md](cross-world-market-requirements.md) | The global Market design (design only, not built) | any Market work |
| [encounter-benchmarks.md](encounter-benchmarks.md) | Measured clears of every dungeon (30 of 33) by six standard parties, five seeds each, resident brain controller | judging dungeon difficulty |
| [dev-client.md](dev-client.md) | The dev client (`lotl-dev`): live knobs, boosts, projectile/enemy edits, realm/dungeon/player controls, `tuning.cfg` | changing balance live, or adding a knob |
| [directive-2026-12-13.md](directive-2026-12-13.md) | Austin's full development directive: answers to the master audit, engineering rules, the 9-phase roadmap with acceptance criteria, the testing checklist | any class, combat, item, boss, economy or progression work |
| [integration-review-2026-12-14.md](integration-review-2026-12-14.md) | Austin's phase 6-7 integration review: what must be finished and validated before phase 8, the status ladder for the audit | before any phase 6-8 work; before calling anything done |
| [integration-review-2-2026-12-14.md](integration-review-2-2026-12-14.md) | Austin's second integration review: decisions and requirements for the transition to phase 8 (the current mandate) | before any work; tracked in roadmap.md "Register 2" |
| [content-design-2026-12-14.md](content-design-2026-12-14.md) | Austin's content catalogue: special gear and one set per class, T1-T10 name ladders, 20 dungeons with enemies and bosses, three boss fights in outline, shared rings and sets, seasonal bosses | designing any item, set, enemy, boss or dungeon |
| [equipment-review-2026-12-14.md](equipment-review-2026-12-14.md) | Austin's approval of the equipment overhaul (new weapon families, class table, ability kinds) with amendments: id capacity, swap exploits, early alternative families, content targets | any item, family, class compatibility or id work |
| [asset-mapping.md](asset-mapping.md) | Austin's 2026-12-14 asset archive: what was imported from it, original file -> production file, what still needs his pick | importing or replacing art |
| [art-catalogue-2d-art.md](art-catalogue-2d-art.md) | Austin's 2d-art GitHub repo: every pack, what is used, unused art that fits the planned dungeons, art still missing | picking art for new enemies |
| [roadmap.md](roadmap.md) | Done, in progress, planned (in order), open questions, known gaps and inconsistencies | picking the next job |
| [ENGINE-RULES.md](ENGINE-RULES.md) | Performance budgets and the rules that keep one world fast | changing `kernel`, `protocol` or `server` |

Historical records (kept as written; they describe a past state or a past directive, and the
files above say what is true now): [directive-2026-12-13.md](directive-2026-12-13.md),
the three integration reviews, [content-design-2026-12-14.md](content-design-2026-12-14.md),
[equipment-review-2026-12-14.md](equipment-review-2026-12-14.md),
[softcore-economy-directive-2026-12-14.md](softcore-economy-directive-2026-12-14.md),
[stability-pass-load-report.md](stability-pass-load-report.md) (superseded for 1,000 players),
[dungeon-branch-item-sources.md](dungeon-branch-item-sources.md) (written on the branch before integration; the generated source register now covers its rows)
and [stability-pass-p2-investigation.md](stability-pass-p2-investigation.md). The generated
files ([content-status.md](content-status.md), [untiered-source-register.md](untiered-source-register.md))
are current as of the commit they were generated from.

Other documents:

- [`../HANDOFF.md`](../HANDOFF.md) is the **dated change log**: every round of work since
  2026-12-09, with the reasoning at the time. Parts of it are superseded; this folder says
  what is true now. Keep adding a dated section there for each round of work.
- [`../README.md`](../README.md) is the quick start (run it, controls, the content pack, the editor).
- Project memory (Claude sessions) holds Austin's rules in short form; this folder is the long form.

## Keeping these docs true

Docs that drift are worse than none. With every change:

1. Add a dated section to `HANDOFF.md` (what changed, where, why, tests, protocol number).
2. Update the topic file here that the change touches, in the same commit. Replace stale text
   rather than appending "update:" notes.
3. A new rule or decision from Austin goes in [vision-and-rules.md](vision-and-rules.md) with its date.
4. Move roadmap items between Planned / In progress / Done in [roadmap.md](roadmap.md).
5. A protocol bump updates the table in [protocol.md](protocol.md).
6. Name code by path and symbol (`crates/kernel/src/world.rs` `World::give_xp`), not line
   numbers, so references survive edits.
