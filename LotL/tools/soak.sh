#!/usr/bin/env bash
# Soak test (PRR-004, NET-004): two local worlds with the live candidate flags, bots on a bad
# network, world hand-overs, a crash drill and a backup-restore drill, sampled every minute.
# Runs anywhere the release binaries are built; touches nothing but OUT. Never point it at live.
#
#   tools/soak.sh HOURS BOTS OUT [BIN_DIR] [PORT]
#   tools/soak.sh 24 150 /tmp/soak target/release 7801
#
# Phases (fractions of HOURS): 0-10% residents only; 10-90% BOTS bots (90 ms rtt, 10 ms jitter,
# 0.5% loss, 30 drops an hour) on world 1 and, every 30 min, 20 bots for 60 s on world 2 with the
# same names (forces hand-overs); 33%: kill -9 every server process, restart, scan; 50%: tar the
# data folder, scan the copy; 90-100%: no bots again. Then tools/soak_report.py writes the verdict.
set -u
HOURS=${1:?hours}; BOTS=${2:?bots}; OUT=${3:?out dir}
ROOT=$(cd "$(dirname "$0")/.." && pwd)
BIN=$(cd "${4:-$ROOT/target/release}" && pwd); PORT=${5:-7801}; P2=$((PORT + 1))
TOTAL=$(python3 -c "print(int(float('$HOURS') * 3600))")
mkdir -p "$OUT/run" "$OUT/samples" && cd "$OUT/run" || exit 2
cp "$ROOT/deploy/server.args" server.args
printf 'Local | Soak 1 | :%s | 150-200 |\nLocal | Soak 2 | :%s | 150-200 |\n' "$PORT" "$P2" > worlds.cfg
log() { echo "$(date -u +%FT%TZ) $*" | tee -a "$OUT/events.log"; }

start_server() {
  nohup "$BIN/server" --port "$PORT" --seats 150 --mature --data "$OUT/data" --worlds worlds.cfg \
    --web "$ROOT/web" --content "$ROOT/content" >> "$OUT/server.out" 2>&1 &
  echo $! > "$OUT/server.pid"; log "server started pid $(cat "$OUT/server.pid")"
}
servers() { pgrep -f "$BIN/server .*--data $OUT/data" ; }
scan() { # $1 = data folder; exit code of --scan-items
  "$BIN/server" --scan-items --data "$1" --content "$ROOT/content" > "$OUT/scan-$2.txt" 2>&1
  local rc=$?; log "scan $2 exit $rc"; echo "$(date +%s)	$2	$rc" >> "$OUT/samples/scans.tsv"
}
sample() {
  local t; t=$(date +%s)
  for p in $(servers); do
    printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$t" "$p" "$(tr '\0' ' ' < /proc/$p/cmdline | grep -o -- '--port [0-9]*\|--child[^ ]* [^ ]*' | head -1)" \
      "$(awk '/VmRSS/{print $2}' /proc/$p/status)" "$(ls /proc/$p/fd 2>/dev/null | wc -l)" "$(ls /proc/$p/task | wc -l)"
  done >> "$OUT/samples/proc.tsv"
  for w in "$PORT" "$P2"; do
    printf '%s\t%s\t%s\n' "$t" "$w" "$(curl -s -m 5 "127.0.0.1:$w/status" | tr -d '\n')" >> "$OUT/samples/status.tsv"
  done
  du -sk "$OUT/data" | awk -v t="$t" '{print t"\t"$1}' >> "$OUT/samples/disk.tsv"
}
bots() { # count host seconds tag [network flags...]
  local n=$1 host=$2 secs=$3 tag=$4; shift 4
  nice -n 10 "$BIN/bots" --host "$host" --count "$n" --seconds "$secs" --threads 2 --json "$OUT/samples/bots-$tag.json" "$@" \
    >> "$OUT/bots-$tag.out" 2>&1 &
  echo $!
}

: > "$OUT/events.log"; log "soak $HOURS h, $BOTS bots, bin $BIN, ports $PORT/$P2"
start_server; sleep 20
T0=$(date +%s); main_bots=""; crashed=""; restored=""; next_hand=$((T0 + 600)); last_scan=$T0
while :; do
  now=$(date +%s); el=$((now - T0)); [ "$el" -ge "$TOTAL" ] && break
  pct=$((el * 100 / TOTAL))
  if [ -z "$main_bots" ] && [ "$pct" -ge 10 ] && [ "$pct" -lt 90 ]; then
    main_bots=$(bots "$BOTS" "127.0.0.1:$PORT" $((TOTAL * 80 / 100)) main --rtt 90 --jitter 10 --loss 0.5 --drops 30)
    log "bots $BOTS started pid $main_bots"
  fi
  if [ "$pct" -ge 10 ] && [ "$pct" -lt 90 ] && [ "$now" -ge "$next_hand" ]; then
    bots 20 "127.0.0.1:$P2" 60 "hand-$now" > /dev/null; log "hand-over wave"; next_hand=$((now + 1800))
  fi
  if [ -z "$crashed" ] && [ "$pct" -ge 33 ]; then
    crashed=1; log "crash drill: kill -9 $(servers | tr '\n' ' ')"; kill -9 $(servers) 2>/dev/null; sleep 3
    scan "$OUT/data" after-crash; start_server; sleep 20
    # The bot tool reconnects after a cut but gives up when the server itself is gone: restart it.
    if [ -n "$main_bots" ]; then
      kill "$main_bots" 2>/dev/null
      main_bots=$(bots "$BOTS" "127.0.0.1:$PORT" $((TOTAL * 90 / 100 - el)) main2 --rtt 90 --jitter 10 --loss 0.5 --drops 30)
      log "bots restarted after the drill pid $main_bots"
    fi
  fi
  if [ -z "$restored" ] && [ "$pct" -ge 50 ]; then
    restored=1; rm -rf "$OUT/restore"; mkdir -p "$OUT/restore"
    tar czf "$OUT/backup.tgz" -C "$OUT" data && tar xzf "$OUT/backup.tgz" -C "$OUT/restore"
    scan "$OUT/restore/data" restore; log "backup $(du -k "$OUT/backup.tgz" | cut -f1) KB"
  fi
  if [ $((now - last_scan)) -ge 3600 ]; then scan "$OUT/data" "hour-$((el / 3600))"; last_scan=$now; fi
  sample; sleep 60
done
log "end: stopping"; [ -n "$main_bots" ] && kill "$main_bots" 2>/dev/null
kill $(servers) 2>/dev/null; sleep 5; scan "$OUT/data" final
python3 "$ROOT/tools/soak_report.py" "$OUT" | tee "$OUT/report.md"
