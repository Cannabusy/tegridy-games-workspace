# Content status

Written by `server --content-report`; do not edit by hand. A test fails when this file and the
content pack disagree. "Lacks" is measured against the phase 8 standard (`shared/src/report.rs`);
"Status" is the dungeon row's `status` in world.json, set by a person on Austin's ladder.

## Dungeons

| Dungeon | Danger | Loot tier | Cast | Minibosses | Boss phases | Telegraphed | Own loot rows | Status | Lacks |
|---|---|---|---|---|---|---|---|---|---|
| Forgotten Hamlet | 1 | 1 | 4 | 1 | 4 | 3 of 9 | 7 | Automated tests passed | nothing |
| Wolf Den | 2 | 2 | 3 | 1 | 3 | 3 of 7 | 0 | Content configured | its own loot table, a forge plan |
| Goblin Warren | 3 | 3 | 3 | 1 | 3 | 3 of 7 | 0 | Content configured | its own loot table, a forge plan |
| Orc Stronghold | 3 | 3 | 3 | 1 | 3 | 3 of 7 | 0 | Content configured | its own loot table, a forge plan |
| Renegade Keep | 4 | 4 | 3 | 1 | 3 | 3 of 8 | 0 | Automated tests passed | its own loot table, a forge plan |
| Quarantine Sector | 4 | 4 | 4 | 1 | 3 | 3 of 8 | 10 | Automated tests passed | nothing |
| Demon Pit | 5 | 5 | 3 | 1 | 3 | 3 of 8 | 0 | Content configured | its own loot table, a forge plan |
| Witchmire | 6 | 5 | 4 | 1 | 4 | 2 of 8 | 7 | Automated tests passed | nothing |
| Bunker 17 | 7 | 6 | 4 | 1 | 4 | 2 of 9 | 6 | Automated tests passed | nothing |
| Titan's Breach | 8 | 6 | 4 | 1 | 4 | 6 of 8 | 7 | Automated tests passed | nothing |
| The Dread Court | 8 | 6 | 4 | 1 | 4 | 5 of 8 | 8 | Automated tests passed | nothing |
| The Prime Foundry | 8 | 6 | 4 | 1 | 4 | 5 of 8 | 7 | Automated tests passed | nothing |
| Crimson Monastery | 8 | 6 | 4 | 1 | 4 | 4 of 9 | 9 | Automated tests passed | nothing |
| The Overgrown Crypt | 9 | 9 | 5 | 1 | 3 | 3 of 7 | 0 | Content configured | its own loot table, a forge plan |
| Rimefather's Hall | 9 | 7 | 4 | 1 | 4 | 5 of 9 | 6 | Automated tests passed | nothing |
| The Broken Vow | 9 | 7 | 4 | 1 | 4 | 5 of 9 | 6 | Automated tests passed | nothing |
| The Everspring | 9 | 7 | 4 | 1 | 4 | 5 of 9 | 6 | Automated tests passed | nothing |
| The Last Noon | 9 | 7 | 4 | 1 | 4 | 5 of 9 | 6 | Automated tests passed | nothing |
| The Hollow Fields | 9 | 7 | 4 | 1 | 4 | 5 of 9 | 6 | Automated tests passed | nothing |
| The Abyssal Gate | 10 | 10 | 4 | 2 | 3 | 4 of 7 | 0 | Content configured | an objective, its own loot table, a forge plan, a feat |
| Halls of Cinder | 10 | 10 | 3 | 2 | 4 | 4 of 9 | 0 | Content configured | an objective, its own loot table, a forge plan, a feat |
| The Hollow Throne | 10 | 10 | 5 | 2 | 4 | 3 of 11 | 0 | Content configured | an objective, its own loot table, a forge plan |
| Riftbloom Hollow | 10 | 10 | 5 | 1 | 3 | 3 of 7 | 0 | Automated tests passed | its own loot table, a forge plan |
| Primordial Grove | 11 | 10 | 4 | 1 | 2 | 2 of 3 | 7 | Automated tests passed | nothing |
| Dead Observatory | 12 | 10 | 4 | 1 | 3 | 3 of 8 | 15 | Automated tests passed | nothing |
| Crownless Keep | 13 | 10 | 4 | 1 | 4 | 6 of 10 | 9 | Automated tests passed | nothing |
| Deadman's Crossing | 14 | 10 | 4 | 1 | 4 | 6 of 9 | 6 | Automated tests passed | nothing |
| Blacksite | 15 | 10 | 4 | 1 | 4 | 6 of 9 | 6 | Automated tests passed | nothing |
| Broken Hour | 16 | 10 | 4 | 1 | 4 | 3 of 9 | 6 | Automated tests passed | nothing |
| Hollow Prison | 17 | 10 | 4 | 1 | 4 | 5 of 9 | 6 | Automated tests passed | nothing |
| Reflection | 18 | 10 | 4 | 1 | 4 | 3 of 9 | 6 | Automated tests passed | nothing |
| Uncreation | 19 | 10 | 4 | 1 | 4 | 3 of 9 | 6 | Automated tests passed | nothing |
| Convergence | 20 | 10 | 4 | 1 | 5 | 3 of 12 | 12 | Automated tests passed | an objective |

## Candidate rows (`--older-dungeon-loot`, off by default)

These rows roll only on a server started with the flag, so they are not counted above.

| Dungeon | Candidate rows | Of them forge plans |
|---|---|---|
| Wolf Den | 4 | 1 |
| Goblin Warren | 1 | 1 |
| Orc Stronghold | 1 | 1 |
| Renegade Keep | 1 | 1 |
| Demon Pit | 1 | 1 |
| The Overgrown Crypt | 1 | 1 |
| Riftbloom Hollow | 1 | 1 |

## Dungeons by danger

| Danger | Dungeons |
|---|---|
| 1 | Forgotten Hamlet |
| 2 | Wolf Den |
| 3 | Goblin Warren, Orc Stronghold |
| 4 | Renegade Keep, Quarantine Sector |
| 5 | Demon Pit |
| 6 | Witchmire |
| 7 | Bunker 17 |
| 8 | Titan's Breach, The Dread Court, The Prime Foundry, Crimson Monastery |
| 9 | The Overgrown Crypt, Rimefather's Hall, The Broken Vow, The Everspring, The Last Noon, The Hollow Fields |
| 10 | The Abyssal Gate, Halls of Cinder, The Hollow Throne, Riftbloom Hollow |
| 11 | Primordial Grove |
| 12 | Dead Observatory |
| 13 | Crownless Keep |
| 14 | Deadman's Crossing |
| 15 | Blacksite |
| 16 | Broken Hour |
| 17 | Hollow Prison |
| 18 | Reflection |
| 19 | Uncreation |
| 20 | Convergence |

## Bosses outside dungeons

Every boss row that is not a dungeon's own boss: dungeon elites, region and lair bosses, and the rest (world event and season bosses, which the kernel names in `journeys.rs`, and rows nothing spawns). "Unwarned" lists hard crowd control without a mark and ground hazards with no delay (`report::unwarned`, for dungeon bosses too).

| Boss | Where | Phases | Telegraphed | Unwarned |
|---|---|---|---|---|
| The Mangler | event, season or unspawned | 3 | 0 of 7 | nothing |
| General Rotgut | Ruins of Hollowmere region, realm lair | 3 | 2 of 7 | nothing |
| The Iron Warden | The Dead City region, realm lair | 3 | 3 of 7 | nothing |
| King Grubnak the Gutter Crown | Gloomroot Forest region | 3 | 2 of 7 | nothing |
| Kharza the Sun Tyrant | event, season or unspawned | 3 | 0 of 6 | nothing |
| Old Tuskfrost | Frostfang Reach region | 3 | 4 of 7 | nothing |
| Ur'Khal the Pit Fiend | The Abyssal Gate elite, Halls of Cinder elite | 2 | 2 of 4 | nothing |
| Brimstone Colossus | Halls of Cinder elite, The Hollow Throne elite | 2 | 2 of 4 | nothing |
| Herald of the Void | The Hollow Throne elite | 2 | 2 of 4 | nothing |
| Cinder Matriarch | The Abyssal Gate elite | 2 | 1 of 4 | nothing |
| The Rift Titan | event, season or unspawned | 3 | 4 of 7 | nothing |
| The Dread Sovereign | event, season or unspawned | 3 | 3 of 8 | nothing |
| Golem Prime | event, season or unspawned | 3 | 3 of 7 | nothing |
| Rimefather, the Frost Tyrant | event, season or unspawned | 3 | 4 of 7 | nothing |
| Vaela the Heartrender | event, season or unspawned | 2 | 1 of 4 | nothing |
| The Thornmother | event, season or unspawned | 3 | 3 of 7 | nothing |
| Solgarath the Sun Wyrm | event, season or unspawned | 3 | 2 of 6 | nothing |
| The Hollow Harvester | event, season or unspawned | 4 | 4 of 11 | nothing |
| The Carrier | Quarantine Sector elite | 2 | 2 of 4 | nothing |
| The Stargazer | Dead Observatory elite | 2 | 2 of 5 | nothing |
| The Arbiter | Convergence elite | 2 | 3 of 5 | nothing |
| The Ancient Stag | Primordial Grove elite | 2 | 2 of 4 | nothing |
| The First Beast | a form of The First Beast | 2 | 2 of 3 | nothing |
| The First Beast | a form of The First Beast | 2 | 2 of 5 | nothing |
| The Usurper | Crownless Keep elite | 2 | 2 of 4 | nothing |
| Gharak the Riftborn | Titan's Breach elite | 2 | 3 of 4 | nothing |
| The Herald of Ash | The Dread Court elite | 2 | 2 of 4 | nothing |
| The Overseer | The Prime Foundry elite | 2 | 2 of 4 | nothing |
| Hoarfang, the Old Bear | Rimefather's Hall elite | 2 | 3 of 4 | nothing |
| Caddric, the Oathsworn | The Broken Vow elite | 2 | 3 of 4 | nothing |
| Bramblewarden | The Everspring elite | 2 | 3 of 4 | nothing |
| Ashjaw, the Noon Tyrant | The Last Noon elite | 2 | 3 of 4 | nothing |
| Thresh, the Last Reeve | The Hollow Fields elite | 2 | 3 of 4 | nothing |
| The Hangman | Deadman's Crossing elite | 2 | 4 of 4 | nothing |
| Project Cerberus | Blacksite elite | 2 | 3 of 4 | nothing |
| The Second Hand | Broken Hour elite | 2 | 3 of 4 | nothing |
| The Jailer | Hollow Prison elite | 2 | 3 of 4 | nothing |
| The Doppelganger | Reflection elite | 2 | 2 of 4 | nothing |
| The Oblivion Herald | Uncreation elite | 2 | 2 of 4 | nothing |
| The Constable | Forgotten Hamlet elite | 2 | 2 of 4 | nothing |
| Sister Rot | Witchmire elite | 2 | 2 of 4 | nothing |
| Captain Mercer | Bunker 17 elite | 2 | 1 of 5 | nothing |
| The Head Disciple | Crimson Monastery elite | 2 | 3 of 4 | nothing |
| Gloomfang Packmother | Wolf Den elite | 2 | 3 of 4 | nothing |
| Grubhex the Elder | Goblin Warren elite | 2 | 3 of 4 | nothing |
| Bloodtusk the Champion | Orc Stronghold elite | 2 | 2 of 4 | nothing |
| Lieutenant Varro | Renegade Keep elite | 2 | 3 of 4 | nothing |
| Brimmaw the Pit Warden | Demon Pit elite | 2 | 3 of 4 | nothing |
| The Ossuary Warden | The Overgrown Crypt elite | 2 | 3 of 4 | nothing |
| The Bloomwarden | Riftbloom Hollow elite | 2 | 3 of 4 | nothing |

Dungeon bosses with an unwarned attack or hazard: none.

33 dungeons; 22 meet the phase 8 standard; 0 of 20 danger levels have no dungeon.
