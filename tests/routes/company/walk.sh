#!/usr/bin/env bash
# Two games on this computer, neither drawing anything: one hosts, the other joins it, each asks who is there, then the host shuts the door.
# Not one of the walks a check does by itself: it needs both at once, and port 8811 free.
#   scripts/mt spare tests/routes/company/walk.sh        after cargo build --features autotest
set -u
cd "$(dirname "$0")/../../.."
program=${MT_PROGRAM:-target/debug/mindtide}
out=${1:-target/company}
mkdir -p "$out"
walk() { # route, what it says
  env -u DISPLAY -u WAYLAND_DISPLAY BEVY_ASSET_ROOT="${BEVY_ASSET_ROOT:-$PWD}" MINDTIDE_BLIND=1 MINDTIDE_AREA=twinmoon_cove MT_PLACED=1 \
    MINDTIDE_NAME="$3" MINDTIDE_ROUTE="tests/routes/company/$1.json" RUST_LOG="${RUST_LOG:-error,bevy_extract=off}" "$program" >"$2" 2>&1
}
walk host "$out/host.txt" hostess & host=$!
# The guest sets out once the host listens.
for _ in $(seq 600); do
  grep -q ":8811 now" "$out/host.txt" 2>/dev/null && break
  kill -0 $host 2>/dev/null || break
  sleep 0.5
done
walk join "$out/join.txt" caller; joined=$?
wait $host; hosted=$?
grep -h "FAIL\|it says\|^ok" "$out/host.txt" "$out/join.txt"
if [ $hosted = 0 ] && [ $joined = 0 ] && ! grep -q FAIL "$out/host.txt" "$out/join.txt"; then echo "COMPANY WALKS PASSED"; else echo "COMPANY WALKS FAILED: $out"; exit 1; fi
