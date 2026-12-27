#!/usr/bin/env bash
# check.sh <folder with dist/ and assets/> <spots.json> <out>: the desktop version as a player's computer gets it.
# Installed by the launcher from a server of its own into an empty home, then started without a window, round the spots,
# with a picture of each. `scripts/mt check` runs it, holding the turn at the graphics card.
set -euo pipefail
HERE=$(cd "$(dirname "$(readlink -f "$0")")" && pwd)
from=$(readlink -f "$1") spots=$(readlink -f "$2"); mkdir -p "$3"; out=$(readlink -f "$3")
port=${DESKTOP_PORT:-8803} home=$(mktemp -d "$out/home-XXXXXX"); mkdir -p "$out/serve" "$out/pictures"; echo 314159 >"$out/serve/passcode"
if curl -s -o /dev/null "http://127.0.0.1:$port/"; then echo "FAIL  something else is using port $port"; exit 1; fi
PORT=$port MINDTIDE_DIR=$from MINDTIDE_NOTES=$out/serve/notes MINDTIDE_TALK=$out/serve/talk MINDTIDE_PREVIEW=$out/serve/preview \
  MINDTIDE_PASSCODE=$out/serve/passcode python3 /home/kora/Dropbox/Oasis/_MyServer/_Mindtide/server.py >"$out/server.log" 2>&1 &
server=$!; trap 'kill $server 2>/dev/null || true' EXIT
for i in $(seq 50); do curl -s -o /dev/null "http://127.0.0.1:$port/" && break; sleep 0.1; done
# Nothing of kora's own home, screen or settings: what a new computer has.
clean=(env -i HOME="$home" PATH=/usr/local/bin:/usr/bin:/bin LANG=C.UTF-8 MINDTIDE_SERVER_TRY="http://127.0.0.1:$port")
curl -fsS "http://127.0.0.1:$port/desktop/mindtide.py" | "${clean[@]}" python3 - install 2>&1 | sed 's/^/  /'
log="$home/.local/share/mindtide/last.log"
# First it stands at the first spot, where tower and house are in view, and takes picture after picture: when is all of it there?
# Then round twice: on the first the card's driver still makes its programs, so only the second is measured and pictured.
# In between it walks from the dock to the kitchen and back, once right after the start and once at the very end: 23 s each.
walk=""; ! grep -q 'HITCH ' "$from/dist/desktop/mindtide" || walk=$HERE/../look/walk.json # an older program cannot
if [ -n "${SAME_GAME:-}" ]; then
  # Live's own program: that it is fetched, installed, starts and draws one picture is enough. It stands there for the
  # first half minute all the same: closed while the driver makes its programs, the game crashed (27 December).
  python3 - "$spots" "$out/one.json" "$out/twice.json" <<'P'
import json, sys
one = json.load(open(sys.argv[1]))[:1]
json.dump(one, open(sys.argv[2], "w"))
json.dump([{**one[0], "name": f"start-{i:02}"} for i in range(1, 11)] + one, open(sys.argv[3], "w"))
P
  spots=$out/one.json
else python3 - "$spots" "$out/twice.json" $walk <<'P'
import json, sys
s = json.load(open(sys.argv[1]))
walk = json.load(open(sys.argv[3])) if len(sys.argv) > 3 else []
first = [{**s[0], "name": "first-" + s[0]["name"]}] + s[1:]
start = [{**s[0], "name": f"start-{i:02}"} for i in range(1, 9)]
json.dump(start + [{**w, "name": "cold"} for w in walk] + first + s + [{**w, "name": "warm"} for w in walk], open(sys.argv[2], "w"))
P
fi
rc=0 began=$(date +%s.%N)
"${clean[@]}" MINDTIDE_OFFSCREEN=1 MINDTIDE_SPOTS="$out/twice.json" MINDTIDE_SHOTS="$out/pictures" RUST_LOG=warn NO_COLOR=1 \
  timeout "${DESKTOP_WAIT:-240}" python3 "$home/.local/share/mindtide/launcher.py" link mindtide://start || rc=$?
cp "$log" "$out/last.log" 2>/dev/null || true
sed -i 's/^SPOT first-/SPOT /' "$out/last.log" 2>/dev/null || true
grep -h '^SPOT' "$out/last.log" | grep -vE '^SPOT (average|start-)' | awk '{line[NR]=$0; ms[NR]=$3}
  END { n=NR/2; for (i=1; i<=n; i++) first+=ms[i]; for (i=n+1; i<=NR; i++) {print line[i]; second+=ms[i]}
    if (n >= 1) printf "SPOT average %.2f ms (first time round, with programs for the card still being made: %.2f)\n", second/n, first/n }' || true
if [ $rc != 0 ] || ! grep -q '^SPOT average' "$log"; then echo "FAIL  the desktop version did not go round ($rc):"; tail -15 "$log"; exit 1; fi
if grep -iE 'failed to process|failed to (create|compile|link)|pipeline.*(error|invalid)|validation error|panicked at' "$log" | cut -c1-400; then
  echo "FAIL  the desktop version could not draw everything"; exit 1; fi
mkdir -p "$out/start"; mv "$out"/pictures/start-*.png "$out/start/" || true
[ -n "${SAME_GAME:-}" ] || mv "$out"/pictures/first-*.png "$out/start/" || true # what is missing is counted below
n=$(ls "$out"/pictures/*.png | wc -l)
[ "$n" = "$(python3 -c 'import json,sys;print(len(json.load(open(sys.argv[1]))))' "$spots")" ] || { echo "FAIL  only $n pictures"; exit 1; }
# Beside the browser's pictures of the same spots, if there are any: the two should look alike.
python3 "$HERE/../look/compare.py" "${BESIDE:-$out/pictures}" "$out/pictures" "$out/sheet.jpg"
if [ -z "${SAME_GAME:-}" ]; then
  # Told and never a failure: what is late, and how long until all of the world is there; beside what live's own check wrote down.
  at=$(python3 -c 'import json,sys;print(json.load(open(sys.argv[1]))[0]["name"])' "$spots")
  python3 "$HERE/../look/late.py" --desktop "$out/last.log" ${LIVE_CHECK:+"$LIVE_CHECK/desktop.log"} || echo "NOTE  late.py broke off"
  python3 "$HERE/../look/arrived.py" "$out/start" "$out/start/first-$at.png" "$out/pictures/$at.png" "$began" "${LIVE_CHECK:+$LIVE_CHECK/arrived.txt}" "$out/arrived.txt" || echo "NOTE  arrived.py broke off"
fi
"${clean[@]}" python3 "$home/.local/share/mindtide/launcher.py" remove 2>&1 | sed 's/^/  /'
echo "the desktop version is good"
