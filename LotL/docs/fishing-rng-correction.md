# Fishing rolls: correction and measured impact (S47, 2026-12-15)

Austin's directive of 2026-12-15, section 5: "Correct the fishing RNG issue so the intended 1-3
fish yield operates correctly." An approved live correction (FINDINGS 26). Nothing else about
gathering changed: nodes, timings, tools, ore, prices and the Prospector numbers are as they were.

## 1. The defect

`lw_shared::rng::below(r, n)` turns **bits 32-63** of `r` into `0..n`. `gather::roll` gave it
rolls shifted *down*:

| Roll | Code before | Bits `below` actually saw | Result |
|---|---|---|---|
| Fish count (`FISH_YIELD` 1-3) | `below(r >> 40, 3)` | none: bits 32-63 of `r >> 40` are all zero | always 1 |
| First fish draw | `below(r >> 8, n)` | bits 40-63 of `r`, under 8 zero bits: a value below 2^24 | always 0 (Perch) |
| Second fish draw | `below(r >> 24, n)` | bits 56-63 of `r`, under 24 zero bits: below 2^8 | always 0 (Perch) |
| Ore and coal count (5-25) | `below(r, 21)` | bits 32-63 | correct |

So every working of a fishing spot gave **one Perch**, whatever the rod (FINDINGS 26 had found
the count; the fish draws are the same defect, found by this check, section 3).

## 2. The count (live correction, commit 1 of S47)

The count is now `between(FISH_YIELD, r << 32)`: bits 0-31 of the roll, shifted up into the
slice `below` reads. No other roll of a working reads those bits (ore's count is bits 32-63
on the other branch; the world's yield fraction and work-length rolls re-mix the roll with
their own salts, `mix(r ^ 0x6A7E)` and `mix(r ^ 0x5BED)`). 1, 2 and 3 each come a third of the
time: `below(x, 3)` maps the 2^32 values of the slice to 0, 1, 2 in runs of 1,431,655,766,
1,431,655,765 and 1,431,655,765, a third each to one value in 4.3 billion (no whole number of
values can split three ways more evenly). Tests in `crates/kernel/tests/fishing.rs`: the runs
counted exactly, a seeded sample of 300,000 rolls made as the world makes them (counts pinned:
100,001 / 99,830 / 100,169; chi-square 0.57), and 60 workings through the world giving 1, 2 and 3.

### Measured: fish a working and an hour (Knight, one spot, 6,000 workings a row)

"Before" is the baseline commit 0dafe93 (protocol 119); "count fixed" is S47's first commit;
"both" (section 3) its second. The same seeded world and spot each time.

`cargo test --release -p lw-kernel --test fishing -- --ignored --nocapture measure_fishing`.
"Continuous" is working one spot after another with no walking and no respawn wait (the upper
bound the existing Prospector bench uses). "One realm's spots" is **projected**: a spot is
spent 600 s for whoever worked it, so an hour of going round one realm's 81 spots is at most
6 workings a spot, walking not counted. Value is the Market reference price
(`town::resource_price`: Perch 100, Catfish 180, Trout 350, Eel 800, Salmon 1,800, Pufferfish
4,000, Swordfish 9,000, Rift Koi 20,000), not gold made (section 5).

| Rod | Prospector | Fish a working, before | Fish a working, count fixed | Fish an hour continuous, before / after | Value an hour continuous, before / after | Fish an hour, one realm's spots, before / after (projected) |
|---|---|---|---|---|---|---|
| T0 | none | 1.000 | 2.010 | 1,200 / 2,413 | 120,000 / 241,260 | 486 / 977 |
| T0 | 2 pieces | 1.142 | 2.292 | 1,370 / 2,751 | 137,040 / 275,080 | 555 / 1,114 |
| T3 | none | 1.000 | 1.993 | 1,200 / 2,392 | 120,000 / 239,160 | 486 / 969 |
| T3 | 2 pieces | 1.152 | 2.319 | 1,383 / 2,783 | 138,280 / 278,280 | 560 / 1,127 |
| T6 | none | 1.000 | 2.005 | 1,200 / 2,406 | 120,000 / 240,580 | 486 / 974 |
| T6 | 2 pieces | 1.149 | 2.318 | 1,379 / 2,781 | 137,940 / 278,120 | 559 / 1,126 |

Every rod tier T0-T6 was measured; T1, T2, T4 and T5 read the same within sampling (2.00-2.02
without Prospector, 2.27-2.30 with). The species were still all Perch at this step, so value
is 100 a fish. Control: a copper vein with a T3 pickaxe gave 14.98 ore a working before and
after (17.33 with Prospector), so ore is untouched.

The existing Prospector bench (`equipment_measure.rs` `measure_prospector`, tier-3 rod, 6,000
workings), before and after:

| Worn | Fish a working, before | after | vs none, before | after |
|---|---|---|---|---|
| nothing | 1.00 | 2.00 | | |
| 2 shipped pieces (Plate + Ring of the Wanderer) | 1.14 | 2.29 | +14.2% | +14.6% |
| 3 pieces of the test set | 1.15 | 2.31 | +15.0% | +15.6% |
| 4 pieces of the test set | 1.40 | 2.82 | +40.3% | +41.0% |

## 3. The fish draws (live correction, commit 2 of S47)

The same defect in the same function (the brief: "fix any other instance that has the same
defect, but only ... clearly the same bug"): both draws of "the lower of two even draws" read
mostly zero bits, so a rod of any tier landed only Perch, and Catfish to Rift Koi (and the five
foods that need them) could not be fished at all. Kept as its own commit so it can be reverted
alone if Austin wants fishing held to Perch while fish prices are set.

The fish is now `below(s, n).min(below(s << 32, n))` with `s = mix(r ^ FISH_SALT)`: the high and
low halves of a re-mixed roll, apart from the count's bits 0-31 of `r`. A rod of tier `t` lands
the first `n = t + 2` fish (eight at most), fish `k` a share `(2(n - k) - 1) / n^2` of the time,
as the code's comment always said. The count does not depend on the fish (tested: 1, 2 and 3 a
third each for every fish common enough to say).

### Measured after both corrections (6,000 workings a row) and exact expectation

| Rod | Fish landed, first to last (measured share) | Value a working: before (measured) | count fixed (measured) | both (measured) | both (exact) | Value an hour continuous, both (measured) | Value an hour, one realm's spots, both (projected) |
|---|---|---|---|---|---|---|---|
| T0 | 74% / 26% | 100 | 201 | 243 | 240.0 | 291,356 | 117,999 |
| T1 | 55% / 34% / 11% | 100 | 201 | 311 | 308.9 | 373,274 | 151,176 |
| T2 | 44% / 31% / 19% / 6% | 100 | 200 | 431 | 431.2 | 517,022 | 209,394 |
| T3 | 37% / 28% / 20% / 12% / 4% | 100 | 199 | 631 | 648.8 | 757,226 | 306,677 |
| T4 | 31% / 25% / 19% / 13% / 9% / 3% | 100 | 202 | 1,058 | 1,031.7 | 1,269,154 | 514,007 |
| T5 | 27% / 22% / 18% / 14% / 11% / 6% / 2% | 100 | 199 | 1,688 | 1,715.5 | 2,025,860 | 820,473 |
| T6 | 23% / 21% / 17% / 14% / 10% / 7% / 5% / 2% | 100 | 200 | 3,121 | 2,952.8 | 3,745,786 | 1,517,043 |

With the two Prospector pieces each row's value is 13-19% higher (T6: 3,265 a working measured,
3,395.7 exact). "Exact" is `2 x sum of share x reference price`; the measured T6 row sits above
it because a Rift Koi (20,000, 2% of catches) moves a 6,000-working sample.

## 4. Prospector interplay

The worn yield (+15% for the two shipped pieces) multiplies the count once, with the
fraction rolled for (`kernel/src/gather.rs`). It was built and measured on fish that always
came one at a time, so a working gave a second fish 15% of the time. With 1-3 fish the
**relative** bonus is unchanged (+14.6% measured, +15% by construction) and the **absolute**
bonus doubles: +0.30 fish a working instead of +0.15 (3 fish become 3, or 4 45% of the time).
The 4-piece test set (+40%, not wearable today) gives 2.82 a working. Nothing about the
Prospector numbers was changed.

## 5. Economic impact

- **No gold is created by fishing.** The Shop buys nothing and residents never place buy
  offers (economy.md), so a fish becomes gold only when another player buys it on the Market
  or in a trade, and the Market's 2% tax is burned: fishing moves gold between players and
  sinks a little. The gold-made statistics do not change.
- **Supply doubles.** Fish a working 1.00 to 2.00 (measured), the same for every rod and both
  modes (the mode gathering multiplier is 100% for Permadeath and Softcore). Residents do not
  fish, so all of it is player supply. More Perch on the Market pulls its guide price down
  (each trade pulls it 1/10 toward the trade price; clamped to 1/4-4x the default of 100).
- **Reference value an hour**, reported separately per correction (continuous upper bound;
  one realm's spots projected in brackets):

  | Adjustment | T0 rod | T3 rod | T6 rod |
  |---|---|---|---|
  | Before (measured) | 120,000 (48,600) | 120,000 (48,600) | 120,000 (48,600) |
  | Count fixed alone (measured) | 241,260 (97,710) | 239,160 (96,860) | 240,580 (97,435) |
  | Fish draws fixed alone (exact: 1 fish a working, the rod's mix) | 144,000 (58,320) | 389,280 (157,658) | 1,771,688 (717,533) |
  | Both, as shipped by S47 (measured) | 291,356 (117,999) | 757,226 (306,677) | 3,745,786 (1,517,043) |

  For scale: a copper vein worked continuously is 14.98 ore x 120 x 1,200 workings, about
  2.2M an hour on the same bound; a riftstone vein is worth 100 times copper ore.
- **Who it reaches**: the count change is the same for every rod; the fish change grows with
  the rod's tier, and a T6 rod (Riftsteel: 3 riftsteel ingots and 10 Ditch Weed at a tier 3
  bench) is a late-game tool. Reference prices for fish (Claude's first pass, `town::resource_price`)
  were set as if rarer fish could be caught; until now they had no source but an admin grant,
  so their Market guides have had no player trades to move them and start near the defaults.
- **Food**: Grilled Perch (2 Perch) can be cooked twice as often per hour of fishing; the other
  five foods (Smoked Trout, Fisherman's Stew, Spiced Salmon, Abyssal Fish Fillet, Hunter's
  Feast) can be cooked from fished catches for the first time (they needed fish no rod landed).
- **Decision for Austin** (not taken here): the fish prices (`town::resource_price` FISH) and
  whether the two corrections both stay live. Each commit reverts on its own.
