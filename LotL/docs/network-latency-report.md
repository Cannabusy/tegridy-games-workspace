# Network latency, jitter, loss and reconnects (S51, 2026-12-15)

Directive (2026-12-15 19:33 UTC): test 30, 90, 150, 200 and 300 ms with jitter, packet loss,
temporary disconnections and reconnections; measure prediction, reconciliation,
interpolation, projectiles, ability responsiveness, inventory and dungeon transitions;
report average, P95, P99 and maximum server tick.

## Setup

- `bots` (crates/bots) now makes the bad network itself: `--rtt`, `--jitter`, `--loss`,
  `--drops` (header of crates/bots/src/main.rs). This machine has no `netem`, so the delay
  sits in the bot, in both directions, in order (TCP). A lost segment is what TCP turns it
  into: that segment and everything behind it waits one retransmission timeout,
  max(200 ms, rtt + 4 x jitter).
- One world on this machine (4 cores, server and bots on the same machine), fresh, seed 42,
  200 bots (fighters, traders, delvers), 60 s measured after the ramp, build `p119/stability`
  (fdbfb36 plus the friends/clans disk fix). Each profile cuts every bot's connection about
  30 times an hour (about 50 cuts in a run); a cut bot reconnects 2 s later.
- Raw lines: `docs/results/network-latency-2026-12-15.jsonl` (one per profile).

## Server tick (the world does not care how far away players are)

| Profile (rtt / jitter / loss) | Mean | P95 | P99 | Max | Missed 33 ms |
|---|---|---|---|---|---|
| none | 6.34 | 8.25 | 10.00 | 16.75 | 0 |
| 30 / 5 / 0.1% | 5.96 | 7.75 | 9.25 | 17.25 | 0 |
| 90 / 10 / 0.5% | 6.07 | 8.00 | 9.75 | 14.25 | 0 |
| 150 / 20 / 1% | 6.14 | 8.00 | 9.25 | 10.75 | 0 |
| 200 / 30 / 2% | 6.40 | 8.50 | 10.00 | 11.75 | 0 |
| 300 / 50 / 3% | 6.89 | 9.00 | 10.25 | 15.50 | 0 |

ms, 0.25 ms buckets. No bot was dropped by the server in any profile, and no reconnect was
turned away (the server lets go of a cut connection's character before the 2 s retry).

## What a player feels (ms unless stated; p50 / p95 / p99 / max)

| Measure | none | 30 ms | 90 ms | 150 ms | 200 ms | 300 ms |
|---|---|---|---|---|---|---|
| Input to server acknowledgement | 29 / 37 / 38 / 51 | 63 / 131 / 166 / 366 | 150 / 235 / 332 / 538 | 257 / 422 / 465 / 690 | 354 / 606 / 712 / 969 | 503 / 989 / 1317 / 1457 |
| Inputs the client replays to reconcile (count) | 0 / 1 / 1 / 1 | 1 / 3 / 4 / 10 | 4 / 6 / 9 / 16 | 7 / 12 / 13 / 20 | 10 / 18 / 21 / 29 | 15 / 29 / 39 / 43 |
| Gap between snapshots (others' interpolation) | 67 / - / 71 / 80 | 67 / - / 74 / 276 | 67 / - / 79 / 280 | 66 / - / 285 / 318 | 64 / - / 386 / 419 | 56 / - / 573 / 617 |
| Ability to mana spent (p50 only meaningful) | 62 | 94 | 168 | 286 | 387 | 558 |
| Pack move to new inventory (p50 / p95) | 29 / 1172* | 63 / 224 | 130 / 1062* | 201 / 918* | 274 / 1248* | 412 / 1473* |
| Portal to inside (p50 / p95) | 67 / 68 | 97 / 102 | 136 / 199 | 233 / 697 | 301 / 4732 | 835 / 5167 |
| Cut to playing again (incl. 2 s wait; p50 / max) | - | 2180 / 2387 | 2357 / 2565 | 2733 / 2977 | 2983 / 3323 | 3458 / 4510 |

\* Tails of the inventory and ability rows are the bots' own doing: a pack move between two
empty slots sends nothing back (the next unrelated inventory change answers it), and an
ability refused for cooldown or mana is answered by the next one that goes off. Their p50
follows the round trip plus one or two ticks, which is what a player feels.

## Reading it

1. **The server holds at every profile**: tick mean 6-7 ms, P99 at most 10.25 ms, max at
   most 17.25 ms, nothing late. Latency, loss and 50 reconnects a minute cost the server
   nothing measurable.
2. **Your own movement and projectiles**: the client predicts with the same `walk_step` on
   the same map, so a round trip shows only as how many inputs it replays at each answer:
   up to 43 at 300 ms with 3% loss, well under the client's 120-input limit (4 s). Your own
   shots are fired on your input and the hostile bullets are drawn for the tick your newest
   input lands, so they move with the same round trip.
3. **Interpolation of everyone else is the first thing to suffer.** Others are drawn about
   0.1 s in the past. Up to 0.5% loss the gap between snapshots stays under 80 ms at P99, so
   that buffer always has two positions. From 1% loss (TCP's retransmission stall) the P99
   gap is 285-573 ms, several times the buffer: about one snapshot in a hundred arrives late
   enough that other players and monsters stop, then jump. Options, none built: a larger
   buffer when loss is seen (adaptive, 0.1 s to 0.3 s), extrapolating a short way, or a
   lossy transport for snapshots (UDP/WebRTC), the real fix for loss over TCP.
4. **Abilities, inventory, chat and trade** answer in one round trip plus a tick or two
   (ability p50 558 ms and pack p50 412 ms at 300 ms).
5. **Dungeon portals at 200-300 ms**: bots that walk by the server's position (no
   prediction) step on and off the portal before the entry is processed, so their P95 is
   seconds. A real client predicts its position and stands still on the portal; its entry
   takes one round trip (p50 301 ms at 200 ms, 835 ms at 300 ms with 3% loss). Not a server
   problem, but worth a look with real players at 300 ms.
6. **Reconnects**: playing again 0.2-1.5 s after the 2 s retry wait (4-5 round trips: socket,
   login, character, welcome). No reconnect was refused as "already online".

## Not measured here

- Prediction mismatches (the client counts them; the bots do not run the client's
  prediction). By design they are zero unless the server and client maps differ.
- Real packet loss on a real network path; production hardware; several worlds at once
  over the network; 1,000 players with latency (this run is 200 on one machine). These
  belong with the 24-hour soak on the VPS, which stays deferred.

## How to rerun

```
cargo build --release -p lw-server -p lw-bots
target/release/server --port 7801 --data /tmp/lr/data --worlds /tmp/lr/worlds.cfg --web web --content content --seed 42 --mature &
sleep 30
for p in "0 0 0 0" "30 5 0.1 30" "90 10 0.5 30" "150 20 1 30" "200 30 2 30" "300 50 3 30"; do set -- $p
  target/release/bots --host 127.0.0.1:7801 --count 200 --seconds 60 --rtt $1 --jitter $2 --loss $3 --drops $4 --json results.jsonl
done
```
