#!/bin/bash
# pictures of the jets: a flight, by night and by day
cd "$(dirname "$(readlink -f "$0")")/../.."; mkdir -p target/night; [ -f ~/.cargo/env ] && source ~/.cargo/env

for h in ${HOURS:-22 14}; do
  out=target/shots/jets-$h; rm -rf $out; mkdir -p $out
  MINDTIDE_HOUR=$h MINDTIDE_AREA=twinmoon_cove MINDTIDE_ROUTE=tests/looks/ship_jets.json MINDTIDE_SHOTS=$out RUST_LOG=warn timeout 240 xvfb-run -a -s '-screen 0 1280x720x24' cargo run -q --features autotest > target/night/jets-$h.log 2>&1; echo "flight at $h: $?"
done
grep -h "failed to process\|panicked\|ERROR" -A6 target/night/jets-*.log | cut -c1-500 | head -20
