# Gameplay systems

Checked against the code on 2026-12-12 (audit at `8fd6b42`, final pass at protocol 39). Balance numbers live in
`crates/kernel/src/config.rs` and `crates/shared/src/class.rs`; change them there, not inline.

## Controls (defaults)

| Key | Does |
|---|---|
| W A S D | Move (relative to the screen) |
| Mouse / left click (hold), T toggles | Aim / attack (aim assist snaps to the enemy nearest the cursor within 3 tiles; Settings) |
| Right click, or Space | Class ability |
| Space at a portal or station | Use it instead: portal, hideout station, incubator, Market, Shop, Ascendant |
| R | Teleport to Pocket Dim (anywhere; 10 s cooldown after any teleport) |
| C / V / G | Quick slots 1-3 |
| 1-9, 0, -, = | Use pack slots 1-12 (equip, drink, open a key); slots 13-20 unbound by default |
| F | Interact with the item under the mouse (bank in/out, double-click action) |
| Right-click an item | What a double-click does (equip, swap, take off, take loot) |
| Drag an item | It lifts once the mouse moves 5 pixels or the button is held 0.25 s (`ui::Grab`); a quick second click on the same slot is a double-click |
| Right-click a player | Trade (in Pocket Dim) |
| Right-click carried coins | Split them, or offer them on a trade |
| `/dps` | Damage meter at the hideout's training dummies |
| Enter | Chat |
| Q / E, Z, wheel | Turn camera, straighten, zoom (wheel over the minimap zooms it) |
| F3 | Performance panel |
| Esc | Menu: Resume, Settings, Shop (Purchase Gold), Battle pass, Login calendar, Switch character, Log out, Quit |

## Classes (`shared/src/class.rs`)

Eight classes, ids 0-7, **all eight wire slots used** (see [protocol.md](protocol.md)).
Character screen order: `PLAYABLE`.

| Id | Class | Weapon (family) | Ability (item) | Armour | Notes |
|---|---|---|---|---|---|
| 0 | Paladin | Greatsword (shared with DK), throws holy bolts | Mend (Relic): heal nearby + Damaging | Plate | Replaced the old Priest slot |
| 1 | Knight | Sword | Shield Bash (Shield): stunning cone | Plate | |
| 2 | Soldier | Rifle | Frag Grenade (Grenade): thrown (0.6 s flight, 0.8 s fuse), ring of shards, Exposed | Leather | Old Wizard slot; only class with true legs/torso split |
| 3 | Archer | Bow, 3 piercing arrows | Longshot (Quiver): heavy arrow, Paralyzed | Leather | |
| 4 | Sheriff (was Gunslinger; `GUNSLINGER` in code) | Pistol, 2 rounds | Fan the Hammer (Speedloader): 6-round fan, Berserk | Leather | |
| 5 | Death Knight | Greatsword cleave (passes through) | Soul Reap (Skull): ring, Cursed; each enemy struck (up to 3) heals you | Plate | |
| 6 | Hunter | Crossbow, piercing bolts | Bolt Storm (Bolt Case): 5 bolts, Armor Broken | Leather | Renamed from Arbalest (art ids still `class-arbalest`) |
| 7 | Riot Officer | Baton | Shield Charge (Riot Shield): stunning cone, Armored | Plate | Highest HP/DEF |

- **Twenty classes (Austin's roster, 2026-12-13, protocol 51)**: ids 12-21 added, `class::PLAYABLE` is the
  twenty in his order. Class blurbs are his descriptions. Gunslinger is now **Sheriff**; Paladin
  now fights up close (greatsword slash, was a thrown bolt: the Priest has the bolt).

  | id | Class | Weapon (family) | Ability item: what it does | Armour | Reference role | Gap to the reference |
  |---|---|---|---|---|---|---|
  | 12 | Priest | Wand (11, new) | Tome: Prayer, heal + cleanse + Healing | Robe | Priest | none |
  | 13 | Warrior | Sword (shared with Knight) | Helm: War Cry, Damaging to all nearby + Speedy self | Plate | Warrior | none |
  | 14 | Assassin | Dagger (shared with Rogue, Witch) | Poison: burst at the cursor, Poisoned 6 s (25% of the hit a second, past Defence) | Leather | Assassin | none |
  | 15 | Necromancer | Staff (shared with Wizard, Mage) | Skull (shared with Death Knight): Drain, ring at the cursor; each enemy struck (up to 4) heals all near you | Robe | Necromancer | none |
  | 16 | Mage | Staff | Orb: Detonate. The staff builds Hex (0-100) on enemies; the orb's ring at the cursor detonates it, more damage the more Hex, Curse at 50, Petrify at 100 (CLASS-008, 2026-12-18; `class::HEX_*`) | Robe | Mystic | none |
  | 17 | Witch | Dagger | Prism: Mirror Step, blink 7 tiles + Invisible 2 s, a decoy left behind | Leather | Trickster | none |
  | 18 | Sorcerer | Wand | Scepter: Lightning, two bolts that jump to 3 more enemies at 75% each | Robe | Sorcerer | none |
  | 19 | Summoner | Wand | Mace: Summon, a wisp that follows and fights, three at most | Robe | Summoner | one minion kind so far; other maces should summon others (phase 6 items) |
  | 20 | Samurai | Katana (shared with Ninja) | Sheath: Dash, blink 5 tiles + wide cut, Exposed | Plate | Kensei | none |
  | 21 | Druid | Wand | Charm: Wolf Form (8 s); styles Bear Form, Hawk Form (real forms), Serpent (venom ring, Poisoned) | Leather | Druid | forms have no art of their own yet |

  Each has three more styles (`class::ABILITY_STYLES`). `Ability::blink` is new (a step toward
  the cursor that stops at walls). New ability families 12-20 have ids at `item::ABILITY4`
  (0x150-0x19F, stepping round the low bytes the first stackables own); the Wand is weapon
  family 11 (0x140-0x147). Stand-in sprites are Herosmith characters ("hero-*" skins in
  `content::CLASS_SKINS`, 2026-12-14; which one each class wears is in
  [asset-mapping.md](asset-mapping.md)); icons are Claude's picks from Austin's packs
  (`tools/import_class_icons.py`); Sheath icons are made from the Katana pictures
  (`tools/import_derived_icons.py`, no scabbard art in any pack yet).
- **Audit against the reference's maxed stats, all twenty (2026-12-13)**: level-20 average +
  elixirs is now within 15% (or 8 points) of the matching reference class on every stat,
  except: Death Knight DEF 30 (Warrior 25; it is the heavy one), Soldier and Sheriff (no
  match; held near Huntress and Assassin). Fixed by elixir caps: every class reaches about
  300 MP (melee were near 230), WIS caps up for Knight, Soldier, Sheriff, Death Knight, Ninja,
  Druid; Paladin SPD/DEX/VIT up and MP down; Archer DEX 62 -> 52; Warrior ATT 82 -> 76;
  Samurai ATT 76 -> 66; Witch SPD 66 -> 74; Death Knight DEF gain (1,2) -> (0,2).
- **Stat pass 2026-12-13 (against the reference pack's maxed class stats)**: the stat formulas already match it (ATT 0.5 + ATT/50, DEX 1.5 + 6.5 x DEX/75, SPD 4 + 5.6 x SPD/75), so maxed stats (level 20 average + elixirs) were lined up class by class: Wizard ATT 77 -> 62 and WIS 79 -> 62 but HP 569 -> 667 and staff damage (13, 22); Rogue SPD 85 -> 67; Wizard/Bard/Rogue DEF 16 -> 26; Knight DEF 48 -> 44 and Death Knight 45 -> 41, both a little faster (SPD/DEX 39 -> 45). Weapon reach per family already sat within a tile of the reference (sword 4.4, katana 4.8, dagger 5.6, bow 7.5, staff 8.5, bolt 9.6).
- **Added 2026-12-13 (Austin; numbers shaped against the reference pack), ids 8-11**
  (`class::WIZARD`, `NINJA`, `BARD`, `ROGUE`; twelve class ids, four wire bits):

  | Id | Class | Weapon (family) | Ability (item) | Armour | Styles |
  |---|---|---|---|---|---|
  | 8 | Wizard | Staff: two bolts that weave (`staff-wave`), 8.5 tiles | Arcane Burst (Spellbook): ring of sparks at the cursor | Robe | Frost (Slowed), Hexes (Cursed), Force (cone, Weak) |
  | 9 | Ninja | Katana: one cut that passes through, 4.8 tiles | Star Throw (Shuriken): heavy piercing star, you go Speedy | Leather | Shadows (3 stars), Venom (Bleeding), the Wind (Berserk) |
  | 10 | Bard | Bow (the Archer's family): two piercing arrows | Ballad (Lute): allies Inspired | Robe | Vigor (Healing), War (Berserk), Discord (ring, Weak) |
  | 11 | Rogue | Dagger: quick, 5.6 tiles | Vanish (Cloak): Invisible 4 s | Leather | Ambush (Damaging), Smoke (ring, Slowed), Haste (Speedy) |

  Their weapons and abilities are families 8-11 on the second id page (`item::FAMILY3_BASE`
  0x110, sixteen ids a family number). Names are the ones staged in Austin's item viewer;
  icons from his packs (Cloak T0-T8 + UT since 2026-12-14, `tools/import_cloak_icons.py`, tier
  order Claude's proposal). Sprites are Herosmith stand-ins (`content::CLASS_SKINS`, see
  [asset-mapping.md](asset-mapping.md)) until Austin makes theirs. Divine weapons of the new families have no awakened signature yet.
  New status **Invisible** (`status::INVISIBLE`, 20): monsters neither keep nor pick an
  invisible target; bosses see through it.
- **Retired 2026-12-13 (Austin): Hunter and Riot Officer.** Rows 6 and 7 above are kept only
  so old saves read: `class::PLAYABLE` is the six playable classes, crossbows, bolt cases,
  batons and riot shields no longer drop or sell, and saved characters of those classes are
  dropped at load.
- **Equipment families** (`item::WEAPON_FAMILY`, `ABILITY_FAMILY`, `ARMOR_FAMILY`,
  `Item::wearers`): Plate = Paladin, Knight, Death Knight, Riot Officer; Leather = Soldier,
  Archer, Gunslinger, Hunter; Paladin and Death Knight share greatswords. Abilities are one
  family per class. A new class shares gear by pointing at an existing family (no new ids);
  `fits`, drops and tooltips follow. Robe art exists for a future caster armour.
- **Ability styles** (2026-12-13, `class::ABILITY_STYLES`, `STYLE_NAMES`): each class's ability
  item also comes in three other styles (the item's `variant` bits, 1-3; half of ability drops
  are styled), named "<item> of <style>". The worn item's style is the ability
  (`item::worn_ability`, `Character::ability`). Swap mid-fight with the pack keys (1-0, -, =
  equip what is in that slot); the cooldown is the character's, so a swap never resets it.

  | Class | Styles (besides the standard one) |
  |---|---|
  | Paladin | Valor (allies Berserk), Swiftness (allies Speedy), Warding (small heal, allies Armored) |
  | Knight | Bulwark (a shield over all nearby that soaks damage, protocol 83), Rally (short cone, you Berserk), Sunder (cone, Armor Broken) |
  | Soldier | Flashbang (stun + Weak blast), Smoke (you Speedy), Incendiary (bigger blast, Cursed) |
  | Archer | Volley (5-arrow fan), Haste (you Berserk), Snare (heavy arrow, Slowed) |
  | Gunslinger | Execution (one heavy round, Exposed), Quickdraw (3 rounds, you Speedy), Ricochet (ring, Weak) |
  | Death Knight | Dread (ring, Weak), Blood Rite (you Damaging), Grasp (cone, stun + Slowed) |
  | Hunter | Siege Bolt (one huge bolt, Exposed), Barbs (3 bolts, Cursed), Pinning (5 bolts, Paralyzed) |
  | Riot Officer | Taser (one long stun), Hold the Line (allies Armored), Tear Gas (ring, Slowed) |
- **Planned**: Ninja next (needs the class field widened on the wire), then 4-6 more classes;
  deduplicate gear across classes. Do this after the full game loop is done.

## Stats and levels

- Eight stats: HP, MP, ATT, DEF, SPD, DEX, VIT, WIS. Formulas follow RotMG's (ATT 0.5 + ATT/50
  damage multiplier, DEF with a 10% damage floor, SPD, DEX fire rate, VIT/WIS regen). Each class
  has base stats and a random gain range per level (`ClassDef::gain`).
- `MAX_LEVEL` 20. XP to next level `30 x level²` (`config::xp_need`); XP per kill `30 x tier²`
  up to tier 5, then `750 + 200 x (tier-5)`. Residents reach 20 in about 20 min at best.
- **Prestige** (`town::PRESTIGE` pad in Pocket Dim, the Ascendant, `client/src/prestige.rs`,
  `Command::Prestige`): at max level, go back to level 1 with no XP, keep gear, pick one stat
  for good: +1 (+5 for HP/MP, `PRESTIGE_GAIN`), max `PRESTIGE_MAX` 20 picks, per character.
  Saved as `prestige=`. Stats tab shows picks in purple. **The +5 HP/MP reading is Claude's,
  unconfirmed by Austin.** A prestige also wipes the character's elixirs.
- **Elixirs** (stat potions, 2026-12-12): items `item::ELIXIR_ITEM` 232-239, one per stat
  ("Elixir of Health/Magic/Attack/Defense/Speed/Dexterity/Vitality/Wisdom", slot
  `item::ELIXIR`). Double-click (`Command::UseItem`) for +1 to that stat for good (+5 HP/MP,
  `ELIXIR_GAIN` = `PRESTIGE_GAIN`), up to the class's cap `class::ELIXIR_CAP` (per class and
  stat, 5-35; DEF caps low because it is flat damage reduction). Kept in `Character::elixirs`,
  saved as `elixirs=`, sent after the prestige bytes on `S_INV`. Stats tab shows `drunk/cap` in
  teal (gold when full); the tooltip shows the cap for your class. Lost on a permadeath or a
  prestige. Drops: monsters tier >= `ELIXIR_TIER` 6, one kill in `ELIXIR_ODDS` 400 (bosses 10x,
  dungeons x1.5), a random stat, blue bag. Tradeable on the Market (Goods tab, default price
  600, no buy limit); the Shop does not sell them. Icons: `content/sprites/items/elixirs.png`
  from `tools/make_elixirs.py`. Caps and odds are Claude's first pass, open to Austin's tuning.

## Caps (balance pass 2026-12-13)

Austin: no one build may break the game (a Paladin with an enchanted sword and ring outhealed
the last boss standing still), but lucky rolls should still make strong builds. All soft caps
(`class::soft_cap`): full value up to the cap, half past it, never more than half again.

- **Healing per second** (`class::HEAL_CAP_PCT`, `Character::soak`): everything that heals over
  time (Vitality and enchantment regeneration, Healing, life steal, ability heals received, pet
  Mend) draws on a budget of max health a second: Paladin 8%, Death Knight 7%, Knight and Riot
  Officer 6%, the rest 5%. Past it healing counts for a quarter. Potions, Second Wind and town
  are outside it. Dev knob `heal_cap`.
- **Enchantment effects** (`item::effect_cap`), summed over worn items: life steal 6%, mana
  leech 3/hit, HP regen 6/s, MP regen 4/s, damage 40%, fire rate 30%, range 40%, crit 25%,
  stun 20%, execute 60%, slayer 40%, potency 35%, thrift 30%, haste 30%, Attuned 15%, XP 25%,
  loot 40% (each piece rolls at most 10%), each proc 15%, Relative/Convert 30% per stat.
- **Loot drop rate** (Austin 2026-12-13, `Character::loot_pct`): **Fortunate** (enchant 54,
  grades 3/5/8/10%, `item::LOOT_ENCHANT_MAX`) now rolls on any slot, at most 10% a piece; the
  **Elixir of Fortune** (item 240, `item::FORTUNE_ELIXIR`, slot `ELIXIR` kind 8) adds
  `LOOT_BOOST_PCT` 15% for `LOOT_BOOST_SECS` 30 minutes of play (`Character::luck`, ticks; counts
  down only while online; saved as `luck=` seconds; a second one restarts the half hour; HUD
  chip "Fortune Nm"). The rate multiplies ordinary monsters' gear and potion chances and the
  boss's 50% second piece. Drops: replaces a boss's potion one looter roll in
  `FORTUNE_BOSS_ODDS` 25 (world event bosses 4). Worth `town::FORTUNE_PRICE` 150K. Numbers
  past Austin's 10%/15%/30 min are Claude's first pass.
- **Class stat caps** (Austin 2026-12-13, `class::base_cap`, applied in `stats_at`): a class's
  own levelled stats stop at the level-20 value of an average roll, so lucky rolls don't make
  a character overpowered. Gear adds on top in full (no gear stat cap: the earlier `GEAR_CAP`
  is gone), and so do prestige and elixirs (elixirs have their own caps, `ELIXIR_CAP`).
  Enchantment effects and healing per second keep their soft caps.
- **Ability heals**: `(heal + WIS) x Wisdom-past-50 x (100 + 15 x tier)%` (was `heal + 3 x WIS`
  and 20% a tier); Mend every 2 s. Ability damage grows 20% a tier (`class::ABILITY_DMG_PER_TIER`,
  `ABILITY_HEAL_PER_TIER` 15). The item tooltip and comparison say which ("Damage +40%",
  "Healing +30%", both, or "Power" for an ability that does neither; GPL-06, 2026-12-19).

## Combat

- Hit circle 0.34 tiles (`CHAR_HIT_X100` 34); a character's position is the middle of its body.
- **No PvP** (`PVP_ENABLED = false`): shots pass through players. The old 1v1 lock and PvP code
  sits behind the switch.
- **Shot paths** (`shot::Path`, one pure function of the tick for server and client):
  straight, wave (`width`, `period_ticks`, optional `stagger_deg` per bullet), boomerang, accel (`tiles_per_s2`, optional `delay_ticks` and `speed_limit`:
  a top speed when speeding up, a floor when slowing), curve (`deg_per_s`, optional
  `delay_ticks` and `turn_ticks`, then straight on), loop (a figure of eight through the
  muzzle: `size`, `period_ticks`) and orbit (`radius`, `deg_per_s`). Old content flies exactly
  as before. A bullet moving over three quarters of a tile a tick has its whole step checked
  against walls, so nothing fast skips over one. Not built: homing and beams, which need
  bullets that carry state (planned with the phase 2 building blocks).
- **Damage order** is written in ARCHITECTURE-SPEC.md "Damage pipeline" and held by the test
  `the_damage_pipeline_matches_its_written_order` (25,600 cases against a second model).
- A shot in `content/world.json` can carry `"armor_pierce": true` (its damage ignores DEF, for
  players' and enemies' bullets alike) and `"passes_cover": true` (flies through walls). Both are
  flags in the dev client's Projectiles tab. No shipped shot uses them yet (phase 3 and 4 of
  the master audit).
- Every enemy bullet **pierces characters** (groups can't body-block boss fire); each bullet
  hurts each character once (`Character::pierced_by`).
- A player's **piercing bullet strikes each enemy once**: each monster remembers the last 8
  piercing bullets that struck it (`Monster::struck_by`, `config::MON_PIERCE_MEMORY`). Every
  bullet of a piercing volley pierces. Before S37 (2026-12-15) a bullet remembered only two
  monsters, so three overlapping enemies were struck every tick, and only a volley's first three
  bullets pierced (bug B1, combat-investigation.md).
- Firing from `item::fire_spec` (shots, spread, rate, range, pierce), ability cost/cooldown from
  `item::ability_cost` (the worn style's): shared by server and client prediction.
- Weapon looks: `content/world.json` `weapon_fx` rules pick a shot by family, tier, enchantment
  or variant; a look must fly exactly like its family's shot (looks never change balance).
  Other players' shots draw their family default.
- Any teleport (R home, or to a friend or clan member) starts a 10 s cooldown before the next
  (`TELEPORT_COOLDOWN_SECS`, kept on the character in the kernel); 2 s Invincible after any
  teleport. No Wilderness and no fight lock (Austin, 2026-12-14). Waystones: walk up to one to
  unlock it for this realm, then click it on the minimap to teleport there (same cooldown).
- Monsters: aggro only on players they can see; A* pathfinding round walls (`kernel/src/nav.rs`);
  bosses fight only inside their room and regenerate out of combat; monsters don't stack
  (`MON_SPACING`). Dungeon monsters gain +70% HP per extra character inside, up to 10.
- Attack audit rules for `content/enemies.json`: aimed fans narrow enough to step out of or
  with 1.1-tile gaps at 4 tiles; at most 8 bullets/s per ordinary enemy, 40 per boss phase.

- **Chain attacks** (protocol 56). Any shot in `content/shots.json` may carry
  `"chain": {"jumps": 3, "range": 4, "keeps_pct": 75}`: when it strikes an enemy, one new
  bullet leaves that enemy for the nearest living enemy in range that the chain has not
  struck yet and that no wall hides, with `keeps_pct` of the damage and the same on-hit
  effect; up to 5 jumps. Weapons, abilities and devices get it by firing such a shot. A
  piercing shot starts a chain at every enemy it passes through. No shipped shot chains yet.
  Recorded (`kernel/tests/chain.rs`): one arrow, three jumps keeping half, past Defence:
  24, 12, 6, 3 on four enemies in a row and nothing on the fifth.
- **Hold and release** (protocol 56). An ability with `charge: (ticks, percent)` does nothing
  while the key is held and casts when it is let go, with power between 100% and `percent`
  by how long it was held (damage, healing, and the power of what it places). Mana and the
  cooldown are taken on release. Being silenced or running out of mana while holding loses
  the charge. The player sees a ring close in, white when full. No shipped ability uses it yet.

- **Beams** (protocol 57). A shot with `"path": {"kind": "beam", "length": 8, "every_ticks": 6}`
  is a line from where it was fired, cut short by a wall, that stays for the shot's
  `life_ticks` and hits everything on the other side standing in it once every `every_ticks`
  (the first beat comes one beat after it appears, so it can be seen first). `radius` is half
  its width. It works for weapons, abilities, devices and enemies. It does not follow the
  aim after it is fired. No shipped shot is a beam yet. Recorded (`kernel/tests/chain.rs`):
  8 tiles for 1 s: five beats on each of two enemies in line, none on one beyond its end or
  one beside it.
- **Homing** (protocol 57) is a device with `"motion": "seek"` (`speed`, `turn_deg_per_s`,
  `seek_range`): it flies the way it was sent, turns toward the nearest enemy it can see no
  faster than its turn rate, goes off through its `trigger`, and ends at a wall. Shipped row
  `seeker` (placeholder). Recorded: sent 40 degrees wide over 6 tiles, it hit after 25 ticks.

## Class abilities on the shared primitives (phase 3, first pass, protocol 58)

| Class | Ability | Built from | Recorded (`kernel/tests/abilities.rs`, 2026-12-14) |
|---|---|---|---|
| Soldier | Frag Grenade | device `frag-grenade` (thrown, fused burst) | thrown 6 tiles, nothing hurt in the air, then the burst and Exposed |
| Assassin | Poison Vial | status Poisoned (new, id 34) | burst 235, then poison to 270 over 6 s, stops when it wears off |
| Necromancer | Drain | `Ability.leech` 4 | 0 / 1 / 4 enemies counted for none / one / nine struck |
| Death Knight | Soul Reap | `Ability.leech` 3 | more health back when it strikes than when it misses |
| Priest | Prayer | `Ability.cleanse` | Slowed and Bleeding removed, Healing given |
| Warrior | War Cry | statuses | Damaging and Speedy |
| Witch | Mirror Step | blink + device `decoy` left where she stood | decoy within a tile of where she stood, she is 5+ tiles away |
| Sorcerer | Lightning | shot `chain-bolt` (chain 3, 4 tiles, 75%) | 130 on the first enemy, 90 on one behind it |
| Ninja | Star Throw | `Ability.charge` (1.5 s, 220%), `on_hold` Speedy | tap 66, full hold 157, Speedy while held, nothing thrown while held |
| Summoner | Summon | device `wisp-minion` | one wisp per cast, it hurts the enemy |
| Samurai | Dash | statuses | Exposed |
| Druid | Wolf / Bear / Hawk Form | forms `wolf`, `bear`, `hawk` | wolf for 8 s then back |

Unchanged this pass (already matched the directive's direction, or wait for items):
Rogue, Wizard, Mage, Bard, Archer, Knight, Paladin, Sheriff.

### Ability styles on the primitives (phase 3, second pass, protocol 59)

An ability item's style (1-3) swaps the class ability for another. These five classes had
styles that were plain copies of each other; they are now built from devices and the
temporal effects. Recorded 2026-12-14 with a level 1 character against one ordinary monster.

| Class | Style | Built from | Recorded |
|---|---|---|---|
| Soldier | Cluster Bomb ("of Clusters") | device `cluster-bomb`, leaves 3 `bomblet` | 120 from the first burst, 210 once the bomblets went off |
| Soldier | Sentry ("of the Sentry") | device `turret` (15 s, one out) | 120 in 3 s |
| Soldier | Incendiary ("of Fire") | device `fire-bomb`, leaves `scorch` | 222 and Cursed from the blast, 28 more from 2 s of fire |
| Archer | Seeker ("of Seeking") | device `seeker` (homing) | 88, fired a quarter turn off target |
| Archer | Snare ("of Snares") | device `snare-trap` where you aim | 34 and Slowed when stepped on |
| Paladin | Valor | device `valor-aura` (follows, 8 s) | followed 9.7 tiles, Berserk kept up |
| Paladin | Warding | device `warding-aura` | 34 health back in 2 s, Armored |
| Mage | Stillness | status Time Locked (2 s) | given |
| Mage | Slow Time ("of Slowing") | status Temporal Slow (6 s) | given |
| Summoner | Swarm | device `swarmling` (5 out) | 116 in 3 s with five out |
| Summoner | Guardian | device `guardian` (taunts, Armors allies, 1 out) | one out at most |
| Summoner | Hunger | device `leech-wisp` (fights and mends, 2 out) | 42 in 3 s with two out |

Replaced: Soldier's Flashbang and Smoke, Archer's Haste, Mage's Frenzy. Items already held
keep their style number, so a "Grenade of Blinding" is now a "Grenade of Clusters".
Unchanged: Paladin's Swiftness, Archer's Volley, Mage's Curse, and the other classes' styles.

Monsters now really lose health to Bleeding (15% of the hit that caused it, each second,
through Defence) and Poisoned (25%, past Defence); before this Bleeding did nothing to them.
The strongest hit counts, they do not add up, and the kill is credited to whoever caused it.
A poisoned player loses 10 HP a second, never the last point.

All numbers here are Claude's placeholders for Austin to tune.

### Shields, channels, mark-and-return, secondary attacks (protocol 83)

The last four ability primitives of the directive's section 4.4, as fields of an ability
row (`class::Ability`) or of an item's effect row, never as code for one class:

| Primitive | Field | Rule | First user | Recorded in tests |
|---|---|---|---|---|
| Absorb shield | `ward` (tenths of a second) | The heal number is not healed: it stands in front of the health of everyone the ability reaches, as the effect Warded (id 35). Damage empties the shield first; the effect ends with the shield or its time. Shields do not add up, the larger stays. Shielding someone else earns support points. | Knight, Bulwark | shield of 100 + Wisdom on all within 4 tiles for 6 s |
| Hold to channel | `channel` (ticks between casts) | While the key stays down it casts again on that beat, paying each time; the cooldown starts when the key is let go; out of mana it stops. `on_hold` is given while it runs, and a harmful one is named in the ability's text ("you are Slowed"; GPL-09, test `ability_text_names_what_it_does`). | Sorcerer, Storm; Bard, Song of Vigor | Storm: 64 for a tap, 576 over three seconds held for 126 mana, Slowed meanwhile; Song: 73 health over three seconds |
| Mark and return | `recall` (tenths of a second) | A step (`blink`) leaves a mark where the caster stood. A fresh press while it lasts steps back, free, even during the cooldown; holding the key does not. Only within 14 tiles of the mark. | Witch, Shadow Step (4 s); Samurai, Gale (3 s) | both return to the exact tile |
| Secondary attack | set proc `"on": "attack"` | Every so many weapon volleys the item leaves its device where the wearer stands, at a share of the weapon's average hit. | Moonless Blade (a ring of six cuts every 5th cut, 60%), Thunderstrike (four jumping bolts every 6th, 60%), Frontier Justice (a ring of eight rounds every 6th shot, 50%); devices `secondary-*` | each fires on exactly the volley it names |

Fixed with it: a step or dash of more than three tiles counted as "arriving somewhere new"
and made the caster Invincible for two seconds, so Gale (2 s cooldown) could keep a Samurai
untouchable for good. A step of one's own no longer does that; portals and recalls still do.

Not seen on screen: the shield has no bar of its own (only the Warded effect icon), the mark
is not drawn, and the dash back is not predicted by the client (the server moves you, as
with every step). All numbers are Claude's first picks.

### Three builds per class, measured on whole power (`kernel/tests/builds.rs`, protocol 86)

For every playable class: **tiered** (tier 10 of its own family, ability and armour, with a
tier-5 health ring, and again with a tier-5 attack ring), its **class set** (four Untiered
pieces), and **another family** (the first other weapon family it wields at tier 10, the
ability item in its second style, and a shared set's ring and armour). Level 20, every
elixir drunk, ten seconds of weapon and ability on targets that cannot die: one at 2.5
tiles, then a block of six. An ability that steps or puts the target in Stasis is not
pressed. "Bullets stood" is health over what Defence leaves of a 100-damage bullet.
"Whole power" is the mean of the two damage shares times the share of bullets stood, as a
square root, against the health-ring tiered build.

| Class | Build | Wears | Health | Defence | Bullets stood | One target | Six targets | Whole power |
|---|---|---|---|---|---|---|---|---|
| Rogue | Tiered, health ring | tier 10 Dagger, Vanish | 1038 | 40 | 17.3 | 23978 | 23978 | 100% |
|  | Tiered, attack ring |  | 718 | 40 | 11.9 | 27537 | 27537 | 88% |
|  | Class set | The Unseen | 718 | 40 | 11.9 | 28891 | 29779 | 91% |
|  | Other family | tier 10 Crossbow, Ambush, Riftwalker | 718 | 37 | 11.3 | 18602 | 37204 | 87% |
| Wizard | Tiered, health ring | tier 10 Staff, Arcane Burst | 986 | 34 | 14.9 | 28930 | 66602 | 100% |
|  | Tiered, attack ring |  | 666 | 34 | 10.0 | 31924 | 69628 | 85% |
|  | Class set | The Last Astronomer | 666 | 32 | 9.7 | 30452 | 70572 | 83% |
|  | Other family | tier 10 Wand, Frost Burst, Bloodbound | 666 | 32 | 9.7 | 25019 | 50311 | 72% |
| Priest | Tiered, health ring | tier 10 Wand, Prayer | 986 | 34 | 14.9 | 17101 | 17101 | 100% |
|  | Tiered, attack ring |  | 666 | 34 | 10.0 | 19255 | 19255 | 87% |
|  | Class set | The Forgotten Saint | 846 | 32 | 12.4 | 15110 | 15110 | 85% |
|  | Other family | tier 10 Staff, Grace, Prospector | 746 | 32 | 10.9 | 19755 | 19916 | 92% |
| Warrior | Tiered, health ring | tier 10 Sword, War Cry | 1265 | 51 | 25.8 | 28332 | 28332 | 100% |
|  | Tiered, attack ring |  | 945 | 51 | 19.2 | 31701 | 31701 | 91% |
|  | Class set | The Iron Legion | 1145 | 51 | 23.3 | 31162 | 31162 | 99% |
|  | Other family | tier 10 Axe, Fury, Survivor | 1025 | 57 | 23.8 | 27064 | 161414 | 175% |
| Assassin | Tiered, health ring | tier 10 Dagger, Poison Vial | 1030 | 40 | 17.1 | 33117 | 49172 | 100% |
|  | Tiered, attack ring |  | 710 | 40 | 11.8 | 36678 | 52733 | 86% |
|  | Class set | The Black Plague | 770 | 37 | 12.2 | 33245 | 47039 | 83% |
|  | Other family | tier 10 Katana, Venom, Nullguard | 970 | 50 | 19.4 | 39607 | 195318 | 171% |
| Necromancer | Tiered, health ring | tier 10 Staff, Drain | 986 | 34 | 14.9 | 25559 | 47532 | 100% |
|  | Tiered, attack ring |  | 666 | 34 | 10.0 | 28079 | 50072 | 85% |
|  | Class set | The Pale Shepherd | 746 | 32 | 10.9 | 22655 | 42608 | 80% |
|  | Other family | tier 10 Scythe, Dread, Astral Conductor | 666 | 32 | 9.7 | 25637 | 271765 | 148% |
| Mage | Tiered, health ring | tier 10 Staff, Banish | 986 | 34 | 14.9 | 20690 | 20836 | 100% |
|  | Tiered, attack ring |  | 666 | 34 | 10.0 | 23600 | 23766 | 87% |
|  | Class set | The Timekeeper | 726 | 33 | 10.8 | 20586 | 20730 | 84% |
|  | Other family | tier 10 Wand, Stillness, Iron Vanguard | 946 | 48 | 18.1 | 19431 | 29415 | 119% |
| Witch | Tiered, health ring | tier 10 Dagger, Mirror Step | 1030 | 40 | 17.1 | 28424 | 28424 | 100% |
|  | Tiered, attack ring |  | 710 | 40 | 11.8 | 31985 | 31985 | 88% |
|  | Class set | The Hollow Coven | 790 | 37 | 12.5 | 26981 | 26981 | 83% |
|  | Other family | tier 10 Wand, Shadow Step, Wild Hunt | 710 | 37 | 11.2 | 29583 | 29583 | 82% |
| Sorcerer | Tiered, health ring | tier 10 Wand, Lightning | 986 | 34 | 14.9 | 27418 | 43434 | 100% |
|  | Tiered, attack ring |  | 666 | 34 | 10.0 | 29583 | 45599 | 84% |
|  | Class set | The Living Storm | 666 | 32 | 9.7 | 28199 | 57989 | 87% |
|  | Other family | tier 10 Staff, Storm, Soulbound | 666 | 32 | 9.7 | 23315 | 31366 | 71% |
| Ninja | Tiered, health ring | tier 10 Katana, Star Throw | 1112 | 43 | 19.5 | 35668 | 186476 | 100% |
|  | Tiered, attack ring |  | 792 | 43 | 13.8 | 39426 | 207954 | 88% |
|  | Class set | The Silent Moon | 852 | 40 | 14.2 | 34581 | 205248 | 86% |
|  | Other family | tier 10 Dagger, Shadow Stars, Revenant | 792 | 40 | 13.2 | 46530 | 85018 | 76% |
| Bard | Tiered, health ring | tier 10 Bow, Ballad | 1030 | 34 | 15.6 | 13308 | 26616 | 100% |
|  | Tiered, attack ring |  | 710 | 34 | 10.7 | 15304 | 30608 | 88% |
|  | Class set | The Last Ballad | 710 | 32 | 10.4 | 15031 | 30062 | 86% |
|  | Other family | tier 10 Crossbow, Song of Vigor, Mechanist | 710 | 36 | 11.0 | 14184 | 28050 | 86% |
| Summoner | Tiered, health ring | tier 10 Wand, Summon | 986 | 34 | 14.9 | 21288 | 21288 | 100% |
|  | Tiered, attack ring |  | 666 | 34 | 10.0 | 23874 | 23874 | 87% |
|  | Class set | The Otherworldly Pact | 726 | 34 | 11.0 | 26609 | 26609 | 95% |
|  | Other family | tier 10 Staff, Swarm, Alchemist | 666 | 49 | 13.0 | 31275 | 34114 | 115% |
| Samurai | Tiered, health ring | tier 10 Katana, Dash | 1231 | 50 | 24.6 | 21648 | 123123 | 100% |
|  | Tiered, attack ring |  | 911 | 50 | 18.2 | 24497 | 139330 | 91% |
|  | Class set | The Exiled Shogun | 971 | 46 | 17.9 | 22889 | 129950 | 87% |
|  | Other family | tier 10 Greatsword, Gale, Riftwalker | 891 | 46 | 16.5 | 30267 | 147675 | 93% |
| Druid | Tiered, health ring | tier 10 Wand, Wolf Form | 1035 | 41 | 17.5 | 21162 | 21586 | 100% |
|  | Tiered, attack ring |  | 715 | 41 | 12.1 | 24166 | 24650 | 89% |
|  | Class set | The First Wild | 935 | 41 | 15.8 | 18653 | 18839 | 88% |
|  | Other family | tier 10 Staff, Bear Form, Bloodbound | 715 | 38 | 11.5 | 12221 | 36111 | 85% |
| Soldier | Tiered, health ring | tier 10 Rifle, Frag Grenade | 1029 | 43 | 18.0 | 24031 | 52409 | 100% |
|  | Tiered, attack ring |  | 709 | 43 | 12.4 | 26543 | 54937 | 85% |
|  | Class set | The Black Division | 919 | 44 | 16.4 | 29559 | 61684 | 104% |
|  | Other family | tier 10 Shotgun, Cluster Bomb, Prospector | 789 | 40 | 13.1 | 25028 | 54328 | 86% |
| Sheriff | Tiered, health ring | tier 10 Pistol, Fan the Hammer | 994 | 41 | 16.8 | 31932 | 46866 | 100% |
|  | Tiered, attack ring |  | 674 | 41 | 11.4 | 34974 | 50309 | 85% |
|  | Class set | The Last Lawman | 674 | 39 | 11.0 | 40515 | 61198 | 91% |
|  | Other family | tier 10 Rifle, Execution, Survivor | 774 | 48 | 14.8 | 23719 | 23719 | 74% |
| Archer | Tiered, health ring | tier 10 Bow, Longshot | 994 | 41 | 16.8 | 25708 | 76450 | 100% |
|  | Tiered, attack ring |  | 674 | 41 | 11.4 | 27865 | 83658 | 85% |
|  | Class set | The Last Hunt | 674 | 38 | 10.8 | 27553 | 83246 | 83% |
|  | Other family | tier 10 Crossbow, Volley, Nullguard | 934 | 51 | 19.0 | 22528 | 65588 | 99% |
| Knight | Tiered, health ring | tier 10 Sword, Shield Bash | 1260 | 64 | 35.0 | 24171 | 28721 | 100% |
|  | Tiered, attack ring |  | 940 | 64 | 26.1 | 26879 | 31429 | 90% |
|  | Class set | The Eternal Bastion | 1180 | 76 | 49.1 | 23570 | 28036 | 117% |
|  | Other family | tier 10 Hammer, Bulwark, Astral Conductor | 920 | 60 | 23.0 | 15920 | 109489 | 120% |
| Paladin | Tiered, health ring | tier 10 Greatsword, Mend | 1129 | 51 | 23.0 | 22224 | 22224 | 100% |
|  | Tiered, attack ring |  | 809 | 51 | 16.5 | 25653 | 25653 | 90% |
|  | Class set | The Ashen Crusade | 869 | 58 | 20.6 | 23991 | 29691 | 103% |
|  | Other family | tier 10 Sword, Valor, Iron Vanguard | 1069 | 63 | 28.8 | 24485 | 24772 | 117% |
| Death Knight | Tiered, health ring | tier 10 Greatsword, Soul Reap | 1270 | 50 | 25.4 | 33734 | 155964 | 100% |
|  | Tiered, attack ring |  | 950 | 50 | 19.0 | 37454 | 174396 | 91% |
|  | Class set | The Fallen King | 1030 | 49 | 20.1 | 33576 | 152695 | 88% |
|  | Other family | tier 10 Scythe, Dread, Wild Hunt | 930 | 46 | 17.2 | 24892 | 280963 | 92% |

Read as measured:
- **A correction.** An earlier note here said every class set costs about 300 health
  because Untiered armour counted as tier 8. That was wrong about the cause: the 300 is the
  tier-5 health ring the tiered build wore (+320 health) where a set wears its own ring.
  Against the tiered build with an attack ring, the like-for-like yardstick, most sets were
  already within a few points.
- Untiered items no longer all count as tier 8 (see "Untiered power budgets" under Items).
  After that and four small changes made set by set (Hollow Coven +80 health at two pieces,
  Black Plague +60 at three, Timekeeper +60 at two, Black Division's Overkill 80% to 60%),
  every class set sits between 80% and 117% whole power, and within about five points of
  its class's attack-ring build except the three plate sets, which stand well above it on
  Defence (Eternal Bastion 117%: 49 bullets stood).
- What this table cannot see, and so undersells: healing and shields given to others, crowd
  control (Hollow Coven's hex, Timekeeper's Stasis), on-kill effects (Black Plague: nothing
  dies here), mobility, mana efficiency. Those need the party runs and a person.
- A weapon that passes through enemies scores very high on six targets (Axe, Katana,
  Greatsword, Scythe, Hammer); read the two damage columns, not only the last one.
- The test only refuses a build under 60% whole power. Nothing here was played by a person.

### Weapon families where they differ (`kernel/tests/families.rs`, protocol 85)

Austin's integration review 2: a family is judged on more than one held target. Level 20,
tier 10 weapon, every elixir, ten seconds of held fire, aimed at the target with no lead:
one target at 1.5 and at 5.5 tiles, a block of six (2 to 3 tiles away, a tile apart), one
armoured target (Defence 40), one crossing the line of fire at 3 tiles a second, and a
boss-sized one at 3 tiles.

| Class | Weapon | Near 1.5 | Far 5.5 | Group of six | Armoured | Moving | Boss | Volleys |
|---|---|---|---|---|---|---|---|---|
| Warrior | Sword | 22762 | 0 | 22762 | 20602 | 22264 | 22762 | 55 |
| Warrior | Axe | 22712 | 0 | 134083 | 18792 | 12259 | 22314 | 49 |
| Warrior | Greatsword | 24981 | 0 | 122259 | 20061 | 13872 | 24414 | 41 |
| Knight | Sword | 17346 | 0 | 17346 | 15186 | 16966 | 17346 | 55 |
| Knight | Hammer | 15873 | 0 | 108537 | 15873 | 14926 | 15444 | 33 |
| Paladin | Greatsword | 17857 | 0 | 17857 | 15457 | 17514 | 17857 | 61 |
| Paladin | Sword | 20011 | 0 | 20011 | 17611 | 19626 | 20011 | 61 |
| Paladin | Hammer | 17688 | 0 | 123283 | 17688 | 17688 | 17688 | 37 |
| Death Knight | Greatsword | 29964 | 0 | 149244 | 24804 | 16468 | 29964 | 44 |
| Death Knight | Scythe | 15469 | 14694 | 203627 | 13949 | 15103 | 15103 | 38 |
| Death Knight | Sword | 23588 | 0 | 23222 | 21268 | 23222 | 23222 | 58 |
| Necromancer | Staff | 21372 | 20680 | 21372 | 16012 | 20908 | 21372 | 68 |
| Necromancer | Scythe | 19054 | 18249 | 247963 | 17294 | 18679 | 18679 | 44 |
| Soldier | Rifle | 19058 | 18625 | 19058 | 13738 | 18931 | 18931 | 134 |
| Soldier | Shotgun | 20955 | 0 | 34993 | 22495 | 10925 | 20751 | 63 |
| Sheriff | Pistol | 22072 | 21694 | 22072 | 13192 | 21797 | 21900 | 111 |
| Sheriff | Rifle | 16558 | 16282 | 16558 | 11518 | 16558 | 16558 | 127 |
| Sheriff | Shotgun | 20811 | 0 | 34685 | 22085 | 10983 | 20811 | 64 |
| Archer | Bow | 18294 | 17766 | 60516 | 10494 | 12724 | 18294 | 66 |
| Archer | Crossbow | 12624 | 12624 | 25248 | 11064 | 12624 | 12624 | 40 |
| Bard | Bow | 13464 | 13124 | 26616 | 7384 | 12661 | 13308 | 76 |
| Bard | Crossbow | 11869 | 11633 | 23502 | 10029 | 11633 | 11633 | 46 |
| Rogue | Dagger | 24016 | 23224 | 23798 | 20176 | 23798 | 23798 | 96 |
| Rogue | Crossbow | 14204 | 13927 | 28408 | 12124 | 14204 | 14204 | 53 |
| Assassin | Dagger | 28476 | 27536 | 28217 | 24636 | 28217 | 28217 | 96 |
| Assassin | Katana | 30354 | 29355 | 171069 | 26874 | 30053 | 30053 | 87 |
| Ninja | Katana | 30256 | 29041 | 168314 | 26896 | 29857 | 29857 | 84 |
| Ninja | Dagger | 27652 | 26747 | 27385 | 23972 | 27385 | 27385 | 92 |
| Samurai | Katana | 21648 | 20913 | 123123 | 19008 | 21648 | 21648 | 67 |
| Samurai | Greatsword | 28389 | 0 | 139551 | 22389 | 15332 | 27876 | 50 |
| Mage | Staff | 20836 | 20222 | 20836 | 14596 | 20191 | 20836 | 79 |
| Mage | Wand | 17895 | 17393 | 17895 | 14775 | 17656 | 17895 | 79 |
| Priest | Wand | 17101 | 16837 | 17101 | 14421 | 16837 | 17101 | 68 |
| Priest | Staff | 19916 | 19272 | 19916 | 14556 | 19484 | 19916 | 68 |
| Druid | Wand | 19369 | 18928 | 19164 | 16049 | 19164 | 19164 | 83 |
| Druid | Staff | 22613 | 21938 | 22500 | 16086 | 22500 | 22500 | 83 |
| Druid | Wand, bear form | 27126 | 0 | 27126 | 19206 | 0 | 0 | 67 |
| Druid | Staff, bear form | 31671 | 0 | 31671 | 23751 | 0 | 0 | 67 |

What it showed, and what protocol 85 changed:
- **Bear Form** was three claws at 140% of the whole weapon each: 63,420 with a wand at
  arm's length, over three times the wand itself. Each claw is 60% now (27,126 with a wand:
  1.4 times the weapon, only inside 2 tiles, slower, +12 Defence). A form's own attack also
  goes by the worn weapon's whole volley, so a staff (two bolts) is worth as much to a claw
  as a wand; before, a staff made the bear weaker than no form at all.
- **Hammer** was worse than a sword everywhere, armour included (14,293 against 15,186 on
  Defence 40). Its blow now passes through enemies and does a little more (58-80): still
  under a sword on one soft target, ahead on armour and six times it on a group.
- **Scythe** does half a greatsword's damage to one target but reaches 5.5 tiles, where a
  greatsword does nothing, and is the best weapon here against a group. Raised a little
  (38-56); the trade is kept.
- Left as found, for the balancing pass: a Sword has no group value (it does not pass
  through) and wins only on moving targets; the trial pair Assassin + Katana beats the
  dagger everywhere; multi-shot bows lose most to armour.

Before the change: | Knight | Hammer | 14293 | 0 | 14293 | 14293 | 13434 | 13905 | 33 | | Death Knight | Scythe | 13822 | 13125 | 181858 | 12302 | 13491 | 13491 | 38 | | Druid | Wand, bear form | 63420 | 0 | 63420 | 55500 | 0 | 0 | 67 | | Druid | Staff, bear form | 36987 | 0 | 36987 | 29067 | 0 | 0 | 67 |

Not measured here: survivability (that is the build's, see the table above), ability and
equipment synergy beyond Bear Form, enemies that shoot back. All numbers are provisional.

## Devices (`shared/src/device.rs`, `kernel/src/devices.rs`, `content/world.json` `devices`)

One system for everything a character leaves standing in the world (phase 2 of the
directive). A device is a content row made of optional parts:

| Part | Keys | What it does |
|---|---|---|
| Body | `life_ticks`, `hp` (0: nothing can hit it), `radius`, `limit` (per owner), `keeps`, `skin` or `color` | How long it lasts, whether enemy bullets wear it down, how many one owner may have |
| `motion` | `fixed`, `follow` (+ `follow` tiles), `thrown` (+ `flight_ticks`), `seek` (+ `speed`, `turn_deg_per_s`, `seek_range`) | Stays, walks after its owner, flies to where it was thrown and does nothing until it lands, or homes in on the nearest enemy |
| `taunt` | true | Ordinary enemies that are fighting and can see it attack it instead (bosses ignore it) |
| `fire` | `shot`, `shots`, `spread_deg`, `damage_pct`, `every_ticks`, `range`, `inflict` | Shoots the nearest enemy it can see |
| `pulse` | `every_ticks`, `radius`, `heal_pct`, `damage_pct`, `ally`, `enemy`, `cleanse` | Heals, hurts, gives effects or removes harmful effects in a radius |
| `trigger` | `arm_ticks`, `radius` | Once armed, an enemy stepping near sets it off |
| `burst` + `fuse` | as `fire`, without timing | The volley when set off, or when its time runs out |
| `look_of` + `look_items` | `look_of`: a row above this one; `look_items`: items.json keys | A look of that device: whoever places it holding one of those items gets this row instead. `Content::link` refuses it unless it matches its device in everything but `id`, `name` and `color`, so it is art only. The Sentry wears a turret per Grenade (2026-12-16) |
| `leaves` | `device` (a row above this one), `count` 1-8, `scatter` tiles, `power_pct` | What it leaves when it goes off: bomblets thrown out round it, fire on the ground (protocol 59) |

Percentages are of the power it was placed with: the ability's damage (or its heal when it
has no damage) for a device placed by `Ability.device`. Hits, kills, loot and experience are
the owner's. Healing respects Sick and the healing cap.

Starter rows (numbers are Claude's placeholders, not yet used by any class): `decoy`,
`frag-grenade`, `snare-trap`, `mine`, `mending-totem`, `war-banner`, `cleansing-beacon`,
`scorch`, `turret`, `wisp-minion`. Without a skin a device is drawn as a coloured marker.

Rules: at most `limit` of a row, 12 devices per owner, 1,024 per world; one more removes the
oldest. Nothing can be placed inside a wall or a safe area. Unless `keeps`, a device goes when
its owner dies, logs out, enters a safe area, is more than 24 tiles away, or takes off or swaps
the ability item that placed it.

Recorded test results (`kernel/tests/devices.rs`, 2026-12-14, power 100): turret 104 damage in
3 s and removed on item swap; mine waits 30 ticks then 648 damage point blank; snare 48 damage
and Slowed; grenade flies 18 ticks, bursts at 24, Exposed; totem 52 health after 3 s against
23 without; beacon removes Slowed and leaves Speedy; decoy takes the enemy's fire and one
owner keeps one; three wisps at most, they keep up with a walking owner and leave with them.

## Forms (`shared/src/form.rs`, `content/world.json` `forms`)

One system for every transformation: Druid forms, Hexed, later set forms. A row may set
`skin`, `speed_pct`, `fire_rate_pct`, `damage_pct`, `defense` (added), `casts` (false: no
ability), `immune` (status ids), `weapon` (`shot`, `shots`, `spread_deg`: what the attack
fires instead; damage is still the worn weapon's roll), `inflict` (`status`, `secs`: what that
own attack inflicts on what it hits, as an ability's on-hit; only the candidate `bear-c` uses
it, Daze for 1 s, DR-12; and `bear-daze`, the live Bear plus Daze 1 s, which a Druid's Bear Form takes under the server switch `--bear-daze`, CLASS-001; the server switches `--druid-wolf-c` and `--druid-bear-c` give Wolf Form and Bear Form their `-c` rows one at a time, `bear-c` winning over `bear-daze`) and `hexed` (the one row Hexed uses).

A form never changes health, mana, their maximums, cooldowns or equipment, entering or
leaving. One form at a time. An ability gives one through `Ability.form` (id, tenths of a
second); Hexed gives the `hexed` row for as long as it lasts (4 s at most, then 4 s during
which it cannot land again) and changing shape does not shake it off. Dying ends a form.

Starter rows (placeholders, no class uses them yet; no skins, so the character keeps its
look): `wolf` (130% speed, 125% rate, 90% damage, claws), `bear` (85% speed, 80% rate, 140%
damage, +12 DEF, immune to Slowed and Dazed, three claws), `hawk` (120% speed, two arrows),
`critter` (Hexed: 80% speed, 60% rate, 30% damage, -5 DEF, no ability).

Recorded test results (`kernel/tests/forms.rs`, 2026-12-14): wolf speed 129% of normal; six
claw volleys in a second, sent as events; a 40-damage blow takes 34 plain and 22 as a bear;
health, mana, maximums, cooldown, stats and equipment identical before, during and after;
Hexed holds 4 s, blocks the ability, ignores a shape change, and is resisted for 4 s after.

## Status effects (`shared/src/status.rs`)

30 effects: Armored, Berserk, Damaging, Energized, Healing, Speedy, Inspired, Invincible; Armor
Broken, Bleeding, Cursed, Dazed, Exposed, Quiet, Sick, Silenced, Slowed, Stunned, Weak,
Paralyzed; Invisible; and from the 2026-12-13 master audit (protocol 52): **Stasis** (monsters
only: cannot act or be hurt; then immune to it for `STASIS_IMMUNE_SECS` 4 s; bosses immune; the
Mage's Banish), **Invulnerable** (takes no damage, still acts: for boss transitions),
**Petrified** (no moving, attacking or casting, 10% less damage taken; hard CC),
**Unstable** (weapon volleys stray up to 30 degrees, `status::aim`, the same on client and
server because the offset comes from the aim alone), **Darkness** (the client blacks out
everything past ~3 tiles, `render::darkness`). Any of them can be an enemy attack's
`"inflict"` (`"unstable"`, `"darkness"`, `"petrified"`). **In combat**: for
`status::IN_COMBAT_SECS` 7 s after being hit, Vitality heals at half speed (not a status chip).
Protocol 53 adds **Confused** (movement goes a quarter turn off the steering,
`status::steer`, predicted; 3 s at most, then 4 s resisted), **Blind** (Darkness down to a tile
and a half; 4 s), **Drunk** (only the picture sways; 8 s) and **Hallucinating** (enemies wear
other enemies' looks; 8 s). Settings > **Reduce screen effects** turns off the sway and the
swapped looks only; the chips still show and no rule changes (Darkness, Blind, Confused and
Unstable are rules, so the setting never touches them). Not built: Hexed (needs the phase 2
transformation system), Time Lock, Temporal Slow, Temporal Banish. The status mask is 32 bits:
30 are used, so it must widen to 64 before those four are added. Rules are shared so the client predicts them. Sources: abilities, enemy
`"inflict"` in enemies.json, weapon procs, tinctures (Fury = Damaging, Warding = Armored).
**Immunities** are each enemy's own: `"immune": ["stunned", ...]` on an enemy in enemies.json
and on any of its phases (`MonsterDef::immune_to`). A boss without the list keeps
`status::BOSS_IMMUNE` (stun, paralyze, slow, daze, stasis, petrify).
**Effects on players** (`status::RULES`, Austin's directive 2026-12-13, first values for
playtesting; replaces the old "1 s, bosses' last phases only" rule, so any enemy may use them):
each effect has a longest duration and a resistance window after it wears off. Stunned 1.5 s
then 3 s resisted, Paralyzed 3 s / 3 s, Silenced 4 s / 2 s, Petrified 2 s / 4 s; capped with no
window: Dazed 5 s, Slowed 6 s, Weak 6 s, Sick 5 s, Bleeding 8 s, Exposed 6 s, Unstable 4 s,
Darkness 6 s. Effects with a window never refresh while on. Stunned, Paralyzed and Petrified
(`status::LOCKS`) start each other's windows, so different locks cannot be chained: under
constant fire of all three a player is locked at most 3 s at a time and under half the time
(tested). **In combat** starts and refreshes only when damage is really taken; it slows only
Vitality's healing (knobs `combat_regen` 50%, `combat_secs` 7 in the dev client's Combat tab).

- Protocol 55, temporal effects (directive question 4), all three sharing Stasis's 4 s
  resistance window on a monster so they cannot be chained, and all three shrugged off by
  bosses unless their `immune` list says otherwise:
  **Time Locked** (30): held like Stasis but takes damage. **Temporal Slow** (31): a monster
  lives every other tick (half speed, half attack rate); a player moves and fires at 60%.
  **Banished** (32): cannot act, cannot be hurt, shots pass through it, and a monster forgets
  its target. **Hexed** (33): see "Forms". Player rules: Time Locked 2 s then 4 s resistance,
  Banished 2 s then 4 s, Temporal Slow 6 s, Hexed 4 s then 4 s. Recorded: Time Locked held and
  hurt; Banished untouched with target dropped; slowed attack clock 30 against 60 in 2 s.
- The status mask is 64 bits (`status::Mask`); 36 effects exist (ids 0-35; Warded, 35, is a shield in front of health).

## Items (`shared/src/item.rs`)

- An item's base is **one byte** (id never renumbered); slot, kind, tier and name are computed
  from it. A slot holds a `Gear` (u64) with rarity, enchantments, variant or stack size (layout
  in [protocol.md](protocol.md#gear-u64-sharedsrcitemrs)).
- **Numbers live in `content/items.json`** (protocol 80): each armour and ring row has
  `stats`, each weapon and ability row has `power` (the tier it counts as for damage). Edit
  the row to change the item; the formulas below are only what a new row starts with.
- Slots: 4 worn (weapon, ability, armour, ring), **20 pack** (`PACK_SLOTS`), **3 quick slots**
  (`QUICK_SLOTS`, any consumable, stacks of 6), loot bags of 8.
- **Tiers** (2026-12-13, Austin: six was too few): weapons and armour T0-T10 (`MAX_TIER`),
  abilities T0-T8 (`ABILITY_MAX_TIER`), rings T0-T5 (Bronze, Silver, Gold, Signet, Platinum,
  Mythril; `RING_MAX_TIER`), plus **Untiered (UT)** (`UT_TIER` 11 wherever a tier counts:
  damage from the item's power, +280% to +350% for power 8 to 10, stats, grades). No new ids: T7-T10 are the T6 id (rings: the Signet id)
  with the **tier byte** (`Gear` bits 56-63, `EXT_AT`) set to 1-4; each family's spare eighth id
  holds its UT items, the tier byte saying which (`UT_ITEMS`, 17 placeholders: one per weapon
  family, ability family, plate and leather; no UT rings yet). `item::all_gear()` lists every
  piece; `Item::tier_label()` reads "T9" or "UT". Names by family and tier (`WEAPON_NAMES`,
  `ABILITY_NAMES`, `ARMOR_NAMES`); T7-T10 and UT names and their icons are placeholders until
  Austin sends his (the client tints the T6 picture: `assets.rs` `HIGH_TINT`).
- Ability tier for gear tier t: same to T5, then `5 + (t-5)*3/5` (`ability_tier_for`); rings
  t/2 (`ring_tier_for`). Ring HP/MP 20/40/80/160/240/320, other stats 2(t+1).
- **Rarity**: Common, Uncommon, Rare, Legendary, Divine = 0-4 enchantment slots. Divine weapons
  get their family's **awakened** signature (Dawnbreak, Oathbound, Full Auto, Hail of Arrows,
  Dead Eye, Soul Harvest, Skewer, Crowd Control).
- **Enchantments** (`ENCHANTS`, 72 kinds, never renumber) in categories Single, Pair, Weapon,
  Unique, Awakened, Other; at most one per category except Other. Grade I-IV, max grade rises
  with tier.
- **Weapon variants** (`WEAPON_VARIANTS`): reskinned guns with their own name/icon/shot look,
  same stats (1 in 8 weapon drops where a tier has one). Never reorder a family's entries.
- **Weapon families** (phase 6, protocol 64): sixteen (`WEAPON_KINDS`): Sword, Rifle, Bow,
  Pistol, Greatsword, Crossbow (back in play), Staff, Katana, Dagger, Wand, and four new
  ones, Axe, Hammer, Scythe, Shotgun (ids 0x1A0-0x1BF, eight each); Blade and Baton stay
  retired. An old Blade is now the **Sword of its tier** (it loaded as a greatsword until
  2026-12-14). A class has its own family (`WEAPON_FAMILY`: what it starts with and what the
  bench makes) and one or two more (`WEAPON_ALSO`, Austin's approved table); `item::wields`
  is the one rule for who may hold what. Its own family fires the class's way
  (`ClassDef::weapon`), so nothing older plays differently; another family fires the
  **family's** way (`class::FAMILY_WEAPONS`, `class::wielded`): Axe two broad cleaves that
  pass through, Hammer one slow blow that ignores Defence, Scythe a sweep that flies out and
  comes back through everything, Shotgun five pellets that die about three tiles out,
  Crossbow one slow bolt that passes through. Such a volley is sent as an event (no client
  can tell it from the attack counter); the wielder's client draws its own at once and drops
  the echo. Alternatives drop from T2 (`ALSO_FROM_TIER`), one weapon drop in three for the
  class the drop is for (`ALSO_ODDS`; measured 34%). The Smith's upgrade keeps the family in
  hand. Rogue + Crossbow and Assassin + Katana are Austin's "test, don't force" pairs: in,
  on trial. Names of the four new families are placeholders; icons come from the art thread
  (`Axe/<tier>` and so on). Every number is a first pick. Measured, ten seconds of held fire
  at 1.5 / 2.5 / 4 / 6 tiles, T6 weapon, level 22, one held monster
  (`kernel/tests/equipment.rs`):

  | Class | Family | 1.5 | 2.5 | 4 | 6 |
  |---|---|---|---|---|---|
  | Warrior | Sword (own) | 2402 | 2402 | 2402 | 0 |
  | Warrior | Axe | 2038 | 2038 | 1918 | 0 |
  | Warrior | Greatsword | 2463 | 2463 | 821 | 0 |
  | Knight | Sword (own) | 2262 | 2262 | 2262 | 0 |
  | Knight | Hammer | 2034 | 2034 | 1869 | 0 |
  | Paladin | Greatsword (own) | 1883 | 1883 | 1820 | 0 |
  | Paladin | Sword | 2156 | 2156 | 2084 | 0 |
  | Paladin | Hammer | 2093 | 2093 | 2093 | 0 |
  | Death Knight | Greatsword (own) | 2772 | 2772 | 924 | 0 |
  | Death Knight | Scythe | 1280 | 1280 | 1172 | 1172 |
  | Death Knight | Sword | 2257 | 2257 | 2257 | 0 |
  | Necromancer | Staff (own) | 1574 | 1574 | 1492 | 1492 |
  | Necromancer | Scythe | 1589 | 1589 | 1589 | 1513 |
  | Soldier | Rifle (own) | 1146 | 1146 | 1146 | 1146 |
  | Soldier | Shotgun | 1870 | 1870 | 1122 | 0 |
  | Sheriff | Pistol (own) | 1146 | 1106 | 1106 | 1106 |
  | Sheriff | Rifle | 1100 | 1100 | 1100 | 1071 |
  | Sheriff | Shotgun | 2115 | 2115 | 1269 | 0 |
  | Archer | Bow (own) | 801 | 801 | 801 | 801 |
  | Archer | Crossbow | 1233 | 1233 | 1145 | 1145 |
  | Bard | Bow (own) | 758 | 758 | 758 | 720 |
  | Bard | Crossbow | 1015 | 1015 | 927 | 927 |
  | Rogue | Dagger (own) | 2120 | 2120 | 2120 | 2044 |
  | Rogue | Crossbow | 1272 | 1272 | 1181 | 1181 |
  | Assassin | Dagger (own) | 2120 | 2120 | 2120 | 2044 |
  | Assassin | Katana | 2218 | 2120 | 2120 | 2120 |
  | Ninja | Katana (own) | 1822 | 1822 | 1822 | 1734 |
  | Ninja | Dagger | 1579 | 1579 | 1579 | 1579 |
  | Samurai | Katana (own) | 1954 | 1954 | 1889 | 1889 |
  | Samurai | Greatsword | 2346 | 2346 | 750 | 0 |
  | Mage | Staff (own) | 1510 | 1446 | 1446 | 1446 |
  | Mage | Wand | 1541 | 1541 | 1478 | 1478 |
  | Priest | Wand (own) | 1472 | 1472 | 1402 | 1402 |
  | Priest | Staff | 1454 | 1454 | 1378 | 1378 |

  One monster only: it says nothing yet about crowds (where Axe, Scythe, Crossbow and the
  cleaves pass through) or armoured bosses (where the Hammer ignores Defence). The Bow reads
  low because three small arrows each lose the monster's Defence; that is older than this
  work and belongs to the balance pass. Open: the bench only makes a class's own family,
  bots only start with their own, no untiered items for the new families, the wielder's
  attack swing on other screens (an event volley does not move the attack counter).
- **Untiered items are sidegrades** (protocol 65, Austin's directive question 7): where a
  tier means strength an untiered item counted as T8 (weapons, armour) or T6 (abilities)
  until protocol 86; each now has its own strength in its row ("Untiered power budgets" below)
  (`item::UT_POWER`, `Item::power()`), not as a tier above ten; its label stays "UT". What
  makes one worth wearing is its set or its own mechanic. **Untiered rings** exist now: all
  of them are id 0x1C0, the tier byte saying which (`UT_RING_ID`, `UT_RING_BONUS`: two
  stats each). The 35 older placeholders still have no mechanic of their own.
- **Sets** (`shared/src/set.rs`, `world.json` `sets`, protocol 65): one system for every
  kind of set. A row has `id`, `name`, `pieces` (item text ids from items.json, two to
  eight) and `bonuses`, each with `pieces` (how many worn), `stats`, `weapon_damage_pct`
  and at most one `proc`. Thresholds are **cumulative**: four pieces give the two and three
  piece bonuses too. A proc is `on` (`ability` or `kill`), `every` (so many casts or
  kills), `status` (kill only: what the monster must have had), `device` and `power_pct`:
  it leaves a device (zone, aura, burst, minion), so a set mechanic is a row and never code
  for one set. A kill made by a device fires no proc, so nothing a proc leaves can feed
  itself. Bonuses are read from what is worn whenever stats are worked out
  (`Character::recompute`), so swapping gear cannot leave one behind or apply one twice. A
  piece's tooltip shows its set and how many are worn ("The Iron Legion 2/4").
  **The twenty class sets** are in: Austin's names for all 80 pieces (weapon, ability,
  armour, ring), each class able to wear one set whole. Every set: 2 pieces two stats, 3
  pieces two more (Black Plague 3, Timekeeper 2 and Hollow Coven 2 give three), 4 pieces +5% weapon damage and the proc. Procs, after his set mechanics:
  Unseen (blades burst after each cloak), Last Astronomer (echo every third spell),
  Forgotten Saint (armoured aura), Iron Legion (radial slashes with the cry), Black Plague
  (a poisoned kill leaves contamination), Pale Shepherd (healing zone), Timekeeper (echo
  every second cast), Hollow Coven (a Hex Circle after every cast that bursts with cursing sparks 5 s later), Living
  Storm (chain discharge every third cast), Silent Moon (returning slashes), Last Ballad
  (damage aura), Otherworldly Pact (a Gatekeeper minion), Exiled Shogun (delayed cuts where
  the dash began), First Wild (healing aura), Last Hunt (a seeker every second quiver),
  Eternal Bastion (shield waves), Ashen Crusade (burning, healing ground), Fallen King
  (spectral cleaves every third drain), Last Lawman (three aimed shots), Black Division (an
  extra blast and scorch every second grenade). All stats, percentages and devices are
  Claude's first picks. Measured (`kernel/tests/equipment.rs`): Iron Legion with 0-4 pieces
  worn gives ATT 14 / 14 / 18 / 21 / 28 and weapon damage +0/0/0/0/5% (the fourth piece is
  the ring, ATT +7 of its own); Last Astronomer left an echo on casts 3, 6 and 9 of 9; a
  poisoned kill left one contamination pool, and a second poisoned monster that died in
  the pool left none (since S35 it is infected first and spreads the chain once more). Set pieces drop wherever untiered items do (a class's own pieces and
  its set's ring are in `item::ut_for`). Open: per-dungeon sources (Austin names one per
  set; most of those dungeons do not exist yet), individual mechanics for the weapons, the
  2- and 3-piece bonuses beyond stats, percentage stats, status resistance, appearance
  overrides, icons (every untiered item of a family shares one picture).
- **Shared rings and sets** (protocol 69). Austin's twenty shared rings are untiered rings
  any class wears, on a second ring id (0x1C1, `UT_RING_ID_2`: a tier byte holds 32, so
  rings 21-40 count on from there; `Item::ut_n`), two stats each (`UT_RING_BONUS` rows
  21-40; Glass Halo ATT +12 DEF -10, Ring of the Colossus HP +260 SPD -6; a stat never goes
  below 0). His twelve shared sets are rows in `world.json` `sets` like any other: each
  lists one of the shared rings and an untiered armour of each kind ("<Set> Vestment",
  "Plate", "Garb": Claude's names), so the ring plus the wearer's own armour complete it
  at two pieces and it combines with two pieces of a class set. Ring by set: Riftwalker
  Riftwalker, Bloodbound Bloodstone, Prospector Ring of the Wanderer, Survivor Last Breath,
  Nullguard Nullstone, Astral Conductor Endless Circuit, Iron Vanguard Heart of the
  Mountain, Wild Hunt Ring of the Hunt, Soulbound Ring of the Familiar, Revenant Black Sun,
  Mechanist Echo Chamber, Alchemist Ring of Equilibrium (the other eight rings stand
  alone). Bonuses are stats, and five have a proc on existing devices (Bloodbound a healing
  ground every third kill, Astral Conductor an echo every third cast, Soulbound a wisp and
  Mechanist a turret every fourth cast, Revenant a cursing burst every second kill). All
  numbers and the pairing are Claude's first picks. Measured: every playable class
  completes each of the twelve with exactly two pieces; a Warrior with two Iron Legion
  pieces and Iron Vanguard gets set ATT +4, DEF +8, HP +180. The set tooltip counts to the
  set's last threshold (`set::of`).
- **Item effects** (protocol 70): an item's own mechanic is a set of one piece, so it is a
  row in `world.json` `sets` (id `effect-...`) and never code for one item. A threshold may
  now also give effects (`set::FX_NAMES`: `lifesteal_pct`, `mana_per_hit`,
  `boss_damage_pct`, `execute_pct`, `crit_pct`, `second_wind_pct`, `potency_pct`,
  `regen_hp`, `regen_mp`: the same effects enchantments give, added before the same caps;
  and `mana_refund_pct`: that share of an ability's mana straight back, at most 60), and a
  proc may be `"on": "hit"` (the wearer takes a hit from a monster; the device is left
  where they stand). Every set worn keeps its own proc (the last threshold reached that
  has one), so a ring's effect, a shared set and two class pieces all work at once; counts
  are kept per trigger (`Character::set_count`). A device a proc leaves belongs to a worn
  piece of its set: take every piece carrying it off and it goes (`devices.rs`; before,
  only the ability item counted, so kill and hit devices that do not keep vanished at
  once). Rings built: Endless Circuit refund 20%, Bloodstone lifesteal 3% (cap 6 with
  enchantments), Last Breath second wind 25% (20 s rest, shared with the enchantment),
  Ring of the Hunt +8% to bosses, Broken Compass Speedy after every 4th hit taken, Crown
  of Thorns a retaliation burst every 3rd hit taken, Riftwalker Speedy on every ability,
  Ring of the Familiar a wisp every 4th ability, Twin Soul healing ground every 3rd, Echo
  Chamber an echo every 2nd, Unbroken Promise an Armored aura every 3rd, Black Sun a
  cursing burst when a Cursed enemy dies. Stats only, as designed: Heart of the Mountain,
  Band of the Berserker, Glass Halo, Ring of the Wanderer, Soulstone, Ring of the
  Colossus. Black Sun's "damage to cursed targets" is a kill proc instead. Protocol 81:
  Nullstone (enemy status effects last 40% less, `status_resist_pct`, 60% at most from
  everything worn), Ring of Equilibrium (the lowest of the six combat stats climbs half the
  way to the highest, 12 at most, `equalize_pct`), and Summon Power (`summon_power_pct`:
  what a wearer's minions and turrets do; Ring of the Familiar +20%, The Shepherd's Bell
  +25%).
  Measured (`equipment.rs`; since S36 the rings are 6 there, Echo Chamber's echo and Black
  Sun having left that count): all 33 procs (20 class sets, 5 shared sets, 8 rings) fired,
  each on a class that can wear it; the 31 on an ability or a kill fired first on exactly
  the count they name and not before (the two on a hit taken fired, but the test does not
  pin their count: hits that do no damage are not counted by the proc),
  and taking the pieces off cleared count, effects and damage bonus; Wizard spell 35 MP,
  28 with Endless Circuit; Warrior healed 16 in 3 s of hits without and 29 with
  Bloodstone (834 damage); a Knight hit down to 6 of 160 HP was brought back to full by
  Last Breath plus regeneration that tick (the ring gives 25%; the rest was the test's
  monster missing). All numbers are Claude's first picks. Tooltips show each
  item's effect lines (`set::effect_lines`), and a kill proc that needs a status names it.
  Several of these rows changed on 2026-12-15 (S35, S36): see the next item.
- **Approved equipment changes** (S35, S36, 2026-12-15, branch `bal/equipment`; every number
  provisional until Austin's benchmarks, measured in
  [equipment-measurements.md](equipment-measurements.md)). Base stats of every piece are
  unchanged; each replaced bonus is gone, not kept beside the new one.
  - New set effects (`set::FX_NAMES`): `elite_damage_pct` (weapon hits on elites: every boss,
    and any kind a dungeon lists in `elites`; `set::is_elite`), `cursed_damage_pct` (weapon
    hits on a Cursed enemy), both 50% at most; `gather_yield_pct`, `gather_speed_pct`,
    `potion_power_pct`, `buff_duration_pct`, `potion_save_pct` (100% at most, potion saving
    50%). A proc may be `"on": "move"` (a movement ability: an ability with `blink`, a step,
    dash or blink; its own count).
  - **Nullguard** 2 pieces: debuffs 15% shorter (`status_resist_pct` 15) in place of DEF +6,
    HP +120. With Nullstone (40%) that is 55%.
  - **Ring of the Hunt**: +8% weapon damage to elites and bosses (`elite_damage_pct`), its own
    effect, no longer the Slayer enchantment's (so not capped with it). Every elite a dungeon
    lists today is also a boss, so it strikes the same enemies as before.
  - **Riftwalker**: its Slipstream (Speedy) only after a movement ability (`"on": "move"`).
  - **Black Sun**: +10% weapon damage to Cursed enemies (`cursed_damage_pct`) in place of the
    Hex Circle on a Cursed kill. Ten: the Hex Circle's burst was worth about one to two weapon
    hits a Cursed kill, near a tenth of the weapon's damage on Cursed enemies.
  - **Ring of Equilibrium**: a conversion. A quarter of the gap between the highest and the
    lowest of ATT, DEF, SPD, DEX, VIT and WIS moves from the highest to the lowest, 12 at most
    (`equalize_pct` 25; the first of equal stats is taken). Before, the lowest climbed half
    the way and nothing paid for it.
  - **Echo Chamber**: a weapon attack echo (`"on": "attack", "every": 4, "power_pct": 60,
    "echo_ticks": 5`). Every fourth weapon attack (volleys, not bullets) flies again 5 ticks
    (167 ms) later at 60% of its damage, from where the wearer stands, along the first
    volley's aim, with its pattern, reach, spread and piercing (`World::echoes`). An echo is
    not an attack: it is not counted, never echoes, costs no mana and fires no on-hit, on-kill
    or attack proc (an event volley marked as a device's). Its own count
    (`Character::echo_count`) restarts whenever no echo is worn, and a waiting echo is dropped
    if its wearer died, left or took the ring off, so swapping neither banks nor duplicates
    echoes. Architect's Seal stays the ability echo. Every playable class echoes. A device's
    volley (an echo too) has bullet keys of its own (`Volley::bullet_key`), so an echo that
    leaves in the tick of a new attack, from the same spot at the same aim, never cancels that
    attack's piercing bullet (S39: it cost the Samurai most of its echo).
  - **Prospector** 2 pieces: +15% gathering yield (in place of HP +80, SPD +5). Yield is
    multiplied with the character mode's gathering multiplier, and the fraction is rolled for
    (unbiased), so a working's 1-3 fish (2 on average) come to 2.30 on average (measured
    2.29; before S47 fixed the count, 1 fish gave a second 15% of the time). Speed shortens the
    3 s working to 3 / (1 + speed), the tick fraction rolled for. Only what the node gives: no
    gold, experience, rewards, eggs or drops. Nothing else changes gathering (no enchantment
    or pet does; the tool's tier picks the fish).
  - **Alchemist** 2 pieces: health and mana potions restore 15% more (in place of VIT +6,
    WIS +6). Duration lengthens tinctures and food; potion saving leaves a health or mana
    potion or a tincture where it was (quick slot or pack) with its effect and cooldown all
    the same. Elixirs, Fortune, gold pouches, containers and rewards never go through it.
  - **Only two pieces of a shared set can be worn** (one armour and one ring), so the approved
    3- and 4-piece bonuses (Prospector +15% speed and another +25% yield; Alchemist +20%
    duration and a 15% chance to keep a potion) are built and tested on test sets
    (`kernel/tests/equipment_utility.rs`) but not in the shipped rows: a decision for Austin
    (put them on the 2-piece row, or give the sets more wearable pieces).
  - **Poison chains** (S35): The Black Plague 4 pieces and Widow's Tear spread (`spreads` 5,
    `chain_targets` 4, `chain_total` 64, `chain_keep_pct` 85), and the Vial of Black Rot
    keeps its 3 spreads at full strength with the same 4 and 64. A chain (`devices::Chain`,
    `World::chains`) is what one kill set off. A chain device infects only enemies the chain
    has not infected (each counted once), at most `chain_targets` new ones a device and
    `chain_total` in all, and keeps poisoned, uncounted, the enemies the chain holds at its
    own generation while they stand in reach (S39; before, their poison ran out in the pool); only an enemy the chain infected spreads it, one generation deeper,
    at `chain_keep_pct` of the power a generation, `spreads` generations at most, whoever's
    blow or poison finished it. A chain member never starts a new chain, so nothing a chain
    does renews its limits; a new chain needs a kill that is not a device's. Two players'
    chains are separate (an enemy may be in both; its kill is credited once, as always).
  - **Measured** (S39, [equipment-measurements.md](equipment-measurements.md), seeded runs in
    `kernel/tests/equipment_measure.rs`): Echo Chamber's echo +13.4% weapon damage on average
    (every class +11.6% to +14.3%); Ring of the Hunt +8.7% on elites; Black Sun +11.0% on a
    Cursed target; Equilibrium costs 13 classes 4-11% of weapon damage; Prospector 2 pieces
    +15% yield; Alchemist 2 pieces no measurable change in farming potion use; poison chains
    reach 64 consistently, the Vial much smaller in dense fields under the shared limits (a
    question for Austin), and no more server events a tick than before.
    Chains are forgotten 30 s after their last infection. Other poison on an enemy a chain
    poisoned keeps the chain's mark. Before, poison ticks were not a device's kills, so the
    pools spread without end (FINDINGS 22).
- **Fixed 2026-12-14**: a weapon with several shots and no spread was fired as a ring, so
  every staff (Wizard, Mage, Necromancer) sent one bolt to each side and hit nothing it was
  aimed at. A weapon's shots now fly together; only abilities, devices and a form's own
  attack make rings.
- Consumables: Healing Draught (40% HP), Mana Draught (50% MP), Tincture of Fury (+25% damage
  8 s), Tincture of Warding (-30% damage taken 8 s).
- Materials: Herb, Ore, Essence (items 215-217), stack to 999 (`STACK_MAX`).
- Coins (250, slot `COIN`): gold as a stack, see [economy.md](economy.md).
- Tokens: Gold Pouch (209, 1,000-100,000 coins into the pack), Bank Expansion (206, +8 bank slots), pet eggs, keys.

### Untiered redesign (protocol 81)

The 32 old Untiered placeholders are sidegrades with their own mechanics now, all as data.

**Weapons fire their own pattern.** A weapon row of `items.json` may carry `pattern`:
`shot` (a `shots.json` id: the projectile's speed, reach, path, piercing), `shots`,
`spread_deg`, `rate_pct`, `damage_pct`, `range_pct` (100-170), `pierce`. What is left out
stays the wielder's. `item::fire_spec` applies it on the server and in the client's own
prediction; such a weapon's volleys go out as events (`item::fires_as_event`), like another
family's. Nine projectiles were appended to `shots.json` (`ut-*`). Measured on a held
monster, 12 seconds, each in its own class's hands (`equipment.rs`
`untiered_weapons_fire_their_own_patterns_as_sidegrades`); one target only, so piercing,
chaining and fans show less than they are worth in a crowd:

| Weapon | Fires | vs its tier-8 twin at 1.5 tiles | at 3.5 tiles |
|---|---|---|---|
| sword-crownbreaker (Knight) | One wide, slow, piercing wave; 80% rate, 130% damage | 104% | 108% |
| rifle-worldsplitter (Soldier) | One fast round that pierces enemies and armour; 45% rate, 170% damage | 103% | 105% |
| bow-shattered-sky (Archer) | Five arrows in a wide fan at 80% each: best point blank, weak at range | 104% | 62% |
| pistol-paradox (Sheriff) | One piercing round that flies out and comes back; 170% damage | 103% | 103% |
| greatsword-riftreaver (Paladin) | One huge piercing cleave instead of three; 110% damage (330% for a three-blade wielder, S37) | 110% | 110% |
| crossbow-voidstring (Archer) | The bolt jumps to two more enemies (60% each jump); 90% damage | 88% | 88% |
| staff-staff-of-the-shattered-veil (Wizard) | Three bolts on wide waves at 75% each, a third of a period apart (S37) | 99% | 96% |
| katana-thousand-cuts (Ninja) | Short cuts at 220% rate and 50% damage: more hits for on-hit effects | 95% | 97% |
| dagger-riftfang (Rogue) | Two short blades that ignore armour, 50% each | 112% | 112% |
| wand-wand-of-the-last-word (Priest) | One big piercing orb that starts slow and speeds up; 65% rate, 150% damage | 106% | 106% |

Since S37 (2026-12-15): when a pattern lowers the shot count, its damage is scaled by the
wielder's shots over the fewest any class that wears it fires (`item::fewest_shots`), so
Riftreaver in a Death Knight's hands fires one blade at 330% (bug B2). A wave path may carry
`stagger_deg`: each bullet of the volley starts that much later in its weave (its swing grows
in over the first quarter period, so it still leaves the muzzle). The Shattered Veil uses 120
with 0.5-tile bolts, so a lone target in front of it is always struck (S32 measured nothing
at 2.5 tiles). The table above is the protocol 81 measurement.

**Abilities and armour have their own effect** (a set of one in `world.json` `sets`, ids
`effect-*`): Heart of the Incursion (warding aura every 2nd ability), Disc of Ra
(retaliation every 5th hit taken), Singularity (cluster bomb every 2nd), Quiver of Falling
Stars (bomblet every 2nd), Hand of Fate (crit +8%), Buda's Blessing (life steal 3%, +2
health regen), The Living Tome (25% mana back), Star of the Rift (slipstream every ability),
Lyre of Legends (refrain every 2nd), Mantle of Nobody (a decoy every ability), Book of
Unwritten Names (mending totem every 2nd), Crown of the Unbowed (second wind 20%, war cry
every 3rd), Widow's Tear (contamination when a Poisoned enemy dies), Eye of Nowhere (hex
circle every 2nd), The Liar's Facet (phantom blades every 2nd), Skybreaker (discharge every
2nd), The Shepherd's Bell (+25% Summon Power, a guardian every 3rd), Sheath of the Empty Hand
(+10% to the wounded, crit +5%), Heart of the Elder Oak (+4 health regen, wild heart every
3rd); Mantle of the First Mage (15% mana back, +3 mana regen), Riftforged Plate (second wind
30%, debuffs 20% shorter), Wanderer's Shroud (crit +6%, +4 SPD). All 48 procs in the pack
fire on their trigger (`every_proc_fires_on_its_trigger_and_not_before`).

**Tooltips say what an item does**: its own effect in a line or two, a set's thresholds
(lit when reached), and a patterned weapon's shot count, damage and projectile. Seen on
screen 2026-12-14 with the headless `--tip` flag (Moonless Blade, Nullstone, Disc of Ra,
Shattered Sky); not hovered by a person.

**Enchantment triggers** (protocol 82): next to the ability triggers (Rallying, Bracing),
five that answer a kill or a hit taken, rolled like any enchantment: Bloodlust (weapon: a
kill makes you Berserk 2-5 s), Fleetfoot (armour, ring: Speedy 2-5 s on a kill), Reaping
(weapon, ring: a kill heals 1-4% of health, 5% at most from everything worn), Ironhide
(armour: a hit that hurts makes you Armored 1-3 s) and Vengeful (ring: Damaging 2-5 s on a
hit that hurts); the two hit triggers share one 10 s rest per character
(`item::WHEN_HIT_REST_SECS`). Tested: `enchantments_trigger_on_a_kill_and_on_a_hit_taken`.

**Swapping equipment** gains nothing (`swapping_equipment_resets_nothing_in_the_players_favour`):
the ability and weapon cooldowns are the character's and carry over, a proc's count starts
again when its item comes off, a minion left by an item goes when the item does, set
bonuses follow what is worn, and health and mana come down with a maximum that drops and
are not filled by one that rises.

Every number and pairing here is Claude's first pick. Not built: T7-T10 identities (the
rows can carry them now: `stats`, `power`, `pattern`; what each tier should be known for is
Austin's call), the three retired families' Untiered pieces.

### Untiered power budgets (protocol 86, `tools/ut_budgets.py`)

Austin, integration review 2: Untiered items are not all tier 8. Each one's strength is in
its `items.json` row (`power` for weapons and abilities, `stats` for armour), and the
script writes it from one rule so it can be changed in one place:

| Hardest place it drops | Weapon counts as | Ability | Class-set armour |
|---|---|---|---|
| danger 13 and under | tier 8 | 6 | tier 8 stats |
| danger 14-16 | tier 9 | 7 | tier 9 stats |
| danger 17-20 | tier 10 | 8 | tier 10 stats |

A class set's danger is its source in the master content catalogue: Pale Shepherd 3, Iron
Legion 5, Hollow Coven 6, Silent Moon and Exiled Shogun 8, Black Plague 9, Forgotten Saint
and Ashen Crusade 10, First Wild and Last Hunt 11, Last Astronomer and Living Storm 12, Last
Ballad, Eternal Bastion and Fallen King 13 (all tier 8); Last Lawman 14, Black Division 15,
Timekeeper 16 (tier 9); Otherworldly Pact 17, The Unseen 18 (tier 10). Untiered items in no
class set (event bosses and the Abyss, 1 in 400 or rarer) count as danger 16: tier 9,
abilities 7; their armour keeps its own stats and effect. Rings are budgeted one by one
(`UT_RING_BONUS`). The ten patterned Untiered weapons are still measured against the tiered
weapon of the tier they count as (88% to 112%).

Tier, rarity, enchantments and identity stay independent: `power` only says how hard the
base hits. Every number is provisional. Not done: a budget that also weighs each item's
utility and trade-offs one by one (today only acquisition difficulty and the set's measured
whole power are used), and sources for the seventeen sets whose dungeons do not exist yet.

## Loot and XP

- **Drop table** (`item::drop_for`): gear tier climbs with the ring (T0 rings 1-2 ... T6 ring
  10; 25% one lower, 10% one higher). Gear 5-11% of kills by ring, potions 6-9%, dungeons x1.5.
  Bosses: one piece always, a second 50%, a potion, +1 tier, better rarity. Up to danger 10
  ordinary monsters stop at T6 (`WILD_TOP_TIER`) and bosses at T8 (ring-10 bosses: T7 most of
  the time, T8 one in ten). The Abyss's last boss drops `FINAL_TIER` T8.
- **Tiers 7 to 10 by danger** (protocol 87; Austin, integration review 2). The four top
  tiers are identities of strength, not names: **T7 Elite, T8 Ascendant, T9 Relic, T10
  Transcendent**; every family keeps its own item names. A dungeon enemy's gear goes by
  its dungeon's `danger` when that is over 10 (`KillLoot.danger`): danger 11-13 drops T7,
  14-16 T8, 17-19 T9, 20 T10. Bands overlap: an ordinary enemy drops the tier below a
  quarter of the time and the tier above one time in ten; a boss never drops the tier
  below and drops the tier above four times in ten (no flat +1 past danger 10). So the
  Dead Observatory (danger 12) gives T7 with some T6 and T8, and Convergence (20) T10 with
  some T9. Tested: `tiers_seven_to_ten_drop_by_danger`. Numbers provisional.
- **Materials** (`config::DROPS`): each kill rolls herb, ore and essence once each (1-19%
  by ring). **Bosses** (any `boss` kind, event bosses, the Abyss's last boss, per looter) also
  get `config::boss_materials`: about pct x (ring + 2) / 15 of each, give or take half (ring 1
  ~2 herbs and an ore, ring 10 ~10 ore and ~15 essence), and from ring `JACKPOT_TIER` 3 out one
  roll in `JACKPOT_ODDS` 20 a big stack of one material (ore weighted double): 10 + 4 x ring
  (50 ore at ring 10), essence half that. Event bosses 1 in 10, the Abyss's last boss 1 in 5
  and doubled. Scaled by the `mats` knob and boost. Stopgap until ore veins (Austin 2026-12-13).
- **Untiered drops** (`item::drop_untiered`, at least Rare, the killer's class 3 in 5): world
  event bosses one looter roll in `UT_EVENT_ODDS` 400 (holiday bosses 200), the Abyss's last
  boss one in `UT_FINAL_ODDS` 1,000 per rewarded player. Later: the hardest dungeons. White
  bag. The Shop never sells UT. Odds are Claude's first pass. There are no slot weights in code: a drop picks from
  the class's pool, measured 10% weapon, 31% armour, 3% ability, 56% ring (2026-12-14). Divine: 2% of drops that reach Legendary (6%
  bosses). Gold Pouch 1 in 500,000 kills; Bank Expansion 1 in a million from tier 9+ bosses.
- **Loot themes** (`LOOT_THEMES`): any, beast, greenskin, renegade, undead, demon, arcane, from
  `"loot"` in enemies.json or guessed from the enemy id; 40% of gear is for your own class, two
  in three of the rest for the theme's classes.
- **Shared loot** (`World::roll_loot`): the killer and everyone within 16 tiles who dealt at
  least 5% of the monster's health each roll the whole table into their **own bag**. Pets' hits
  count for their owner. The Abyss's final boss (`item::drop_final_boss`) rewards everyone in
  the room: three top-tier pieces.
- **Shared XP** (`World::give_xp`): killer 100%; other damagers within 16 tiles and anyone
  within 12 tiles 50%.
- **Bags** (`item::bag_color`, Austin's ten bag pictures): brown, pink, purple, egg basket,
  cyan, blue, gold (keys), orange (T6-T8, rings T4), red (Legendary, T9-T10, rings T5), white
  (Divine, Untiered, pouch, bank token);
  best item decides. Brown bags last 2 min, every other colour 5 min (Austin 2026-12-13; knob `bag_secs` 120 is the brown time, others 2.5x). Only the owner is sent a bag.
- **No gold drops from anything** (see [economy.md](economy.md)).
- **Checking rates**: `tools/drop-calc` simulates any enemy's kills with this code. Its
  `Sim::one_kill` mirrors `World::roll_loot`: change both together and run
  `python tools/drop-calc/build.py --test` ([README](../tools/drop-calc/README.md)).

### Support earns loot (protocol 77)

A character who deals no damage still rolls a kill's loot, in their own bag, if they are
within `SHARE_RANGE` when it dies and either hold `SUPPORT_LOOT` (100) support points earned
in the last `SUPPORT_SECS` (20 s), or set right one of that boss's objectives. Points
(`config.rs`, all Claude's picks):

| What | Points |
|---|---|
| Health actually given back to someone else (ability heals, healing devices) | 4 for each hundredth of their full health: a quarter of a health bar is the line |
| A buff landing on someone else (ability or device pulse) | 25 each |
| A cleanse that removed something from someone else | 25 each |
| A device pulse's debuff landing on an enemy | 15 each |
| A dungeon objective set right | 100, and that boss's loot whenever it dies (`World::helped`) |

Healing or buffing yourself earns nothing. Minion, turret and trap damage was already its
owner's damage. Debuffs carried by a hit count through the hit's damage as before. Code:
`World::support`, the kill's `supporters`, `devices.rs`, `gather.rs`. Tests:
`kernel/tests/support.rs` (a level 1 priest's prayers gave a knight 61 health and the priest
124 points; five beats of a war banner on one ally gave 125; a bystander got nothing; points
lapse after 20 s; the priest who restored both Quarantine controls shared Patient Zero's loot).
Not done: nothing on screen tells a player they qualified; XP share is unchanged.

## Death

`World::hurt_character_by` death branch: respawn in Pocket Dim after 6 s and lose half of
carried herbs/ore/essence. **No gold is lost** (Austin, 2026-12-12): no carried-gold loss and
no repair fee; carried coins stay in the pack. Pets and stations are untouched.

**Permadeath** (built 2026-12-12; **at any level since 2026-12-13**, Austin removed the
max-level grace period): anywhere (`World::permadeath`, `permadeath_at` is the place hook and
is true everywhere), every player death is for good (`World::fall_for_good`), so the ordinary
death above is now only the residents':
- Everything worn, in the pack and in the quick slots, coins included, is **destroyed** in the
  step of the death (Austin 2026-12-14, stability pass): no public bags, no five-minute recovery.
  The coins count as gold removed and the items as lost to death in the economy telemetry
  (`econ.by[PERMADEATH]`, `ledger.gold_burned`).
- Prestige picks and elixirs are wiped; the character keeps its slot and starts again at level
  1, XP 0, starter gear. (Characters have no own names, so a "new" one of the same class is the
  same slot; bank, its coins, pets and stations are account things and stay. Coins carried in
  the pack are destroyed with the rest.)
- What it was goes to `World::fallen`; the server writes it to the account's **Graveyard**
  (`server/src/graveyard.rs`: `<accounts dir>/graveyard/<account>.tsv`, one line each: time,
  class, level, prestige picks, elixirs, kills, place) and tells the player in chat.
- The roster (`S_ACCOUNT`) carries the newest 30 (`FallenEntry`), read by the claims thread
  with the roster request and kept by the tick (`Owners::fallen`, updated as characters fall),
  so building a roster reads no file on the tick (2026-12-19); the character screen has a
  **Graveyard** button listing them (headless `--stop graveyard`). The death screen reads
  "FALLEN FOR GOOD" and "Your gear is destroyed"; the chat notice and the new-character mode
  line ("Death destroys all gear and resets to level 1") say the same. The Stats tab
  shows the character's mode (NPE-01/02, 2026-12-19).
- **Softcore** (`World::fall_soft`): worn gear, level, XP, elixirs and prestige stay; the pack,
  its coins and the quick slots are destroyed in the step of the death. The death screen reads
  "YOU FELL" and "Your pack is lost. Worn gear and level stay".
- Residents (bots) never permadie. Test: `elixirs_and_max_level_permadeath` (kernel; it now
  kills a level 3 character).
- **Insurance was removed** (Austin 2026-12-14, stability pass: Softcore already protects worn
  gear). `Command::Insure` does nothing; cover saved by an older build is paid back into the
  bank at its old price on load (`restore_insurance`, `World::insurance_refunded`, minted in the
  ledger). The Fatekeeper (formerly the Insurance Agent) stays in Pocket Dim as the place to convert to Softcore. Test:
  `insurance_is_removed_and_old_cover_is_paid_back`.

Leaving alive (hideout, portal, recall, logout) is not a death: others see a beam, no corpse.

## Pets (`shared/src/pet.rs`, `kernel/src/pets.rs`, `client/src/pets.rs`)

- Account-wide (move with the purse), live in the **Hideout**. Up to 30 pets and 30 eggs.
- Eggs drop from kills, rolled for the killing blow by the monster's tier (realm ring 1-20;
  a dungeon's tier, 10 at most): 0.7% at tier 1, +0.3% a tier, 6.4% at 20; bosses 25%
  (`pet::egg_chance`, times 1 + Forager%). Rarity `pet::found_rarity`: from tier 19 (bosses
  14) every egg is Divine. Exact tables, measurements and provisional alternatives:
  [pet-economy-investigation.md](pet-economy-investigation.md) (S41, nothing changed). Eggs
  come as loot-bag items; double-click puts one in the basket. Market sells eggs by rarity.
- **Incubator** in the hideout (walk up + Space): one egg at a time, `HATCH_SECS` 60 (testing
  value), counts while offline. The Pet Sitter NPC is retired; the incubator window has buying,
  hatching, level up (to 10), reroll abilities, release, follow / send home.
- 58 species (cats, 14 dinosaurs, 30 mega-pack animals, bunnies, otter), each tied to a rarity
  (Common .. Divine). Hi-res only; old birds retired and load as a live species.
- Abilities (1/2/2/3/3 by rarity, each with 0-100% quality): Mend, Focus, Pounce, Barrage,
  Volley, Static, Rising Fury, Guard, Insight, Forager. Fortune retired.
- A pet has no server body: its attacks are the owner's volleys flagged `V_PET`.

## Hideout crafting stations (`shared/src/workshop.rs`, `kernel/src/stations.rs`)

Four stations in every hideout, Austin's art (`art-src/stations/`), 3 tiers each, used by
walking up + Space. Account-wide like pets. Tier upgrades cost materials and real time (one at
a time, 120 s to T2, 600 s to T3: **testing values**, count while offline).

| Station | Does |
|---|---|
| Forge (with anvil) | Raises a worn item's **rarity** one step in place (same tier): new enchantment, one grows a grade; Divine weapons get their awakened signature. Ore only. Forge tier caps rarity at Rare / Legendary / Divine. **Scrap** tab (Austin 2026-12-13): destroys a piece of gear from the pack for 15% (`SCRAP_PCT`) of its making cost: its workbench cost plus the forge ore its rarity took, rounded, at least 1 ore (`workshop::scrap_yield`, `OP_SCRAP`) |
| Enchanting Table | Rerolls a worn item's enchantments (same rarity) for gold or essence; higher tier rolls better grades |
| Workbench | Makes plain Common class gear up to tier 2/4/6 by bench tier, from materials |
| Alchemy Table | Draughts (T1), Tincture of Fury (T2), Warding (T3) from herbs (+ essence) |

All costs, timers and what the workbench/alchemy make are Claude's choices, open to change.

**Refusals say why (QA-02, 2026-12-19).** A station job that does not go through changes
nothing and tells the player in a few words, through the same refusal byte and toast as the
bank, shop and Market (`town::REFUSE_*`, `World::refuse`): "Not at the station", "Station
busy" (upgrading), "Station tier too low", "Already at the limit", "Recipe not known",
"Missing a part", "Not for this item", "Your pack is full", "Not enough gold", or the first
thing short by name ("Not enough Iron Ore", "Not enough Iron Ingots", "Not enough Coal",
"Not enough Divine Catalysts"; codes `REFUSE_SHORT_MAT + k` and `REFUSE_SHORT_RES + kind`).
The Ascendant says "Needs max level" or "Already at the limit"; the Wayfinder says "No
rerolls left", "You don't have that many" (nothing to hand in) and "Not enough gold" (Battle
Pass). Rules, costs and order of checks are unchanged. Insurance is no longer sold (the
command does nothing); waystones are gated in the client (reached, cooldown), so neither got a
code. Tested in `kernel/tests/workshop.rs` (`a_refused_station_job_says_why`,
`refusal_words_are_short_and_name_the_thing`).

### Permadeath or softcore (protocol 95; Austin's directive of 2026-12-14)

Austin's words: [softcore-economy-directive-2026-12-14.md](softcore-economy-directive-2026-12-14.md);
merged requirements: [consolidated-requirements.md](consolidated-requirements.md). The first
build (protocol 94: twelve protected pack slots, a switch either way) is **superseded**.

A character is one or the other, chosen on the new character screen (two buttons under
"Create and play"; permadeath is the default and what every older character is). Both modes
play in the same worlds and share one economy: the same bank, Market, trades, crafting and
items, with no limit or tax between them.

| | Permadeath | Softcore |
|---|---|---|
| Death | Everything worn and carried is destroyed; level, prestige and elixirs are lost (`fall_for_good`) | The four worn pieces, level, experience, elixirs and prestige stay. **Everything else carried is destroyed in the step of the death**: the whole pack, its coins, the quick slots. It never touches the ground, so nobody can pick it up and a reconnect brings nothing back (`fall_soft`). The bank is untouched |
| Insurance | Removed (2026-12-14) | Removed (2026-12-14) |
| Rewards | 100% of everything | Experience 50%, rare loot 25% (see the multipliers) |
| Graveyard | An entry | None |

**Conversion.** The Fatekeeper in Pocket Dim turns a permadeath character into a softcore
one: once, asked twice, for good (`ACT_MODE`, `World::switch_mode`). Nothing turns a softcore
character back. The character is marked converted (`Character.converted`, saved as `soft=2`;
a softcore character from the start is `soft=1`) so permadeath-only records can leave it out;
its items are untouched.

**Checked on the server, and dated (S47, 2026-12-15; FINDINGS 9).** The client offers the
conversion only while standing by the Fatekeeper (`client/src/insurance.rs` `near`: alive, in
Pocket Dim, within `town::STATION_REACH`, 2 tiles, of `town::INSURANCE`). The server now
holds the request to that same rule on its own position (`World::at_fatekeeper`;
`kernel/src/modes.rs`); before, anywhere in Pocket Dim or the hideout passed. A refusal
changes nothing and is told to the player as a notice line with its reason
(`ModeRefusal`: not standing by the Fatekeeper; already Softcore, no way back; dead; not a
player). Each conversion goes into the character's **mode history** (`World::mode_history`,
saved as `modes=day:tick:from:to:place:x:y` entries joined by `;`, modes `P`/`S`, place 1 the
Fatekeeper, x/y in whole tiles; the day is UTC days since 1970) and into the server's admin
log (`data/admin.log`, a `mode` line with the account, class, level and the entry). Characters
converted before S47 keep `soft=2` and have no entry. The save is asked for at once. Nothing
on the wire changed (the refusal is an ordinary chat notice), so no protocol bump.

**Indicators.** Character cards say "Level N - Permadeath/Softcore" (seen on screen). Pointing
at another player shows their mode over their name and title (`S_TITLES` now lists everyone
online with a mode byte; not seen on screen with two clients). The agent's window shows the
mode, "Softcore (converted)" after a conversion.

**Reward multipliers** (`shared/src/tune.rs`, `Tune::mode_pct`): two pages of live knobs,
Permadeath and Softcore, fourteen each. "All rewards" is the mode's multiplier; each category
knob overrides it, or follows it while set to "All" (-5%, one step under 0).

| Category | Where it is applied (once) | Permadeath | Softcore |
|---|---|---|---|
| Experience | experience from kills (`World::kill`), for the killer and for helpers | 100 | 50 |
| Ordinary equipment | tiered gear below T7 from a kill | 100 | 100 |
| Rare equipment | tiered gear of T7 and above | 100 | 25 |
| Untiered equipment | an untiered piece that is in no set | 100 | 25 |
| Set equipment | a piece of a class or shared set | 100 | 25 |
| Stat elixirs | elixir drops (not the Elixir of Fortune) | 100 | 25 |
| Forge plans | plan drops | 100 | 25 |
| Gathering | what a vein or fishing spot gives (never less than one) | 100 | 100 |
| Boss materials | the extra materials a boss leaves | 100 | 100 |
| Event rewards | every piece of gear a world event boss drops (instead of its own category) | 100 | 100 |
| Currency | the Gold Pouch drop (players also get the login calendar; residents get no issued gold since S60) | 100 | 100 |
| Quest rewards | gold, materials and experience of daily missions and their bonus | 100 | 100 |
| Seasonal rewards | gold, materials and experience of the battle pass and the login calendar | 100 | 100 |

A dropped thing has one category (`world::loot_category`) and is rolled once: below 100 the
percentage is the chance it is kept, above 100 the chance of one more. Potions, keys, eggs and
tokens are never scaled. **Guaranteed rewards stay guaranteed**: a reward's item, its key and
its pass points are given whatever the knobs say; only amounts scale. Austin's numbers are
experience 50 and rare loot 25; that untiered, set, elixirs and plans count as rare loot is
Claude's reading. All provisional.

Tested: `workshop.rs` `softcore_keeps_what_is_worn_destroys_the_pack_and_is_paid_by_category`
(300 kills of a tier 6 enemy gave a permadeath and a softcore character 24 ordinary drops each,
and 8 with the ordinary knob at 25%), and the death scenes in `integration.rs` (below).

**Death under load** (`kernel/tests/integration.rs`, both modes): many lethal hits in one tick
are one death; a swap or a drop sent in the tick of the death, and every tick while dead,
saves nothing and doubles nothing; dropping the line while dying and coming back brings
nothing back; a softcore and a permadeath character trade and share a purse without limit; a
conversion leaves items alone. Found and closed: a hit on a character already down counted as
another death (twelve deaths from one), which for a permadeath character meant a second
Graveyard entry. Not tested here: the server stopping mid-death (the save is written as one
journalled batch, but no test kills a server at that moment), and Market trades across modes.

### Potion of Recall (protocol 94)

Item slot `RECALL`, one id (`item::RECALL_POTION`), one to a pack slot; the Shop sells it for
25K (provisional) and it trades on the Market. Double-clicked (or right-clicked, or used from a
quick slot: quick-slot kind 4, `item::RECALL_KIND`, since protocol 121) in Pocket Dim it takes the
character back to **where it last left the world from**: the spot it died at, or the spot it
pressed the recall key at (`Character.recall_to`, set by `World::mark_recall`). It works only
while that place still stands and has room (`World::can_recall`: the same realm island, or
the same open dungeon instance, compared by seed); otherwise the potion is kept. One trip a
potion. The spot is saved with the character. So after a permadeath, a potion leads straight
back to the bags. Tested (`a_potion_of_recall_leads_back_to_where_you_died_or_left_from`);
icon is a drawn stand-in (`tools/make_plan.py`, key `recall`). A dungeon that closed after
its last player died cannot be returned to.

### Content report (phase 8 tooling)

`server --content-report --content content` prints [content-status.md](content-status.md):
one line per dungeon with what the pack holds (enemy kinds, minibosses, boss phases,
telegraphed attacks, own loot rows) and what it **lacks** against the phase 8 standard
(`shared/src/report.rs` `Check::missing`: three enemy kinds, a miniboss, boss phases, a
telegraphed attack, a boss mechanic, an objective, its own loot table, a forge plan, a feat,
a portal source), then the dungeons at each danger level 1 to 20. A test fails when the file
and the pack disagree, so it is rewritten with every content change.

Since 2026-12-19 (readiness audit GPL-12) it also has **Bosses outside dungeons**: every boss
row that is not a dungeon's own boss (dungeon elites, region and lair bosses, forms, world
event and season bosses, unspawned rows), with its phases, telegraphed attacks and
`report::unwarned` (hard crowd control without a mark, a ground hazard with no delay), and one
line saying which dungeon bosses have an unwarned attack or hazard (none). Tests that keep it
so: `encounters.rs` `every_boss_attack_with_hard_cc_is_telegraphed`,
`every_hazard_dropped_on_a_target_warns_before_it_hurts`,
`bosses_outside_dungeons_telegraph_their_heavy_attacks`,
`a_line_mark_announces_one_shot_and_split_orbs_get_a_cone`.

A dungeon row's `status` is the one thing a person sets: an id from Austin's ladder
(`not-implemented` ... `production-ready`; absent = `content-configured`). It is raised only
with evidence: the five dungeons with real-damage bot runs say `automated-tests-passed`; the
older dens stay at the default until someone records a played run (they have been on the test
server for days, so Austin's own play may lift them). The older dungeons are kept (Austin);
the report shows what each would need to reach the new standard, not a plan to retire them.

### Feats and titles (protocol 92, integration review 2 item 9)

Mastery beyond stat bonuses. A **feat** is a row of `world.json` `feats` (`shared/src/feat.rs`):
`id`, `name`, `kind`, `count`, and for some an `of` (enemy, dungeon or class id) or a `rank`,
and an optional `title`. Kinds: `boss`, `dungeon` (one named enemy or dungeon), `bosses`,
`dungeons` (all told), `different_dungeons`, `collect` (designs found), `made`, `plans`,
`class_rank` (a class challenge: that class's mastery rank), `classes_at_rank`. Nothing is
stored for a feat: it is read off the account's record every time, so a feat added later
counts what was already done. **No feat gives a stat.** Rows are append-only (the title worn
is saved as its row plus one, `Legacy.title`).

A feat with a `title` lets the account wear it once done: the Record window's **Feats** tab
lists feats (done first, nine to a page) with a Wear button; the title shows in gold over the
player's name when the mouse is on them. 51 rows, 42 titles (2026-12-14: Wildborn for 25 Primordial Grove clears, Beastbane for 50 First Beasts, Kingmaker for 25 Crownless Keep clears, Regicide for 50 Fallen Kings; 2026-12-15: Last Draw for 25 Deadman's Crossing clears, High Noon for 50 Marshal Graves, Decommissioned for 25 Blacksite clears, Off the Books for 50 Director Zeros, Out of Time for 25 Broken Hour clears, Hour Breaker for 50 Timekeepers, Unbound for 25 Hollow Prison clears, Warden of the Gate for 50 Gatekeepers, Original for 25 Reflection clears, Unmirrored for 50 False Ones, Unwritten for 25 Uncreation clears, Remembered for 50 Unmakers, Homecomer for 25 Forgotten Hamlet clears, Debt Forgiven for 50 Hollow Bailiffs, Hexbreaker for 25 Witchmire clears, Unhexed for 50 Mother Malices, Discharged for 25 Bunker 17 clears, Mutineer for 50 Commander Vosses, Unbowed Disciple for 25 Crimson Monastery clears, Masterless for 50 Lord Akatsumes; 87 rows and 78 titles counted that day), all Claude's provisional names
and numbers: totals (Slayer at 1,000 bosses, Godslayer at 10,000, Delver at 100 clears,
Deepwalker at 1,000, Wayfarer for every dungeon once), collection milestones (Collector 150,
Curator 300, Archivist 500), production (Artisan 2,000 made, Planwright 5 plans read),
dungeon challenges (Abysswalker, Plaguebreaker, Starwatcher, Unmaker, Architect's Bane),
mastery (Jack of All Trades, Grandmaster, Paragon) and one class challenge per class
("Master Knight" at rank 5). "every-dungeon" counts the dungeons there are: raise it when one
is added (tested).

Tested (`workshop.rs` `feats_are_read_off_the_record_and_a_title_is_worn_only_when_earned`).
The Feats tab was seen on screen with demo data; the title over another player's name was not.
Not built: cosmetics, per-run challenges (no hit taken, time limits), which need the dungeon
run to report more than a clear.

### Blueprints (protocol 79)

The Forge's **Plans** tab forges an Untiered piece from a blueprint: rows in `world.json`
`blueprints` (`item`, `boss`, `kills`, `metal`, `ingots`, `essence`, `component`, `forge_tier`;
`workshop::Blueprint`, `OP_BLUEPRINT`). A blueprint is known once the account's record holds
`kills` of `boss`; forging burns the ingots, the essence and the `component`, a piece of gear
from the pack (any rarity), so ordinary loot keeps a use and metal has a late sink. Until it
is known the row shows the boss and the count. Seven rows, all Claude's first numbers:

| Makes | Known after | Burns | Forge |
|---|---|---|---|
| Patient Zero (dagger) | 10 Patient Zero | 20 Gold ingots, 20 essence, Kris | 2 |
| Containment Suit | 10 Patient Zero | 20 Gold ingots, 20 essence, Duster | 2 |
| Carrier's Seal | 15 The Carrier | 25 Silver ingots, 15 essence, Gold Ring of VIT | 2 |
| Dead Star (staff) | 10 The Last Astronomer | 30 Riftstone ingots, 40 essence, Starfire Staff | 3 |
| Robes of the Observatory | 10 The Last Astronomer | 30 Riftstone ingots, 40 essence, Starwoven Robe | 3 |
| Orbit of Eternity | 15 The Stargazer | 30 Crimsonite ingots, 30 essence, Mythril Ring of WIS | 3 |
| Riftwalker | 5 The Architect | 60 Riftstone ingots, 80 essence, Mythril Ring of SPD | 3 |

Tested (`kernel/tests/workshop.rs`): refused before the kills, forged after, each cost burned,
the count kept on the record. The Plans tab was seen in a screenshot with every row locked;
a forge by hand has not been done. Not built: other sinks (repair, rerolling a set piece), a
balance pass on the numbers.

**Forge plans (protocol 91, integration review 2 item 8).** A blueprint also exists on paper:
an item of slot `PLAN` (`item::plan(row)`, ids `0x280 +` the blueprint's row, so rows are
append-only), named "Plan: <what it makes>" from the loaded pack. Double-clicked from the
pack, the account learns the blueprint without the kills (`Legacy.plans`, by the design it
makes; saved in `legacy=`, sent in `S_LEGACY`) and the paper is used up; a plan for a
blueprint already known stays in the pack. One to a slot, cyan bag, trades hand to hand and
on the Market like any item (base price 60M, no buy limit). A row with `kills: 0` is a **rare
recipe**: no number of kills teaches it, only its plan; the Plans tab says "Needs its plan".

Sources are ordinary dungeon `loot` rows (`plan-forge-plan-<row + 1>`): each plan drops from
the boss its blueprint names, 4 in 1,000 per looter. The one rare recipe is **Event Horizon**
(row 8: 40 Riftstone ingots, 50 essence, Starfire Staff, tier 3 Forge), whose plan drops from
the Dead Observatory's boss at 2 in 1,000. Row 9 (2026-12-14): Heart of the Wild, 10 First Beasts, 30 Crimsonite ingots, 30 essence and a Charm of the Old Forest at a tier 3 Forge; its plan drops from The First Beast. Row 10: Kingsbane, 10 Fallen Kings, 35 Riftstone ingots, 35 essence and a Soulreaver, tier 3 Forge; its plan drops from The Fallen King. `item::PLANS` must equal the number of blueprint
rows (tested). All numbers are Claude's provisional picks. The icon is a drawn stand-in
(`tools/make_plan.py`). Tested (`workshop.rs` `a_plan_teaches_its_blueprint_and_a_rare_recipe_needs_one`);
the tooltip was seen on screen, the icon in a pack and a Market sale by hand were not.

**Candidate, off by default (`--older-dungeon-loot`, PC-02/PC-04, protocol 137; [older-dungeon-rewards-2026-12-17.md](older-dungeon-rewards-2026-12-17.md)).** A dungeon may carry an `"older_loot"` list beside `"loot"` (same row form, no `homes_per_1000`): the rows roll only with the flag, on rolls of their own after the table, on the same scale. A blueprint row marked `"candidate": true` exists only with the flag (`EconConfig::blueprint_on`: not learnt, forged, listed, searched or scrapped against without it). Shipped: rows 29-35, plan-only, one for each of the seven rebuilt older dungeons (Wild Hunt Garb at Wolf Den, Ring of the Wanderer at Goblin Warren, Nullguard Garb at Orc Stronghold, Iron Vanguard Plate at Renegade Keep, Revenant Vestment at Demon Pit, Benediction at The Overgrown Crypt, Star of the Rift at Riftbloom Hollow), each plan on its dungeon's boss; Wolf Den's boss also rolls the three Wild Hunt armours (39 each). In the Abyss each looter of a stage boss before the throne gets one T8 piece for their class with no Legendary or Divine (`progression::ABYSS_STAGE_PIECE`); the throne's finale row is untouched. Tested in `kernel/tests/older_dungeon_loot.rs`.

**Production counts**: everything made at a station (blueprint pieces, bench gear, tools,
ingots, brews, food) is counted per design on the account's record (`Legacy.made`), and the
Record window's **Made** tab shows it (seen with demo data).

## Gathering: mining and fishing (`shared/src/gather.rs`, `kernel/src/gather.rs`, `client/src/gather.rs`)

Austin 2026-12-13. Numbers marked (C) are Claude's first pass.

- **Nodes** stand in the realms like scenery: whether a tile has one is a hash of the map's seed
  and the tile (`gather::node_at`), so server and clients agree with nothing sent. Ore veins on
  open ground, one tile in 600 (C); fishing spots on shallow water by a shore, one in 40 (C).
  About 75 veins and 15-20 spots a realm.
  In the world a vein or coal seam is a mossy boulder with its ore in it (`props/veins.png`,
  `tools/make_veins.py`, 2026-12-14); a fishing spot still shows its icon.
- **Vein metal by danger ring**: `ring_metal(ring) = (ring - 1) * 2 / 3`, so copper by the glade
  and riftstone at the rim; a vein is its ring's best metal or one of the two below. One vein in
  seven from ring 5 out is a coal seam. Metals: Copper, Iron, Silver, Gold, Cobalt, Crimsonite,
  Riftstone.
- **No tool** (NPE-09, 2026-12-19): F at a node without the tool it needs answers "Needs Copper
  Pickaxe (Workbench)" (or "a fishing rod", "a pickaxe" for coal) over the player, and the node's
  tag says the same while you stand there (`client/src/gather.rs` `need_tool`). Every tool is
  made at the hideout Workbench (`OP_TOOL`); the copper pickaxe needs bench tier 1, which every
  account starts with. Display only.
- **Working one** (finite nodes, GATH-011, Austin 2026-12-18 21:01 UTC, protocol 143): stand
  within 2 tiles with the tool in the pack and press F (the interact key, when no item is under the
  mouse). Every node holds a fixed amount, shared by everyone (`gather::capacity`, rolled from its
  realm's seed and tile): a vein 5-25 ore (Austin), a spot 1-3 fish (C), times the gathering
  candidate's percent by kind when `--gather-candidate` is on (live: 16-21% for ore, so a vein
  holds 1-5). The work goes a piece at a time: each "successful harvest" gives one piece (more
  only through the character mode and the Prospector yield, rolled for) and takes one from the
  node; a piece takes the old whole working's time spread over an average node
  (`gather::piece_ticks`: live candidate copper 20 s / 2.85 = about 7 s, riftstone about 13 s;
  without the candidate 1 s, `PIECE_MIN_SECS`), cut by gathering speed. It runs until the node is
  empty or you walk off, die or fill the pack. The bar over the node fills as it is mined and
  "N left" sits over it while you work it or stand by it. Walking off freezes it: the node keeps
  what is left (`World::nodes_taken`, by realm seed and tile) for anyone who comes, and it never
  refills. An empty node shows faded with "Depleted" and stays so for the life of its realm (a
  rebuilt realm has new nodes). The world saves what nodes have given to `nodes.tsv` beside the
  characters every 20 s when it changed, so a half-mined vein stays half-mined over a restart.
  (Until S47, 2026-12-15, every working gave 1 fish: `gather::roll` read the count from bits a
  shift had emptied; [fishing-rng-correction.md](fishing-rng-correction.md).) A bonus piece the
  pack cannot take lies in a bag at your feet; with no room for a piece the work stops ("Pack
  full").
- **Nodes are shared** (since GATH-011; before, each node was each player's own and came back for
  them 10 minutes after they worked it). A client learns what a node has left when it tries it,
  so a node someone else emptied looks whole until you press F on it.
- **Tools** (`item::TOOL`, kept in the pack, not worn): a pickaxe works veins up to one metal past
  its own (Copper Pickaxe: copper and iron), any pickaxe works coal. A rod of tier `t` lands the
  first `t + 2` of the eight fish, rarer ones less often: the lower of two even draws, so fish
  `k` comes `(2(t + 2 - k) - 1) / (t + 2)^2` of the time (a T6 rod: 23% Perch ... 2% Rift Koi).
  Until S47 (2026-12-15) every catch was a Perch whatever the rod (the same shifted-roll defect
  as the count).
- **Items** (id page 2, `item::RESOURCE`, stack to 999 in pack and bank): six ores (iron ore is
  the old "Iron Ore" material: one item, `ore(1) == material(1)`, whether it dropped or was mined;
  NPE-10 checked 2026-12-19 that no other stackable shares its name, and its tooltip now reads
  like the other ores), Coal, seven ingots, eight fish (Perch, Catfish, Trout, Eel, Salmon,
  Pufferfish, Swordfish, Rift Koi). **Cooking and food** (protocol 71; Austin, 2026-12-14: fish become food, never potions). Food is its own category (`item::FOOD`, six kinds in `item::FOODS`, ids after the fish so it stacks, trades and banks like a resource; Market buy limit 200). It is cooked on the alchemy table's Cook tab (`workshop::COOKS`, `OP_COOK`) and eaten by double-click from the pack: a long, mild bonus, **one food at a time** (another replaces it; a tincture or potion is separate and holds alongside). Grilled Perch +20 HP 15 min (2 Perch); Smoked Trout +3 VIT 20 min (2 Trout, 1 Coal); Fisherman's Stew +3 DEF 15 min (1 Catfish, 1 Eel, 2 Ditch Weed; tier 2 table); Spiced Salmon +3 ATT 15 min (2 Salmon, 3 Ditch Weed; tier 2); Abyssal Fish Fillet +5 WIS 20 min (2 Rift Koi, 1 Essence; tier 3); Hunter's Feast +40 HP +2 DEF 30 min (1 Swordfish, 1 Pufferfish, 4 Ditch Weed, 1 Essence; tier 3). Effects are Austin's illustrative numbers; recipes, tiers and prices (`town::FOOD_PRICES`) are Claude's first picks. The bonus is added flat after gear, counts down while the character is in the world, is saved (`food=kind:secs`) and shown as a chip with its minutes. Icons are stand-ins (`tools/make_food.py`: the fish, browned, on a plate). Not built: a cooking skill or levels, burnt food, food from anything but fish, bots cooking or selling food. Ores, ingots, coal and fish trade on the Market by the stack since
  protocol 66 (as the thing itself; no buy limit; taken from and collected into the pack's
  stacks); they trade between players.
- **Smelting** (forge, Smelt tab, `OP_SMELT`): 2 ore an ingot, plus 1 coal for cobalt,
  crimsonite and riftsteel. Copper and iron at a tier 1 forge, silver and gold tier 2, the rest
  tier 3 (`workshop::metal_tier`).
- **Workbench**: Tools tab (`OP_TOOL`): Copper Pickaxe 5 Ditch Weed + 5 Iron Ore, Driftwood Rod
  10 Ditch Weed; every other pickaxe 5 ingots of its own metal, rod 3 ingots + 10 Ditch Weed (C);
  bench tier as for smelting. Gear from tier 3 takes ingots beside its materials
  (`workshop::bench_ingots`, C): T3 4 iron, T4 5 silver, T5 6 gold, T6 8 cobalt, T7 40
  crimsonite, T8 80 crimsonite, T9 60 riftsteel, T10 150 riftsteel. A tier 3 bench now makes
  gear up to T10 (was T6). Untiered items cannot be crafted.
- Icons: `tools/import_gather_icons.py <assets>` puts Austin's 32 px icons in the item atlas
  (`res/<kind>`, `pick/<tier>`, `rod/<tier>`, and `node/<kind>` for the world).
- Not done: Market listings for the new items, a use for fish (cooking), mining animation and
  sounds, node art of its own, residents (bots) gathering, cutting back `config::boss_materials`.

**Skilling audit (2026-12-14, after Austin mined three veins and saw one ore).** The server
was counting correctly; the client drew a stack's count only on materials, so ore, ingots, coal,
fish and food all looked like a single item. Pack, loot bag and trade windows now draw the count
for materials, resources and food alike; shift-click from a bag joins an existing stack; the
Market header, bank and coin tooltip show gold as short labels. `kernel/tests/gathering.rs`
`every_node_kind_adds_up_over_several_nodes` works several nodes of every kind and checks the
pack total against the floating +N numbers, a full pack that already holds the stack, and a
full pack that does not (refused, node unspent). Not rechecked on screen: Smelt and Cook tabs.

## Missions, events, battle pass

Built 2026-12-12 (protocol 39). Rules and every reward table: `shared/src/journey.rs`;
authority: `kernel/src/journeys.rs`; client: `client/src/missions.rs`. A "journey" is the
account's (like pets and stations): it moves with the playing character (`World::move_journey`
from `move_purse`) and is saved as the `journey=` field. The kernel has no clock: the server
calls `World::set_today(utc_day)` every tick; days are UTC days since 1970, months and holiday
seasons come from them (`journey::civil`, `month_index`, `season_of`).

**Daily missions** (the Wayfinder, `town::WAYFINDER` (6,-6) in Pocket Dim, skin `sand-nomad`;
walk up, Space). Three a day, rolled at UTC midnight from the character seed and the day, for
a level band (`journey::band`: level 1-2 = ring 1 ... level 19-20 = ring 10). Kinds:
- Kill N of one realm monster kind near the band (`M_KILL`), counted for the killer and
  everyone who shared the kill's XP.
- Slay N realm elites (lair bosses, band 3+, `M_ELITE`).
- Bring N herb/ore/essence (`M_BRING`), turned in at the Wayfinder (partial turn-ins count).
- Bring one weapon/ability/armour/ring of tier T+ (`M_GEAR`), taken from the pack.
- Clear dungeon D N times (`M_CLEAR`): everyone inside when its boss falls.
One free swap a day for an untouched mission. Each pays `mission_reward` (4K gold, materials
by kind and band, 25% of a level, 100 pass points); all three add `BONUS` (4K gold, a dungeon
key that fits your level, 200 points). A gold "!" floats over the Wayfinder while a reward waits.

**World events** (`WorldEvent`, `World::start_event`, `events_step`). First 10 minutes after a
server start, then every 45 minutes; one lasts 20 minutes or until slain. The boss comes down
in ring 4 of the open realm with the most players out in it (retried every minute while no
realm has any), at tier 6 with 5000% health. Ordinary bosses take turns (`EVENT_BOSSES`: the
Rift Titan, the Dread Sovereign, Golem Prime); in a holiday season the season's boss comes
instead (`SEASON_BOSSES`): Frostfall Dec 10-Jan 6 (Rimefather, the Frost Tyrant), Heartsong
Feb 7-21 (Vaela the Heartrender), Bloomtide Mar 20-Apr 20 (The Thornmother), Sunfire Jun 21-
Jul 20 (Solgarath the Sun Wyrm), Hollow Moon Oct 15-Nov 5 (The Hollow Harvester). They are
ordinary content enemies in `enemies.json` (existing skins, attack patterns from other bosses).
Loot: every looter (damage threshold as usual) gets two boss pieces and a 35% egg chance
(Uncommon/Rare, rarely Legendary); a holiday boss's two pieces are one rarity higher and its
egg chance is 60%. Everyone who shared the kill gets 300 pass points. The boss's own dungeon
opens where it fell, for two minutes (Register 3 M5, protocol 97; [world.md](world.md#dungeons-shareddungeonrs-densrs-contentworldjson-dungeons)):
Titan's Breach, The Dread Court, The Prime Foundry, Rimefather's Hall, The Broken Vow (Vaela's),
The Everspring (the Thornmother's), The Last Noon (Solgarath's), The Hollow Fields (the Hollow
Harvester's; built on the `dungeons/resume` branch, 2026-12-15). Start, kill and leaving
are one `[Event]` chat line each (`World::news`, drained by the server), naming the realm by
its name. The client shows a short banner (boss name, health %, time left; season colour) at the
top of the view only in the boss's own realm, and hides it once the boss is in sight: then the
boss health bar takes over and shows the time left beside the phase (it picks the event boss over
other bosses in sight; while another boss's bar is up the banner is hidden). Minimap: a blue
skull (Austin 2026-12-13).
A realm that is retired takes its event boss with it. Testing: `LOTL_EVENT_IN=N` on the
server brings the first event N seconds after the start.
Seasonal loot is "better loot from the season's boss" for now; unique seasonal items with
their own art need new item ids (see the id budget in [roadmap.md](roadmap.md#constraints-to-plan-around)) and art.

**Battle pass** (Esc > Battle pass, or the Pass button under the gold counter). One per
calendar month (UTC), 30 tiers of 500 points. Points: mission 100, bonus 200, login 100,
dungeon clear 40, elite 25, world event boss 300, realm kill 1 (up to 150 a day). Each tier
has a free and a premium reward (`pass_reward`); claimed anywhere safe. Premium costs 10M
gold (about $10, `PASS_PRICE`, burned): Austin chose to wait for Steam for real-money payments
(2026-12-12), so the premium pass is bought with gold until then. Rewards: materials, gold,
mana draughts/tinctures, keys for your level, eggs (Uncommon to Divine), Bank Expansions at
premium 15 and 25. Gold in a month (Austin 2026-12-13: 1M for the pass): 400K on the free
track, 600K on premium (`PASS_GOLD_MONTH`, test `monthly_gold_is_capped`). Points, premium and
claims start again each month.

**Login calendar** (Esc > Login calendar, or the pass window's tab). The old daily gold is
now day N of a 28-day calendar: logging in on a new UTC day takes the next day's reward
(`World::login_day`, called where `grant_daily` was): 15K gold every day (+30K on day 14,
+50K on day 28: 500K a month in all, Austin 2026-12-13, `CALENDAR_GOLD_MONTH`), plus
materials, tinctures, keys and eggs on days 3/5/7/14/21/28 (`calendar_reward`). It counts days
logged in, not dates; it starts again each month; days past 28 give pass points only.

**Reward chest** (MON-007, Austin 2026-12-18 14:34 UTC, protocol 142). Everything a mission, the
three-mission bonus, a pass tier or a calendar day gives except gold waits in the account's reward
chest in the hideout (`journey::REWARD_CHEST_SPOT` (23,13), right of the bank chest; the bank
chest's art tinted gold, labelled "Rewards", the label gold while something waits). Gold still
goes straight to the bank; experience and pass points come at once. The chest holds 24 slots of
item + count (`Journey.chest`, saved as the journey's fifth part, sent with the journey); same
items stack. Walk up (within 0.9 tiles, so it never shares reach with the bank chest) and press
Space: click a slot to take what fits into the pack, or Take all (`OP_CHEST_TAKE`, slot or 255).
Items are only made when taken out: materials through `give_stock` and the ledger, eggs counted
as journey eggs then. A reward whose items don't fit is not paid: mission, bonus and pass Claim
buttons are greyed with "Your reward chest is full" (`journey::chest_room`) and the server
refuses with `REFUSE_CHEST_FULL`; a calendar day still pays its gold and points and keeps the
items back.

## The account's permanent record (phase 7, `shared/src/legacy.rs`)

Austin's three layers: a character's own progression (lost with it), class mastery, and the
account's. The last two are one record per account, `Legacy`, held by whichever of its
characters plays and handed on with the purse (`World::move_purse` calls `move_legacy`, which
adds everything up and loses nothing). Saved in the character line as `legacy=`.

- **Collection log**: every design of worn gear that drops for the player, and how many
  times (`items`, by definition number). Counted when it drops, not when it is picked up, so
  nothing done with a bag counts twice. Only players' drops, never bots'.
- **Boss records**: kills by enemy kind, for everyone who shared the kill. **Dungeon
  records**: clears by dungeon, for everyone inside when the last boss fell.
- **Class mastery points**: the boss's danger (its dungeon's `danger`, or the realm ring) to
  the class that shared the kill; twice the danger more for a clear. Ranks at 100 / 400 /
  1,200 / 3,000 / 7,500 points (`MASTERY_RANKS`). **Each rank gives every character of that class a small
  permanent bonus** (protocol 78, `legacy::MASTERY_REWARDS`): rank 1 +10 HP, rank 2 +10 MP,
  rank 3 +1 ATT, rank 4 +1 DEF, rank 5 +1 SPD. All five together are less than two prestige
  picks; prestige is untouched. `Character.mastery` is kept in step by `World::sync_mastery`
  (on a boss kill, a clear, a restored or moved record) and read in `recompute`. Claude's
  picks, awaiting the balancing pass. Test: `legacy.rs`
  `mastery_ranks_give_their_class_a_small_permanent_bonus`.
- Measured (`kernel/tests/legacy.rs`): six realm bosses slain by one Knight put 3 kinds and 6
  kills on the record, 34 Knight mastery points and none for any other class, and 11 gear
  designs found from 11 drops; the record read back from its save text unchanged, and moved
  whole to the account's next character.
- The **Record** window (Esc menu, protocol 68) shows it: Collection (found gear designs with counts), Bosses (bosses slain, dungeons cleared), Mastery (rank per class, and what the next rank gives; seen in a screenshot). The client asks (`ACT_RECORD`), the server answers (`S_LEGACY`).
- Protocol 79: the record also counts what the account made at its stations (`made`, the Made tab).
- Open: known drop
  sources, set and dimension collections, milestones, titles and achievements; mastery from
  class challenges; first-acquisition as distinct from found.

## Enemy and boss toolkit (phase 4, first slice, protocol 60)

An encounter is still only an enemy row in `enemies.json`: nothing in the engine knows any
boss by name. The row and its phases gained these parts (all optional; old rows read as
before). Code: `shared/src/monster.rs`, the monster pass and `encounter_openings` in
`kernel/src/world.rs`, hazards in `kernel/src/devices.rs`. Tests: `kernel/tests/encounters.rs`.

| Where | Key | Fields | What it does |
|---|---|---|---|
| phase | `move` | `flee`, `charge`, `blink` (+ `distance`) | Keeps that far away; holds there then rushes at three times its speed (2 s wait, 1 s rush); every 3 s appears that far from its target |
| attack | `aim` | `fixed`, `random` (+ `angle`) | Always that compass direction; anywhere in an arc of that many degrees round the target (360: anywhere) |
| phase | `guard_secs` | seconds | A survival phase: nothing hurts it for that long after the phase starts |
| phase | `shield` | `hp` (% of full health), `secs`, `stagger_secs`, `heal` (%) | A shield takes the damage first. Broken in time: stunned in full (bosses too) and Exposed for `stagger_secs`. Still up when `secs` run out: it heals `heal` |
| phase | `adds` | `enemy`, `count`, `radius`, `guarded` | Calls enemies in round it when the phase starts. `guarded`: nothing hurts it while one lives. Adds go when it dies or the fight ends; 24 out at most; an add cannot call adds |
| phase | `hazard` | `device`, `count`, `radius`, `every_ticks`, `on_target`, `damage` | Puts a device row on the ground that works against players (pools, mines, turrets, shrines that heal enemies). Gone with its monster or when the fight ends |
| enemy | `enrage` | `secs`, `damage` (%), `speed` (%) | After that long fighting without a rest its damage and speed change |
| enemy | `boss_loot` | `false` | A boss row that fights as a boss (bar, immunities, calm, leash) but whose death rolls an ordinary kill's rewards: gear, materials, eggs, elixirs. DUNG-007's five minibosses use it so an older dungeon's clear keeps one boss roll (reviewer, 2026-12-17) |
| enemy | `bullet_budget` | a number | The pack is refused if more of its bullets than this can be in the air at once (counted exactly from its attack schedule) |

A hazard's pulse goes past Defence. A hazard's device row is an ordinary device row; its
percentages are of the enemy's standard damage for its tier times `damage`. Shipped hazard
rows: `fire-pool`, `void-mine`, `sentinel-eye`, `mending-shrine`.

Players see the state as a ring round the enemy: blue shielded, white untouchable, red
enraged; a staggered enemy shows the stun's stars. Damage a shield takes counts toward the
loot share, like health.

No shipped enemy uses these yet: the three vertical-slice dungeons (phase 5) are built
with them. Recorded 2026-12-14 on the Mangler's row at tier 3 (6,560 health):

| Mechanic | Result |
|---|---|
| Shield 20%, 5 s, stagger 4 s | 1,312 absorbed, the rest spilled to health, staggered 120 ticks, a 1,000 hit then took 1,014 |
| Shield left up | healed 30% (3,280 to 5,248) when its 5 s ran out |
| Survival 3 s + 3 guarded adds at 50% | untouchable for 3 s and while any add lived; a 500 hit took 494 after the last fell; adds vanish with their caller |
| Enrage at 5 s, 200% | a volley's damage 37 to 74 |
| Flee 8 / Charge 6 / Blink 4 | 3.6 to 8.0 tiles in 8 s / holds at 5.9 then rushes to 1.7 / from 9 to 3.9 tiles |
| Hazards | two fire pools on a player took 39 of 160 in 1.3 s; six out after 6 s (the row's limit); gone when the monster died; enemy turret shots worth 22; shrine healed the enemy 148 in 2 s |
| Aim | fixed: every volley due south-east as set; random 60 degrees: 32 directions in 3 s, all inside the arc |
| Bullet budgets | heaviest shipped enemies: Malgrath and Hollow Harvester 110 bullets in the air, Drakhar 80; a budget of 2 on the Mangler (35) is refused on load |

Added in protocol 84 (`kernel/tests/encounters.rs`, three tests):

| Where | Key | Fields | What it does |
|---|---|---|---|
| enemy | `stagger` | `hp` (% of full health), `window_secs`, `secs`, `rest_secs` | A stagger meter. Damage fills it; `hp` worth inside the window staggers the enemy (stunned in full, a boss too, and Exposed) for `secs`. The meter empties when the window passes, and does not fill during the stagger or for `rest_secs` after. Players see the same stars as a broken shield |
| device | `hp` on a hazard's row | a number | A hazard that can be destroyed: players' shots hit it (a shot that does not pierce stops there) and it goes when its health does. Enemy shots still pass it by |
| phase | `becomes` | an enemy id | An enemy form: when the phase starts the enemy becomes that other enemy row (look, size, phases, attacks) with the same share of health. It turns back when the fight starts over or nobody is near. Four changes a fight at most. Loot, kill counts, blueprints, missions and feats go by the row it began the fight as (`first_kind`, 2026-12-14), so a dungeon names one boss whatever form it falls in. First shipped use: The First Beast (Primordial Grove) |

Shipped uses: stagger meters on the Carrier, the Stargazer and the Arbiter (12% of health
inside 4 s: 2 s, then 12 s of rest) and Patient Zero (8% inside 4 s: 2.5 s, 15 s rest);
the Architect's Hand's Sentinel Eye (400 health) and the Mending Shrine (300) can be shot
down. **No shipped enemy changes form yet**: the three outlines do not ask for it, so the
key is tested on an edited row only. Recorded: 10% inside 3 s staggered the Mangler for 60
ticks; a 300-health shrine fell to a level-20 Knight in 14 ticks; at 40% the Mangler became
the Carrier with 39% of the Carrier's health and was itself again once left alone.

Not built yet: a bar that shows the stagger meter filling or a hazard's health, bots
avoiding hazards and telegraphs or shooting hazards down, editor pages for the new
parts (the dev client's enemy fields and the editor edit moves and aims only).

### Telegraphs (protocol 73)

Two kinds of warning, both data. Tests: `encounters.rs`
`a_telegraphed_attack_shows_its_mark_first_and_keeps_its_aim`, `a_delayed_hazard_warns_before_it_hurts`.

- **A mark before an attack.** A device row with `"mark": {"shape": "ring" | "cone" | "line",
  "length": tiles, "arc": degrees (cone) | "width": tiles (line)}` only shows: no pulse, burst,
  fire, trigger or hp, life at most 150 ticks. An attack row names one with `"warn": "<device>"`.
  The mark is laid where the enemy stands, the mark's life before the attack fires, pointing
  where the attack will go. The aim is fixed at that moment (walking out of it works), the
  enemy stands still until it has fired, and an attack whose mark was never shown (the phase
  began mid-beat) does not fire. The pack is refused if `warn` names a device without a mark or
  one that lasts as long as the attack's `every_ticks`. Shipped marks: `warn-burst` (ring 3
  tiles, 0.8 s), `warn-cone` (70 degrees, 7 tiles, 0.67 s), `warn-cone-wide` (90 degrees, 0.8 s),
  `warn-line` (9 by 1.2 tiles, 0.8 s). A ring mark means "a burst all round is coming"; its
  radius is a sign, not the bullets' reach.
- **A hazard that waits.** A pulsing device row with `"delay_ticks"` does nothing for that long
  and is drawn as a white outline filling up. Fire Pool, Infection Pool and Rift Tear wait 30
  ticks (1 s).
- **Drawn** (`client/render.rs` `mark`): the whole shape faintly, white edges, and a fill that
  grows from the enemy outward until the attack comes, so it reads by shape and motion, not
  colour. Marks lie on the ground under everything.
- **Who has them now** (16 attacks, Claude's picks): The Carrier (spore burst), Patient Zero
  (meat hook line, spore bursts), The Stargazer and The Last Astronomer (star orbits, arc-orb
  ring), The Arbiter (great cleave cone, whirl blades), The Architect (great orb cones and ring).
  Fast patterns (every third of a second) are not telegraphed: they are the bullet field.
- Measured: mark shown 24 ticks (0.8 s) before the attack, aim kept after the target moved 5
  tiles; an infection pool first hurt at its tick 33 with a 30-tick warning.
- Seen on screen: the cone (one headless screenshot on a test pack). Not seen: ring, line, the
  hazard outline; nothing played by a person. No sound cue yet. No other boss has marks.

#### Telegraph consistency (readiness audit, 2026-12-19)

Fixes from `docs/readiness/audit-gameplay-consistency-2026-12-19.md`. Marks and hazard
delays only: no damage, health, cooldown, drop or reward number changed. Content only, no
`PROTOCOL` bump (the content hash refuses a client with another pack).

- **GPL-04, hard crowd control.** Every boss attack that stuns, paralyses, silences, dazes,
  confuses, hexes, petrifies, holds in stasis, time-locks or banishes (`report::HARD_CC`) now
  shows a mark first, as Malgrath's paralysing cleave always did: `warn-cone` on the stunning
  heavy arrows of the Iron Warden, Golem Prime and Vorthak and on the Hollow Harvester's
  paralysing cleave, `warn-burst` on Drakhar's paralysing great-orb ring, `warn-cone-wide` on
  the Herald of the Void's silencing wisps (72 degrees; the audit missed this one). Test:
  `encounters.rs` `every_boss_attack_with_hard_cc_is_telegraphed` (`report::unwarned`).
  What a mark changes besides the picture (the protocol 73 rule): the aim is fixed when the
  mark appears, the boss stands still while winding up, and the first beat of a phase entered
  mid-beat does not fire.
- **GPL-02, split orbs.** Sir Mordrake, Drakhar, the Tomb King and the Gatekeeper fire two
  great orbs that part about 16 degrees either side of the aim; their `warn-line` marked the
  safe lane between them. They now show `warn-cone` (70 degrees covers both lanes). The cone
  is 20 ticks (0.67 s) where the line was 24, so the aim is fixed 4 ticks later; the period is
  the same. Test: `a_line_mark_announces_one_shot_and_split_orbs_get_a_cone` (no line mark on
  a volley of more than one shot). Follow-up, not changed: 26 older cone marks are narrower
  than the fan they announce (the test prints the count).
- **GPL-03, scorch on the target.** Golem Prime (Heart of the Forge) and Solgarath (Last Noon)
  dropped the Incendiary's `scorch` on their target, which burns the tick it lands. New device
  row `scorch-mark` (appended, row 108; ids never renumbered): `scorch` with `delay_ticks` 30
  like the other boss hazards, `life_ticks` 150 so it still burns 120 ticks (8 pulses, as
  before), `limit` 6 so three old ones are not culled while three new ones arm. Same name,
  colour and art (`dv-scorch-mark` in `sprites/props/index.json` points at `dv-scorch.png`).
  The players' `scorch` is unchanged. Tests: `every_hazard_dropped_on_a_target_warns_before_it_hurts`
  (all 19 targeted hazard rows laid on a player: nothing harms before its 30-45 tick warning),
  and `report::unwarned` flags a boss hazard with no delay.
- **GPL-08, bosses outside dungeons.** The world event bosses (Rift Titan, Dread Sovereign,
  Golem Prime), season bosses (Frost Tyrant, Heartrender, Thornmother, Sun Wyrm, Hollow
  Harvester), region and lair bosses (General Rotgut, Iron Warden, King Grubnak, Old
  Tuskfrost) and the Abyss elites (Pit Fiend, Brimstone Colossus, Herald of the Void, Cinder
  Matriarch) had no mark at all. 38 attacks gained one, by the rule their dungeon twins follow
  (Rimefather, Vaela, Thornmother, Solgarath, Malgrath): every attack of 150% damage or more
  that fires at most once a second, and the phase-1 opening ring; shape by the volley (one
  shot `warn-line`, a ring `warn-burst`, a fan up to 70 degrees `warn-cone`, wider
  `warn-cone-wide`; the Hollow Harvester's three great orbs `warn-cone-wide` as Malgrath's).
  Fast streams stay unmarked. Heartrender and the Cinder Matriarch hit for at most 100%, so
  only their opening ring is marked. Test: `bosses_outside_dungeons_telegraph_their_heavy_attacks`
  (every elite, region, lair, event and season boss row).

### Dungeon loot tables (protocol 74)

A dungeon row in `world.json` may carry `"loot": [{"item": "<items.json key>", "from":
"<enemy id>" (default: its boss), "per_1000": odds}]`, at most 24 rows. When that enemy dies
in that dungeon, every row is rolled on its own for every looter, on top of the ordinary
drops, and scaled by the looter's loot luck and the loot boost. Code: `dungeon::Loot`,
`World::roll_loot`. Test: `encounters.rs` `slice_dungeons_drop_their_own_tables` (odds turned
to certain: the boss leaves exactly its rows, the miniboss its own, a minion none).

| Dungeon | From the last boss | From the miniboss | Some piece per clear |
|---|---|---|---|
| Quarantine Sector | The Black Plague: Patient Zero, Final Infection, Containment Suit (6 each); Survivor: Last Breath, Survivor Garb (3 each) | The Carrier: Carrier's Seal (8) | 3.2% |
| Dead Observatory | The Last Astronomer: Dead Star, Celestial Collapse, Robes of the Observatory; The Living Storm: Thunderstrike, Eye of the Tempest, Stormcaller's Mantle (5 each); Astral Conductor: Endless Circuit, Vestment (3 each) | The Stargazer: Orbit of Eternity, Charged Halo (8 each) | 5.2% |
| Primordial Grove | The First Beast (any form): Ancient Root, Heart of the Wild, Primordial Hide, Circle of Life (6 each); Plan: Heart of the Wild (4) | The Ancient Stag: Huntsman's Oath (5), Hunter's Mark (8) | 4.1% |
| Crownless Keep | The Fallen King: Kingsbane, Heart of the Fallen, Usurper's Plate (6 each); The Last Ballad: Final Verse, Instrument of Echoes, Wandering Maestro's Coat, Ring of Harmony (3 each); Plan: Kingsbane (4) | The Usurper: Crownless Signet (8) | 4.2% |
| Deadman's Crossing | The Last Lawman: Frontier Justice, Dustwalker Coat (6 each); Outlaw's End (8); Hand of Fate (4); Plan: Frontier Justice (4) | The Hangman: Badge of the Marshal (8) | 3.6% |
| Blacksite | The Black Division: Final Directive, Project Overkill, Black Division Carrier (6 each); Command Insignia (8); Plan: Final Directive (4) | Project Cerberus: Heart of the Incursion (8) | 3.8% |
| Broken Hour | The Timekeeper: Chronomancer's Mantle, Yesterday (6 each); Tomorrow (8); Paradox (4); Plan: The Final Second (4) | The Second Hand: The Final Second (8) | 3.6% |
| Hollow Prison | The Otherworldly Pact: Covenant, Pactbound Robes (6 each); Mace of the Gatekeeper (8); Ring of the Familiar (4); Plan: Covenant (4) | The Jailer: Otherworld Seal (8) | 3.6% |
| Reflection | The Unseen: Silence, Shadowstitched Vest (6 each); Veil of Nothing (8); Widow's Tear (4); Plan: Silence (4) | The Doppelganger: The Missing Finger (8) | 3.6% |
| Uncreation | The Unmaker: Eye of Nowhere, Wand of the Last Word (6 each); Book of Unwritten Names (8); Singularity (4); Plan: Book of Unwritten Names (4) | The Oblivion Herald: Mantle of Nobody (8) | 3.6% |
| Forgotten Hamlet | The Hollow Bailiff: Broken Compass (6); The Last Ballad: Final Verse, Instrument of Echoes, Wandering Maestro's Coat, Ring of Harmony (2 each); Plan: Broken Compass (4) | The Constable: Wanderer's Shroud (6) | 2.4% |
| Witchmire | The Hollow Coven: Witching Hour, False Idol, Coven Mother's Robe (4 each), Binding Circle (3); Mother Malice: The Liar's Facet (8); Plan: The Liar's Facet (4) | Sister Rot: The Living Tome (8) | 3.5% |
| Bunker 17 | The Black Division: Final Directive, Project Overkill, Black Division Carrier (4 each); The Iron Legion: Commander Voss's Legionbreaker (8); Plan: Legionbreaker (4) | Captain Mercer: Command Insignia (6) | 3.0% |
| Crimson Monastery | The Silent Moon: Moonless Blade, Falling Star, Nightwalker Garb; The Exiled Shogun: Empty Sheath, Exile's Armor (4 each); Lord Akatsume: Dishonor (8); Plan: Dishonor (4) | The Head Disciple: Broken Crest, Eclipse Band (6 each) | 4.4% |
| Convergence | Riftwalker: ring, Vestment, Plate, Garb; Nullstone; Black Sun (8 each); Architect's Seal, Realitybreaker, The Origin, Mantle of Creation (6 each) | The Arbiter: Echo Chamber (8) | 8.0% |

Sources follow the content design's "Source:" lines; every number is Claude's pick. Not
built: no window shows a dungeon's table; the other ten dungeons have no table; set pieces
also still drop from the old Untiered rolls.

**The six unique rewards (protocol 90, integration review 2 item 6).** The design named them
without slot, class or mechanic for the Convergence four, so everything in this table is
Claude's provisional definition, to be changed in playtesting. All are Untiered rows appended
to `item::UT_ITEMS`; each has an `effect-*` one-piece set row and, for the weapons, a `pattern`.

| Item | Slot, who wears it | Source (per 1,000) | Budget | Mechanic |
|---|---|---|---|---|
| Vial of Black Rot | Poison ability, Assassin | Quarantine Sector boss, 6 | danger 4, ability power 6 | Contagion: an enemy killed while Poisoned leaves Black Rot (Poisoned 4 s, 25% pulses); what it poisons or kills spreads it again, 3 times at most (2026-12-15, docs/unique-rewards.md) |
| Event Horizon | Staff, staff classes | Dead Observatory boss, 5 | danger 12, power 8 | Two piercing bolts curve back across each other (110% each, 120% range); every 4th attack a Singularity opens where they end and draws ordinary enemies in (2026-12-15) |
| Realitybreaker | Greatsword, greatsword classes | Convergence boss, 6 | danger 20, power 10 | Piercing swing at 130% range and 85% rate; every 3rd swing a Dimensional Fracture opens where it ends, half a second later: 120%, Armor Broken (2026-12-15) |
| The Origin | Orb ability, orb classes | Convergence boss, 6 | danger 20, ability power 8 | Every 2nd cast a Temporal Anomaly for 3 s: Temporal Slow on ordinary enemies, Exposed on all, bosses included (2026-12-15) |
| Mantle of Creation | Robe armour | Convergence boss, 6 | danger 20 | MP 50, DEF 11, WIS 10; enemy status effects last 25% less; every 300 mana spent a Pulse of Creation heals allies near and armours them (2026-12-15) |
| Architect's Seal | Ring, everyone (shared ring 41) | Convergence boss, 6 | danger 20 | HP 120, ATT 7; status effects last 15% less; each cast echoes at 40%, at most once every 4 s (2026-12-15) |

Dungeon share of one clear's Untiered odds rises with the added rows (Quarantine 3.8%,
Observatory 5.7%, Convergence 8.0%). Icons are stand-ins from their families; see the
missing-art register. Level: automated tests passed (every proc fired one by one, both weapons
measured); none seen in a human run.

### Real-damage runs (protocols 75-76, table of protocol 87)

`kernel/tests/dungeon_runs.rs`: parties of residents played by the resident brain enter a
dungeon through its entrance and play it. Nobody is invulnerable and nothing is scripted:
they are hurt, drink potions, die, flee when out of potions, and set objectives right by
standing at them. Gear: level 12 in tier 4 for the tier 4 dungeons; level 20 in T10 weapon
and armour, T8 ability, a T5 ring and every elixir for the others (no sets, no Untiered).
Two older dungeons of the same tiers run beside the slice as the yardstick. A bot is a poor
dodger, so read the rows against the yardstick, not as what a person would do. "Cleared"
means the boss died by a blow.

| Dungeon | Solo knight | Knight + paladin | Mixed four | Ranged four | Melee four | Mixed eight |
|---|---|---|---|---|---|---|
| Renegade Keep (tier 4, older) | cleared 73 s, 0 deaths | timed out, boss at 72% | cleared 47 s, 0 deaths | cleared 39 s, 0 deaths | cleared 51 s, 0 deaths | cleared 45 s, 0 deaths |
| **Quarantine Sector** (tier 4) | cleared 95 s, 0 deaths | cleared 117 s, 1 deaths | cleared 81 s, 3 deaths | cleared 44 s, 0 deaths | cleared 42 s, 0 deaths | cleared 41 s, 2 deaths |
| Riftbloom Hollow (tier 10, older) | cleared 70 s, 0 deaths | timed out, boss at 20% | cleared 46 s, 3 deaths | cleared 234 s, 4 deaths | cleared 21 s, 1 deaths | cleared 39 s, 2 deaths |
| **Dead Observatory** (danger 12) | cleared 152 s, 0 deaths | cleared 93 s, 2 deaths | cleared 98 s, 2 deaths | cleared 52 s, 0 deaths | cleared 61 s, 1 deaths | cleared 58 s, 0 deaths |
| **Convergence** (danger 20) | lost 40 s, boss at 98% | lost 42 s, boss at 84% | lost 45 s, boss at 100% | lost 31 s, boss at 80% | lost 32 s, boss at 100% | cleared 109 s, 5 deaths |
| **Primordial Grove** (danger 11) | cleared 75 s, 0 deaths | lost 24 s, boss at 100% | cleared 49 s, 1 deaths | cleared 28 s, 1 deaths | cleared 34 s, 1 deaths | cleared 37 s, 2 deaths |
| **Crownless Keep** (danger 13) | cleared 122 s, 0 deaths | cleared 81 s, 1 deaths | cleared 79 s, 0 deaths | cleared 57 s, 0 deaths | cleared 47 s, 0 deaths | cleared 55 s, 3 deaths |
| **Deadman's Crossing** (danger 14, 2026-12-15) | cleared 129 s, 0 deaths | cleared 75 s, 0 deaths | cleared 76 s, 1 deaths | cleared 52 s, 0 deaths | cleared 53 s, 0 deaths | cleared 55 s, 0 deaths |
| **Blacksite** (danger 15, 2026-12-15) | timed out 91 s, boss at 75% | cleared 82 s, 0 deaths | cleared 77 s, 3 deaths | cleared 99 s, 2 deaths | cleared 59 s, 2 deaths | cleared 56 s, 0 deaths |
| **Broken Hour** (danger 16, 2026-12-15) | lost 38 s, boss at 100% | cleared 110 s, 0 deaths | cleared 231 s, 0 deaths | cleared 102 s, 4 deaths | cleared 68 s, 1 deaths | cleared 67 s, 0 deaths |
| **Hollow Prison** (danger 17, 2026-12-15) | cleared 163 s, 0 deaths | cleared 135 s, 2 deaths | cleared 155 s, 4 deaths | cleared 79 s, 3 deaths | cleared 77 s, 0 deaths | cleared 78 s, 0 deaths |
| **Reflection** (danger 18, 2026-12-15) | lost 163 s, boss at 3% | cleared 244 s, 1 deaths | cleared 143 s, 0 deaths | cleared 82 s, 0 deaths | cleared 69 s, 0 deaths | cleared 63 s, 4 deaths |
| **Uncreation** (danger 19, 2026-12-15) | timed out 576 s, boss at 45% | cleared 327 s, 1 deaths | cleared 129 s, 0 deaths | cleared 92 s, 1 deaths | cleared 96 s, 0 deaths | cleared 81 s, 1 deaths |
| **Forgotten Hamlet** (danger 1, level 3 in tier 1 gear, 2026-12-15) | cleared 33 s, 0 deaths | cleared 35 s, 0 deaths | cleared 30 s, 0 deaths | cleared 23 s, 0 deaths | cleared 19 s, 0 deaths | cleared 30 s, 0 deaths |
| **Witchmire** (danger 6, level 13 in tier 5 gear, 2026-12-15) | cleared 161 s, 0 deaths | lost 52 s, boss at 100% | cleared 106 s, 0 deaths | cleared 76 s, 0 deaths | cleared 87 s, 2 deaths | cleared 78 s, 3 deaths |
| **Bunker 17** (danger 7, level 14 in tier 6 gear, 2026-12-15) | cleared 154 s, 0 deaths | cleared 138 s, 0 deaths | cleared 125 s, 0 deaths | cleared 88 s, 2 deaths | cleared 80 s, 1 death | cleared 72 s, 0 deaths |
| **Crimson Monastery** (danger 8, level 15 in tier 7 gear, 2026-12-15) | cleared 96 s, 0 deaths | cleared 87 s, 0 deaths | cleared 69 s, 0 deaths | cleared 47 s, 0 deaths | cleared 60 s, 0 deaths | cleared 55 s, 0 deaths |
| Convergence, everyone in their class set |  |  | lost 23 s, boss at 99% | lost 36 s, boss at 99% |  | lost 106 s, boss at 57% |

One of a mixed four losing its connection ten seconds into Quarantine Sector: lost 42 s, boss at 97%
(the three left are not enough for it). Every party set the objectives right.

Read as measured (after the residents learned to read the ground, below): Quarantine Sector
is cleared by all six parties (it was 4 of 6; its older peer 5 of 6) and the Dead
Observatory by all six (its peer 5 of 6). **Convergence is cleared once in nine runs**, by
the mixed eight with five deaths, at its **designed damage**: the fifth taken off its
ordinary enemies and the Arbiter for the residents' sake (e5931f9) is put back, as Austin's
second integration review asks (a pinnacle is not made easier because bots cannot play it).
Parties of four die there in 25 to 45 seconds with most of the minions standing: they lose
to the number of shots in the first rooms, not to the Architect's telegraphs, which they
now walk out of. That is numerical pressure, and whether it is right is for a human run.

#### Residents that read the ground (integration review 2, item 5)

What a resident does now that it did not, all through what a client can see (`Senses`):
- **Telegraphs and ground effects.** `Senses::hazards_near` lists the enemy's marks, pools
  that pulse harm and traps (`HazardView`: ring, cone or line, as drawn). `brain::danger`
  scores where eight ticks of a move would leave it by how deep inside it would stand, so
  it leaves by the short way and does not walk in. Its reaction delay and lapses apply as
  they do to bullets. Unit test `a_resident_walks_out_of_warned_ground_by_the_short_way`.
- **Breakable hazards first.** A Sentinel Eye or Mending Shrine in weapon reach and in
  sight is shot before the enemy it serves.
- **Weapon distance.** A weapon that reaches past four tiles is used at three fifths of
  its reach or more (`keep_range`), whatever the resident's taste for closing in.
- **Healing and support.** A class whose ability reaches allies casts it when anyone in
  its reach is under 65% health (`Senses::wounded_near`), not only when it is hurt itself,
  and a healer walks to someone under 50% who is out of reach.
- **Abilities.** An absorb shield goes up when shots are near and it is down.
- Unchanged: objectives before a sealed boss, what can be hurt before what cannot, potions
  by health, fleeing when out of them.
Not done: stepping out of a line of fire to save an ally, saving burst for a stagger
window, choosing a consumable other than the health potion.

How the table moved: protocol 83 took away the two seconds of Invincible a dash gave by
mistake, and Quarantine fell to 2 of 6 (the melee four, with its Samurai, died at 17%).
Protocol 84 gave the Carrier, the Stargazer, the Arbiter and Patient Zero stagger meters
(below): burst damage now buys the party two seconds, and both dungeons went up.
Convergence had never been cleared: the trace showed the whole cast fighting inside fifteen
seconds and characters dying with thirty potions unused, so the attacks of its four
ordinary enemies and the Arbiter do a fifth less now (enemies.json). The Architect is as
the outline has it.

What the first runs found, and what was changed (the first table, before any fix, had the
slice dungeons cleared once in eighteen runs):
- **A bug:** any enemy with a boss's row dying in a dungeon counted as its clear: an exit
  opened and the instance closed soon after. The Carrier, the Stargazer and the Arbiter are
  such minibosses, so killing one put the party out of the dungeon about a minute later.
  Only the dungeon's own boss (the last of its cast) clears it now (`world.rs`).
- `config::monster_dmg` climbs 3 a danger level past 10, not 6 (danger 20: 115 a bullet,
  was 145). Defence comes off each bullet whole, so the old slope hit a plated character
  four times as hard at danger 20 as at danger 10.
- Residents leave a sealed boss alone and stand by the nearest control (`Senses::objective`),
  and aim at what can be hurt before what cannot (`MonsterView.untouchable`): a boss behind
  its anchors is left for the anchors.
- Quarantine Sector: every attack but the telegraphed meat hook does a fifth less, the
  soldier's stream fires every 10 ticks at 60% (was 6 at 70%), Patient Zero's last claw fan is
  5 wide (was 7).
- Convergence: laid out as a keep, not one pit (the whole cast woke at the door); the
  Architect notices from 11 tiles (was 15); the Architect's Hand streams every 12 ticks (was 8).

- Convergence, second pass (after protocol 82): its enemies notice from closer (Rift Guardian
  and Convergent Entity 7 tiles, Architect's Hand 8, the Arbiter and the Architect 9; were
  10-12), so a party meets the keep a pack at a time. Parties now last one to three minutes
  where they lasted half a minute, and still none clears it. The Architect was left as
  designed: tuning a pinnacle boss down until bots that cannot dodge beat it would make it
  trivial for a person.
- **A finding on builds:** a class set is weaker than plain tier 10 where raw numbers decide.
  Untiered pieces count as tier 8 (abilities tier 6), so a level-20 Mage has 667 health in
  its set against 986 in tier 10 with a health ring. Sets trade that for their bonuses and
  proc; in these runs the trade did not pay (ranged four in sets died in 32 s, in tier 10
  lasted 62 s; the mixed four did better in sets). Whether Untiered and set gear should
  count as tier 8 now that tiers 9-10 exist is Austin's call.

Not done: Convergence cleared by any bot party; a human playing any of it.

## Vertical slice 1: Quarantine Sector (phase 5, protocol 61)

The first of the three slice dungeons (Austin's content design, dungeon 04, danger 4:
infection pools and charges). Tier 4, `fort` layout, key dropped by the ruined town's
zombies (15 in 1,000). Everything is rows in `enemies.json` and `world.json`; no code names
any of it.

| Enemy | Row | What it does |
|---|---|---|
| Infected Survivor | `infected-survivor` | closes in, claws, spits bile (Sick) |
| Runner | `infected-runner` | `charge`: holds at 5 tiles, then rushes |
| Bloated Infected | `bloated-infected` | slow; leaves an infection pool every 4 s, two every 2 s below 30% |
| Infected Soldier | `infected-soldier` | `flee`: keeps 5 tiles away, rifle bursts and stray shots (`random` aim) |
| The Carrier (miniboss) | `the-carrier` | pools on its target; at 50% calls three Runners and keeps away |
| Patient Zero (boss) | `patient-zero` | Austin's outline. 100-70%: aimed fans (claws, bile, a hook) and charges. 70-35%: infection pools on its target and four Runners (the adds cap holds). 35-0%: radial bile and spore rings turning against each other, and charges. Enrages after 3 minutes |

Infection pools (`infection-pool`): 30% of the enemy's damage every half second past
Defence, and Poisoned for 3 s. Minibosses: an ordinary dungeon's `elites` now stand at the
homes nearest the midpoint between the way in and the boss (up to three).

Recorded 2026-12-14 (`kernel/tests/encounters.rs`): the dungeon opened with 3 Survivors,
3 Runners, 2 Bloated, 3 Soldiers, The Carrier and Patient Zero (a five-seat test world; a
full one has more homes). Patient Zero has 10,350 health; against a steady 1,800 damage a
second its stages began at 0 s, 2.7 s and 5.0 s and it fell at 7.4 s, with 4 adds, 3 pools
and 53 hostile bullets in the air at most (its schedule peaks at 71, budget 160); a player
who never moved would have been hit 55 times. Its Runners and pools went with it.

Open for this dungeon: its own rewards (the content design's class items and the
Contamination set wait for item definitions in phase 6; today it drops the undead theme's
ordinary gear), real art (zombie stand-ins; Patient Zero wears `zombie-clown`), an
objective beyond "kill the boss", a played run by a person.

Enemy kinds were widened again in protocol 89 (32,000; ARCHITECTURE-SPEC "Content ids"). Both limits were widened in protocol 72 (250 enemy kinds, 64 dungeons). As first met: enemy kinds were 7 bits on the wire (128; 95 used, the twenty
dungeons of the design need about 120 more); `MAX_DUNGEONS` is 16 (11 used). Both must be
widened before phase 8.

## Vertical slice 2 and 3: Dead Observatory and Convergence (phase 5, protocol 62)

**Danger.** A dungeon row may give `danger` (1-20) above its `tier`. Health, damage and
Defence of everything inside (adds and hazards too) go by danger, on the same formulas the
rings use, which run on past 10 unchanged. `tier` stays 1-10 and is what loot, keys, portal
art and experience go by until the world itself grows (phase 8). At danger 12 a standard
enemy has 2,100 health and a bullet does 97 before Defence; at danger 20, 3,300 and 145.

**Dead Observatory** (`dead-observatory`, tier 10, danger 12, `keep` layout; key from
necromancers, bone sorcerers and dread knights, 10 in 1,000). Orbit, gravity, convergence.

| Enemy | What it does |
|---|---|
| Astral Wraith | `blink` round its target, hex fans, stray shards |
| Orbiting Eye | circles; stars that orbit where they were fired (`star-orbit`) |
| Starborn Construct | slow; opens with a 25% shield (6 s; broken: staggered 3 s) |
| Void Scholar | `flee`; arc orbs; lays a void mine under its target |
| The Stargazer (miniboss) | orbiting stars and shard fans; below 50% blinks and lays mines |
| The Last Astronomer (boss) | Austin's outline. 100-75%: two rings of orbiting stars and the shards and embers that leave them. 75-45%: three Shield Anchors guard it; destroy them. 45-0%: a ring with one open wedge that turns (20 orbs over 300 degrees, 6 degrees a volley) and a counter-spiral. Enrages after 4 minutes |

**Convergence** (`convergence`, tier 10, danger 20, `pit` layout; key from the Demon Lord,
Sir Mordrake and the Tomb King, 30 in 1,000). The pinnacle; the Abyss stays the realm's finale.

| Enemy | What it does |
|---|---|
| Rift Guardian | `charge`; opens with a 20% shield |
| Convergent Entity | `blink`; orbs and orbiting stars |
| World Fragment | slow, rocks and fixed-direction rings; below 40% tears the ground (`rift-tear`) |
| Architect's Hand | `flee`; fireballs; sets a Sentinel Eye (an enemy turret) |
| The Arbiter (miniboss) | cleaves and two fixed rings that interleave; at 50% untouchable 2 s, calls two Entities, charges |
| The Architect (boss) | Austin's outline, five stages. 100-80%: alternating rings. 80-60%: four Dimensional Anchors guard it. 60-40%: twenty seconds nobody can shorten, walls of great orbs with one gap that jumps 47 degrees each wall. 40-20%: the arena fills with rift tears (up to 12). 20-0%: rings, spiral, orbs and tears together, blinking. Bounded enrage: 130% after 8 minutes |

Recorded 2026-12-14 (`the_slice_dungeons_open_with_their_casts`, `the_slice_bosses_play_their_phases`):

| Boss | Health | Fought at | Stages began (s) | Fell | Adds | Hazards | Bullets in the air (most / schedule / budget) | Untouchable | Hits on a player who never moved |
|---|---|---|---|---|---|---|---|---|---|
| Patient Zero, danger 4 | 10,350 | 1,800/s | 0, 2.7, 5.0 | 7.4 s | 4 | 3 | 53 / 71 / 160 | 0 | 55 |
| The Last Astronomer, danger 12 | 35,700 | 4,500/s | 0, 2.9, 9.9 | 14.1 s | 3 | 0 | 164 / 164 / 320 | 129 ticks | 21 |
| The Architect, danger 20 | 79,200 | 9,000/s | 0, 2.6, 10.2, 32.1, 34.1 | 36.1 s | 4 | 3 | 63 / 61 / 420 | 771 ticks | 53 |

Each dungeon opened with its four enemies, one miniboss and its boss, all at the row's
danger. These fights are scripted (a player who cannot be hurt, a steady hit every tick),
so they prove the stages run in order and clean up after themselves, not that the fights
are fair: nobody has played them.

Open for the whole slice: objectives (containment controls, instruments, the Stargazer's
treasure chamber need interactable objects in dungeons, which do not exist yet); the
dungeons' own drops (phase 6); a rotating safe wedge and gap walls are built from fans and
rings, not true walls; real art (all stand-ins: Astronomer wears `seraph-knight`, Architect
`void-herald`, anchors `arcane-elemental`); tuning by play.

## Dungeon objectives (phase 5, protocol 63)

A dungeon row may name an `objective`: a device row with `objective_secs`, and how many.
When the dungeon opens they stand beside minion homes spread along the way in (by distance
from the entrance), and the boss is sealed (untouchable, white ring) until every one is set
right. A player sets one right by standing within 2 tiles and pressing the interact key
(F): the same three-second work as an ore vein, with the same bar; walking off undoes it.
Nothing is given and no tool is needed. A resident (bot) does not press keys: one within
8 tiles for the objective's seconds sets it right. Objectives go when their boss dies.

Shipped: Quarantine Sector has two Containment Controls; Dead Observatory three
Instruments; Convergence none. Recorded 2026-12-14
(`quarantine_sector_boss_is_sealed_until_both_controls_are_restored`): a 5,000 hit did
nothing to Patient Zero while a control stood; leaving at 1.5 s restored nothing; after
both were restored the same hit took 4,991.

Not built: the Stargazer's optional treasure chamber, a counter on screen ("1 of 2"), and
objectives of other kinds (escort, survive, collect). Not seen in a running game yet.


### Inspired weapon damage (`--inspired-dmg`, CLASS-002, off by default)

With the server switch on, an Inspired character's weapon hits 20% harder (`progression::INSPIRED_DMG_PCT`); the dev knob `inspired_dmg` sets any percent when the switch is off. Ballad (the Bard's style 0) is the only source of Inspired, and it reaches everyone within 5 tiles, the Bard included, so it raises party damage too. Inspired is one status bit, so several Bards never stack it; it multiplies with Damaging (1.25 x 1.2 = 1.5 on weapon damage). The Ballad text reads "All nearby are Inspired: their shots fly farther", and adds "and hit 20% harder" when the client learns the switch (second crafting byte bit 2) or the knob is above 0 (`class::ability_text`, `EconConfig::inspired_pct`, which the kernel reads too; GPL-05 2026-12-19, replacing REV-085's "if enabled", which players cannot do). Character select, before any world is joined, shows the range part only. Measurements: [class-builds-dr12-2026-12-16.md](class-builds-dr12-2026-12-16.md), last section.
