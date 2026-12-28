#!/usr/bin/env bash
# Holds kora's side jobs still while its processor is hot: from 88 C on, until it is below 78.
# `mt spare` starts it, as the unit mt-cool; it ends by itself a minute after the last side job, and whatever
# ends it, systemd lets the jobs go on. The turn's own jobs (full check, measuring) are not in this slice.
set -uo pipefail
slice=$1 log=$2 hot=${HOT:-88} cool=${COOL:-78} most=${MOST:-600}
if [ -z "${SENSOR:-}" ]; then
  for d in /sys/class/hwmon/hwmon*; do [ "$(cat "$d/name" 2>/dev/null)" != k10temp ] || SENSOR=$d/temp1_input; done
fi
root=/sys/fs/cgroup$(systemctl --user show "$slice" -p ControlGroup --value)
[ "$root" != /sys/fs/cgroup ] || root=/sys/fs/cgroup$(systemctl --user show -p ControlGroup --value)/mindtide.slice/mindtide-spare.slice/$slice
jobs() { grep -q '^populated 1' "$root/cgroup.events" 2>/dev/null; }

held="" since=0 empty=0 times=0 still=0 top=0
let_go() { systemctl --user thaw "$slice"; held=""; still=$((still + SECONDS - since)); }
while :; do
  if jobs; then empty=0; else empty=$((empty + 1)); fi
  [ "$empty" -lt "${LINGER:-60}" ] || jobs || break
  t=$(cat "${SENSOR:-/none}" 2>/dev/null) || t=""
  if [[ "$t" =~ ^[0-9]+$ ]]; then t=$((t / 1000)); else
    # The processor slows down by itself when it must; jobs that stand still for ever would be worse.
    echo "<4>no temperature to be read (${SENSOR:-no k10temp}): nothing is held"; t=0
  fi
  [ "$t" -le "$top" ] || top=$t
  if [ -z "$held" ]; then
    if [ "$t" -ge "$hot" ] && jobs && systemctl --user freeze "$slice"; then held=1 since=$SECONDS times=$((times + 1)); fi
  elif [ "$t" -lt "$cool" ]; then let_go
  elif [ $((SECONDS - since)) -ge "$most" ]; then
    # Something else heats it. A build that stands still may keep others from building, so not for ever.
    echo "<4>$t C after $most s without the side jobs: they go on for a while"; let_go; sleep "${AGAIN:-60}"
  fi
  sleep 1
done
[ -z "$held" ] || let_go
[ "$times" = 0 ] || echo "$(date '+%F %H:%M') side jobs of $((SECONDS / 60)) min: held $times times, $still s together, hottest $top C" >>"$log"
