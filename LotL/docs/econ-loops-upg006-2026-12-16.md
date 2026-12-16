# UPG-006: crafting loops, rarity bypass and shop arbitrage (2026-12-16)

Test: `crates/kernel/tests/econ_loops.rs`. The table comes from
`cargo test --release -p lw-kernel --test econ_loops -- --ignored --nocapture`.

What it checks:
- Every gear design, at rarities 0 to 4, under all eight combinations of `--upgrade-candidate`,
  `--recipe-candidate` and `--scrap-candidate`. Scrapping must give back less than making and
  forging took, for each input on its own (herb, ore, essence, bars of each metal) and in total
  value at `town::default_price`.
- Shop gear (T0-T3, plain), scrapped as bought or after forging. What comes back must be worth
  less than the shop price plus the forge inputs.
- Rarity goes up one step per forge and never past the forge tier's cap or Divine. The
  enchanting reroll keeps the rarity, tier and design, and never adds more enchantments than
  the rarity allows.
- Through the world with the deployed flags (`EconConfig::B_ALL`): bench craft, then scrap,
  repeated until the inputs run out. Every input only goes down, and the ledger balances.

| Config | Scrap loops | Shop arbitrage | Example |
|---|---|---|---|
| live | 132 | 1 | Untiered blueprint pieces (e.g. Shattered Sky) scrap for herb and ore they never took; T1 Longsword bought at 1,000 scraps for 5,661 of materials |
| upgrade | 121 | 1 | same |
| recipe | 0 | 0 | (fixed, see below) |
| upgrade+recipe | 0 | 0 | |
| scrap | 0 | 1 | Longsword: 1,569 back for 1,000 |
| upgrade+scrap | 0 | 1 | same |
| recipe+scrap | 0 | 0 | |
| upgrade+recipe+scrap (deployed, REV-007) | 0 | 0 | |

Fix: with `--recipe-candidate` on, scrap now follows the item's own recipe, as `--scrap-candidate`
does (`EconConfig::scrap_back`). Before this, the recipe flag alone left the live scrap in place,
which paid herb and ore for pieces made only from bars and essence. The deployed flags already had
`--scrap-candidate` on, so the deployed server does not change.

The live rows stay as findings: with every candidate off the game is byte for byte live. They are
gone on any server that runs `--recipe-candidate`. The shop arbitrage without the recipe flag is a
pricing question (T0-T3 shop prices against material prices), and Austin owns prices.

Not a loop: listing on the Market wipes enchantments but keeps rarity. Buying back an item and
rerolling it costs the usual enchanting gold or essence.
