#!/usr/bin/env bash
# Tests android/release/emulator-gate.sh and check-alignment.sh against stand-ins for adb, the emulator and the ELF tools.
# Each way a release can fail to start has a case that must fail the gate, so removing the line that looks for it fails here.
set -euo pipefail
cd "$(dirname "$0")/../../.."
gate="$PWD/android/release/emulator-gate.sh"
alignment="$PWD/android/release/check-alignment.sh"
fakes="$PWD/android/release/test/fakes"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }
expect() { [ "$2" = "$3" ] || fail "$1: got '$2', wanted '$3'"; }
mentions() { case "$3" in *"$2"*) ;; *) fail "$1: the output does not say '$2': $3" ;; esac; }

# A stand-in SDK with the paths the gate uses.
sdk="$work/sdk"
mkdir -p "$sdk/platform-tools" "$sdk/emulator" "$sdk/cmdline-tools/latest/bin"
cp "$fakes/adb" "$sdk/platform-tools/adb"
cp "$fakes/emulator" "$sdk/emulator/emulator"
cp "$fakes/avdmanager" "$sdk/cmdline-tools/latest/bin/avdmanager"
apk="$work/app-release.apk"
: > "$apk"

# gate <mode> [KEY=value...]: sets status and output, and leaves the gate's output directory in $work/out.
gate_run() {
  local mode="$1"
  shift
  rm -rf "$work/out" "$work/state"
  mkdir -p "$work/state"
  set +e
  output="$(env ANDROID_HOME="$sdk" FAKE_MODE="$mode" FAKE_STATE="$work/state" GITHUB_ACTIONS=true RUNNER_ENVIRONMENT=github-hosted \
    RUNNER_OS=Linux GATE_KVM_DEVICE=/dev/null GATE_SETTLE_SECONDS=0 GATE_BOOT_SETTLE_SECONDS=0 GATE_POLL_SECONDS=0 GATE_BOOT_TRIES=3 "$@" \
    "$gate" "$apk" io.github.kinjikawaguchi.agency "$work/out" 2>&1)"
  status=$?
  set -e
}

gate_run ok
expect "a healthy release passes" "$status" 0
expect "and starts the app twice" "$(cat "$work/state/starts")" 2
gate_run secondprocess
expect "a second process of the app (a service process) is not a restart of the app" "$status" 0
gate_run unknownlaunch
expect "a launch am could not time still passes when the process was absent before and present after" "$status" 0
gate_run ok
[ ! -e "$work/state/partial-clear" ] || fail "each start clears every log buffer, not only the default ones"
case "$(cat "$work/state/emulator-args" 2>/dev/null)" in *"-memory 4096"*) ;; *) fail "the emulator is not started with 4 GB (the low-memory killer took the app with 3 GB): $(cat "$work/state/emulator-args" 2>/dev/null)" ;; esac
mentions "it says both starts were fine" "start 2 of 2: ok" "$(cat "$work/out/result.txt")"
[ -f "$work/out/screens/start-2.png" ] || fail "it keeps a screenshot of each start"

fails() { # fails <mode> <what the output must say>
  gate_run "$1"
  expect "mode $1 fails the gate" "$status" 1
  mentions "mode $1" "$2" "$output"
}
fails installfail "did not install"
fails nolauncher "no launcher activity"
fails notok "did not report as started"
fails notok-second "start 2 of 2: the activity did not report as started"
fails warm "was not a cold start"
fails stuck "still running after force-stop"
fails samepid "start 2 of 2: the app has the same process"
fails crash "crash, an ANR or a native fault of the app"
fails crash-second "start 2 of 2: the log has a crash"
fails anr "crash, an ANR or a native fault of the app"
fails native "crash, an ANR or a native fault of the app"
fails crash-service "crash, an ANR or a native fault of the app"
fails psfail "the process list could not be read"
fails psempty "the process list is empty"
fails native-reused "crash, an ANR or a native fault of the app"
fails restart "started 2 times in this start (pids 1001 5001)"
fails restart-second "start 2 of 2: the app's process was started 2 times"
fails lmkd "the emulator's low-memory killer took it (pid 1001: min watermark is breached)"
fails lmkd "the app did not restart itself"
gate_run lmkd-other
mentions "a kill of another process is not the app's" "something restarted it" "$output"
case "$output" in *"low-memory killer took it"*) fail "a low-memory kill of another process is taken for the app's" ;; esac
gate_run lmkd-stale
mentions "a kill of a pid that is not one of this start's is not why it restarted" "something restarted it" "$output"
case "$output" in *"low-memory killer took it"*) fail "a low-memory kill of a pid of no start here is taken for the reason" ;; esac
fails unlogged "the log does not show the app's process being started"
fails otherpid "the app runs as pid 7001 but the log shows it started as pid 1001"
fails native-unmapped "crash, an ANR or a native fault of the app"
fails crash-noprocess "crash, an ANR or a native fault of the app"
fails systemfault "process is gone after 0 seconds; another process crashed first: F/libc    (  568): Fatal signal 11"
for mode in launchercrash anr-other native-other native-gms; do
  gate_run "$mode"
  expect "a fault of another process alone does not fail a start that the app survives ($mode)" "$status" 0
  mentions "mode $mode names the other process's fault" "faults of other processes" "$output"
  [ -s "$work/out/logs/other-faults-1.log" ] || fail "mode $mode keeps the other process's fault"
  [ ! -s "$work/out/logs/faults-1.log" ] || fail "mode $mode holds no fault of the app"
done
fails logcatfail "the log could not be collected"
fails logcatfail-second "start 2 of 2: the log could not be collected"
fails logcatempty "the log is empty"
fails logcatempty-second "start 2 of 2: the log is empty"
for mode in notok warm stuck crash dead; do
  gate_run "$mode"
  for kept in logs/processes-before-1.txt logs/am-start-1.log logs/logcat-1.log logs/activities-1.log logs/ui-1.xml screens/start-1.png; do
    [ -s "$work/out/$kept" ] || fail "a start that failed in mode $mode leaves $kept"
  done
done
gate_run forcestopfail
expect "a command with no check of its own fails the gate" "$status" 1
mentions "an unchecked failure still says what failed" "FAILED: unexpected exit 1" "$(cat "$work/out/result.txt")"
fails pidoferr1 "pidof failed with status 1: adb: error: closed"
fails pidoferr "pidof failed with status 255: error: device offline"
fails dead "process is gone"
fails dead-second "start 2 of 2: the app's process is gone"
fails notfront "not in front"
fails dumpsysfail "the activity list could not be read"
fails dumpsysfail-second "start 2 of 2: the activity list could not be read"
fails uidump "the screen could not be dumped"
fails uidump-second "start 2 of 2: the screen could not be dumped"
fails uidump-silent-second "start 2 of 2: the screen dump could not be read"
fails nohierarchy "is not a screen dump"
fails notext "shows no text"
fails othertext "shows no text"
fails page4k "expected 16384-byte pages"
fails noboot "did not boot"

gate_run ok GATE_KVM_DEVICE=/nonexistent
expect "no KVM fails the gate" "$status" 1
mentions "no KVM" "KVM is required" "$output"
gate_run ok RUNNER_ENVIRONMENT=self-hosted
expect "a runner that is not hosted fails the gate" "$status" 1
gate_run ok RUNNER_OS=macOS
expect "a runner that is not Linux fails the gate" "$status" 1
set +e
bad="$(ANDROID_HOME="$sdk" "$gate" "$apk" 'x;rm' "$work/out" 2>&1)"
bad_status=$?
set -e
expect "an application id with a ; is refused" "$bad_status" 2
mentions "bad application id" "not an application id" "$bad"
expect "the gate names its emulator image" "$("$gate" --system-image)" 'system-images;android-35;google_apis_ps16k;x86_64'

# The alignment check, on an APK with one library.
python3 -I - "$work/lib.apk" <<'PY'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], 'w') as z:
    z.writestr('lib/arm64-v8a/libx.so', b'\x7fELF')
    z.writestr('classes.dex', b'dex')
PY
python3 -I - "$work/nolib.apk" <<'PY'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], 'w') as z:
    z.writestr('classes.dex', b'dex')
PY
python3 -I - "$work/notso.apk" <<'PY'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], 'w') as z:
    z.writestr('lib/arm64-v8a/README.txt', b'no library')
PY
align_run() { # align_run <apk> [KEY=value...]
  local file="$1"
  shift
  set +e
  output="$(env ANDROID_HOME="$sdk" ZIPALIGN="$fakes/zipalign" READELF="$fakes/readelf" "$@" "$alignment" "$file" 2>&1)"
  status=$?
  set -e
}
align_run "$work/lib.apk"
expect "libraries aligned to 16 KB pass" "$status" 0
align_run "$work/lib.apk" FAKE_ALIGN=0x1000
expect "a segment aligned to 4 KB fails" "$status" 1
mentions "4 KB segment" "less than 16384" "$output"
align_run "$work/lib.apk" FAKE_ALIGN=0x10000
expect "a segment aligned to 64 KB passes" "$status" 0
align_run "$work/lib.apk" FAKE_ZIPALIGN=bad
expect "a ZIP that does not store the libraries at 16 KB offsets fails" "$status" 1
mentions "zipalign" "zipalign" "$output"
align_run "$work/lib.apk" FAKE_ALIGN=none
expect "a library with no LOAD segment fails" "$status" 1
align_run "$work/nolib.apk"
expect "an APK with no native library fails" "$status" 1
align_run "$work/notso.apk"
expect "an APK with a lib folder and no .so file fails" "$status" 1

[ "$failures" -eq 0 ] || { echo "$failures failed" >&2; exit 1; }
echo "android release scripts: ok"
