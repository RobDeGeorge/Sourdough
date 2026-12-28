#!/bin/bash
# both.sh <desktop folder> <browser game folder> <out>: the ten spots in the browser and outside it,
# turn about, twice each; pictures of the first round of both. Run it with `scripts/mt turn`.
D=$(readlink -f "$1"); W=$(readlink -f "$2"); O=$3; HERE=$(dirname "$(readlink -f "$0")"); mkdir -p "$O/browser" "$O/desktop"; O=$(readlink -f "$O")
MINDTIDE_DIR=$W PORT=8811 python3 ~/Dropbox/Oasis/_MyServer/_Mindtide/server.py >/dev/null 2>&1 & P=$!
exec 8>/home/kora/mindtide-board/.measuring; flock 8
systemd-run --user --quiet --collect --unit=mt-go-on --on-active=15m systemctl --user thaw mindtide-spare.slice mindtide-side.slice 2>/dev/null
systemctl --user freeze mindtide-spare.slice mindtide-side.slice 2>/dev/null
trap 'systemctl --user thaw mindtide-spare.slice mindtide-side.slice 2>/dev/null; systemctl --user stop mt-go-on.timer 2>/dev/null; kill $P' EXIT; sleep 1
web() { node "$HERE/spots.mjs" http://127.0.0.1:8811/ "$HERE/spots.json" $1 > "$O/browser-$2.txt" 2>&1 || cat "$O/browser-$2.txt"; }
desk() { ( cd /; MINDTIDE_OFFSCREEN=1 MINDTIDE_SPOTS=$HERE/spots.json MINDTIDE_SHOTS=$1 RUST_LOG=warn NO_COLOR=1 timeout 200 "$D/mindtide" ) > "$O/desktop-$2.txt" 2>&1; grep -q "SPOT average" "$O/desktop-$2.txt" || { echo "desktop $2 did not finish"; tail -5 "$O/desktop-$2.txt"; }; }
[ -n "$DESK_ONLY" ] || web "$O/browser" 1; desk "$O/desktop" 1; [ -n "$DESK_ONLY" ] && exit; desk "" 2; web "" 2
paste <(grep -h ^SPOT "$O/browser-1.txt") <(grep -h ^SPOT "$O/desktop-1.txt"); echo; paste <(grep -h ^SPOT "$O/browser-2.txt") <(grep -h ^SPOT "$O/desktop-2.txt")
