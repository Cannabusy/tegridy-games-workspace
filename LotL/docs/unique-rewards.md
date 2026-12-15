# The six unique rewards, and the correction register (2026-12-15)

Austin's directive "Protocol 107 Stability Review and Next Development Authorization", §3.
The six unique rewards now do what their approved identities say
([integration-review-3-2026-12-14.md](integration-review-3-2026-12-14.md), review E;
[consolidated-requirements.md](consolidated-requirements.md) line 55). **Every number below is
provisional**, Claude's first pick, for Austin's balancing. Stats, item ids, names, tiers and
drop chances did not change, so saves are untouched.

Every effect is a content row (`content/world.json`: the item's effect row in `sets`, its
device in `devices`) run by the server: the client only draws the device. Tests:
`crates/kernel/tests/uniques.rs`.

**Measured (S43, 2026-12-15)**: [unique-utility.md](unique-utility.md) measures all six against
the T10 items, themselves with the effect off, the other Untiered items and the sets, with
their interaction tests (`crates/kernel/tests/unique_utility.rs`). It finds the budgets below
far from the measured values, the Architect's Echo described differently from what it does
(12 sparks, each 40% of one of the cast's shots; the table below now says so), and a lead on
Event Horizon's damage taken that turned out to be the survival test's monster leash, not the staff.

## The six

| Item | Class (slot) | Before | Now |
|---|---|---|---|
| **Vial of Black Rot** | Assassin (ability) | Every cast left a Contamination pool | **Contagion.** An enemy killed while Poisoned leaves **Black Rot** where it fell: 1.5 s, a pulse every 0.5 s in 2.2 tiles, 25% of its power, Poisoned 4 s. An enemy the rot poisoned, or killed, spreads it again. It spreads **3 times at most** from the first kill, then stops. Power 60% of the weapon hit. |
| **Event Horizon** | Staff: Wizard, Priest, Necromancer, Mage, Sorcerer, Summoner, Druid (weapon) | Two converging bolts (kept), nothing else | The two bolts still cross. **Every 4th attack** a **Singularity** opens where the bolts end (about 10 tiles out): it forms for 0.2 s, then pulses 6 times, every 0.2 s, in 2.6 tiles, drawing ordinary enemies 0.6 tiles toward its middle each pulse (never bosses, never through a wall), 15% damage, Slowed 1 s. Power 100% of the weapon hit. |
| **Realitybreaker** | Greatsword: Warrior, Samurai, Paladin, Death Knight (weapon) | Every 5th swing: 4 chain bolts | Heavy piercing sweeps (kept). **Every 3rd swing** a **Dimensional Fracture** opens where the swing ends: nothing for 0.5 s (drawn as an outline filling, so players see it coming), then one blast in 1.8 tiles, 120%, Armor Broken 2 s. Power 80% of the weapon hit. |
| **The Origin** | Mage (ability) | Every 2nd cast: an Echo burst | **Every 2nd cast** a **Temporal Anomaly** for 3 s where the cast lands: every 0.5 s in 3 tiles, 20% damage, **Temporal Slow** 1 s (control) and **Exposed** 1 s (vulnerability). Bosses are never given the control, only Exposed. Power 60% of the cast. |
| **Mantle of Creation** | Robe: Wizard, Priest, Necromancer, Mage, Sorcerer, Bard, Summoner (armour) | MP 50, DEF 11, WIS 10, debuffs 25% shorter | Same stats and resistance. **Every 300 mana spent** on abilities releases a **Pulse of Creation**: allies within 4 tiles (the wearer too) heal 8% of the wearer's maximum health and are Armored 3 s. Spending carries over; taking the robe off empties it. |
| **Architect's Seal** | All 20 classes (ring) | HP 120, ATT 7, debuffs 15% shorter; every 3rd **kill** a Discharge burst | Same stats and resistance. Each cast leaves an **Architect's Echo** where the cast landed: a ring of 12 sparks, each at **40%** of one of the cast's shots, with a **strict 4 s internal cooldown** (casting 300 times in 20 s still gives 5 echoes). |

"Power" is what a device's percentages are of: the share of the weapon's average hit or the
cast's damage given in the row.

## Safety rules (all server-side)

- **Internal cooldowns** (`set::Proc::cooldown_ticks`): kept per worn piece by the server.
  Nothing a client sends can reset one. Taking the piece off keeps the cooldown running.
- **No recursion.** A device never fires an ability proc (those fire only on a cast), and a
  device's kill never fires a kill proc. The one exception is contagion, which is counted: each
  Black Rot carries how many times it has spread, every enemy it poisons carries the same, and
  a kill can spread it only below the row's limit (`spreads`). Black Rot infects before it
  hurts, so what it kills falls infected.
- **Multiplayer.** Every device is its owner's. Its damage, kills, loot, XP and support credit
  go to the owner exactly as the owner's own hits do. Pulses that help (Pulse of Creation) reach
  every ally in range. Pull never moves a boss or a player.
- **Tooltips** come from the same rows (`set::Threshold::lines`). Tested word for word:
  "Every kill of a Poisoned enemy: Black Rot, which spreads from each poisoned enemy it kills, 3
  times at most", "Every 4th attack: Singularity at the end of its reach", "Every 3rd attack:
  Dimensional Fracture at the end of its reach", "Every 2nd ability: Temporal Anomaly", "Every
  300 mana spent: Pulse of Creation", "Every ability: Architect's Echo (at most once every 4 s)".

## New general parts (for any item, not code for one item)

| Part | Where | What |
|---|---|---|
| `cooldown_ticks` | proc | Internal cooldown |
| `spreads` | kill proc with a status | Contagion with a limit |
| `at_reach` | attack proc | Device at the end of the weapon's shot, not at the wearer |
| `"on": "mana"`, `mana` | proc | Fires every so much mana spent |
| `pull` | device pulse | Draws ordinary enemies in |
| `enemy2`, `spare_bosses` | device pulse | A second status; bosses skip the first |

## Sources and how long they take (unchanged)

| Item | Where it drops | Chance a kill, per looter |
|---|---|---|
| Vial of Black Rot | Quarantine Sector table | 6 in 1,000 |
| Event Horizon | Dead Observatory table; also crafted (blueprint from The Last Astronomer: 40 riftstone ingots, 50 essence, a Starfire Staff) | 5 in 1,000 |
| Realitybreaker, The Origin, Mantle of Creation, Architect's Seal | Convergence table | 6 in 1,000 each |

All six can also come from the general Untiered pool (world event bosses, the Abyss); see
[loot-config.md](loot-config.md) decision 4. Expected runs to obtain, by mode, are measured
by the drop calculator (`tools/drop-calc`) and listed in the audit package.

## Balance budgets (provisional)

Damage over its life, as a share of the hit or cast that powered it, with every pulse landing
on one target: Black Rot 75% for each spread, up to 4 rots from one kill chain; Singularity
6 pulses × 15% = 90% every 4 attacks (about 22% added to each attack); Dimensional Fracture
120% every 3 swings (40% added to each); Temporal Anomaly 6 pulses × 20% = 120% every 2 casts;
Architect's Echo 40% of one cast at most every 4 s. Pulse of Creation heals 8% of maximum
health every 300 mana. Measured numbers come with the class benchmarks (priority 3).

---

## Correction register: other items whose code differs from their design

**Done (S35, S36, 2026-12-15, branch `bal/equipment`)**: Austin approved the corrections below
with his own numbers for Echo Chamber, Prospector and Alchemist, and chain safeguards for the
Black Plague and Widow's Tear. What was built is in gameplay.md ("Approved equipment
changes") and measured in [equipment-measurements.md](equipment-measurements.md). The
Prospector's and Alchemist's 3- and 4-piece bonuses cannot be worn (a shared set has two
wearable pieces) and wait for Austin. The register as written before:

Not changed. The directive says not to redesign unrelated equipment without approval, so each
line is a proposal for Austin. Design words are from
[content-design-2026-12-14.md](content-design-2026-12-14.md) lines 557-559.

| Item | Design | Code today | Proposed correction | Uses a new part |
|---|---|---|---|---|
| Prospector set | Gathering | 2 pieces: HP +80, SPD +5 | 2 pieces: more materials gathered (for example +1 ore or herb in 4 gathers) | Needs a gathering bonus (new) |
| Alchemist set | Consumables | 2 pieces: VIT +6, WIS +6 | 2 pieces: potions heal more or last longer (for example +20%) | Needs a consumable bonus (new) |
| Nullguard set | Resistance | 2 pieces: DEF +6, HP +120 | 2 pieces: debuffs 15% shorter | `status_resist_pct`, exists |
| Ring of the Hunt | Elite damage | Boss damage +8% | Damage to elites and bosses +8% | Needs elite damage (new; bosses only today) |
| Echo Chamber | Secondary shot | Every 2nd cast: an echo at 40% | Every 4th attack: a secondary volley | `"on": "attack"`, exists |
| Riftwalker ring | Proc on a movement ability | Proc on any cast | Proc only on a dash or step (`blink`) | Needs a movement-only trigger (new) |
| Ring of Equilibrium | Capped stat conversion | Raises the lowest stat toward the highest, lowers none | Moves part of the highest stat into the lowest, capped | Change of `equalize_pct` (or a new effect) |
| Black Sun | Damage to cursed targets | Every kill of a Cursed enemy: Hex Circle | +X% damage to Cursed enemies (gameplay.md already records today's version) | Needs damage against a status (new) |

Found while doing this, not changed: **The Black Plague (4 pieces) and Widow's Tear can chain
without limit through poison damage.** Their pools' direct kills never fire them again, but an
enemy a pool poisoned that later dies from the poison itself does, since poison ticks do not
count as a device's. Each pool is limited to 3 at once, so it never runs away in one tick, but
the spread has no end. Giving them `"spreads": 2` (or any number) bounds it with the part
built here. Austin's call, as it changes how those items play. **Done (S35)**: chains with
depth 5, 4 new targets a death, 64 a chain, 85% a generation (provisional). Measured (S39,
[equipment-measurements.md](equipment-measurements.md)): the Black Plague's and Widow's Tear's
chains reach 64 in every large-field world (before: 17 to 197 poisoned, erratic); the Vial,
held to the same 4 a death, falls from 141-159 to 4-24 in dense fields, so its
`chain_targets` is the number to benchmark if it should keep its large reactions.
