#!/bin/bash
# survey.sh <area> [speed:high ...]: the same flight in the browser and outside it, both
# drawing as many frames as they can at 1280 by 720. Build both first: scripts/mt web, and
# cargo build --release --features autotest. ONLY=desktop or ONLY=browser does one of them.
# Outside the browser there is no window: src/world/offscreen.rs says why.
[ -n "$MT_ALONE" ] || MT_ALONE=1 exec flock -o /home/kora/mindtide-board/.testing flock -o /home/kora/mindtide-board/.building bash "$0" "$@"
cd "$(dirname "$(readlink -f "$0")")/../.."; A=$1; shift
BIN=${CARGO_TARGET_DIR:-target}/release/mindtide
# Never an older program than the code: that would measure something else.
old() { [ ! -f "$1" ] || [ -n "$(find src Cargo.toml -newer "$1" -print -quit)" ]; }
[ "$ONLY" = browser ] || ! old "$BIN" || { echo "FAILED $BIN is older than the code: build it first"; exit 1; }
[ "$ONLY" = desktop ] || ! old dist/mindtide_bg.wasm || { echo "FAILED dist is older than the code: scripts/mt web first"; exit 1; }
MINDTIDE_DIR=$PWD PORT=${TEST_PORT:-8801} python3 ~/Dropbox/Oasis/_MyServer/_Mindtide/server.py >/dev/null 2>&1 8>&- & P=$!

# Long jobs of others (`scripts/mt spare`) stand still while this measures, as for `mt speed`.
SPARE=mindtide-spare.slice
hush() {
  exec 8>/home/kora/mindtide-board/.measuring; flock 8
  systemctl --user stop mt-go-on.timer 2>/dev/null
  systemd-run --user --quiet --collect --unit=mt-go-on --on-active=15m systemctl --user thaw $SPARE mindtide-side.slice 2>/dev/null
  systemctl --user freeze $SPARE mindtide-side.slice 2>/dev/null
}
go_on() { systemctl --user thaw $SPARE mindtide-side.slice 2>/dev/null; systemctl --user stop mt-go-on.timer 2>/dev/null; exec 8>&-; }
trap 'go_on; kill $P' EXIT; sleep 1

for f in ${@:-8:2 30:40 60:90 120:90 250:200}; do
  hush
  [ "$ONLY" = desktop ] || node scripts/look/survey.mjs "http://127.0.0.1:${TEST_PORT:-8801}/" "$A" "${f%:*}" "${f#*:}" || exit 1
  if [ "$ONLY" != browser ]; then
    said=$(MINDTIDE_OFFSCREEN=1 MINDTIDE_AREA=$A MINDTIDE_SURVEY=${f%:*} MINDTIDE_HIGH=${f#*:} RUST_LOG=error NO_COLOR=1 BEVY_ASSET_ROOT=$PWD timeout 150 "$BIN" 2>&1)
    line=$(grep -o "SURVEY.*" <<<"$said" | head -1)
    echo "desktop  ${line:-FAILED at $f: $(tail -4 <<<"$said" | cut -c1-400)}"
    [ -n "$line" ] || exit 1
  fi
  go_on # a breath for the others between two flights
done
