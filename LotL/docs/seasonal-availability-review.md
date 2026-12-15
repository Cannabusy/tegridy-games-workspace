# Seasonal event availability review (S47, 2026-12-15)

Austin's directive of 2026-12-15, section 5: "Review seasonal event availability without
unnecessarily retiring existing rewards." A review only: **nothing in the game changed**.
FINDINGS 13 is the starting point: seasons replace the normal world event rotation, so some
rewards come only on non-season days and others only in one season. Figures are from the code
and content at protocol 119 (`kernel/src/journeys.rs`, `shared/src/journey.rs`,
`content/world.json`); counts of days are **exact**, counts of events are **upper bounds**
from the timers (labelled), nothing here is measured from play.

## 1. How it works today

- **World events** (`journeys.rs`): the first 10 min after a world starts, then one 45 min
  after the last ended (`EVENT_EVERY_SECS`). A boss comes down in the realm with the most
  players out (none out: it waits, retrying every 60 s) and stays up to 20 min. Slain, it
  leaves its own dungeon's portal open for 120 s where it fell (`EVENT_PORTAL_SECS`); escaped,
  no portal.
- **Which boss** (`World::event_boss`): in a holiday season, **every** event is that season's
  boss; otherwise the three ordinary bosses in turn (Rift Titan, Dread Sovereign, Golem Prime).
- **Seasons** (`journey::season_of`, by the server's UTC day): Frostfall 10 Dec - 6 Jan,
  Heartsong 7-21 Feb, Bloomtide 20 Mar - 20 Apr, Sunfire 21 Jun - 20 Jul, Hollow Moon
  15 Oct - 5 Nov.
- **Event dungeons** have no key, are in no shop, mission or ordinary drop (`DungeonDef::keyed`
  is false): the slain event boss's portal is the only way in.

Days a year (exact, `season_of` over every day of 2026, 2027 and 2028):

| Period | Days | Leap year |
|---|---|---|
| No season (ordinary rotation) | 238 | 239 (29 Feb is in no season) |
| Frostfall | 28 (22 in December, 6 in January) | 28 |
| Heartsong | 15 | 15 |
| Bloomtide | 32 | 32 |
| Sunfire | 30 | 30 |
| Hollow Moon | 22 | 22 |
| All seasons | 127 | 127 |

Events a day, **upper bound**, for a world that always has players out in a realm: one every
45 min plus the boss's time up, so 22.15 a day (1,440 / 65) if each boss stays its full
20 min and 32 (1,440 / 45) if each fell at once. Call it 22-32. A portal needs the boss slain, so dungeon openings are at
most this.

## 2. What each reward's availability is

### 2.1 The event dungeons and what only they drop

| Event dungeon (boss that opens it) | Open on | Days a year | Openings a year, one world, upper bound | Rewards found only there (other sources in brackets) |
|---|---|---|---|---|
| Titan's Breach (Rift Titan) | non-season days, 1 event in 3 | 238 | 1,758-2,539 | Forge Plan 11, Worldsplitter, Crownbreaker, Riftforged Plate, Band of the Berserker, Ring of the Colossus (also its blueprint, row 10); Heart of the Mountain (also Prime Foundry) |
| The Dread Court (Dread Sovereign) | non-season days, 1 in 3 | 238 | 1,758-2,539 | Forge Plan 12, Signet of Conquest, Warlord's Helm, Bloodbound Plate / Vestment / Garb, Bloodstone, Crown of the Unbowed (also its blueprint, row 11) |
| The Prime Foundry (Golem Prime) | non-season days, 1 in 3 | 238 | 1,758-2,539 | Forge Plan 13, Mechanist Plate / Vestment / Garb, Unbroken Wall (also its blueprint, row 12); Heart of the Mountain (also Titan's Breach); Command Insignia (also Blacksite, Bunker 17) |
| Rimefather's Hall (Frost Tyrant) | Frostfall, every event | 28 | 620-896 | Forge Plan 14, Eternal Plate, Shroud of Mourning, Glass Halo; Staff Yesterday (also Broken Hour; blueprint row 13), Tomorrow (also Broken Hour) |
| The Broken Vow (Heartrender) | Heartsong, every event | 15 | 332-480 | Forge Plan 15, Ashen Plate, Sacred Flame, Crown of Thorns, Unbroken Promise, Twin Soul; blueprint row 14 (Oathkeeper) |
| The Everspring (Bloom Warden) | Bloomtide, every event | 32 | 709-1,024 | Forge Plan 16, Wild Hunt Plate / Garb / Vestment, Ring of the Hunt, Heart of the Elder Oak (blueprint row 15) |
| The Last Noon (Sun Wyrm) | Sunfire, every event | 30 | 665-960 | Forge Plan 17, Skybreaker, Dustwalker Coat (also Deadman's Crossing), Disc of Ra, Quiver of Falling Stars, Shattered Sky (blueprint row 16) |
| The Hollow Fields (Hollow Harvester) | Hollow Moon, every event | 22 | 487-704 | Forge Plan 18, Soulstone; Witching Hour, False Idol, Coven Mother's Robe, Binding Circle (all also Witchmire; Witching Hour is blueprint row 17) |

Every Forge Plan above is 4 in 1,000 per looter per clear (before luck), so about 250 clears
for one. A player who clears The Broken Vow twice on each of its 15 days needs about 8 years of
Heartsongs on average for its plan; the same effort on Titan's Breach's 238 days finds one in
about half a year.

### 2.2 Other things that depend on the season

| What | Only on | Days a year |
|---|---|---|
| Holiday event loot: gear one rarity better, 60% egg chance (35% otherwise), Untiered chance doubled (1 in 200, not 1 in 400) | season days (any season's boss) | 127 |
| Ordinary event loot (no rarity step) and the three ordinary bosses' kills | non-season days | 238 |
| Feats and titles of the ordinary event dungeons (Titanbreaker, Giantsbane, Unbowed, Dreadbane, Forgebreaker, Scrapper: 25 clears, 50 boss kills) | non-season days | 238 |
| Feats and titles of a season's dungeon (Winterborn, Thawbringer; Vowbreaker, Heartmender; Seasonturner, Thornbreaker; Sundowner, Dusk-Bringer; Last Reaper, Sheafbreaker) | that season | 15-32 |
| Blueprints rows 10-17 by 10 kills of the event dungeon's boss | as the dungeon | as above |

What is **not** limited by the calendar: every drop above trades on the Market and in direct
trades all year (supply comes only in its window); a learned blueprint crafts all year; feat
counts carry over from one year's season to the next; the battle pass, login calendar and
daily missions do not depend on the holiday season.

## 3. Findings

1. **Nothing is retired today.** Every reward can still be obtained; the issue is how narrow
   some windows are. The 238 ordinary days lose all three ordinary dungeons for 127 days a
   year, in five breaks of 15-32 days.
2. **The shortest window is Heartsong** (15 days, at most 332-480 openings a world a year):
   its six rewards and two feats are the hardest in the game to come by on the calendar, not
   by design of their own drop rates (the same 4-8 in 1,000 as everywhere else).
3. **Season-only rewards are not marked anywhere a player sees**; nothing tells a player in
   February that The Hollow Fields will next open in October.
4. **Events need players out in a realm.** On a quiet world the events are fewer than the
   upper bounds above, and a seasonal window on such a world may give very few openings.

## 4. Options that keep every reward (for Austin; none built)

Each is described with what it changes; none removes a reward. A balancing measurement of the
chosen one would come from the event timers above and the loot rows, not from play.

| Option | What changes | Ordinary dungeons | Seasonal dungeons | Notes |
|---|---|---|---|---|
| A. Keep as is | nothing | 238 days | 15-32 days | scarcity of seasonal rewards is a feature if Austin wants it |
| B. Share the season | in a season, every other event (or 2 in 3) is the season's boss, the rest the ordinary rotation | 365 days, fewer a day in seasons | same days, half to two thirds the openings | one change in `World::event_boss` |
| C. A second, seasonal event | the season's boss comes on its own timer beside the ordinary rotation | 365 days, unchanged a day | same days and openings as now | twice the event bosses in a season; check the tick and realm load |
| D. Off-season echoes | a seasonal boss appears now and then outside its season (say 1 event in 20 on ordinary days, in turn) | 238 days, a few fewer events | all year, rarely; full rate in its season | keeps the season's identity; lengthens every window |
| E. Keys out of season | a seasonal dungeon's key drops rarely (or is a calendar or pass reward) outside its season | unchanged | all year by key | `DungeonDef::keyed` would need a seasonal exception; new key ids are an id-registry change |
| F. Plans and blueprints only | plans 14-18 (or their blueprints) also come from somewhere all year | unchanged | dungeon unchanged | narrows the issue to the plans, the rarest rewards |
| G. Say when | the season calendar and which dungeon opens when, in the event window and the Record | unchanged | unchanged | information only; can go with any option |

The decision that matters is whether seasonal scarcity is wanted: with A or G the shortest
window stays 15 days (Heartsong); with B, C or D no ordinary dungeon is ever away for more than
an event or two; with D, E or F no seasonal reward is away for 11 months.
