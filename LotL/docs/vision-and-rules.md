# Vision and standing rules

## The pitch

> The boundaries between realities have shattered. An unexplained multiversal incursion has
> connected countless worlds, bringing together civilizations, creatures and warriors from across
> time and existence. Ancient kingdoms, modern civilizations and supernatural horrors now coexist
> in a fractured universe. Amid the chaos lies a sanctuary connecting these realities through
> mysterious portals.

LotL is a top-down 2D pixel-art online action RPG: a bullet-hell shooter with a real,
player-driven economy. Classes mix modern and fantasy eras (Soldier with a rifle beside a Knight
with a sword). The sanctuary is **Pocket Dim**; its portals lead to generated **realms**, and
from those into **dungeons**.

Internal references (never in player-facing text): Realm of the Mad God for combat, loot,
rarity, stat caps and shared gear between classes; Old School RuneScape for the economy (Grand
Exchange, stackable coins, trading, price tracking). **Never mention RotMG, "like RotMG", or
other games in game text. LotL is its own game.**

## The core game loop

1. Sign in, pick a world (region), pick or make a character (8 classes).
2. Arrive in **Pocket Dim** (safe hub): Market, Shop, Ascendant (prestige), realm portals,
   hideout entrance, player trading.
3. **Hideout** (private room): bank chest, incubator (pets), forge/anvil, workbench,
   enchanting table, alchemy table.
4. Step into a **realm**: an island of twenty danger rings, harder outward, ten themed regions,
   roaming monsters, boss lairs (elites), points of interest, dungeon portals. No PvP and no
   Wilderness (Austin, 2026-12-14): teleports work anywhere with a 10 s cooldown.
5. Kill monsters for XP and **personal loot bags** (gear, materials, potions, keys, eggs).
   Damage dealers share loot rolls and XP.
6. Run **dungeons** (from dropped portals, keys, or the standing Overgrown portals past the
   ditch); a way-out portal opens where the boss falls.
7. Every realm counts elite kills; at 90 it **collapses** and pulls everyone in it into
   **the Abyss** (three boss stages, final boss Malgrath, loot for everyone).
8. Back in Pocket Dim/hideout: bank, craft, enchant, sell on the Market, buy, trade with players.
9. At max level (20), **prestige** at the Ascendant: back to level 1 with +1 permanent stat.
10. At max level a death is **permanent** (gear to the world, Graveyard). Elixirs raise stats
    for good up to class caps. Daily missions (the Wayfinder), world events with seasonal
    bosses, a monthly battle pass and a login calendar give goals every day. Clans for
    groups. All built 2026-12-12; see [roadmap.md](roadmap.md).

Austin (2026-12-12): **finish the full game loop before polishing or tweaking classes.**

## Austin's standing rules

Each rule has the date Austin set it. Newer rules replace older ones. Where code still
disagrees, see [roadmap.md](roadmap.md#known-inconsistencies).

### Process

- (2026-12-09) Claude pushes its work **straight to the default branch** of
  `Cannabusy/tegridy-games-workspace`, no pull requests; Austin reverts if needed. PRs are for
  human collaborators.
- (2026-12-11) When a batch Austin asked for is finished and tested, **release it to live**
  without waiting for his go-ahead, unless he says to hold.
- (2026-12-12) **Hold**: no release until all current tasks are finished and everything is
  tested together, verified correct and clean.
- Exes are never committed; `package.bat` / `package.sh` / the release workflow rebuild them.
- Austin is not a server person: give him paste-ready commands (Hostinger web terminal as root;
  PowerShell syntax on his PC). He won't send logs or allow Remote Control; he pulls each push
  and tests it himself.
- File cleanliness always: anything new written to disk needs a size cap or rotation; the VPS
  keeps only the 2 newest daily backups.

### Names

- The game is **LotL - Land of the Lost** (formerly Livingworld). Client binary `lotl`, ships as
  **LotL.exe** (never livingworld.exe); editor `lotl-editor`; user settings `lotl.cfg`.
- The hub is **Pocket Dim** in everything players see (code says `lobby`/`town`).
- The Market (not "Grand Exchange"). The memorial for dead characters is the **Graveyard**
  (not "Hall of Fame").
- Items use real historical names per family and tier (Gladius, Longsword, Brigandine,
  Martini-Henry...); lore names only where history has none. Firearms never carry a current
  product or maker's name: they use original descriptive names (Steppe Rifle, Hand Cannon),
  per Austin's firearm naming decision of 2026-12-15 (docs/firearm-names-register.md).
- Enemies and regions have lore names (Ashpelt Wolf, Warlord Gorrak, Gloomroot Forest).
- Characters have no names of their own: each uses the account's username, so an account has
  at most one character of each class.

### Economy

- **Gold is account-wide.** It comes only from: microtransactions, player sales on the Market,
  a daily login bonus (25 gold at first, 25,000 on today's x1000 scale), the ultra-rare Gold
  Pouch drop (1 in 500,000 kills), and battle pass / mission rewards (built 2026-12-12). **No gold from killing anything** (monsters, bosses,
  players, by players or bots).
- **Accounts start with 0 gold** (2026-12-13). Gold should be earned by luck (a rare drop worth
  a fortune, sold on the Market) or a long grind of bosses, missions and the battle pass, and feel
  worth buying with real money instead. That chase is the hook.
- The **Shop never buys** items from players.
- **Bots never buy anything** on the Market (2026-12-12). They only sell, at stock (guide)
  prices: materials, eggs, keys and spare loot.
- Market works like the OSRS Grand Exchange (2026-12-11): offer slots, price matching, 4 h buy
  limits (none on equipment since 2026-12-14), a small tax sink, prices that drift with demand. Listed items have their enchantments
  wiped so listings stack.
- Keys are priced and iconed by dungeon tier.
- **Player trades carry items only, no gold** (2026-12-12): gold is not a physical item. If gold
  becomes a stackable coin item, coins trade like any item.
- (2026-12-12) **Gold becomes a stackable inventory item** (OSRS style): amounts under 100K in
  yellow, 100K-9,999K white with "K", 10M+ green with "M". The coin icon changes with stack size
  (over 1M = the biggest pile; Austin's coin icons). The HUD still shows the account total
  (bank + all characters) in the top-left, shortened the same way. *Built 2026-12-12.*
- (2026-12-12) **Reprice everything fairly against real money**: an ordinary item must not cost
  hundreds of real dollars; use OSRS/RotMG item values vs. currency as the reference, and a
  GE-tracker-style live price history as the reference sheet for minimums, maximums and
  defaults. Rare unique items may still be expensive. *Built 2026-12-12: 1M gold is about $1;
  Austin later (2026-12-12) said no price-history page is needed.*
- (2026-12-12) **Death costs no gold and no repair fee.** *Built 2026-12-12.*
- (2026-12-12) No economy dashboard (Austin saw no use for one).

### Characters, progression and death

- Max level 20. **Prestige** (2026-12-11) at the Ascendant NPC in Pocket Dim: a max-level
  character goes back to level 1 and picks one stat raised for good (+1; +5 for HP/MP is
  Claude's reading, unconfirmed), at most 20 picks, per character.
- (2026-12-13) **Permadeath at any level**, anywhere (replaces the max-level grace period
  below). *Built 2026-12-13.*
- (2026-12-12, superseded 2026-12-13) **Permadeath anywhere once a character is max level** (a grace period for early
  game). On such a death, gear and inventory drop to the world for anyone to take; prestige and
  stat-potion gains are lost. The memorial is the Graveyard. *Built 2026-12-12* (the character
  starts again at level 1 in its slot; see gameplay.md "Death").
- (2026-12-12) **Stat potions**: +1 permanent to one max stat, with balanced per-class caps
  (RotMG-style "maxing"); lost on permadeath or prestige. *Built 2026-12-12 as "Elixirs"*
  (caps in `class::ELIXIR_CAP`, Claude's first pass).
- Classes with similar weapon, ability or armour types **share equipment families** (plate,
  leather, greatswords...). Apply when adding or changing classes; deduplicate gear that is
  duplicated per class in Shop/Market (2026-12-12).
- (2026-12-13) **Balance with caps, but leave room for lucky rolls**: enchantments, healing
  (abilities, pets, enchantments) and stats have per-class caps checked against the reference
  game, so no one build (e.g. a healer outhealing a final boss standing still) breaks the game,
  while high rolls can still make strong builds. *Built 2026-12-13* as soft caps (gameplay.md
  "Caps").
- (2026-12-13) **Alternative abilities per class**, swapped mid-fight with the number keys, for
  different jobs (damage, stasis, healing, speed, berserk...). *Built 2026-12-13* as ability
  styles: ability items in other styles, swapped with the pack keys.
- (2026-12-12) **Ninja is the next class**; 4-6 more classes after that. Existing classes may
  change, but only after the full game loop is done.

- (2026-12-13) **Tiers to T10 plus Untiered (UT)**: six tiers was too few. UT items are the
  rarest, most overpowered or strangest pieces, only from event bosses or (later) the
  highest-level dungeons. Austin will send icons and names, then refine every item for every
  class. *Built 2026-12-13 with placeholder names and tinted icons.*
- (2026-12-13) **Danger past 10 later**: push the boundaries out to level 20; levels 10-20 drop
  T6-T10. Minimap borders green/yellow/orange for harder areas, red at 10 (the ditch), purple
  at 15. *Borders built 2026-12-13; danger past 10 is planned.*
- (2026-12-13) **Combat/teleport timer small and out of the way**: notify on crossing a
  boundary, show the timer only in combat, in a top corner. *Built 2026-12-13.*
- (2026-12-13) **Loot boost**: a loot drop rate enchantment capped at 10% per item, and a
  potion of +15% for 30 minutes. *Built 2026-12-13 (Fortunate on any slot; Elixir of Fortune).*
- (2026-12-13) **Insurance Agent** in Pocket Dim, off to the side near the portals: insure
  selected items for 15% of their stock value; insured items are left out of the death bags
  and returned at respawn. *Built 2026-12-13; one death per cover (Claude's pick).*

### World and bots

- Bots ("residents") are an **in-world civilization simulation**: they act like players and
  trade on the Market (sell only). No global chat spam about world events.
- A world has up to 5 realms (Austin 2026-12-12, was 3); realm names come from Austin's lore list; a new realm portal opens when one fills. Realm close should take
  a long time (90 elites, about 40-45 min with bots alone).
- (2026-12-12) **Population caps** (players and residents together): **200 per realm**
  instance, **1,000 in Pocket Dim** (Austin first said 300, then 1,000), **50 per dungeon**, **200 in the Abyss**, **1,000 per
  world/server** for now (maybe 2,000 later if play-testing goes very well). This replaces the
  older note of 200 slots with bots displaced after 50. *Built 2026-12-12* (Pocket Dim's count is
  shown, never enforced: Austin's pick). Bots per world: random 150-200 each start (Austin).
- (2026-12-12) **Pocket Dim and each realm should be their own instances** (realms created and
  deleted as they open and close). *Built 2026-12-12* (a closed or collapsed realm reopens as
  a new island).
- Pets live in the Hideout. Hi-res pets only (no low-res birds).
- Stations (anvil, pets, Market, Shop, Ascendant...) are used by walking up and pressing
  **Space**. No global hotkeys for them.

### Social

- (2026-12-12) **Clans only, no parties** (friends lists already exist).
- Friends and clan members are exempt from the "other players" opacity fade, like yourself.
- (2026-12-12) Minimap: friends as green dots/icons, clan members light blue; the minimap should
  be higher resolution. *Built 2026-12-12.*
- (2026-12-12) **Mute is a staff-only punishment** (players already have ignore). *Built 2026-12-12.*
- Health bars default to yourself + friends (setting).
- Player trading only in Pocket Dim, OSRS-style right-click, both accept, more than 3 tiles
  apart cancels.

### Loot and XP (2026-12-12)

- Loot by per-player damage threshold (5%), independent rolls, personal coloured bags (Austin's
  bag art). XP shared: killer full, other damagers/nearby half.
- Resources (materials, consumables) stack to 999.

### Art, UI and sound

- UI: **modern dark slate**, compact, no gold rings, no header bars over tabs, no glow under
  character previews. Verify at `--size 2560x1369` (Austin plays a 1280x684 view at 2x).
  Nothing may run past a window; long text wraps and scrolls (`textbox.rs`).
- Teach mechanics through tooltips (right-click hints), not on-screen text.
- (2026-12-13) **No control hints in popups** (loot panel, bank, chat line): controls are
  listed only in Settings > Controls; a newcomer tutorial comes later. Chat box and Space
  prompts sit at the bottom with the same gap as the chat's side margin.
- (2026-12-13) **Server announcements are short and shown once** across the top (e.g. "Server
  restart in 10 min"), never repeated and never in chat. Nothing at the top overlaps: an
  announcement hides the boss bar and banners, then fades away and reveals them.
- Use Austin's own art wherever he supplies it (portals, stations, bags, keepers, tab icons,
  coin icons); he called hand-made station art "garbage".
- Portal mapping: Starlit/Solar rifts for realm gates and ways out; Verdant low dungeons, Tide
  mid, Ember demon/high, Arcane highest, Overgrown for the static dungeons past the ditch.
  Austin rejected stone arches and redrawn swirls.
- Characters: run animation must play while shooting; a top half takes its timing from the
  legs. Until layered Herosmith exports arrive, moving + attacking plays the plain Run facing
  the aim. See [client.md](client.md#character-animation).
- Sound: quiet by default, a slider per channel; only the local player's own attack sounds
  (never other players', bots' or monsters'). Soft sounds. Music by place, random without
  repeats. Never go back to Windows MCI.
