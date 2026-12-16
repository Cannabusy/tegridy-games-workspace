# STAB-012: what the client sends and what the server trusts (2026-12-16, stream A)

P121 §3: client prediction must never authorize damage, movement exploits, or item or currency
creation. This is the written audit the register asked for. It reads every message a client can
send (`crates/server/src/net.rs`, the `match` on the message byte) through to where it takes
effect. References are to symbols, because line numbers move.

**Summary.** The client sends intents only: keys held, an aim angle, a cursor distance, and
requests by slot number. It never sends a position, a hit, a damage figure, an amount of gold, an
item, a rarity or a reward. Every request becomes an ordinary kernel `Command` (`game.rs` `act`,
`trade`), so the kernel's own checks apply to players exactly as to residents. Gold and items
move only through the ledger, which `World::audit` checks, and gear through instance ids, which
`World::check_instances` checks. No path was found where the client's own prediction decides an
outcome. There are two findings, neither a client-authority hole (see the end).

## Messages

| Message | What the client sends | What the server checks, and where | Verdict |
|---|---|---|---|
| `C_LOGIN` | user, key, mode | Sign-in thread (`users.rs`); `MAX_LOGINS` per connection; build check (`ACC_VERSION`) | Server decides |
| `C_PLAY` | mode, class, name | `game.rs` `join`: class `< CLASS_COUNT` and in play, a free slot, the name is the account's own, one character of each class; login refused when the tick p99 is over budget | Server decides |
| `C_DELETE` | class, name | Only the account's own character | Server decides |
| `C_INPUT` (9 bytes) | move angle or none, aim angle, fire, ability, reach (quarter tiles) | `Pilot`: one input applied per tick, a time credit so faster-than-real-time senders gain at most 1% speed, 6 queued at most; at most 4 inputs per tick per connection (`INPUTS_PER_TICK`), flood kick at 300 a second. The kernel moves the character with its own speed and collision (shared `move_step`). It fires at the equipment's rate (`fire_cd`), and casts only when the cooldown, mana and `status::can_cast` allow. Reach is capped by the ability's own `reach` (`class::ability_origin`) and blink by `a.blink` | Server decides. The client never sends a position |
| `C_ACTION` (5 bytes) | kind, two slot or index bytes, a count | `act` maps each kind to a kernel command. The kernel checks:<ul><li>slot ranges, and that the item is wearable for the class (`move_item`);</li><li>the bag is the player's own or public and within 2 tiles (`bag_under`);</li><li>coins never go onto the ground;</li><li>town-only commands are made in town;</li><li>split amounts come from a fixed table (`SPLIT_AMOUNTS`)</li></ul> | Server decides. `hostile_commands_never_crash_or_mint` fires 60k garbage commands |
| `C_TRADE` | op, code, slot, count, price | `trade` makes kernel commands (`Offer`, `Collect`, `AbortOffer`, `Vault`, `ShopBuy`, ...), handled only in town (and the bank only at a chest). The Offer handler escrows a pack item that matches the listing code; a client's code can't conjure an item. Prices are checked against the technical `MAX_PRICE` (checked arithmetic). `TR_BUY_GOLD` is refused unless `--free-gold` | Server decides. Tests: `duplicated_and_malformed_market_requests_take_nothing`, Market tests in economic_integrity.rs |
| Barter (`TR_P_ASK`, `BarterOffer`, `BarterAccept`) | target id, pack slot, offer revision | `barter_check`: both online, alive, in Pocket Dim, within reach, neither busy. Accept carries the offer revision the player saw; a substitute in the same tick hands over nothing (`a_barter_never_hands_over_a_substitute`) | Server decides |
| `C_CHAT` | text | One line per `CHAT_GAP_SECS`; mutes; whispers and clan by server lists | No game effect |
| `C_ADMIN`, `C_DEV` | request | The kernel thread checks the account is an admin before anything (`game.rs` admin and dev paths). A dev-only sign-in cannot play | Server decides |
| `C_REPORT` | text and a screenshot | One a minute per connection, and limited per account and world | No game effect |

## Things the client predicts, and why each is safe

- **Its own movement**: the client runs the same shared step to draw without lag. The server's
  position is the one that counts; the client replays its unacknowledged inputs on top of the
  server's (the `Pilot` queue order makes that agree). A client that predicts a different
  position only draws itself in the wrong place.
- **Its own shots**: the client draws them from the character's fire state (shots are never
  sent). Hits on monsters are found by the kernel's volley step (`seg_hit`) and damage by
  `status::damage_taken`. A client that draws extra shots does no damage with them.
- **Costs, prices and requirements on screens** (stations, Market quotes, the Shop): these are
  shown to the player, then sent as requests, and the server checks them again (for example
  `workshop::upgrade_cost`, `Command::Quote`, `town::shop_cost`). A wrong number on screen is a UI defect, not
  a grant.
- **Rewards** (missions, the battle pass, the calendar, loot): rolled and credited only in the
  kernel, through `mint_gold` and the ledger. The client sends at most a claim request by
  index (`Command::Journey`). The server checks the player is a visitor, alive and in town, at
  the board, and that the mission is ready and not yet claimed (`journey_command`).

## Findings

1. **No client-authority gap found.** Each message above ends in a server-side check, or carries
   nothing the game acts on.
2. **Engine rule, not authority.** `graveyard::bury` (a permadeath) and its trim run on the kernel
   thread and touch the disk (`game.rs`, the `fallen` loop). This breaks ENGINE-RULES "Never
   wait", though rarely: one append per permadeath. It should move to the side-disk thread
   (`sidedisk.rs`). **Fixed in the same batch:** `sidedisk::Job::Bury`, sent by
   `Social::bury`.
3. **Not covered here.** Network-level abuse (spoofing, replay of whole sessions) belongs to TLS
   and session keys (NET-002). Within a session, a replayed `C_ACTION` or `C_TRADE` is just the
   same request again, and each is idempotent or checked against state. Examples: a doubled
   pickup moves one copy (`bag_persistence.rs`); a doubled collect pays once
   (`a_crash_at_any_tick_restores_a_whole_economy`).
