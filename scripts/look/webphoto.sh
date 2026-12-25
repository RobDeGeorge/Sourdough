#!/bin/bash
# webphoto.sh <area> [build]
[ -n "$MT_ALONE" ] || MT_ALONE=1 exec flock -o /home/kora/mindtide-board/.testing bash "$0" "$@"
cd "$(dirname "$(readlink -f "$0")")/../.."; mkdir -p target/night; [ "$2" = build ] && { scripts/mt web > target/night/web.log 2>&1 || { tail -30 target/night/web.log; exit 1; }; }
MINDTIDE_DIR=$PWD PORT=${TEST_PORT:-8801} python3 ~/Dropbox/Oasis/_MyServer/_Mindtide/server.py >/dev/null 2>&1 & P=$!
sleep 1; rm -rf target/shots/web-$1; timeout 200 node scripts/look/webphotos.mjs http://127.0.0.1:${TEST_PORT:-8801}/ tests/views/$1.json target/shots/web-$1 $1; kill $P
magick montage target/shots/web-$1/*.png -tile 2x -geometry 960x540+4+4 target/shots/web-$1/sheet.jpg
