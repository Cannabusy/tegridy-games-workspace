# DR-12: Druid forms, Bard songs and the piercing re-hit bug (2026-12-16)

Directive: P121 sections 7 (Druid) and 8 (Bard), DR-12 of the 2026-12-16 decision response,
continuation directive CD-06. Register rows CLASS-001, CLASS-002, STAB-013.

**What changed in the game:** one bug fix (piercing re-hits, live as soon as it is released) and
two candidate switches that are **off by default** (`druid_forms_c`, `inspired_dmg` on the dev
client's Combat tab; protocol 128). Nothing else about any class moved. Every figure is the
deterministic kernel with scripted controllers or the resident brain, not human play.

## 1. Bug fixed: piercing bullets struck big enemies again and again

A piercing bullet is meant to strike each enemy once (bug B1, fixed 2026-12-15 by a memory of
the last 8 piercing bullets on each enemy). Measuring the Bard showed a party of a Bard and an
Archer dealing **2.5 times** their separate damage to a boss-sized target under War Song. The
memory held 8 bullets; a boss body (radius 1.1-1.3 tiles) holds more than that when two bows
fire into it fast, so the oldest bullets were forgotten while still inside and struck again.
One Archer with a five-arrow piercing bow alone struck the largest body 2.6 times too often.

Fix (`crates/kernel/src/world.rs` `Monster::struck`/`strike`, `config.rs` `MON_PIERCE_MEMORY`):
an enemy remembers the last **24 piercing volleys** and, for each, which of its bullets struck,
instead of the last 8 bullets. Test `a_party_of_piercing_bows_strikes_a_big_enemy_once_a_bullet`
(equipment_fixes.rs): eight Berserk Archers with five-arrow piercing bows on the largest body
deal 0.98 of eight times one (was 1.82 per bow with the old memory, and one bow alone 2.6x).
The B1 stacked-dummy tests still pass.

What the bug had inflated (party DPS on a boss-sized dummy, T10 mid build, 60 s):

| Party | Before the fix | After |
|---|---:|---:|
| Bard (not casting) + Archer | 3,021 | 2,182 |
| Bard War Song + Archer | 7,527 | 2,640 |
| Knight, Archer, Wizard + Bard, War Song adds | 4,486 | 1,098 |
| Same, eight players, War Song adds | 12,567 | 3,120 |
| Archer party of four (Knight, Archer, Wizard, Archer) | 12,554 | 8,219 |
| Four Archers, end dungeons (brain) | 17/24 | 10/24 |

So the earlier "War Song is worth a whole extra damage dealer" and part of the bow classes'
boss numbers were the bug. Single-bow figures on a boss-sized dummy (Archer 1,379, Hawk Form
2,327) did not change.

## 2. Druid (CLASS-001)

Druid: wand 9.6 tiles. Charms: Wolf Form (standard), Bear Form, Hawk Form, Serpent Form (a
venom ring, no form). A form lasts 8 s, the Charm's cooldown 9 s: uptime 100% in every run, 4.7
mana a second (35 a cast). In a form the claw or bow uses the worn wand's damage times the
form's percent.

### Live, measured (T10 mid build; bosses: endgame build, human-like controller, 4 end bosses x 3)

| Charm | Reach | Speed | Def + | One target | Five targets | Bosses alone | Lost /s alive | Four Druids, end dungeons | Druid + Knight, Priest, Archer | Four, human-like dodge |
|---|---:|---:|---:|---:|---:|---|---:|---|---|---|
| Wolf | 1.6 | 130% | 0 | 1,530 | 1,530 | 2/12 | 133 | 0/24 | 19/24 | 0/24 |
| Bear | 1.6 | 85% | 12 | 1,851 | 1,851 | 5/12 | 105 | 0/24 | 19/24 | 0/24 |
| Hawk | 7.5 | 120% | 0 | 2,327 | 6,947 | 12/12 | 1 | 23/24 | 23/24 | 23/24 |
| Serpent | 9.6 | 100% | 0 | 1,638 | 1,638 | 11/12 | 0 | 16/24 | 21/24 | 18/24 |
| none (wand) | 9.6 | 100% | 0 | 1,376 | 1,376 | 11/12 | 0 | 12/24 | 10/24* | 11/24 |
| Knight (ref.) | 4.4 | - | - | 1,886 | 1,882 | 12/12 | 6 | 22/24 | 21/24 | 22/24 |
| Samurai (ref.) | 4.8 | - | - | 2,256 | 6,749 | 12/12 | 10 | 24/24 | 24/24 | 23/24 |
| Archer (ref.) | 7.5 | - | - | 1,379 | 4,134 | 12/12 | 1 | 10/24 | 22/24 | 20/24 |

\* "none" keeps every party member's ability key up, so that cell is not comparable.

Findings:

- **The melee forms are a real class problem, not the controller.** The claw reaches 1.6 tiles,
  a third of every other melee weapon (sword 4.4, katana 4.8, dagger 5.6). At that range almost
  every hit is from a bullet under 0.2 s old (combat-investigation.md A2). Wolf deals 1.11x the
  wand and Bear 1.35x for giving up 8 tiles of reach: no reason to leave ranged safety.
- **Hawk Form is the Druid's best option at everything**: the best single-target and area
  damage, the safest range, and better than the Archer (its nearest reference) in four-player
  dungeons (23/24 against 10/24) and single target (1.7x).
- Serpent (a venom ring, no form) works as a ranged utility style.

### Candidate (`druid_forms_c`; 0 off, 1 Wolf and Bear, 2 also Hawk)

Rows in content/world.json `forms` (`wolf-c`, `bear-c`, `hawk-c`) and one new shot,
`form-claw` (3.3 tiles, the claw's own art). Taken only while the knob is on; Hexed and every
other form unchanged. Identities kept: Wolf fast and the hardest single-target hitter, Bear the
tank, Hawk the safe ranged area form.

| Row | Live | Candidate |
|---|---|---|
| Wolf | claw 1.6 tiles, speed 130%, rate 125%, damage 90% | form-claw 3.3 tiles, speed 140%, rate 135%, damage 150%, Defence +10, cannot be Slowed |
| Bear | claw x3 1.6 tiles, speed 85%, rate 80%, damage 60%, Defence +12, no Slowed/Dazed | form-claw x3 3.3 tiles, speed 90%, rate 80%, damage 75%, Defence +30, no Slowed/Dazed/Stunned/Paralyzed |
| Hawk (knob 2) | 2 arrows, damage 80% | 2 arrows, damage 60% |

Measured with the knob at 2:

| Charm | One target | Five targets | Bosses alone | Lost /s alive | Four Druids | With Knight, Priest, Archer | Four, dodge |
|---|---:|---:|---|---:|---|---|---|
| Wolf | 2,864 | 2,859 | 11/12 | 29 | 11/24 | 22/24 | 14/24 |
| Bear | 2,403 | 2,403 | 12/12 | 8 | 17/24 | 22/24 | 14/24 |
| Hawk | 1,659 | 4,946 | 12/12 | 1 | 20/24 | 23/24 | 23/24 |

Each form now has a reason: Wolf 2.1x the wand and 1.27x the Samurai on one target, for 3.3
tiles of reach and the most damage taken; Bear takes a quarter of Wolf's damage; Hawk keeps
the safe range and the area damage at 1.2x the wand. Steps tried and dropped: Wolf at 135%
damage without Defence (9/12 bosses, 4/24 dungeons). Hawk at 60% stays above the Archer in
dungeons (20/24 against 10/24); lowering it further would hide the Druid's ranged option.

Bear close-range control (added after the first review): a form row may now say what its own
attack inflicts (`"inflict"`, the same on-hit as an ability's). The candidate Bear's claws Daze
for 1 s (an ordinary enemy fires half its bullets; bosses shrug Daze off, `BOSS_IMMUNE`, so
boss numbers do not move). Still behind `druid_forms_c`; the live Bear is unchanged. Test
`forms.rs` `the_candidate_bears_claws_daze_and_the_live_bears_do_not`. Measured with the route
controller (human-like) through the four end dungeons, 15 worlds each (`dr12_bear_daze`,
/mnt/project-files/dr12/dr12_bear_daze.csv):

| Party | Bear | Cleared /60 | Deaths per run | Damage taken a minute | Median clear s |
|---|---|---|---|---|---|
| Four Bear Druids | no Daze | 57 | 0.42 | 2,421 | 126 |
| Four Bear Druids | Daze 1 s | 55 | 0.43 | 2,508 | 133 |
| Knight, Priest, Archer, Bear | no Daze | 58 | 0.28 | 2,143 | 88 |
| Knight, Priest, Archer, Bear | Daze 1 s | 60 | 0.07 | 1,947 | 84 |

A small group gain: with a Bear in front, the party takes 9% less and dies a quarter as often.
Four Bears gain nothing (they all Daze the same target, and the route controller pulls one
enemy at a time, where Daze matters least). It gives the Bear a group role without more
damage. Not covered: human playtest of the forms.

Split out for private testing (Austin 2026-12-17 approved only the Daze): server switch
`--bear-daze` (server.args) gives the **live** Bear Daze 1 s through the `bear-daze` row, with the
Wolf/Bear/Hawk rework still off. Test `forms.rs`
`bear_daze_switch_dazes_ordinary_enemies_and_never_a_boss`.

## 3. Bard (CLASS-002)

Bard: bow, 2 piercing arrows, robe. Lute styles: Ballad (standard; allies within 5 tiles
Inspired: shots fly two range steps farther), Song of Vigor (hold: heals all near), War Song
(allies Berserk: a quarter faster fire), Discord (a ring that Weakens enemies).

### Live, measured after the fix (party DPS on a boss-sized dummy, 60 s; added = casting minus the same party with the Bard not casting)

| Lute | Own DPS | Mana /s | Added, 2 players | 4 | 8 | Ally uptime | Party of 4 vs Archer's | Bosses alone | Four Bards, end dungeons | Bard + Knight, Priest, Archer | Four, dodge |
|---|---:|---:|---:|---:|---:|---:|---|---|---|---|---|
| Ballad | 784 | 7.0 | 0 | 0 | 0 | 99% | 7,622 vs 8,219 | 12/12 | 0/24 | 20/24 | 1/24 |
| Song of Vigor | 784 | 0* | 0 | 0 | 0 | - | 7,622 vs 8,219 | 9/12 | 6/24 | 18/24 | 7/24 |
| War Song | 964 | 13.2 | 493 | 1,098 | 3,120 | 99% | 8,720 vs 8,219 | 12/12 | 0/24 | 19/24 | 2/24 |
| Discord | 1,099 | 15.2 | 315 | 315 | 315 | - | 7,937 vs 8,219 | 12/12 | 3/24 | 23/24 | 9/24 |
| not cast | 784 | 0 | - | - | - | - | 7,622 | 12/12 | 0/24 | 5/24** | 0/24 |

\* Song of Vigor heals only when someone is hurt; a dummy does not hurt. \*\* not comparable
(every member's ability key up).

Findings:

- **The standard song adds nothing to a party's damage.** Inspired only lengthens shots, so the
  Bard's default identity is worth 0 at every party size.
- War Song is the useful support style (a Berserk Bard makes a party of four beat the same
  party with an Archer instead, 8,720 against 8,219).
- **Solo the Bard is the weakest bow user**: 784 own DPS against the Archer's 1,379, a robe,
  and four Bards clear 0-6 of 24 end dungeons. Bosses alone with the human-like controller are
  fine (12/12 except Song of Vigor 9/12).
- What Berserk and Inspired are worth to one character (held on, T10, 60 s): Berserk adds 17-26%
  (Knight 1,650 to 1,975, Ninja 2,556 to 3,076); Inspired as live adds 0.

### Candidate (`inspired_dmg`, percent; 0 off)

Inspired also adds this much to weapon damage (`world.rs`, where the weapon volley is made);
it keeps its range. The Bard is inside its own song, so this is also the modest self-benefit
P121 section 8 asks for. No other class gives Inspired except the Bard's song and enchantments
that already list it.

| Knob | Own DPS | Added, 2 | 4 | 8 | Party of 4 | Four Bards | With Knight, Priest, Archer |
|---|---:|---:|---:|---:|---:|---|---|
| 0 (live) | 784 | 0 | 0 | 0 | 7,622 | 0/24 | 20/24 |
| 15 | 935 | 353 | 818 | 2,053 | 8,440 | 1/24 | 20/24 |
| 25 | 1,043 | 598 | 1,392 | 3,541 | 9,014 | 0/24 | 22/24 |

**Proposal: 20%.** It puts Ballad a little under War Song's party value (War Song 1,098 /
3,120) at half War Song's mana (7.0 against 13.2 a second), keeps the two songs distinct
(damage and reach against fire rate), and lifts the Bard's own damage about a quarter. It does
not fix four-Bard dungeon survival: that is the robe and 120 base health, which this directive
does not let us change with equipment or class-wide stats. Remaining option for later: a small
heal on Ballad (an ability-row change), measured the same way.

## 4. How to run

From `LotL/` (4 threads; each a few minutes):

```
LOTL_INV_OUT=/path LOTL_INV_THREADS=4 cargo test --release -p lw-kernel --features investigation --test combat_investigation dr12_druid -- --ignored --nocapture
... dr12_bard, dr12_song_pairs, dr12_buff_worth
cargo test --release -p lw-kernel --test equipment_fixes   # the re-hit guard
```

CSV: `dr12_druid.csv`, `dr12_bard.csv` (copies in project files `dr12/`).

## 5. Limits

- Scripted controllers and the resident brain. "Four of it" parties are a stress test of one
  class, not a normal party.
- 3 boss seeds and 8 dungeon worlds per row: a difference of one clear is noise.
- The candidates are rows and knobs; values are proposals for the reviewer and Austin.
