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

## 2. Potion of Recall: double-click did nothing, and no quick slot took it (client and shared rules)

**Report.** Double-clicking (consuming) a Potion of Recall did nothing, and it could not be put
in the quick slots (C, V, G).

**Cause.** Two separate gaps; the server's effect itself (`UseItem` on a recall potion) worked.
- `crates/client/src/ui.rs`, `quick_move` (the "use" arm, line 1554 before the fix): what a
  double-click or right-click does in the pack listed keys, potions, tokens and elixirs only.
  A Potion of Recall (`item::RECALL`) fell through every arm and the client sent nothing. Food
  and forge plans, whose tooltips also say "Double-click", had the same gap and are fixed with
  it. (The pack hotkeys always sent `ACT_USE` and worked.)
- Quick slots hold a consumable *kind* (0-3: health, mana, Fury, Warding). The Potion of
  Recall had none: `World::move_quick` (`crates/kernel/src/world.rs`) took only `item::POTION`
  items, and the client only offered potions to a quick slot.

**Fix.** The Potion of Recall is quick-slot kind 4 (`item::RECALL_KIND`; `item::consumable(4)`
is the potion, `item::quick_kind_of` says what a quick slot counts an item as). A quick slot
takes it by drag, or by double-click from a loot bag; `UseQuick` on it does what the pack does
(`World::recall_potion`, shared by both): only in Pocket Dim, back to where the character last
died or went home from if that realm or dungeon still stands, one potion used; otherwise kept.
Off a quick slot it comes back as the same potion; saves keep it (`QUICK_KINDS`). The bank and
the Market are unchanged (`consumable_of` does not count it, so it never stacks there). The
client uses it, food and plans on double-click and right-click. Tooltip: "Double-click in
Pocket Dim, or use it from a quick slot". No content, price or drop change.

**Protocol 121.** The quick-slot kind byte in `S_INV` and in saves carries a new value (an
older client would draw it as a health potion), and shared item rules changed, so PROTOCOL is
121: players need the new client. A server rolled back to 120 empties such a quick slot.

**Note on Austin's case.** By design the potion only works in Pocket Dim and only while the
place it leads back to still stands; a dungeon instance that has closed (as one would after a
death in it) cannot be returned to. That is unchanged.

**Tests.** `a_potion_of_recall_sits_in_a_quick_slot` (lw-kernel, `tests/workshop.rs`: onto a
quick slot, stacking, refused kinds, used from it, kept when nowhere to go, outside Pocket Dim,
across a save, back out as the potion) and `ui::tests::a_potion_of_recall_is_used_and_slotted_like_a_consumable`
(lw-client: double-click uses recall, food and potions; bag to quick slot; drawn as itself).
The existing `a_potion_of_recall_leads_back_to_where_you_died_or_left_from` still passes.

## 3. Inventory double-click started a drag (client)

**Report.** The first click of a double-click immediately picked the item up, so using an
item by double-click was unreliable; right-click use/equip worked.

**Cause.** `crates/client/src/ui.rs`, the sidebar's mouse handling: a press on an item slot
set `drag` at once, so the item lifted on the first press, followed the pointer, and a release
a few pixels off over another slot moved it.

**Fix.** `ui::Grab`: a press only records the slot, the point and the time. The item lifts
(becomes a drag) once the pointer moves `DRAG_PIXELS` (5) either way or the button is held
`DRAG_HOLD` (0.25 s); letting go before that is a click. A second press on the same slot within
`DOUBLE_CLICK` (0.35 s) uses or equips it (`quick_move`), as before. Right-click is unchanged.
A quick slot still drinks on the press and drags by the same rule.

**Test.** `ui::tests::a_double_click_uses_and_only_a_move_or_a_hold_drags` (lw-client): jitter
and a same-frame click lift nothing, a second press is a double-click, a slow second press or
another slot is not, a 5-pixel move or a 0.25 s hold starts the drag once.

## What reaches players

- Bug 1 is server only (commit 7b6f5c1 alone is deployable at protocol 120, no client update).
- Bugs 2 and 3 are in the client (and bug 2 in shared rules): protocol 121, new client needed.

## Regression

`cargo test --release --workspace -j 3 --no-fail-fast` on 0a645c8: 495 passed, 0 failed,
54 ignored (log `/home/claude/regress-livefix.log`, machine-local). UI layout is unchanged
(no headless-client screenshot taken).
