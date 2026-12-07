#!/usr/bin/env bash
# The start-up gate of an Android release: the release APK, the one R8 has shrunk and the debug key has signed, is
# installed on an emulator with 16 KB pages and started cold twice. A release that does not stay up does not count
# (docs/releasing.md, "The Android and desktop apps").
#
#   emulator-gate.sh <release.apk> <application id> <output directory>
#   emulator-gate.sh --system-image        prints the emulator image the gate boots, for `sdkmanager`
#
# Each start must report as started, leave the app's process alive after GATE_SETTLE_SECONDS (20), leave its activity
# in front, show text of the app on screen, and leave no crash, no ANR and no native fault in the log. The app is
# started with no pairing and no network: what it shows is what a new install shows. The screens, the logs and the
# result are written to the output directory.
#
# Run it only on a disposable hosted Linux runner with KVM: the emulator owns internal ports and the disk it is given.
set -Eeuo pipefail

SYSTEM_IMAGE='system-images;android-35;google_apis_ps16k;x86_64'
if [ "${1:-}" = --system-image ]; then echo "$SYSTEM_IMAGE"; exit 0; fi
[ $# -eq 3 ] || { echo "usage: $0 <release.apk> <application id> <output directory> | --system-image" >&2; exit 2; }
apk="$1"
app_id="$2"
output="$3"
[ -f "$apk" ] || { echo "no APK at $apk" >&2; exit 2; }
case "$app_id" in
  *[!A-Za-z0-9._]* | '' ) echo "not an application id: $app_id" >&2; exit 2 ;;
esac

settle_seconds="${GATE_SETTLE_SECONDS:-20}"
boot_settle_seconds="${GATE_BOOT_SETTLE_SECONDS:-60}"
boot_tries="${GATE_BOOT_TRIES:-90}"
poll_seconds="${GATE_POLL_SECONDS:-2}"
kvm_device="${GATE_KVM_DEVICE:-/dev/kvm}"
starts=2

if [[ "${GITHUB_ACTIONS:-}" != true || "${RUNNER_ENVIRONMENT:-}" != github-hosted || "${RUNNER_OS:-}" != Linux ]]; then
  echo "The gate runs only on a GitHub-hosted Linux runner." >&2
  exit 1
fi
if [[ ! -r "$kvm_device" || ! -w "$kvm_device" ]]; then
  echo "KVM is required; software emulation is not permitted." >&2
  exit 1
fi

sdk="${ANDROID_HOME:?}"
mkdir -p "$output/logs" "$output/screens"
output="$(cd "$output" && pwd)"
export ANDROID_USER_HOME="$output/android-state"
export ANDROID_EMULATOR_HOME="$output/emulator-state"
export ANDROID_AVD_HOME="$output/avd"
export ANDROID_ADB_SERVER_PORT=4701
mkdir -p "$ANDROID_AVD_HOME" "$ANDROID_EMULATOR_HOME" "$ANDROID_USER_HOME"
serial=127.0.0.1:4721
emulator_pid=
adb() { "$sdk/platform-tools/adb" -P 4701 "$@"; }
device() { timeout 60 "$sdk/platform-tools/adb" -P 4701 -s "$serial" "$@"; }

# Invoked by the EXIT trap, including after a failed boot or a failed start.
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
  adb kill-server > /dev/null 2>&1 || true
}
trap cleanup EXIT

fail() {
  echo "GATE FAILED: $*" >&2
  printf 'FAILED: %s\n' "$*" > "$output/result.txt"
  exit 1
}

# Any command that fails without a check of its own still leaves a line in result.txt, naming the command.
trap 'status=$?; [[ -s "$output/result.txt" ]] && [[ "$(head -c 7 "$output/result.txt")" == FAILED: ]] || printf "FAILED: unexpected exit %s at line %s: %s\n" "$status" "$LINENO" "$BASH_COMMAND" | tee "$output/result.txt" >&2 || true' ERR

# The id of the app's process, or nothing. pidof exits 1 with no output when there is none; any other failure is an adb or device failure.
process_id() {
  local found status=0
  found="$(device shell pidof "$app_id")" || status=$?
  found="$(printf '%s' "$found" | tr -d '\r')"
  if [[ "$status" != 0 && ( "$status" != 1 || -n "$found" ) ]]; then
    fail "pidof failed with status $status: $found"
  fi
  process_found="$found"
}

boot() {
  printf 'no\n' | "$sdk/cmdline-tools/latest/bin/avdmanager" create avd \
    --name release16k --package "$SYSTEM_IMAGE" --device pixel_2 --path "$ANDROID_AVD_HOME/device" \
    > "$output/logs/avd.log" 2>&1
  adb start-server
  # 4 GB: with 3 GB the emulator'"'"'s own low-memory killer took the app'"'"'s process while Google'"'"'s search app and WebView services were starting (12/2, "Kill
  # 'io.github.kinjikawaguchi.agency' ... reason: min watermark is breached"), and the system started it again, which the gate read as a restart.
  "$sdk/emulator/emulator" @release16k -no-window -no-audio -no-snapshot \
    -no-boot-anim -no-metrics -accel on -gpu swiftshader -cores 2 -memory 4096 \
    -ports 4720,4721 -feature '-Vulkan,-GnssGrpcV1,-ModemSimulator,-NetsimWebUi,-NetsimCliUi' \
    > "$output/logs/emulator.log" 2>&1 &
  emulator_pid=$!
  local booted=false
  for _ in $(seq 1 "$boot_tries"); do
    kill -0 "$emulator_pid" 2> /dev/null || fail "the emulator exited before it booted (see logs/emulator.log)"
    timeout 5 "$sdk/platform-tools/adb" -P 4701 connect "$serial" > /dev/null 2>&1 || true
    if [[ "$(device shell getprop sys.boot_completed 2> /dev/null | tr -d '\r')" == 1 ]]; then
      booted=true
      break
    fi
    sleep "$poll_seconds"
  done
  [[ "$booted" == true ]] || fail "the emulator did not boot within the deadline"
  # sys.boot_completed comes before the system has stopped its own start-up work (package scans, Settings indexing), which can crash the system or leave a start unmeasured.
  sleep "$boot_settle_seconds"
}

boot
page_size="$(device shell getconf PAGE_SIZE | tr -d '\r')"
[[ "$page_size" == 16384 ]] || fail "expected 16384-byte pages, the emulator has $page_size"
printf 'page_size=%s\n' "$page_size" > "$output/result.txt"

device install -r "$apk" > "$output/logs/install.log" 2>&1 || fail "the release APK did not install (see logs/install.log)"
component="$(device shell cmd package resolve-activity --brief -c android.intent.category.LAUNCHER "$app_id" | tr -d '\r' | tail -n 1)"
[[ "$component" == "$app_id"/* ]] || fail "the app has no launcher activity (resolved: '$component')"

# A start is first run and every piece of evidence collected, then the evidence is checked: a failed start always leaves its log, screen dump and screenshot.
# A collection that fails is remembered here and fails the gate in check_start; nothing is read from an earlier start.
collect_start() { # <start>
  local n="$1"
  rc_ps_before=0 rc_ps_after=0 rc_clear=0 rc_am=0 rc_logcat=0 rc_dumpsys=0 rc_rm=0 rc_dump=0 rc_cat=0 rc_shot=0
  device shell am force-stop "$app_id" > /dev/null
  process_id
  pid_before="$process_found"
  # Which pid is which process, before and after the start, so that a fault of a process that started earlier can be told from the app's.
  device shell ps -A -o PID,NAME > "$output/logs/processes-before-$n.txt" 2>&1 || rc_ps_before=$?
  device logcat -b all -c || rc_clear=$?
  device shell am start -W -n "$component" > "$output/logs/am-start-$n.log" 2>&1 || rc_am=$?
  sleep "$settle_seconds"
  device logcat -d -b all -v brief > "$output/logs/logcat-$n.log" 2>&1 || rc_logcat=$?
  process_id
  pid="$process_found"
  device shell ps -A -o PID,NAME > "$output/logs/processes-after-$n.txt" 2>&1 || rc_ps_after=$?
  device shell dumpsys activity activities > "$output/logs/activities-$n.log" 2>&1 || rc_dumpsys=$?
  # The dump is written to a file on the device; remove the last start's file so a failed dump cannot be read as this start's.
  device shell rm -f /sdcard/ui.xml > /dev/null 2>&1 || rc_rm=$?
  device shell uiautomator dump /sdcard/ui.xml > "$output/logs/ui-dump-$n.log" 2>&1 || rc_dump=$?
  device shell cat /sdcard/ui.xml > "$output/logs/ui-$n.xml" 2>&1 || rc_cat=$?
  device exec-out screencap -p > "$output/screens/start-$n.png" || rc_shot=$?
}

other_fault_note() { # <start>
  [[ -s "$output/logs/other-faults-$1.log" ]] || return 0
  printf '; another process crashed first: %s' "$(head -n 1 "$output/logs/other-faults-$1.log")"
}

# The pids the app's main process was started under in a start's log, one per line. The log is cleared right before the start, so these are all of that start.
app_main_pids() { # <log>
  sed -n -e "s/.*am_proc_start.*\[[0-9]*,\([0-9][0-9]*\),[0-9]*,${app_id},.*/\1/p" -e "s/.*Start proc \([0-9][0-9]*\):${app_id}\/.*/\1/p" "$1" | sort -un
}

# The kills of the emulator's low-memory killer that took one of the app's processes (the pids given) in a start's log: "pid <pid>: <reason>", one per line. A kill of any other process
# is not the app's. It only says why the app's process went; the gate still fails, since the app was not running as it should.
lowmem_kills() { # <log> <pid>...
  local log="$1" pid line reason
  shift
  for pid in "$@"; do
    line="$(grep -E "lowmemorykiller.*Kill '${app_id}' \(${pid}\)" "$log" | sed -n 1p || true)"
    [[ -n "$line" ]] || continue
    reason="$(printf '%s' "$line" | sed -n 's/.*reason: *//p')"
    printf 'pid %s: %s\n' "$pid" "${reason:-no reason given}"
  done
}

# Sorts the faults of a log into the app's own (any process named like the app) and the emulator's other processes (the launcher, system services).
# What it cannot attribute counts as the app's. A fault of another process still fails the gate through the checks of the app's own state: its process, its activity in front, its text.
# A native fault is another process's only when it is positively one: its pid is listed under another name before or after the start or started in this log under another name, or it is the system server. A pid it cannot map is the app's.
classify_faults() { # <log> <the app's faults out> <other processes' faults out> <process lists>
  local pids others log="$1" mine="$2" others_out="$3"
  shift 3
  pids="$(sed -n -e "s/.*am_proc_start.*\[[0-9]*,\([0-9][0-9]*\),[0-9]*,${app_id}[,:].*/\1/p" -e "s/.*Start proc \([0-9][0-9]*\):${app_id}[\/:].*/\1/p" "$log" | sort -u | tr '\n' ' ')"
  others="$({
    sed -n -e 's/.*am_proc_start.*\[[0-9]*,\([0-9][0-9]*\),[0-9]*,\([^,]*\),.*/\1 \2/p' -e 's/.*Start proc \([0-9][0-9]*\):\([^\/ ]*\)[\/ ].*/\1 \2/p' "$log"
    awk '$1 ~ /^[0-9]+$/ { print $1, $2 }' "$@"
  } | awk -v app="$app_id" '$2 != app && index($2, app ":") != 1 { printf " %s", $1 }')"
  : > "$mine"
  : > "$others_out"
  awk -v app="$app_id" -v pids=" $pids" -v others=" $others " -v appfile="$mine" -v otherfile="$others_out" '
    function isapp(name) { return name == app || index(name, app ":") == 1 }
    held != "" {
      dest = appfile
      if (match($0, /Process: [^,]+/) && !isapp(substr($0, RSTART + 9, RLENGTH - 9))) dest = otherfile
      print held > dest
      print $0 > dest
      held = ""
      next
    }
    /FATAL EXCEPTION/ { held = $0; next }
    /ANR in / {
      dest = appfile
      if (match($0, /ANR in [^ ]+/) && !isapp(substr($0, RSTART + 7, RLENGTH - 7))) dest = otherfile
      print $0 > dest
      next
    }
    /Fatal signal/ {
      dest = appfile
      if (match($0, /pid [0-9]+ \([^)]*\)/)) {
        split(substr($0, RSTART, RLENGTH), tok, " ")
        comm = tok[3]
        gsub(/[()]/, "", comm)
        if (index(pids, " " tok[2] " ") == 0 && index($0, app) == 0 && (index(others, " " tok[2] " ") > 0 || comm == "system_server")) dest = otherfile
      }
      print $0 > dest
    }
    END { if (held != "") print held > appfile }
  ' "$log"
}

check_faults() { # <label> <start>
  local log="$output/logs/logcat-$2.log" mine="$output/logs/faults-$2.log" others="$output/logs/other-faults-$2.log"
  classify_faults "$log" "$mine" "$others" "$output/logs/processes-before-$2.txt" "$output/logs/processes-after-$2.txt"
  [[ ! -s "$others" ]] || printf '%s: faults of other processes, kept in logs/other-faults-%s.log: %s\n' "$1" "$2" "$(head -n 1 "$others")" | tee -a "$output/notes.txt" >&2
  [[ ! -s "$mine" ]] || fail "$1: the log has a crash, an ANR or a native fault of the app: $(head -n 1 "$mine")"
}

check_start() { # <start> <the pid of the start before, or empty>
  local n="$1" before="$2" am="$output/logs/am-start-$1.log"
  [[ -z "$pid_before" ]] || fail "$label: the app is still running after force-stop, so the start would not be a cold start"
  [[ "$rc_ps_before" == 0 && "$rc_ps_after" == 0 ]] || fail "$label: the process list could not be read (see logs/processes-*-$n.txt)"
  [[ -s "$output/logs/processes-before-$n.txt" && -s "$output/logs/processes-after-$n.txt" ]] || fail "$label: the process list is empty (see logs/processes-*-$n.txt)"
  [[ "$rc_clear" == 0 ]] || fail "$label: the log could not be cleared"
  [[ "$rc_am" == 0 ]] || fail "$label: am start failed (see logs/am-start-$n.log)"
  grep -q '^Status: ok' "$am" || fail "$label: the activity did not report as started (see logs/am-start-$n.log)"
  # The process was absent before the start and is present after it (checked below). am can report UNKNOWN when it could not time the launch, but never COLD for a launch of a live process, and never WARM or HOT here.
  grep -Eq '^LaunchState: (COLD|UNKNOWN)' "$am" || fail "$label: the start was not a cold start (see logs/am-start-$n.log)"
  # The fault check reads this log, so a log that was not collected is a failed gate, not a clean one.
  [[ "$rc_logcat" == 0 ]] || fail "$label: the log could not be collected (see logs/logcat-$n.log)"
  [[ -s "$output/logs/logcat-$n.log" ]] || fail "$label: the log is empty, so the start was not checked for crashes"
  check_faults "$label" "$n"
  [[ -n "$pid" ]] || fail "$label: the app's process is gone after $settle_seconds seconds$(other_fault_note "$n")"
  [[ "$pid" != "$before" ]] || fail "$label: the app has the same process ($pid) as the start before, so it was not started again"
  local started
  mapfile -t started < <(app_main_pids "$output/logs/logcat-$n.log")
  [[ "${#started[@]}" -gt 0 ]] || fail "$label: the log does not show the app's process being started (see logs/logcat-$n.log)"
  if [[ "${#started[@]}" -ne 1 ]]; then
    local killed
    killed="$(lowmem_kills "$output/logs/logcat-$n.log" "${started[@]}")"
    if [[ -n "$killed" ]]; then
      fail "$label: the app's process was started ${#started[@]} times in this start (pids ${started[*]}) because the emulator's low-memory killer took it ($killed): the emulator is short of memory, the app did not restart itself (see logs/logcat-$n.log)"
    fi
    fail "$label: the app's process was started ${#started[@]} times in this start (pids ${started[*]}), so something restarted it (see logs/logcat-$n.log)"
  fi
  [[ "${started[0]}" == "$pid" ]] || fail "$label: the app runs as pid $pid but the log shows it started as pid ${started[0]} (see logs/logcat-$n.log)"
  [[ "$rc_dumpsys" == 0 ]] || fail "$label: the activity list could not be read (see logs/activities-$n.log)"
  grep -qF -- "$app_id" <<<"$(grep -i 'ResumedActivity' "$output/logs/activities-$n.log")" || fail "$label: the app's activity is not in front"
  [[ "$rc_rm" == 0 ]] || fail "$label: the last screen dump could not be removed"
  [[ "$rc_dump" == 0 ]] || fail "$label: the screen could not be dumped (see logs/ui-dump-$n.log)"
  [[ "$rc_cat" == 0 ]] || fail "$label: the screen dump could not be read (see logs/ui-$n.xml)"
  grep -q '<hierarchy' "$output/logs/ui-$n.xml" || fail "$label: the screen dump is not a screen dump (see logs/ui-$n.xml)"
  grep -Eq "text=\"[^\"]+\"[^>]*package=\"$app_id\"" "$output/logs/ui-$n.xml" || fail "$label: the app shows no text (see logs/ui-$n.xml)"
  [[ "$rc_shot" == 0 ]] || fail "$label: the screenshot could not be taken"
}

previous_pid=""
for start in $(seq 1 "$starts"); do
  label="start $start of $starts"
  collect_start "$start"
  check_start "$start" "$previous_pid"
  previous_pid="$pid"
  printf '%s: ok\n' "$label" >> "$output/result.txt"
done
cat "$output/result.txt"
