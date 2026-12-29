#!/usr/bin/env bash
# The desktop version on the island, to try beside the installed game: bash island.sh [cove]
# It lies in a folder of its own with `mindtide` and `assets/`, and is taken away by deleting that folder. The installed game
# is not touched. It uses the player's own settings and passcode, so notes left here arrive; it offers no new versions.
# With `cove` the same program opens the cove, to compare.
S=$(cd "$(dirname "$(readlink -f "$0")")" && pwd) || exit 1
[ -x "$S/mindtide" ] && [ -f "$S/assets/areas/island_cove/scene.glb" ] || { echo "the game or the island is missing in $S"; exit 1; }
missing=$(ldd "$S/mindtide" | awk '/not found/ {print $1}'); [ -z "$missing" ] || { echo "this computer lacks: $missing"; exit 1; }
# Both share the settings, so one at a time: the installed game's own lock.
data=${XDG_DATA_HOME:-$HOME/.local/share}/mindtide
if [ -d "$data" ]; then exec 9>>"$data/lock"; flock -n 9 || { echo "Sourdough is running already: close it first"; exit 1; }; fi
# The player's settings as they were before the first start here. The passcode stays where it is.
kept=${XDG_CONFIG_HOME:-$HOME/.config}/mindtide
if [ -d "$kept" ] && [ ! -e "$S/settings-before" ]; then
  mkdir "$S/settings-before.new" && find "$kept" -maxdepth 1 -type f -name '*.json' -exec cp -p {} "$S/settings-before.new/" \; && mv "$S/settings-before.new" "$S/settings-before" ||
    { echo "the settings could not be copied first, so nothing is started"; exit 1; }
fi
mkdir -p "$S/shaders"; [ ! -f "$S/last.log" ] || mv "$S/last.log" "$S/before.log"
unset MINDTIDE_VERSION MINDTIDE_ON MINDTIDE_OFF MINDTIDE_AREA; how=ON; [ "${1:-}" != cove ] || how=OFF
export "MINDTIDE_$how=island" MINDTIDE_SERVER=${MINDTIDE_SERVER_TRY:-http://192.168.0.165:8800} BEVY_ASSET_ROOT=$S
[ -n "${__GL_SHADER_DISK_CACHE_PATH:-}" ] || export __GL_SHADER_DISK_CACHE_PATH=$S/shaders __GL_SHADER_DISK_CACHE_SIZE=$((200 << 20))
cd "$S" && ./mindtide >"$S/last.log" 2>&1; code=$?
if grep -q "the island cannot open" "$S/last.log"; then echo "the cove opened instead:"; grep -m1 "the island cannot open" "$S/last.log"; fi
[ $code = 0 ] || echo "the game ended with $code; what it said is in $S/last.log"
exit $code
