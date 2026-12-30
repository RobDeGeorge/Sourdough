#!/usr/bin/env bash
# kora's graphics card between two games (#311, #314). On 29 December the driver reported an error (Xid 32) five times, always in
# the first second of a game, twice right after another had gone. Whether a pause ends that, the log is to say.
#   card.sh rest                waits until no game is left on the card, 20 s at most, and then until the last has been gone for 5 s
#   card.sh watch               writes down each game that begins or goes, and each Xid, one line each, until it is stopped
# The log: /home/kora/mindtide-board/card.log. Nothing here ever stops a game.
LOG=${CARD_LOG:-/home/kora/mindtide-board/card.log} GONE=${CARD_GONE:-/home/kora/mindtide-board/.testing.gone} REST=${CARD_REST:-5}
games() { pgrep -x "${CARD_GAME:-mindtide}" | sort; }
kernel() { if [ -n "${CARD_KERNEL:-}" ]; then cat "$CARD_KERNEL"; else journalctl -k -o short-unix --no-pager --since "@$1" 2>/dev/null; fi | grep 'NVRM: Xid' || true; }
last() { local t; t=$(cat "$GONE" 2>/dev/null) || true; [[ "$t" =~ ^[0-9]{1,12}$ ]] || t=0; echo "$t"; }
say() { echo "$(date '+%F %T')  $*" >>"$LOG"; }
case "${1:-}" in
  rest)
    for _ in $(seq 40); do [ -n "$(games)" ] || break; date +%s >"$GONE"; sleep 0.5; done
    now=$(date +%s); left=$(($(last) + REST + 1 - now)) # whole seconds: one more, or it is only four
    if [ "$left" -gt 0 ] && [ "$left" -le $((REST + 1)) ]; then sleep "$left"; fi ;;
  watch)
    began=$(date +%s) told=0 before=$(games) n=0
    trap 'exit 0' TERM INT
    while kill -0 "$PPID" 2>/dev/null; do # and no longer than whoever has the turn
      now=$(games)
      for p in $(comm -13 <(echo "$before") <(echo "$now")); do
        t=$(last); since=$(($(date +%s) - t)); if [ "$t" = 0 ]; then since="?"; fi
        say "game $p begins, $since s after the last one had gone, $(nvidia-smi --query-gpu=temperature.gpu --format=csv,noheader 2>/dev/null || echo '?') C"
      done
      for p in $(comm -23 <(echo "$before") <(echo "$now")); do date +%s >"$GONE"; say "game $p has gone"; done
      before=$now
      n=$((n + 1))
      if [ $((n % 5)) = 0 ]; then
        found=$(kernel "$began"); many=$(printf '%s' "$found" | grep -c . || true)
        if [ "$many" -gt "$told" ]; then
          tail -n +$((told + 1)) <<<"$found" | while read -r l; do say "XID ${l#*NVRM: Xid }"; done
          told=$many
        fi
      fi
      sleep 1 & wait $!
    done ;;
  *) sed -n 2,7p "$0"; exit 1 ;;
esac
