# Roadmap

Updated 2026-12-12. Austin's priority: **finish the full game loop first**, then polish and
change classes. Move items between sections as work lands, with the date.

## Done (as of 2026-12-12, protocol 36)

- Engine: authoritative 30 Hz server, deterministic kernel, client prediction, interest
  management, 150-bot worlds at ~0.6 ms a tick, load tester, editor with test arena.
- Accounts with passwords, world list, 8 characters per account, account-wide characters
  across worlds with handover, remember me, hidden server address, build check, reconnects.
- Eight classes, 8 stats, 20 status effects, items with 5 rarities, 72 enchantments, awakened
  Divine weapons, weapon variants and per-tier shot looks, shared armour/greatsword families.
- World: up to 3 realms per world, 10 rings, 10 regions, 81 enemy kinds, 75 elites a realm,
  POIs, ruined towns, realm collapse into a 3-stage Abyss, 5 themed dungeons, 2 static
  Overgrown dungeons per realm, way-out portals, party-scaled dungeon HP, keys in Pocket Dim.
- Residents: player-like bots with personas, parties raiding lairs, market selling.
- Loot: personal coloured bags, damage-threshold shared loot, shared XP, loot themes.
- Economy: account-wide gold, daily gold, Gold Pouch, bank (8-160 slots), Shop selling
  everything, OSRS-style Market (offers, guide prices, drift, buy limits, tax), player trading.
- Pets (58 species, incubator, abilities), four hideout crafting stations with 3 tiers.
- Prestige at the Ascendant (max 20 picks).
- Max-level permadeath anywhere (gear to public bags, prestige and elixirs wiped, restart at
  level 1), the account Graveyard on the character screen, and Elixirs (+1 stat potions with
  per-class caps) (2026-12-12).
- Daily missions at the Wayfinder, world events with holiday-season bosses, a monthly battle
  pass (premium for gold until Steam) and a 28-day login calendar (2026-12-12, protocol 38).
- Social: world chat, whispers (cross-world on one machine), friends, ignore, names, bubbles.
- Admin panel, bans, bug reports, restart warnings and update heads-up.
- UI overhaul (dark slate, tabs, minimap icons, drag preview, settings), cursors, audio with
  Austin's music and voice lines.
- Release pipeline: GitHub Actions to the Hostinger VPS, signed auto-updating launcher,
  content.pak, daily backups.

## In progress (started 2026-12-12, from Austin's long message)

| Thread | Scope |
|---|---|
| Turn gold into stackable coins and reprice items | Gold as an OSRS-style stackable item with K/M colours and stack-size coin icons (Austin's art); HUD total; reprice every item fairly against real money with a GE-tracker-style price history; likely removes the death gold loss / repair fee |
| Give Pocket Dim and realms their own instances | Pocket Dim separate from realm 0 (no seeing a realm from it); realms created and deleted as they open and close |
| Add clans, staff mute and minimap ally dots | Clans (no parties), staff-only mute, friends green and clan light blue on a higher-res minimap, clan opacity exemption |
| Write full project documentation | This folder |

## Planned (suggested order, not all approved by Austin)

1. **Finish the loop** (the in-progress list above), then a play-test pass on the whole loop.
2. **Safety net**: TLS for game traffic, off-site backups, save on shutdown/crash, password
   change.
3. **Real payments** with Steam (Austin, 2026-12-12: wait for Steam, no Stripe/PayPal):
   Purchase Gold and the premium battle pass. Unique seasonal items with their own art for
   the holiday events.
4. **Onboarding**: new-account tutorial (Austin: teach through tooltips and a tutorial, not
   on-screen text).
5. **Classes**: Ninja next, then 4-6 more; deduplicate gear by sharing families (Shop/Market
   lists get shorter). Requires the wire and item-id work below. Re-export classes from
   Herosmith with Layers for true run-and-shoot.
6. **Content**: more enemies (47 kind slots left), more dungeons with styles and portal
   themes, character skins, ability looks by tier, icons for quiver/bolt case/baton.
7. **Moderation/community**: report-player, leaderboards, analytics.
8. **Platform**: Steam (SDK in hand, awaiting approval), scaling beyond one VPS, worlds on
   other machines seeing each other (today all sharing is via the local accounts folder).

## Constraints to plan around

- **Ninth class needs a protocol change**: the entity record carries class in 3 bits (8
  classes, all used). Widen it once for all planned classes (`protocol::char_bits`).
- **Item ids are one byte and nearly full**: ids 218-231 and 240-255 (30) are free; elixirs took
  232-239. Each class with its own weapon + ability family takes 16 ids. Ninja fits;
  4-6 more do not, unless they share families (Austin's dedupe goal) or the base id grows
  (a save-format and wire decision). Never renumber ids.
- **Enemy kinds**: 7 bits, 128 max, 81 used.
- Per-class stat caps for elixirs are `class::ELIXIR_CAP` (Claude's numbers; Austin to tune).

## Open questions for Austin

- Slots per world: memory says 200 slots, 150 bots, players displace bots after 50; code has
  150 bots + 300 free player slots = 450 (`config::FREE_SLOTS`). Which is right?
- Prestige: is a pick +1 to any stat, or +5 for HP/MP as built?
- Real values for the testing timers: egg hatch 60 s, station upgrades 120 s / 600 s.
- Aim assist on by default?
- What the workbench and alchemy table should make, and station costs (Claude's choices now).

## Known inconsistencies found in the 2026-12-12 audit

| Where | Problem | Fix |
|---|---|---|
| `kernel/src/world.rs` death branch, `config::DEATH_GOLD_PCT`, `repair_fee` | Death still takes 15% carried gold and a repair fee; Austin said no | Coin/permadeath threads |
| `kernel/src/config.rs` `FREE_SLOTS` vs memory | 300 vs "players displace bots after 50" | Ask Austin |
| `LotL/README.md` "What is a stand-in", "Saves and updates" | Said 3 playable classes, 2 class bits, 32 enemy kinds, no passwords, `data/accounts.tsv` | Fixed in this audit |
| `docs/ENGINE-RULES.md` "Enemy kinds" row | Said 32 kinds / 5 bits | Fixed in this audit (128 / 7 bits) |
| `HANDOFF.md` sections 1-10 | Early sections describe 2026-12-09 state (Knight/Soldier/Archer, 4 quick slots, etc.) | Marked as history; this folder is current |
| `shared/src/item.rs` module doc | Says `Gear` is u32, 12-slot pack, two quick slots, the Smith | Fix in the final pass (threads are editing item.rs now) |
| `server/src/persist.rs` module doc | Says `data/accounts.tsv` (now `data/characters/<account>.tsv`) | Fix in the final pass |
| `shared/src/class.rs` module doc | Says "the four classes" | Fix in the final pass |
| `kernel/src/market.rs`, `World::market` | Old resident order book: still built into `World` (its `Side` type is used), but residents trade on the players' Market now | Check what still reads it, then remove in a cleanup |
| `protocol::ACT_FORGE` | Retired constant (the Smith is gone) | Leave the number unused; remove in a cleanup |
