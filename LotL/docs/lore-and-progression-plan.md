# Lore and progression plan, danger 11-20 (proposal, 2026-12-14)

Austin, 2026-12-14 16:15 UTC: pick specific enemies, sprites and biomes for the harder levels
from the art we have, add some lore dungeons and lore-tied drops, and let the game tell a real
story through small hidden touches players find for themselves. His standing rule (2026-12-12)
still holds: **no lore text in the UI**. The story is told by names, places, which enemies
stand together, what they drop, rare spawns, feat titles and how a fight plays, never by
paragraphs. Every pick here is a proposal for Austin to change; the dungeon names, bosses and
mechanics are his (content-design-2026-12-14.md).

## The thread that ties it together

The game is already a multiverse: realms are fragments of other worlds (Terminus, Gehenna,
Earth-404...), and Convergence at danger 20 is where they meet, built by **The Architect**.
The plan reads the danger ladder as the Architect's collection, oldest world first:

- Each dungeon is a world the Architect took, frozen at the moment it broke. What broke it is
  its mechanic: the Grove before any city (the First Beast, the first thing copied), a kingdom
  the night its king was killed (Crownless Keep), a duel that never ends (Deadman's Crossing),
  a war machine left running (Blacksite), a clock stopped mid-tick (Broken Hour), a prison for
  what could not be copied (Hollow Prison), the copies that came out wrong (Reflection), and
  the world being erased to make room (Uncreation).
- Climbing the danger levels walks the Architect's work forward in time. Players never read
  this; they notice it: the same few names, objects and colours turn up in places that should
  have nothing to do with each other.

## Recurring touches (no text, found by players)

- **The Architect's mark**: one recurring rare item family, "fragments" (a ring or charm per
  lore dungeon, 1-3 in 1,000 from its boss) whose names chain together (Fragment of the Hunt,
  of the Crown, of the Hour...). Wearing several says nothing; collecting them all earns a feat
  with a title (proposed: **Cartographer**). Uses the feat and loot-table systems as they are.
- **Rare wanderers**: one rare spawn per lore dungeon (a 1-in-40 chance a minion is replaced),
  a single enemy that does not belong: a Dire Wolf pup in Crownless Keep's kennels, a Clockwork
  Guard standing in Deadman's Crossing, a Reflection copy of the player's own class in Hollow
  Prison. Needs a small engine addition (a rare-minion row on the dungeon), to be built and
  tested like the rest.
- **Boss drops that answer each other**: the Fallen King drops the Usurper's dagger, the
  Usurper drops the King's signet; Marshal Graves drops the Hangman's rope and the Hangman the
  Marshal's badge. Two players comparing bags find the story.
- **Feat titles as the story's chapter names** (short, worn over the name): Wildborn, Kingmaker,
  Last Draw, Decommissioned, Out of Time, Unbound, Original, Unwritten.
- **Realm and region names** where the open world grows past danger 10 (owned by the main
  thread's world work): each new ring named for the world its dungeon came from.

## Danger 11-20 by dungeon

Skins are ones in `content/skins.json` today (stand-ins where art is missing, listed in
asset-mapping.md). Biomes are the region themes the open world already has
(`zones::THEME_IDS`) until danger 11+ regions exist. **Lore dungeons** (marked L) carry a
fragment, a rare wanderer and paired drops; the others carry one touch each.

| Danger | Dungeon | Biome (outside) | Enemies (skin) | Miniboss / boss (skin) | Story beat | Touch |
|---|---|---|---|---|---|---|
| 11 | Primordial Grove (built) | wilds, frostlands portal | Dire Wolf (dire-wolf), Thornbeast (beast-boar), Wild Guardian (golem), Sky Predator (imp) | Ancient Stag (war-rhino) / The First Beast (dire-wolf, beast-brown-bear, imp) | The first thing the Architect copied | Fragment of the Hunt (to add); title Wildborn (built) |
| 12 | Dead Observatory (built) | cursed-land | as built | as built | The one who saw the Architect coming | Fragment of the Stars (to add) |
| 13 L | Crownless Keep | cursed-land | Fallen Knight (black-knight), Royal Archer (shade-archer), Grave Mage (skeleton-mage), Executioner (skeleton-berserker) | The Usurper (dread-knight) / The Fallen King (death-lord), spectral army of grave-knight adds | A kingdom on the night its king died | Paired drops King's signet / Usurper's dagger; rare wanderer Dire Wolf pup; title Kingmaker |
| 14 L | Deadman's Crossing (built 2026-12-15) | dune-sea | Outlaw (drifter), Dead Gunslinger (zombie bouncer), Bounty Hunter (hunter), Spectral Deputy (farmer) | The Hangman (knight free-lance) / Marshal Graves (marksman) | A duel at noon that repeats forever | Paired drops Badge of the Marshal (Hangman) / Outlaw's End (Marshal); objective: still three Noon Bells; title Last Draw (built); rare wanderer Clockwork Guard (to add) |
| 15 | Blacksite (built 2026-12-15) | dead-city | Operative (survivor soldier), Suppressor (survivor prepper), Demolition Unit (survivor scavenger), Assault Drone (electric drone) | Project Cerberus (Demon Beast 3) / Director Zero (survivor office-worker) | A war machine nobody turned off | Paired drops Heart of the Incursion (Cerberus) / Command Insignia (Director); objective: three Override Terminals; title Decommissioned (built) |
| 16 L | Broken Hour (built 2026-12-15) | ruined-town | Temporal Echo (knight-errant), Clockwork Guard (Golem3), Paradox Wraith (Beholder3), Time Fragment (Beholder1) | The Second Hand (seraph-guard) / The Timekeeper (white-knight) | The clock of a world stopped mid-tick | Paired drops The Final Second (Second Hand) / Tomorrow (Timekeeper); objective: three Hour Seals; title Out of Time (built); Fragment of the Hour and the Echoes wearing the classes of that day's dead: not built |
| 17 | Hollow Prison (built 2026-12-15) | hellscape | Bound Horror (Demon Beast 4), Chain Warden (Demon Elite 6), Prison Construct (Demon Elite 1), Escaped Entity (Demon Elite 3) | The Jailer (Demon Elite 4) / The Gatekeeper (Demon Beast 5) | What could not be copied | Paired drops Otherworld Seal (Jailer) / Mace of the Gatekeeper (Gatekeeper); objective: three Prison Seals; title Unbound (built); rare wanderer: a Reflection copy (to add) |
| 18 L | Reflection (built 2026-12-15) | frostlands (ice) | False Knight (knight-commander, glass tint), Mirror Mage (Demon Spawn 8, glass), Hollow Copy (survivor archer, glass), Fractured Beast (Jak, glass) | The Doppelganger (banneret, violet glass) / The False One (Demon Spawn 13, near-white) | The copies that came out wrong | Paired drops The Missing Finger (Doppelganger) / Veil of Nothing (False One); objective: three True Mirrors; title Original (built); Fragment of the Mirror and copies wearing the party's own classes: not built |
| 19 | Uncreation (built 2026-12-15) | the Abyss's colours | Nullborn (Demon Spawn 7, violet), Erased Soul (Imp 6, near-white), Void Stalker (Demon Spawn 9, violet), Reality Fragment (Demon Spawn 6, violet) | The Oblivion Herald (Demon Spawn 11) / The Unmaker (Demon Spawn 4) | A world being erased to make room | Paired drops Mantle of Nobody (Herald) / Book of Unwritten Names (Unmaker); objective: three Reality Anchors; the floor is erased around the Unmaker (lasting Unmade Ground); title Unwritten (built); Fragment of the Unwritten: not built |
| 20 | Convergence (built) | Abyss | as built | as built | Where the worlds meet; the Architect | Fragments complete: title Cartographer |

Escalation across the ladder: more shots in the air (bullet budgets rise with danger), more
phases and mechanics stacked per boss, objectives that ask more of a party (Grove: 3 roots;
Keep: hold the throne room; Crossing: win a duel; Hour: stop the clocks in order; Prison: keep
seals shut while fighting; Reflection: tell the copy from the real one; Uncreation: survive a
shrinking arena), and loot tables that lean further into Untiered pieces and plans.

## Order of work

From the main chat, one dungeon a commit, each with tests, real-damage runs, docs and an entry
in `main-chat-work-log.md`: 13 Crownless Keep, 14 Deadman's Crossing, 15 Blacksite, 16 Broken
Hour, 17 Hollow Prison, 18 Reflection, 19 Uncreation; then the fragments and rare wanderers
across 11-20; then the missing lower levels (1 Forgotten Hamlet, 6 Witchmire, 7 Bunker 17 and 8 Crimson
Monastery, all built 2026-12-15). The danger 11+ open world (regions, populations) stays with the main
thread's world work. Nothing is released without Austin's go.

## Open for Austin

- Fragments, rare wanderers and paired drops are proposals; say which to keep.
- Real art for the stand-ins (asset-mapping.md "Primordial Grove stand-ins" and the table above).
- Whether Reflection's copies may wear the players' own class looks (it is the strongest touch).

## Austin's answer (2026-12-14 16:24 UTC)

He likes the plan: keep going. His story basis sits above it: the Abyss boss is the demon
causing the dimensional incursions, and the mage whose voice opens the game keeps players safe
in her pocket dimension (Pocket Dim) between fights. So the Architect's collection is what the
incursions tore open; the demon is why the worlds are breaking, the Architect is who keeps them.
Event bosses each get their own dungeon; higher-tier dungeons can also drop from elites at high
danger; no placeholder art (Register 3 M1-M6).

## World event bosses' own dungeons (2026-12-14, built; Register 3 M5)

Every world event boss came through an incursion: the demon's tearing of the worlds drops a
lord of some other world into ours. Slain, it leaves the tear open behind it for two minutes,
and the way leads to the world it ruled. No text says so; the portal, the boss and the loot do.

| Event boss | Its dungeon (danger) | Who waits | Lore touches |
|---|---|---|---|
| The Rift Titan | Titan's Breach (8) | Gharak the Riftborn; Korrgath, Titan of the Breach | The Titan we fight is one of Korrgath's brood. Three Breach Anchors hold the tear open. Worldsplitter, Ring of the Colossus, Heart of the Mountain |
| The Dread Sovereign | The Dread Court (8) | The Herald of Ash; the Sovereign, Enthroned | The Sovereign rules a court of the demon's vassals; three seals keep the throne. Crown of the Unbowed, Signet of Conquest, the Bloodbound pieces |
| Golem Prime | The Prime Foundry (8) | The Overseer; Golem Prime, Heart of the Forge | A foundry whose makers are long gone; the machines kept building. The Mechanist pieces, Unbroken Wall, Command Insignia |
| Rimefather (Frostfall) | Rimefather's Hall (9) | Hoarfang, the Old Bear; Rimefather, King of the Long Winter | A winter that froze time: Hoarfang drops Yesterday, Rimefather drops Tomorrow. Light the three Frozen Hearths. Eternal Plate, Glass Halo |
| Vaela the Heartrender (Heartsong) | The Broken Vow (9) | Caddric, the Oathsworn; Vaela, Keeper of the Broken Vow | A wedding the demon's war never let finish: her sworn knight kept his oath past death and hers broke. Light the three Vow Candles. Caddric drops Twin Soul, Vaela drops Unbroken Promise; her plan forges Oathkeeper. Crown of Thorns, Ashen Plate, Sacred Flame. Her court: Kindled Imps, Crimson Votaries, Vowbanner Imps, Heartthorn Fiends |
| The Thornmother (Bloomtide) | The Everspring (9) | Bramblewarden; The Thornmother, Keeper of the Everspring | A garden where she would not let spring end, so nothing in it could grow up and leave. Tend the three Unwilting Blooms and the season turns. The whole Wild Hunt set drops here: Bramblewarden gives the Ring of the Hunt, the Thornmother the Heart of the Elder Oak, which her plan also forges. Her garden: Snapjaw Blooms, Bulbspitters, Thornmaws, Rootbound Golems |
| Solgarath (Sunfire) | The Last Noon (9) | Ashjaw, the Noon Tyrant; Solgarath, the Sun That Would Not Set | The age of the great beasts, held at noon: the sky was falling and Solgarath stopped the sun so the end would never come. Turn the three Stilled Sundials and the afternoon begins. The loot is the falling sky: Shattered Sky (also his plan), Skybreaker, Ashjaw's Quiver of Falling Stars; Solgarath drops the Disc of Ra; Dustwalker Coat. His age: Noon Raptors, Sunstalkers, Spitfangs, Sunhorns |
| the Hollow Harvester (Hollow Moon) | The Hollow Fields (9) | Thresh, the Last Reeve; the Hollow Harvester, Lord of the Last Sheaf | A village that asked for a harvest that would never fail. The Harvester gave it one, and kept reaping after the grain ran out: the villagers, their priest, their bowmen, and the dead sown back into the furrows to come up again. Its reeve still counts the sheaves. Snuff the three Harvest Lanterns and the night finally falls. The Hollow Coven set drops here (Witching Hour, False Idol, Coven Mother's Robe; the Harvester gives the Binding Circle and its plan forges Witching Hour); Thresh drops the Soulstone. Its fields: Reaped Villagers, Hollow Priests, Sown Dead, Harvest Yeomen |
