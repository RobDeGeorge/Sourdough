#!/usr/bin/env bash
# elsewhere.sh <game folder> <commit> <new folder for the result>: on a computer that is not kora, runs the unit tests and
# builds the program that walks, and writes down what it was made from. On kora, in the folder of that commit:
#   scripts/mt quick walks --dist <that folder>
# takes the unit tests from here and only walks. Nothing is believed by its label: kora works out the same two numbers from git.
# <game folder> must hold the whole commit, assets too, or the tests do not count there (the program does).
set -euo pipefail
# Files of a folder and what is in them, in one number. Packed twins (.gz) are no part of a commit.
number() { ( cd "$1"; shift; find "$@" -type f ! -name '*.gz' ! -name '*.gz.new' -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum | cut -c1-64 ); }
PROGRAM=(src vendor assets/areas/index.json Cargo.toml Cargo.lock) ALL=(src vendor assets web tests Cargo.toml Cargo.lock)
if [ "${1:-}" = --number ]; then # for kora: folder, program|all
  if [ "$3" = all ]; then number "$2" "${ALL[@]}"; else number "$2" "${PROGRAM[@]}"; fi; exit
fi
# The players' program must not tell in whose folder it was made, or no two computers would ever make the same one.
flags() { echo "--remap-path-prefix=$PWD=/mindtide --remap-path-prefix=$HOME/.cargo=/cargo --remap-path-prefix=${CARGO_TARGET_DIR:-$PWD/target}=/target"; }
if [ "${1:-}" = --flags ]; then flags; exit; fi # for kora
release=""; if [ "${1:-}" = --release ]; then release=1; shift; fi # the program for players, for `scripts/mt speed --dist`; no tests
from=$(readlink -f "${1:?elsewhere.sh <game folder> <commit> <new folder>}") commit=${2:?which commit is it} to=$(realpath -m "${3:?a new folder for the result}")
[[ "$commit" =~ ^[0-9a-f]{7,40}$ ]] || { echo "not a commit: $commit"; exit 1; }
[ ! -e "$to" ] || { echo "$to is there already"; exit 1; }
cd "$from"
# cargo goes by the time of a file: unpacked anew with old times, changed files would pass for built.
find src assets Cargo.toml Cargo.lock -type f -exec touch {} +
before=$(number . "${ALL[@]}") made=$(number . "${PROGRAM[@]}")
if [ -n "$release" ]; then
  # x11-dl writes into the program which X11 parts are installed where it is built. kora has them all; zion lacks this one,
  # which the game never uses, and that alone made its program another one than kora's.
  if ! pkg-config --exists xpresent; then
    pc=$HOME/.guard/pkgconfig; mkdir -p "$pc"
    printf 'libdir=/usr/lib\nName: Xpresent\nDescription: as on kora\nVersion: 1\n' >"$pc/xpresent.pc"
    export PKG_CONFIG_PATH=$pc
  fi
  RUSTFLAGS=$(flags) nice cargo build --locked --release
  [ "$(number . "${PROGRAM[@]}")" = "$made" ] || { echo "files changed while it was built: once more"; exit 1; }
  mkdir -p "$to.part"; cp "${CARGO_TARGET_DIR:-target}/release/mindtide" "$to.part/mindtide"
  printf '%s\n' "commit $commit" "program $made" "features none, release" "paths the same everywhere" "$(rustc --version)" "glibc $(ldd --version | head -1 | grep -oE '[0-9]+\.[0-9]+$')" "on $(uname -n), $(date '+%F %T')" >"$to.part/what.txt"
  ( cd "$to.part"; sha256sum mindtide what.txt >sums.txt ); mv "$to.part" "$to"; cat "$to/what.txt"; exit
fi
log=$(mktemp); trap 'rm -f "$log"' EXIT
tests="failed"
if nice cargo test --locked --features autotest 2>&1 | tee "$log"; then
  tests=$(awk '/^test result: ok/ {n += $4} END {print n + 0}' "$log")" passed"
fi
nice cargo build --locked --features autotest
[ "$(number . "${ALL[@]}")" = "$before" ] || { echo "files changed while it was built: once more"; exit 1; }
mkdir -p "$to.part"; cp "${CARGO_TARGET_DIR:-target}/debug/mindtide" "$to.part/mindtide"; cp "$log" "$to.part/tests.log"
cat >"$to.part/what.txt" <<X
commit $commit
program $made
tests $tests, of $before
features autotest, debug
$(rustc --version)
glibc $(ldd --version | head -1 | grep -oE '[0-9]+\.[0-9]+$')
on $(uname -n), $(date '+%F %T')
X
( cd "$to.part"; sha256sum mindtide tests.log what.txt >sums.txt ); mv "$to.part" "$to"
cat "$to/what.txt"
