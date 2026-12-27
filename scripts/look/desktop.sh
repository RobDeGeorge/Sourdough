#!/bin/bash
# desktop.sh: uses the desktop game as a player would, on a screen that is not there, and takes a picture of
# every panel into target/seen/. With a server, notes, passcode and settings of its own: nobody's are touched.
# `scripts/mt spare cargo build` first; then: scripts/mt turn --rank 1 --need 3500 scripts/look/desktop.sh
[ -n "${ON_SCREEN:-}" ] || ON_SCREEN=1 exec xvfb-run -a -s '-screen 0 1280x720x24' "$0" "$@"
cd "$(dirname "$(readlink -f "$0")")/../.."
OUT=$PWD/target/seen; rm -rf "$OUT"; mkdir -p "$OUT/own/notes" "$OUT/own/talk" "$OUT/own/preview" "$OUT/config"
PORT=${TEST_PORT:-8817}; echo open-sesame > "$OUT/own/passcode"
SERVER=/home/kora/Dropbox/Oasis/_MyServer/_Mindtide/server.py
cat > "$OUT/own/notes/1.json" <<'N'
{"id": 1, "text": "An invented note: this step is a little too high.", "area": "twinmoon_cove", "near": "dock", "pos": [-2, 2.8, -13.5], "target": [0, 4, 6], "mode": "Walk", "hour": 19.2, "left_iso": "2026-12-20T18:00:00Z", "done": false, "replies": [{"who": "nobody", "text": "An invented answer."}]}
N
PORT=$PORT MINDTIDE_DIR=$PWD MINDTIDE_NOTES=$OUT/own/notes MINDTIDE_TALK=$OUT/own/talk MINDTIDE_PREVIEW=$OUT/own/preview \
  MINDTIDE_PASSCODE=$OUT/own/passcode python3 "$SERVER" >"$OUT/server.log" 2>&1 & SERVED=$!
play() { XDG_CONFIG_HOME=$OUT/config MINDTIDE_SERVER=http://127.0.0.1:$PORT XDG_STATE_HOME=$OUT/state BEVY_ASSET_ROOT=$PWD RUST_LOG=${RUST_LOG:-warn} "${GAME:-target/debug/mindtide}" >>"$OUT/game.log" 2>&1 & GAME_IS=$!; }
trap 'kill $GAME_IS $SERVED 2>/dev/null' EXIT
shot() { sleep "${2:-0.6}"; import -window root "$OUT/$1.png"; }
key() { for k in "$@"; do xdotool key --clearmodifiers "$k"; sleep 0.25; done; }
say() { xdotool type --delay 40 -- "$1"; sleep 0.3; }
window() { for _ in $(seq 60); do W=$(xdotool search --name '^Mindtide$' 2>/dev/null | head -1); [ -n "$W" ] && break; sleep 0.5; done; xdotool windowfocus "$W"; }
began=$(date +%s%N); since() { echo "$(( ($(date +%s%N) - began) / 1000000 )) ms: $1"; }
colours() { import -window root "$OUT/now.png"; magick "$OUT/now.png" -unique-colors txt:- | wc -l; }
play; window; since "a window"
for _ in $(seq 100); do [ "$(colours)" -gt 3 ] && break; sleep 0.05; done; since "something in it"; shot 00-loading 0.1
for _ in $(seq 180); do [ "$(colours)" -gt 5000 ] && break; sleep 0.5; done; since "the world"
shot 01-playing 3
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
say "wrong"; key Return; sleep 1.5; shot 16b-refused; say "open-sesame"; key Return; sleep 2; say "hello from a test"; key Return; shot 17-told 2.5
key Escape; echo '{"id": 900, "who": "claude", "kind": "said", "text": "An invented **answer** on the screen.", "at_iso": "'"$(date -u +%Y-%m-%dT%H:%M:%SZ)"'"}' >> "$OUT/own/talk/talk.jsonl"
shot 18-answer 3
key b; shot 19-board-by-key 1.5
key 5; sleep 1; xdotool mousemove "${PICTURE_AT:-600}" "${PICTURE_AT_Y:-300}"; shot 19b-notes
key Escape
kill $SERVED; key Escape p; shot 20-no-compass
key t; say "note while nobody is home"; key Return; shot 21-server-away 5
key Escape F11; shot 22-full 1.5
key n F10; sleep 3; if kill -0 $GAME_IS 2>/dev/null; then echo "FAIL  F10 did not end it"; else wait $GAME_IS; echo "F10 ended it, with $?"; fi
ls -l "$OUT/config/mindtide"; grep -c open-sesame "$OUT/config/mindtide/player-key"; grep -rl open-sesame "$OUT" | grep -v "own/passcode\|player-key"
cat "$OUT/config/mindtide/settings.json"; ls "$OUT/own/notes" "$OUT/own/talk"
grep -vE "^\s*$" "$OUT/game.log" | sort | uniq -c | sort -rn | head -20
