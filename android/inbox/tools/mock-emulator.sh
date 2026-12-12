#!/usr/bin/env bash
# Run only on a disposable Linux runner with KVM. All state and captures belong to the caller's output directory.
set -euo pipefail
sdk="${ANDROID_HOME:?}"
output="${ANDROID_OUTPUT_DIR:?}/mock-runtime"
mkdir -p "$output"
export ANDROID_AVD_HOME="$output/avd"
export ANDROID_EMULATOR_HOME="$output/emulator-state"
export ANDROID_USER_HOME="$output/android-state"
mkdir -p "$ANDROID_AVD_HOME" "$ANDROID_EMULATOR_HOME" "$ANDROID_USER_HOME"
export ADB_SERVER_SOCKET=tcp:localhost:4707
serial=127.0.0.1:4731
emulator_pid=
adb() { "$sdk/platform-tools/adb" -P 4707 "$@"; }
device() { timeout 60 "$sdk/platform-tools/adb" -P 4707 -s "$serial" "$@"; }
cleanup() {
  device logcat -d > "$output/logcat.txt" 2>&1 || true
  device pull /sdcard/Android/data/agency.android.inbox.test/files/mock-captures "$output/captures" || true
  if [[ -n "$emulator_pid" ]]; then
    kill "$emulator_pid" 2>/dev/null || true
    for _ in {1..20}; do kill -0 "$emulator_pid" 2>/dev/null || break; sleep 1; done
    kill -KILL "$emulator_pid" 2>/dev/null || true
    wait "$emulator_pid" 2>/dev/null || true
  fi
  adb kill-server || true
}
trap cleanup EXIT
# The caller says that the tests will not come by making `$MOCK_TESTS_BUILT_FILE.failed`: the run ends at once instead of waiting for them.
build_failed() { [[ -n "${MOCK_TESTS_BUILT_FILE:-}" && -e "$MOCK_TESTS_BUILT_FILE.failed" ]]; }
printf 'no\n' | "$sdk/cmdline-tools/latest/bin/avdmanager" create avd --force --name mock \
  --package 'system-images;android-35;google_apis;x86_64' --device pixel_6 > "$output/avd.log" 2>&1
adb start-server
"$sdk/emulator/emulator" @mock -no-window -no-audio -no-snapshot -no-boot-anim -no-metrics \
  -accel on -gpu swiftshader -cores 2 -memory 4096 -ports 4730,4731 \
  -feature '-Vulkan,-GnssGrpcV1,-ModemSimulator,-NetsimWebUi,-NetsimCliUi' \
  > "$output/emulator.log" 2>&1 &
emulator_pid=$!
booted=false
for _ in {1..120}; do
  build_failed && { echo 'The tests were not built'; exit 1; }
  kill -0 "$emulator_pid" 2>/dev/null || { echo 'Emulator exited'; exit 1; }
  timeout 5 "$sdk/platform-tools/adb" -P 4707 connect "$serial" >/dev/null 2>&1 || true
  if [[ "$(device shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" == 1 ]]; then booted=true; break; fi
  sleep 2
done
[[ "$booted" == true ]] || { echo 'Emulator did not boot'; exit 1; }
# With MOCK_TESTS_BUILT_FILE set, the emulator is started while the tests are still being built, and the tests are installed once the caller has made that file.
if [[ -n "${MOCK_TESTS_BUILT_FILE:-}" ]]; then
  for _ in {1..900}; do [[ -e "$MOCK_TESTS_BUILT_FILE" ]] && break; build_failed && break; sleep 1; done
  [[ -e "$MOCK_TESTS_BUILT_FILE" ]] || { echo 'The tests were not built'; exit 1; }
fi
device install -r "$ANDROID_OUTPUT_DIR/gradle/inbox/outputs/apk/androidTest/debug/inbox-debug-androidTest.apk"
device shell settings put global window_animation_scale 0
device shell settings put global transition_animation_scale 0
device shell settings put global animator_duration_scale 0
run_test() {
  local name="$1" method="$2" dark="$3"
  device shell am instrument -w -r \
    -e class "agency.android.inbox.item.explanation.MockRenderingTest#$method" \
    -e dark "$dark" -e capture "$name" \
    agency.android.inbox.test/androidx.test.runner.AndroidJUnitRunner | tee "$output/$name.txt"
  grep -q 'OK (1 test)' "$output/$name.txt"
}
for width in phone wide; do
  if [[ "$width" == phone ]]; then size=780x1688; else size=1800x1800; fi
  device shell wm size "$size"
  device shell wm density 320
  for theme in light dark; do
    dark=false; [[ "$theme" == light ]] || dark=true
    run_test "$width-$theme" drawsStaticHtmlInsideTheAuthorFrame "$dark"
  done
done
run_test sandbox scriptsNetworkFormsLinksAndRefreshCannotEscape false
# The measurement of what a page with scripts can reach (Epic #4105): it runs every attempt of the shared fixture against sinks inside the emulator,
# so it takes minutes, not the minute `device` allows. It writes its table to the captures, and the attempts that reached a sink in any
# configuration but the control are printed after it.
# The lookups of a name are counted by the test's own resolver (UDP port 5301 of the device): the device's port 53 is redirected to it, which takes root.
# Where the redirect cannot be made, the test says that the DNS rows are not measured and the run goes on.
device root >/dev/null 2>&1 || true
sleep 3
timeout 20 "$sdk/platform-tools/adb" -P 4707 connect "$serial" >/dev/null 2>&1 || true
device wait-for-device || true
device shell iptables -t nat -A OUTPUT -p udp --dport 53 -j REDIRECT --to-ports 5301 || echo 'The redirect of port 53 was not made: the DNS rows are not measured'
timeout 1200 "$sdk/platform-tools/adb" -P 4707 -s "$serial" shell am instrument -w -r \
  -e class 'agency.android.inbox.item.explanation.PagePolicySpikeTest#measureWhatAPageCanReach' \
  agency.android.inbox.test/androidx.test.runner.AndroidJUnitRunner | tee "$output/page-spike-run.txt"
grep -q 'OK (1 test)' "$output/page-spike-run.txt"
echo 'Attempts that reached a sink (configuration, address, attempt, sink, http hits, udp hits, dns lookups, ran):'
device shell cat /sdcard/Android/data/agency.android.inbox.test/files/mock-captures/page-spike.txt \
  | awk -F'\t' 'NR > 2 && $1 != "CTL" && $8 == "ran" && ($5 > 0 || $6 > 0 || $7 > 0) { print }' || true
echo 'Rows whose page did not run are not measured (configuration, attempt):'
device shell cat /sdcard/Android/data/agency.android.inbox.test/files/mock-captures/page-spike.txt \
  | awk -F'\t' 'NR > 2 && $8 == "NOT-MEASURED" { print $1, $3 }' || true
device shell cat /sdcard/Android/data/agency.android.inbox.test/files/mock-captures/page-spike.txt | grep -E '^(control|summary) ' || true
