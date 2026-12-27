#!/bin/bash
# Every sound as the browser makes it and as the desktop does, side by side: scripts/look/sounds/run.sh
# Nothing is played, and no graphics card is used. About five minutes.
set -e
cd "$(dirname "$0")"; top=$(realpath ../../..); out=$top/target/sounds; mkdir -p "$out/web" "$out/desk"
CARGO_TARGET_DIR=$out/build "$top/scripts/mt" spare cargo build --release --manifest-path "$PWD/Cargo.toml"
"$out/build/release/sounds" "$out/desk"
python3 record.py "$top/web/sound.js" "$out/web"
cd "$out" && python3 "$top/scripts/look/sounds/beside.py"
