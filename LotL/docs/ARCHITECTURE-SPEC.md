# LotL architecture specification (authoritative)

**Every development thread reads this before touching a shared system, and follows it.**
Austin asked for it on 2026-12-14: several threads work on LotL at once, and two good pieces
of work can still be incompatible. This file says, for each shared system, where its one
implementation lives, who owns it, what is decided, and how changes are merged.

- Owner of this file: the **"Rebuild classes and gear"** thread (the main development thread).
  Other threads propose a change by editing the section they need **in the same commit** as the
  code, and adding a line to the decision log at the end. Never leave the spec behind the code.
- Order of authority when two texts disagree: Austin's latest message, then
  [directive-2026-12-13.md](directive-2026-12-13.md) (with its addendum),
  [equipment-review-2026-12-14.md](equipment-review-2026-12-14.md),
  [content-design-2026-12-14.md](content-design-2026-12-14.md), then this file, then the topic
  docs in this folder, then `HANDOFF.md` (history only).
- [architecture.md](architecture.md) describes how the code is laid out today (crates, tick,
  saving). [ENGINE-RULES.md](ENGINE-RULES.md) holds the performance budgets. This file is about
  **shared contracts and who may change them**.
- Nothing is released or deployed without Austin's explicit approval.

## 1. Rules for every thread

1. **One implementation per mechanic.** Before building anything in the table of section 2,
   find the existing one and extend it. If it cannot do what you need, extend it there. Do not
   add a second damage formula, status rule, projectile path, item table, compatibility
   check, loot roll, encounter primitive or asset index anywhere else, however small.
2. **Stay inside your system.** A thread changes the systems it owns. For a change in a
   system it does not own, it makes the smallest change that works, says so in its commit
   message and in the decision log, and tells the owner thread.
3. **Wire and saves are shared by everyone.** Protocol numbers, item ids, class ids, status
   ids, knob indices, message type bytes and save fields are **append-only**: never renumber,
   never reuse, never change the meaning of an existing one. Claim the next free value in the
   registry named in section 2, in the same commit that uses it.
4. **Merge discipline.** Work lands on `main` in small commits. Before every push: fetch
   `main`, merge it into your branch (never rebase or force-push shared history), build, run
   the tests your change can affect, then push. If the merge touched a registry (section 2,
   "registry" column), re-check that your claimed numbers are still free.
5. **Substantial changes get a consolidated review** (section 6) before they are treated as
   done: a change to a shared schema, a protocol bump, a save format change, a new family,
   class, status or item id range, or a new dev-client page that edits shared data.
6. **Docs in the same commit**: the topic doc, `HANDOFF.md`, and this file when a contract
   changed.
7. **Do not restart or redesign working systems.** Extend them. A redesign needs Austin's yes.

## 2. Shared systems: source of truth, owner, registry

"Owner" is the thread that decides the system's shape. Everyone else follows rule 2.

| System | Source of truth (code) | Doc | Registry (append-only) | Owner thread |
|---|---|---|---|---|
| Combat maths (damage, defence, fire rate, speed, regeneration) | `shared/src/class.rs` (`after_defense`, stat formulas), `shared/src/status.rs` (`damage_taken`, `attack`, `fire`) | gameplay.md "Combat", "Stats" | none | Rebuild classes and gear |
| Status effects (ids, rules, caps, resistance, immunities) | `shared/src/status.rs` (`RULES`, `LOCKS`, `BOSS_IMMUNE`); per-enemy `"immune"` in `content/enemies.json` | gameplay.md "Status effects" | status ids in `status.rs` (35 used; the mask is `status::Mask`, 64 bits, all sent on the wire) | Rebuild classes and gear |
| Projectiles (paths, flags) and volleys | `shared/src/shot.rs` (`Path`, `ShotDef`), `content/shots.json` / `world.json`, volley step in `kernel/src/world.rs` | gameplay.md "Combat" | shot ids = order in content | Rebuild classes and gear |
| Devices: everything a character leaves standing (minions, turrets, decoys, traps, thrown explosives, totems, auras, cleanse) | `shared/src/device.rs` (`DeviceDef` and its parts), rows in `content/world.json` `devices`, run only by `kernel/src/devices.rs`; placed by `Ability.device` or `World::deploy` | gameplay.md "Devices" | device kinds = order in content (127 fit the wire) | Rebuild classes and gear |
| Forms: every transformation (Druid forms, Hexed, set forms) | `shared/src/form.rs` (`FormDef`), rows in `content/world.json` `forms`; `Character.form` in `kernel/src/world.rs`; given by `Ability.form`, the Hexed status or `World::transform` | gameplay.md "Forms" | form numbers = row + 1 (254 fit the wire) | Rebuild classes and gear |
| Chain attacks | `ShotDef.chain` (shots.json `chain`: `jumps`, `range`, `keeps_pct`), `World::chain_on` in `kernel/src/world.rs` | gameplay.md "Combat" | none | Rebuild classes and gear |
| Hold and release | `Ability.charge` and `class::charge_step` (one function for server and client) | gameplay.md "Combat" | none | Rebuild classes and gear |
| Homing and beams | Homing = a device with `motion: seek` (`device.rs`); a beam = a shot with path `beam` (`shot::Path::Beam`, `World::beam_strike`) | gameplay.md "Combat", "Devices" | none | Rebuild classes and gear |
| Other ability primitives (enemy-owned devices beyond hazards) | not built yet: will live in `shared/src/` beside `class.rs`, executed only in `kernel` | directive section 4.4 | none yet | Rebuild classes and gear |
| Classes and equipment compatibility | `shared/src/class.rs` (`PLAYABLE`, `ClassDef`), `shared/src/item.rs` (`WEAPON_FAMILY`, `ABILITY_FAMILY`, `ARMOR_FAMILY`) | gameplay.md "Classes" | class ids (22 used of 32) | Rebuild classes and gear |
| Items (ids, families, tiers, names, stats) | `shared/src/item.rs` only. No other crate or tool keeps its own item table: tools read `lotl --item-catalogue` | gameplay.md "Items", section 3 here | item ids and id pages in `item.rs` | Rebuild classes and gear |
| Loot and reward eligibility | `shared/src/item.rs` (`drop_for`, `drop_untiered`), `kernel/src/world.rs` (`roll_loot`), `kernel/src/config.rs` | gameplay.md "Loot and XP" | none | Rebuild classes and gear |
| Enemies, bosses, encounter engine | `shared/src/monster.rs`, `content/enemies.json`, monster step in `kernel/src/world.rs` | world.md, directive section 5 | enemy kinds = order in content (protocol limit in protocol.md) | Rebuild classes and gear |
| Dungeons and world generation | `shared/src/dungeon.rs`, `dens.rs`, `terrain.rs`, `content/world.json` | world.md | dungeon ids in content | Rebuild classes and gear |
| Network protocol | `crates/protocol/src/lib.rs` (`PROTOCOL`, message bytes, bit layouts) | protocol.md | version table and message bytes in protocol.md (**now 58**) | whoever changes it claims the next number; Rebuild classes and gear reviews |
| Saves and migrations | `server/src/persist.rs` (`VERSION` 4, named `key=value` fields; unknown kept, missing default) | architecture.md "Saving" | field names; `VERSION` | Rebuild classes and gear reviews every change |
| Live tuning (knobs) | `shared/src/tune.rs` (`KNOBS`), `shared/src/live.rs` | dev-client.md | knob indices (47; per-class block follows) | Rebuild classes and gear |
| Asset registry (icons, skins, shots' pictures, provenance) | `content/sprites/**/index.json`, `content/skins.json`, `tools/import_*.py`, `art-src/` | asset-mapping.md, client.md | icon keys (section 4) | Replace placeholder art from asset archive |
| Dev client pages | `crates/dev` (pages), `server/src/dev.rs` (server side) | dev-client.md | dev message ops | Items page: Merge item viewer into the dev client. Everything else: Rebuild classes and gear |
| Economy (Market, Shop, prices, ledger) | `shared/src/town.rs`, `kernel/src/market.rs`, `exchange.rs` | economy.md | Market stackable list | Rebuild classes and gear |

## 2b. Content ids (protocol 89; Austin, integration review 2)

A content row's number is its place in its file and is **permanent**: rows are appended, never
inserted, reordered or reused. Text in the pack names rows by their string ids; numbers are
what memory, the wire, saves and records hold.

| Registry | In memory | On the wire | Limit | Used | Saved where |
|---|---|---|---|---|---|
| Enemies (`enemies.json`) | u16 | 15 bits: `EntityRec::ext` + the 7 free bits of `monster_bits` | 32,000 | 109 | record's boss counts, kill missions, blueprints by key |
| Shots (`shots.json`) | u16 | 10 bits: volley shot byte + top 2 bits of `who` | 1,024 | 86 | nowhere |
| Devices (`world.json`) | u16 | 9 bits of `device_bits` | 511 | 53 | nowhere |
| Dungeons (`world.json`) | u8 | key item ids | 64 | 13 | keys in packs and banks, record's clear counts (u16 already) |
| Status effects | bit in a u64 | 64-bit mask | 64 | 36 | nowhere (timers are not saved) |
| Sets, forms, blueprints | by key | by key or not sent | none that matters | 71 / 4 / 7 | by item key |
| Items | see section 3 | | 2,048 base ids, tier byte | ~450 | saves |

- **Bandwidth.** The widening used bits the records already carried, so an entity record is
  still 9 bytes and a volley 13 (pinned by `message_sizes_are_pinned`), which is all a
  snapshot's size depends on; no traffic capture was compared. Three rare messages grew by one byte
  each: the world event (15 to 16), a mission (3 a player), a boss or dungeon line of the
  Record window.
- **Saves.** Nothing was renumbered; every number an old save holds reads as the same row.
- **Dungeons** were weighed and left at 64: a dungeon's number is part of its key's item id
  (0-15 on ids 121-136, 16-63 on 0x240-0x26F). To go past 64, give keys one id with the
  dungeon in the tier byte (as Untiered items do): 256 a key id, no old key touched. Do that
  when the count passes 40.
- **Adding a registry**: number rows u16 from the start, name them by string id in files,
  never save a number where a key will do.

## 3. Item identity (decided 2026-12-14; definition ids, the registry file and instance ids built)

Austin's requirement: separate **what an item is** from **which copy someone owns** and from
**how it travels on the wire**.

### 3.1 Today

An item anywhere (pack, bank, Market, save file, packet) is one `Gear` u64
(protocol.md "Gear"): an 11-bit item id (low byte + 3-bit page), rarity, enchantment rolls, a
variant or style, a stack count, and a tier byte that carries T7-T10 and the untiered item's
number inside its family. A family spends 8 ids. There is no per-copy identity: two equal
`Gear` values are indistinguishable, which is fine for stacking and Market listings but gives
the ledger nothing to track a single valuable item by. About 450 of 2,048 ids are used.

### 3.2 Target model

| Property | Meaning | Where it lives |
|---|---|---|
| Definition id | The specific item design ("Event Horizon", "Steel Sword") | A number (`item::DefId`, **20 bits** today, held in a u32), allocated once and never reused, plus a readable text id (`sword-steel-sword`, `rifle-famas`, `key-3`) for content files, tools and logs. See 3.3 |
| Definition version | Bumped when a definition changes shape (not for number tuning) | On the definition; an instance stores the version it was made under |
| Family id | Equipment classification (Sword, Skull, Plate, Ring) | A field of the definition, never derived from the name |
| Item kind | The sub-kind shown to players (Drum, Hourglass, Beacon) | A field of the definition; does not affect who can wear it |
| Tier | Progression step T0-T10, or none | A field of the definition |
| Rarity class | Tiered, Untiered, Set, or other | A field of the definition. The rolled quality (Common .. Divine) stays on the instance |
| Enchantments | Individual rolled modifiers | On the instance |
| Instance id | One owned copy | 64 bits, minted by the server when a non-stackable item enters the world; stackables have none |

- **Definitions** are content (`content/items.json`), validated at load like enemies and shots.
  Tiered items are generated into it from family defaults; untiered and set items override
  pattern, effect and passives (directive 6.1, equipment review section 6). The numbering is an
  append-only registry kept in the same file. Stats are never copied onto instances, so a
  balance change reaches every copy at once.
- **Compatibility** reads the definition's family against the class's list of families
  (section 2). Names and kinds never decide it.
- **Instances** are what saves, banks and the Market hold: definition number, version made
  under, rolled quality, enchantment rolls, stack count for stackables, instance id for the
  rest. The ledger records instance ids on creation, trade, listing, scrap and drop, which is
  what makes duplication detectable.
- **Wire form** stays a compact u64 for the hot paths (ground bags, other players' worn
  gear): definition number, quality, the bits the client needs to draw and predict. The
  instance id is sent only to the owner, in the messages that list their own items. The wire
  layout may change with any protocol bump; the persistent form may not lose information.
- **Migration** (when this is built, at the start of phase 6): every existing `Gear` maps to
  exactly one definition by a fixed table (id + tier byte + untiered number), keeps its
  quality and enchantments, and gets an instance id minted on first load. Old saves stay
  readable; a test loads a representative old save and checks every item, pet and Market offer.
  Retired families (Baton) stay as definitions nobody can wear. Blade definitions join the
  Sword family (Austin, 2026-12-14).
- **Until it is built**: new items are added only in `shared/src/item.rs`, on a new id range
  claimed in its header comment. Nobody builds a parallel item list, schema or id scheme. The
  item viewer and the dev client's Items page read the catalogue the game exports
  (`lotl --item-catalogue`) and write proposals (the review JSON), not game data.

### 3.3 What is built (2026-12-14, `shared/src/item.rs` "Item definitions")

- `item::DefId` (u32) is the definition number. Its layout is the existing ids, so no item
  changed: bits 0-10 item id, bits 11-15 tier byte (T7-T10 on a family's T6 id, the untiered
  item's number on its 8th id), bits 16-19 weapon variant (weapons only: a variant such as the
  FAMAS has its own name, icon and shot, so it is its own design). Coins and the first
  stackables are their low byte alone, whatever amount their `Gear` carries.
- `item::def_id(gear)` gives the design of any `Gear`; rarity, enchantments, ability style
  (the owner's choice at the altar) and stack size do not change it. `item::def_gear(def)`
  gives a plain copy. `item::def_key(def)` gives the text id: family, then name, lower case
  with dashes; keys are `key-<number>` because a key's name is its dungeon's. The number is
  what gets stored; the text id may change when an item is renamed.
- `item::all_defs()` lists every design: 602 today. The test
  `every_item_design_has_one_number_and_one_text_id` checks each has one number, one text id,
  and that a plain copy leads back to it. New items must keep it passing.
- `lotl --item-catalogue` exports `def` and `key` for every row, so the dev client's Items
  page and review files can refer to designs by them.
- Capacity: a family has 5 bits of tier byte, so up to 31 untiered items on its 8th id and 25
  spare steps above T10 on its T6 id. Austin's lifetime targets (42 untiered weapons over 14
  families, 60 untiered abilities, 30 untiered armours) fit without spending ids. About 480
  of 2,048 ids are used; Axe, Hammer, Scythe and Shotgun took 8 each (0x1A0-0x1BF).
- **The registry is content** (2026-12-14, `shared/src/itemdef.rs`, `content/items.json`):
  one row per design with `def`, `key`, `name`, `family`, `kind` (when it differs from the
  family), `slot`, `tier`, `class` (tiered / untiered / set / other), `version`, `retired`.
  It is the fifth file of a pack (`Content.items`), read on load and refused when: two rows
  share a number or a text id; the game can make a design the file lacks; a row the game no
  longer makes is not marked `retired`. Numbers are never reused. `lotl --item-registry
  <content folder>` brings the file up to date (adds new designs, marks retired ones, keeps
  every row as written). A row's `name` wins over the code's (`Item::name`), so an item is
  renamed by editing its row; its `key` and number stay.
- Adding an item now takes two steps: the code (`item.rs`, until statistics move to the
  file) and `lotl --item-registry content`. Every test that loads the shipped pack fails
  with the missing design's name until the second step is done.
- **Statistics are in the file** (protocol 80): every armour and ring row has `stats`
  (`{"DEF": 9, "HP": 40}`, `class::STAT_NAMES` keys, negative allowed), every weapon and
  ability row has `power` (the tier it counts as: 35% weapon damage or 20% ability power a
  step; 0 to 15). Any gear row may carry `stats`, so a weapon or an ability can give stats.
  The code (`Item::code_stats`, `Item::code_power`) only supplies what a new row is written
  with; after that the row is the truth and `Item::bonus` / `Item::power` read it
  (`itemdef::use_stats` at pack load; the rows of the pack loaded last are in force). Changing
  a formula in the code no longer changes existing items: edit the rows. Effects and passives
  are data already as one-piece set rows (`world.json` `sets`, section on sets).
- **Retired gear has rows** (2026-12-14): the 24 pieces of the retired families (Baton,
  Shield, Bolt Pouch) still load from old saves, so `item::retired_defs` lists them and the
  registry holds them as `retired` rows (736 rows: 712 live). The compatibility audit test
  (`server/src/persist.rs`) walks every design through a save line, the bank, the forge, a
  reroll and a Market offer, and every 11-bit id an old save could hold.
- **Instance ids are built** (2026-12-14, `kernel/src/copies.rs`). Every copy of gear
  (weapon, ability, armour, ring) has a 64-bit id: its design number in the top 20 bits, a
  serial in the low 44 (28 bits of seconds since 2026-12-01, 4 of world number, 12 counted),
  so ids are unique across restarts and the worlds of one machine and an id cannot sit on
  another design. Stackables, keys, tools and consumables have none.
  - **No item code carries ids.** Beside every slot that can hold gear (worn, pack, bank,
    loot bag) sits a tag: the `Gear` last seen and its id. Once a tick, last thing in
    `World::step`, `settle_instances` looks at the slots that changed: a copy that left one
    slot and turned up bit for bit in another moved (a swap, a trade, a pickup, a deposit, a
    death drop); the same design in the same slot with other rolls was reworked (forge,
    enchanting); what came from nowhere is minted; what is left over is gone. New item code
    therefore needs nothing, and cannot forget an id. The one rule: **move an item within one
    tick** (take it and place it in the same command), or it reads as gone and made again.
  - Events (`Made`, `Moved`, `Gone`, `Quarantined`, `Released`) are kept for what touches a
    player (residents' gear has ids, no events); the server appends them to `items.log` in
    the world's data folder: `unix time, tick, id, design key, what, where`.
  - Saved with the character: `ids=` (worn then pack, hex), `vids=` (bank) and `quar=`
    (quarantined copies, `gear:id`). A save without them (older) gets ids on arrival.
    `World::check_instances` is the invariant (every piece of gear has one id of its design,
    no id twice); `kernel/tests/copies.rs` runs it over a busy world.
  - **Item integrity (protocol 88; Austin, integration review 2: quarantine, never destroy).**
    - *In the world* a transfer is one command in one tick of a single-threaded kernel: a
      trade, a pickup, a Market fill or a craft either happened or did not. The ledger
      (`World::audit`) checks gold; `check_instances` checks copies.
    - *On disk* every account is one file, written whole and renamed into place. What changed
      since the last save is written as **one batch** (`store::Store::commit`): the batch goes
      to `characters/journal/<world>.batch` first, then each file, then the journal is
      removed. `Store::recover` at start finishes a batch a crash cut short, so an item that
      moved between two accounts is never in both files or in neither.
    - *Across saves* the server reads every account's file at start (`Store::duplicate_ids`)
      and hands the kernel the ids claimed more than once (`Instances::suspect`).
      `server --scan-items` prints the same report and changes nothing.
    - *A duplicate* (an id already on something in the world, or a suspect one) is **taken
      out of play into its owner's quarantine** by `World::restore_instances`: not destroyed,
      not usable, saved with the character, logged `DUPLICATE quarantined`. With a suspect id
      every copy is quarantined, since neither can be told from the other.
    - *An admin decides*: the panel's Players tab has Quarantine (lists them), Release (first
      one back into the pack under a new id, logged) and Discard (`AD_QUARANTINE`,
      `AD_RELEASE`, `AD_DISCARD`; every use is in the admin log).
    - *Market escrow*: a listed item is in the offer, which is saved in its owner's own file,
      so it travels in the same batch; an offer is collected once (`kernel.rs`
      `the Grand Exchange` test, `persist.rs` audit test).
    - *Crafting and dismantling* take and give inside one command; materials are burned
      before the result is written (the cooking bug of protocol 79 was this rule broken).
    - *Rewards* (missions, pass tiers, calendar, login gold) are flags in the same account
      file as what they paid, so a crash cannot pay twice; `kernel/tests/journey.rs` claims
      each twice and is paid once.
    - Open: ids are not sent to the client; the scan does not read the Graveyard or mail;
      Release and Discard act on the first quarantined copy only; nobody has killed a real
      server mid-save by hand.
  - **The Market holds no instances**: a listed item loses rarity and enchantments and
    stacks (Austin's rule), so its id ends at listing and a bought copy gets a new one.
    Insured gear that comes back later, graveyard items and bags that run out likewise end
    and start ids rather than carry them.
  - Not built: ids on the wire (the owner's client is not sent them), a check of all offline
    saves against each other at server start, causes on events (the log says made, not
    "dropped by" or "crafted").
- **Fire patterns are in the file** (protocol 81): a weapon row's `pattern` object (`shot`,
  `shots`, `spread_deg`, `rate_pct`, `damage_pct`, `range_pct`, `pierce`; `itemdef::Pattern`,
  `item::fire_spec`). A weapon without one fires its class's or family's way.
- Not built: definition versions doing anything beyond being recorded. Anything that needs to name a design uses `DefId` or its
  `key`, never a raw `Gear`, an icon key or a display name.

## 4. Other contracts

- **Status effects.** One id space, one rules table (`status::RULES`: longest duration and
  resistance window per effect on players), one lock group (`status::LOCKS`), immunities per
  enemy and per phase in content. A new effect is a new id at the end, a rule row, a name, a
  colour, a content id, and a line in gameplay.md. Stacking, tick and cleanse rules will be
  added to the same table, not beside it.
- **Damage pipeline.** Order today: weapon roll, x attack multiplier (Weak sets ATT to 0),
  x Damaging, x weapon enchantments, then on the target `status::damage_taken`: untouchable
  (Invincible, Invulnerable, Stasis) = 0; DEF after Armor Broken or Armored, minus Exposed;
  subtract with a 10% floor and a minimum of 1; Petrified x0.9; Curse x1.25. Armour-piercing
  shots pass DEF 0. Integer maths, rounding down. Anything that deals damage calls this.
- **Projectiles.** A path is a `shot::Path` variant used by weapons, abilities and enemies
  alike; flags (`pierce`, `armor_pierce`, `passes_cover`) live on `ShotDef`. Client and server
  compute positions from the same shared function, by tick, never by frame time.
- **Devices.** Anything a character or (later) an enemy leaves standing is a row of
  `devices`, built from the shared parts (`motion`, `taunt`, `fire`, `pulse`, `trigger`,
  `burst`, `fuse`): never a new entity type, timer or special case in a class. A mechanic the
  parts cannot express gets a new part in `device.rs`, usable by every row. A device's damage
  and effects are its owner's and go through `hurt_monster` / `inflict_monster` like any
  shot. Limits: `limit` per row, 12 per owner, 1,024 per world. Unless a row says `keeps`, a
  device is removed when its owner dies, leaves, enters a safe area, moves 24 tiles away, or
  no longer wears the ability item that placed it (the equipment-swap rule). Entity ids
  `0x7C00` and up are devices on the wire.
- **Forms.** A transformation is a row of `forms`; nothing else changes a character's shape
  or fighting style for a while. A form may override look, speed, fire rate, weapon damage,
  Defence, the weapon's shot, whether the ability works, and status immunities. It never
  touches health, mana, their maximums, cooldowns or equipment, on entry or exit (the exploit
  rules of directive question 6). One form at a time; Hexed overrides any other and cannot be
  left by changing shape. A new kind of override is a new field of `FormDef`, for every row.
- **Protocol.** One bump per merged change that alters what either side expects, including
  rule changes the client predicts. The bumping commit adds the row to protocol.md. Two
  threads needing a bump at once: the second to merge takes the next number.
- **Saves.** Fields are named and optional; never rename or repurpose one. A change that
  needs old data rewritten ships with an explicit migration and a test on an old save.
- **Assets.** One icon atlas index (`content/sprites/items/icons.png` + `index.json`) and one
  skin list. Icon keys follow the existing scheme (`<Family>/<tier>`, `res/<kind>`,
  `pick/<tier>`, `rod/<tier>`, `node/<kind>`, `<Family>/UT`, and `def/<items.json key>` for
  an Untiered item's own picture, which the client prefers over `<Family>/UT`). Every import is a
  script in `tools/` plus a row in asset-mapping.md (source file, production file, licence or
  origin). Art threads add keys; they do not rename existing ones. Code threads never
  hand-edit the atlas.
- **Dev tools.** A dev-client page edits shared data only through the server's dev path
  (`server/src/dev.rs`) and the shared definitions (`live.rs`, `tune.rs`). It keeps no copy of
  rules or tables. Admin-only, never in a production player's client.
- **Server authority, data-driven content, shared primitives, performance budgets**: directive
  section 7 and ENGINE-RULES.md apply to every thread.

## 5. State of the work

Completed on `main` (not released):

- Twenty classes, stat growth and caps matched to the reference; mining, fishing, smelting,
  tools, ingot recipes (protocol 50-51).
- Phase 1 (protocol 53: also Confused, Blind, Drunk, Hallucinating, the Reduce screen effects
  setting, loop and orbit paths, delays and limits on accel and curve, the damage pipeline
  test). Earlier in phase 1 (protocol 52): Stasis, Invulnerable, Petrified, Unstable, Darkness;
  per-effect control rules; per-enemy and per-phase immunities; combat regeneration knobs;
  armour-piercing and wall-passing shots.
- Phase 2, first primitive (protocol 54): devices (section 4), ten starter rows, six kernel
  tests. No class uses one yet: phase 3 points abilities at rows.
- Phase 2, second primitive (protocol 55): forms (section 4), four starter rows, and the
  statuses Time Locked, Temporal Slow, Banished, Hexed on a 64-bit mask.
- Phase 2 (protocol 56): chain attacks on any shot, hold-and-release on any ability.
- Phase 2 (protocol 57): beams (a shot path) and homing (a device motion).
- Phase 3, first pass (protocol 58): twelve class abilities moved onto the primitives
  (gameplay.md "Class abilities on the shared primitives"); Poisoned and Bleeding tick on
  monsters; `Ability.leech`, `cleanse`, `on_hold`.
- Phase 3, second pass (protocol 59): a device may leave other devices (`leaves`: cluster
  bombs, fire left burning); ability styles of Soldier, Archer, Paladin, Mage and Summoner
  rebuilt on devices and the temporal effects (gameplay.md "Ability styles on the
  primitives"). Protocol 83 added the last four: `Ability.ward` (absorb shield, effect
  Warded), `Ability.channel`, `Ability.recall` (mark and return) and set procs on `attack`
  (secondary attacks).
- Phase 4, first slice (protocol 60): the encounter toolkit as data on enemy rows
  (gameplay.md "Enemy and boss toolkit"): shields and stagger, survival phases, guarded
  adds, hazards (devices owned by a monster, `Device.foe`), enrage, bullet budgets, moves
  flee/charge/blink, aims fixed/random; monster wire state `MS_*`. One rule for every thread:
  a boss mechanic is a part of an enemy row, never code for one boss.
  Protocol 84 added the stagger meter (enemy `stagger`), hazards with `hp` that players
  can destroy, and enemy forms (phase `becomes`: the entity's kind changes mid-fight).
- Phase 5 (protocol 62): the three slice dungeons as content rows only (gameplay.md
  "Vertical slice"); dungeon `danger` 1-20 drives combat numbers, `tier` 1-10 drives loot. Enemies and dungeons are appended, never inserted: indices are saved.
- Dungeon objectives (protocol 63): a device row with `objective_secs` named by a dungeon
  row; the interact key and `S_GATHER` are the one way a player works anything in the world.
- Item identity, first step: definition ids (section 3.3).
- Weapon families (protocol 64): `item::wields(class, family)` is the one rule for who may
  hold a weapon (`WEAPON_FAMILY` own + `WEAPON_ALSO`); `class::wielded(class, worn)` is the
  one answer to how it fires (the class's pattern for its own family, `FAMILY_WEAPONS` for
  another). Nothing else may read `ClassDef::weapon` to decide what a worn weapon does.
  Sixteen families, ids 0x1A0-0x1BF for Axe, Hammer, Scythe, Shotgun; 522 designs.
- Sets (protocol 65): `shared/src/set.rs` is the one set system; rows live in `world.json`
  `sets` and name pieces by their items.json text ids. `set::bonus(equip)` is the only place
  a set's effect is worked out, from what is worn, every time. A set mechanic is a `proc`
  that leaves a device; nothing may add code for one set. `Item::power()` (not `tier`) is
  what strength reads: untiered items are T8/T6 strong. 602 designs.
- Permanent progression (phase 7): `shared/src/legacy.rs` `Legacy` is the one account record
  (collection log by definition number, boss and dungeon counts, mastery points by class),
  kept in `World.legacies`, moved with the purse, saved as `legacy=`. Anything permanent
  that is not a character's own goes there, not into a new per-system store.
- Art thread: Herosmith stand-ins for the new classes, vein art, top-tier icons
  (asset-mapping.md).

Dependencies:

- Phase 2 primitives need phase 1's status and projectile work. Phase 3 (class abilities) and
  phase 4 (boss toolkit) both sit on phase 2 and must share it (minions = adds, grenades =
  bombs, forms = Hexed, decoys = targeting).
- The item identity model (section 3) must land before any untiered redesign, set, new
  weapon family or the dev client's item **editor** (its viewer can come first).
- New weapon families need icons and swing or shot art: the art thread's missing-asset
  manifest is the input.

Unresolved:

- Exact persistent encoding of an instance (field list in `persist.rs`) and the compact wire
  layout: to be written here before the code, at the start of phase 6.
- Whether the Market keeps wiping enchantments on listing once instances exist (it does
  today so listings stack). Austin's call when phase 7 starts.
- Rogue + Crossbow and Assassin + Katana are experiments to test, not decided.

## 6. Consolidated review before a substantial merge

The thread making the change does this and writes the result in its `HANDOFF.md` section.
The main development thread repeats it when another thread reports a substantial change.

1. Fetch and merge `main`. Resolve conflicts by keeping both sides' registry rows.
2. Check section 2: no second implementation of a listed system; claimed ids, bytes, knob
   indices and protocol number are unique.
3. `cargo build --release` with no new warnings.
4. `cargo test --release --no-fail-fast` for the whole workspace. Known flaky under load and
   fine when re-run alone: client `audio::mixer` (`voice_lines...`, `music_fades...`).
5. Content loads: `Content::shipped()` tests pass, and a headless client joins a local server
   (testing-and-tools.md).
6. If saves, items or the Market were touched: load an old save and check nothing is lost.
7. Record what was run and the result. "Tests passed" without the list is not a record.

## 7. Decision log

| Date | Decision | By | Where |
|---|---|---|---|
| 2026-12-13 | Nine-phase roadmap; shared systems before content; vertical slice before mass redesign | Austin | directive |
| 2026-12-13 | Crowd control: per-effect durations and resistance windows replace the 1 s cap; immunities per enemy and phase | Austin | directive q2; `status.rs` |
| 2026-12-14 | Abyss always stays; danger 1-20 smooth, world grows; dimensions weighted by name | Austin | directive addendum |
| 2026-12-14 | Equipment overhaul approved: multi-family classes, Axe, Hammer, Scythe, Shotgun, Crossbow revived, ability kinds inside families, armour stays three | Austin | equipment review |
| 2026-12-14 | Blade folds into Sword; item viewer moves into the dev client (own thread) | Austin | roadmap |
| 2026-12-14 | Item viewer committed in lotl-dev (Items page + sign-in button). It reads `lotl --item-catalogue` only; `crates/dev/viewer/seeds.json` holds review proposals, not game data. Small fix outside the thread's system: client `Art::icons` sized to `item::MAX_ID + 1` (crashed on painted icons for ids over 255) | Austin (commit), Claude (fix) | dev-client.md |
| 2026-12-14 | Item identity: definition id, version, family, kind, tier, rarity class on the definition; quality, enchantments, instance id on the instance; wire form separate | Austin (requirement), main thread (model) | section 3 |
| 2026-12-14 | This file is the single authoritative spec; one owner per shared system; append-only registries; consolidated review before substantial merges | Austin | this file |
| 2026-12-14 | Missing-asset manifest for the overhaul families and ability kinds: Axe, Hammer, Scythe, Shotgun, Crossbow, Drum, Horn, Grimoire have art; Badge, Catalyst candidates; Hourglass, Effigy, Totem, Beacon, Drone missing | art thread | asset-mapping.md |
| 2026-12-14 | Icons for Axe, Hammer, Scythe, Shotgun (T0-UT; Shotgun T9-UT missing) and Crossbow T7-UT as aliases; scythe-sweep shot picture | art thread | asset-mapping.md, `tools/import_family_icons.py` |
| 2026-12-14 | Per-definition icon keys `def/<items.json key>` for Untiered items (client `Art::def_icon_key`, falls back to `<Family>/UT`); first six: the protocol 90 unique rewards | art thread | asset-mapping.md, `tools/import_unique_icons.py` |
| 2026-12-14 | Device effect art is keyed by device id in the props index (`dv-<id>`, `tiles`, `fit`), no new key on device rows; shot art stays the row's `sprite`. The art thread sets only `sprite` on shot rows | art thread | asset-mapping.md "Effects", `tools/import_vfx.py` |
| 2026-12-14 | A boss that changes form (`becomes`) is credited as the row it began the fight as (`first_kind`) for loot tables, kills, blueprints, missions and feats; `remove_enemy` follows `becomes`. Primordial Grove built from Austin's main chat while the owner thread is paused; audit it first (main-chat-work-log.md) | Austin (go-ahead), main chat | gameplay.md toolkit, main-chat-work-log.md |
| 2026-12-14 | Drop rate calculator `tools/drop-calc` mirrors `World::roll_loot` in `Sim::one_kill` (a tool, not a second loot roll in the game); its test compares it with a real `World`. Whoever changes `roll_loot` updates the mirror and runs `build.py --test` | drop calculator thread (Austin asked) | tools/drop-calc/README.md |
| 2026-12-14 | No release until everything that can be finished is; world regions to danger 20; one dungeon per event boss; elites at high danger may drop high-tier portals; no placeholder art (Register 3 M1-M6) | Austin | consolidated-requirements.md |
