# Roadmap

Updated 2026-12-13. Austin's priority: **finish the full game loop first**, then polish and
change classes. Move items between sections as work lands, with the date.

**2026-12-16:** finished work now passes the standing reviewer ([REVIEW-CHARTER.md](REVIEW-CHARTER.md), team in [TEAM.md](TEAM.md)) before it counts as done or is released; verdicts are REV rows in the register.

**2026-12-19:** pre-alpha production readiness phase (PRR-001..012): reliability, security, QA agents, UI polish, onboarding, ops, distribution; no new features or balance changes. Backlog in [readiness/production-readiness-report.md](readiness/production-readiness-report.md). Batches 1-3 merged 2026-12-19 (security, persistence, ops tools, QA player profiles, telegraphs, UI audit, new player prompts, distribution basics); waiting on review and the soak.

## Done (as of 2026-12-12, protocol 39)

- Engine: authoritative 30 Hz server, deterministic kernel, client prediction, interest
  management, 150-bot worlds at ~0.6 ms a tick, load tester, editor with test arena.
- Accounts with passwords, world list, 8 characters per account, account-wide characters
  across worlds with handover, remember me, hidden server address, build check, reconnects.
- Eight classes, 8 stats, 20 status effects, items with 5 rarities, 72 enchantments, awakened
  Divine weapons, weapon variants and per-tier shot looks, shared armour/greatsword families.
- World: up to 5 realms per world, 10 rings, 10 regions, 89 enemy kinds (incl. 8 event bosses), 75 elites a realm,
  POIs, ruined towns, realm collapse into a 3-stage Abyss, 5 themed dungeons, 2 static
  Overgrown dungeons per realm, way-out portals, party-scaled dungeon HP, keys in Pocket Dim.
- Residents: player-like bots with personas, parties raiding lairs, market selling.
- Loot: personal coloured bags, damage-threshold shared loot, shared XP, loot themes.
- Economy (2026-12-12): gold is a stackable coin item (OSRS-style K/M labels, Austin's coin
  icons, bank coin stack), every price on a 1M = ~$1 scale, death costs no gold. Still to do:
  payments. (No price-history page: Austin, 2026-12-12.)
- Economy: account-wide gold, daily gold, Gold Pouch, bank (8-160 slots), Shop selling
  everything, OSRS-style Market (offers, guide prices, drift, buy limits, tax), player trading.
- Pocket Dim and every realm are instances of their own; a realm that closes or collapses
  reopens as a new island from a new seed (2026-12-12, protocol 37).
- Pets (58 species, incubator, abilities), four hideout crafting stations with 3 tiers.
- Prestige at the Ascendant (max 20 picks).
- Permadeath anywhere (gear to public bags, prestige and elixirs wiped, restart at level 1),
  the account Graveyard on the character screen, and Elixirs (+1 stat potions with per-class
  caps) (2026-12-12). At any level since 2026-12-13 (was max level only).
- Tiers T0-T10 (abilities T8, rings T5) and Untiered (UT) items (2026-12-13, protocol 45): no
  new ids (the `Gear` tier byte), placeholder names and tinted icons, T7-T8 from bosses, UT from
  event bosses and the Abyss's last boss, prices to 90M (UT 250M). Minimap danger edges
  (green 3, yellow 5, orange 7, red 9, purple 15), a crossing note instead of the Wilderness
  banner, and a small top-right combat timer only while it runs (since 2026-12-14 the Wilderness
  is gone and that box shows the teleport cooldown).
- Daily missions at the Wayfinder, world events with holiday-season bosses, a monthly battle
  pass (premium for gold until Steam) and a 28-day login calendar (2026-12-12, protocol 39).
- Social: world chat, whispers (cross-world on one machine), friends, ignore, names, bubbles,
  clans (ranks, invites, clan chat, light blue outline and minimap dots; no parties).
- Admin panel, bans, staff mutes, bug reports, restart warnings and update heads-up. Panel tools
  (2026-12-13, protocol 49): rename a player, give/take admin, summon bots to fill your dungeon or
  realm (up to its cap) or send them home, open a dungeon portal, and the dev client's knobs and
  boosts (Tuning tab). Not yet: bots that follow an admin around, per-class knobs in the panel.
- Dev client `lotl-dev` (2026-12-12, protocol 42): admin-only live control of a running world:
  44 knobs + per-class weapon/ability tuning, timed boosts, projectile and enemy editing with
  previews, realm open/close/collapse, dungeon portals, player moderation. Kept in `tuning.cfg`.
  Next: per-item stat editing, "save to pack", graphs.
- Balance caps (2026-12-13, protocol 43): healing-per-second cap per class, soft caps on every
  stacked enchantment effect, per-class caps on stats from gear, gentler ability heals; and
  three alternative ability styles per class, swapped mid-fight with the pack keys.
- UI overhaul (dark slate, tabs, minimap icons, drag preview, settings), cursors, audio with
  Austin's music and voice lines (new set 2026-12-13: menu theme, Loop3, Boss4-6, event-boss
  music; dungeons play boss music throughout; potion sip).
- Tooltips wrap at a fixed width and stay on screen (UX-024, 2026-12-17): item cards, disabled
  reasons, requirement cells, buff chips, Market/Bank hovers. Awaiting reviewer + Austin's UI OK.
- Release pipeline: GitHub Actions to the Hostinger VPS, signed auto-updating launcher,
  content.pak, daily backups.

- Drop rate calculator (2026-12-14): `tools/drop-calc`, the game's loot code in a local HTML
  page; simulate any enemy by mode, class and loot boosts. Rebuild after content changes.
- Economy audit package (2026-12-14): `tools/audit-export`, data export, validation report and
  findings for an outside economy review; calculator extended to danger 20 with exact chances.

## In progress

- **Day-zero economy baseline (ECON-BASE, 2026-12-18)**: `--fewer-drops` (ordinary pieces and found eggs cut by danger and source, Legendary/Divine per kill kept) and `--baseline-prices` (individually fitted guide for every item and rarity, `content/economy/baseline-prices.tsv`) built, both off; hours, chains and a fresh-economy sim in docs/economy-baseline-2026-12-18.md. Waiting on the reviewer and Austin (1.2B correction applied, ECON-BASE-16; D-BASE-3 answered in principle, Untiered forge by category built off as `--ut-forge-categories` (ECON-BASE-17, protocol 144) for the reviewer, Austin switched it on 08:40 UTC and chose tiered option 3, built as `--forge-low-steps` (ECON-BASE-18, protocol 146, with a scrap fix); both live 09:05 UTC (REV-109/110); elixir rows ECON-BASE-15; Austin approved switching on 23:18 UTC: baseline table default in server and client, --fewer-drops via server.args; D-BASE-1 and D-BASE-2 answered; open: low dungeons have no stat-elixir rows though his answer assumes per-boss stat potions). REV-103 fix 1: weapon variants get a Market book and the baseline price of their gun. Fix 2: the workbench charges the tier it makes. Fix 3: the drop calculator runs as deployed and matches the game kill for kill again.
- **Playtest UI polish (UI-006, 2026-12-18)**: Austin's client UI items (UX-120..132) built and rendered; second list (UX-133..138, protocol 141), family eggs (UX-139) and round 3 (UX-140..142: auras, key icons, station spacing) the same; UI-007 art direction (Austin 21:05 UTC) under way: batch 1 surfaces/primary action/Market cards (UX-143..145, released); batch 2 item cards/padlocks/headings/depth (UX-146..149); batch 3 window fade-in + Reduce motion (UX-150..151); waiting for his or the reviewer's UI OK before release.
- **DR-12 (CD-06, 2026-12-16)**: Druid and Bard measured live against candidates that are off
  by default (`druid_forms_c`, `inspired_dmg`); piercing re-hit bug on big enemies fixed
  (STAB-013); danger 10-20 dungeons measured (dungeon boss loot an hour is about a tenth of
  open-world farming at the same danger: a decision for the economy thread and Austin); three
  builds per class measured. Convergence route controller (DUNG-002): organised parties clear it 26-28 of 30, so its
  trash is not the problem. Editor overlay step 1 (EDIT-002) moved to its own thread. docs/class-druid-bard-dr12-2026-12-16.md,
  docs/dungeon-progression-dr12-2026-12-16.md, docs/class-builds-dr12-2026-12-16.md.
- **Live dungeon editor (EDIT-001)**: step 1 built 2026-12-16 (EDIT-002): layout overlays
  (`content/layouts/<id>.json`) laid on generated dungeon maps by server and client alike
  (world.md "Layout overlays"). Step 2 built 2026-12-16 (EDIT-003): the editor's Dungeons tab
  edits overlays offline. Step 3 built 2026-12-16 (EDIT-004, protocol 129): admins edit the
  dungeon they stand in live, with save (backed up), revert and the admin log. 2026-12-17
  (Austin's priority 3): room to grow and solid props (DUNG-001, EDIT-007, protocol 132),
  Abyss layouts (EDIT-008, protocol 133), realm places edited live at every copy (EDIT-009,
  protocol 134), props, solid props and camps in realm places with export/import (EDIT-010,
  protocol 135; camps kept 4 tiles apart after REV-079). Recovery verified in isolation
  2026-12-17 (PC-07: `tools/editor-recovery.sh`, 17 of 17 checks incl. rollback to live
  555329e). Still open under EDIT-001: realm terrain outside places (biomes, roads).

**Older dungeons (DUNG-007, PB-04, Austin 2026-12-17 14:03 UTC §4).** Part 1 built (protocol
136): Wolf Den, Goblin Warren, Orc Stronghold, Renegade Keep and Demon Pit have three enemy
kinds, a miniboss, boss telegraphs and a mechanic, an objective and a feat; Demon Pit, Orc
Stronghold and Renegade Keep get a different map each opening (new styles `stronghold` and
`bastion`; `fort`/`keep` and Convergence unchanged). Clear rates the same or better, clears
2-16 s longer (world.md). Minibosses loot as ordinary kills (`boss_loot: false`). Waiting on Austin: their own loot tables, forge plans, a portal
source for Renegade Keep. Part 2 built: Overgrown Crypt and Riftbloom Hollow (miniboss, objective, telegraphs, feat) and the Abyss stages (telegraphs, one mechanic each). Renegade Keep natural portal built (PC-03). Demon Pit fans narrowed on its own minion rows (PC-06, Austin's card): 63% to 68% cleared, still under peers. Austin's 21:10 UTC notes for later: objectives only where they fit and shootable (DUNG-011), boss-by-boss gates (DUNG-012), bigger maze dungeons that push grouping (DUNG-014); scenery thinned now (DUNG-013). Left: human runs.

**Reward chest fix and a 420-slot bank (protocol 145, 2026-12-19).** Clicking a reward chest item or Take all did nothing because the server ignored the new chest action (BUG-010, fixed with a test through the real action path). The bank now grows to 420 slots, existing banks unchanged (BANK-001). Both wait on a human try on the test server.

**Austin's 2026-12-18 playtest list, gameplay part (protocol 138).** Done in this batch: Mage reworked from Stasis to Hex build-and-detonate (CLASS-008, Partial until played), no ore from kills now that veins exist (GATH-010), eggs can be taken out of the basket (PET-008), multi-select scrapping (CRAFT-010), and a chat notice when saved loot bags come back at login (BUG-009). **Next (planned, CRAFT-011):** timers for scrapping, smelting, crafting and the other station jobs, like station upgrades; enchanting stays an instant roll. Possible follow-ups: a Hex detonation VFX, residents mining ore veins (they no longer get ore from kills). **Reward chest (MON-007, protocol 142):** item rewards from missions, the pass and the calendar now wait in a gold chest beside the bank chest in the hideout; gold still goes to the bank. **Finite gathering nodes (GATH-011, protocol 143):** every vein and fishing spot holds a fixed, shared amount, mined a piece at a time with a bar over it; walking off freezes it and it never refills (per-realm ore supply now bounded; numbers with the economy thread).

**Older dungeon rewards and Abyss stage rewards (PC-02, PC-04, Austin 2026-12-17 18:00 UTC §2 and §4).** Candidate built behind `--older-dungeon-loot` (off, protocol 137): a forge plan on each of the seven older dungeons' bosses for a piece at home there, an early second home of the Wild Hunt armours at Wolf Den, and one T8 class piece (no Legendary or Divine) from each Abyss stage boss before the throne. Measurements and the combined analysis for the reviewer: [older-dungeon-rewards-2026-12-17.md](older-dungeon-rewards-2026-12-17.md). Reviewed and switched on by the reviewer (REV-087) with the doc's section 9 defaults; Austin may still change them.

**No hitches when things appear (PERF-002, 2026-12-18).** Monster/character art is never built in a frame or waited for (a missing one shows a few frames late); rosters built ahead include minibosses and adds; pet art read on a side thread before the incubator needs it. 100 arriving bots: worst frame 61-268 ms to 33-41 ms. Next: Austin's play confirms.

**Smooth on low-end hardware (PERF-001, 2026-12-18).** Client ground and wall passes made cheaper (1080p on 2 cores p50 22 to 13 ms); idle server tick about halved (asleep monsters skipped in the frame build, boss lairs once a second). Next: art built ahead at lower priority for 1-2 core machines; client memory (~1.1 GB). docs/performance-low-end-2026-12-18.md.

**Live freezes (PB-01, STAB-015, 2026-12-17).** Tick diagnostics on `/status` (`ticks`, `ticks5m`) and in `data/tickstats.log` (percentiles, over-50/100/250/500 counts, phases, commands, CPU steal/pressure); slow.log at 50/100 ms with what the tick did. The reported freezes were the old STAB-001 lines; no code-path stall reproduced on live-like runs (docs/server-pause-investigation.md). Next: read the ops report once humans play on the new build.

**Stream A, persistence and server authority (2026-12-16, DR-10).** Done and live with protocol 127 (run 49851793512): loot bags saved with their owner (D4, PERSIST-014), wall-clock station and incubator timers (STAB-010), the hand-over (STAB-003), recall rules (STAB-005), death edge cases (STAB-006), client-authority audit (STAB-012), item ids shown to the owner and kept on every path (PERSIST-008), the Market rarity rollback guard in the release workflow, the Market history message. `tools/persist-suite.sh` runs the whole persistence and concurrency suite (PERSIST-009), real sockets included. CLIENT-007 is deferred to the UI polish pass (Austin).

**UI/UX overhaul (Austin, 2026-12-16).** A dedicated thread works through [UI-DIRECTIVE.md](UI-DIRECTIVE.md) phases 0-4; ledger and state in [ui/UI_HANDOFF.md](ui/UI_HANDOFF.md). Batch 1: class panel overflow, shared requirements lists on the Hideout stations, toggle control, scrap confirm. No UI deploy without Austin.

**Content freeze (Austin, 2026-12-15, from the integrated commit).** The Protocol 107
corrections and the danger 1-20 dungeons are integrated into `main` (protocol 119) and the
audit package and drop calculator are rebuilt from that one commit. **No new content** (items,
enemies, dungeons, sets, mechanics) until the consolidated balancing and economic audit
finishes; fixes found by the audit and Austin's decisions on it are the only changes. No price,
drop rate or monetization is final and nothing is deployed publicly until he approves. The open
decisions are in `tools/audit-export/manual/unresolved_decisions.md` (the package's
`unresolved_decisions.md`).

**Live fixes from Austin's playtest (S54, 2026-12-15, branch `p119/livefix`, protocol 121):**
enemies in dungeons are sent to the player again (server: snapshot rows filed by real
position past tile 4,096); the Potion of Recall is used by double-click and sits in a quick
slot; a press on an item lifts it only after a 5-pixel move or a 0.25 s hold, so double-click
works. See [live-bugfixes-2026-12-15.md](live-bugfixes-2026-12-15.md). Not deployed.

**Client smoothness (S55, 2026-12-15, branch `p119/client`, protocol 121 unchanged):** the
window opens at once (was 16-19 s: every skin was built first, 7.7 GB); skins are built on the
side as monsters appear; connecting and the world map no longer freeze the screen; switch
character 0.1-0.2 s; quit at once. See
[client-smoothness-2026-12-15.md](client-smoothness-2026-12-15.md). Not deployed.

**Phase A stability, part 1 (S56, 2026-12-16, branch `p121/phase-a`, protocol 121 unchanged):**
built monster sprites are held to a budget (`LOTL_SPRITE_MB`, default 1024 MB); skins not drawn
for a while are let go and built again when next met; a dungeon's monsters are built as its
portal comes near. See [phase-a-stability.md](phase-a-stability.md). Not deployed.

**Market API design and economy simulation (S69, 2026-12-16, MKT-009 / ECON-013):** the
read-only Market API is designed but not built ([market-api-mkt009-2026-12-16.md](market-api-mkt009-2026-12-16.md)).
tools/econ-sim models populations from 10 to 10,000 players over 30 days to 10 years
([economy-simulation-econ013-2026-12-16.md](economy-simulation-econ013-2026-12-16.md)).
The §19 monthly-vs-seasonal budget decision stays Austin's. The research references (ECON-018) are
in [research-references-econ018-2026-12-16.md](research-references-econ018-2026-12-16.md).

**Administrative economy report (S69, 2026-12-16, ECON-014):** tools/econ-report reads the
server logs offline and reports supply, issuance, sinks, wealth distribution, items, resident
stock, spreads, shocks, price indices and abuse, with alerts that only print. There is no
in-game window.

**Pets: hatching up off (S70, DR-01):** egg rarity decides pet rarity (`--egg-hatch-up=off`,
verified in kernel/tests/egg_hatch_off.rs; the reviewer switches it on). Every egg route and the
wait for a specific pet are in [egg-sources-dr01-2026-12-16.md](egg-sources-dr01-2026-12-16.md).

**Progression-path check (S70, DR-09):** the station figures hold. The four stations share no
purchase. Kill-dropped Iron Ore covers 68% of their Iron bars, which corrects 213 h to 206 h fresh
and 87 h to 80 h endgame. 81% of the time is essence from ordinary play. Buying all four costs 23M
at live guides (docs/progression-dr09-2026-12-16.md).

**Seasonal reward model (S70, DR-04, modeled):** tools/econ-sim/seasonal_dr04.py runs 60, 75 and
90-day seasons (15M free / 30M member inclusive, pass returning 75%) under no, low and high
purchased gold, with completion, retention and adoption variants
(docs/seasonal-dr04-2026-12-16.md). Candidate only.

**Market keeps rarity, built behind a flag (S70, DR-02, protocol 127):** `--market-rarity` (off)
gives each rarity of a design its own Market book; enchantments are still wiped, and the player
confirms once. Saved offers are read with their rarity whatever the flag says. The material
unit-price fix (D2) and `--uncapped-values` (off) ride along. Plan and tests:
market-normalization-review.md §4. Stream C's screens (rarity on offer cards, rarity chips, a
rarity price table, the enchantment dialog) are built under the same flag. Turning it on needs Austin.

**Specific-item acquisition times (S70, DR-08):** tools/valuation/acquisition.py gives the mean,
median, p90 and p99 for every design and rarity across all sources combined, for fresh,
intermediate and endgame players (docs/acquisition-dr08-2026-12-16.md). Findings: the forge sets
tiered Legendary and Divine times, and the 49 Untiered pieces that only the event pool gives need
a pool decision.

**Item valuation candidate (S70, DR-03):** tools/valuation gives every item and rarity a
candidate value in Austin's appraisal bands (docs/valuation-dr03-2026-12-16.md). It is a
registry only and nothing live changes. The D2 unit-price fix and the uncapped-guide flag go
with protocol 127.

**Economic audit rebuilt (S69, 2026-12-16, ECON-015 partial):** the audit package was rebuilt at
0c114af (validation 21/21, 574 tests passed). It now has a §40 index (`economic_audit_index.md`),
approved vs experimental candidates, the dashboard and the S69 reports. Guide prices and the
recommended configuration wait on Austin.

**Currency accounting (S69, 2026-12-16, ECON-011 / RES-004):** every gold the ledger mints
or burns is counted under a named flow, and `currency.tsv` shows where the gold is (human,
active, resident, tester, ground) with a reconciliation column. economy-residents.tsv now has
the residents' gold by origin, listings, sales to humans and unsold units.

**Offline economy dashboard (S69, 2026-12-16, ECON-016, ECON-004 partial):** tools/econ-dashboard
writes one offline HTML file (also in the audit package): item registry with editable proposed
guides, profitability calculators, dungeon coins, and the currency/membership/pass/resident
simulator; CSV/JSON export with stable ids. It complements drop-calc.

**Capped server logs (S69, 2026-12-16, PERSIST-013 / REV-028):** economy, market, items, abuse
and slow logs rotate at a size cap and keep one or two old files (at most ~227 MB per world).
See [operations.md](operations.md) "Log files".

**Market reports (S69, 2026-12-16, MKT-007/008):** tools/market-report prints spread and
flipping and shock and dip tables from market-stats.tsv.

**Market statistics (S69, 2026-12-16, MKT-005/006):** market-stats.tsv by 5-minute, hourly and
daily window, and market-events.tsv. See [economy-config.md](economy-config.md).

**Market trade records (S69, 2026-12-16, MKT-003):** market-trades.tsv carries every P121 §29
field. See [economy-config.md](economy-config.md).

**Item lifecycle telemetry (S69, 2026-12-16, ECON-012):** economy.tsv counts where gear is held
and what is consumed, destroyed or listed plain. See [economy-config.md](economy-config.md).

**Profitability by activity (S69, 2026-12-16, ECON-005, report):** combat past danger 4 is far
above P121 §17 at guide prices; gathering near it. See
[profitability-econ005-2026-12-16.md](profitability-econ005-2026-12-16.md).

**Continuation directive, stream B (2026-12-16, CD-02 to CD-05):** candidate homes for the 49
event-pool-only Untiered pieces, the forge rarity factors with targeted candidates (F1
recommended), the registry revalued with those homes, and live coin telemetry in economy.tsv. All
of it waits on Austin except the telemetry. See
[continuation-stream-b-2026-12-16.md](continuation-stream-b-2026-12-16.md).

**Austin's D1-D4 (2026-12-17, ED-01..05, protocol 131):** catalysts by tier (Untiered 3/10), open world 65% with boss multipliers resized, catalysts x2 at danger 10-15 under F1. Rerun done; with the reviewer for private activation of `--ut-homes`, `--boss-redistribution`, `--forge-f1` (see the last section of [stream-b-combined-2026-12-16.md](stream-b-combined-2026-12-16.md)).

**Stream B decisions (Austin 2026-12-16 22:19 UTC, SB-01..06, protocol 130):** Untiered time
categories for all 174 pieces (`--ut-homes`), boss loot B+C (`--boss-redistribution`, sized to
1.25x for an organised four), forge F1 (`--forge-f1`) with the catalyst's own table, the
combined validation, the registry recalculated (liquidity, substitutes, purchasing power) and
coin telemetry by danger. All flags off; next: reviewer review, then Austin's D1-D4 (Untiered
forge scarcity, solo open world, intermediate catalysts, tier gap). See
[stream-b-combined-2026-12-16.md](stream-b-combined-2026-12-16.md).

**Dungeon coin stacks (S69, 2026-12-16, ECON-010, `--dungeon-coins`, on since 5d91bc5 with Table B):** P121 §16's
clear coin rolls instead of kill pouches. 2026-12-16 17:01 UTC: Austin approved Table B (2-3% jackpot
stacks, inside every stage's gold band with 5 min between clears) and coin drops may be enabled;
`DUNGEON_COINS` now holds Table B; the reviewer switches the flag on in the bundled release. See
[dungeon-coins-econ010-2026-12-16.md](dungeon-coins-econ010-2026-12-16.md).

**Drop calculator (S69, 2026-12-16, ECON-003):** the Economy panel shows the deployed
economy (rarity B, gathering, bars, essence, catalyst) against old live.

**Guide prices (S69, 2026-12-16, ECON-002, report):** the guides were recomputed against the
forge and workbench routes. Pricing anchor waits on ECON-006 (Austin). See
[guides-econ002-2026-12-16.md](guides-econ002-2026-12-16.md).

**Untiered rarity (S69, 2026-12-16, protocol 126, candidate `--ut-rare`, off):** Untiered home
rows /25, plan rows /20, a blueprint uses up its plan; a named piece 36-127 h fresh by drop,
blueprint 1.02-1.67x of that. Waits on the reviewer. See
[ut-rare-rev019-2026-12-16.md](ut-rare-rev019-2026-12-16.md). Not deployed.

**Tech art stream (2026-12-16):** BUG-005 proven in game; FX-008 code-drawn rounds, warp and
sparkle replaced; FX-009 own looks for 29 special uniques; FX-013 missing-art register. Sentry turret per
Grenade from Austin's AI turret sheet (device `look_of` rows; ballista kept for T0-T2).

**S58 review round 1 (2026-12-16, protocol 122):** element hit/cast art, muzzle flashes, self
status loops, status marks on enemies and players (new snapshot tail), Bolt Case icons, FX-006
sheets; matrix 0 placeholder, 0 procedural. Waiting on the reviewer.

**Ability physical objects (S58, 2026-12-16, on main, protocol 121 unchanged):**
thrown grenades, bombs, decoys, summoned spirits and boss eyes drawn as the things themselves
(upright art over their ground ring); a grenade on its fuse shows its blast reach filling.
Part 3: the decoy is a small training dummy, the Sentry a ballista turret that turns to its
target; devices puff, wreck or dispel as they go; steps and dashes, buffs taking hold and form
changes have effects; stun stars, haste, shield and cloak art; Druid forms have skins. Left:
enemy and other players' statuses (need protocol), 4 missing item icons.
See [fx-coverage-matrix.md](fx-coverage-matrix.md). Not deployed.

**Phase A stability, part 2 (S57, 2026-12-16, branch `p121/phase-a`, protocol 121 unchanged):**
account claims, take-overs, hand-overs, hand-over requests and the release's files are done on
a thread of their own; a player entering or changing world no longer costs everyone a tick on
a slow disk, and ownership stays in one place. See
[phase-a-stability.md](phase-a-stability.md). Not deployed.

**Loot, gathering and upgrade economy (S59, 2026-12-16, branch `p121a/econ`, protocol 121
unchanged):** measured live and built Austin's amendment P121-A candidates (rarity by danger,
ore rates, upgrades in bars) behind server flags that are off by default. See
[economy-progression-2026-12-16.md](economy-progression-2026-12-16.md). Not deployed.

**Directives of 2026-12-15, section 5 (remaining correctness issues), S47:** approved live
corrections. Fishing gives 1-3 fish, a third each (it always gave 1; FINDINGS 26), and a rod
lands the fish its tier allows (it always landed Perch; the same defect)
([fishing-rng-correction.md](fishing-rng-correction.md)). The Permadeath-to-Softcore
conversion is checked on the server (standing by the Fatekeeper, as the client asks) and kept
as a dated history per character (FINDINGS 9; gameplay.md "Conversion"). Cross-mode trading
is intentional and now has regression tests (`cross_mode.rs`; FINDINGS 11). Seasonal event
availability reviewed, nothing changed ([seasonal-availability-review.md](seasonal-availability-review.md);
FINDINGS 13): options for Austin.

The text below is the earlier plan, kept for its history.

**Austin's directive (2026-12-13)**: [directive-2026-12-13.md](directive-2026-12-13.md) answers
the master audit (Claude Doc https://claude.ai/artifact/4LL2jBvshPttCiWQXvE8Qu) and sets this
order. Shared systems first, one implementation per mechanic, a vertical slice before any mass
boss or item redesign, everything data-driven and server-authoritative, results recorded per
phase in the audit doc. Release only on his explicit approval.

Content to build toward is Austin's catalogue of 2026-12-14,
[content-design-2026-12-14.md](content-design-2026-12-14.md): per-class special gear and sets,
name ladders, 20 dungeons (danger 1-20), shared rings and sets, seasonal bosses. Its vertical
slice for phase 5 is Quarantine Sector (danger 4, Patient Zero), Dead Observatory (12, The Last
Astronomer) and Convergence (20, The Architect). Austin 2026-12-14 (addendum at the end of the
directive file): the Abyss always stays as the realm-close finale; danger scales smoothly 1-20
and the world grows to fit; dimensions get procedural settings weighted by their name; the
equipment architecture may change where play improves. The equipment overhaul (multi-family classes, Axe, Hammer, Scythe, Shotgun,
Crossbow revived, ability kinds, per-item definitions) is APPROVED with amendments:
[equipment-review-2026-12-14.md](equipment-review-2026-12-14.md). Added work from it: review
item id capacity before the content expansion (never renumber), engine-level rules for
equipment swapping (active abilities, summons, forms, cooldowns, set bonuses, proc and
projectile limits), alternative families dropping from T2-T3, Rogue + Crossbow and Assassin +
Katana as experiments to test, a missing-asset manifest checked against the art archives.
Austin 2026-12-14 (later): Blade is not a family of its own any more: old Blade items belong
to the Sword family (short swords, shared by the sword classes) when item definitions land
in phase 6, keeping their value. The local item viewer is now in the dev client
(Items page, 2026-12-14); live item stat editing (directive 7.8 item editor) is still to come.

**Art from Austin's asset archive (2026-12-14)**: Herosmith stand-ins for the fourteen new
classes, Cloak icons, ore vein world art, T7-T10/UT icons for every family that showed tinted T6 art
(Claude's picks, Austin swaps any he dislikes). Sheath icons are made from the Katana pictures since
2026-12-14 (real scabbard art welcome). Still waiting on Austin: real class sprites. Status and the
file mapping: [asset-mapping.md](asset-mapping.md).

1. **Combat engine** (in progress). Done (protocol 52): Stasis, Invulnerable, Petrified,
   Unstable, Darkness, in-combat regeneration (knobs), armour-piercing and wall-passing shots,
   per-effect crowd-control durations and resistance windows, per-enemy and per-phase
   immunities. Protocol 53: Confused, Blind, Drunk, Hallucinating with the Reduce screen effects
   setting; delayed acceleration with speed limits, delayed and stopping turns, loop and
   orbit paths; fast bullets no longer skip walls; the full damage pipeline test. Homing, beams, Hexed and the temporal effects landed with phase 2. Open: status rules as
   content data (stacks, ticks, cleanse). Listed again below as first written: Blind, Confused, Hexed, Drunk, Hallucinating with accessibility settings, Time
   Lock / Temporal Slow / Temporal Banish, delayed acceleration and speed limits, delayed and
   stopping turns, homing, parametric paths, beams, swept collision, a deterministic test of
   the whole damage pipeline with documented order and rounding, regen knobs.
2. **Shared primitives** (in progress). Done (protocol 54): devices, one system for summons,
   turrets, decoys, traps, thrown and fused explosives, totems, auras, cleanse and triggers
   (gameplay.md "Devices"). Protocol 55: forms, one transformation system (gameplay.md
   "Forms"), with Hexed, Time Locked, Temporal Slow and Banished on a 64-bit status mask.
   Protocol 56: chain attacks on any shot, hold and release on any ability.
   Protocol 57: beams (shot path) and homing (seeking devices).
   Open: secondary attacks, enemy-owned devices (phase 4), per-encounter projectile budgets, form looks for other players (needs art and a
   wire field), dev-client pages to place and edit devices and forms.
3. **Class abilities** (in progress). Second pass on main (protocol 59: styles of Soldier, Archer, Paladin, Mage, Summoner on devices and temporal effects; a device may leave others). First pass (protocol 58): twelve classes on
   the shared primitives (gameplay.md "Class abilities on the shared primitives"). Open:
   the ability styles reviewed class by class; Soldier's chained explosives and tactical
   support styles; Summoner archetypes per mace; Paladin auras as devices; Archer special
   arrows; per-class tuning by Austin; form art. Originally: all twenty (Soldier = grenades + chained explosives + tactical
   support; Summoner minions by equipped ability; Druid one form per charm).
4. **Enemy and boss toolkit** (in progress). First slice on main (protocol 60; gameplay.md
   "Enemy and boss toolkit"): shields and stagger, survival phases, guarded adds, hazards
   (enemy-owned devices), enrage, bullet budgets, flee/charge/blink, fixed/random aim, per
   enemy and per phase immunities (earlier), contribution (damage book, shields count).
   Built since (protocols 73, 84): telegraphs, a stagger meter, destructible hazards, enemy forms. Open: editor pages; no
   shipped enemy uses the toolkit until the vertical slice.
5. **Vertical slice** (built, unplayed): Quarantine Sector (danger 4), Dead Observatory
   (danger 12) and Convergence (danger 20) are on main (protocol 62; gameplay.md "Vertical
   slice"). Dungeon rows carry `danger` 1-20 for combat numbers; `tier` stays 1-10 for loot.
   Objectives are in (protocol 63: the boss is sealed until the dungeon's controls are set
   right with the interact key). Open: the dungeons' own drops (phase 6), an objective
   counter on screen, real art, a played run and tuning.
6. **Equipment** (started: the item registry is content, `content/items.json`, ARCHITECTURE-SPEC 3.3; protocol 64: sixteen weapon families with Axe, Hammer, Scythe, Shotgun and the Crossbow back, every class wields two or three, Blade folded into Sword, measured table in gameplay.md "Items"; protocol 65: the general set system, the twenty class sets with all 80 pieces, untiered rings, untiered gear as T8-strength sidegrades (gameplay.md "Items"); protocol 69: the twenty shared rings and twelve shared sets as stats and procs (gameplay.md "Items"); protocol 70: item effects as one-piece sets, twelve of the shared rings have their mechanic, all 33 procs tested one by one; next statistics into the file, own mechanics for untiered weapons, Nullstone and Equilibrium, effect text in tooltips, per-dungeon sources; open on families: bench recipes for the alternatives, untiered items for the new four, icons from the art thread): the 35 untiered redesigned as sidegrades, 20 class sets on a general set
   system, untiered rings, enchantment triggers, T7-T10 identities, Summon Power.
7. **Economy, gathering, permanent progression** (started, protocol 66: ores, ingots, coal and fish trade on the Market by the stack; the account's permanent record is kept: collection log, boss and dungeon records, class mastery points, with no rewards yet; protocol 68: the Record window in the Esc menu shows it, gameplay.md "The account's permanent record"; protocol 71: cooking makes real food, six kinds with long mild bonuses, one at a time; the protocol 67 fish-into-potions recipes are gone):
   blueprints, production statistics, support loot share, collection log, class mastery and
   account progression (prestige stays).
8. **World and dungeons**: danger 11-20, remaining boss reworks, room graphs, minibosses,
   treasure rooms, rare and flying enemies, conditional portals.
9. **Polish and release validation**: names, art, accessibility, load and migration tests.

Everything from Austin's long message of 2026-12-12 has landed (coins and repricing,
instances, permadeath/Graveyard/elixirs, clans/mute/minimap, missions/events/battle pass, and
this documentation). Now:

- 2026-12-13 UI cleanup (protocol 47): chat box and Space prompts at the bottom edge, no
  control hints in loot/bank/chat, server announcements once across the top (no chat spam),
  nothing overlaps at the top. Done.

- 2026-12-13 fixes (protocol 44): event boss banner trimmed and shown only in its realm until
  the boss is in sight, blue minimap skull, real realm name in the event notice; bank coin icon
  for big stacks; Market buy limits account-wide; forge Scrap (15% back); "Nexus" gone from realm
  names. Enchant caps and alternate abilities are a separate job. Then: no starting gold for
  players (residents keep 300K), one window at a time, shorter pass/calendar/missions text.
  Then (Austin 2026-12-13): calendar 500K a month, pass 1M a month, short gold labels
  everywhere, pets window abilities scroll, Stats tab prestige shows just "+3" and the
  character preview is centred and fitted. Daily missions cut to ~500K a month (4K each + 4K bonus, Austin). Forge Scrap fixed live (the server
  dropped its request); loot bags 2 min brown / 5 min the rest; no gear stat caps; instead each class's own
  levelled stats are capped (`class::base_cap`).
- Boss leash and bot pathing (2026-12-13, kernel only, no protocol change): room bosses keep
  fighting until the player is 3 tiles outside the room and wait 8 s before healing; dungeon
  boss rooms widened to 16 tiles so the stronghold and keep halls fit (Warlord Gorrak reset at
  his hall's side posts); residents no longer pace back and forth in lair doorways.
- Boss materials (2026-12-13, kernel only): bosses leave a handful of herbs/ore/essence by
  ring, and from ring 3 out one kill in 20 a big stack (10 + 4 x ring, 50 ore at ring 10).
  A stopgap until ore veins (below).
- Loot boost and Insurance Agent (2026-12-13, protocol 46): Fortunate enchant on any slot at
  most 10% a piece, Elixir of Fortune (+15% loot, 30 min of play, from bosses), the Insurance
  Agent in Pocket Dim (15% of stock value, covers one death). Open: an alchemy recipe for the
  Elixir of Fortune if Austin wants it craftable.
- Training dummies (2026-12-13, protocol 48): mannequins and archery targets in the hideout,
  hover hint "Type /dps to begin", `/dps` measures 5 s from the first hit and shows DPS over
  the dummy. Ability/DoT ticks that do not fly as bullets, pets and status procs are not
  counted yet.
- **Class and gear rebuild** (Austin, 2026-12-13, from his item review and the reference pack):
  - Done: his review applied (`tools/apply_item_review.py` puts the review's pictures in the
    icon atlas; names and prices in `item.rs`/`town.rs`): 101 new pictures, the Death Knight's
    skulls renamed (Blessings and Curses), Health/Mana Potion, Ditch Weed, Iron Ore, material
    prices 169/196/420, and the shields he drew for the Riot Officer given to the Knight.
  - Done: **Hunter and Riot Officer retired** (`class::PLAYABLE` is six). Their ids, numbers
    and gear families stay so old saves read; nothing makes, drops, sells or lists them
    (`item::all_gear` skips families nobody wears) and their saved characters are dropped at
    load (`persist::parse_text`).
  - Done: item ids 11 bits and class 4 bits (protocol 50); **Wizard, Ninja, Bard, Rogue**
    (class ids 8-11, families on id page 1, status Invisible; see gameplay.md).
  - Fixed: loot bags vanishing seconds after you walked on (`BAGS_PER_OWNER` 6 -> 30: every
    kill at a new spot makes a bag and the seventh took the first away).
  - Done 2026-12-13: stat pass against the reference (docs/gameplay.md).
  - Done 2026-12-13: mining, fishing, smelting, tools and ingot recipes (gameplay.md,
    "Gathering").
  - Done 2026-12-13: the roster of twenty (Priest, Warrior, Assassin, Necromancer, Mage, Witch,
    Sorcerer, Summoner, Samurai, Druid; Sheriff renamed), audited against the reference
    (gameplay.md). Owed for them: Stasis, a decoy, chaining lightning, minions, real forms.
  - Next: Market listings and a use for the new resources, awakened signatures and real art
    for the new families, boss toolkit, Untiered as sidegrades, item sets.
- **Combined test** of everything before any release. **Releases are on hold** until Austin's
  batch is finished, tested, verified correct and clean.

## Outstanding-work register (Austin's integration review, 2026-12-14)

The one list of work owed before phase 8 content, in order. Mirrors the master audit doc.
Statuses use the ladder: not implemented / engine foundation / content configured /
automated tests passed / client rendering verified / multiplayer verified / human
playtested / production ready.

1. Widen enemy-kind and dungeon limits: **automated tests passed** (protocol 72: 250 kinds, 64 dungeons, old key ids kept).
2. Boss telegraphs and encounter feedback for the three slice bosses: **automated tests passed**, cone seen on screen (protocol 73; ring, line and hazard outline not yet seen; no sound cue).
3. Loot tables and set sources for the three slice dungeons: **automated tests passed** (protocol 74; six designed items do not exist yet; no window shows a table).
4. Real-damage dungeon runs (deaths, healing, classes, builds, party sizes, disconnects): **automated tests passed** (protocols 75-76, `kernel/tests/dungeon_runs.rs`, table in gameplay.md "Real-damage runs"). Found and fixed a miniboss kill closing the dungeon. Quarantine Sector and Dead Observatory clear about as often as older dungeons of their tiers; Convergence is not cleared by any bot party (best 59%). Owed: Convergence tuning, set and Untiered builds, a human run.
5. Support loot eligibility (healing, buffs, debuffs, minion damage, objectives): **automated tests passed** (protocol 77, `kernel/tests/support.rs`, gameplay.md "Support earns loot"). No on-screen sign yet.
6. Mastery rewards and account progression (prestige stays): **client rendering verified** for the rank bonuses (protocol 78; five small stat rewards, Record window shows the next one). Not built: titles, cosmetics, achievements, class challenges as mastery sources.
7. Blueprints, resource sinks, production statistics: **automated tests passed** for blueprints (protocol 79; seven rows, Forge Plans tab seen on screen locked, no forge by hand) and for production counts (Record window Made tab seen with demo data). Not built: blueprints as drops, further sinks, a balance pass.
8. Item stats and patterns in the item file, instance ids, audit of saves, bank, Market escrow, enchantments, crafting: **automated tests passed** for stats and strength in the file (protocol 80: every gear row carries `stats` / `power` and wins over the code; `kernel/tests/item_rows.rs`) and for the compatibility audit (`server/src/persist.rs` `every_design_survives_a_save_the_bank_the_forge_and_the_market`: all 712 live designs as rolled copies or stacks through a save line, the bank, forge and reroll, and a Market offer; every old id still reads and has a row. Found and fixed: the 24 pieces of the retired Baton, Shield and Bolt Pouch families had no registry row). Instance ids: **automated tests passed** (`kernel/src/copies.rs`, `kernel/tests/copies.rs`; saved as `ids=` / `vids=`, events in `items.log`, duplicates caught at load; checked once by hand on a local server: ids saved and restored across two sign-ins). Still engine foundation: shot patterns in the file. Not built: ids sent to the client, a cross-save duplicate scan at server start. Not audited by test: a real save file from the live server, pet and clan data.
9. Untiered redesign, T7-T10 identities, enchantment triggers, Summon Power, Nullstone, Ring of Equilibrium, effect text in tooltips: **automated tests passed** for the Untiered redesign (protocol 81: ten weapons with their own fire patterns measured against their tier-8 twins, 22 abilities and armours with their own effects, all 48 procs fired), Nullstone, Equilibrium and Summon Power. Tooltip effect text is built, not seen on screen. Enchantment triggers on a kill and on a hit taken: **automated tests passed** (protocol 82, five enchantments). Not implemented: T7-T10 identities (the item rows can carry them; needs Austin: what each tier is known for). Tooltip effect, set and pattern text: **client rendering verified** (headless `--tip`, 2026-12-14).
10. Class ability leftovers and three builds per class: **automated tests passed** for absorb shields, hold-to-channel, mark-and-return and secondary attacks (protocol 83; one or two users each, gameplay.md "Shields, channels, mark-and-return, secondary attacks"); fixed dashes granting two seconds of Invincible. Nothing seen on screen (no shield bar, no mark drawn). Three builds per class (tiered, class set, another family with a shared set) are written down and measured in gameplay.md "Three builds per class, measured" (`kernel/tests/builds.rs`): **automated tests passed**; class sets cost about 300 health against tier 10 (Austin's call whether Untiered counts higher). Not built: the other classes' styles on the new primitives; no build played by a person.
11. Phase 4 leftovers: **automated tests passed** for the stagger meter (on four slice bosses), destructible hazards (Sentinel Eye, Mending Shrine) and enemy forms (`becomes`; engine only, no shipped enemy uses it) (protocol 84, gameplay.md "Enemy and boss toolkit"). With the stagger meters bots clear Quarantine Sector 4 of 6 and the Dead Observatory 6 of 6; Convergence 1 of 6 after its ordinary enemies' attacks were cut a fifth (the mixed eight; the mixed four reach 4%). Not built: a bar for the meter or a hazard's health, bots shooting hazards, editor pages.
12. Equipment-swap checks (active abilities, summons, forms, cooldowns, set bonus removal, proc recursion): **automated tests passed** for cooldowns carried over, proc counts restarting, summons leaving with their item, set bonus removal, health and mana against a changed maximum, and a kill proc never feeding itself (`kernel/tests/equipment.rs`). Not tested: swapping while in a form.
13. A development build for Austin to play: needs his yes to release.
14. Then phase 8. Old dungeons are kept; twenty dungeons is a target, not a cap.

## Register 2 (Austin's integration review 2, 2026-12-14 11:32 UTC)

His words: [integration-review-2-2026-12-14.md](integration-review-2-2026-12-14.md).
Protocol 84 is accepted; the register above is closed except its item 13 (the build was
released to the test server on his card, run 49275184988). Same ladder for statuses. Numbers
are provisional and recorded; work goes on without stopping for minor balance calls.

1. Tier identities and where tiers drop (T7 Elite danger 11-13, T8 Ascendant 14-16, T9 Relic 17-19, T10 Transcendent 20, overlapping): **automated tests passed** (protocol 87: dungeon gear goes by danger; the two slice dungeons at danger 12 and 20 use it today). Not done: the identities are not shown anywhere in the client; the open world has no danger above 10 yet (phase 8).
2. Untiered items with individual power budgets; each class set balanced on its whole effective power: **automated tests passed** for a first pass (protocol 86: strength by source danger in each row, `tools/ut_budgets.py`; `builds.rs` now measures health, Defence, bullets stood, one target and six; four sets adjusted one by one; sets sit at 80-117% whole power). Not done: budgets that weigh each item's utility and trade-offs one by one; support, crowd control, mobility and mana are not measured; the earlier "sets cost 300 health" finding was a ring artefact and is corrected in gameplay.md.
3. Investigate Druid staff with Bear Form, Death Knight Scythe, Knight Hammer; measure every weapon family: **automated tests passed** (protocol 85, `kernel/tests/families.rs`, gameplay.md "Weapon families where they differ": six situations for 38 class and weapon pairs; Bear Form, Hammer and Scythe changed). Not measured: survivability per family, enemies that shoot back, ability synergy beyond Bear Form.
4. Scalable content ids: **automated tests passed** (protocol 89; ARCHITECTURE-SPEC "Content ids"). Enemy, device and shot kinds are sixteen bits in memory, saves and records; on the wire 15, 9 and 10 bits in the bits the old records had free, so an entity record is still 9 bytes and a volley 13 (pinned by test; the event message, a mission and a record entry grew one byte each). Limits now 32,000 enemies (109 used), 511 devices (53), 1,024 shots (86). Dungeons stay at 64 (13 used): their number is in key item ids, and 64 is three times the 20-dungeon target; the way to widen them is written down, not built. Effects (statuses) stay a 64-bit mask, 36 used. Test `kinds_past_a_byte_work_like_any_other` runs a pack of 900 enemies, 700 shots, 400 devices.
5. Smarter automated testers: **automated tests passed** for leaving telegraphs and ground effects, shooting breakable hazards first, keeping weapon distance, healing others and going to them, shields under fire (gameplay.md "Residents that read the ground"). Bots clear Quarantine Sector 6 of 6 (was 4), Dead Observatory 6 of 6. Convergence is back at its designed damage (the cut of e5931f9 undone) and falls to the mixed eight only; parties of four lose to the volume of shots in the first rooms. Open: saving burst for stagger windows, other consumables, a human run to judge Convergence's numbers.
6. Convergence's and the slice's missing unique rewards (Vial of Black Rot, Event Horizon, Architect's Seal, Realitybreaker, The Origin, Mantle of Creation): define slot, classes, source, mechanic from the master catalogue, then build: **automated tests passed** (protocol 90; provisional definitions in gameplay.md "Dungeon loot tables"; stand-in icons; no human run).
7. Item integrity: **automated tests passed** (protocol 88; ARCHITECTURE-SPEC section 3 "Item integrity"): duplicates quarantined and kept (`copies.rs`), saves of several accounts written as one journalled batch with recovery at start (`store.rs`), every save scanned for ids claimed twice at start and by `server --scan-items`, admin panel Quarantine / Release / Discard (seen on screen). Market escrow, crafting and reward replay hold by construction and are covered by the older tests named there. Open: ids to the client, Graveyard and mail in the scan, picking which quarantined copy, a real server killed mid-save by hand.
8. Blueprints as physical drops, rare recipe unlocks, tradeable blueprints: **automated tests passed** (protocol 91; forge plans, gameplay.md "Blueprints"; one rare recipe; tooltip seen, no human run). Food stays apart from potions (done).
9. Mastery beyond stat bonuses: **client rendering verified** for feats and titles (protocol 92; gameplay.md "Feats and titles"; 47 feats, 31 titles, no stats; Feats tab seen on screen, title over a name not). Not built: cosmetics, per-run challenges.
10. Phase 8 preparation and tooling, then the danger 11-20 world from the master content catalogue (regions, populations, rare enemies and spawn limits, flying enemies, conditional portals, world events, room graphs, minibosses, optional objectives, treasure rooms, personal loot tables); each dungeon validated on its own: tooling **automated tests passed** (`server --content-report`, docs/content-status.md, dungeon row `status`; 4 of 15 dungeons meet the standard, 10 of 20 danger levels have no dungeon); the danger 11-20 content itself: Primordial Grove (danger 11) and Crownless Keep (13) **automated tests passed** (2026-12-14, docs/main-chat-work-log.md; its region outside waits for the danger-past-10 world), the rest not implemented.
11. Art: Herosmith direction, no mismatched stand-ins, an explicit missing-art register for every sprite, animation, icon, projectile and effect: the register exists for items only (asset-mapping.md); owned with the art thread.
12. Master audit tables refreshed; old "missing" findings marked historical: done 2026-12-14 14:20 UTC (status table of 32 systems, this register, a "Needs your call" list of ten provisional readings); owed again with every commit.
13. Combined integration tests: **automated tests passed** for the kernel's side (`kernel/tests/integration.rs`, eight scenes: two bosses dying in one tick, a striker who drops out before the kill, two players on one bag slot, twelve at the door of a dungeon capped at five, a trade with stale, doubled and burst messages and a drop at the accept, one effect from many hands, 200 residents for three minutes run twice to the same hash, 50 players and 20 bosses firing in one room). Each ends with the ledger audit and the one-id-per-item check. Found and closed: a blow on an already dead monster paid its loot and record again (only reachable through the tools' strike, not through bullets). Not done: a real socket with delay and loss between a server and clients; high latency is tried only as late, repeated and out-of-date commands.
14. A private development build apart from public deployment; no public release without his yes: the test server is the only deployment today.
15. Asked by Austin 2026-12-14 12:45-13:37 UTC, all built: stack counts for resources and food (protocol 90), admin free shop and god mode (protocol 93, **client rendering verified**, live since run 49301674317), Potion of Recall and permadeath or softcore per character (protocol 94, **client rendering verified** for the screens, release run 49307203590), real projectile and device effects (art thread, 5df1f35).

## Register 3 (Integration Review 3 and the softcore and economy directive, 2026-12-14)

The open-work list from protocol 95 on is **[consolidated-requirements.md](consolidated-requirements.md)**
("Register 3", 23 items, with the merged requirements and the list of superseded decisions).
Register 2 above is history. Austin's words: [integration-review-3-2026-12-14.md](integration-review-3-2026-12-14.md),
[softcore-economy-directive-2026-12-14.md](softcore-economy-directive-2026-12-14.md).

**Stability and economic integrity pass (2026-12-14, feature freeze until it ends).** Register 3
S-items in consolidated-requirements.md. Done: S1-S6 (P0 integrity fixes), S7-S10 (Austin's
rulings: permadeath destroys gear, insurance removed, no equipment buy limit, shop T0-T3),
S11-S16 (P1: admin and calendar gold telemetry, purse-move tax, Market history, 64-bit prices,
abuse protection verified), S17-S20 (P2: tooltip and key fixes, loot investigations), S21-S22
(asset-path abuse and stress tests; 1,000 players a world measured at 53 ms a step, over budget).
S23 (cross-world Market requirements, design only), S24 (audit package tooling updated). Next:
the package and calculator rebuilt from one commit, then the final report to Austin. Dungeon work resumes after the pass.

**Protocol 107 review (Austin, 2026-12-14 evening): next development.** 7c72e19 is the
pre-balancing baseline (branch `baseline/pre-balancing-7c72e19`); no public deploy. In order:
1. Performance to 1,000 players a world: **done (S25)**, [performance-1000-report.md](performance-1000-report.md).
2. Explicit loot configuration for danger 1-20 and the six unique identities: **done (S26,
   S27)**, [loot-config.md](loot-config.md), [unique-rewards.md](unique-rewards.md). Names,
   egg icons and package corrections: **done (S28-S30)**.
3. Measurement tools and audit data for the 20 classes: **done (S32)**,
   [class-benchmarks.md](class-benchmarks.md).
4. Global Market design doc: **written (S31)**, [cross-world-market-requirements.md](cross-world-market-requirements.md); not built.
5. Dungeon work: resumes on branch `dungeons/resume`, cut from main after 1-4. On the branch
   so far: The Hollow Fields (the last world event boss dungeon, protocol 108), Deadman's
   Crossing (danger 14, protocol 109), Blacksite (danger 15, protocol 110) and Broken Hour
   (danger 16, protocol 111) Hollow Prison (danger 17, protocol 112), Reflection (danger
   18, protocol 113) and Uncreation (danger 19, protocol 114); the danger 14-19 ladder is built
   (main-chat-work-log.md sections 25-31). Then the missing lower levels: Forgotten Hamlet
   (danger 1, protocol 115, section 32) Witchmire (danger 6, protocol 116, section 33) and Bunker 17 (danger 7, protocol 117,
   section 34) and Crimson Monastery (danger 8, protocol 118, section 35): every danger level
   1-20 has a dungeon on the branch.
6. Completion review section 10, combat investigation (no rebalance): **measured (S40)**,
   [combat-investigation.md](combat-investigation.md). Found: piercing re-hit bug, Riftreaver
   shot count for the Death Knight, guarded adds possibly placed out of reach; Druid melee forms,
   Bard's Ballad and Summoner wisps are real problems. Fixes await Austin's decision.
7. Approved equipment work (branch `bal/equipment`, 2026-12-15): **Staff of the Shattered
   Veil and bugs B1-B3 done (S37)**: piercing re-hits and Riftreaver's shot count fixed, B3
   refuted by test. **Poison chain safeguards (S35)** and **five item corrections, Echo
   Chamber, Prospector and Alchemist (S36)** done with provisional numbers; the 3- and
   4-piece Prospector and Alchemist bonuses cannot be worn and wait for Austin.
   **Measurements (S39)** done: [equipment-measurements.md](equipment-measurements.md)
   (`equipment_measure.rs`, ignored long runs); they found and fixed an echo that cancelled
   an attack in the same tick and chain pools that let their own infections' poison lapse.
   For Austin: the Vial under the shared chain limits, Echo Chamber ahead of Architect's Seal
   on 18 of 20 ability builds, a 4-piece Alchemist worth about 21,500 gold an hour at T10.

**Protocol 107 completion review, section 5 (the six signature uniques):** measured, nothing
rebalanced (S43, 2026-12-15, branch `bal/uniques`): [unique-utility.md](unique-utility.md)
(`unique_utility.rs`, 13 fast tests and ignored seeded runs). The Event Horizon survival lead
is explained (2026-12-15, branch `bal/eh-lead`): the survival harness's leash, not the staff;
held in the fight the Singularity lowers damage taken by 12-17%. No gameplay change. Open for
the harness: every survival figure (here and in class-benchmarks.md) is shaped by that leash.
Proposals wait for the consolidated balancing audit.

**Protocol 107 completion review, section 11 (pets):** investigated, measured and proposed,
nothing changed (S41, 2026-12-15, branch `inv/pets`):
[pet-economy-investigation.md](pet-economy-investigation.md). Three provisional egg formulas
wait for the balancing audit.
Second pass (S46, 2026-12-15, branch `p119/pets2`): Formula C by encounter danger, Legendary
and Divine off the incubator, and a cap on hatching up built as options, all off by default and
measured one at a time (§11 of that doc); egg and pet lifecycle telemetry live in the ledger and
`economy.tsv`. The choices wait for Austin and the balancing audit.

**Protocol 107 completion review, sections 8-9 (2026-12-15):** firearm display names applied
(S33, [firearm-names-register.md](firearm-names-register.md)); every remaining Market purchase
limit removed (S34).

**Protocol 107 completion review, sections 2-4 (loot architecture):** built (S38, S42,
2026-12-15, branch `bal/loot`). Live loot is unchanged except that the six signature uniques left
the general Untiered pool ([loot-config.md](loot-config.md) §6, §8, §9); every Untiered item's
source is in [untiered-source-register.md](untiered-source-register.md) (75 proposed class
changes wait for Austin); the candidate danger 11-20 configuration is measured against live in
[loot-candidate-comparison.md](loot-candidate-comparison.md), not approved for production.

**CD-07 (2026-12-16):** every Untiered icon now matches its item's family, type and slot (55
re-chosen, sheaths derived from katanas); checked in the pack and on equipped gear in the
game. See HANDOFF.

**Protocol 119 loot directive (S45, 2026-12-15, branch `p119/loot2`):** live unchanged. The
candidate keeps potions on the tier row (`potions_by`), so the event dungeons it moved keep their
10.5% potion chance; the boss Divine discrepancy is sampling noise (no RNG defect, audited in
`kernel/tests/loot_rng.rs`); the 119 flagged items are reviewed one by one in
[acquisition-review.md](acquisition-review.md), nothing applied.
**Economy Architecture directive (S48, 2026-12-15, branch `p119/econ`, protocol 120):** pricing
layers and per-item guide overrides (none set), the Market price limit raised to its technical
limit, residents' economy and abuse telemetry logged apart from players; reports only for plain
listings, the gold generation model and monetization (economy.md, economy-config.md). Prices,
the guide band, normalization, resident buying and gold issuance wait for Austin.
**Benchmark method and encounters (S53, 2026-12-15, branch `p119/bench`):** harness only. Survival
and kill rows remeasured inside the leash with engaged time, threat target, a Stasis rule and a
dodging variant; Convergence trash and Demon Pit investigated by enemy
([benchmark-method-and-encounters.md](benchmark-method-and-encounters.md)). No nerf or rebalance;
the Abyss stages are still unmeasured.

## Planned (suggested order, not all approved by Austin)

1. **Play-test the whole loop** now that it is complete, and fix what it shows (balance of the
   new x1000 prices, elixir caps, mission rewards, permadeath feel).
2. **Item refine pass** (Austin, 2026-12-13: next set of tasks): he sends icons, names and
   screenshots of items to remove or change; then every item for every class is refined. Swap
   the T7-T10 and UT placeholder names (`item::WEAPON_NAMES` etc., `UT_ITEMS`) and tinted icons
   for his (index keys "Sword/9", "Sword/UT"); maybe UT rings; tune tier prices and UT odds.
3. **Danger past 10** (Austin, 2026-12-13): push the realm's boundaries out to danger 20
   (more rings or a further zone), levels 10-20 drop T6-T10 (`gear_tier_for` already maps it),
   purple minimap edge at 15, and the highest-level dungeons that drop UT items. Needs monster
   tiers past 10 (`config::MAX_TIER` = `terrain::RINGS`, `DROPS`, `GEAR_DROP_PCT`).
4. **Ore veins and harvesting** (Austin, 2026-12-13): ore vein deposits placed by realm
   generation (richer further out), a pickaxe tool and a mining animation; maybe herb patches
   too. When it lands, cut the boss material stopgap (`config::boss_materials`) back.
5. **Safety net**: TLS for game traffic, off-site backups, save on shutdown/crash, password
   change.
6. **Real payments** with Steam (Austin, 2026-12-12: wait for Steam, no Stripe/PayPal):
   Purchase Gold and the premium battle pass. Unique seasonal items with their own art for
   the holiday events.
7. **Onboarding**: new-account tutorial (Austin: teach through tooltips and a tutorial, not
   on-screen text).
8. **Classes**: Ninja next, then 4-6 more; deduplicate gear by sharing families (Shop/Market
   lists get shorter). Requires the wire and item-id work below. Re-export classes from
   Herosmith with Layers for true run-and-shoot.
9. **Content**: more enemies (39 kind slots left), more dungeons with styles and portal
   themes, character skins, ability looks by tier, icons for quiver/bolt case/baton.
10. **Moderation/community**: report-player, leaderboards, analytics.
11. **Platform**: Steam (SDK in hand, awaiting approval), scaling beyond one VPS, worlds on
   other machines seeing each other (today all sharing is via the local accounts folder).

## Constraints to plan around

- **Ninth class needs a protocol change**: the entity record carries class in 3 bits (8
  classes, all used). Widen it once for all planned classes (`protocol::char_bits`).
- **Item ids are one byte and nearly full**: ids 137-139, 218-231, 240-249 and 251-255 (32) are
  free; elixirs took 232-239 and coins 250. T7-T10 and UT took none (tier byte on the T6 ids
  and each family's eighth id). Each class with its own weapon + ability family takes 16 ids. Ninja fits;
  4-6 more do not, unless they share families (Austin's dedupe goal) or the base id grows
  (a save-format and wire decision). Never renumber ids.
- **Enemy kinds**: 32,000 max (protocol 89), 135 used. **Shots**: 1,024, 89 used. **Device kinds**: 511, 62 used. **Dungeons**: 64 max, 19 used (2026-12-14).
- Per-class stat caps for elixirs are `class::ELIXIR_CAP` (Claude's numbers; Austin to tune).

## Open questions for Austin

- Prestige: is a pick +1 to any stat, or +5 for HP/MP as built?
- Real values for the testing timers: egg hatch 60 s, station upgrades 120 s / 600 s.
- ~~Aim assist on by default?~~ Answered (Austin 2026-12-17): off by default, still configurable (STAB-011, done).
- What the workbench and alchemy table should make, and station costs (Claude's choices now).

## Known inconsistencies found in the 2026-12-12 audit

| Where | Problem | Fix |
|---|---|---|
| `kernel/src/world.rs` death branch, `config::DEATH_GOLD_PCT`, `repair_fee` | Death took 15% carried gold and a repair fee | Fixed 2026-12-12 (coins): both removed |
| `kernel/src/config.rs` slots | was 300 free | Done 2026-12-12: 1,000 a world, 200 a realm, 50 a dungeon, 200 Abyss, bots 150-200 |
| `LotL/README.md` "What is a stand-in", "Saves and updates" | Said 3 playable classes, 2 class bits, 32 enemy kinds, no passwords, `data/accounts.tsv` | Fixed in this audit |
| `docs/ENGINE-RULES.md` "Enemy kinds" row | Said 32 kinds / 5 bits | Fixed in this audit (128 / 7 bits) |
| `HANDOFF.md` sections 1-10 | Early sections describe 2026-12-09 state (Knight/Soldier/Archer, 4 quick slots, etc.) | Marked as history; this folder is current |
| `shared/src/item.rs` module doc | Says `Gear` is u32, 12-slot pack, two quick slots, the Smith | Fixed in the final pass |
| `server/src/persist.rs` module doc | Says `data/accounts.tsv` (now `data/characters/<account>.tsv`) | Fixed in the final pass |
| `shared/src/class.rs` module doc | Says "the four classes" | Fixed in the final pass |
| `kernel/src/market.rs`, `World::market` | Old resident order book: still built into `World` (its `Side` type is used), but residents trade on the players' Market now | Check what still reads it, then remove in a cleanup |
| `protocol::ACT_FORGE` | Retired constant (the Smith is gone) | Leave the number unused; remove in a cleanup |
