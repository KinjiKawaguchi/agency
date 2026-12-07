#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=tools/install_retry.sh
source "$here/install_retry.sh"
scenario=broken
attempts=0
waits=0
install_on_device() {
  attempts=$((attempts + 1))
  if [[ "$scenario" == broken && "$attempts" == 1 ]]; then
    echo 'adb: failed to install app-ffi-x86_64-release.apk: Broken pipe' >&2
    return 1
  fi
  if [[ "$scenario" == slow && "$attempts" == 1 ]]; then
    return 124
  fi
  if [[ "$scenario" == other ]]; then
    echo 'adb: failed to install: INSTALL_FAILED_INVALID_APK' >&2
    return 1
  fi
}
wait_for_device() { waits=$((waits + 1)); }
install_with_retry app.apk
[[ "$attempts" == 2 && "$waits" == 1 ]]
scenario=slow; attempts=0; waits=0
said="$(mktemp)"
install_with_retry app.apk 2>"$said"
[[ "$attempts" == 2 && "$waits" == 1 ]]
grep -Fq 'adb install of app.apk did not finish in its time' "$said"
rm -f "$said"
scenario=other; attempts=0; waits=0
if install_with_retry app.apk 2>/dev/null; then exit 1; fi
[[ "$attempts" == 1 && "$waits" == 0 ]]
printf 'install retry tests passed\n'
