#!/usr/bin/env bash
# DEPLOY-004 / PB-02 rollback rehearsal on the private test server, on COPIES only.
#
#   ssh lotl@VPS 'bash -s' < LotL/tools/rollback-rehearsal.sh
#
# Never touches ~/live, ~/backups or ~/rollback (read only); never stops or signals the live
# server. Everything happens in ~/rehearsal/<stamp>/, which is deleted at the end. It prints
# AGGREGATE results only (counts, sizes, pass/fail): the game repository is public and so are
# its Actions logs, so no names, accounts, IP addresses or file contents are printed.
#
# What it checks (Austin 2026-12-17, PB-02):
#  1. Backups: every save backup passes gzip -t and tar listing; ages and sizes.
#  2. Restore into an isolated folder: a fresh snapshot of the live saves and the newest
#     pre-release backup, both unpacked under ~/rehearsal; counts of accounts, characters,
#     dungeon layouts, realm places and layout revision backups match live.
#  3. Item identities: the live build's --scan-items finds no id claimed twice in either copy.
#  4. Binary rollback: each kept rollback build reads the snapshot (its own --scan-items gives
#     the same id count) and the newest one actually starts on the restored pre-release backup
#     on a private port with no residents, answers /status, and is stopped.
#  5. Market rarity guard: the live build's --rollback-check on the snapshot (how many saved
#     Market states a plain-listing build would misread; the release refuses such a rollback).
#  6. Byte preservation: every save file in the restored snapshot is byte-identical to the
#     snapshot taken from live (currency and items are inside those files).
#  7. Update manifest: the served manifest names the live build and every file it lists exists
#     with the listed size.
set -u
pass=0; fail=0
ok() { echo "  PASS $*"; pass=$((pass + 1)); }
bad() { echo "  FAIL $*"; fail=$((fail + 1)); }
LIVE=~/live
R=~/rehearsal/$(date -u +%Y%m%dT%H%M%SZ)
mkdir -p "$R"
trap 'rm -rf "$R"; [ -n "${spid:-}" ] && kill "$spid" 2>/dev/null' EXIT
live_build=$(cut -c1-7 "$LIVE/VERSION" 2>/dev/null)
echo "== Rollback rehearsal $(date -u +%Y-%m-%dT%H:%MZ), live build $live_build (copies only; live untouched)"

counts() { # accounts, characters files, layouts, places, layout backups under a data folder
  local d=$1
  printf '%s %s %s %s %s' \
    "$( [ -f "$d/users.tsv" ] && grep -vc '^#' "$d/users.tsv" || echo 0)" \
    "$(find "$d/characters" -maxdepth 1 -name '*.tsv' 2>/dev/null | wc -l)" \
    "$(find "$d/layouts" -maxdepth 1 -name '*.json' 2>/dev/null | wc -l)" \
    "$(find "$d/places" -maxdepth 1 -name '*.json' 2>/dev/null | wc -l)" \
    "$(find "$d/layouts/backup" "$d/places/backup" -name '*.json' 2>/dev/null | wc -l)"
}

echo
echo "== 1. Backups"
n=0
for f in $(ls -1t ~/backups/*.tgz 2>/dev/null); do
  n=$((n + 1))
  age=$(( ($(date +%s) - $(stat -c %Y "$f")) / 3600 ))
  size=$(du -m "$f" | cut -f1)
  kind=$(basename "$f" | sed -E 's/^(pre-release|data).*/\1/')
  if gzip -t "$f" 2>/dev/null && tar -tzf "$f" >/dev/null 2>&1; then ok "backup $n ($kind, ${age} h old, ${size} MB) is intact"; else bad "backup $n ($kind, ${age} h old) is damaged"; fi
done
[ "$n" -gt 0 ] || bad "no save backups found"
newest_daily=$(ls -1t ~/backups/data-*.tgz 2>/dev/null | head -1)
[ -n "$newest_daily" ] && { a=$(( ($(date +%s) - $(stat -c %Y "$newest_daily")) / 3600 )); [ "$a" -le 26 ] && ok "daily backup ran in the last 26 h (${a} h ago)" || bad "newest daily backup is ${a} h old"; } || bad "no daily backup"

echo
echo "== 2. Restore into an isolated folder"
tar --warning=no-file-changed -czf "$R/snapshot.tgz" -C "$LIVE" data 2>/dev/null || [ $? -eq 1 ]
mkdir -p "$R/now" "$R/pre" && tar -xzf "$R/snapshot.tgz" -C "$R/now" && ok "live saves snapshotted and restored into the rehearsal folder" || bad "snapshot restore failed"
read -r la lc ll lp lb <<<"$(counts "$LIVE/data")"
read -r na nc nl np nb <<<"$(counts "$R/now/data")"
echo "  live: $la accounts, $lc character files, $ll dungeon layouts, $lp realm places, $lb layout revisions"
[ "$la $lc $ll $lp" = "$na $nc $nl $np" ] && ok "restored copy has the same accounts, characters, dungeon layouts and realm places" || bad "restored copy differs: $na accounts, $nc characters, $nl layouts, $np places"
pre=$(ls -1t ~/backups/pre-release-*.tgz 2>/dev/null | head -1)
pre_build=$(basename "${pre:-none}" .tgz | sed -E 's/.*-([0-9a-f]{7})[0-9a-f]*$/\1/')
if [ -n "$pre" ] && tar -xzf "$pre" -C "$R/pre"; then
  read -r pa pc pl pp pb <<<"$(counts "$R/pre/data")"
  ok "newest pre-release backup (taken before replacing $pre_build) restored: $pa accounts, $pc characters, $pl layouts, $pp places"
else
  bad "no pre-release backup could be restored"
fi

echo
echo "== 3. Item identities (live build $live_build)"
for c in now pre; do
  [ -d "$R/$c/data" ] || continue
  out=$(cd "$LIVE" && ./server --scan-items --data "$R/$c/data" --users "$R/$c/data/users.tsv" 2>&1 | tail -1)
  [[ "$out" == "0 claimed more than once" ]] && ok "$c copy: no item id claimed twice" || bad "$c copy: $out"
done
ids_now=$(cd "$LIVE" && ./server --scan-items --data "$R/now/data" --users "$R/now/data/users.tsv" 2>/dev/null | head -1 | cut -d' ' -f1)
echo "  live build counts $ids_now item ids in the snapshot"

echo
echo "== 4. Binary rollback"
newest_rb=
for d in $(ls -1dt ~/rollback/*/ 2>/dev/null); do
  b=$(cut -c1-7 "$d/VERSION" 2>/dev/null); [ -n "$b" ] || b=$(basename "$d" | cut -c1-7)
  [ -z "$newest_rb" ] && newest_rb=$d
  # Feature test by running it: short flags are compiled into number compares, so grep can't
  # see them. --port 7777 is the live server's, so a build without --scan-items fails to bind
  # and exits instead of starting a world.
  out=$(cd "$d" && timeout 120 ./server --scan-items --port 7777 --data "$R/now/data" --users "$R/now/data/users.tsv" 2>&1)
  if [[ "$out" == *"claimed more than once"* ]]; then
    got=$(printf '%s\n' "$out" | head -1 | cut -d' ' -f1)
    [ "$got" = "$ids_now" ] && ok "rollback build $b reads the live saves: same $got item ids" || bad "rollback build $b reads $got item ids, live build $ids_now"
  else
    echo "  rollback build $b predates --scan-items (not checked offline)"
  fi
done
[ -n "$newest_rb" ] || bad "no rollback builds kept"
if [ -n "$newest_rb" ] && [ -d "$R/pre/data" ]; then
  port=$(( 27000 + RANDOM % 2000 ))
  printf 'Rehearsal | Rehearsal | :%s | 0-0 |\n' "$port" > "$R/worlds.cfg"
  ( cd "$newest_rb" && exec ./server --port "$port" --seats 0-0 --data "$R/pre/data" --users "$R/pre/data/users.tsv" --worlds "$R/worlds.cfg" --content content --web web >"$R/server.out" 2>&1 ) &
  spid=$!
  up=
  for _ in $(seq 1 60); do curl -sf -m 2 "http://127.0.0.1:$port/status" >/dev/null && { up=1; break; }; sleep 1; done
  rb=$(cut -c1-7 "$newest_rb/VERSION" 2>/dev/null)
  [ -n "$up" ] && ok "rollback build $rb started on the restored pre-release backup and answered /status (private port, no residents)" || bad "rollback build $rb did not start on the restored backup"
  kill "$spid" 2>/dev/null; sleep 2; kill -9 "$spid" 2>/dev/null; spid=
  out=$(cd "$LIVE" && ./server --scan-items --data "$R/pre/data" --users "$R/pre/data/users.tsv" 2>&1 | tail -1)
  [[ "$out" == "0 claimed more than once" ]] && ok "after the rollback build ran, still no item id claimed twice" || bad "after the rollback run: $out"
fi

echo
echo "== 5. Market rarity rollback guard"
if grep -qa -- '--rollback-check' "$LIVE/server"; then
  out=$(cd "$LIVE" && ./server --rollback-check --data "$R/now/data" --users "$R/now/data/users.tsv" 2>&1 | tail -1)
  echo "  $out"
  echo "  (more than 0 means the release workflow would refuse a rollback to a plain-listing build, protocol 126 or older, as designed)"
  ok "rollback guard ran on the snapshot"
else
  bad "live build has no --rollback-check"
fi

echo
echo "== 6. Byte preservation through backup and restore"
diffs=$( (cd "$LIVE/data" && find . -name '*.tsv' -path './characters/*' -newer "$R/snapshot.tgz" | wc -l) )
same=0; differ=0
for f in $(cd "$R/now/data" && find . -path './characters/*' -name '*.tsv'); do
  cmp -s "$R/now/data/$f" <(tar -xzOf "$R/snapshot.tgz" "data/${f#./}" 2>/dev/null) && same=$((same + 1)) || differ=$((differ + 1))
done
[ "$differ" -eq 0 ] && ok "all $same character save files restored byte for byte (gold and items included)" || bad "$differ of $((same + differ)) save files changed in restore"
echo "  ($diffs live save files were written again after the snapshot, as the running server saves every 20 s)"

echo
echo "== 7. Update manifest"
M=/srv/lotl-updates/test
if [ -f "$M/manifest.json" ]; then
  grep -q "$live_build" "$M/manifest.json" && ok "manifest names the live build $live_build" || bad "manifest does not name $live_build"
  missing=0; wrong=0; total=0
  while read -r hash size; do
    total=$((total + 1))
    f="$M/files/$hash"
    [ -f "$f" ] || { missing=$((missing + 1)); continue; }
    [ "$(stat -c %s "$f")" = "$size" ] || wrong=$((wrong + 1))
  done < <(tr -d ' \n\t' < "$M/body.json" 2>/dev/null | sed -E 's/.*"files":\[//; s/\],"launcher".*//' | grep -oE '"sha256":"[0-9a-f]+","size":[0-9]+' | sed -E 's/"sha256":"([0-9a-f]+)","size":([0-9]+)/\1 \2/')
  if [ "$total" -gt 0 ]; then
    [ "$missing$wrong" = "00" ] && ok "all $total files the manifest lists are present with the listed size" || bad "$missing missing and $wrong wrong-size of $total manifest files"
  else
    echo "  manifest file list not parsed (format differs); manifest build name checked only"
  fi
else
  bad "no manifest at the updates folder"
fi

echo
echo "== Result: $pass passed, $fail failed. Rehearsal folder removed; live server, saves, backups and rollback builds untouched."
[ "$fail" -eq 0 ]
