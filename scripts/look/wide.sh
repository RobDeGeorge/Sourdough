#!/bin/bash
# wide.sh: to be called on every hidden screen (xvfb-run) larger than 1280 x 1024, before the game starts, if something is clicked there.
# Xvfb (26.1.0) makes its output 1280 x 1024 whatever `-screen` says, and the pointer cannot leave that: whoever clicked further
# right hit what lies at x 1279 instead. This makes the output as large as the screen, and ends with 1 if the pointer still stops short.
[ -n "${DISPLAY:-}" ] && [ -z "${WAYLAND_DISPLAY:-}" ] || { echo "wide.sh: only for a hidden screen"; exit 1; }
# Never somebody's real screen: Xvfb calls its one output "screen".
[ "$(xrandr | grep -c ' connected')" = 1 ] && xrandr | grep -q '^screen connected' || { echo "wide.sh: this is no hidden screen"; exit 1; }
read -r w h < <(xrandr | sed -n 's/.*current \([0-9]*\) x \([0-9]*\),.*/\1 \2/p')
if ! xrandr | grep -q "^screen connected ${w}x${h}+"; then
  # The numbers after the size only have to be in order: nothing is ever shown.
  xrandr --newmode "w$w" 100 "$w" $((w + 48)) $((w + 80)) $((w + 160)) "$h" $((h + 3)) $((h + 8)) $((h + 30)) &&
    xrandr --addmode screen "w$w" && xrandr --output screen --mode "w$w" || { echo "wide.sh: the screen stays small"; exit 1; }
fi
eval "$(xdotool getmouselocation --shell | grep -E '^[XY]=')"; x=$X y=$Y
xdotool mousemove $((w - 1)) $((h - 1)); sleep 0.1; eval "$(xdotool getmouselocation --shell | grep -E '^[XY]=')"
xdotool mousemove "$x" "$y"; [ "$X $Y" = "$((w - 1)) $((h - 1))" ] || { echo "wide.sh: the pointer stops at $X $Y of $w x $h"; exit 1; }
