#!/usr/bin/env bash
# Automated gameplay QA (PRR-003): one isolated local server, the QA bot profiles against it,
# then an item scan of what it saved and a look for panics in its log. Touches nothing but OUT.
# Never point the bots at the live server.
#
#   tools/qa-agents.sh OUT [BOTS] [SECONDS] [PORT] [PROFILE] [extra bots flags...]
#   tools/qa-agents.sh /tmp/qa 40 600 7957 mix
#
# Runs with deploy/server.args (the live switches); QA_DEFAULT_RULES=1 runs the default rules.
# Writes OUT/report.md and OUT/report.json (the bots' report), OUT/server.out, OUT/scan.txt.
# Exit 0 only if the bots' verdict passed, the scan passed and the server never panicked.
set -u
OUT=${1:?out dir}; BOTS=${2:-40}; SECS=${3:-600}; PORT=${4:-7957}; PROFILE=${5:-mix}
shift $(( $# < 5 ? $# : 5 ))
ROOT=$(cd "$(dirname "$0")/.." && pwd); BIN="$ROOT/target/release"
# Our own server only: a port something already answers on is someone else's (or live).
if curl -s -m 2 "127.0.0.1:$PORT/status" > /dev/null || ss -ltn 2>/dev/null | grep -q ":$PORT "; then
  echo "port $PORT is in use: pick a free one (this tool starts its own server)"; exit 2
fi
mkdir -p "$OUT/run" && cd "$OUT/run" || exit 2
printf 'Local | QA | :%s | 150-200 |\n' "$PORT" > worlds.cfg
# The live server's economy switches (as the soak does), unless QA_DEFAULT_RULES=1.
[ "${QA_DEFAULT_RULES:-0}" = 1 ] || cp "$ROOT/deploy/server.args" server.args
nice -n 10 "$BIN/server" --port "$PORT" --seats 150 --data "$OUT/data" --worlds worlds.cfg \
  --web "$ROOT/web" --content "$ROOT/content" > "$OUT/server.out" 2>&1 &
SERVER=$!
for _ in $(seq 60); do curl -s -m 2 "127.0.0.1:$PORT/status" > /dev/null && break; sleep 1; done
kill -0 "$SERVER" 2>/dev/null || { echo "the server did not start (see $OUT/server.out)"; exit 2; }
nice -n 10 "$BIN/bots" --host "127.0.0.1:$PORT" --count "$BOTS" --seconds "$SECS" --ramp 5 --threads 2 \
  --profile "$PROFILE" --report "$OUT/report" --json "$OUT/bots.json" "$@" > "$OUT/bots.out" 2>&1
BOTS_RC=$?
kill "$SERVER"; wait "$SERVER" 2>/dev/null
"$BIN/server" --scan-items --data "$OUT/data" --content "$ROOT/content" > "$OUT/scan.txt" 2>&1
SCAN_RC=$?
PANICS=$(grep -c "panicked" "$OUT/server.out")
echo "bots exit $BOTS_RC (1: a budget or a QA check failed), item scan exit $SCAN_RC, server panics $PANICS"
tail -n 30 "$OUT/bots.out"
[ "$SCAN_RC" -eq 0 ] && [ "$PANICS" -eq 0 ] && exit "$BOTS_RC"
exit 1
