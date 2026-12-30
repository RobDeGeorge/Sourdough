#!/usr/bin/env bash
# tour.sh <out> <spots.json> <folder with dist/desktop and assets/> [<live's folder>]: the desktop version as a player's
# computer gets it. Installed by the launcher from a server of its own into an empty home, then started without a window,
# round the spots, with a picture of each. `scripts/mt check` and `speed` run it, holding the turn at the graphics card.
# With live's folder: new live new, so that a machine warming up favours neither; and live once more if anything hangs on
# what live takes (speed.py --close). speed.py has the verdict. Without: only whether it can be fetched, installed and started, and draws.
set -euo pipefail
HERE=$(cd "$(dirname "$(readlink -f "$0")")" && pwd)
mkdir -p "$1"; out=$(readlink -f "$1") spots=$(readlink -f "$2") new=$(readlink -f "$3") live=${4:+$(readlink -f "$4")}
servers=(); trap 'kill "${servers[@]}" 2>/dev/null || true' EXIT
declare -A home port isle
# Ten spots more on the island, for a version that opens on it. Live may have none yet: then they are held to the limit alone.
isle_of() { grep -qs '^island_cove ' "$1/assets/made.txt" && python3 -c 'import json,sys;sys.exit(not json.load(open(sys.argv[1]))["island"]["on"])' "$1/assets/switches.json" && echo "$HERE/../look/spots-island.json" || true; }
isle[new]=$(isle_of "$new"); isle[live]=$([ -z "$live" ] || isle_of "$live")
# Clock (MHz), heat (C), use (%), why it is held back (0x20: heat), and how busy the processor is: a hot or busy machine measures itself.
( while sleep 2; do echo "$(date +%T) $(nvidia-smi --query-gpu=clocks.gr,temperature.gpu,utilization.gpu,clocks_event_reasons.active --format=csv,noheader,nounits) load $(cut -d' ' -f1 /proc/loadavg)"; done >"$out/card.txt" 2>/dev/null ) &
servers+=($!)

serve_and_install() { # live|new, its folder, port
  local own=$out/$1; port[$1]=$3; home[$1]=$own/home
  mkdir -p "$own/home" "$own/pictures" "$own/serve/notes"
  grep -q MINDTIDE_SPOTS "$2/dist/desktop/mindtide" || { echo "FAIL  the program of $1 cannot go round by itself"; return 1; }
  # The owner's notes stand in the world, so they are measured with it: a copy, the same for both.
  cp /home/kora/mindtide-board/notes/*.json "$own/serve/notes/" 2>/dev/null || true
  if curl -s -o /dev/null "http://127.0.0.1:$3/"; then echo "FAIL  something else is using port $3"; return 1; fi
  PORT=$3 MINDTIDE_DIR=$2 MINDTIDE_NOTES=$own/serve/notes MINDTIDE_TALK=$own/serve/talk MINDTIDE_PREVIEW=$own/serve/preview \
    python3 /home/kora/Dropbox/Oasis/_MyServer/_Mindtide/server.py >"$own/server.log" 2>&1 &
  servers+=($!)
  for _ in $(seq 50); do curl -s -o /dev/null "http://127.0.0.1:$3/" && break; sleep 0.1; done
  curl -fsS "http://127.0.0.1:$3/desktop/mindtide.py" >"$own/launcher.py"
  as_new "$1" python3 "$own/launcher.py" install 2>&1 | sed "s/^/  $1: /"
}
# Nothing of kora's own home, screen or settings: what a new computer has.
as_new() { local who=$1; shift; env -i HOME="${home[$who]}" PATH=/usr/local/bin:/usr/bin:/bin LANG=C.UTF-8 MINDTIDE_SERVER_TRY="http://127.0.0.1:${port[$who]}" "$@"; }
go() { # live|new, which start of it, the list of spots, folder for the pictures
  local log="${home[$1]}/.local/share/mindtide/last.log" to="$out/$1/$2.log" rc=0
  "$HERE/../card.sh" rest || true
  mkdir -p "$4"; rm -f "$log"; date +%s.%N >"$out/$1/$2.began"
  as_new "$1" MINDTIDE_OFFSCREEN=1 MINDTIDE_SPOTS="$3" MINDTIDE_SHOTS="$4" RUST_LOG=warn NO_COLOR=1 \
    timeout "${DESKTOP_WAIT:-240}" python3 "${home[$1]}/.local/share/mindtide/launcher.py" link mindtide://start >/dev/null || rc=$?
  cp "$log" "$to" 2>/dev/null || : >"$to"
  sed -i 's/^SPOT first-/SPOT /' "$to"
  if [ $rc != 0 ] || ! grep -q '^SPOT average' "$to"; then echo "FAIL  the desktop version ($1) did not go round ($rc):"; tail -15 "$to"; return 1; fi
  if grep -iE 'failed to process|failed to (create|compile|link)|pipeline.*(error|invalid)|validation error|panicked at' "$to" | cut -c1-400 | grep .; then
    echo "FAIL  the desktop version ($1) could not draw everything"; return 1; fi
}
lists() {
  # A program from before the walks takes their first place for one more spot. Both walk, or neither, for both do the same.
  local walk=$HERE/../look/walk.json p
  for p in "$new" ${live:+"$live"}; do grep -q 'HITCH ' "$p/dist/desktop/mindtide" || walk=""; done
  [ -n "$walk" ] || [ "$1" = start ] || echo "NOTE  no walks: one of the two programs is too old for them"
  local who; for who in new ${live:+live}; do python3 - "$spots" "$out/$who" "$walk" "$1" "${isle[$who]}" <<'P'
import json, sys
spots, out, walk, how, isle = sys.argv[1:]
isle = json.load(open(isle)) if isle else []
s, walk = json.load(open(spots)), json.load(open(walk)) if walk else []
start = lambda n: [{**s[0], "name": f"start-{i:02}"} for i in range(1, n + 1)]
first = [{**s[0], "name": "first-" + s[0]["name"]}] + s[1:] + isle
walks = lambda name: [{**w, "name": name} for w in walk]
def write(name, what): json.dump(what, open(f"{out}/{name}.json", "w"))
if how == "start":
    # It stands there for half a minute: closed while the driver makes its programs, the game once crashed (27 December).
    write("once", start(10) + s[:1])
else:
    # First it stands at the first spot and takes picture after picture: when is all of it there? Then round twice: on the
    # first the card's driver still makes its programs, so only the second is measured and pictured. In between it walks
    # from the dock to the kitchen and back, once right after the start and once at the very end: 23 s each.
    write("one", start(8) + walks("cold") + first + s + isle + walks("warm"))
    write("two", first + s + isle)
P
  done
}

serve_and_install new "$new" "${DESKTOP_PORT:-8803}"
if [ -z "$live" ]; then
  lists start
  go new one "$out/new/once.json" "$out/new/pictures"
  mkdir -p "$out/start"; mv "$out"/new/pictures/start-*.png "$out/start/"
  [ "$(ls "$out"/new/pictures/*.png | wc -l)" = 1 ] || { echo "FAIL  it took no picture"; exit 1; }
  python3 "$HERE/../look/compare.py" "$out/new/pictures" "$out/new/pictures" "$out/sheet.jpg" >"$out/compare.txt" || { cat "$out/compare.txt"; exit 1; }
else
  serve_and_install live "$live" $((${DESKTOP_PORT:-8803} + 1))
  lists both
  go new one "$out/new/one.json" "$out/new/pictures"
  go live one "$out/live/one.json" "$out/live/pictures"
  go new two "$out/new/two.json" "$out/new/again"
  close=0; python3 "$HERE/speed.py" --close "$spots" ${isle[new]:+--isle "${isle[new]}"} --live "$out/live/one.log" --new "$out"/new/{one,two}.log || close=$?
  [ "$close" = 3 ] || go live two "$out/live/two.json" "$out/live/again" # also when that broke
  for who in live new; do
    n=$(python3 -c 'import json,sys;print(sum(len(json.load(open(f))) for f in sys.argv[1:]))' "$spots" ${isle[$who]:+"${isle[$who]}"})
    mkdir -p "$out/$who/start"; mv "$out/$who"/pictures/{start,first}-*.png "$out/$who/start/"
    have=$(ls "$out/$who"/pictures/*.png | wc -l); [ "$have" = "$n" ] || { echo "FAIL  only $have pictures of $who"; exit 1; }
  done
fi
as_new new python3 "${home[new]}/.local/share/mindtide/launcher.py" remove 2>&1 | sed 's/^/  new: /'
rm -rf "$out"/{new,live}/home
echo "the desktop version is good: it can be fetched, installed, started and taken away again"
