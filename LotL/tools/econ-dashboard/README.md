# Offline economy dashboard (ECON-004/016, P121 §41)

`econ-dashboard.html` is a single file that opens from disk. It makes no network calls, and it
is not part of the game build. It complements the drop calculator (`tools/drop-calc`), which
keeps three things: kill-for-kill loot simulation, the loot-configuration comparison, and the
Permadeath/Softcore comparison.

Tabs:

- **Items and prices**:
  - The full item registry (741 obtainable, retired and by-design rows), with icons and a
    search over name, key, id or source.
  - Filters for category, tier, class and status, plus a "changed" filter that shows only
    edited items.
  - The live guide price, an editable proposed price, and the price at each rarity (using the
    rarity price percent).
  - The gold purchase equivalent in dollars.
  - The best known per-kill chance (dungeon tables and the Untiered pool) and the median, 90%
    and 99% wait in hours at a kills-an-hour rate.
  - Acquisition sources.
- **Farming**: value per hour at proposed guides for every realm danger and every dungeon
  table, with dungeon coins on or off, compared with the stage gold targets.
- **Gathering**: value per hour per node and item at a nodes-an-hour rate, optionally smelted
  with an ore-per-bar input.
- **Recipes**: input cost, output guide, Market tax, margin and ROI for smelting, brewing and
  every forge blueprint.
- **Dungeon coins**: the ECON-010 table with chance and amount scales and clear and gap minutes,
  giving gold per hour compared with the stage targets.
- **Currency, membership, pass, residents**: the tools/econ-sim model ported to the page, with
  editable inputs. Outputs:
  - Supply at every horizon from 30 days to 10 years.
  - Membership gold value against its price.
  - Premium pass return.
  - Residents' sequestered gold.
  - The dormant share.
- **Export**:
  - A CSV or JSON file with `def_id` + `key`, the live guide, the proposed guide and a
    `status` (live or proposed).
  - The shared numbers: gold per dollar, tax and rarity percent.
  - Import of a JSON export.

Edits are kept in the browser's localStorage and are never sent anywhere or applied to a
server.

```
python3 tools/econ-dashboard/build.py            # from target/audit/LotL_Economy_Audit_Package (built if missing)
python3 tools/econ-dashboard/build.py --test     # also opens it in headless Chromium: every tab, search, no JS errors,
                                                 # and the page's simulator agrees with econ_sim.py at one year
```

`tools/audit-export/build_package.py` builds the dashboard into the package too
(`econ-dashboard.html`).

Limits:

- Ordinary tiered gear has no per-item chance here, because it rolls by ring and tier; the drop
  calculator gives those rates.
- The gathering and recipe tables use code defaults. The deployed candidates (gather, upgrade,
  recipe) are compared in the drop calculator's Economy panel.
- Upgrade costs by rarity are only in the drop calculator.
