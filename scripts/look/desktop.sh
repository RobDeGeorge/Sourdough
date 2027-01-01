#!/bin/bash
# desktop.sh: uses the desktop game as a player would, on a screen that is not there, and takes a picture of
# every panel into target/seen/. With a server, notes and settings of its own: nobody's are touched.
# `scripts/mt spare cargo build` first; then: scripts/mt turn --rank 1 --need 3500 scripts/look/desktop.sh
[ -n "${ON_SCREEN:-}" ] || ON_SCREEN=1 exec xvfb-run -a -s "-screen 0 ${SCREEN:-1280x720}x24" "$0" "$@"
cd "$(dirname "$(readlink -f "$0")")/../.."
OUT=$PWD/target/seen; rm -rf "$OUT"; mkdir -p "$OUT/own/notes" "$OUT/own/talk" "$OUT/own/preview" "$OUT/config"
PORT=${TEST_PORT:-8817}
SERVER=/home/kora/Dropbox/Oasis/_MyServer/_Mindtide/server.py
cat > "$OUT/own/notes/1.json" <<'N'
{"id": 1, "text": "An invented note: this step is a little too high.", "area": "twinmoon_cove", "near": "dock", "pos": [-2, 2.8, -13.5], "target": [0, 4, 6], "mode": "Walk", "hour": 19.2, "left_iso": "2026-12-20T18:00:00Z", "done": false, "replies": [{"who": "nobody", "text": "An invented answer."}]}
N
PORT=$PORT MINDTIDE_DIR=$PWD MINDTIDE_NOTES=$OUT/own/notes MINDTIDE_TALK=$OUT/own/talk MINDTIDE_PREVIEW=$OUT/own/preview \
  python3 "$SERVER" >"$OUT/server.log" 2>&1 & SERVED=$!
# For the weather and the sounds it is somebody who has played before: else the character page has the keys first.
if [[ "${1:-}" =~ ^(weather|nature|arrive)$ ]]; then mkdir -p "$OUT/config/mindtide"; echo '{"someone": {"made": true, "name": "Wren", "head": "sailor"}, "hour": 11.0}' > "$OUT/config/mindtide/settings.json"; fi
# Its own cache for the card's programs too, so that the first start is truly a first.
play() { MESA_SHADER_CACHE_DIR=$OUT/cache __GL_SHADER_DISK_CACHE_PATH=$OUT/cache XDG_CACHE_HOME=$OUT/cache XDG_CONFIG_HOME=$OUT/config MINDTIDE_SERVER=http://127.0.0.1:$PORT XDG_STATE_HOME=$OUT/state BEVY_ASSET_ROOT=${ASSETS_AT:-$PWD} RUST_LOG=${RUST_LOG:-warn,mindtide=info} "${GAME:-target/debug/mindtide}" $GAME_ARGS >>"$OUT/game.log" 2>&1 & GAME_IS=$!; }
scripts/look/little_wm.py > "$OUT/wm.log" 2>&1 & MANAGER=$!
trap 'kill $GAME_IS $SERVED $MANAGER 2>/dev/null' EXIT
sleep 0.5; scripts/look/wide.sh || exit 1
shot() { sleep "${2:-0.6}"; import -window root "$OUT/$1.png"; }
key() { for k in "$@"; do xdotool key --clearmodifiers "$k"; sleep 0.25; done; }
say() { xdotool type --delay 40 -- "$1"; sleep 0.3; }
window() { for _ in $(seq 60); do W=$(xdotool search --name '^(Sourdough|Mindtide)$' 2>/dev/null | head -1); [ -n "$W" ] && break; sleep 0.5; done; xdotool windowfocus "$W"; }
began=$(date +%s%N); since() { echo "$(( ($(date +%s%N) - began) / 1000000 )) ms: $1"; }
colours() { import -window root "$OUT/now.png"; magick "$OUT/now.png" -unique-colors txt:- | wc -l; }
# Not until the game itself says so: the loader too can look like many colours for a moment.
ups=0; world() { ups=$((ups + 1)); for _ in $(seq 900); do [ "$(grep -c 'start: all can be drawn' "$OUT/game.log")" -ge $ups ] && break; sleep 0.1; done
  [ "$(grep -c 'start: all can be drawn' "$OUT/game.log")" -ge $ups ] || echo "FAIL  the world never came"; sleep 0.3; }
# FILM=1: the start as a film, ten pictures a second, to see whether something shows that should not.
[ -z "${FILM:-}" ] || ffmpeg -loglevel error -f x11grab -framerate 10 -video_size "${SCREEN:-1280x720}" -i "$DISPLAY" -t 60 -vf scale=320:-1 "$OUT/film-%03d.png" >/dev/null 2>&1 & FILMING=$!
echo "PROGRAM $(realpath "${GAME:-target/debug/mindtide}") sha $(sha256sum "${GAME:-target/debug/mindtide}" | cut -c1-12)" | tee "$OUT/game.log"
play; window; since "a window"
for _ in $(seq 100); do [ "$(colours)" -gt 3 ] && break; sleep 0.05; done; since "something in it"; shot 00-loading 0.1
world; since "the world"
[ -z "${FILM:-}" ] || { sleep 1; pkill -P $FILMING; }
shot 01-playing 3
if [ "${1:-}" = starts ]; then
  for n in 2 3; do key F10; wait $GAME_IS; began=$(date +%s%N); play; window
    world; since "the world, start $n"; done
  key F10; exit
fi
# How loud it is, recorded from the made-up card CARD_NAME: under the menu, and at each place of the slider.
if [ "${1:-}" = loud ]; then
  level() { sleep 1; timeout 5 parec -d "$CARD_NAME.monitor" --format=s16le --rate=48000 --channels=2 > "$OUT/heard.raw"; echo "$1: $(ffmpeg -hide_banner -f s16le -ar 48000 -ac 2 -i "$OUT/heard.raw" -af volumedetect -f null - 2>&1 | grep -oE '(mean|max)_volume.*' | tr '\n' ' ')"; }
  key t; say "tp dock"; key Return Escape; sleep 2; level "70, playing"
  key Escape; level "70, menu open"; key Escape; level "70, playing again"; key t; level "70, typing"; key Escape
  for v in 100 35 0 70; do key t; say "volume $v"; key Return Escape; level "$v, playing"; done; key F10; exit
fi
# The weather asked for at the console, by keys: a picture every three seconds while it changes. It takes about twenty.
if [ "${1:-}" = weather ]; then
  tell() { key t; for w in "$@"; do say "$w"; key Return; done; key Escape; }
  shot 70-start; tell "time 11" "tp dock" "weather clear"; sleep 24; shot 70-clear
  for kind in ${2:-rain fog wind clouds clear}; do
    tell "weather $kind"
    for n in 1 2 3 4 5 6 7 8; do shot "72-$kind-$n" 2.6; done; done
  tell "weather rain" "tp hearth"; sleep 24; shot 74-hearth; tell "tp porch"; shot 74-porch 2
  tell "tp 19.97 6.7 32.25 north"; shot 74-room 3; tell "tp -16 4.2 180 east"; shot 74-cave 4
  # On foot out of the cave into the rain and back in.
  xdotool keydown w; for n in 1 2 3 4 5 6; do shot "75-out-$n" 1; done; xdotool keyup w; xdotool keydown s; for n in 1 2 3 4 5 6; do shot "76-in-$n" 1; done; xdotool keyup s
  tell "tp dock"; key m; shot 77-build 1.5; key m; shot 77-build-left 1.5
  tell "fps"; tell "fps off"; shot 78-fps-off; tell "fps on"; key h; shot 78-h 1; key h; shot 78-h-again 1; key Escape 2; shot 78-settings 1; key Escape
  tell "weather auto" "weather snow"; key t; shot 79-words; key Escape F10; wait $GAME_IS; echo "F10: $?"; cat "$OUT/config/mindtide/settings.json" | tr ',' '\n' | grep fps; exit
fi
# The nature sounds in the running game, into the made-up card CARD_NAME: what is heard at each place, and the sound's load
# from the log (MINDTIDE_SOUND_LOAD=1), also while the world loads.
if [ "${1:-}" = nature ]; then
  tell() { key t; for w in "$@"; do say "$w"; key Return; done; key Escape; }
  heard() { echo "mark $1" >> "$OUT/game.log"; timeout "${2:-5}" parec -d "$CARD_NAME.monitor" --format=s16le --rate=48000 --channels=2 > "$OUT/heard-$1.raw"
    echo "$1: $(ffmpeg -hide_banner -f s16le -ar 48000 -ac 2 -i "$OUT/heard-$1.raw" -af volumedetect -f null - 2>&1 | grep -oE '(mean|max)_volume.*' | tr '\n' ' ')"; }
  tell "time 11" "weather clear" "sound sea 0" "tp dock"; sleep 22; heard clear
  xdotool keydown w; heard walk 4; xdotool keyup w
  tell "weather rain"; sleep 22; heard rain; tell "tp hearth"; sleep 2; heard fire-in-rain; tell "tp 19.97 6.7 32.25 north"; sleep 2; heard house; tell "tp -16 4.2 180 east"; sleep 2; heard cave
  xdotool keydown w; heard walk-out 6; xdotool keyup w; shot 80-out
  key F10; wait $GAME_IS; echo "F10: $?"; exit
fi
# Arriving at the camp fire in the rain, five times with the new sounds and five times with the old, by turns.
if [ "${1:-}" = arrive ]; then
  tell() { key t; for w in "$@"; do say "$w"; key Return; done; key Escape; }
  key t; say "time 11"; shot 80-typed; key Return; say "weather rain"; key Return Escape; sleep 24; shot 80-rain
  for n in 1 2 3 4 5; do for how in new old; do
    echo "mark between" >> "$OUT/game.log"; tell "tp dock" "sound $how"; [ $n$how = 1new ] && shot 81-word; sleep 4
    key t; say "tp hearth"; echo "mark $how" >> "$OUT/game.log"; key Return Escape; sleep 5; [ $n = 1 ] && shot 82-fire-$how; done; done
  key F10; wait $GAME_IS; echo "F10: $?"; exit
fi
# How long it takes to be really gone, each way of leaving; with CARD the sound card is pulled out first.
if [ "${1:-}" = leave ]; then
  gone() { local t; t=$(date +%s%N); "${@:2}"; for _ in $(seq 200); do kill -0 $GAME_IS 2>/dev/null || break; sleep 0.05; done
    if kill -0 $GAME_IS 2>/dev/null; then echo "FAIL  $1: still there after 10 s"; kill -9 $GAME_IS; wait $GAME_IS; else wait $GAME_IS; echo "$1: exit $?, gone after $(( ($(date +%s%N) - t) / 1000000 )) ms"; fi; }
  pull() { [ -z "${CARD:-}" ] || { pactl unload-module "$CARD"; CARD=; sleep "${PULLED:-1}"; }; }
  how=${2:-f10}; pull
  case $how in
    f10) gone "F10" xdotool key F10 ;;
    menu) key Escape; shot 60-menu; key Up; shot 61-menu-last; gone "by the menu" key Return ;;
    close) gone "window closed" scripts/look/close_window.py "$W" ;;
  esac; exit
fi
# Long pages, what is held down, and quick keys, over the whole of a large screen.
if [ "${1:-}" = held ]; then
  key Escape 3; shot 60-keys; xdotool keydown Down; sleep 1; xdotool keyup Down; shot 61-keys-below; xdotool keydown Up; sleep 1; xdotool keyup Up; shot 62-keys-top-again
  key 2; shot 63-settings; xdotool keydown Right; sleep 1.5; xdotool keyup Right; shot 64-held-right; key Escape; sleep 0.5
  key t; sleep 1; say "help"; key Return; shot 65-console; key Escape; sleep 0.5; key n; sleep 1; shot 66-note; key Escape; sleep 0.5
  key t; sleep 1; xdotool key Escape n; sleep 1.5; shot 67-note-in-haste; key Escape
  key F10; wait $GAME_IS; echo "F10: $?"; exit
fi
if [ "${1:-}" = size ]; then
  wide() { echo "$1: $(xdotool getwindowgeometry "$W" | tail -1)"; }
  wide "started ${GAME_ARGS:-as a window}"; key Escape; shot 50-menu; key 3; shot 51-keys; xdotool keydown Down; sleep 1; xdotool keyup Down; shot 52-keys-below; key Escape
  # The first console of a start, thirty pictures a second: none of them may be black.
  [ -z "${FILM:-}" ] || { ffmpeg -loglevel error -f x11grab -framerate 30 -video_size "${SCREEN:-1280x720}" -i "$DISPLAY" -t 3 -vf scale=320:-1 "$OUT/first-%03d.png" >/dev/null 2>&1 & sleep 1; }
  key t; sleep 2.5; say "help"; key Return; shot 53-console; key Escape; sleep 0.5; key n; sleep 1; shot 54-note; key Escape; sleep 0.5
  # The same in haste: both keys may come in one picture.
  key t; sleep 1; xdotool key Escape n; sleep 1.5; shot 54-note-in-haste; key Escape
  key F11; sleep 1.5; wide "F11"; shot 55-window; key F11; sleep 1.5; wide "F11 again"; shot 56-full; key F10; wait $GAME_IS; echo "F10: $?"
  GAME_ARGS=; play; window; world; wide "next start, without --full"; shot 57-next-start; key F10; wait $GAME_IS; cat "$OUT/wm.log"; exit
fi
if [ "${1:-}" = more ]; then
  key t; say "tp porch"; key Return Escape; shot 30-porch 1.5
  key e; shot 31-talking 1; key e; shot 32-next; key Escape; shot 33-after
  turned() { key t; say "pos"; key Return; sleep 0.3; import -window root "$OUT/33-sens-$1.png"; key Escape; sleep 0.3; }
  push() { xdotool mousemove_relative 3 0; sleep 0.2; for _ in $(seq 40); do xdotool mousemove_relative 3 0; sleep 0.02; done; sleep 0.4; }
  turned 1; push; turned 2; key t; say "sens 2"; key Return Escape; sleep 0.3; push; turned 3
  key t; say "note seen from the porch"; key Return; sleep 3; key Escape
  key t; say "tp hearth"; key Return Escape; shot 33a-hearth 1.5; key t; say "tp dock"; key Return Escape; sleep 1
  key b 5; sleep 1.5; xdotool mousemove 411 268; sleep 0.3; shot 34-over-picture; xdotool click 1; shot 35-picture 2
  key Escape; shot 36-back-on-notes 1; xdotool mousemove 324 268; sleep 0.3; xdotool click 1; shot 37-went-there 1.5
  key c; shot 38-bookmark 1; tail -n 3 "$OUT/server.log"
  key Caps_Lock; xdotool keydown space; sleep 1; xdotool keyup space; shot 39-flying; key Caps_Lock
  xdotool windowfocus "$(xdotool search --maxdepth 0 '' | head -1)"; shot 40-focus-lost 1; xdotool windowfocus "$W"; key Escape
  key F10; wait $GAME_IS; echo "F10: $?"; kill $SERVED
  # A new version, from a server that knows nothing else.
  mkdir -p "$OUT/new/desktop"; echo '{"version": "8", "what": "An invented novelty"}' > "$OUT/new/desktop/version.json"
  python3 -m http.server -d "$OUT/new" "$PORT" >/dev/null 2>&1 & SERVED=$!
  export MINDTIDE_VERSION=7; sleep 1; play; window; world; key t; say "tp porch"; key Return Escape; shot 43-offer 1
  key y; wait $GAME_IS; echo "Y: $? (75 is right)"; cat "$OUT/config/mindtide/back.json"; echo
  MINDTIDE_VERSION=8; play; window; world; shot 44-same-spot; ls "$OUT/config/mindtide"
  key F10; wait $GAME_IS; echo "F10: $?"; exit
fi
key Escape; shot 02-menu
key 2; shot 03-settings
key Down Right Right Right Down Down Left Left Left Left; shot 04-settings-moved 1.5
key 3; shot 05-keys
key 4; shot 06-board 1.5
key 5; shot 07-notes 1.5
key Escape bracketright bracketright; shot 08-later 2
key t; shot 09-console
say "help"; key Return; shot 10-help
say "tp do"; key Tab; shot 11-tab
key Return; sleep 1; say "tp nowhere"; key Return; say "pos"; key Return; shot 12-dock
key Escape; shot 13-by-the-stake 1
xdotool mousemove_relative -- 0 260; shot 13b-stake 0.8; xdotool mousemove_relative -- 0 -260; sleep 0.5
key n; sleep 0.4; say "A note with"; key shift+Return; say "two lines, left by a test."; shot 14-note
key Return; shot 15-left 1.5
key Return; sleep 0.4; shot 16-claude
say "hello from a test"; key Return; shot 17-told 2.5
key Escape; echo '{"id": 900, "who": "claude", "kind": "said", "text": "An invented **answer** on the screen.", "at_iso": "'"$(date -u +%Y-%m-%dT%H:%M:%SZ)"'"}' >> "$OUT/own/talk/talk.jsonl"
shot 18-answer 3
key b; shot 19-board-by-key 1.5
key 5; sleep 1; xdotool mousemove "${PICTURE_AT:-600}" "${PICTURE_AT_Y:-300}"; shot 19b-notes
key Escape
kill $SERVED; key Escape p; shot 20-no-compass
key t; say "note while nobody is home"; key Return; shot 21-server-away 5
key Escape F11; shot 22-full 1.5
key n F10; sleep 3; if kill -0 $GAME_IS 2>/dev/null; then echo "FAIL  F10 did not end it"; else wait $GAME_IS; echo "F10 ended it, with $?"; fi
ls -l "$OUT/config/mindtide"
cat "$OUT/config/mindtide/settings.json"; ls "$OUT/own/notes" "$OUT/own/talk"
grep -vE "^\s*$" "$OUT/game.log" | sort | uniq -c | sort -rn | head -20
