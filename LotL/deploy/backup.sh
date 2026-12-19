#!/bin/sh
# Daily save backup with a restore check (SEC-13, 2026-12-19).
#
# Run by the lotl user's crontab at 05:05 (installed by every release, .github/workflows/
# lotl-release.yml); safe beside the running worlds.
#
# 1. The account store (data/characters) is copied while holding its lock
#    (characters/.lock, the same lock every world holds while it writes a batch of account
#    files: server/src/store.rs LOCK_FILE). So the copy sits between two batches: a trade is
#    in both accounts' files or in neither, never one side only. A world whose build predates
#    the lock does not take it: then the copy is as good as a plain tar was.
# 2. Everything else in data/ but the analysis logs (Market, economy, currency, abuse, tick
#    statistics, slow ticks: up to about 240 MB a world, not saves) and presence files.
#    items.log, admin.log, reports.log and crash.log are kept (investigations).
# 3. The archive is unpacked again into a scratch folder, the account files are counted
#    against the copy, and `server --scan-items` reads every save in it (exit 0: no item id
#    twice; 1: duplicates, reported; anything else: the backup is not kept).
# 4. It replaces today's data-<date>.tgz; the 2 newest daily backups are kept (Austin: the
#    VPS keeps only the 2 newest), the rest deleted. One line per run in backups/backup.log
#    (last 400 lines kept).
#
# Usage: backup.sh            (LOTL_LIVE=~/live, LOTL_BACKUPS=~/backups by default)
set -eu
LIVE=${LOTL_LIVE:-$HOME/live}
OUT=${LOTL_BACKUPS:-$HOME/backups}
KEEP=2
DATA="$LIVE/data"
DAY=$(date +%F)
LOG="$OUT/backup.log"
mkdir -p "$OUT"
WORK=$(mktemp -d "$OUT/.backup-XXXXXX")
trap 'rm -rf "$WORK"' EXIT INT TERM
say() {
    echo "$*"
    echo "$(date -u +%FT%TZ) $*" >> "$LOG"
    tail -n 400 "$LOG" > "$LOG.tmp" && mv "$LOG.tmp" "$LOG"
}
fail() { say "FAILED: $*; earlier backups kept"; exit 1; }
[ -d "$DATA/characters" ] || fail "no account store at $DATA/characters"
# Gentle on the disk the worlds save to.
if command -v ionice >/dev/null 2>&1; then LOW="nice -n 10 ionice -c3"; else LOW="nice -n 10"; fi

mkdir -p "$WORK/data"
# 2 first (long, no lock), then 1 (short, under the lock), so the store is as fresh as can be.
$LOW tar -C "$DATA" --warning=no-file-changed \
    --exclude=./characters --exclude=presence \
    --exclude='market-*.tsv*' --exclude='economy*.tsv*' --exclude='coins-by-danger.tsv*' \
    --exclude='currency.tsv*' --exclude='abuse.tsv*' --exclude='tickstats.log*' --exclude='slow.log*' \
    -cf - . | tar -C "$WORK/data" -xf - || [ $? -eq 1 ] || fail "copy of data/ failed"
start=$(date +%s.%N)
flock -w 120 "$DATA/characters/.lock" cp -a "$DATA/characters" "$WORK/data/characters" || fail "could not copy the account store under its lock"
held=$(awk "BEGIN { printf \"%.2f\", $(date +%s.%N) - $start }")
accounts=$(find "$WORK/data/characters" -maxdepth 1 -name '*.tsv' | wc -l)

PART="$OUT/.data-$DAY.tgz.part"
$LOW tar -C "$WORK" -czf "$PART" data || fail "archive failed"

# 3. Restore check.
mkdir -p "$WORK/restore"
gzip -t "$PART" && tar -C "$WORK/restore" -xzf "$PART" || { rm -f "$PART"; fail "the archive does not unpack"; }
back=$(find "$WORK/restore/data/characters" -maxdepth 1 -name '*.tsv' | wc -l)
[ "$back" -eq "$accounts" ] || { rm -f "$PART"; fail "restored $back account files of $accounts"; }
scan="not run (no server binary)"
if [ -x "$LIVE/server" ]; then
    set +e
    out=$($LOW "$LIVE/server" --scan-items --data "$WORK/restore/data" 2>&1)
    code=$?
    set -e
    case $code in
        0) scan="scan clean ($(echo "$out" | head -n 1))" ;;
        1) scan="scan found DUPLICATES: $(echo "$out" | tail -n 1) (see server --scan-items)" ;;
        *) rm -f "$PART"; fail "server --scan-items could not read the restored saves (exit $code)" ;;
    esac
fi

mv "$PART" "$OUT/data-$DAY.tgz"
ls -1t "$OUT"/data-*.tgz 2>/dev/null | tail -n +$((KEEP + 1)) | xargs -r rm -f --
size=$(du -h "$OUT/data-$DAY.tgz" | cut -f1)
say "data-$DAY.tgz $size: $accounts account files, store copied in ${held} s under its lock, restored and checked, $scan; kept $(ls -1 "$OUT"/data-*.tgz | wc -l) daily"
