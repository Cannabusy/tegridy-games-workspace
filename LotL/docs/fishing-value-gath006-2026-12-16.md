# GATH-006: fishing value per hour, re-evaluated (2026-12-16)

The 3.75M an hour figure (P121 §18) is a **continuous upper bound**. It assumes a T6 rod and a
working every 3 s with no walking, on a spot that never runs dry. Spots are spent for 600 s per
player, so a real angler walks between them. P121 §18 and Austin's note say fishing makes item value,
not gold, and should not get an immediate nerf. This report redoes the numbers with the corrected
roll (S47) and the measured route.

## Inputs

- **Fish per working:** 2.0 (2.3 with Prospector 2). The rod tier sets which species can bite
  (`fishing.rs measure_fishing`, 6,000 workings a row).
- **Fish per hour, route included:** 561 / 878 / 1,080 for an ordinary, advanced and optimized
  angler (`econ_progression.rs measure_gathering`, greedy route over every shore spot in five
  realms). One realm's spots cap it near 974-1,126.
- **Value:** `town::resource_price`, the Market reference. The Shop buys nothing and residents
  never buy, so a fish becomes gold only when another player buys it (2% tax), or it is eaten as
  food.

## Value per active hour, advanced angler against the matching miner (candidate gathering)

Rod tier t is paired with pickaxe tier t, which reaches metal t+1.

| Rod | Value a fish | Fishing value/h (878 fish) | Miner at the same tool tier | Mining value/h (advanced) | Fishing / mining |
|---|---:|---:|---|---:|---:|
| T0 | 121 | 106k | copper / iron | 58k / 88k | 1.8x / 1.2x |
| T1 | 154 | 136k | silver | 172k | 0.8x |
| T2 | 215 | 189k | gold | 360k | 0.5x |
| T3 | 317 | 278k | cobalt | 736k | 0.4x |
| T4 | 524 | 460k | crimsonite | 1.59M | 0.3x |
| T5 | 846 | 743k | riftstone | 3.06M | 0.24x |
| T6 | 1,557 | **1.37M** | riftstone | 3.06M | 0.45x |

Mining value is ore per hour times the ore's reference price (120 / 196 / 400 / 900 / 2,000 /
5,000 / 12,000).

With Prospector 2 the value per fish is 5-19% higher. An optimized angler (1,080 fish an hour) at
T6 makes about 1.68M.

## Findings

- **The real T6 figure is about 1.37M an hour, not 3.75M.** Walking between spent spots takes about
  two thirds of the continuous rate.
- **Fishing only beats mining with the starting tools:** 1.2-1.8x copper and iron at T0. From T1
  on it makes 0.24-0.8x what mining at the same tool tier makes. Both sit far below combat, where
  the deployed flags give about 160M of guide an hour at the reference danger (LOOT-003).
- Fish are no crafting input (only food and the Market), so their value cannot short-cut a
  forge, bench or station cost.
- Optimized against ordinary fishing is 1.93x (GATH-004), all of it walking speed and route,
  because the working is 3 s. That bonus belongs to the character, not to gathering gear.

## Decision for the register

No change. Fishing is not a gold source and is not ahead of mining past the first tool tier, and
P121 §18 asks for no immediate nerf. The fish reference prices stay Austin's to set (ECON-006,
`town::resource_price`).

If later play shows T0 fishing crowding out early mining, there are two levers: a longer working
(3 s to about 5 s brings T0 to copper's level), or a lower Perch price.

    cargo test --release -p lw-kernel --test fishing measure_fishing -- --ignored --nocapture
    cargo test --release -p lw-kernel --test econ_progression measure_gathering -- --ignored --nocapture
