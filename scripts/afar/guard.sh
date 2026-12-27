#!/bin/bash
# guard.sh <hottest, or 0> <least free GB> <folder whose pictures are told, or -> <command ...>
# Runs on zion or rhea, as mindtide, around everything we do there. The machine is the owner's: while a game runs
# or the owner has said BUSY (~/.hold, from kora) the command stands still, and also while the card is too hot. It is
# ended when the disk runs low or kora is gone. Lines that begin with @@ are for kora: scripts/afar/afar.py.
[ "$(whoami)" = mindtide ] || { echo "@@refused not mindtide but $(whoami)"; exit 77; }
hot=$1 least=$2 pics=$3; shift 3
heat() { nvidia-smi --query-gpu=temperature.gpu --format=csv,noheader,nounits 2>/dev/null | head -1 | cut -d. -f1; }
room() { df --output=avail -BG ~ | tail -1 | tr -dc 0-9; }
# BESIDE=1: whoever measures has said that a build may run beside it. The owner's own game counts all the same.
unseen() { # started under xvfb-run, on a screen that nobody sees: a measurement, nobody plays
  local p=$1; while [ -n "$p" ] && [ "$p" -gt 1 ]; do [ "$(ps -o comm= -p "$p")" != xvfb-run ] || return 0; p=$(ps -o ppid= -p "$p" | tr -d ' '); done; return 1
}
game() { # whoever else has a game open: the owner, or zion's Claude measuring, which our work would spoil
  local pid name
  while read -r pid name; do [ -n "${BESIDE:-}" ] && unseen "$pid" || { echo "$name"; return; }; done < <(ps -eo user:32=,pid=,comm=,args= | awk '$1 != "mindtide" && ($3 == "mindtide" || $3 ~ /^gamescope/ || $3 == "wineserver" || $3 ~ /^(retroarch|dolphin-emu|pcsx2|rpcs3)/ || $0 ~ /steamapps\/common\/|[^ ]\.exe( |$)|net\.minecraft/) {print $2, $3}')
}
taken() { local g; g=$(game); if [ -n "$g" ]; then echo "a game runs: $g"; elif [ -e ~/.hold ]; then cat ~/.hold
  elif [ -z "${BESIDE:-}" ] && [ -n "$(find /tmp/mindtide-measuring -mmin -180 2>/dev/null)" ]; then echo "somebody measures here"; fi; } # that file is theirs: touch it before a series, remove it after
if [ "$1" = --look ]; then
  t=$(taken); echo "@@free ${t:-yes}"; echo "@@temp $(heat)"; echo "@@room $(room)"; exit 0
fi
why=$(taken); [ -z "$why" ] || { echo "@@busy $why"; exit 75; }
[ "$(room)" -ge "$least" ] || { echo "@@refused only $(room) GB of disk left, $least must stay"; exit 78; }
setsid "$@" & job=$!; parent=$PPID; held=""; told=""; n=0
all() { pkill "$1" -s $job; } # the whole session: some programs, timeout for one, make a group of their own
over() { trap - EXIT; all -TERM; all -CONT; sleep 2; all -KILL; }
trap 'over; exit 143' HUP INT TERM; trap over EXIT
while kill -0 $job 2>/dev/null; do
  t=$(heat); why=$(taken)
  if [ -z "$why" ] && [ "$hot" -gt 0 ] && [ -n "$t" ]; then
    if [ "$t" -ge "$hot" ]; then why="$t C, too hot"; elif [[ "$held" == *hot* ]] && [ "$t" -gt $((hot - 12)) ]; then why=$held; fi
  fi
  if [ -n "$why" ] && [ -z "$held" ]; then all -STOP; echo "@@waiting $why"
  elif [ -z "$why" ] && [ -n "$held" ]; then all -CONT; echo "@@working"; fi
  held=$why
  [ $((n++ % 5)) = 0 ] && [ -n "$t" ] && echo "@@temp $t"
  if [ "$(room)" -lt "$least" ]; then echo "@@refused the disk runs low, so this was ended: $(room) GB left"; over; exit 78; fi
  [ "$(ps -o ppid= -p $$ | tr -d ' ')" = "$parent" ] || { over; exit 143; } # kora is gone
  if [ "$pics" != - ]; then # finished pictures: the newest that has not grown for two seconds
    new=$(find "$pics" -maxdepth 2 \( -name '*.png' -o -name '*.jpg' \) -newermt '-1 day' -not -newermt '-2 seconds' -printf '%T@ %p\n' 2>/dev/null | sort -n | tail -1)
    [ -z "$new" ] || [ "$new" = "$told" ] || { echo "@@picture ${new#* }"; told=$new; }
  fi
  sleep 1
done
wait $job; code=$?; trap - EXIT; exit $code
