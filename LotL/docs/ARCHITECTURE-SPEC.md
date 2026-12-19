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
| Dungeons and world generation | `shared/src/dungeon.rs`, `dens.rs`, `terrain.rs`, `content/world.json`; hand edits on generated dungeon maps only in `shared/src/layout.rs` + `content/layouts/<id>.json`, laid only by `Terrain::carve_with`; live admin layouts (EDIT-004) only through `World::relay_layout` and `server/src/layouts.rs` | world.md ("Layout overlays", "Live editing") | dungeon ids in content | Rebuild classes and gear (overlays: the live editor thread, EDIT-001..004) |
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
  Clarion Rifle has its own name, icon and shot, so it is its own design). Coins and the first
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
  - Events (`Made`, `Moved`, `Gone`, `Quarantined`, `Released`, `Reworked`) are kept for what
    touches a player (residents' gear has ids, no events); the server appends them to
    `items.log` in the world's data folder: `unix time, tick, id, design key, what, where,
    cause, link`. The cause (OPS-07, `copies::Cause`) comes from the event's shape where that
    settles it (made in a bag: kill drop; bag to pack: pickup; between two characters: trade;
    pack and bank: bank; a bag destroyed with its gear: bag-expired) and else from what the
    character did that tick (`World::note_cause`: each command's `command_cause`, a death, an
    admin's grant). `link` is the other copy's id for a forge upgrade into another design, or
    the Market code for a listing and a collection. Logging only: no cause changes play.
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

## 4b. Instances: every realm, Pocket Dim and dungeon a space of its own (design, 2026-12-14)

**Austin, 2026-12-14 17:29 UTC** (main chat, word for word in main-chat-work-log.md section
10): each realm, Pocket Dim and each dungeon should be its **own instance with its own
coordinates**, not one flat map per world with every instance packed on it; built to scale
to **20,000+ players**, with network efficiency and reliable connections the goal; every
realm **fully procedurally generated**, harder **outward from the entrance** up to danger 20,
as large as it needs to be; realms get **lore names that weight their biomes, modifiers and
seed**. This section is the design. It is built in the stages of 4b.9, each on `main` with
its tests, a protocol bump where the wire changes, and a HANDOFF section. Until a stage
lands, architecture.md "The map and instances" describes the code as it is.

### 4b.1 What is wrong today

- A world is one tile array: five realm squares, Pocket Dim's square and a strip of dungeon
  slots, kept apart by sea (`REALM_GAP` 64) and rock (`ISOLATION` 24). `terrain::Space` already
  names the place a character is in, but everything shares one coordinate frame, one entity
  grid and one array of tiles.
- Snapshot positions are u16 in 1/16 tile, so **the whole map must stay under 4,096 tiles**.
  Five 960-tile realms already use about 3,700. Twenty danger rings at a playable width cannot
  fit (the reason branch `lotl/world-20-rings-wip` is parked).
- Every square is allocated whether anyone is in it, the gaps cost memory and frame-building
  checks, and nothing can be moved to another thread or machine because nothing has its own
  state.

### 4b.2 The model

- **An instance** is one place with its own coordinate frame starting at (0, 0), its own
  terrain, entities, entity grid, ground items and devices. Kinds: `Realm` (k, generation n),
  `PocketDim`, `Dungeon` (row, layout seed), `Abyss` (realm k), `Hideout`.
- **`InstanceId`**: a u32, minted by the world when an instance opens, never reused while
  the world runs (low bits: a slot; high bits: a generation counter, so a stale id from an
  old message never reaches a new instance). Not saved.
- **A position is (instance, local Fx)**. Kernel positions stay `Fx` (i32, 4,096 units a
  tile), which allows 524,288 tiles a side; the realm size limit becomes a design choice, not
  a wire one.
- Instances **never read each other's state**. Everything that crosses them (a transfer, chat,
  news, the Market, the ledger, party and clan lists, world events) goes through the world's
  ordered outbox, applied between ticks (4b.6). This is what lets an instance later run on
  another thread or another machine without changing the rules.
- **Isolation by construction**: two characters in different instances share no grid, so the
  sea gaps, the rock between pockets and the hideout's "replicate nobody" rule all go away.
  The hideout becomes one instance per account (each is a tiny room).

### 4b.3 Lifecycle

| Kind | Opens | Closes |
|---|---|---|
| Realm | At world start (the first), then the next as the open ones fill (as today: `REALM_CAP` 200 a realm) | Empty for `REALM_IDLE_SECS`, or collapses into its Abyss; a new generation (new name, new seed) next time it opens |
| Pocket Dim | World start, one per world (scales by sharding into copies later: 4b.7) | Never |
| Dungeon | A portal opens it (drop, key, standing site, event boss, realm elite) | `CLEARED_SECS` after the boss dies, `LIMIT_SECS` at most, or empty for 60 s |
| Abyss | Its realm collapses | When the fight ends, as today |
| Hideout | Its owner goes in | Empty for 60 s |

An instance that closes sends anyone still inside to Pocket Dim (as `retire_realm` does today)
and releases its memory. A dungeon's layout comes from its seed, as now; a realm's from its
seed and name (4b.8).

### 4b.4 The wire

- **Snapshot positions are read relative to the viewer** (stage B, built: protocol 98). The
  snapshot already carries the client's own position exactly (i32 Fx). Every other record's x
  and y stay 1/16 tile in a u16, but the u16 now **wraps** every 4,096 tiles
  (`protocol::wire16`), and the receiver reads each as the value nearest its own position
  (`protocol::near16`), which is right for anything within 2,048 tiles (the view reach is 23).
  Records are still encoded once per tick and copied to every viewer (frame.rs), the bytes
  are the same as before inside 4,096 tiles, and there is no map size limit. Volley origins
  follow the same rule. (The first draft of this section had per-viewer i16 offsets; the wrap
  gives the same result without building a record per viewer.)
- **Out-of-view positions** (portal list, minimap markers, waypoints, party members) are
  instance-local tiles as u16 pairs while realms stay under 4,096 tiles, and i32 pairs past
  that; whichever stage lifts the realm past 4,096 makes the change. Ground bags and portals
  are still read as absolute u16 after protocol 98 (a legendary portal is heard from across
  the whole map, farther than 2,048 tiles); stage C or D changes them.
- **`S_ENTER`** (new message, next free type number when built): sent after the welcome and on
  every transfer. It carries the instance id, its kind, everything the client needs to build
  the same terrain (seed, realm name row and generation, or dungeon row, style and layout
  seed), its bounds, and the character's local position. The client drops every entity it was
  tracking, builds or loads the new terrain (on its thread, as it does for a rebuilt realm
  today), and the next snapshot is in the new frame. The welcome stops carrying every realm's
  seed; `S_REALMS` keeps only the realm list the realm picker shows.
- Every stage that changes the wire bumps `PROTOCOL` and adds its protocol.md row.

### 4b.5 Interest management

- Each instance owns its own grid of 8 x 8-tile cells. A realm's grid is **sparse**: cells are
  stored by 64 x 64-tile chunk and only chunks with someone or something in them exist, so a
  huge realm costs only where it is used. Dungeons, Pocket Dim and hideouts keep a small dense
  grid.
- The rules per viewer are unchanged (5 x 5 cells, inner 3 x 3 at 15 Hz, outer ring at
  7.5 Hz, 320 entities at most), but a viewer is only ever looked up in its own instance's
  grid, so a busy dungeon never costs a realm anything.
- Monsters keep idling away from characters (`WARM_CHUNK`, `WARM_REACH`). In a large realm,
  **camps' monsters are woken when their chunk warms** and put to sleep when it cools, so the
  number of monsters doing anything follows the players, not the area. The tiles themselves
  always exist (4b.8): only monsters wake and sleep.
- **Dormancy (2026-12-15, performance pass):** a monster that is fully settled (full health,
  no target, no status, not walking) in a chunk with no character near is asleep: the monster
  loop and the poison scan skip it, and it sits in a fixed layer of the grid that is not rebuilt
  each step. It wakes the moment anything could matter (its chunk warms, it is hurt, its
  instance opens or closes, an event moves it), and its idle stroll is replayed exactly, so the
  world is the same with or without it (`dormancy_changes_nothing`). The snapshot builder
  writes records only in cells some player can see. Measured in
  [performance-1000-report.md](performance-1000-report.md): 1,000 networked players average
  4.6 ms a step on one world.

### 4b.6 Transfers between instances

- A transfer (portal, return to Pocket Dim, death to Pocket Dim, hideout, realm collapse to the
  Abyss, teleport to a party member elsewhere) is a request queued during the tick. At the end
  of the tick the character, their pets, and their carried state are taken out of instance A
  (others see a `GONE_AWAY` record, as today) and put into instance B at the start of the
  next tick, at the arrival point. Devices they left are removed, as when they leave today.
- During the hand-over nothing can hit them, they cannot act, and the ledger sees no change:
  the character is moved, never copied.
- The server sends `S_ENTER`; inputs numbered before it are dropped, so prediction never
  replays a move from the old frame in the new one.
- A realm collapse moves up to 200 characters in one tick: the move is a list operation, the
  client work is on the client.
- **Across processes later** (4b.7) a transfer is the same thing with a hop: the source host
  hands the character's record (the save line `persist.rs` already writes) to the target host;
  the connection stays where it is. The cross-world hand-over that exists today
  (`World::evict`, the holder line) is the same pattern and is kept.

### 4b.7 Scaling: threads, then processes

1. **One process, instances stepped in turn** (first): the separation is logical; behaviour
   and determinism are as today.
2. **One process, instances stepped in parallel**: content is read-only and shared; each
   instance steps on a worker thread; cross-instance effects collect in per-instance outboxes
   that are merged in instance id order after the tick, so the result is the same whatever
   thread ran what. Budgets per instance go in ENGINE-RULES.md (a 200-player realm must still
   meet the tick budget alone).
3. **Several processes** (when a world outgrows one machine): a **gateway** keeps the
   WebSocket connections, sign-in and routing; **instance hosts** run sets of instances and
   build the snapshots for the players in them; a **directory** holds what is account- or
   world-wide (characters' holder, the Market, mail, clans, the ledger journal). The binary
   stays one; the role is a flag. Nothing here is built until the numbers call for it, but
   stages 1-2 keep every cross-instance effect in messages so it can be.

**Scaling target (Austin, 2026-12-14 18:07 UTC):** at most **2,000 players per machine (VPS):
two worlds of 1,000 (`WORLD_CAP`) per machine**, and more players means more machines, each
running its two world processes as today. 20,000 players is ten machines. Steps 1-2 are what
let one world reach its 1,000 within the tick budget; step 3 is not needed for this target
and stays a later option. What one machine really handles is measured, not guessed: once the
mechanics and networking are finished, a load test (`bots`, ENGINE-RULES.md) fills two worlds
on one machine in steps (250, 500, 1,000 a world), recording tick p99, snapshot gaps, bytes
out and memory at each step, and the result sets the per-machine cap. With today's limits
(320 entities and about 15 Hz per client) the bytes per player do not grow with the player
count, because nobody receives anything from outside their own instance.

### 4b.8 Realms: procedural, harder outward, named

- **Generated whole, before anyone enters (Austin, 2026-12-14 18:07 UTC).** The server
  generates every tile of a realm when it opens, on a worker thread, before the realm takes
  anyone (as `World::regen_async` already does for a rebuilt realm); the next realm to open is
  built ahead of time so opening never waits. Nothing is generated on demand while players
  move, and a client never asks the server to generate anything: the client builds the same
  whole realm from its seed on its own thread (as it does today from `S_REALMS`) while the
  portal takes it in. The first draft had generation by 64-tile chunk on demand; it is
  dropped. Generation still uses only functions of (seed, tile) where it can (noise, regions
  from warped Voronoi points per macro-cell, lairs and points of interest on a jittered grid,
  roads between macro-cells), so it splits across threads and server and client agree. Each
  realm's grid is its own (stage C1), so memory is what the realm's area costs and nothing for
  the sea; generation time and memory at the chosen size are measured at stage D.
- **Danger rises outward from the entrance.** The entrance (where Pocket Dim's portal lands)
  is the centre. Danger is the ring of the distance from it, with a noisy edge, from 1 to
  `MAX_DANGER` 20; ring width is a content setting (a first pick of about 110 tiles makes a
  realm about 4,500 tiles across, a starting value for Austin to tune by play). The
  minimap's danger edges stay.
- **Waystones and map teleports (Austin, 2026-12-14 18:07 UTC).** Waystones stand across each
  realm and show on the minimap as tiny icons like the other markers. Hovering one shows its
  name and danger; clicking it teleports there at once. Friends' icons on the map work the
  same way (hover for who, click to teleport to them, under the rules `teleport_check`
  already has). **After any teleport a 10 second cooldown runs before the next** (his words:
  to keep people from spam teleporting). (The Wilderness and its fight lock were removed
  on 2026-12-14 at Austin's word; R home shares the same cooldown, protocol 102.) **A waystone works only once the character has reached
  it in this realm** (Austin, 18:15 UTC): what each character has reached is kept per realm
  and wiped when the realm closes, so every new realm is found afresh. Waystones are placed by
  the realm's generator (one or more per danger band) and their names come from the realm's
  name table (4b.8 names). Friends' icons are built (stage T): the server lists each player's
  friends and clan members out in the same realm once a second (`S_MATES`), so the minimap
  shows them anywhere in it, not only in view.
- **Regions per ring span** as today, extended to danger 20 (the work on branch
  `lotl/world-20-rings-wip`: 20 rings, tier and drop tables to 20, lair placement, folded in at
  stage D). New regions for danger 11-20 follow lore-and-progression-plan.md and use art
  already in the repository (rule M2).
- **Lore names weight the realm** (Austin's idea; it appears once in the directive addendum,
  "realms (dimensions) have their procedural settings weighted based on dimension name
  selected", and was never designed until now):
  - Content gets a `realm_names` table in world.json: each row has a name, region weights
    (which regions this world favours where the ring allows them), modifiers, and a seed salt.
  - When a realm opens, a name is drawn from the world seed and the generation (never one
    already open on that world). The realm seed is `mix(world seed, name salt, generation)`, so
    a name always has its character and still a new layout each time.
  - Modifiers are a small closed list built once from existing parts (hazard devices,
    spawn and loot weights, darkness, weather): for example more burning ground, longer
    nights with more elites, frozen shallows, richer chests. No modifier is a special case in
    code; each is a row's parameters.
  - Lore: each realm is one of the worlds the incursions tore open, kept by the Architect; its
    name is what that world was called. The name shows once on entering and in the realm
    picker, nothing more (minimal UI).
  - First names to propose to Austin when the table is built (his to rename): Cinderreach
    (fire and badlands, burning ground), the Pale Expanse (frost, frozen shallows), Mirefall
    (blight, fog), Ashen Meridian (ruins and the dead city, long nights), Saltglass (dunes,
    heat storms), Verdant Hollow (forest, richer chests), Ironwake (wastes, renegade
    patrols).

### 4b.9 Stages (each on `main`, tests green, saves loading, no release)

| Stage | What | Wire | Proves it |
|---|---|---|---|
| A | `InstanceId` and an `Instance` record per place; the kernel looks places up by instance, not by square; behaviour unchanged | none (server only) | all tests unchanged; a test that no query crosses instances |
| B (built, protocol 98) | Viewer-relative snapshot and volley positions (wrapping u16 read nearest the viewer) | bump | positions far past 4,096 tiles read back exactly (`positions_wrap_and_read_back_nearest_the_viewer`); bytes unchanged inside 4,096 tiles |
| C | Each instance its own terrain and frame; Pocket Dim, dungeons, Abyss and hideouts move out of the shared map; `S_ENTER`; gaps and strip removed | bump | transfer tests (no ghost rows, nothing hits in transit, ledger audit), headless client walks realm, Pocket Dim, dungeon and back |
| C1 (built) | Each realm, Pocket Dim and dungeon slot keeps its own grid of tiles; nothing stored for the sea or rock between them (`terrain::Grid`) | none | every tile reads as the one shared array did (`each_place_keeps_its_own_tiles_and_reads_as_the_one_map_did`) |
| T | Minimap teleports: friend and clan icons anywhere in your realm (`S_MATES`), hover shows who and the cooldown, click teleports; a 10 s cooldown after any teleport, rounded up so none comes early; waystones join at D. **Built 2026-12-14 (protocol 99).** | bump | `mates_tests` (who is listed, tiles read back near the viewer, the cooldown rounds up); `S_MATES` round trip |
| D1 | Monster wire ids per place (`World::monster_tag`: within the realm's block, the rest past the largest block); bag and portal positions u32. **Built 2026-12-14 (protocol 100).** | bump | `monster_tags_are_unique_where_anyone_can_see_them` (a 200-seat world, 35,203 monsters) |
| D2 | Twenty rings, islands twice as wide (rings stay about 43 tiles), regions spanning 11-20, `realm.tiers` and `DROPS` to 20, POIs out to the new rings, the wip branch folded in; frame cell index sparse, sleeping monster slots skipped. **Built 2026-12-14 (protocol 101).** Measured at 200 seats, one world, no players: tick 10.5 ms (7.1 ms before; 13.3 ms before the two cuts), 117,850 monster slots (35,203), 96 MB; with 20 bots 13.7 ms mean, 22.6 ms p99, snapshot gap p99 74 ms. Generation of one 1,900-tile island 0.9 s. | bump | full suite; bots at 200 seats; the moved tests named in work log section 16 |
| D3 | Waystones: placed by each realm's generator (from ring 2 out, more further out, named, on road plazas, joined by roads), unlocked within 4 tiles per character per realm and keyed by the island's seed (gone with the realm), teleport by minimap click through `ACT_WAYSTONE` with the shared 10 s cooldown, reached bits in `S_MATES`, a glowing crystal in the world. **Built 2026-12-14 (protocol 103).** | bump | `waystones_stand_on_road_plazas_in_their_rings_with_their_own_names`, `a_waystone_works_once_reached_in_its_realm_and_is_forgotten_when_the_realm_closes`, `S_MATES` round trip |
| D | Realms generated whole when they open (the next one ahead of time), centred entrance, 20 rings, waystones, the wip branch folded in, sparse grid, monsters woken by warm chunk | bump | server and client build the same realm; the branch's two failing tests fixed; generation time and memory recorded; tick budget at 200 players spread over the realm |
| E | `realm_names` with weights and modifiers; names on the picker and the entering banner | bump (content hash) | same name + generation gives the same realm; weights change region shares measurably |
| F | Instances stepped in parallel with ordered outboxes | none | the same world after N ticks on 1 and on 8 threads; load test at several full realms |
| G | Gateway, instance hosts, directory | bump | not needed for the target of 2,000 per machine; kept as a later option |
| L | Load test of one machine with two worlds, in steps to 1,000 each | none | sets the per-machine cap (Austin: test the limits once mechanics and networking are finished) |

### 4b.10 Saves and compatibility

- Character saves hold no position (a character joins in Pocket Dim), and realms, monsters and
  residents are new every start, so stages A-F rewrite no save data. If a later stage keeps a
  character's place across a reconnect, that is a new optional field, never a changed one.
- Item ids, dungeon rows and content rows are untouched; dungeon keys and portals keep their
  meaning.
- Old clients are refused by the protocol bump at each wire stage, as with any bump.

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
| 2026-12-14 | Every realm, Pocket Dim and dungeon its own instance with its own coordinates; viewer-relative positions on the wire; realms generated by chunk, harder outward from the entrance to danger 20; lore names weight a realm's regions, modifiers and seed; built in stages A-G toward 20,000+ players | Austin (requirement), main chat (design) | section 4b |
| 2026-12-14 | Realms generated whole by the server before anyone enters (no on-demand chunks); waystones and friends as minimap icons, hover for name and danger, click to teleport, 10 s cooldown after any teleport; 2,000 players per machine (two worlds), scale by machines, load test to set the cap | Austin | section 4b.7, 4b.8 |
| 2026-12-14 | A waystone works only after the character reaches it in that realm; that progress is kept per realm and wiped when the realm closes | Austin | section 4b.8 |
| 2026-12-15 | Save field `modes=` (a character's dated mode-conversion history, `day:tick:from:to:place:x:y` joined by `;`; S47). Additive: old saves load with none; no `VERSION` or protocol change. The Fatekeeper conversion is validated on the server (`World::at_fatekeeper`) | S47 (correctness), for the saves owner to review | gameplay.md "Conversion", architecture.md "Saving" |
| 2026-12-15 | Prices are layered in `shared/src/pricing.rs` (base value, equipment value, initial guide with optional `items.json` `"guide"` override, NPC purchase and sell values, trade history); the Market's `MAX_PRICE` is the technical limit `i64::MAX / MAX_QTY` and default worths keep `VALUE_CAP` (2B); residents' counters and abuse flags live in `kernel/src/watch.rs` (logging only). Protocol 120 | Economy Architecture directive (S48, branch `p119/econ`) | economy.md, economy-config.md |
| 2026-12-16 | Save fields `bags=` (a character's own loot bags: `secs:item/id,...` per bag, joined by `;`; kernel `bag_store.rs`), `wsdone=` and `hatchdone=` (`<unix completion>/<secs_left>` beside the station and incubator timers). All additive: old saves load with none, older builds carry them as unknown fields; no `VERSION` or protocol change. Restored bags wait for their owner and are put down at their feet; a hand-over takes them out of the old world (D4, STAB-010) | Stream A (persistence/server authority), DR-10 | architecture.md "Saving" |
| 2026-12-16 | Layout overlays (EDIT-002): `content/layouts/<dungeon-id>.json` laid on each generated dungeon map by `Terrain::carve_with` on server and client; ops tile, prop (looks only), spawn (move a home); anchors corner/entrance/boss/home-N; applies whole or not at all after a path check; part of the content hash only when non-empty; no protocol or save change. Small change in a system owned by Rebuild classes and gear (rule 2): `Pocket.props`/`bare`, one call each in `World::open_pocket` and the client's carve | live editor thread | world.md "Layout overlays" |
| 2026-12-16 | Live layout editing (EDIT-004, protocol 129): admins edit the layout of the dungeon instance they stand in through `C_ADMIN` ops 27-30; the server lays it (`World::relay_layout`, refused whole if the map stops working or would wall in someone alive) and sends `S_LAYOUT` to everyone inside. Saved live layouts live in `<accounts>/layouts/` with timestamped backups, outside `content/` so releases keep them, and come before the pack's own; they never enter the content hash. | Austin (EDIT-001), reviewer REV-062/064 | world.md "Live editing" |
| 2026-12-17 | Dungeon slots 64 tiles square with the generated 40-tile map `DEN_AT` in (DUNG-001, protocol 132): room for the live editor to grow a dungeon into, old overlays keep their place (`corner` = the generated map's corner). The slot count and Abyss rows are still taken on the old 3 x 64 pitch (`dungeon::slot_plan`), the strip as many 88-tile columns wide as holds them, because every open slot is a portal in the world and a matured world keeps nearly all open. Overlay props may be solid (EDIT-007): laid as `WALL`, ground kept in `Pocket::solid` for drawing. | Austin 2026-12-17 priority 3 (editor roadmap) | world.md "Room to grow" |
| 2026-12-17 | The Abyss takes a layout overlay (EDIT-008, protocol 133) under its first stage's dungeon id, over its whole slot. Its gates are never edited and the way through counts them open; its stage bosses must stay reachable; an edit mid-run keeps the gates already opened (server `relay_layout`, client `reopen_gates`). | Austin 2026-12-17 priority 3 (editor roadmap) | world.md "Abyss layouts" |
| 2026-12-17 | Realm places (prefabs) are edited live (EDIT-009, protocol 134): one live copy of each place per world (`World::places`, from `content.pois`), changed only by `World::set_place` (same id and size); `Terrain::relay_place` lays it again at every copy in every realm from the ground kept under each copy (`Terrain::poi_under`), and islands are built from `World::places` on server and client (`S_PLACE` keeps clients' copies equal). Saved places live in `<accounts>/places/<id>.json` (server `layouts.rs`), outside the content hash like live dungeon layouts. Edit lines in a place: `tile <kind|keep> corner x y w h` only. | Build the live world and dungeon editor |
| 2026-12-17 | Realm places carry props, bare areas and movable camps (EDIT-010, protocol 135): `PoiDef::props`/`bare`, `PoiDef::laid` (a solid prop's tile is `WALL`) used by the generator and `relay_place` alike; `Terrain::place_decor` is the one source of what places add to the drawing. `layout::check_place` is the one rule for what a place may become (no newly sealed ground, camps reachable, camp count fixed), run on every edit and on every saved file at load. Live layouts and places move between servers only through `server --layouts-export/--layouts-import`. | Build the live world and dungeon editor |
| 2026-12-17 | Older dungeons get their own layout styles instead of changing shared ones (DUNG-007, protocol 136): `dens::STRONGHOLD` and `dens::BASTION` replace `fort`/`keep` for Orc Stronghold and Renegade Keep only, and `pit` (Demon Pit's alone) varies by seed, so the newer dungeons' maps (Convergence's among them) stay byte for byte. Old shared bosses keep health and damage; readability comes from the existing `warn-*` devices and mechanics from the existing adds/stagger fields. Realm-place camps keep `layout::CAMP_GAP` apart (REV-079). See world.md "Older dungeons raised to the standard" (Austin 2026-12-17 14:03 UTC §4, §3). | Improve older dungeons and finish the editor |
| 2026-12-17 | Candidate content rides beside live content instead of replacing it (PC-02/PC-04, protocol 137): a dungeon's `older_loot` rows and blueprints marked `candidate` are read only through `EconConfig::older_dungeon_loot` / `blueprint_on`, so the pack can ship them with the flag off and the live game unchanged (`LIVE_HASH` not re-pinned). The economy thread touched `item.rs` (`drop_stage_piece`), `report.rs` (a candidate section), `sources.rs`, and the client's Plans tab and Market search (hide candidate blueprints) for this. | Austin 2026-12-17 18:00 UTC sections 2 and 4 | [older-dungeon-rewards-2026-12-17.md](older-dungeon-rewards-2026-12-17.md) |
