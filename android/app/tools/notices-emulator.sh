#!/usr/bin/env bash
# Run only on a disposable Linux runner with KVM. Boots an emulator, waits for the APKs the caller builds beside it, and runs the check of the notices
# (notices_emulator.py). The caller makes `$APKS_BUILT_FILE` when they are built, or `$APKS_BUILT_FILE.failed` when they will not come. All state and captures
# belong to the caller's output directory.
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
adb() { "$sdk/platform-tools/adb" "$@"; }
device() { timeout 60 "$sdk/platform-tools/adb" -s "$serial" "$@"; }
cleanup() {
  device logcat -d > "$output/logcat.txt" 2>&1 || true
  if [[ -n "$emulator_pid" ]]; then
    kill "$emulator_pid" 2>/dev/null || true
    for _ in {1..20}; do kill -0 "$emulator_pid" 2>/dev/null || break; sleep 1; done
    kill -KILL "$emulator_pid" 2>/dev/null || true
    wait "$emulator_pid" 2>/dev/null || true
  fi
  adb kill-server || true
}
trap cleanup EXIT
build_failed() { [[ -e "$built.failed" ]]; }
printf 'no\n' | "$sdk/cmdline-tools/latest/bin/avdmanager" create avd --force --name notices \
  --package 'system-images;android-35;google_apis;x86_64' --device pixel_6 > "$output/avd.log" 2>&1
adb start-server
"$sdk/emulator/emulator" @notices -no-window -no-audio -no-snapshot -no-boot-anim -no-metrics \
  -accel on -gpu swiftshader -cores 2 -memory 4096 -port 5554 \
  -feature '-Vulkan,-GnssGrpcV1,-ModemSimulator,-NetsimWebUi,-NetsimCliUi' \
  > "$output/emulator.log" 2>&1 &
emulator_pid=$!
booted=false
for _ in {1..120}; do
  build_failed && { echo 'The APKs were not built'; exit 1; }
  kill -0 "$emulator_pid" 2>/dev/null || { echo 'Emulator exited'; exit 1; }
  if [[ "$(device shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" == 1 ]]; then booted=true; break; fi
  sleep 2
done
[[ "$booted" == true ]] || { echo 'Emulator did not boot'; exit 1; }
for _ in {1..900}; do [[ -e "$built" ]] && break; build_failed && break; sleep 1; done
[[ -e "$built" ]] || { echo 'The APKs were not built'; exit 1; }
apks="$ANDROID_OUTPUT_DIR/gradle/app/outputs/apk"
timeout 1200 python3 "$tools/notices_emulator.py" "$apks/debug/app-debug.apk" "$apks/androidTest/debug/app-debug-androidTest.apk" "$output" \
  "$sdk/platform-tools/adb" -s "$serial"
