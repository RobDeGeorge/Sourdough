#!/bin/bash
# night pictures of the ship: the lamp from six places, then a flight with the jets
cd "$(dirname "$(readlink -f "$0")")/../.."; mkdir -p target/night; [ -f ~/.cargo/env ] && source ~/.cargo/env
export MINDTIDE_ON=ship_lamp
scripts/mt photo twinmoon_cove shiplamp > target/night/photo.log 2>&1; echo "photos $?"
for h in ${HOURS:-22 14}; do
  out=target/shots/jets-$h; rm -rf $out; mkdir -p $out
  MINDTIDE_HOUR=$h MINDTIDE_AREA=twinmoon_cove MINDTIDE_ROUTE=tests/looks/ship_jets.json MINDTIDE_SHOTS=$out RUST_LOG=warn timeout 240 xvfb-run -a -s '-screen 0 1280x720x24' cargo run -q --features autotest > target/night/jets-$h.log 2>&1; echo "flight at $h: $?"
done
grep -h "failed to process\|panicked\|ERROR" -A6 target/night/photo.log target/night/jets-*.log | cut -c1-500 | head -20
