# Firearm names: applied register (2026-12-15)

Austin's "Firearm Naming and Equipment Identity Decisions" (2026-12-15) approved original
firearm display names. Applied in S33. Only the names a player sees changed: item ids, text
keys (`items.json` `key`, kept through `item::KEPT_KEY_NAMES`), artwork, statistics, shots and
saved items are unchanged, so every save keeps working. Austin's adjustments to the proposal:
Karabiner 98k is Infantry Rifle, Desert Eagle Mark XIX is Hand Cannon Mk II, Martini-Henry
keeps its historical name, .357 Magnum is Magnum Revolver. These are naming choices, not
verified trademark clearances.

Where the names live: `content/items.json` `name`, `crates/shared/src/item.rs` (the tier name
tables and `WEAPON_VARIANTS`), `content/world.json` weapon variants (by name), and the shot
names in `content/shots.json` that carried a product name (FAMAS, SCAR, HK417, AWP and AP-9
rounds are now Clarion, Strike, Marksman, Longshot and Machine pistol rounds; shot ids kept).

## Renamed (21)

| Def | Key (unchanged) | Tier | Old name | New name |
|---:|---|---:|---|---|
| 147 | pistol-357-magnum | 5 | .357 Magnum | Magnum Revolver |
| 131218 | pistol-ap-9 | 4 | AP-9 | Machine Pistol |
| 146 | pistol-colt-m1911 | 4 | Colt M1911 | Service Pistol |
| 148 | pistol-desert-eagle | 6 | Desert Eagle | Hand Cannon |
| 196756 | pistol-desert-eagle-mark-xix | 6 | Desert Eagle Mark XIX | Hand Cannon Mk II |
| 4244 | pistol-fn-five-seven | 8 | FN Five-seveN | Needle Pistol |
| 2196 | pistol-glock-17 | 7 | Glock 17 | Polymer Pistol |
| 145 | pistol-luger-p08 | 3 | Luger P08 | Toggle Pistol |
| 144 | pistol-mauser-c96 | 2 | Mauser C96 | Broomhandle Pistol |
| 143 | pistol-smith-wesson-model-3 | 1 | Smith & Wesson Model 3 | Top-Break Revolver |
| 19 | rifle-ak-47 | 2 | AK-47 | Steppe Rifle |
| 327703 | rifle-awp | 6 | AWP | Longshot |
| 23 | rifle-barrett-m82 | 6 | Barrett M82 | Anti-Materiel Rifle |
| 131092 | rifle-famas | 3 | FAMAS | Clarion Rifle |
| 22 | rifle-fn-f2000 | 5 | FN F2000 | Bullpup Rifle |
| 262166 | rifle-hk417 | 5 | HK417 | Marksman Rifle |
| 20 | rifle-imi-galil | 3 | IMI Galil | Desert Rifle |
| 65554 | rifle-karabiner-98k | 1 | Karabiner 98k | Infantry Rifle |
| 21 | rifle-m4a1-carbine | 4 | M4A1 Carbine | Service Carbine |
| 196629 | rifle-scar-l | 4 | SCAR-L | Strike Rifle |
| 18 | rifle-winchester-1873 | 1 | Winchester 1873 | Frontier Repeater |

## Kept

| Name | Why |
|---|---|
| Martini-Henry | Historical identity (Austin's call) |
| Flintlock Pistol, Flare Gun, Blunderbuss, Coach Gun, Trench Gun, Pump/Riot/Combat/Auto Shotgun, Slug Cannon | Generic descriptions |
| Gauss Rifle, Coilgun, Pulse Rifle, Plasma Pistol, Pulse Scattergun, Scattercoil, Rift Lance, Rift Revolver, Rift Breaker | Invented or generic |

Tested: `persist` (every design survives a save, the bank, the forge and the Market) and the
item key uniqueness test pass with the old keys.
