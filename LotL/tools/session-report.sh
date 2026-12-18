#!/usr/bin/env bash
# Staff play-session report for the private test server: AGGREGATE NUMBERS ONLY (ECON-BASE-01).
#
#   ssh lotl@VPS 'bash -s -- SINCE_UNIX [UNTIL_UNIX]' < LotL/tools/session-report.sh
#
# Runs on the VPS, read-only. It answers "what did a staff play session actually produce": the
# accounts in admins.txt (staff) are followed through items.log (every copy of gear made, picked
# up, listed or lost), and the world's economy.tsv / currency.tsv / market-trades.tsv give the
# kills, clears, drops and minted gold of the same window by character mode. It prints counts,
# design keys and totals only: never account or character names, IP addresses, chat, item ids or
# raw log rows. The repository and its Actions logs are PUBLIC; keep it that way.
set -u
SINCE=${1:-$(( $(date +%s) - 86400 ))}
UNTIL=${2:-$(date +%s)}
LIVE=~/live
echo "== Session report $(date -u -d "@$SINCE" +%Y-%m-%dT%H:%MZ) to $(date -u -d "@$UNTIL" +%Y-%m-%dT%H:%MZ)"
echo "build $(cut -c1-7 "$LIVE/VERSION" 2>/dev/null)"

ADMINS=$(grep -v '^#' "$LIVE/data/admins.txt" 2>/dev/null | tr 'A-Z' 'a-z' | tr -s ' \n' ' ')
echo "staff accounts followed: $(echo "$ADMINS" | wc -w)"

worlds() {
  echo "7777 $LIVE/data"
  grep -E '^[^#].*\|[[:space:]]*:[0-9]+' "$LIVE/worlds.cfg" 2>/dev/null | awk -F'|' 'NR>1 {port=$3; gsub(/[ :]/,"",port); name=tolower($2); gsub(/^ +| +$/,"",name); gsub(/ +/,"-",name); print port, name}' |
    while read -r port name; do echo "$port $LIVE/data/$name"; done
}

echo
echo "== Staff gear copies by design (items.log; bag = dropped into the staff member's own loot bag)"
worlds | while read -r port dir; do
  f="$dir/items.log"; [ -f "$f" ] || continue
  cat "$dir"/items.log.2 "$dir"/items.log.1 "$f" 2>/dev/null | awk -F'\t' -v port="$port" -v since="$SINCE" -v until="$UNTIL" -v admins="$ADMINS" '
    BEGIN { n = split(admins, a, " "); for (i = 1; i <= n; i++) adm[a[i]] = 1 }
    function acct(p,   s) { s = p; sub(/^[a-z]+:/, "", s); sub(/#.*/, "", s); return tolower(s) }
    function kind(p) { return substr(p, 1, index(p, ":") - 1) }
    ($1 + 0) >= since && ($1 + 0) <= until {
      at = $6; what = $5; key = $4
      if (!(acct(at) in adm)) {
        # a staff copy that left for someone else (a trade or a bag of theirs) shows as moved from staff
        if (what ~ /^moved from / && (acct(substr(what, 12)) in adm)) { left[key]++ }
        next
      }
      t = $1 + 0; if (!first || t < first) first = t; if (t > last) last = t
      if (what == "made" && kind(at) == "bag") { drop[key]++; drops++; bin[int((t - since) / 600)]++ }
      else if (what == "made") { madeheld[key]++; mh++ }
      else if (what ~ /^moved from bag:/) { picked[key]++; pk++ }
      else if (what == "gone" && kind(at) != "bag") { gone[key]++; gn++ }
      else if (what == "gone") { expired[key]++; ex++ }
      keys[key] = 1
    }
    END {
      if (!first) { printf "world :%s  no staff item events in the window\n", port; exit }
      printf "world :%s  staff item events from +%d min to +%d min after the window start (%.1f min)\n", port, (first - since) / 60, (last - since) / 60, (last - first) / 60
      printf "  dropped into own bags %d, picked up %d, made in hand/bank (crafted, bought, given, first seen) %d, removed from pack/bank (listed, scrapped, death) %d, left in bags that ran out %d\n", drops, pk, mh, gn, ex
      print "  design | dropped | picked up | made in hand | removed | expired in bag"
      for (k in keys) printf "  %s | %d | %d | %d | %d | %d\n", k, drop[k], picked[k], madeheld[k], gone[k], expired[k] | "sort"
      close("sort")
      printf "  drops per 10 minutes from the window start:"
      for (b = 0; b <= int((until - since) / 600); b++) if (bin[b]) printf " [+%d min] %d", b * 10, bin[b]
      print ""
    }'
done

echo
echo "== Economy by mode per 10 minutes (economy.tsv rises; human modes only, residents and admin apart)"
worlds | while read -r port dir; do
  f="$dir/economy.tsv"; [ -f "$f" ] || continue
  cat "$dir"/economy.tsv.2 "$dir"/economy.tsv.1 "$f" 2>/dev/null | awk -F'\t' -v port="$port" -v since="$SINCE" -v until="$UNTIL" '
    BEGIN { nw = split("played_secs kills clears clear_secs gear_dropped rare_dropped gold_made coin_gold coin_stacks lost_to_death used_in_crafting market_units market_gold deaths levels", want, " ") }
    $1 == "unix_time" { delete col; for (i = 1; i <= NF; i++) col[$i] = i; next }
    ("mode" in col) {
      t = $1 + 0; m = $(col["mode"])
      for (i = 1; i <= nw; i++) {
        c = col[want[i]]; if (!c) continue; v = $c + 0; k = m SUBSEP i
        d = (k in prev) ? (v >= prev[k] ? v - prev[k] : v) : 0
        prev[k] = v
        if (t >= since && t <= until && d) { tot[k] += d; if (m != "resident" && m != "admin") per[t SUBSEP m SUBSEP i] += d; times[t] = 1; ms[m] = 1 }
      }
    }
    END {
      printf "world :%s  totals in the window\n", port
      for (m in ms) { s = "  " m ":"; for (i = 1; i <= nw; i++) s = s sprintf(" %s %d", want[i], tot[m SUBSEP i]); print s }
      print "  10-minute lines with human play (mode: played_secs kills clears gear_dropped rare_dropped gold_made coin_gold):"
      for (t in times) {
        for (m in ms) { if (m == "resident" || m == "admin") continue
          if (per[t SUBSEP m SUBSEP 1] + per[t SUBSEP m SUBSEP 2] == 0) continue
          printf "  +%04d min %s: %d %d %d %d %d %d %d\n", (t - since) / 60, m, per[t SUBSEP m SUBSEP 1], per[t SUBSEP m SUBSEP 2], per[t SUBSEP m SUBSEP 3], per[t SUBSEP m SUBSEP 5], per[t SUBSEP m SUBSEP 6], per[t SUBSEP m SUBSEP 7], per[t SUBSEP m SUBSEP 8] | "sort" }
      }
      close("sort")
    }'
done

echo
echo "== Gold minted and burned in the window by reason (currency.tsv rises, whole world)"
worlds | while read -r port dir; do
  f="$dir/currency.tsv"; [ -f "$f" ] || continue
  cat "$dir"/currency.tsv.2 "$dir"/currency.tsv.1 "$f" 2>/dev/null | awk -F'\t' -v port="$port" -v since="$SINCE" -v until="$UNTIL" '
    $1 == "unix_time" { delete col; nc = 0; for (i = 3; i <= NF; i++) if ($i ~ /^(mint|burn)_/) { col[++nc] = i; name[i] = $i }; next }
    nc {
      t = $1 + 0
      for (j = 1; j <= nc; j++) { i = col[j]; v = $i + 0; d = (i in prev) ? (v >= prev[i] ? v - prev[i] : v) : 0; prev[i] = v; if (t >= since && t <= until) tot[name[i]] += d }
    }
    END { printf "world :%s\n", port; for (k in tot) if (tot[k]) printf "  %s %d\n", k, tot[k] }'
done

echo
echo "== Staff Market fills in the window (market-trades.tsv; totals only)"
worlds | while read -r port dir; do
  f="$dir/market-trades.tsv"; [ -f "$f" ] || continue
  cat "$dir"/market-trades.tsv.1 "$f" 2>/dev/null | awk -F'\t' -v port="$port" -v since="$SINCE" -v until="$UNTIL" -v admins="$ADMINS" '
    BEGIN { n = split(admins, a, " "); for (i = 1; i <= n; i++) adm[a[i]] = 1 }
    $1 == "unix_time" { for (i = 1; i <= NF; i++) col[$i] = i; next }
    ($1 + 0) >= since && ($1 + 0) <= until {
      b = tolower($(col["buyer"])); s = tolower($(col["seller"])); sub(/#.*/, "", b); sub(/#.*/, "", s)
      if (s in adm) { sold++; sg += $(col["net_to_seller"]); sk[$(col["seller_kind"]) " to " $(col["buyer_kind"])]++ }
      if (b in adm) { bought++; bg += $(col["total"]) }
    }
    END { printf "world :%s  staff sold %d fills for %d gold net; bought %d fills for %d gold\n", port, sold, sg, bought, bg; for (k in sk) printf "  %s: %d\n", k, sk[k] }'
done
echo
echo "End of report. Aggregates and design keys only."
