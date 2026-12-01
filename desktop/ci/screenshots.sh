#!/usr/bin/env bash
set -euo pipefail
mkdir -p artifacts
app_pid=''
cleanup() {
  if [[ -n "$app_pid" ]]; then
    kill "$app_pid" 2>/dev/null || true
    wait "$app_pid" 2>/dev/null || true
    app_pid=''
  fi
}
trap cleanup EXIT
capture() {
  local width="$1" theme="$2" state="$3" locale="${4:-en}" window=''
  export PROTOTYPE_WIDTH="$width" PROTOTYPE_THEME="$theme" PROTOTYPE_STATE="$state" PROTOTYPE_LOCALE="$locale"
  "$CARGO_TARGET_DIR/debug/inbox-prototype" >"artifacts/$width-$theme-$state-$locale.log" 2>&1 &
  app_pid=$!
  for _ in $(seq 1 60); do
    window=$(xdotool search --onlyvisible --pid "$app_pid" --name 'Inbox prototype' 2>/dev/null | head -1 || true)
    [[ -n "$window" ]] && break
    kill -0 "$app_pid"
    sleep 1
  done
  [[ -n "$window" ]]
  xdotool windowfocus --sync "$window"
  xdotool mousemove --window "$window" 20 20
  xdotool windowsize --sync "$window" "$width" 821
  xdotool windowsize --sync "$window" "$width" 820
  sleep 2
  if [[ "$width" -ge 720 && "$state" == ready ]]; then
    xdotool mousemove --window "$window" 160 235 click 1
    sleep 1
  fi
  import -window "$window" "artifacts/$width-$theme-$state-$locale.png"
  [[ "$(identify -format '%k' "artifacts/$width-$theme-$state-$locale.png")" -gt 1 ]]
  cleanup
}
for theme in light dark; do
  for width in 390 1000 1560; do capture "$width" "$theme" ready; done
done
for state in loading empty failed; do capture 1000 light "$state"; done

for theme in light dark; do
  for width in 390 1000 1560; do capture "$width" "$theme" ready ja; done
done
for state in loading empty failed; do capture 1000 light "$state" ja; done
