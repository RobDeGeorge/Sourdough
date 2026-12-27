#!/bin/bash
# desktop.sh: builds the game for the desktop from this folder and puts everything it needs into
# target/desktop/mindtide-<commit>/, which can be copied anywhere and started with ./mindtide
# (--full: over the whole screen). Linux only. The program finds `assets` beside itself.
set -e
cd "$(dirname "$(readlink -f "$0")")/.."; source ~/.cargo/env
[ -z "$(git status --porcelain -- src assets Cargo.toml Cargo.lock)" ] || { echo "commit your work first"; exit 1; }
commit=$(git rev-parse --short HEAD); out=$PWD/target/desktop/mindtide-$commit
bin=${CARGO_TARGET_DIR:-target}/release/mindtide
# Nothing changed since it was built: no need to stand in line behind other builds.
[ -x "$bin" ] && [ -z "$(find src Cargo.toml Cargo.lock -newer "$bin" -print -quit)" ] || scripts/mt spare cargo build --release --locked
rm -rf "$out.new"; mkdir -p "$out.new"
cp "$bin" "$out.new/"
# Only what git holds: no leftovers, and not the packed copies for the web server.
git archive HEAD assets | tar -x -C "$out.new"
echo "$commit" > "$out.new/VERSION"
rm -rf "$out"; mv "$out.new" "$out"
du -sh "$out" | cut -f1; echo "$out"
