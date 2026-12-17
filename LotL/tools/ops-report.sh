#!/usr/bin/env bash
# Operations report for the private test server: AGGREGATE NUMBERS ONLY (PB-02, SB-06).
#
#   ssh lotl@VPS 'bash -s -- HOURS' < LotL/tools/ops-report.sh
#
# Runs on the VPS, read-only: it reads /status of each local world, the slow.log files and the
# economy logs, and prints counts, percentiles and totals. It never prints account or character
# names, IP addresses, chat, file contents or paths outside ~/live. The game repository is
# PUBLIC and Actions logs are readable by anyone, so keep it that way: never add a line that
# echoes a raw log row, and never upload anything as an artifact.
#
# Sections: host (CPU, memory, disk, steal), service (restarts), per world tick histogram since
# start (p50/p95/p99/p99.9/max, ticks over 50/100 ms) and slow ticks since the last start
# (over 100/250/500 ms, which phase took the time), then the economy over the last HOURS hours
# by mode (economy.tsv deltas), dungeon coins by danger, and Market fills by who traded
# (human or resident), admin activity kept apart.
set -u
HOURS=${1:-24}
LIVE=~/live
now=$(date +%s)
since=$(( now - HOURS * 3600 ))

echo "== Host ($(date -u +%Y-%m-%dT%H:%MZ))"
echo "cpus $(nproc), load $(cut -d' ' -f1-3 /proc/loadavg)"
free -m | awk '/^Mem:/ {printf "memory used %d of %d MB, available %d MB\n", $3, $2, $7} /^Swap:/ {printf "swap used %d of %d MB\n", $3, $2}'
df -Pm "$LIVE" | awk 'NR==2 {printf "disk %s used (%d MB free)\n", $5, $4}'
# vmstat: 5 one-second samples; st = time the hypervisor took the CPU away, wa = disk wait.
vmstat 1 6 | awk 'NR>3 {us+=$13; sy+=$14; id+=$15; wa+=$16; st+=$17; n++} END {if (n) printf "cpu over 5 s: user %d%%, system %d%%, idle %d%%, io wait %d%%, steal %d%%\n", us/n, sy/n, id/n, wa/n, st/n}'
du -sm "$LIVE/data" 2>/dev/null | awk '{printf "data folder %d MB\n", $1}'

echo
echo "== Service"
systemctl show lotl -p NRestarts -p ActiveEnterTimestamp 2>/dev/null | sed 's/^/  /'
echo "  build $(cut -c1-7 "$LIVE/VERSION" 2>/dev/null)"
echo "  restarts or crashes logged in the last ${HOURS} h: $(journalctl -u lotl --since "-${HOURS}h" --no-pager 2>/dev/null | grep -ciE 'panic|Main process exited|killed|out of memory')"

# World data folders: the first world writes in data/, the others in data/<world>/.
worlds() {
  echo "7777 $LIVE/data"
  grep -E '^[^#].*\|[[:space:]]*:[0-9]+' "$LIVE/worlds.cfg" 2>/dev/null | awk -F'|' 'NR>1 {port=$3; gsub(/[ :]/,"",port); name=tolower($2); gsub(/^ +| +$/,"",name); gsub(/ +/,"-",name); print port, name}' |
    while read -r port name; do echo "$port $LIVE/data/$name"; done
}

echo
echo "== Ticks per world (since that world started)"
worlds | while read -r port dir; do
  s=$(curl -s -m 5 "http://127.0.0.1:$port/status")
  [ -n "$s" ] || { echo "world :$port: no /status answer"; continue; }
  printf '%s\n' "$s" | awk -v port="$port" '
    function num(k,   r) { if (match($0, "\"" k "\":[0-9.]+")) { r = substr($0, RSTART, RLENGTH); sub(/.*:/, "", r); return r + 0 } return -1 }
    {
      players = num("visitors"); residents = num("residentsAwake"); monsters = num("monsters")
      load = num("loadPct"); maxms = num("maxMs"); ticks = num("ticks")
      h = $0; sub(/.*"hist":\[/, "", h); sub(/\].*/, "", h); n = split(h, b, ",")
      total = 0; for (i = 1; i <= n; i++) total += b[i]
      over50 = 0; for (i = 201; i <= n; i++) over50 += b[i]
      over100 = b[n]
      split("0.5 0.95 0.99 0.999", q, " ")
      out = ""
      for (j = 1; j <= 4; j++) {
        want = q[j] * total; c = 0
        for (i = 1; i <= n; i++) { c += b[i]; if (c >= want) break }
        v = (i - 1) / 4; out = out sprintf(" p%s %s%.2f ms,", q[j] * 100, (i == n ? ">=" : ""), v)
      }
      printf "world :%s  %d players, %d residents awake, %d monsters, load %.0f%% of budget\n", port, players, residents, monsters, load
      printf "  %d ticks:%s max %.0f ms; over 50 ms %d, over 100 ms %d\n", total, out, maxms, over50, over100
    }'
done

echo
echo "== Slow ticks since each world's last start (logged: over 50 ms of work or 100 ms between ticks since STAB-015; 100 / 250 ms before)"
worlds | while read -r port dir; do
  f="$dir/slow.log"; [ -f "$f" ] || continue
  awk -v port="$port" -v since="$since" '
    /started build/ { started = 1; old += n; n = 0; delete ph; w50 = w100 = w250 = w500 = g100 = g250 = g500 = 0; maxw = maxg = 0; recent = 0; next }
    /slow tick / {
      if (!started) { old++; next }
      n++
      t = $2 + 0; if (t >= since) recent++
      if (match($0, /: [0-9]+ ms of work/)) { w = substr($0, RSTART + 2, RLENGTH) + 0 }
      if (match($0, /[0-9]+ ms since the last tick began/)) { g = substr($0, RSTART, RLENGTH) + 0 }
      if (w >= 50) w50++; if (w > 100) w100++; if (w > 250) w250++; if (w > 500) w500++
      if (g > 100) g100++; if (g > 250) g250++; if (g > 500) g500++
      if (w > maxw) maxw = w; if (g > maxg) maxg = g
      body = $0; sub(/^[^(]*\(/, "", body); sub(/\), [0-9]+ ms since.*/, "", body)
      gsub(/\(of which friends [0-9]+\)/, "", body)
      k = split(body, parts, ", ")
      for (i = 1; i <= k; i++) { m = split(parts[i], kv, " "); if (m >= 2) ph[kv[1]] += kv[m] }
    }
    END {
      printf "world :%s  slow ticks since start %d (%d in the last window), older builds %d\n", port, n, recent, old + 0
      printf "  work over 50 ms %d, over 100 ms %d, over 250 ms %d, over 500 ms %d (max %d ms); gaps over 100 ms %d, over 250 ms %d, over 500 ms %d (max %d ms)\n", w50, w100, w250, w500, maxw, g100, g250, g500, maxg
      if (n) { s = "  time in slow ticks by phase:"; for (p in ph) s = s sprintf(" %s %d ms,", p, ph[p]); print s }
      if (!started) print "  (no start line yet: this world runs a build from before c5a08aa)"
    }' "$f"
done

echo
echo "== Slow-tick lines since each world's last start (counts and timings only; last 30)"
worlds | while read -r port dir; do
  f="$dir/slow.log"; [ -f "$f" ] || continue
  echo "world :$port"
  awk '/started build/ { n = 0; delete L; L[++n] = $0; next } /slow tick / { L[++n] = $0 } END { s = (n > 30 ? n - 29 : 1); for (i = s; i <= n; i++) print "  " L[i] }' "$f" |
    sed -E 's/[^A-Za-z0-9 ,.:()+_=%-]//g'
done

echo
echo "== Tick statistics log (tickstats.log, aggregate lines, last 12 per world)"
worlds | while read -r port dir; do
  f="$dir/tickstats.log"; [ -f "$f" ] || continue
  echo "world :$port"
  # Columns are tab-separated: the header line, then the newest 12 five-minute lines, tabs
  # shown as " | " (the character filter below would otherwise drop them).
  { head -n 1 "$f"; tail -n 12 "$f" | grep -v '^unix'; } | sed -E 's/\t/ | /g; s/[^A-Za-z0-9 ,.:()+_=%\/|-]//g; s/^/  /'
done

echo
echo "== Economy, last ${HOURS} h, by mode (economy.tsv: everything added in the window, across restarts)"
worlds | while read -r port dir; do
  f="$dir/economy.tsv"; [ -f "$f" ] || continue
  cat "$dir"/economy.tsv.2 "$dir"/economy.tsv.1 "$f" 2>/dev/null | awk -F'\t' -v port="$port" -v since="$since" '
    BEGIN { nw = split("played_secs kills clears gold_made gold_removed calendar_gold coin_stacks coin_gold coin_expected gear_dropped rare_dropped lost_to_death used_in_crafting consumed destroyed market_units market_gold", want, " ") }
    $1 == "unix_time" { delete col; for (i = 1; i <= NF; i++) col[$i] = i; next }
    ($1 + 0) >= since && ("mode" in col) {
      m = $(col["mode"]); if (!(m in seen)) { seen[m] = 1; modes[++nm] = m }
      for (i = 1; i <= nw; i++) {
        c = col[want[i]]; if (!c) continue; v = $c + 0; k = m SUBSEP i
        # Running totals since each world start: add the rise, and after a restart (the total
        # drops) add the new total from zero.
        if (k in prev) sum[k] += (v >= prev[k] ? v - prev[k] : v)
        prev[k] = v
      }
    }
    END {
      if (!nm) { printf "world :%s  no economy lines in the window\n", port; exit }
      printf "world :%s\n", port
      for (j = 1; j <= nm; j++) {
        m = modes[j]; s = "  " m ":"
        for (i = 1; i <= nw; i++) s = s sprintf(" %s %d", want[i], sum[m SUBSEP i])
        print s
      }
      print "  (admin and tester lines are staff activity; resident lines are the simulated population, not player demand)"
    }'
done

echo
echo "== Dungeon coins by mode and danger (latest totals since each world started)"
worlds | while read -r port dir; do
  f="$dir/coins-by-danger.tsv"; [ -f "$f" ] || continue
  awk -F'\t' -v port="$port" '
    $1 == "unix_time" { for (i = 1; i <= NF; i++) col[$i] = i; next }
    { t = $1 } { rows[t] = rows[t] $0 "\n"; lastt = t }
    END {
      if (!lastt) exit
      printf "world :%s  mode danger rolls stacks gold_won gold_expected\n", port
      n = split(rows[lastt], L, "\n")
      for (i = 1; i <= n; i++) if (L[i] != "") { split(L[i], f, "\t"); printf "  %s %s %s %s %s %s\n", f[col["mode"]], f[col["danger"]], f[col["rolls"]], f[col["stacks"]], f[col["gold_won"]], f[col["gold_expected"]] }
    }' "$f"
done

echo
echo "== Market fills, last ${HOURS} h, by who bought and who sold"
worlds | while read -r port dir; do
  f="$dir/market-trades.tsv"; [ -f "$f" ] || continue
  cat "$dir"/market-trades.tsv.1 "$f" 2>/dev/null | awk -F'\t' -v port="$port" -v since="$since" '
    $1 == "unix_time" { for (i = 1; i <= NF; i++) col[$i] = i; next }
    ($1 + 0) >= since { k = $(col["buyer_kind"]) " from " $(col["seller_kind"]); n[k]++; g[k] += $(col["total"]); tax += $(col["tax"]); all++ }
    END {
      printf "world :%s  %d fills, tax removed %d gold\n", port, all, tax
      for (k in n) printf "  %s: %d fills, %d gold\n", k, n[k], g[k]
    }'
done
echo
echo "== Bug reports from the in-game bug button, last ${HOURS} h (counts only; read them in the admin panel)"
from=$(date -u -d "@$since" '+%Y-%m-%d %H:%M')
worlds | while read -r port dir; do
  n=$(cat "$dir"/reports.old.log "$dir"/reports.log 2>/dev/null | awk -F'\t' -v from="$from" '$1 >= from' | wc -l)
  echo "world :$port  $n reports"
done
echo
echo "End of report. Aggregates only; resident and admin activity are listed apart from players."
