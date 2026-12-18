#!/usr/bin/env bash
# Shoots the standard UI gallery with the headless client (UI-007 baseline and regression set).
# Usage: tools/ui-gallery.sh OUTDIR [WxH]   (local server running with deploy/server.args;
# account uiqa/secret1). Shots run one at a time: two logins of one account kick each other.
set -u
out=${1:?outdir}; size=${2:-2560x1369}; mkdir -p "$out"
bin=./target/release/lotl
run() { local name=$1; shift; timeout 60 $bin --headless --user uiqa --pass secret1 --size "$size" --class 2 --frames "${FR:-600}" "$@" --shot "$out/$name.png" >/dev/null 2>&1 || echo "FAIL $name"; }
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
