# Firearm names: replacement register (2026-12-15)

Austin's directive "Protocol 107 Stability Review", §5: prepare original names for firearms
that carry real-world product names. **Nothing here is applied.** Only the names a player sees
would change: item ids, text keys (`items.json` `key`) and saved items stay exactly as they are,
so every save keeps working. Austin named two candidates (Longshot, Hand Cannon); the rest are
Claude's first suggestions for him to accept, change or strike.

Where the names live: `content/items.json` `name`, `crates/shared/src/item.rs` (the tier name
tables at lines 669-672 and `WEAPON_VARIANTS` at 1109), and the docs that list them.

## Product or maker names (proposed for replacement)

| Id | Key (stays) | Tier | Name today | Proposed | Why |
|---:|---|---:|---|---|---|
| 327703 | rifle-awp | 6 | AWP | **Longshot** (Austin's candidate) | Product name |
| 148 | pistol-desert-eagle | 6 | Desert Eagle | **Hand Cannon** (Austin's candidate) | Product name |
| 196756 | pistol-desert-eagle-mark-xix | 6 | Desert Eagle Mark XIX | Hand Cannon Mark II | Product name; must differ from id 148 |
| 18 | rifle-winchester-1873 | 1 | Winchester 1873 | Frontier Repeater | Maker and model |
| 19 | rifle-ak-47 | 2 | AK-47 | Steppe Rifle | Model designation |
| 20 | rifle-imi-galil | 3 | IMI Galil | Desert Rifle | Maker and model |
| 21 | rifle-m4a1-carbine | 4 | M4A1 Carbine | Service Carbine | Model designation |
| 22 | rifle-fn-f2000 | 5 | FN F2000 | Bullpup Rifle | Maker and model |
| 23 | rifle-barrett-m82 | 6 | Barrett M82 | Anti-Matériel Rifle | Maker and model |
| 65554 | rifle-karabiner-98k | 1 | Karabiner 98k | Bolt Carbine | Model designation |
| 131092 | rifle-famas | 3 | FAMAS | Clarion Rifle | Product name |
| 196629 | rifle-scar-l | 4 | SCAR-L | Strike Rifle | Product name |
| 262166 | rifle-hk417 | 5 | HK417 | Marksman Rifle | Maker and model |
| 143 | pistol-smith-wesson-model-3 | 1 | Smith & Wesson Model 3 | Top-Break Revolver | Maker and model |
| 144 | pistol-mauser-c96 | 2 | Mauser C96 | Broomhandle Pistol | Maker and model |
| 145 | pistol-luger-p08 | 3 | Luger P08 | Toggle Pistol | Maker and model |
| 146 | pistol-colt-m1911 | 4 | Colt M1911 | Service Pistol | Maker and model |
| 2196 | pistol-glock-17 | 7 | Glock 17 | Polymer Pistol | Maker and model |
| 4244 | pistol-fn-five-seven | 8 | FN Five-seveN | Needle Pistol | Maker and model |
| 131218 | pistol-ap-9 | 4 | AP-9 | Machine Pistol | Model designation |

## Generic or historical (proposed to keep; Austin's call)

| Id | Name | Note |
|---:|---|---|
| 17 | Martini-Henry | A 19th-century design named after its designers, not a current product |
| 147 | .357 Magnum | A cartridge name in general use |
| 142, 65678, 440-446, 2494 | Flintlock Pistol, Flare Gun, Blunderbuss, Coach Gun, Trench Gun, Pump/Riot/Combat/Auto Shotgun, Slug Cannon | Generic descriptions |
| 2071, 4119, 6167, 6292, 6590, 4542, 8215, 8340, 8638 | Gauss Rifle, Coilgun, Pulse Rifle, Plasma Pistol, Pulse Scattergun, Scattercoil, Rift Lance, Rift Revolver, Rift Breaker | Invented or generic |

## How it would be applied, once approved

One commit: the `name` fields in items.json, the two name tables in item.rs, and the docs.
Item ids, keys and the wire are untouched, so no protocol bump and no save migration.
The client and tooltips read the names from items.json (`itemdef::use_names`).
