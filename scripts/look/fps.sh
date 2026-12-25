#!/bin/bash
# fps.sh [build]: one line of speeds per setting; env RUNS="SLOW=4,QUERY=..." separated by spaces
cd "$(dirname "$(readlink -f "$0")")/../.."; mkdir -p target/night; B=$1
for r in ${RUNS:-A=1}; do echo "== $r"; env UNCAPPED=1 ${r//,/ } timeout 150 bash scripts/look/webphoto.sh twinmoon_cove $B | grep -o "loaded in.*\|[0-9-]*[a-z]* [0-9]* fps\|LOG.*\|EXC.*" | sed 's/^[0-9]*-//; s/ fps//' | tr '\n' ' '; echo; B=; done
