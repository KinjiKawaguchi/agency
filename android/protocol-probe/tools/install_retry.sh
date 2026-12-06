#!/usr/bin/env bash
# Retry an emulator install once when adb reports the transient Broken pipe.
install_with_retry() {
  local apk="$1" output log
  log="$(mktemp)"
  if device install -r "$apk" >"$log" 2>&1; then
    cat "$log"
    rm -f "$log"
    return 0
  fi
  output="$(cat "$log")"
  rm -f "$log"
  printf '%s\n' "$output" >&2
  if [[ "$output" != *'Broken pipe'* ]]; then
    return 1
  fi
  wait_for_device
  device install -r "$apk"
}
