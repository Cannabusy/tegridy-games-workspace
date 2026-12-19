# LotL gameplay consistency audit (pre-alpha, 2026-12-19)

Auditor: LotL gameplay programmer (read-only pass; no cargo build/test run, no repo edits).
Scope: classes, abilities and styles, weapon families, equipment, enemies, bosses, dungeons,
event/season/region encounters. Drop rates and valuations were deliberately not examined.

## 1. Checks done and method

Static reading of `crates/shared/src/{class,status,item,set,report,device}.rs`,
`crates/kernel/src/{world,devices}.rs` (cast path, hazard placement and pulse, status effects),
`crates/client/src/{ui,catalogue}.rs` (tooltips), plus `python3 -I` scripts over
`content/{enemies,world,items,shots,skins}.json` (scripts in `/tmp/audit/scripts/a1-a5.py`).
Existing tests were read to report only gaps (`kernel/tests/{encounters,abilities,families,
source_register,retired_never_drop}.rs`, `report.rs` content standard).

| # | Check | Result |
|---|---|---|
| C1 | Every enemy/boss/add/`becomes` referenced by dungeons, regions, realm tiers, lairs, events exists | Pass (loader also enforces) |
| C2 | Every enemy is spawned by something | 2 orphans: `kharza`, `the-bruiser` (GPL-17) |
| C3 | Every enemy shot id exists and has a sprite; every skin layer folder exists | Pass |
| C4 | Every `warn` / `hazard` / objective device id exists | Pass |
| C5 | Hard CC (stun, paralyze, silence, time-lock, hex, confuse, daze) on boss attacks is telegraphed | 5 bosses not (GPL-04) |
| C6 | Every boss has at least one telegraphed attack | 16 spawned bosses outside the dungeon standard have none (GPL-08) |
| C7 | Telegraph shape matches the volley it announces (line/cone/ring vs count/spread) | 4 bosses mismatch (GPL-02) |
| C8 | Hazards placed on the player give a warning delay (`delay_ticks`/`arm_ticks`) | `scorch` has none (GPL-03) |
| C9 | Dungeon way in (portal source, key, chain, event, overgrown portal) | Pass (`report::check.way_in`, tested) |
| C10 | Dungeon/blueprint/feat/loot rows point at existing, non-retired items and spawned bosses | Pass |
| C11 | Every set can be completed to its top threshold by some playable class | Pass (12 armour+ring sets top out at 2 pieces by design; tooltip uses the last threshold) |
| C12 | Retired families (Bolt Case, Baton, Riot Shield) flagged retired; no playable wearer | Pass |
| C13 | Item level/class requirements impossible to meet | N/A (no level requirements; `fits` covers class) |
| C14 | All 36 statuses have a non-empty icon cell in `sprites/ui/status.png` | Pass (36 cells, all drawn) |
| C15 | Ability `what` text vs statuses the kernel gives (on_self/allies/hit, device inflicts, stun) | 1 mismatch (Tear Gas, retired class), omissions in GPL-09 |
| C16 | Ability device ids and Druid form ids exist; minion caps in text match device `limit` | Pass (3/5/2 wisps, decoy, turret, traps) |
| C17 | Tooltip numbers vs kernel formulas (potions, tinctures, tier scaling, heal scaling, Inspired) | GPL-05, GPL-06 |
| C18 | Tooltip uses the viewer's class for shared item families | Ability tooltip does not (GPL-01) |
| C19 | Exact/near-duplicate abilities (field-by-field compare of all 88) | 3 exact pairs, 4 near (GPL-13) |
| C20 | Duplicate display names (gear, enemies, dungeons) | 1 gear name (GPL-11); enemy dups are intentional decoys/reskins |
| C21 | Weapon family behaviour across wearers | GPL-15 |
| C22 | Item `pattern` shots and `weapon_fx` rows resolve | Pass |

## 2. Findings

Severity: High (wrong information or unavoidable harm in live play), Medium, Low.
"Defect" = we fix; "Design" = Austin's decision queue with alternatives.

### GPL-01 Necromancer's Skull tooltip describes the Death Knight's ability (Defect, Medium)
- Category: broken/misleading tooltip.
- Where: `crates/client/src/ui.rs` `item_tip_in`, ABILITY arm (`let a = class::ability_style(c0, it.mods.variant)`), `c0 = who.first()`.
- Evidence: `item::ABILITY_FAMILY[15] == 5` (Necromancer shares the Skull with the Death Knight). `wearers()` is sorted, so `c0` is always Death Knight (5). The kernel casts `item::worn_ability(c.class, ..)`, i.e. the Necromancer's own row. A Necromancer hovering any Skull sees "Soul Reap: A ring of souls that Curses; each enemy struck heals you / Costs 35 mana" instead of "Drain ... 40 mana", and for styles sees DK "Dread (Weakens)", "Blood Rite (you Damaging)", "Grasp (cone, stun)" instead of Necro "Dread (Curses, at cursor)", "Blood Rite (big heal)", "Grasp (ring, Slows)". The weapon arm already prefers `g.class` when it fits.
- Fix: in the ABILITY arm use `let c0 = if it.fits(g.class, item::ABILITY) { g.class } else { c0 };`; when the viewer cannot wear it and several classes can, list one line per wearer (as `catalogue::ability_lines` does). Add a client test: a Skull of each style shows the Necromancer text to a Necromancer and the DK text to a DK.

### GPL-02 Line telegraph points at the gap between two diverging orbs (Defect, Medium)
- Category: poor telegraph readability.
- Where: `content/enemies.json` attacks with `"warn": "warn-line"`, `"count": 2`, `"spread": 30-33`, shot `great-orb`: `sir-mordrake`, `drakhar`, `tomb-king`, `the-gatekeeper`.
- Evidence: shots leave at `(2i - (n-1)) * spread / 2` (`kernel/src/world.rs:1143`), so the two orbs fly at about +/-16 degrees and nothing travels down the aim. `warn-line` (`world.json` devices: length 9, width 1.2) is drawn along the aim (`place_mark(.., heading)`). Standing in the marked lane is the safe spot; stepping sideways out of it walks into an orb. All 36 other `warn-line` uses are single-shot lines; fans use `warn-cone` (54) or `warn-cone-wide` (34).
- Fix: switch these four to `warn-cone` (arc 70 covers +/-16.5 deg); no damage, timing or count change. Test: every warned attack's mark shape is consistent with its volley (line: count 1; cone: fan with `count*spread <= arc`; burst: full ring).

### GPL-03 Scorch hazard lands on the player with no warning (Defect, Medium)
- Category: unavoidable damage.
- Where: `golem-prime-forge` phase 1 and `solgarath-last-noon` phase 1 `hazard: {"device": "scorch", "on_target": true, count 3}`; device `scorch` has no `delay_ticks` (it is the Incendiary's player-side fire, made to burn at once).
- Evidence: `devices.rs` pulse clock `wait = flight + delay` = 0, so the first armour-piercing pulse (`hazard_pulse`, `armor_pierce = true`) hits 1 tick after the hazard appears on the target's tile. Every other boss hazard waits 30-45 ticks (`fire-pool`, `grave-mist`, `black-ice`, `pollen-haze`, `dust-devil`, `artillery-mark`, `stilled-moment`, `binding-sigil`, `rift-tear`, `bramble-thicket`, `infection-pool`) or arms in 30 (`void-mine`). The existing test `a_delayed_hazard_warns_before_it_hurts` checks only the infection pool.
- Fix: append a device row `scorch-mark` (copy of `scorch` plus `"delay_ticks": 30`) and point the two boss hazards at it; leave the player's `scorch` untouched (registries append-only). Extend the test to every `on_target` hazard in the shipped pack.

### GPL-04 Hard-CC boss attacks without a telegraph, where a peer has one (Defect, Medium)
- Category: poor telegraph readability / inconsistent behaviour.
- Where (enemies.json): `iron-warden` ph2, `golem-prime` ph2, `gatekeeper-vorthak` ph2 (heavy-arrow x3, spread 6, every 24-25 ticks, Stunned 0.8 s); `hollow-harvester` ph3 (great-cleave x5, spread 18, every 28, Paralyzed 0.8 s); `drakhar` ph3 (great-orb ring x8, every 120, Paralyzed 0.8 s, 220 dmg).
- Evidence: `malgrath` ph3 has the byte-identical paralyzing cleave with `"warn": "warn-cone"`; `gharak-the-riftborn` (stun) and `korrgath` (daze) warn with `warn-line`; every other hard-CC boss attack in the pack is warned. heavy-arrow flies 24 tiles/s, so the stun is close to undodgeable at range without a cue.
- Fix: add `warn-cone` to the three heavy-arrow stuns and the harvester cleave (as on `malgrath`), `warn-burst` to the drakhar ring. Data only.

### GPL-05 Bard's Ballad tooltip says "if enabled, hit harder" (Defect, Medium)
- Category: misleading tooltip.
- Where: `crates/shared/src/class.rs` Bard `ability.what`: "All nearby are Inspired: shots fly farther and, if enabled, hit harder". Shown in the item tooltip (`ui.rs` ABILITY arm) and on character select (`ui.rs:846`).
- Evidence: the damage part is `EconConfig::inspired_dmg` (`--inspired-dmg`, off in `LIVE`) or the dev knob `tn::INSPIRED_DMG` (default 0) (`world.rs:2865-2868`). Live, Inspired only adds range (`status::far`). Players cannot "enable" anything.
- Fix: base text "All nearby are Inspired: their shots fly a fifth farther"; when the client learns the flag (it already learns other config bits from the crafting byte), append "and hit {INSPIRED_DMG_PCT}% harder". Small shared helper so the server's character-select text agrees.

### GPL-06 Healing abilities advertise +20% power per tier; heals grow 15% (Defect, Low)
- Category: tooltip vs kernel numbers.
- Where: `item.rs` `Item::describe` ABILITY arm ("Power +{20 x power}%"), `ui.rs` compare ("{20 x d}% power"), `catalogue.rs` `ability_lines` (heal scaled by `pow` 20%/tier and without WIS).
- Evidence: `class::ability_heal` uses `(100 + 15 * tier)`, `ability_damage` uses 20. Tomes, Relics and heal styles (Grace, Blood Rite (Necro), Song of Vigor, Bulwark ward, Warding) are overstated by 5 points a tier (T10: +200% shown vs +150% heal). Stale doc comment `class.rs:213` says `heal + 3 x WIS` (code: `heal + WIS`).
- Fix: for an ability whose style heals and deals no damage, show "Healing +{15 x power}%"; for mixed, show both. Correct the `class.rs:213` comment.

### GPL-07 Status hover promises what the effect does; shows only "Helpful"/"Harmful" (Defect, Low; UI owner)
- Category: misleading/missing tooltip.
- Where: `ui.rs` ~2200 (UX-019 comment: "the name, what it does and the time left show on hover"); detail string is `"Harmful"`/`"Helpful"`.
- Evidence: 36 statuses, many non-obvious (Exposed -20 DEF, Temporal Slow 60%, Quiet, Sick, Unstable). The rules live as doc comments in `status.rs` only.
- Fix: add `status::ABOUT: [&str; COUNT]` (one line each, from the doc comments) and show it; time left needs the timers on the wire, so leave that out or route to lotl-server. Route to the UI thread.

### GPL-08 Sixteen bosses outside the dungeon standard have no telegraph at all (Defect, Medium)
- Category: poor telegraph readability / inconsistent behaviour.
- Where: world event bosses `rift-titan`, `dread-sovereign`, `golem-prime` (`journeys::EVENT_BOSSES`); season bosses `frost-tyrant`, `heartrender`, `bloom-warden`, `sun-wyrm`, `hollow-harvester` (`SEASON_BOSSES`); region lair bosses `zombie-general`, `iron-warden`, `king-grubnak`, `old-tuskfrost`; Abyss elites `pit-fiend`, `brimstone-colossus`, `void-herald`, `cinder-matriarch`. (`kharza`, `the-bruiser` are unspawned.)
- Evidence: `report::check` counts telegraphs only for a dungeon's own boss, so none of these is measured. Each has 200-230 damage `great-orb` attacks unwarned; the dungeon bosses that share their attack shapes (e.g. `drakhar`, `malgrath`, all slice bosses) warn their heaviest attacks. Region boss peers `old-grizzly`, `orc-warlord`, `renegade-commander`, `demon-lord`, `sir-mordrake`, `tomb-king` do have telegraphs.
- Fix: add `warn` (same device as the matching attack shape) to each boss's heaviest targeted attack and its heaviest ring; extend the content report with a "Bosses outside dungeons" table and a test that every spawned boss row (event, season, lair, elite) has at least one telegraph. Data only; no numbers change.

### GPL-09 Ability and class text omits or overstates what happens (Defect, Low)
- Category: misleading tooltip.
- Song of Vigor (Bard) and Storm (Sorcerer): `on_hold: SLOWED` makes the caster Slowed (Speed counts for nothing) while channelling; the text says only "Hold: ...". Add "you are Slowed while you hold".
- Witch "Trick": text "Step away and leave a ring of blades"; the volley has `reach 0`, so it starts at `c.pos` after the blink (world.rs cast path), i.e. at the arrival point, not where she stood (devices use `stood`, shots do not). Either reword ("Step to where you aim and burst into a ring of blades") or start the volley at `stood` (gameplay change: Austin).
- Death Knight blurb "drains life ... to heal self and allies": Soul Reap's `heal_radius` is 1 tile, ability text says "heals you". Warrior blurb "a magic helmet that inspires allies": War Cry gives Damaging; Inspired is a different status. Reword blurbs.
- Riot Officer "Tear Gas" says "Slows and Weakens", gives only Slowed (class retired, items retired: text fix only).

### GPL-10 Docs and registers out of step with content (Defect, Low; docs)
- `docs/missing-art-register.md` Items table: "no megarare or collectible item exists"; `items.json` now has 19 `"ut_category": "mega-rare"` rows (ECON-BASE-17). FX-014's "distinctive art later for megarares" is now due: route to lotl-techart.
- `item.rs` `ARMOR_FAMILY` comment says only four plate classes and "Robes ... wait for a caster class"; Warrior and Samurai wear plate and seven classes wear robes.
- `docs/gameplay.md` class/family section: "Paladin ... throws holy bolts", "Plate = Paladin, Knight, Death Knight, Riot Officer"; the 2026-12-13 styles table still lists Flashbang/Smoke/Haste (replaced; noted later at line 285 but not in the table).
- Fix: update the three docs in the next gameplay commit.

### GPL-11 Two different items share the display name "Last Breath" (Defect, Low)
- Where: `items.json` def 8486 `katana-last-breath` (tiered T10 Katana) and def 14785 `ring-last-breath` (Survivor set ring).
- Evidence: Market search, chat links and loot news show only the name. Every other non-retired gear name is unique.
- Fix: rename one display name (ids and keys unchanged), e.g. the ring "Last Breath Band". Austin owns names: propose, apply on his word.

### GPL-12 Test gaps behind GPL-01..04 (Defect, Low)
- No test ties an ability tooltip to the viewer's class; no test checks telegraph shape against volley geometry; the hazard-warning test covers one device; `report::check` ignores non-dungeon bosses.
- Fix: four tests (named in GPL-01, 02, 03, 08). Hand to lotl-qa.

### GPL-13 Duplicate and near-duplicate ability styles (Design, Low)
- Exact (all fields but name/text): Ninja "Wind Step" = Samurai "Focus" (Berserk 4 s, 30 MP, 90); Bard "War Song" = Warrior "Fury" (allies Berserk 3 s, 40 MP, 90); Riot "Hold the Line" = Warrior "Iron Will" (retired class).
- Near: Necromancer "Dread" vs Wizard "Hex" (12-shot ring at 8 tiles, Cursed 4 s, 40 MP, 60; 34 vs 30 dmg); Necromancer "Grasp" vs Wizard "Frost Burst" (Slowed ring at cursor); Rogue "Ambush" vs Death Knight "Blood Rite" (self Damaging); Paladin "Swiftness" vs Rogue "Haste" (Speedy, group vs self).
- Alternatives: (a) keep; sharing is fine when classes differ; (b) give each duplicate a rider in its class's identity (e.g. Wind Step adds a 3-tile blink, Focus adds Armored); (c) replace the duplicate in the newer class with a new style (needs Austin's design; no new equipment).

### GPL-14 Names that promise a different mechanic (Design, Low)
- Wizard style "Hex" curses; it does not build the Mage's Hex (the orb's resource) and is not the Hexed status. Death Knight and Necromancer both have "Dread", "Blood Rite", "Grasp" doing different things on the same Skull item. Ninja "Wind Step" takes no step. Druid "Serpent Form" takes no form. Knight "Rally" buffs only the caster. Ninja "Venom Star" leaves Bleeding, not Poisoned. Gunslinger "Ricochet" does not ricochet.
- Alternatives: (a) rename (e.g. Wizard "Malediction", Necro "Blood Pact"/"Grave Grasp", Ninja "Wind Rush", Druid "Serpent Spit", Knight "Battle Fury", "Toxin Star"); (b) make the mechanic match the name (Serpent becomes a form row, Wind Step gets a blink, Venom Star poisons); (c) keep.

### GPL-15 One Greatsword, three behaviours; Paladin's own weapon is dominated (Design, Medium)
- Where: `item::WEAPON_FAMILY[PALADIN] = GREATSWORD`, `CLASSES[0].weapon` = one `SWORD_SLASH` 34-50 at rate 100; DK's own Greatsword = 3 `GREAT_CLEAVE` 22-32 (passes through); Warrior/Samurai via `FAMILY_WEAPONS[5]` = 3 cleaves 19-28.
- Evidence: Paladin's alternative Sword (`WEAPON_ALSO`, `FAMILY_WEAPONS[1]`: same shot, 38-56, rate 100) beats its own Greatsword in every column of `docs/gameplay.md` "Weapon families where they differ" (near 20011 vs 17857, group 20011 vs 17857, armoured 17611 vs 15457). The same item pierces for three classes and not for the Paladin.
- Alternatives: (a) Paladin's own Greatsword fires the family cleave (`FAMILY_WEAPONS[5]`) like everyone else; (b) Paladin's own family becomes Sword with Greatsword as the alternative; (c) keep and raise the Paladin Greatsword roll to match the Sword (balance change: Austin).

### GPL-16 Seven "turret" rows differ only by look (Design, Low, informational)
- Where: `world.json` devices `turret-mg`, `-autocannon`, `-flame`, `-laser`, `-plasma`, `-beam`, `-missile`: identical `fire` (rifle-round, 60%, 10 ticks, range 8), hp and life; `look_of: turret`, `look_items` per Grenade.
- Evidence: intentional (`device.rs:117`: "same in every rule, only its art differs"). The names are not drawn in the world (`render.rs` tags only objectives), so today no player reads "Flame Turret" over a rifle turret; the risk is future UI (device lists, set tooltips) showing the names.
- Alternatives: (a) keep (recommended); (b) rename the look rows to "Turret" so any future surface stays honest; (c) give each look its own shot at equal DPS (new shot rows and art: techart).

### GPL-17 Unspawned boss rows (Design, Low)
- `kharza` ("Kharza the Sun Tyrant", boss, `loot: beast`, own skin) was the dune region's lair boss and was replaced by `tomb-king`; nothing spawns it now. `the-bruiser` ("The Mangler") is a boss used only as a test fixture (`encounters.rs`, `families.rs`, `kernel.rs`).
- Alternatives: (a) leave both (ids never reused) and mark them "test/retired" in world.md; (b) give Kharza a home (second dune lair boss in `realm.lairs`, or a dungeon miniboss); (c) keep Kharza for a later desert dungeon.

### GPL-18 Goblin Warren's boss is the Orc Warlord (Design, Low)
- Where: `world.json` `goblin-warren.boss = "orc-warlord"`, the same boss as `orc-stronghold` (both danger 3). The goblin region's own boss `king-grubnak` (has art and three phases) has no dungeon.
- Alternatives: (a) King Grubnak becomes the Warren's boss (needs telegraphs, GPL-08); (b) keep, it predates the goblin king; (c) give the Warren a new goblin boss later.

## 3. Ordered defect fixes (at most 12)

1. GPL-01 Ability tooltip uses the viewer's class (client, ui.rs; plus test). Wrong information to every Necromancer today.
2. GPL-04 Add `warn` to the five untelegraphed hard-CC boss attacks (enemies.json).
3. GPL-02 Switch the four split-orb `warn-line` marks to `warn-cone` (enemies.json).
4. GPL-03 Append `scorch-mark` (delay 30) and repoint the two boss hazards; extend the hazard-warning test to every on-target hazard.
5. GPL-08 Telegraph the heaviest attacks of the 16 untelegraphed event/season/region/elite bosses; extend the content report and its test to non-dungeon bosses.
6. GPL-05 Ballad text without "if enabled"; damage clause only when the flag is on.
7. GPL-06 Healing styles show their 15%/tier; fix `class.rs:213` comment and `catalogue.rs` heal line.
8. GPL-09 Channel-Slowed note, Trick wording, DK/Warrior blurbs, Tear Gas text.
9. GPL-07 `status::ABOUT` and the hover line (with the UI thread).
10. GPL-12 Remaining tests (telegraph shape vs volley; viewer-class tooltip) to lotl-qa.
11. GPL-10 Docs: missing-art register megarare row (and FX-014 note to lotl-techart), ARMOR_FAMILY comment, gameplay.md family lines.
12. GPL-11 "Last Breath" rename once Austin picks a name.

Fixes 2-5 are content-only (no PROTOCOL bump: enemies.json/world.json ride the content pack;
confirm with lotl-server that a new device row needs no wire change). Fix 1, 6, 7, 9 touch
client/shared text only. None changes damage, health, drop rates or values.
