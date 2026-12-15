# Live bug fixes, 2026-12-15 (S54)

Three bugs Austin hit on the private test server (build d2eb167 / 387c659, protocol 120).
Branch `p119/livefix`. Each has a regression test that failed before its fix.

## 1. Enemies invisible in dungeons (server)

**Report.** Inside Wolf Den and Rimefather's Hall the map, decorations, the way-out portal, his
own character, his pet and enemy bullets drew, but no enemy. He died there (a permadeath
character) to enemies he never saw. Entered from a realm portal and from Pocket Dim alike.

**Cause.** `crates/server/src/frame.rs`, `cell_of_packed`: the snapshot builder files each
entity row in an interest cell worked out from its *packed record*, whose position is the
16-bit wire position (`wire16`, 1/16 tile, wraps every 4,096 tiles). At 150-200 seats the map
is about 6,000-7,000 tiles across (`TILES_PER_ROOT_SEAT` 160; the dungeon strip starts at
`strip_x` ~5,900), so every dungeon pocket, and the eastern parts of realms 3 and 4, lie past
the wrap. Their rows were filed in the cell of the wrapped position, about 4,096 tiles west of
where they stand, so `assemble` never sent them to the player beside them (and the "rows nobody
can be sent are dropped" pass threw them away). Volleys are filed from the full kernel position
(`cell_of`), which is why the bullets still came. The client was not at fault: it draws every
entity it is sent and reads positions nearest its own (`near16`), which is right.

**Fix.** `pack` keeps three high bits each of x and y beside the wire position (bits 56-61 of
the record, which never go on the wire), `cell_of_packed` uses them, and a leaving record keeps
them. Rows are now filed where the entity really is, for maps up to 32,768 tiles. Server only:
no wire or save change, no protocol bump, no client update needed.

**Were the deaths real?** Yes. The enemies existed in the server's world, aimed and fired at
him (the bullets he saw are the server's hostile volleys, sent from the enemies' true
positions), and damage is applied by the kernel on the server. Only the enemies' own records
failed to reach his client.

**Test.** `frame::tests::enemies_in_a_dungeon_are_sent` (lw-server): a 150-seat world; a
visitor enters Wolf Den from a realm portal and from Pocket Dim and stands by its first pack;
every live enemy within 8 tiles must be in the snapshot (before the fix: 0 of 4). Also an enemy
in realm 3 past tile 4,096.
