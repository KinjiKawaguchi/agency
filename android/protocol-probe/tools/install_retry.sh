#!/usr/bin/env bash
# Installs an APK on the emulator, and once more when the first try failed in a way that passes: adb's Broken pipe, or a try that did not finish in its
# time (a just-booted emulator can take that long). `timeout` kills adb without a word and ends with 124, so that case is named here: without it the
# step would fail with nothing said.
INSTALL_TIMED_OUT=124
install_with_retry() {
  local apk="$1" output log status=0
  log="$(mktemp)"
  install_on_device "$apk" >"$log" 2>&1 || status=$?
  output="$(cat "$log")"
  rm -f "$log"
  if [[ "$status" == 0 ]]; then
    printf '%s\n' "$output"
    return 0
  fi
  if [[ "$status" == "$INSTALL_TIMED_OUT" ]]; then
    output="adb install of $apk did not finish in its time${output:+: $output}"
  fi
  printf '%s\n' "$output" >&2
  if [[ "$status" != "$INSTALL_TIMED_OUT" && "$output" != *'Broken pipe'* ]]; then
    return 1
  fi
  wait_for_device
  install_on_device "$apk"
}
