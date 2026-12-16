# LOOT-003: where equipment comes from, by source (2026-12-16)

Amendment A §2 asks whether the "200M in five minutes" wealth comes from supply, from guide
values, or from both, source by source. The short answer is both. The largest single supply
source is the **realm elites** (lair bosses), which roll the boss rarity profile. The deployed
candidates (REV-007: `--rarity-b` with its boss table) remove almost all of it, and they cut
supply, not prices (LOOT-007).

## How it was measured

`World::loot_log` (measurement only, `None` in play) records every kill's loot as the real
code rolls it, before the mode multiplier: the source, the danger, the looter's loot percent,
and whether the looter is a resident. The test `kernel/tests/loot_sources.rs` checks that the
log does not touch the world (same state hash). Its ignored test runs a full world of residents
(150-200 seats) for 30 simulated minutes, once live and once with the deployed flags:

    LOTL_LOOT_MIN=30 cargo test --release -p lw-kernel --test loot_sources -- --ignored --nocapture

Guide values come from `pricing::initial_guide`. Residents fight mostly at danger 1-10, so
dungeon bosses, events and the Abyss do not show up in 30 minutes. The per-kill tables for those
are in `economy-s61-2026-12-16.md` (bosses) and `untiered-source-register.md` (Untiered).

## A whole world of residents, per hour

| Source | Live pieces/h | Live Legendary/h | Live Divine/h | Live guide/h (share) | Deployed Legendary/h | Deployed Divine/h | Deployed guide/h (share) |
|---|---:|---:|---:|---:|---:|---:|---:|
| Ordinary kills (~130k/h) | 7,178 | 240 | 2 | 225M (34%) | 0 | 0 | 111M (69%) |
| Realm elites (~1,600 kills/h, 1.2% of kills) | 2,408 | 282 | 12 | 438M (66%) | 0 | 0 | 50M (31%) |
| All | 9,586 | 522 | 14 | 663M | 0 | 0 | 160M |

On live, Legendary and Divine pieces carry 45% of ordinary value and 80% of elite value.
Residents list their spare loot on the Market, so this is also the Market's supply. The
deployed flags bring it to 0 Legendary and 0 Divine in 30 world-minutes, which matches the
rarity B tables (danger 1-5 ordinary Legendary is 0.0049% of pieces).

## Each item in §2's list

| Pipeline step | Where in the code | Effect on the excess | Deployed (REV-007) |
|---|---|---|---|
| Base drop rates | `loot::LIVE.ring_bp` (gear % by ring) | Pieces per kill only, not rarity | Unchanged |
| Kill frequency | 700/h fresh, 2,600/h endgame, 13,500/h upper bound at danger 1 | Multiplies everything; why danger 1-10 farming is fast | Unchanged |
| **Elite rewards** | lair bosses roll `Q_BOSS`: 17.3% Legendary, 1.1% Divine per kill at any danger | **Largest single source.** Two-thirds of world guide value; an endgame player's ~30 elites an hour give about 5 Legendary on their own | Rarity B boss table: 0.013-0.18% Legendary per kill |
| Boss rewards | dungeon bosses and minibosses, also `Q_BOSS`; a second piece 50% x loot percent | Same rate as elites, per boss | Same boss table |
| Conditional rarity | live chained profile: 3.4% Legendary of ordinary pieces at **every** danger | Danger 1 is no rarer than danger 20, only cheaper | `RARITY_B`: rises by danger, 0.0049% to 0.35% |
| Independent rolls | every looter above the damage share rolls on its own | A party of N mints N times per kill (by design, Austin 2026-12-12) | Unchanged; each roll is rarer |
| Class weighting | `drop_for(.., Some(class), ..)` | Picks slot and class, not rarity or value | Unchanged |
| Luck (Fortunate, Elixir of Fortune) | `loot_pct`: up to +40% from four Fortunate pieces, +15% from the elixir (`LOOT_BOOST_PCT`) | Up to 1.55x the drop **chance**, never the rarity; 3-6% of resident pieces | Unchanged |
| Fortune consumables | Elixir of Fortune: 1 in 25 boss loots, 1 in 4 from event bosses | Small; feeds luck | Unchanged |
| Sets | dungeon table rows (`DungeonDef::loot`) and pools | Fixed per-1000 rows, slice dungeons only | Unchanged; acquisition class report in `untiered-source-register.md` |
| Untiered | event bosses 1/400 (holiday 1/200), Abyss last boss 1/1000, table rows, blueprints | Rare; not the cause | Unchanged |
| Dungeon completion | none: a clear pays by its boss's loot and its table | n/a | n/a |
| Residents | the same loot code as players, about 740 kills an hour each | Market supply above: 522 Legendary an hour, world-wide | 0 measured |
| Upgrading | live forge: any piece to Divine for `300 x (tier + 2)` iron ore (T6: 2,400 ore, about 470k at guide) for a 100x guide | Third route to the same value, very cheap | Bars + essence: 2.5-37.5 h per path for the at-level payer (S62) |
| Guide multipliers | `town::RARITY_PRICE_PCT` 1 / 2 / 5 / **20** / **100**; a unique enchantment x3 | Makes each Legendary or Divine worth 20-100 Common | Unchanged; guide follows real sales once supply is rare |

## Answer

**Both, and they multiply.** Supply drove it: realm elites and bosses gave a Legendary in
about one kill in six, at danger 1 as much as at danger 20. Ordinary kills added a flat 3.4%
Legendary share, and the forge could make anything Divine for a few hundred thousand of ore.
The 20x and 100x guide multipliers then turned each of those pieces into tens or hundreds of
millions. The deployed candidates cut supply at all three points: ordinary rarity B, the boss
and elite table, and bar-and-essence forging. They leave the guide multipliers alone, as LOOT-007
asks. If guide values still look high once those flags are live, that is a separate call on
`RARITY_PRICE_PCT`, which Austin owns.
