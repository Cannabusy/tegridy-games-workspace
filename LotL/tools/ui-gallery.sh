#!/usr/bin/env bash
# Shoots the standard UI gallery with the headless client (UI-007 baseline and regression set).
# Usage: tools/ui-gallery.sh OUTDIR [WxH]   (local server running with deploy/server.args;
# account uiqa/secret1). Shots run one at a time: two logins of one account kick each other.
# SERVER=host:port picks the server (default the client's own); STRESS=1 adds the readiness
# stress set (PRR-005: largest gold, full pack and bank, longest names, empty states);
# ONLY=stress shoots only that set.
set -u
out=${1:?outdir}; size=${2:-2560x1369}; mkdir -p "$out"
bin=${BIN:-./target/release/lotl}
srv=(); [ -n "${SERVER:-}" ] && srv=(--server "$SERVER")
run() { local name=$1; shift; timeout 90 nice $bin --headless "${srv[@]}" --user "${USERNAME_QA:-uiqa}" --pass secret1 --size "$size" --class 2 --frames "${FR:-600}" "$@" --shot "$out/$name.png" >/dev/null 2>&1 || echo "FAIL $name"; }
w=${size%x*}; h=${size#*x}; [ "$w" -gt 2048 ] && [ "$h" -ge 1200 ] && { w=$((w / 2)); h=$((h / 2)); }
if [ "${ONLY:-}" != stress ]; then
FR=40 run 01-login --stop login
FR=40 run 02-worlds --stop worlds
FR=40 run 03-characters --stop characters
FR=40 run 04-create --stop create
run 05-hud
run 06-gear --tab gear
run 07-stats --tab stats
run 08-social --tab social
run 09-menu --menu main
run 10-settings --menu settings
run 11-controls --menu controls
run 12-sound --menu sound
run 13-gold-shop --menu shop
run 14-pass --menu pass
run 15-calendar --menu calendar
for s in bank shop market forge enchant bench alchemy plans smelt scrap tools cook pets prestige insurance wayfinder; do
  run "st-$s" --station "$s"
done
run 40-tooltip --tip sword-longsword@3,sword-arming-sword@0
run 41-loot --fixture bag
run 42-dead --fixture dead
run 43-event --fixture event
run 44-reconnect --fixture reconnect
fi
if [ "${STRESS:-}" = 1 ] || [ "${ONLY:-}" = stress ]; then
  # Hover points in canvas pixels: the sidebar is anchored right (pack slot 2, worn weapon).
  FR=40 run s01-worlds-long --stop worlds --fixture longnames
  FR=40 run s02-characters-long --stop characters --fixture longnames
  FR=40 USERNAME_QA=${USERNAME_QA:-uiqa}new run s03-characters-none --stop characters
  run s04-hud-gold-imax --fixture gold=imax
  run s05-hud-gold-u64max --fixture gold=max
  run s06-pack-full-hover --fixture fullpack --mouse $((w - 172)),358
  run s07-stats-long --tab stats --fixture longnames
  run s08-social-long --tab social --fixture longnames
  run s09-clan-long --tab clan --fixture longnames
  run s10-ignored-long --tab ignored --fixture longnames
  run s11-social-empty --tab social --fixture empty
  run s12-clan-empty --tab clan --fixture empty
  run s13-bank-full --station bank --fixture fullbank,gold=imax,fullpack
  run s14-bank-empty --station bank --fixture empty
  run s15-market-offers --station market --fixture offers,gold=imax
  run s16-market-empty --station market --fixture empty
  run s17-shop-gold-max --station shop --fixture gold=max
  run s18-hub-shop-gold-max --menu shop --fixture gold=max
  run s19-pets-gold-max --station pets --fixture gold=max
  run s20-forge-full --station forge --fixture fullpack,gold=imax
  run s21-tip-longest --tip staff-staff-of-the-shattered-veil@4,bolt-case-case-of-broadhead-quarrels@3,robe-astral-conductor-vestment@2
  run s22-pass-gold-max --menu pass --fixture gold=max
  run s23-prestige --station prestige --fixture gold=max
fi
