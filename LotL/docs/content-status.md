# Content status

Written by `server --content-report`; do not edit by hand. A test fails when this file and the
content pack disagree. "Lacks" is measured against the phase 8 standard (`shared/src/report.rs`);
"Status" is the dungeon row's `status` in world.json, set by a person on Austin's ladder.

## Dungeons

| Dungeon | Danger | Loot tier | Cast | Minibosses | Boss phases | Telegraphed | Own loot rows | Status | Lacks |
|---|---|---|---|---|---|---|---|---|---|
| Forgotten Hamlet | 1 | 1 | 4 | 1 | 4 | 3 of 9 | 7 | Automated tests passed | nothing |
| Wolf Den | 2 | 2 | 1 | 0 | 3 | 0 of 7 | 0 | Content configured | three enemy kinds, a miniboss, a telegraphed attack, a boss mechanic, an objective, its own loot table, a forge plan, a feat |
| Goblin Warren | 3 | 3 | 1 | 0 | 3 | 0 of 7 | 0 | Content configured | three enemy kinds, a miniboss, a telegraphed attack, a boss mechanic, an objective, its own loot table, a forge plan, a feat |
| Orc Stronghold | 3 | 3 | 1 | 0 | 3 | 0 of 7 | 0 | Content configured | three enemy kinds, a miniboss, a telegraphed attack, a boss mechanic, an objective, its own loot table, a forge plan, a feat |
| Renegade Keep | 4 | 4 | 1 | 0 | 3 | 0 of 8 | 0 | Automated tests passed | three enemy kinds, a miniboss, a telegraphed attack, a boss mechanic, an objective, its own loot table, a forge plan, a feat, a portal source (key only) |
| Quarantine Sector | 4 | 4 | 4 | 1 | 3 | 3 of 8 | 10 | Automated tests passed | nothing |
| Demon Pit | 5 | 5 | 1 | 0 | 3 | 0 of 8 | 0 | Content configured | three enemy kinds, a miniboss, a telegraphed attack, a boss mechanic, an objective, its own loot table, a forge plan, a feat |
| Witchmire | 6 | 5 | 4 | 1 | 4 | 2 of 8 | 7 | Automated tests passed | nothing |
| Bunker 17 | 7 | 6 | 4 | 1 | 4 | 2 of 9 | 6 | Automated tests passed | nothing |
| Titan's Breach | 8 | 6 | 4 | 1 | 4 | 6 of 8 | 7 | Automated tests passed | nothing |
| The Dread Court | 8 | 6 | 4 | 1 | 4 | 5 of 8 | 8 | Automated tests passed | nothing |
| The Prime Foundry | 8 | 6 | 4 | 1 | 4 | 5 of 8 | 7 | Automated tests passed | nothing |
| Crimson Monastery | 8 | 6 | 4 | 1 | 4 | 4 of 9 | 9 | Automated tests passed | nothing |
| The Overgrown Crypt | 9 | 9 | 5 | 0 | 3 | 0 of 7 | 0 | Content configured | a miniboss, a telegraphed attack, a boss mechanic, an objective, its own loot table, a forge plan, a feat |
| Rimefather's Hall | 9 | 7 | 4 | 1 | 4 | 5 of 9 | 6 | Automated tests passed | nothing |
| The Broken Vow | 9 | 7 | 4 | 1 | 4 | 5 of 9 | 6 | Automated tests passed | nothing |
| The Everspring | 9 | 7 | 4 | 1 | 4 | 5 of 9 | 6 | Automated tests passed | nothing |
| The Last Noon | 9 | 7 | 4 | 1 | 4 | 5 of 9 | 6 | Automated tests passed | nothing |
| The Hollow Fields | 9 | 7 | 4 | 1 | 4 | 5 of 9 | 6 | Automated tests passed | nothing |
| The Abyssal Gate | 10 | 10 | 4 | 2 | 3 | 0 of 7 | 0 | Content configured | a telegraphed attack, a boss mechanic, an objective, its own loot table, a forge plan, a feat |
| Halls of Cinder | 10 | 10 | 3 | 2 | 4 | 0 of 9 | 0 | Content configured | a telegraphed attack, a boss mechanic, an objective, its own loot table, a forge plan, a feat |
| The Hollow Throne | 10 | 10 | 5 | 2 | 4 | 0 of 11 | 0 | Content configured | a telegraphed attack, a boss mechanic, an objective, its own loot table, a forge plan |
| Riftbloom Hollow | 10 | 10 | 5 | 0 | 3 | 0 of 7 | 0 | Automated tests passed | a miniboss, a telegraphed attack, a boss mechanic, an objective, its own loot table, a forge plan, a feat |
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

33 dungeons; 22 meet the phase 8 standard; 0 of 20 danger levels have no dungeon.
