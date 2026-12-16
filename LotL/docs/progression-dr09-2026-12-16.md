# Progression-path check: station hours, double counting, self-sufficient vs trading (DR-09, 2026-12-16)

Austin's decision response asked two questions about the station figures in the decision package
(item 5: 53 h for one station to tier 3, 213 h for all four, fresh):
- Are shared materials counted twice?
- How do self-sufficient and trading paths compare?

This is a calculation from the game's own constants at the deployed configuration. Nothing
changes.

Inputs:
- `progression::STATION_BARS`: 600 Iron bars, then 1,500 Gold bars.
- `STATION_ESSENCE`: 1,000, then 4,000.
- `STATION_PAYER_RING`: ring 5, then ring 10.
- `CANDIDATE_ORE_H`: iron 448 and gold 400 an hour, 2 ore a bar.
- Essence per kill: 11% at ring 5 and 19% at ring 10, which is 77 and 133 an hour at 700 kills.
- `--kill-ore-candidate`: kills drop 20% of the live iron ore, which is 21 and 18 Iron Ore an hour
  fresh at rings 5 and 10.
- Market guides (live): essence 420, Iron Ingot 490, Gold Ingot 2,250.

## 1. Double counting

| Station step (each of 4) | Bars (mining h) | Essence (kill h) | Package figure | Iron Ore picked up while killing for the essence |
|---|---|---|---:|---|
| Tier 1 → 2 | 600 Iron: 2.7 h | 1,000 at ring 5: 13.0 h | 15.7 h | 13.0 h × 21 = 273 ore = 136 bars |
| Tier 2 → 3 | 1,500 Gold: 7.5 h | 4,000 at ring 10: 30.1 h | 37.6 h | 30.1 h × 18 = 548 ore = 274 Iron bars (no gold) |
| One station | 10.2 h | 43.1 h | 53.3 h | 410 Iron bars |
| All four | 40.7 h | 172.4 h | **213 h** | 1,641 Iron bars of the 2,400 needed |

- **The four stations share no purchase.** Each upgrade consumes its own bars and essence, so
  4 × 53 h is the right total of materials. Nothing is counted twice there.
- **One real overlap:** the package counted all Iron bars as mined, but the kills that farm the
  essence also drop Iron Ore. Over all four stations that ore makes 1,641 of the 2,400 Iron bars,
  which is 7.3 h of mining the package counted. **Corrected: 206 h fresh** (−3.4%), and 51.5 h
  for one station. Gold bars get no such credit. The ore picked up while farming a fixed amount
  of essence does not depend on the kill rate (both scale with kills), so at endgame it is the
  same 1,641 bars: **87 h becomes 80 h**.
- **The essence hours are not extra hours.** 81% of the 213 h (172 h) is killing at rings 5 and
  10, which a player at that stage does anyway for experience, gear and drops. Essence accrues
  at 77-133 an hour of ordinary play, so these hours overlap with progression rather than adding
  to it. The package's milestone table lists the station hours beside the crafting milestones and
  never sums them, so no milestone is counted twice. A player who also forges (T6 Common to Divine
  takes 366 essence, T10 3,150) draws on the same essence income, so stations and forging compete
  for it and their calendar times do not add up independently.
- **What only stations demand is the mining:** 40.7 h fresh (33 h after the kill-ore credit) for
  all four stations to tier 3.

## 2. Self-sufficient vs trading (gold at today's live Market guides)

| Route | One station to tier 3 | All four |
|---|---|---|
| Self-sufficient (mine bars, kill for essence) | 51.5 h (10 h mining, 41.5 h killing) | 206 h |
| Buy everything | 0.71M + 5.06M = **5.77M** | **23.1M** |
| Mine bars, buy essence | 10 h + 2.1M | 41 h + 8.4M |
| Kill for essence, buy bars | 43 h + 3.67M | 172 h + 14.7M |
| Buy everything at the DR-03 candidate values (ingot 1.3K / 3.5K, essence 480) | 8.4M | 33.7M |

Against the DR-04 season model, 23.1M is 2.6 seasons of the free track (15M × 60% completion a
season) or 1.3 seasons of the member track. Trading does not remove the work, it moves it: someone
mined and killed for those goods. The buyer's gold came from rewards or from selling what they
farm best, and Austin's economy is built for exactly that exchange.

## 3. Findings

1. **No double counting between the four stations.** Each station's materials are separate.
2. **One overlap, now corrected:** kill-dropped Iron Ore covers 68% of the Iron bars. The real
   totals are 206 h fresh and 80 h endgame, not 213 h and 87 h. The gap is small, and the
   order of magnitude stands.
3. **The real bottleneck is essence, 81% of the hours, and it overlaps with ordinary play.**
   Mining is the only station-specific activity, about 33-41 h for all four.
4. **Buying all four stations' materials costs about 23M gold at live guides** (34M at the DR-03
   candidate values). That is 1.3 to 2.6 seasons of track gold. A player who mines and sells
   gold bars, or farms essence and sells it, can split the work.
5. Nothing here needs a change. If Austin wants station time closer to the crafting milestones,
   essence per station step is the lever. That is a balance decision for him.
