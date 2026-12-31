#!/bin/bash
# guard.sh <hottest, or 0> <least free GB> <folder whose pictures are told, or -> <command ...>
# Runs on zion or rhea, as mindtide, around everything we do there. The machine is the owner's: the command stands still
# while a game runs, while the owner has said BUSY (~/.hold, from kora), while card or processor is too hot or does not say how
# hot it is, and when kora has not been heard for 40 seconds (~/.free, or HEARD, touched from there every 10). It is ended after ten
# minutes of BUSY or of a game, since what stands still keeps its memory; after five without kora; when the disk
# runs low or less than LOW (3) GB of memory are left, since zion has nothing to fall back on; and after LIMIT seconds of work, if that is set. Lines that begin with @@ are for kora: scripts/afar/afar.py.
[ "$(whoami)" = mindtide ] || { echo "@@refused not mindtide but $(whoami)"; exit 77; }
MEASURES=${MEASURES:-/tmp/mindtide-measuring}
hot=$1 least=$2 pics=$3; shift 3
heat() { # the hottest of card and processor: rhea's processor once stood at 100 C while its card had 54. If one does not say, neither do we
  local card cpu="" d f v; card=$(card)
  for d in "${SENSORS:-/sys/class/hwmon}"/hwmon*; do v=""; read -r v 2>/dev/null <"$d/name"; case "$v" in coretemp|k10temp) for f in "$d"/temp*_input; do
    v=""; read -r v 2>/dev/null <"$f"; [ -z "$v" ] || [ $((v / 1000)) -le "${cpu:-0}" ] || cpu=$((v / 1000)); done ;; esac; done
  [ -z "$card" ] || [ -z "$cpu" ] || echo $((card > cpu ? card : cpu))
}
card() { timeout -k 1 3 nvidia-smi --query-gpu=temperature.gpu --format=csv,noheader,nounits 2>/dev/null | head -1 | cut -d. -f1 | grep -xE '[0-9]+'; }
room() { df --output=avail -BG ~ | tail -1 | tr -dc 0-9; }
memory() { awk '/^MemAvailable/ {print int($2 / 1048576)}' "${MEMINFO:-/proc/meminfo}"; }
unheard() { echo $(($(date +%s) - $(stat -c %Y ~/"${HEARD:-.free}" 2>/dev/null || echo 0))); }
# Whoever measures can say that a build may run beside it: with BESIDE=1, or by a line "build-ok" in that file, which counts
# for KIND=build only, as long as it stands there. The owner's own game counts all the same.
beside() { [ -n "${BESIDE:-}" ] || { [ "${KIND:-}" = build ] && grep -qsx build-ok "$MEASURES"; }; }
unseen() { # started under xvfb-run, on a screen that nobody sees: a measurement, nobody plays
  local p=$1; while [ -n "$p" ] && [ "$p" -gt 1 ]; do [ "$(ps -o comm= -p "$p")" != xvfb-run ] || return 0; p=$(ps -o ppid= -p "$p" | tr -d ' '); done; return 1
}
game() { # whoever else has a game open: the owner, or zion's Claude measuring, which our work would spoil
  local pid name
  while read -r pid name; do beside && unseen "$pid" || { echo "$name"; return; }; done < <(ps -eo user:32=,pid=,comm=,args= | awk '$1 != "mindtide" && ($3 == "mindtide" || $3 ~ /^gamescope/ || $3 == "wineserver" || $3 ~ /^(retroarch|dolphin-emu|pcsx2|rpcs3)/ || $0 ~ /steamapps\/common\/|[^ ]\.exe( |$)|net\.minecraft/) {print $2, $3}')
}
taken() { local g; g=$(game); if [ -n "$g" ]; then echo "a game runs: $g"; elif [ -e ~/.hold ]; then cat ~/.hold
  elif ! beside && [ -n "$(find "$MEASURES" -mmin -180 2>/dev/null)" ]; then echo "somebody measures here"; fi; } # that file is theirs: touch it before a series, remove it after
if [ "$1" = --look ]; then
  t=$(taken); echo "@@free ${t:-yes}"; echo "@@temp $(heat)"; echo "@@room $(room)"; echo "@@memory $(memory)"; exit 0
fi
why=$(taken); [ -z "$why" ] || { echo "@@busy $why"; exit 75; }
[ "$(room)" -ge "$least" ] || { echo "@@refused only $(room) GB of disk left, $least must stay"; exit 78; }
# A build that ran the memory low is not to be back a second later, by whoever's hand: for half an hour none begins (30 December).
short=~/.memory-ran-low
if [ "${KIND:-}" = build ] && [ -n "$(find $short -mmin "-${AGAIN:-30}" 2>/dev/null)" ]; then
  echo "@@refused a build ran the memory low here at $(date -r $short +%H:%M): none begins for ${AGAIN:-30} minutes after that"; exit 78
fi
need=${NEED:-6}; ! beside || need=$((need > 12 ? need : 12))
[ "$(memory)" -ge $need ] || { echo "@@refused only $(memory) GB of memory free, $need are needed to begin"; exit 78; }
# NICE=0 is for measuring a game as it runs for the owner, with the machine taken by `alone`. All that stops us here stays.
setsid nice -n "${NICE:-10}" ${CORES:+taskset -c "$CORES"} "$@" & job=$!; parent=$PPID; held=""; since=0; worked=0; last=$SECONDS; told=""; n=0
all() { pkill "$1" -s $job; } # the whole session: some programs, timeout for one, make a group of their own
over() { trap - EXIT; all -TERM; all -CONT; sleep 2; all -KILL; }
trap 'over; exit 143' HUP INT TERM; trap over EXIT
while kill -0 $job 2>/dev/null; do
  # A game first: nothing that can hang comes before it.
  why=$(taken); far=$(unheard); t=""
  [ -n "$why" ] || [ "$far" -le 40 ] || why="kora is not heard"
  if [ -n "$why" ]; then all -STOP; else # before the card is asked, which can take three seconds
    t=$(heat)
    if [ "$hot" -gt 0 ]; then
      if [ -z "$t" ]; then why="card or processor does not say how hot it is"
      elif [ "$t" -ge "$hot" ]; then why="too hot, $t C"
      elif [[ "$held" == "too hot"* ]] && [ "$t" -ge $((hot - 10)) ]; then why=$held; fi
    fi
  fi
  if [ -n "$why" ]; then
    all -STOP # every time: a process born just then would have got away
    [ -n "$held" ] || since=$SECONDS
    [ "$why" = "$held" ] || echo "@@waiting $why"
    if [ "$far" -gt 300 ]; then over; exit 143; fi
    # A build has kora to go to, and keeps others from building here: it does not wait for the heat for ever either.
    if { [[ "$why" != "too hot"* ]] || [ "${KIND:-}" = build ]; } && [ $((SECONDS - since)) -gt "${PATIENCE:-600}" ]; then echo "@@busy ended after ten minutes of waiting: $why"; over; exit 75; fi
  else
    if [ -n "$held" ]; then all -CONT; echo "@@working"; else worked=$((worked + SECONDS - last)); fi
    if [ "${LIMIT:-0}" -gt 0 ] && [ "$worked" -gt "$LIMIT" ]; then echo "@@refused not done after $LIMIT seconds of work, so this was ended"; over; exit 124; fi
  fi
  held=$why; last=$SECONDS
  [ $((n++ % 5)) = 0 ] && [ -n "$t" ] && echo "@@temp $t"
  if [ "$(room)" -lt "$least" ]; then echo "@@refused the disk runs low, so this was ended: $(room) GB left"; over; exit 78; fi
  if [ "$(memory)" -lt "${LOW:-3}" ]; then echo "@@refused memory runs low, so this was ended: $(memory) GB left"; [ "${KIND:-}" != build ] || touch $short; over; exit 78; fi
  [ "$(ps -o ppid= -p $$ | tr -d ' ')" = "$parent" ] || { over; exit 143; } # the line to kora is cut
  if [ "$pics" != - ]; then # finished pictures: the newest that has not grown for two seconds
    new=$(find "$pics" -maxdepth 2 \( -name '*.png' -o -name '*.jpg' \) -newermt '-1 day' -not -newermt '-2 seconds' -printf '%T@ %p\n' 2>/dev/null | sort -n | tail -1)
    [ -z "$new" ] || [ "$new" = "$told" ] || { echo "@@picture ${new#* }"; told=$new; }
  fi
  if [[ "$held" == "too hot"* ]]; then sleep .2; else sleep 1; fi # a processor is hot in a quarter of a second, and cool as quickly
done
wait $job; code=$?; trap - EXIT; all -KILL; exit $code
