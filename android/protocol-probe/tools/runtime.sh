#!/usr/bin/env bash
# Run only on a disposable hosted runner: the emulator owns internal dynamic ports.
#
#   runtime.sh        boot the 16 KB emulator, then install the release APK and check its native probe
#   runtime.sh boot   create the device and start the emulator, and return while it boots (a job builds meanwhile)
#   runtime.sh test   wait for the emulator `boot` started, then install and check as above; the emulator stops when it ends
set -euo pipefail

mode="${1:-all}"
if [[ "$mode" != all && "$mode" != boot && "$mode" != test ]]; then
  echo "usage: runtime.sh [boot|test]" >&2
  exit 2
fi

if [[ "${GITHUB_ACTIONS:-}" != true || "${RUNNER_ENVIRONMENT:-}" != github-hosted || "${RUNNER_OS:-}" != Linux ]]; then
  echo "The runtime probe requires a GitHub-hosted Linux runner." >&2
  exit 1
fi
if [[ ! -r /dev/kvm || ! -w /dev/kvm ]]; then
  echo "KVM is required; software emulation is not permitted." >&2
  exit 1
fi

output="${PROBE_OUTPUT_DIR:?}"
sdk="${ANDROID_HOME:?}"
export ANDROID_USER_HOME="$output/android-state"
export ANDROID_EMULATOR_HOME="$output/emulator-state"
export ANDROID_AVD_HOME="$output/avd"
export ANDROID_ADB_SERVER_PORT=4701
mkdir -p "$ANDROID_AVD_HOME" "$ANDROID_EMULATOR_HOME" "$output/logs"
emulator_pid=
adb() { "$sdk/platform-tools/adb" -P 4701 "$@"; }
device() { timeout 30 "$sdk/platform-tools/adb" -P 4701 -s 127.0.0.1:4721 "$@"; }
# An install copies the APK and has the package manager check it, which on an emulator that has just booted takes longer than the other calls.
install_on_device() { timeout 120 "$sdk/platform-tools/adb" -P 4701 -s 127.0.0.1:4721 install -r "$1"; }
# shellcheck disable=SC2317
wait_for_device() {
  for _ in {1..15}; do
    if [[ "$(device shell getprop sys.boot_completed 2>/dev/null | tr -d "\r")" == 1 ]]; then return 0; fi
    sleep 1
  done
  return 1
}
# shellcheck source=tools/install_retry.sh
source "$(dirname "$0")/install_retry.sh"
# Invoked by the EXIT trap, including on failed boot or fixture checks.
# shellcheck disable=SC2317,SC2329
cleanup() {
  if [[ -n "$emulator_pid" ]]; then
    kill "$emulator_pid" 2>/dev/null || true
    for _ in {1..10}; do
      kill -0 "$emulator_pid" 2>/dev/null || break
      sleep 1
    done
    kill -KILL "$emulator_pid" 2>/dev/null || true
    wait "$emulator_pid" 2>/dev/null || true
  fi
  adb kill-server >/dev/null 2>&1 || true
}
trap 'cleanup' EXIT

pid_file="$output/emulator.pid"
start_emulator() {
  printf 'no\n' | "$sdk/cmdline-tools/latest/bin/avdmanager" create avd \
    --name protocol16k --package 'system-images;android-35;google_apis_ps16k;x86_64' \
    --device pixel_2 --path "$ANDROID_AVD_HOME/device" > "$output/logs/avd.log" 2>&1
  adb start-server
  nohup "$sdk/emulator/emulator" @protocol16k -no-window -no-audio -no-snapshot \
    -no-boot-anim -no-metrics -accel on -gpu swiftshader -cores 1 -memory 2048 \
    -ports 4720,4721 -feature '-Vulkan,-GnssGrpcV1,-ModemSimulator,-NetsimWebUi,-NetsimCliUi' \
    > "$output/logs/emulator.log" 2>&1 < /dev/null &
  emulator_pid=$!
  printf '%s\n' "$emulator_pid" > "$pid_file"
}

case "$mode" in
  boot)
    start_emulator
    # The emulator outlives this step: `runtime.sh test` stops it.
    trap - EXIT
    exit 0
    ;;
  test)
    emulator_pid="$(cat "$pid_file" 2>/dev/null || true)"
    [[ "$emulator_pid" =~ ^[0-9]+$ ]] || { echo "No emulator was started: run runtime.sh boot first." >&2; exit 1; }
    ;;
  all)
    start_emulator
    ;;
esac

booted=false
for _ in {1..90}; do
  kill -0 "$emulator_pid"
  timeout 5 "$sdk/platform-tools/adb" -P 4701 connect 127.0.0.1:4721 >/dev/null 2>&1 || true
  if [[ "$(device shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" == 1 ]]; then
    booted=true
    break
  fi
  sleep 2
done
if [[ "$booted" != true ]]; then
  echo "The 16 KB emulator did not boot within the deadline." >&2
  exit 1
fi

page_size="$(device shell getconf PAGE_SIZE | tr -d '\r')"
[[ "$page_size" == 16384 ]] || { echo "Expected 16384-byte pages, got $page_size" >&2; exit 1; }
printf 'page_size=%s\n' "$page_size" > "$output/runtime-result.txt"
install_with_retry "$output/apks/app-ffi-x86_64-release.apk"
device logcat -c
device shell am start -W -n org.example.protocolprobe.ffi/org.example.protocolprobe.MainActivity \
  > "$output/logs/activity-start.log"
for _ in {1..30}; do
  device logcat -d -v raw -s ProtocolProbe:I '*:S' > "$output/logs/probe.log"
  if grep -Eq '^PROTOCOL_PROBE_FFI_PASS accepted=[1-9][0-9]* rejected=[1-9][0-9]* envelopes=[1-9][0-9]* messages=[1-9][0-9]*$' "$output/logs/probe.log"; then
    cat "$output/logs/probe.log" >> "$output/runtime-result.txt"
    cat "$output/runtime-result.txt"
    exit 0
  fi
  sleep 1
done
device logcat -d -v brief -s AndroidRuntime:E '*:S' > "$output/logs/runtime-failure.log"
cat "$output/logs/runtime-failure.log" >&2
echo "The release APK did not report a successful native probe." >&2
exit 1
