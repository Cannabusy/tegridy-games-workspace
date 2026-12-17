#!/bin/bash
# Editor recovery check (Austin 2026-12-17 18:00 §7): a throwaway server in its own folder, never
# the live one. A headless admin edits Wolf Den, undoes, saves twice; a realm place goes in by
# import; the server is killed (kill -9) and restarted; a saved layout is corrupted and the
# server must skip it and keep the rest; revert puts the last good save back; export and import
# round-trip. With ROLLBACK_SERVER=<path to an older server binary> (and ROLLBACK_CONTENT=<its
# content folder>, since an older build cannot read newer content) the same folder is also
# loaded by that build (rollback compatibility).
#
#   tools/editor-recovery.sh [work dir]      (from LotL/, after cargo build --release)
# Prints PASS/FAIL per check and exits non-zero if any failed. Needs a place file:
# PLACE_FILE (default: tools/fixtures/gas-station.json).
set -u
cd "$(dirname "$0")/.."
W=${1:-/tmp/editor-recovery}
PORT=${PORT:-7811}
PLACE_FILE=${PLACE_FILE:-tools/fixtures/gas-station.json}
# Realm arrivals land on this tile: with seed 77 it is the Forgotten Hamlet's Overgrown portal, so
# every headless run enters the same dungeon (a random glade arrival sometimes lands beside a
# different portal and the edits would go to another dungeon). LANDING= (empty) for the keyed
# Wolf Den instead; the checks follow whichever dungeon was edited.
LANDING=${LANDING-349,186}
rm -rf "$W"; mkdir -p "$W/data" "$W/bundle/places"
A="$W/data"          # the accounts folder: layouts/ and places/ live here
echo edadmin > "$A/admins.txt"
fails=0; n_start=0
check() { if eval "$2"; then echo "PASS  $1"; else echo "FAIL  $1"; fails=$((fails+1)); fi; }
start() { # start [binary [content]]; its output goes to server-<n>.log ($SL)
  n_start=$((n_start+1)); SL="$W/server-$n_start.log"
  env LOTL_KEY=wolf-den ${LANDING:+LOTL_LANDING=$LANDING} ${1:-target/release/server} --child --port $PORT --seats 20-20 --seed 77 \
    --users "$A/users.tsv" --data "$A" --worlds worlds.cfg --content "${2:-content}" > "$SL" 2>&1 &
  SP=$!
  for _ in $(seq 1 60); do curl -sf "http://127.0.0.1:$PORT/status" >/dev/null && break; sleep 1; done
  for _ in $(seq 1 120); do grep -q 'loaded .* characters' "$SL" && break; sleep 1; done # world built, layouts read (~40 s)
}
client() { # client <step> <admin-do list>
  timeout 240 target/release/lotl --headless --server 127.0.0.1:$PORT --user edadmin --pass secret1 \
    --class 1 --dungeon --say /admin --admin-do "$2" --frames 1800 --content content > "$W/client-$1.log" 2>&1
}

# 1. Edit, undo, edit, save; edit, save again (a backup of the first save).
start
client 1 'dungeon;27:0:tile wall corner 5 5 1 1;28:4294967295:;27:0:tile wall corner 6 5 1 1;29:0:;27:0:tile wall corner 7 5 1 1;29:0:'
kill -9 $SP; wait $SP 2>/dev/null
check "the headless admin reached the dungeon" "grep -q 'dungeon true' '$W/client-1.log'"
# The autopilot takes the nearest portal: usually the keyed Wolf Den, sometimes an Overgrown
# dungeon beside the arrival. Whichever it edited is the one the rest checks.
layout=$(ls "$A"/layouts/*.json 2>/dev/null | head -1); ID=$(basename "${layout:-none.json}" .json)
echo "      (edited dungeon: $ID)"
check "a saved dungeon layout is on disk" "[ -s '$layout' ]"
check "the second save left a backup of the first" "ls '$A/layouts/backup/' 2>/dev/null | grep -q '^$ID\.'"
check "undo took the first wall out of the saved layout (and the admin log has it)" "grep -q 'op 28' '$A/admin.log' && ! grep -q '\"x\": 5,' '$layout'"
cp "$layout" "$W/good-layout.json"

# 2. A realm place by import (offline), then a restart after the kill -9.
cp "$PLACE_FILE" "$W/bundle/places/"
target/release/server --layouts-import "$W/bundle" --data "$A" --content content > "$W/import.log" 2>&1
start
check "after kill -9 the restart loads the dungeon layout" "grep -q 'live dungeon layouts: 1 ($ID)' '$SL'"
check "the imported realm place loads" "grep -q 'live realm places: 1 (gas-station)' '$SL'"
kill $SP; wait $SP 2>/dev/null

# 3. A corrupted save: skipped, named, the server still runs and keeps the place.
printf '{"dungeon": "%s", "edits": [broken' "$ID" > "$layout"
start
check "a corrupt layout is skipped and named" "grep -q 'skipped layout' '$SL'"
check "the server still runs with the corrupt file" "kill -0 $SP 2>/dev/null"
check "the place still loads beside it" "grep -q 'live realm places: 1 (gas-station)' '$SL'"
# 4. Revert (Admin > Layout > Revert, arg 1) puts the newest backup back (the first save).
# The revert must land in the same dungeon (the arrival is random, and a portal underfoot is
# taken before the key): up to five tries; a wrong dungeon has no saves here, so nothing changes.
for try in 1 2 3 4 5; do
  client 4 'dungeon;30:1:'
  python3 -c 'import json,sys; json.load(open(sys.argv[1]))' "$layout" 2>/dev/null && break
done
kill $SP; wait $SP 2>/dev/null
check "revert replaced the corrupt file with a readable save" "python3 -c 'import json,sys; json.load(open(sys.argv[1]))' '$layout'"
check "the readable save is the one before the last (wall 6,5 without 7,5)" "grep -q '\"x\": 6,' '$layout' && ! grep -q '\"x\": 7,' '$layout'"
start
check "the reverted layout loads again" "grep -q 'live dungeon layouts: 1 ($ID)' '$SL'"
kill $SP; wait $SP 2>/dev/null

# 5. Export, then import into an empty folder: the same files.
target/release/server --layouts-export "$W/export" --data "$A" --content content > "$W/export.log" 2>&1
mkdir -p "$W/fresh"
target/release/server --layouts-import "$W/export" --data "$W/fresh" --content content > "$W/import2.log" 2>&1
check "export and import round-trip the layout" "cmp -s '$layout' '$W/fresh/layouts/$ID.json'"
check "export and import round-trip the place" "cmp -s '$A/places/gas-station.json' '$W/fresh/places/gas-station.json'"

# 6. Rollback: an older build reads the same folder.
if [ -n "${ROLLBACK_SERVER:-}" ]; then
  start "$ROLLBACK_SERVER" "${ROLLBACK_CONTENT:-content}"
  check "the rollback build loads the layout" "grep -q 'live dungeon layouts: 1 ($ID)' '$SL'"
  check "the rollback build loads the place" "grep -q 'live realm places: 1 (gas-station)' '$SL'"
  kill $SP; wait $SP 2>/dev/null
fi
echo "editor recovery: $fails failed (work folder $W)"
exit $fails
