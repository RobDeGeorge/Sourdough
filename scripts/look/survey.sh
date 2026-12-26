#!/bin/bash
# survey.sh <area> [speed:high ...]: the same flight in the browser and outside it, both
# drawing as many frames as they can at 1280 by 720. Build both first: scripts/mt web, and
# cargo build --release --features autotest
[ -n "$MT_ALONE" ] || MT_ALONE=1 exec flock -o /home/kora/mindtide-board/.testing flock -o /home/kora/mindtide-board/.building bash "$0" "$@"
cd "$(dirname "$(readlink -f "$0")")/../.."; A=$1; shift
MINDTIDE_DIR=$PWD PORT=${TEST_PORT:-8801} python3 ~/Dropbox/Oasis/_MyServer/_Mindtide/server.py >/dev/null 2>&1 & P=$!
trap 'kill $P' EXIT; sleep 1
for f in ${@:-8:2 30:40 60:90 120:90 250:200}; do
  node scripts/look/survey.mjs "http://127.0.0.1:${TEST_PORT:-8801}/" "$A" "${f%:*}" "${f#*:}"
  MINDTIDE_AREA=$A MINDTIDE_SURVEY=${f%:*} MINDTIDE_HIGH=${f#*:} RUST_LOG=error NO_COLOR=1 BEVY_ASSET_ROOT=$PWD \
    timeout 120 xvfb-run -a -s '-screen 0 1280x720x24' target/release/mindtide 2>&1 | grep --line-buffered -m1 -o "SURVEY.*\|.*panicked.*" | sed 's/^/desktop  /'
done
