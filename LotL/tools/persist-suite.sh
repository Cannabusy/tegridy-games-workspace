#!/usr/bin/env bash
# PERSIST-009: the persistence and concurrency suite, in one command.
#
#   tools/persist-suite.sh [--quick]
#
# 1. The deterministic scenes (cargo tests): crash at any tick through every transaction type,
#    equipment swaps under concurrent operations / full packs / death / disconnects, repeated
#    crashes during recovery, item identity on every path, permadeath and softcore stops,
#    hand-overs, loot bags, Recall rules, journals, simultaneous boss kills and the
#    integration scenes.
# 2. The real-socket run (skipped with --quick): a local world with 20 residents, 60 bot clients
#    whose connections are cut and come back (--drops), then the server is killed with -9, the
#    saves are scanned for an item id claimed twice, the server restarts on the same saves, and
#    the bots must all get back in. Bots and server share this machine, so the tick numbers
#    are a smoke check, not a capacity claim.
#
# Exit 0 only if every part passed. Uses a fresh temporary data folder; touches no other saves.
set -euo pipefail
cd "$(dirname "$0")/.."

quick=0
[ "${1:-}" = "--quick" ] && quick=1
fail() { echo "PERSIST SUITE FAILED: $*"; exit 1; }

echo "== 1. Deterministic scenes"
out=$(cargo test --release -q -p lw-server -- handover_tests interruption_tests rollback_tests store:: 2>&1) || { echo "$out" | tail -30; fail "server persistence tests"; }
echo "$out" | grep -E "^test result" | sed 's/^/  server: /'
for t in bag_persistence recall_rules economic_integrity item_lifecycle equipment integration workshop pets; do
  if [ -f "crates/kernel/tests/$t.rs" ]; then
    cargo test --release -q -p lw-kernel --test "$t" >/dev/null 2>&1 || fail "kernel test $t"
    echo "  kernel $t: ok"
  fi
done
cargo test --release -q -p lw-kernel --lib serial_tests >/dev/null 2>&1 || fail "instance serials"
echo "  kernel serial_tests: ok"

[ "$quick" = 1 ] && { echo "PERSIST SUITE PASSED (quick: no real-socket run)"; exit 0; }

echo "== 2. Real sockets: drops, kill -9, scan, restart"
cargo build --release -q --bin server --bin bots
dir=$(mktemp -d)
port=$(( 20000 + RANDOM % 20000 ))
server() { target/release/server --child --seats 20 --port "$port" --data "$dir/data" --worlds worlds.cfg --users "$dir/users.tsv" >>"$dir/server.out" 2>&1 & echo $!; }
up() { for _ in $(seq 1 60); do curl -sf "http://127.0.0.1:$port/status" >/dev/null && return 0; sleep 1; done; return 1; }
pid=$(server)
trap 'kill -9 "$pid" 2>/dev/null || true' EXIT
up || fail "server did not start (see $dir/server.out)"
target/release/bots --count 60 --host "127.0.0.1:$port" --seconds 45 --drops 120 >"$dir/bots1.out" 2>&1 || { tail -20 "$dir/bots1.out"; fail "first bot run missed a budget"; }
grep -E "PASS|FAIL" "$dir/bots1.out" | sed 's/^/  /'
kill -9 "$pid"
sleep 1
target/release/server --scan-items --data "$dir/data" --users "$dir/users.tsv" >"$dir/scan.out" 2>&1 || { cat "$dir/scan.out"; fail "an item id is claimed twice after kill -9"; }
tail -1 "$dir/scan.out" | sed 's/^/  scan: /'
pid=$(server)
up || fail "server did not restart (see $dir/server.out)"
target/release/bots --count 60 --host "127.0.0.1:$port" --seconds 20 >"$dir/bots2.out" 2>&1 || { tail -20 "$dir/bots2.out"; fail "bots after the restart missed a budget"; }
grep -E "PASS|FAIL" "$dir/bots2.out" | sed 's/^/  /'
kill -9 "$pid"
target/release/server --scan-items --data "$dir/data" --users "$dir/users.tsv" >"$dir/scan2.out" 2>&1 || { cat "$dir/scan2.out"; fail "an item id is claimed twice after the restart"; }
tail -1 "$dir/scan2.out" | sed 's/^/  scan: /'
rm -rf "$dir"
echo "PERSIST SUITE PASSED"
