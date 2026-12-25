#!/bin/bash
# shoot.sh <area> <view numbers...>: native photos, then a sheet of the chosen ones
cd "$(dirname "$(readlink -f "$0")")/../.."; mkdir -p target/night; area=$1; shift
source ~/.cargo/env; cargo build --features autotest 2>&1 | grep -E '^(warning|error)|-->'
rm -f target/shots/photo-$area/*.png target/shots/photo-$area/few.jpg
scripts/mt photo $area $SET > target/night/photo.log 2>&1
grep -A12 -E 'ERROR|WARN|panick' target/night/photo.log | grep -v XSETT | cut -c1-600 | head -${LINES_MAX:-14}
if grep -q "failed to process" target/night/photo.log; then echo BROKEN SHADER; exit 1; fi
f=(); for n in "$@"; do f+=(target/shots/photo-$area/$n*.png); done
magick montage "${f[@]}" -tile 2x -geometry 960x540+4+4 target/shots/photo-$area/few.jpg
