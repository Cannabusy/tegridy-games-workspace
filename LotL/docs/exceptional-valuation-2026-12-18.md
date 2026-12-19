# Exceptional equipment valuation correction (2026-12-18)

Austin, 2026-12-18 23:29 UTC, word for word:

> LotL - Exceptional Equipment Valuation Correction
> I disagree with the current high-end UT valuations in the proposed economy registry.
> A Common Realitybreaker valued at 6.2B and a Divine Realitybreaker valued at 6.6B are completely excessive for the starting economy.
> At our internal reference of 1M gold per $1, these represent theoretical values of $6,200 and $6,600 respectively.
> I do not want any item in the game to have a default valuation exceeding approximately 1.2B gold, including its highest rarity variant.
> That maximum should be reserved exclusively for the absolute rarest and most desirable equipment in the entire game. These should be genuinely exceptional items that could take months or potentially a year or longer of regular gameplay to obtain.
> Most desirable higher-tier and exceptional UT equipment should fall within the 50M-300M range, with more accessible equipment priced considerably lower.
> Revised starting valuation categories
>
> * Accessible UT: 1M-25M.
> * Desirable UT: 25M-50M.
> * Rare endgame equipment: 50M-150M.
> * Exceptional and best-in-slot equipment: 150M-300M.
> * Mega-rare equipment: 300M-600M.
> * Mythical jackpot equipment: 600M-1.2B.
>
> These are design references, not mandatory minimum prices.
> Not every UT should be expensive. Equipment usefulness, acquisition difficulty, class compatibility, progression relevance and available alternatives must justify its valuation.
> 1. Recalculate exceptional equipment
> Reevaluate every UT, set item, Legendary and Divine equipment identity and rarity variant.
> Do not simply clamp existing prices to 1.2B.
> Redistribute valuations intelligently across the entire intended economic scale.
> Preserve meaningful differences between accessible, desirable, rare, exceptional, mega-rare and mythical equipment.
> Reserve the highest valuations for a very small number of genuinely exceptional items.
> 2. Rarity progression
> Account for the complete upgrade path when establishing prices.
> The maximum valuation applies to the finished item at its highest rarity, not its Common variant before upgrades.
> Ensure the additional cost of upgrading an item is reasonably justified by its increased effectiveness and resulting valuation.
> Do not automatically increase crafting costs or catalyst requirements to justify inflated item prices.
> 3. Acquisition difficulty
> Evaluate specific-item acquisition times across every available source, including direct drops, alternative dungeons, forge plans and crafting.
> The most valuable equipment should represent meaningful long-term achievements.
> Do not make ordinary UT equipment unnecessarily unobtainable simply to justify its price.
> Preserve the previously established accessible UT acquisition categories.
> 4. Recalculate the interconnected economy
> After correcting exceptional equipment valuations, recalculate:
>
> * Dungeon expected reward values.
> * Realm expected reward values.
> * Forge plan valuations.
> * Crafting and forging costs.
> * Catalyst valuations.
> * Production chain profitability.
> * Scrapping returns.
> * Long-term equipment supply.
> * Fresh economy simulation results.
>
> The previous expected hourly values of 155M for Convergence and 146M for Hollow Prison may be substantially influenced by these excessive exceptional equipment valuations.
> Recalculate them before deciding whether their drop rates require further adjustment.
> 5. Preserve player-driven pricing
> The 1.2B maximum applies only to our initial default valuation registry.
> It is not a Market price ceiling.
> Players remain free to trade items for whatever prices they agree upon. If an item organically becomes worth several billion gold years after launch, that is acceptable.
> We are establishing sensible initial economic conditions, not permanently controlling the economy.
> Preserve gold scarcity, inexpensive ordinary equipment and meaningful long-term progression.
> Incorporate this correction into the existing day-zero economy reconciliation and present the combined results for review.
> Proceed.


## What changed (register ECON-BASE-16)

- Every Untiered identity (174, set pieces included) is valued by Austin's approved Untiered
  time categories (SB-01, `sb01_ut_categories.csv`) mapped onto his new bands, for the finished
  item at Divine: Accessible -> Accessible UT 1-25M; Uncommon -> Desirable UT 25-50M; Rare ->
  Rare endgame 50-150M; Exceptional -> Exceptional/best-in-slot 150-300M; Mega-rare -> 300-600M;
  Mythical -> 600M-1.2B. Within a band an item sits by its acquisition time (SB-01 Divine mean
  hours across all sources) and how many classes wear it (`tools/valuation/baseline.py`
  `ut_categories`). No clamping: every value is placed, none sits on a bound.
- Result (Divine): Accessible 6 items 1-18M; Desirable 23 items 27-47M; Rare endgame 57 items
  56-130M; Exceptional 67 items 160-280M; Mega-rare 19 items 320-560M; Mythical 2 items 640M
  (Riftreaver) and 1.1B (Realitybreaker). Nothing in the table is over 1.2B (was 79 codes, top
  6.6B).
- Rarity ladder for Untiered: Common 30%, Uncommon 38%, Rare 50%, Legendary 70%, Divine 100% of
  the finished value (each step adds an enchantment). Realitybreaker: Common 330M (was 6.2B),
  Divine 1.1B (was 6.6B).
- Tiered Legendary/Divine are unchanged and already inside his scale (T10 Divine median 75M,
  top 99M). Forge plans follow the item they make: top plan 62M (was 797M).
- Recalculated: realm and dungeon hours (typical medians unchanged; long-term means fall),
  plans, production chains (6,036 conversions, 0 paying loops), the fresh-economy sim.
- Convergence's mean hour (all drops) falls from 137M to 29M and Hollow Prison's from 125M to
  16M. Their typical medians are 3.6M (D20, band 2-4M) and 3.2M (D17, band 1.5-3M, a little
  over). No drop-rate change is proposed for either.

## Decision for Austin: D-BASE-3, forging Untiered to Legendary and Divine

**Answered 2026-12-19 00:16 UTC** (approved in principle, catalysts by category, provisional): see [forge-categories-2026-12-19.md](forge-categories-2026-12-19.md) (ECON-BASE-17).

His D1 answer (2026-12-17) set Untiered forging at 3 Divine Catalysts to Legendary and 10 to
Divine. The Divine Catalyst's baseline is its time value, 29M (about 10 hours at danger 20), and
the steps also take ingots (Riftsteel, up to 1,391 for a Divine step). Under the 1.2B cap the
value a step adds no longer pays for it:

| category | Rare -> Legendary: cost / value added | Legendary -> Divine |
|---|---|---|
| Accessible | 143x | 299x |
| Desirable | 14x | 31x |
| Rare endgame | 5.8x | 13x |
| Exceptional | 2.4x | 5.1x |
| Mega-rare | 1.2x (7 of 19 pay) | 2.6x |
| Mythical | 0.6x (both pay) | 1.35x |

Common to Rare steps pay for every category except Accessible. So at default prices nobody
would forge an Untiered to Legendary or Divine except the two Mythical pieces to Legendary.
His correction says upgrade costs should be justified and forbids raising costs to justify
prices; it does not say which way to resolve this. Options:

1. Untiered catalysts by category (recommended): Accessible 0 / 1, Desirable 1 / 2, Rare
   endgame 1 / 3, Exceptional 2 / 5, Mega-rare 3 / 8, Mythical 3 / 10 (Legendary / Divine).
   Upgrades become worth it near the top, and Divine Untiered stays scarce.
2. Keep 3 / 10: Untiered Legendary and Divine stay near-mythical whatever the item; the guide
   prices above are then above what forging makes sensible.
3. Lower the Divine Catalyst's default value: this also cheapens tiered Legendary to Divine.

Not changed here; waits on Austin.
