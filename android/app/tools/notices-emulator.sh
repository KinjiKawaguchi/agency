#!/usr/bin/env bash
# Run only on a disposable Linux runner with KVM. Boots an emulator, waits for the APKs the caller builds beside it, and runs the check of the notices
# (notices_emulator.py). The caller makes `$APKS_BUILT_FILE` when they are built, or `$APKS_BUILT_FILE.failed` when they will not come. All state and captures
# belong to the caller's output directory. Each phase says when it starts and has a bound of its own, so that a hang fails within minutes and names its phase.
set -euo pipefail
sdk="${ANDROID_HOME:?}"
built="${APKS_BUILT_FILE:?}"
tools="$(cd "$(dirname "$0")" && pwd)"
output="${ANDROID_OUTPUT_DIR:?}/notices-runtime"
mkdir -p "$output"
export ANDROID_AVD_HOME="$output/avd"
export ANDROID_EMULATOR_HOME="$output/emulator-state"
export ANDROID_USER_HOME="$output/android-state"
mkdir -p "$ANDROID_AVD_HOME" "$ANDROID_EMULATOR_HOME" "$ANDROID_USER_HOME"
serial=emulator-5554
emulator_pid=
phase() { echo "phase: $* ($(date -u +%H:%M:%S)Z)"; }
fail() { echo "::error::$*"; exit 1; }
adb() { timeout --kill-after=10 60 "$sdk/platform-tools/adb" "$@"; }
device() { timeout 60 "$sdk/platform-tools/adb" -s "$serial" "$@"; }
cleanup() {
  phase 'clean up'
  device logcat -d > "$output/logcat.txt" 2>&1 || true
  if [[ -n "$emulator_pid" ]]; then
    kill "$emulator_pid" 2>/dev/null || true
    for _ in {1..20}; do kill -0 "$emulator_pid" 2>/dev/null || break; sleep 1; done
    kill -KILL "$emulator_pid" 2>/dev/null || true
  fi
  adb kill-server || true
}
trap cleanup EXIT
build_failed() { [[ -e "$built.failed" ]]; }
phase 'create the virtual device'
printf 'no\n' | timeout --kill-after=10 180 "$sdk/cmdline-tools/latest/bin/avdmanager" create avd --force --name notices \
  --package 'system-images;android-35;google_apis;x86_64' --device pixel_6 > "$output/avd.log" 2>&1 \
  || fail 'The virtual device was not created within 3 minutes'
adb start-server || fail 'The adb server did not start within 1 minute'
phase 'boot the emulator'
"$sdk/emulator/emulator" @notices -no-window -no-audio -no-snapshot -no-boot-anim -no-metrics \
  -accel on -gpu swiftshader -cores 2 -memory 4096 -port 5554 \
  -feature '-Vulkan,-GnssGrpcV1,-ModemSimulator,-NetsimWebUi,-NetsimCliUi' \
  > "$output/emulator.log" 2>&1 &
emulator_pid=$!
booted=false
# By the clock, not by a count of polls: a poll of a device that does not answer takes as long as its own bound.
deadline=$((SECONDS + 420))
while ((SECONDS < deadline)); do
  build_failed && fail 'The APKs were not built'
  kill -0 "$emulator_pid" 2>/dev/null || fail 'The emulator exited'
  if [[ "$(timeout --kill-after=5 10 "$sdk/platform-tools/adb" -s "$serial" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" == 1 ]]; then booted=true; break; fi
  sleep 2
done
[[ "$booted" == true ]] || { tail -n 20 "$output/emulator.log"; fail 'The emulator did not boot within 7 minutes'; }
phase 'wait for the APKs'
deadline=$((SECONDS + 900))
while ((SECONDS < deadline)); do [[ -e "$built" ]] && break; build_failed && break; sleep 1; done
[[ -e "$built" ]] || fail 'The APKs were not built within 15 minutes of the boot'
phase 'check the notices'
apks="$ANDROID_OUTPUT_DIR/gradle/app/outputs/apk"
timeout --kill-after=30 900 python3 "$tools/notices_emulator.py" "$apks/debug/app-debug.apk" "$apks/androidTest/debug/app-debug-androidTest.apk" "$output" \
  "$sdk/platform-tools/adb" -s "$serial" || {
  status=$?
  ((status != 124 && status != 137)) || fail 'The check of the notices did not end within 15 minutes; the last "check:" line names where it was'
  exit "$status"
}
