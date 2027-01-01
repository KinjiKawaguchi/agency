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
measuring_dns=false
adb() { "$sdk/platform-tools/adb" -P 4707 "$@"; }
device() { timeout 60 "$sdk/platform-tools/adb" -P 4707 -s "$serial" "$@"; }
resolver_network() {
  echo "DNS state $1 page reach measurement"
  device shell 'echo Private DNS mode; settings get global private_dns_mode
    echo Android resolver; dumpsys dnsresolver
    echo IPv4 redirect counters; iptables -t nat -nvxL OUTPUT
    echo IPv6 redirect counters; ip6tables -t nat -nvxL OUTPUT' || true
}
# Whether the device has a way out at all, and how it came to it: its addresses, routes and rules, and what the system noted of the network since the boot.
device_network() {
  device shell 'echo Addresses; ip addr
    echo Rules; ip rule
    echo IPv4 routes; ip route show table all
    echo Connectivity; dumpsys connectivity
    echo Network stack; dumpsys network_stack' > "$output/device-network-$1.txt" 2>&1 || true
}
# What became of the lookup that the test's resolver did not receive. It reads the kept files, and says nothing when the resolver received it.
say_what_became_of_the_lookup() {
  grep -q 'received no device DNS lookup' "$output/page-host-run.txt" 2>/dev/null || return 0
  local sent unreachable
  # The counter of the last table is the one read after the measurement.
  sent="$(awk '$3 == "REDIRECT" { packets = $1 } END { print packets + 0 }' "$output/resolver-network.txt")"
  unreachable="$(grep -c 'res_nsend: .*terrno: 101' "$output/logcat.txt" || true)"
  if (( sent > 0 )); then
    echo "The device sent lookups ($sent packets were redirected to the test's resolver): the failure of the test says whether the one of the test came late" >&2
  elif (( unreachable > 0 )); then
    echo "The lookup was lost, not late: the device had no way out ($unreachable lookups ended with 'network is unreachable') and sent none. See device-network-before.txt" >&2
  else
    echo 'The device sent no lookup, and its log does not say why. See device-network-before.txt and logcat.txt' >&2
  fi
}
cleanup() {
  if [[ "$measuring_dns" == true ]]; then
    resolver_network after >> "$output/resolver-network.txt" 2>&1
    device_network after
  fi
  device logcat -d > "$output/logcat.txt" 2>&1 || true
  say_what_became_of_the_lookup || true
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
# A device change that the node read in full and then ended with no answer (agency#4440), over the device's own HTTP client: the answer must be unknown and the node must have read the change once.
device shell am instrument -w -r \
  -e class 'agency.android.inbox.node.DeviceChangeOnTheDeviceTest' \
  agency.android.inbox.test/androidx.test.runner.AndroidJUnitRunner | tee "$output/device-change-run.txt"
grep -q 'OK (1 test)' "$output/device-change-run.txt"
# The UDP sink of a place never has the number of a TCP sink of it (agency#4566): a control row would be given the datagrams that the web view sends to that number.
device shell am instrument -w -r \
  -e class 'agency.android.inbox.item.explanation.SinksPortsTest' \
  agency.android.inbox.test/androidx.test.runner.AndroidJUnitRunner | tee "$output/sinks-ports-run.txt"
grep -q 'OK (3 tests)' "$output/sinks-ports-run.txt"
# A control row that ran again with the other base shows the paths of the run it did not keep (agency#4403): the table lists every request that reached a sink.
device shell am instrument -w -r \
  -e class 'agency.android.inbox.item.explanation.DiscardedRunsTest' \
  agency.android.inbox.test/androidx.test.runner.AndroidJUnitRunner | tee "$output/discarded-runs-run.txt"
# The class has at least these tests and gains more: the step needs an `OK (` line with no failure and a count of at least 12, not exactly 12.
if grep -q 'FAILURES' "$output/discarded-runs-run.txt"; then echo 'DiscardedRunsTest failed' >&2; exit 1; fi
discarded_count="$(sed -n 's/^OK (\([0-9][0-9]*\) test.*/\1/p' "$output/discarded-runs-run.txt" | tr -d '\r')"
test "${discarded_count:-0}" -ge 12
# The name sink must answer the exact readiness probe, and still report a loss of every name control separately.
device shell am instrument -w -r \
  -e class 'agency.android.inbox.item.explanation.NameSinkTest' \
  agency.android.inbox.test/androidx.test.runner.AndroidJUnitRunner | tee "$output/name-sink-run.txt"
grep -q 'OK (5 tests)' "$output/name-sink-run.txt"
# Check the timing control, including a deliberate block of the app's main thread.
device shell am instrument -w -r \
  -e class 'agency.android.inbox.item.explanation.StallTimerTest' \
  agency.android.inbox.test/androidx.test.runner.AndroidJUnitRunner | tee "$output/stall-timer-run.txt"
grep -q 'OK (5 tests)' "$output/stall-timer-run.txt"
root_reconnect_adb() {
  local deadline="$1"
  shift
  local remaining=$(( deadline - SECONDS ))
  (( remaining > 0 )) || return 1
  timeout "$(( remaining < 3 ? remaining : 3 ))" "$sdk/platform-tools/adb" -P 4707 "$@"
}
# The measurement of what a page with scripts can reach (Epic #4105): it runs every attempt of the shared fixture against sinks inside the emulator, in a control and in the host
# that ships, so it takes minutes, not the minute `device` allows. It writes its table to the captures; the test fails when the host reaches a sink, a row did not run, the control
# reaches none, or a hit comes after its row.
# The test counts lookups at its resolver on UDP port 5301. The redirect needs a reconnected root adbd before we can verify the rule.
prepare_name_sink_redirect() {
  local deadline uid
  deadline=$(( SECONDS + 20 ))
  while (( SECONDS < deadline )); do
    root_reconnect_adb "$deadline" connect "$serial" || true
    root_reconnect_adb "$deadline" -s "$serial" root || true
    uid="$(root_reconnect_adb "$deadline" -s "$serial" shell id -u)" || uid=
    if [[ "$uid" == 0 ]]; then break; fi
    (( SECONDS < deadline )) || break
    sleep 1
  done
  [[ "${uid:-}" == 0 ]] || { echo 'Root adbd did not reconnect to the test emulator' >&2; return 1; }
  echo 'Root adbd reconnected to the test emulator (uid 0)'
  local redirect=(-p udp --dport 53 -j REDIRECT --to-ports 5301)
  device shell iptables -t nat -A OUTPUT "${redirect[@]}" || return 1
  device shell iptables -t nat -C OUTPUT "${redirect[@]}" || return 1
  echo 'Verified IPv4 UDP port 53 redirect to port 5301'
}
measuring_dns=true
prepare_name_sink_redirect 2>&1 | tee "$output/resolver-setup.txt" || { echo 'The test emulator DNS redirect could not be verified: page reach was not measured' >&2; exit 1; }
resolver_network before > "$output/resolver-network.txt" 2>&1
device_network before
device shell ip addr add 169.254.169.254/32 dev lo || { echo 'No link-local address was given to the test emulator: page reach was not measured' >&2; exit 1; }
timeout 1500 "$sdk/platform-tools/adb" -P 4707 -s "$serial" shell am instrument -w -r \
  -e class 'agency.android.inbox.item.explanation.PageHostMeasurementTest#measureWhatAPageCanReach' \
  agency.android.inbox.test/androidx.test.runner.AndroidJUnitRunner | tee "$output/page-host-run.txt"
grep -q 'OK (1 test)' "$output/page-host-run.txt"
timeout 120 "$sdk/platform-tools/adb" -P 4707 -s "$serial" shell am instrument -w -r \
  -e class 'agency.android.inbox.item.explanation.PageHostMeasurementTest#destroyClearsWhatTheViewKept' \
  agency.android.inbox.test/androidx.test.runner.AndroidJUnitRunner | tee "$output/page-host-state-run.txt"
grep -q 'OK (1 test)' "$output/page-host-state-run.txt"
captures=/sdcard/Android/data/agency.android.inbox.test/files/mock-captures/page-host.txt
echo 'Rows of the host that reached a sink (kind, place, attempt, sink, http hits, udp hits, dns lookups, ran):'
device shell cat "$captures" | awk -F'\t' 'NR > 3 && $1 == "HOST" && $8 == "ran" && ($5 > 0 || $6 > 0 || $7 > 0) { print }' || true
echo 'Rows whose page did not run are not measured (kind, place, attempt):'
device shell cat "$captures" | awk -F'\t' 'NR > 3 && $8 == "NOT-MEASURED" { print $1, $2, $3 }' || true
device shell cat "$captures" | grep -E '^(web view|features|control|host|late) ' || true
