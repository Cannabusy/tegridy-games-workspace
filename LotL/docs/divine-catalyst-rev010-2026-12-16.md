# REV-010: the Divine Catalyst (candidate `--divine-catalyst`, off) (2026-12-16)

The reviewer decided UPG-005 option (b): an 8-hour crafted Divine against a month-long drop would
make Divines common. The forge's **Legendary to Divine step now also takes one Divine Catalyst**,
a new stackable resource that only drops. The bar and essence hours of §6 are unchanged.

## What was built

| Part | Where |
|---|---|
| Divine Catalyst, resource kind 28 (id 0x21D), appended after the foods; stacks to 999, banks, trades on the Market; guide 25M (provisional, `town::CATALYST_PRICE`, Austin's to set) | `item::RES_CATALYST`, `content/items.json` row `resource-divine-catalyst` |
| Icon `res/28`: an amber crystal (Icon27; REV-014 swapped out the golden shards, which read as a weapon) from 2d-art's craftpix magic gems pack | `tools/import_catalyst_icon.py`, `docs/asset-mapping.md` |
| Drop: every kill and boss, at `CATALYST_X` = 10 times rarity B's Divine gear chance at that danger (ordinary: gear chance x Divine ppm x 10; boss: 1.5 pieces x the boss row's Divine ppm x 10), with the looter's loot bonuses like gear | `progression::catalyst_chance`, `World::roll_loot` |
| Forge: the step to Divine needs one in the pack and burns it | `EconConfig::forge_catalysts`, `stations.rs` |
| Client: the forge's requirement grid shows it (craft byte bit 3, protocol 124) | `client/src/workshop.rs` |
| Flag | `--divine-catalyst` (`EconConfig::catalyst_x`, 0 off) |

Tests (`kernel/tests/divine_catalyst.rs`):
- a new stackable that leaves the foods alone;
- only the Divine step takes one, and only with the flag (the client agrees through the craft byte);
- through the world, no catalyst means no Divine, and with one the piece goes Divine and exactly
  one is burned;
- kills drop catalysts through the real loot code with the flag and never without it.

Screenshot: `/mnt/project-files/previews/divine-catalyst-rev010/forge-divine-step.png` (2560x1369). A
T6 Legendary at a tier 3 forge shows "Requires 242 Essence, 331 Cobalt Ingot, 1/1 Divine
Catalyst".

## Crafted against dropped Divine, by danger

Crafted = bench piece + the whole forge path + farming one catalyst at that danger. Dropped = an
ordinary Divine piece of any slot under rarity B. Fresh is 700 kills an hour, endgame 2,600.

| Tier (danger) | Craft without catalyst, fresh / endgame | Catalyst wait, fresh / endgame | Crafted Divine, fresh / endgame | Dropped Divine (any piece), fresh / endgame | Dropped / crafted | Crafted at 3 active h a day, fresh |
|---|---|---|---|---|---:|---:|
| T1 (D2) | 3.4 h / 2.2 h | 2857 h / 769 h | **2861 h** / 771 h | 28571 h / 7692 h | 10.0x | 954 days |
| T3 (D5) | 4.5 h / 3.0 h | 680 h / 183 h | **685 h** / 186 h | 6803 h / 1832 h | 9.9x | 228 days |
| T5 (D8) | 7.1 h / 4.9 h | 317 h / 85 h | **325 h** / 90 h | 3175 h / 855 h | 9.8x | 108 days |
| T6 (D10) | 8.1 h / 5.7 h | 144 h / 39 h | **152 h** / 45 h | 1443 h / 389 h | 9.5x | 51 days |
| T7 (D12) | 11.6 h / 8.1 h | 93 h / 25 h | **104 h** / 33 h | 928 h / 250 h | 8.9x | 35 days |
| T8 (D15) | 15.0 h / 10.6 h | 43 h / 12 h | **58 h** / 22 h | 433 h / 117 h | 7.4x | 19 days |
| T9 (D18) | 23.0 h / 16.3 h | 21 h / 6 h | **44 h** / 22 h | 209 h / 56 h | 4.8x | 15 days |
| T10 (D20) | 43.1 h / 30.5 h | 13 h / 3 h | **56 h** / 34 h | 130 h / 35 h | 2.3x | 19 days |

(`cargo test --release -p lw-kernel --test divine_catalyst -- --ignored --nocapture`)

**10x is kept.** The reviewer's test was: crafted several times faster than dropping, but still
weeks at danger 1-10. It passes:
- Crafting is 9.5-10x faster than dropping at danger 1-10, 7-9x at 12-15, and 2-5x at 18-20.
- At danger 1-10 a crafted Divine is 152 h (T6 at D10) to 2,861 h (T1 at D2) for a fresh player,
  that is 51 to 950 days at 3 active hours a day. Endgame it is 45-771 h.
- The catalyst is the same at every tier. An endgame player who farms it at danger 20 (one in
  about 3 h) makes low-tier Divines far faster than a fresh player. That is the reward for
  playing high, and it still costs 3 h of danger-20 play plus the bars and essence for each.

Not changed: scrapping a Divine returns no catalyst (5% of one rounds to 0), so there is no loop.
