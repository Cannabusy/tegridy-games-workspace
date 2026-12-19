# Protocol

Current version: **`PROTOCOL = 50`** (`crates/protocol/src/lib.rs`). Checked 2026-12-12.

## Rules

- Binary WebSocket messages; first byte is the message type. Client (`C_*`) and server (`S_*`)
  numbers are separate spaces (both have a `1`).
- **Bump `PROTOCOL`** after any change to a message layout or to rules both sides compute
  (terrain generation, movement, shots). Old clients are refused with a clear message.
- Content rule changes (`content/*.json`) do not need a bump: the content hash in the welcome
  already refuses a client with a different pack.
- Released builds also check the exact build (`LOTL_BUILD`), so in practice every release
  forces an update through the launcher.
- Appending bytes at the end of a message an old client ignores (as prestige did on `S_INV`, or
  the new `S_RESTART`) can skip the bump; say so in the commit.
- Sizes are pinned by tests in `protocol/src/lib.rs` (entity 9 bytes, volley 13, input 9,
  action 5, portal 12, `INV_HEAD` 199). Keep them small: see [ENGINE-RULES.md](ENGINE-RULES.md).

## Messages

### Client to server

| Id | Name | File | What |
|---|---|---|---|
| 1 | `C_JOIN` | lib.rs | Retired (joining by name before accounts); refused as another version |
| 2 | `C_INPUT` | lib.rs | 9 bytes per tick: seq, move, aim, `IN_*` bits (move, fire, quick slot 1-3 / ability) |
| 3 | `C_ACTION` | lib.rs | 5 bytes: `ACT_MOVE` (item move), `ACT_RECALL`, `ACT_ENTER` (portal/station), `ACT_USE`, `ACT_FORGE` (retired), `ACT_PRESTIGE`, `ACT_PET` (0x20+), `ACT_WORKSHOP` (0x30+op), `ACT_JOURNEY` (0x40+op, `journey::OP_*`) |
| 4 | `C_TRADE` | trade.rs | 16 bytes, op `TR_*`: bank (`VAULT`, `VAULT_SWAP`, `VAULT_UPGRADE`, `VAULT_SORT`, `VAULT_WEAR`), Shop (`SHOP_BUY`), Market (`OFFER`, `ABORT`, `COLLECT`, `QUOTE`), `BUY_GOLD`, `COINS` (bank coin take-out/put-in), player trade (`P_ASK`, `P_OFFER`, `P_ACCEPT`, `P_CANCEL`) |
| 9 | `C_CHAT` | chat.rs | A chat line (cleaned and rate-limited in the network worker; slash commands parsed on the server) |
| 20 | `C_LOGIN` | auth.rs | Protocol, mode (sign in / create / any), username, 32-byte login key; build id checked against `LOTL_BUILD` |
| 21 | `C_PLAY` | auth.rs | Mode (existing / new / any), class: enter as that character (a new one takes the account name) |
| 22 | `C_DELETE` | auth.rs | Delete a character |
| 0x30 | `C_ADMIN` | admin.rs | Admin panel request (checked against `admins.txt` on the kernel thread) |
| 0x31 | `C_REPORT` | admin.rs | Bug report (200 bytes + fps/frame/KB/s) |
| 0x40 | `C_DEV` | dev.rs | Dev client request (`DV_*`: state, knob, boost, edit, reset, admin op, realm, dungeon, spawn); signed in, no character; admins only. A `C_LOGIN` naming build `auth::DEV_BUILD` skips the build check and may only send this |

### Server to client

| Id | Name | File | What |
|---|---|---|---|
| 1 | `S_WELCOME` | lib.rs | Seed, content-rules hash, your entity id, then each realm's island seed (u64 x 3, `WELCOME_SEEDS`), then the camp/lair list (tier byte, `LAIR_MARK` 255 for a lair) |
| 2 | `S_SNAP` | lib.rs | Snapshot: self state head (48 bytes incl. status), entity records (9 bytes), volleys (13 bytes), then since 122 status marks (count u8, then id u16 + shown bits u32 each, `MARK_BYTES` 6) |
| 3 | `S_REFUSED` | lib.rs | `REFUSED_FULL`, `ONLINE`, `BUSY`, `VERSION`, `KICKED`, `REPLACED` |
| 4 | `S_INV` | lib.rs | worn[4] + pack[20] (`Gear` u64 each), quick slots[3] (kind 0-4: `item::consumable`, 4 the Potion of Recall since 121; count), your loot bags then the public (permadeath) bags (x, y, items[8]), then prestige picks (u8 x 8), then elixirs drunk (u8 x 8) |
| 5 | `S_PORTALS` | lib.rs | Once a second: portals near you (12 bytes: x, y, dungeon, seconds left, slot, players inside, seed), each realm's state (6 bytes: up/shut flags, population, elites slain/needed, seconds to collapse, open Abyss gates), a bit per lair with its boss alive |
| 6 | `S_TRADE` | trade.rs | Bank, Market offers, quote, board; only in safe places, only on change |
| 7 | `S_BARTER` | trade.rs | Player trade state (`BarterState`) |
| 9 | `S_CHAT` | chat.rs | Kind (world, whisper from/to, notice, `KIND_TRADE`, `KIND_CLAN`), class, speaker, name, text |
| 10 | `S_FRIENDS` | chat.rs | Friends list with where each is |
| 11 | `S_IGNORES` | chat.rs | Ignore list |
| 12 | `S_NAMES` | chat.rs | Entity id to name (players and residents) |
| 13 | `S_CLAN` | chat.rs | Your clan (`ClanView`): name, your rank, members with rank and where they are, or the clans inviting you |
| 20 | `S_ACCOUNT` | auth.rs | Sign-in answer `ACC_*` and the roster (worlds + characters + the account's Graveyard, `FallenEntry`) |
| 0x20 | `S_PETS` | lib.rs | Pets near you (once a second) |
| 0x21 | `S_PETBOOK` | lib.rs | Your pets, eggs, incubator (on change) |
| 0x22 | `S_WORKSHOP` | lib.rs | Your hideout stations (on change) |
| 0x23 | `S_REALMS` | lib.rs | Each realm's island seed and the whole camp list: after joining and whenever a realm is rebuilt (realms are new each time they open) |
| 0x24 | `S_JOURNEY` | lib.rs | Your missions, battle pass and login calendar (`journey::Journey::encode`), then the world event (`EventView`, 15 bytes): on joining and on change |
| 0x2B | `S_LAYOUT` | lib.rs | The live layout of the dungeon instance you are in (EDIT-004): slot, seed, dungeon id and its edit lines (`encode_layout`); sent on entry and after each live edit, only when it differs from the content pack's |
| 0x30 | `S_ADMIN` | admin.rs | Admin panel data (admins only): players (with mute time left), bans, mutes, reports |
| 0x32 | `S_RESTART` | restart.rs | Seconds to a planned restart, every 5 s (0 = called off) |
| 0x40 | `S_DEV` | dev.rs | The dev client's view (`DevState`): world, load, realms, open dungeons, players, last note, the live text |
| 0x41 | `S_LIVE` | dev.rs | Live tuning and projectile/enemy edits as `tuning.cfg` text: on joining and whenever they change ([dev-client.md](dev-client.md)) |

`ACC_*` answers: OK, WRONG, TAKEN, BAD_NAME, LOCKED, VERSION, CHAR_TAKEN, SLOTS, CHAR_BAD_NAME,
NO_CHAR, BUSY, DELETED, ONLINE, BANNED (13), ELSEWHERE (14).

## Bit layouts that limit the game

### Entity record (9 bytes)

The ninth byte (`ext`, protocol 72) is a monster's kind, all 256 values; it is 0 for everything else.

- **Character** `char_bits`: health 4 bits (15ths; `EntityRec::hp31` widens it), **class 4 bits**
  (sixteen ids, protocol 50), shot counter 2 bits, aim 6 bits.
  **Eight classes, all used. The Ninja (a ninth class) needs this widened: a protocol change.**
  Plan it together with the next class rather than one class at a time (4-6 more are planned).
- **Monster** `monster_bits`: health 5 bits, 7 bits free since protocol 72 (they held the kind; kept for telegraphs; since protocol 89 they are the kind's high bits and the ninth byte its low eight: **32,768 enemy kinds**, 124 used),
  has-target 1 bit, facing 3 bits (all set + no target = stunned).

### `Gear` (u64, `shared/src/item.rs`)

| Bits | Meaning |
|---|---|
| 0-7 | Base item id, low byte (**never renumbered or reused**). With bits 61-63 (the page) an id is 11 bits (`item::Id`, `base`, `gear_of`); page 0 is every id from before 2026-12-13 |
| 8-9, 32 | Rarity (0 Common .. 4 Divine) |
| 10-30 | Enchantments 1-3: 7 bits each (5 low kind bits, 2 bits grade-1) |
| 31 | Never set on gear: the Market's `STACKABLE` flag for commodity codes |
| 33-44 | High 3 kind bits of each of the four enchantments |
| 45-51 | Enchantment 4 (Divine) |
| 52-55 | Weapon variant (reskinned drops, `WEAPON_VARIANTS`) or ability style |
| 56-60 | Tier byte (`EXT_AT`, five bits): on a T6 id (ring: Signet id) 1-4 = T7-T10 (rings 1-2 = T4-T5); on a family's eighth id, which Untiered item (`UT_ITEMS`). 0 on every older item |
| 61-63 | Id page (`PAGE_AT`, protocol 50): the high three bits of the 11-bit item id. Coins and the first stackables (herb, ore, essence, potions, tinctures) are page 0 whatever these bits hold (`page0_only`), so no later page uses their low bytes |
| 40+ | Stack size for materials and consumables (`STACK_SHIFT` 40, max 999); old saves at bit 56 still read (stackables only, so no clash with the tier byte) |

The base id byte has little room left: weapons/abilities/armour/rings per class and tier,
potions 140-141, class ids 4-7 items 142-205, bank expansion 206, tinctures 207-208, Gold Pouch
209, eggs 210-214, materials 215-217, elixirs 232-239, Elixir of Fortune 240, coins 250. **Free on 2026-12-13: 137-139,
218-231, 241-249, 251-255 (31 ids).** T7-T10 and Untiered gear (2026-12-13) spent none: they use
the tier byte on the T6 ids and each family's eighth id (8, 16, 24, 32, 40, ..., 88, 149, 157, ...),
which were free. The blade family's ids 1-7 still load as greatswords; its eighth (8) is unused. New item families (seasonal items, mission items, a ninth
class's gear) must plan id space carefully; widening the base id is a save-format and protocol
decision.

## Version history (highlights)

| Protocol | What changed |
|---|---|
| 5 | No PvP, teleport countdown |
| 6 | Accounts (login, worlds, roster) |
| 7 | Items carry modifiers, 12-slot pack, potion quick slots |
| 8 | Ten rings, lair marks |
| 9-11 | Pets; economy (bank, Market); eight classes (3 class bits) |
| 12-16 | Chat; regions; Abyss; friends/whispers; 7-bit enemy kinds |
| 17-19 | Four quick slots; Abyss as one dungeon; three realms per world |
| 20-21 | `Gear` u64, Divine, enchantment categories, status effects |
| 23-25 | Free quick slots, materials as items; roads faster; dungeon styles |
| 26 | Admin panel, bug reports |
| 27-30 | Road speed 118%; way-out portals; keys in Pocket Dim |
| 32 | UI overhaul: 20-slot pack, 3 quick slots |
| 33 | Market rework (plain listings, guide prices, buy limits) |
| 34 | Hideout crafting stations |
| 35 | Shop sells everything (`TR_SHOP_BUY` with code) |
| 36 | Player-to-player trading |
| 37 | Realms and Pocket Dim are instances: realm seeds in the welcome, `S_REALMS` |
| 38 | Clans (`S_CLAN`, `KIND_CLAN`), staff mute (`AD_MUTE`/`AD_UNMUTE`, mutes in the panel) |
| 39 | Daily missions, battle pass, login calendar and world events: `S_JOURNEY`, `ACT_JOURNEY`; gold as coins (`TR_COINS`, HUD purse as u64, prices x1000) |
| 40 | Split carried coins (right-click a coin stack) |
| 41 | Five realms: `REALM_BYTES` 5 x 6, five seeds in the welcome and `S_REALMS` |
| 42 | Dev client and live tuning: `C_DEV`/`S_DEV`/`S_LIVE`, the `tune::KNOBS` table (client predicts speed, fire rate, mana, cooldown with it) |
| 43 | Balance caps and ability styles: an ability item's `variant` bits are its style (shared rules), knob 44 `heal_cap` |
| 44 | Realm names without "Nexus" (the name list is shared); forge Scrap (`workshop::OP_SCRAP`, `scrap_yield`) |
| 45 | Tiers T7-T10 and Untiered: the `Gear` tier byte (bits 56-63), new item names and prices, permadeath at any level, minimap danger edges (`terrain::DANGER_EDGES`). Admin give-item arg is id + tier byte << 8 |
| 46 | Insurance Agent (`ACT_INSURE` 8, `Command::Insure`); `S_INV` adds the Elixir of Fortune seconds (u16) and insured items (count, Gear each) after the elixirs; item 240 Elixir of Fortune; Fortunate on any slot (max 10%) |
| 47 | `chat::KIND_ANNOUNCE`: server announcements (admin, update heads-up) go across the top of the view once, never into chat; not replayed to joiners |
| 48 | Training dummies: `S_DPS` (0x25, `lw_shared::dummy::Meter`), chat `/dps` |
| 49 | Admin panel tools: `AD_RENAME` 14, `AD_SET_ADMIN` 15, `AD_SUMMON` 16, `AD_SEND_HOME` 17, `AD_KNOB` 18, `AD_BOOST` 19, `AD_RESET` 20, `AD_DUNGEON` 21; `S_ADMIN` adds an admin flag per player, the admin list, where the admin stands (name, count, cap) and bots online |
| 50 | Item ids 11 bits (page in `Gear` bits 61-63, tier byte five bits), class 4 bits in a character record (health 4), roster weapon as a whole plain `Gear`, admin give-item arg `item::short_code`  Also (same protocol, unreleased): `ACT_GATHER` 9 (`Command::Gather`), `S_GATHER` 0x26 (`lw_shared::gather::View`), workshop ops `OP_SMELT` 7 and `OP_TOOL` 8, item ids on page 2 (resources 0x201.., pickaxes 0x220.., rods 0x228..). |
| 51 | Character record: class in five bits (32 ids; health 4, class 5, shots 2, aim 5). Classes 12-21, `Ability::blink`, ability families 12-20 at `item::ABILITY4` |
| 52 | No wire change: status ids 21-25 (Stasis, Invulnerable, Petrified, Unstable, Darkness), `status::aim` for Unstable volleys, shots with `armor_pierce` / `passes_cover`, Mage's Banish gives Stasis |
| 53 | No wire change: status ids 26-29 (Confused, Blind, Drunk, Hallucinating), `status::steer` (Confused, predicted), shot paths `loop` and `orbit`, delay and limits on `accel` and `curve`, knobs `combat_regen` / `combat_secs` (per-class knob indices move up by two), dev shot field `path_c` |
| 54 | Devices: entity ids `0x7C00`+ are devices (`DEVICE_BASE` + slot), record bits = health in 31sts, kind (7 bits), armed (bit 12); a removed device is a zero-health record. Volley flag `VF_DEVICE` (0x80): fired by a device, never matched to the receiver's own cast. world.json `devices` is part of the content hash |
| 55 | Snapshot head 52 to 57 bytes: the status mask is 64 bits (high half at byte 52), the player's form at byte 56 (0 none, else row + 1 of world.json `forms`). Status ids 30-33 (Time Locked, Temporal Slow, Banished, Hexed). A form with its own attack is sent as a volley event with `VF_DEVICE` and does not move the attack counter |
| 56 | No wire change: shots may `chain` (each jump is a one-bullet volley event with `VF_DEVICE`), abilities may be held and released (`class::charge_step`, predicted by the client) |
| 57 | No wire change: shot path `beam` (a line, not bullets; clients draw it and stop nothing on it), device motion `seek` (homing), shipped device row `seeker` |
| 58 | No wire change: status id 34 (Poisoned); player shot 16 `chain-bolt`; class abilities rebuilt on the shared primitives (phase 3 first pass: thrown grenade, drain per enemy, cleanse, decoy, chain lightning, hold-and-release star, wisp, forms) |
| 59 | No wire change: device rows may leave other devices when they go off (`leaves`), a pulse first beats the tick after placing; ability styles rebuilt for Soldier (Cluster Bomb, Sentry, Incendiary), Archer (Seeker, Snare trap), Paladin (aura devices), Mage (Time Locked, Temporal Slow), Summoner (three minion kinds). |
| 60 | A monster record's three facing bits, sent without the target bit, now also carry an encounter state: 1 shielded, 2 untouchable, 3 enraged, 4 staggered (0 idle and 7 stunned as before); the facing is not sent while one lasts. Enemy rows gain `enrage`, `bullet_budget`, and per phase `guard_secs`, `shield`, `adds`, `hazard`; moves `flee`, `charge`, `blink`; aims `fixed`, `random`. Devices may belong to a monster (hazards). |
| 61 | No wire change: dungeon 10 `quarantine-sector` (tier 4) with six new enemy rows (kinds 89-94) and device row `infection-pool`; an ordinary dungeon's `elites` now stand as minibosses halfway through. |
| 62 | No wire change: dungeon rows gain `danger` (1-20; health, damage and Defence of everything inside go by it, `tier` stays 1-10 for loot, keys and experience); dungeons 11 `dead-observatory` (danger 12) and 12 `convergence` (danger 20); enemy kinds 95-108; shot `star-orbit`; device `rift-tear`. Patient Zero rewritten to Austin's three-stage outline. |
| 63 | Dungeon objectives: device rows gain `objective_secs`, dungeon rows `objective` (`device`, `count`); `S_GATHER`'s node kind 9 (`gather::OBJECTIVE`) is an objective being set right (same message, same interact key, `ACT_GATHER` now also sent inside dungeons). Devices `containment-control`, `observatory-instrument`. |
| 64 | Weapon families: four new families (ids 0x1A0-0x1BF), shots `axe-cleave`, `hammer-smash`, `scythe-sweep`, `shotgun-pellet` (player shots 17-20), a class may wield more than one family (`item::WEAPON_ALSO`); a weapon of another family than the class's own fires the family's pattern and its volleys are sent as events (plain `VF` flags, no `VF_DEVICE`), which the wielder's client matches to its own like a cast; an old Blade id reads as the Sword of its tier; a weapon's several shots with no spread fly together instead of as a ring (staffs) |
| 65 | No wire change: untiered items count as T8 (abilities T6) where a tier means strength (`item::UT_POWER`); untiered rings (id 0x1C0, tier byte = which); 80 set pieces as untiered items; equipment sets (`world.json` `sets`, `shared/src/set.rs`): cumulative thresholds of stats, weapon damage and a proc that leaves a device; 18 `set-*` device rows |
| 66 | No wire change: ores, ingots, coal and fish are tradeable on the Market by the stack (`town::tradeable`, `town::plain` gives the bare resource id; offers take from and collect into the pack's stacks); buy limit 2,000 |
| 67 | No wire change: `workshop::BREWS` grows to eight rows; rows 4-7 are cooked from fish (`OP_BREW` with `a` 4-7 takes fish from the pack: common = the first four kinds, fine = the last four) |
| 68 | `S_LEGACY` (0x27): the account's permanent record, sent for each `ACT_RECORD` (10) the client's Record window makes: `items (u16) x (design u32, count u16), bosses (u16) x (kind u8, count u32), dungeons (u16) x (index u8, count u32), mastery (u32 x class count)` |
| 69 | No wire change: untiered rings 21-40 (the shared rings) are item id 0x1C1 with the tier byte counting from 0 (`item::UT_RING_ID_2`); 36 untiered armours and twelve shared sets added (`UT_ITEMS` 171 rows, items.json 658 designs) |
| 70 | No wire change: sets may have one piece (an item's own effect), thresholds may give effects (`set::FX_NAMES`), procs may be `on: hit`, every worn set keeps its own proc; a proc's device belongs to any worn piece of its set |
| 71 | The inventory message ends with the food eaten: `kind + 1 (u8, 0 none), seconds left (u16)`. `ACT_WORKSHOP + OP_COOK` (9): cook food `a`, `b` of it. Six food items (resource ids 0x217-0x21C, slot `FOOD`); `workshop::BREWS` is four rows again (the fish-into-potions rows of protocol 67 are gone) |
| 72 | Entity records are 9 bytes: the ninth is a monster's kind (`EntityRec::ext`), so a pack may hold 250 enemy kinds (`MAX_ENEMIES`, was 128); the 7 kind bits in `monster_bits` are free. `MAX_DUNGEONS` 64 (was 16): dungeons 0-15 keep key ids 121-136, dungeons 16-63 get key ids 0x240-0x26F (48 new registry rows, 712 designs). No save change; old keys read unchanged (`item::tests::dungeon_keys_keep_their_ids_past_sixteen`). |
| 73 | Telegraphs. A device record's ninth byte is the way it points (heading, 256 steps); a mark device's health field is how far it has filled (1-31). Content: device `mark` and `delay_ticks`, attack `warn`; four `warn-*` device rows appended. Rule change: a telegraphed attack keeps the aim it had when its mark appeared, and its enemy stands still meanwhile. |
| 74 | No wire change: dungeon rows may carry a `loot` table (item key, enemy, odds per thousand), rolled per looter when that enemy dies in that dungeon; the three slice dungeons have theirs. |
| 75 | No wire change. Rule: monster damage past danger 10 climbs 3 a level, not 6. Residents go to a sealed boss's controls instead of shooting it. |
| 76 | No wire change. Rule: only a dungeon's own boss (the last of its cast) clears it; a miniboss with a boss's row no longer opens the exit and closes the instance. Residents aim at what can be hurt first. Content: Quarantine Sector and Convergence tuned on real-damage runs. |
| 77 | No wire change. Rule: support earns loot (healing, buffing or cleansing others, device debuffs, objectives): `config::SUPPORT_*`, `World::support`. |
| 78 | No wire change. Rule: a class's mastery rank adds to its characters' stats (`legacy::MASTERY_REWARDS`: +10 HP, +10 MP, +1 ATT, +1 DEF, +1 SPD by rank 5). |
| 79 | `ACT_WORKSHOP + OP_BLUEPRINT` (10): forge blueprint row `a` (`world.json` `blueprints`) at the Forge. `S_LEGACY` ends with what the account has made: `count (u16) x (design u32, count u16)`; the `legacy=` save text gains a fifth `;` part for it (older saves read as nothing made). Fix: cooking no longer gives a visitor back the herbs and essence it burned. |
| 80 | No wire change. Rule: item statistics are content. A gear row of `items.json` carries `stats` (what the base adds while worn) and, for weapons and abilities, `power` (the tier it counts as for damage); the row wins over the code, so both sides must load the same pack (already checked at the welcome). |
| 81 | No wire change. Rules: a weapon row may carry `pattern` (its own projectile, shot count, spread, rate, damage, reach, piercing; `item::fire_spec`), and such a weapon fires event volleys (`item::fires_as_event`). Three more item effects: `status_resist_pct`, `summon_power_pct`, `equalize_pct` (`set::FX_NAMES`, 13). Nine shots appended to `shots.json`. |
| 82 | No wire change. Rule: five enchantments that trigger on a kill or a hit taken, kinds 80-84 (Bloodlust, Fleetfoot, Ironhide, Vengeful, Reaping; `Effect::OnKill`, `WhenHit`, `KillHeal`). Kinds 72-79 stay blank, kept for the awakened signatures of weapon families 8-15. |
| 83 | No wire layout change; status effect 35 (Warded) now travels in the 64-bit status mask. Rules: `Ability.ward` (absorb shield), `Ability.channel` (hold to channel; the client predicts the cooldown with `class::channel_step` / `cast_wait`), `Ability.recall` (mark and return), set procs `"on": "attack"` (secondary attacks). A step or dash of the caster's own no longer makes them Invincible. |
| 84 | No wire change. Rules: enemy row `stagger` (a stagger meter; shown with `MS_STAGGERED`), a hazard device row with `hp` is hit by players' shots, phase key `becomes` (an enemy form: the entity's kind byte changes mid-fight). Content: stagger meters on four slice bosses; Sentinel Eye and Mending Shrine have health. |
| 85 | No wire change. Rules: Hammer blows pass through enemies (58-80), Scythe 38-56, Bear Form's claws 60% each, and a form's own attack goes by the worn weapon's whole volley. |
| 86 | No wire change. Content rule: Untiered items carry individual strength in their rows (`tools/ut_budgets.py`: tier 8, 9 or 10 by the danger of their source; abilities two under); four class sets adjusted one by one. |
| 87 | No wire change. Rule: gear drops in a dungeon with `danger` over 10 go by that danger (`item::gear_tier_for`: 11-13 T7, 14-16 T8, 17-19 T9, 20 T10; bosses there roll the tier above more often and get no flat +1). |
| 88 | Admin requests `AD_QUARANTINE` 22, `AD_RELEASE` 23, `AD_DISCARD` 24 (target: a player; `arg`: which quarantined copy). Save field `quar=`. Duplicated item copies are quarantined, not re-issued. |
| 89 | Wider content ids, same record sizes. Enemy kind 15 bits: `EntityRec::ext` is the low byte, the seven free bits of `monster_bits` the high (32,768; `MAX_ENEMIES` 32,000). Device kind 9 bits: bits 5-11 and 13-14 of `device_bits` (511 kinds; bit 15 stays `GONE_AWAY`). Shot kind 10 bits: the volley's shot byte and the top two bits of its `who` byte (1,024; `who` keeps six bits). `EventView` is 16 bytes (boss kind u16). A mission's target is u16 (`S_JOURNEY` grows a byte a mission). `S_LEGACY` boss and dungeon keys are u16. `AD_SPAWN` arg is kind (16 bits) then tier; `DV_SPAWN` carries the tier in its text. |
| 90 | No wire change; shared rules. Six Untiered rewards appended (`UT_ITEMS` 172-177: Vial of Black Rot, Event Horizon, Realitybreaker, The Origin, Mantle of Creation, Architect's Seal as shared ring 41), shot `ut-event-horizon` appended, five `effect-*` rows, loot rows on the three slice bosses. The client now draws stack counts on resources and food, and shows gold as short labels in the Market and bank. |
| 91 | Forge plans: item slot `PLAN` (13), ids `0x280 + blueprint row` (`item::PLANS` rows have one). `S_LEGACY` ends with `plans (u16) x design u32`: blueprints learned from a plan. `legacy=` gets a sixth part (hex designs). Blueprint row `kills: 0` = a rare recipe, known only from its plan. |
| 92 | Feats and titles. `S_LEGACY` ends with `title (u8)`: the feat row worn plus one, 0 none; `legacy=` gets a seventh part. `ACT_RECORD` with `a` 1 wears the title of feat row `b - 1` (0 takes it off), refused unless earned. New `S_TITLES` (0x28): `count (u16)`, then `id (u16), title (u8)` for each online player who wears one; sent to everyone when it changes. |
| 93 | Admin testing tools. `AD_GOD` (25): god mode on (`arg` 1) or off for the target. `AD_GIVE` (26): the free shop, design `arg & 0xFFFFF` (`item::DefId`), `(arg >> 20) + 1` of it where it stacks. `S_ADMIN` player flags byte: bit 0 admin, bit 1 god. Save field `god=1`. |
| 94 | Potion of Recall and softcore. Item slot `RECALL` (14), id `0x230`. `C_PLAY` mode `PLAY_NEW_SOFT` (3): a new softcore character. `ACT_MODE` (11): switch this character's mode, once per account. `S_INV` ends with a mode byte after the food: bit 0 softcore, bit 1 the account's switch is used. Save fields `soft=1`, `recall=x,y,tag`; `legacy=` gets an eighth part (1: switch used). |
| 95 | Softcore by Austin's directive and mode multipliers. A softcore death destroys the whole pack and the quick slots (no protected slots, nothing dropped). `ACT_MODE` converts permadeath to softcore only; the `S_INV` mode byte's bit 1 now means "converted"; saved as `soft=2`. 28 new knobs after index 46 (`tune::MODE_BASE`, pages Permadeath and Softcore), so the per-class knobs start at index 75. `S_TITLES` entries are four bytes: id (u16), title (u8), mode (u8: bit 0 softcore, bit 1 converted), and list everyone online. A roster character entry gains a mode byte after its gold (15 fixed bytes). The dead take no second hit (`hurt_character_by`, `hurt_monster`). |
| 97 | World event bosses' own dungeons (Register 3 M5). Dungeon rows may carry `"event": true`; the shop catalogue (shared, computed by client and server) leaves their keys out (`DungeonDef::keyed`). Forge plan ids skip low bytes that are page 0 only (`item::page0_only`: 140-141 and the other stackables): rows 0-11 keep `0x280 + row`, row 12 is `0x28E`, row 13 `0x28F`. Nothing else new on the wire. |
| 98 | Positions in snapshot entity records and volleys are 1/16 tile in a u16 that **wraps** every 4,096 tiles (`wire16`); the receiver reads each as the value nearest its own exact position from the snapshot head (`near16`). Same bytes as before inside 4,096 tiles; no map size limit for what is in view (ARCHITECTURE-SPEC.md 4b stage B). Ground bags in `S_INV` and `S_PORTALS` positions are still absolute. |
| 99 | Minimap teleports (ARCHITECTURE-SPEC.md 4b stage T). New `S_MATES` (0x29), to each player about once a second when it changes: `wait (u8)` seconds until they may teleport again, `count (u8)`, then `id (u16), x (u16), y (u16), flags (u8)` for each friend (bit 0) or clan member (bit 1) out in the same realm, anywhere in it. `x`/`y` are whole tiles in a u16 that wraps every 65,536 (`chat::mate_tile`), read back nearest the receiver's own tile (`chat::near_tile`). Empty when you are not out in a realm. A click on one on the minimap sends `/tp name`, as the friends list already did. |
| 100 | No map-size limits left outside the snapshot (ARCHITECTURE-SPEC.md 4b stage D1). Loot bag positions in `S_INV` and portal positions in `S_PORTALS` are **u32** 1/16 tile (`wire32`), absolute: `BAG_BYTES` 72, `PORTAL_BYTES` 16 (x u32, y u32, dungeon, seconds left, slot, players inside, seed u32). Monster entity ids are named per place (`World::monster_tag`): a realm's monsters from 0 within the realm's block, everything else (dungeon pockets, event bosses, adds) past the largest block, so a world may hold more than 32,768 monsters (35,203 at 200 seats today; ids used to wrap past 32,767). Same record sizes in snapshots. |
| 101 | Twenty danger rings (ARCHITECTURE-SPEC.md 4b stage D2): `terrain::RINGS` 20 in shared code, which client and server both generate the map from, and islands twice as wide (`TILES_PER_ROOT_SEAT` 160), so a client of 100 would draw a different realm. No record changed. Shots `thorn` and `feather` carry pictures. |
| 102 | No Wilderness (Austin, 2026-12-14): the self flag `SELF_COMBAT` (bit 4) is gone and the four bits from `SELF_TP_SHIFT` (4, was `SELF_CALM_SHIFT`) carry the seconds left of the one teleport cooldown, which R home and friend teleports now share (`Character::tp_ready` in the kernel, `TELEPORT_COOLDOWN_SECS` 10). The red ditch is no longer laid, so the shared map changes. |
| 103 | Waystones (ARCHITECTURE-SPEC.md 4b stage D3). `S_MATES` gains `reached (u64)` after `wait`: bit i is set once this character has reached the i-th waystone of the realm it is in (`Terrain::realm_waystones` order; client and server both place them from the realm's seed). New `ACT_WAYSTONE` (12): teleport to waystone `a` of your realm (`Command::Waystone`), if reached there and the teleport cooldown is over. Plazas of road under each waystone change the shared map. |
| 104 | The Broken Vow, Vaela the Heartrender's own dungeon (Register 3 M5): a fifteenth blueprint row, so `item::PLANS` is 15 and the plan id 0x290 (def 656, `plan-forge-plan-15`) reads as a plan. Shared shop and content rules otherwise unchanged. |
| 105 | The Everspring, the Thornmother's own dungeon (Register 3 M5): a sixteenth blueprint row, so `item::PLANS` is 16 and the plan id 0x291 (def 657, `plan-forge-plan-16`) reads as a plan. |
| 109 | Deadman's Crossing (danger 14; `dungeons/resume` branch): a nineteenth blueprint row, so `item::PLANS` is 19 and the plan id 0x294 (def 660, `plan-forge-plan-19`) reads as a plan; a new shot row `ricochet-round` (a boomerang path) for its gunfighters. |
| 110 | Blacksite (danger 15; `dungeons/resume` branch): a twentieth blueprint row, so `item::PLANS` is 20 and the plan id 0x295 (def 661, `plan-forge-plan-20`) reads as a plan; a new shot row `railgun` (a fast piercing slug) for Director Zero. |
| 111 | Broken Hour (danger 16; `dungeons/resume` branch): a twenty-first blueprint row, so `item::PLANS` is 21 and the plan id 0x296 (def 662, `plan-forge-plan-21`) reads as a plan; new shot rows `hour-hand` (a boomerang path) and `second-surge` (starts slow, then accelerates). |
| 112 | Hollow Prison (danger 17; `dungeons/resume` branch): a twenty-second blueprint row, so `item::PLANS` is 22 and the plan id 0x297 (def 663, `plan-forge-plan-22`) reads as a plan. |
| 113 | Reflection (danger 18; `dungeons/resume` branch): a twenty-third blueprint row, so `item::PLANS` is 23 and the plan id 0x298 (def 664, `plan-forge-plan-23`) reads as a plan; a new shot row `mirror-shard` (a boomerang path). |
| 114 | Uncreation (danger 19; `dungeons/resume` branch): a twenty-fourth blueprint row, so `item::PLANS` is 24 and the plan id 0x299 (def 665, `plan-forge-plan-24`) reads as a plan; a new shot row `unmaking` (a curving path). |
| 115 | Forgotten Hamlet (danger 1; `dungeons/resume` branch): a twenty-fifth blueprint row, so `item::PLANS` is 25 and the plan id 0x29A (def 666, `plan-forge-plan-25`) reads as a plan. |
| 116 | Witchmire (danger 6; `dungeons/resume` branch): a twenty-sixth blueprint row, so `item::PLANS` is 26 and the plan id 0x29B (def 667, `plan-forge-plan-26`) reads as a plan; a new shot row `bog-hex` (a weaving path). |
| 117 | Bunker 17 (danger 7; `dungeons/resume` branch): a twenty-seventh blueprint row, so `item::PLANS` is 27 and the plan id 0x29C (def 668, `plan-forge-plan-27`) reads as a plan; a new shot row `bunker-round` (a slower rifle round for enemies). |
| 118 | Crimson Monastery (danger 8; `dungeons/resume` branch): a twenty-eighth blueprint row, so `item::PLANS` is 28 and the plan id 0x29D (def 669, `plan-forge-plan-28`) reads as a plan; a new shot row `crimson-cut` (a slash that hangs, then whips forward). |
| 119 | Integration of the Protocol 107 completion review with the dungeon branch (2026-12-15): no wire field changed, but shared rules the client predicts and shows changed: shot positions and `fire_spec` (piercing re-hits, Riftreaver's shot count, Staff of the Shattered Veil; S37), set rows and effects (five item corrections, Echo Chamber, Prospector, Alchemist, poison chain limits; S35-S36), firearm display names (S33), no Market buy limit (S34), loot configuration fields (S38) |
| 120 | Economy architecture (S48, 2026-12-15): no wire field changed (prices were already 64-bit since 107), but a shared rule did: `town::MAX_PRICE`, the most a Market offer may ask or bid per item, is now the technical limit `i64::MAX / MAX_QTY` (922,337,203,685,477) instead of 2,000,000,000, and the client lets a price be typed up to it. Stock worths keep the old 2B cap as `town::VALUE_CAP`. `items.json` rows may set `"guide"` (an initial Market guide price; none shipped). A server rolled back to 119 reads an offer priced above 2B as closed and hands back what it holds (economy audit finding 10). |
| 121 | Live fixes from Austin's playtest (S54, 2026-12-15): a quick slot may hold the Potion of Recall, as consumable kind 4 (`item::RECALL_KIND`; `item::consumable`, `item::quick_kind_of`, `item::QUICK_KINDS`), so the `S_INV` quick-slot kind byte and the saved quick slots carry a new value; an older client would draw it as a health potion. A server rolled back to 120 empties such a quick slot on load. (Also on this branch, server only: snapshot rows are filed by the entity's real position, so enemies past tile 4,096, every dungeon on a full-sized world, are sent again; no wire change.) |
| 124 | Divine Catalyst (REV-010 candidate `--divine-catalyst`, off): resource kind 28 (`item::RES_CATALYST`, id 0x21D) appended after the foods; `S_WORKSHOP`'s craft byte gains bit 3 (the forge's Divine step takes one). No wire layout change; no save change, no wipe. |
| 126 | Untiered rarity (REV-019 candidate `--ut-rare`, off): `S_WORKSHOP`'s craft byte gains bit 4 (a blueprint uses up its own plan; the Forge's Plans tab shows the plan as a need). No wire layout change; no save change, no wipe. |
| 127 | Market rarity (DR-02 candidate `--market-rarity`, off): `S_WORKSHOP`'s craft byte gains bit 5. Under the flag, equipment listings keep their rarity (`town::listing`, one book per rarity) and enchantments are still wiped. Saved offers are read with their rarity whatever the flag says. No wire layout change: codes were already 64-bit. No save change, no wipe. A rollback to 126 after the flag has been on is refused by `server --rollback-check` (stream A), which the release workflow's rollback path (`build_ref`) runs. Also: material rows price as their stack (D2), and `--uncapped-values` (off). Stream A, same bump (all appended, so older readers skip them): `S_INV` ends with the instance id of each worn and pack slot (u64 x 24, 0 none); `S_TRADE` ends with the bank slots' instance ids (count u8, u64 each); new `S_MARKET_HISTORY` (0x2A, `trade::MarketHistory`): count (u8), then per fill code u64 (as the book keys it, with rarity under the flag), qty u32, price u64 (gold each), flags u8 (bit 0 bought), unix secs u32; sent after each of the player's fills and on `ACT_MARKET_HISTORY` (13), from a bounded in-memory buffer (`Exchange::recent`, 20 per character; a restart starts it empty). |
| 123 | Egg byte (REV-011): `S_WORKSHOP` ends with one more byte after the craft byte, `pet::EggConfig::client_byte` (incubator top in the low nibble, guaranteed-reward egg top in the high one), so the Pets window lists only eggs the Pet Sitter sells and the pass shows capped eggs. Appended: an older reader ignores it; no save change, no wipe. |
| 122 | Status marks (S58 review round 1, REV-001 item 1): after the volleys, `S_SNAP` carries a count byte and up to `MARK_CAP` 120 marks (`write_mark`/`read_marks`): an entity id (u16, monsters with `MONSTER_BIT`) and its statuses as bits of `lw_shared::status::SHOWN` (u32; Slowed, Cursed, Weak, Exposed, Armor Broken, Bleeding, Paralyzed, Poisoned, Stasis, Temporal Slow, Time Locked, Damaging, Armored, Berserk, Healing, Speedy, Inspired). Only entities within 2 cells of you, never yourself (your own statuses stay in the head). The client draws each as a PVFX loop at the feet, one status at a time. Appended bytes only: an older reader ignores them; no save change, no wipe. |
| 129 | Live dungeon editor (EDIT-004): `S_LAYOUT` 0x2B (`LAYOUT_HEAD` 6 bytes: kind, slot, seed u32 LE; then the dungeon id and one edit line per edit, `\n`-joined, each the `Edit::to_line` form). Admin ops `AD_LAYOUT_EDIT` 27 (text: one edit line), `AD_LAYOUT_UNDO` 28 (arg `LAYOUT_LAST` u32::MAX: undo the last change; or `x \| y << 8` to remove the edits covering that tile, only ground edits with `LAYOUT_GROUND` 1<<16, only prop edits with `LAYOUT_PROPS` 1<<17: added before 129 reached players beyond the test server), `AD_LAYOUT_SAVE` 29, `AD_LAYOUT_REVERT` 30 (arg 0: drop unsaved edits; 1: put back the previous save). Server-checked (admins.txt, the instance the admin stands in, `layout::check`, nobody walled in), logged to admin.log. No save change. |
| 130 | Stream B candidates (SB-01..03, all off): `EconConfig::craft_bits` bit 64 = `--forge-f1` (client: Rare to Legendary 1 catalyst, Legendary to Divine 3; only with bit 8, `--divine-catalyst`). Content: dungeon `loot` rows may carry `homes_per_1000` (0-1000; `per_1000` may be 0 only with it), rolled instead of `per_1000` under `--ut-homes`. Server only: `--boss-redistribution` (B+C). Catalyst chance read from its own `CATALYST_PPM`. Telemetry file `coins-by-danger.tsv` (SB-06). No save change. |
| 131 | Austin's D1-D4 (ED-01..04, flags still off): `--forge-f1` catalysts by item tier (`F1_CATALYSTS`: T0-T7 1/2, T8 1/3, T9-T10 2/4, Untiered 3/10; shared rule, the client's forge reads it), catalyst chance x2 at danger 10-15 under F1 (`F1_CATALYST_DANGER_PCT`, server), `BC_OPEN_PCT` 65 and `BC_BOSS_PCT` resized (server). No wire or save change. |
| 132 | Live editor roadmap (DUNG-001, EDIT-007, 2026-12-17): dungeon slots are 64 tiles square (`dungeon::POCKET`, was 40) with the 40-tile generated map (`DEN_SIDE`) `DEN_AT` 12 in from the corner, pitch 88, and the strip as many columns wide as keep the old slot count and Abyss rows (`dungeon::slot_plan`; 5 columns at 150-200 seats, the map 248 tiles wider), so the map's geometry changed (client and server must agree); the Abyss and hideout keep their size. Overlay props may `block` (line form `prop <sprite> <from> x y block`; the tile is laid as `WALL`, `Pocket::solid` keeps the ground drawn under it). No save change: positions inside instances are never saved. |
| 133 | Abyss editing (EDIT-008, 2026-12-17): `S_LAYOUT` and the admin layout ops now work in the Abyss (overlay under its first stage's dungeon id; the whole slot is the map, `corner` its corner). Edit lines accept `home-N` and `spawn N` for N up to 255 and offsets/sizes up to 255 tiles. Gates are never edited; a client laying an Abyss layout reopens the gates the realm state says are open. No save change. |
| 134 | Realm place editing (EDIT-009, 2026-12-17): `S_PLACE` 0x2C (`def u8`, then the place's rows joined by newlines, `PoiDef::rows`), sent to each player on arrival and whenever an admin changes a realm place; clients lay it at every copy and build new islands with it. The admin layout ops (27-30) act on the realm place the admin stands in when not in an instance; edit lines there are `tile <kind\|keep> corner x y w h`. The place legend gains `o p n a l x u` (floor, swamp, snow, ash, lava, cursed, rubble). No save change (places live in `<accounts>/places/`). |
| 135 | Props and camps in realm places (EDIT-010, 2026-12-17): `S_PLACE` lines past the place's rows carry its props and bare areas (`prop <sprite> x y [block]`, `bare x y w h`; `layout::place_lines`); place edits gain `prop`, `bare` and `spawn` (moves a camp; the count never changes). A solid prop's tile is `WALL` on both sides. No save change (places live in `<accounts>/places/`). |
| 137 | Older dungeon rewards candidate (PC-02/PC-04, 2026-12-17): the pack gains seven plan items (`plan-forge-plan-29` .. `35`, defs 670-676; `item::PLANS` 35) and seven blueprint rows marked `candidate`; dungeons may carry `older_loot` rows; the workshop's switch byte (`EconConfig::craft_bits`, `S_WORKSHOP`) uses bit 7 for `--older-dungeon-loot`, so the client hides candidate blueprints while it is off. No message changes shape. |
| 139 | Character select gear (UX-124, 2026-12-18): the roster ends with a block of each character's four worn items (count, then 4 x u64 per character, roster order); decoders treat a missing block as no gear. |
| 140 | Gated boss halls (DUNG-015, 2026-12-18): generated dungeon maps are 52 tiles square (`dungeon::DEN_SIDE`, was 40; `DEN_AT` 6), every style's hall a third bigger each way (`dens::tf`), Convergence on `keep-classic` (style 8: the keep with its old hall size, so its difficulty stays), the Rimefather's Hall cave a `dens` style of its own (the old carver in terrain.rs is gone), and a gate (`Pocket::gates[0]`, `dens::GATE_ROW`) across the one doorway into each hall: client and server must carve the same maps. `S_PORTALS` gains, after the realm states and before the lairs, a byte count and a bit per instance slot of the halls whose gate stands shut (`World::hall_bits`); the client applies its own slot's bit (`Game::reopen_gates`). No save change. |
| 136 | Older dungeons (DUNG-007, 2026-12-17): dungeon styles `stronghold` (6) and `bastion` (7) (`dens::STYLE_IDS`; content `style`), and the `pit` style varies with the opening's seed (well, ledge, side chamber, cracks, pools). Client and server must carve the same maps. `fort`, `keep`, `den`, `warren` and `cave` are unchanged. Content only otherwise (new enemy, skin, device and feat rows appended; content hash). No save change. |
| 141 | Lair bitmap on change (UX-138, 2026-12-18): `S_PORTALS` ends with the lair bitmap only when it differs from the one last sent to that client; clients keep the last bitmap when it is absent. Idle lobby traffic about 4 to 1.2 KB/s. |
| 142 | Reward chest (MON-007, 2026-12-18): the account journey on the wire (`Journey::encode`) appends 24 chest slots of u64 item + u16 count after its old fields; journey op `OP_CHEST_TAKE` (7, a = slot or 255 for all); refusal `REFUSE_CHEST_FULL` (13). Save: the journey line gains a fifth `;` part (`item_hex:count` joined by `/`); older lines load with an empty chest, no migration. |
| 143 | Finite gathering nodes (GATH-011, 2026-12-18): `S_GATHER`'s `gather::View` gains `left` and `cap` (u16 each, what the node has left and held in all; 0 for an objective), so the view is 20 bytes after the op. A working stays `WORKING` a piece at a time (`secs` is a piece's length, `count` the pieces had so far) until the node is empty (`DONE`); `SPENT` now means the node is empty for everyone. Server save: `nodes.tsv` beside the characters (`seed_hex\tx\ty\ttaken`). |
| 144 | Untiered forge by acquisition category (D-BASE-3 candidate `--ut-forge-categories`, off; Austin 2026-12-19 00:16 UTC): `S_WORKSHOP` ends with a second crafting byte after the Pet Sitter byte (`EconConfig::craft_bits2`, bit 0 the flag; none from an older server reads as off). items.json Untiered rows gain `"ut_category"` (accessible, desirable, rare-endgame, exceptional, mega-rare, mythical); with the flag the forge takes `progression::UT_FORGE_BY_CATEGORY` catalysts and that tier's ingots and essence. No save change, no wipe. |
| 145 | Reward chest fix and a 420-slot bank (BUG-010, BANK-001; Austin 2026-12-19 00:33-00:34 UTC): the server's journey action range ends at `journey::OP_LAST` (it stopped at `OP_PASS_BUY` and silently dropped `OP_CHEST_TAKE`). `town::VAULT_MAX` 160 -> 420; `S_TRADE`'s bank slot count and bank id count are u16; bank requests (`TR_VAULT`, `TR_VAULT_SWAP`, `TR_VAULT_WEAR`) carry each slot's high byte in `TradeReq.price` (a in bits 0-7, b in bits 8-15; `TradeReq::bank`), and `town::BANK_FREE` (u16::MAX) means the first free slot. Saves unchanged; existing banks keep their size. |
| 146 | Cheaper tiered low forge steps (D-BASE-3 option 3, candidate `--forge-low-steps`, off; Austin's card 2026-12-19 08:41 UTC): `S_WORKSHOP`'s second crafting byte gains bit 1; with the flag a tiered piece's steps to Uncommon and Rare take `progression::FORGE_LOW_STEP_PCT` of their ingots and essence (at least 1 ingot, essence floor kept). No save change, no wipe. Bit 2 (GPL-05, 2026-12-19, no bump: same bytes, text only) is `--inspired-dmg`, for the Ballad's tooltip; an older client ignores it and an older server sends 0 (the tooltip then names range only). |
| 146 (no bump) | Station and service refusals (QA-02, 2026-12-19): `TradeState.refused`'s reason byte gains values 14-21 and the ranges 64-66 (short of kill material k) and 96-124 (short of resource kind k), `town::REFUSE_*`. Same byte, same place, same layout; a client without them shows "That did not go through", so no bump. |
| 108 | The Hollow Fields, the Hollow Harvester's own dungeon (Register 3 M5; `dungeons/resume` branch): an eighteenth blueprint row, so `item::PLANS` is 18 and the plan id 0x293 (def 659, `plan-forge-plan-18`) reads as a plan. |
| 107 | Market prices are 64 bits on the wire (stability pass): `TradeReq.price` (C_TRADE is 24 bytes), `OfferRec.price` and the quote's bid, ask, last and guide are u64; counts stay u32. `QuoteRec.limit` is `NO_LIMIT` (u32::MAX) for equipment, which has no buy limit since 2026-12-14. The game's cap is still `town::MAX_PRICE` (2B) |
| 106 | The Last Noon, Solgarath's own dungeon (Register 3 M5): a seventeenth blueprint row, so `item::PLANS` is 17 and the plan id 0x292 (def 658, `plan-forge-plan-17`) reads as a plan. |
| 96 | Item values as content and economy telemetry. An `items.json` row may carry `"value"` (gold): `town::default_price` uses it before the code's tables (`code_price`), so the shop, the Market guide and insurance follow. Nothing new on the wire. Server side: `Character.tester` (saved `test=1`), `economy.tsv`. |
