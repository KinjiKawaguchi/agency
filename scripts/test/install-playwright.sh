#!/bin/bash
# Tests scripts/ci/install-playwright.sh against stand-ins for npx and sleep: it passes the browsers on, stops at the first try that works, tries
# again when one fails, waits between tries and not after the last, and ends red when every try failed.
#
#   scripts/test/install-playwright.sh
set -euo pipefail
cd "$(dirname "$0")/../.."

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }

# The stand-in npx records its arguments and fails the first FAKE_NPX_FAILS times it is called; the stand-in sleep records the seconds.
mkdir "$work/bin"
cat > "$work/bin/npx" <<'FAKE'
#!/bin/bash
echo "$*" >> "$FAKE_LOG/npx"
calls="$(wc -l < "$FAKE_LOG/npx")"
[ "$calls" -le "${FAKE_NPX_FAILS:-0}" ] && { echo "E: Unable to locate package fonts-unifont" >&2; exit 100; }
exit 0
FAKE
cat > "$work/bin/sleep" <<'FAKE'
#!/bin/bash
echo "$1" >> "$FAKE_LOG/sleep"
FAKE
chmod +x "$work/bin/npx" "$work/bin/sleep"

# run_install <failures of npx> <environment...> -- <browsers...>: the exit status in $status, the output in $output, and the calls in $work/log.
run_install() {
  local fails="$1"
  shift
  local environment=()
  while [ "$1" != "--" ]; do environment+=("$1"); shift; done
  shift
  rm -rf "$work/log" && mkdir "$work/log" && touch "$work/log/npx" "$work/log/sleep"
  status=0
  output="$(env PATH="$work/bin:$PATH" FAKE_LOG="$work/log" FAKE_NPX_FAILS="$fails" "${environment[@]}" scripts/ci/install-playwright.sh "$@" 2>&1)" || status=$?
  npx_calls="$(wc -l < "$work/log/npx")"
  sleeps="$(tr '\n' ' ' < "$work/log/sleep")"
}

run_install 0 PLAYWRIGHT_INSTALL_PAUSE=7 -- chromium firefox
[ "$status" -eq 0 ] || fail "a first try that works: exit $status: $output"
[ "$npx_calls" -eq 1 ] || fail "a first try that works stops there: $npx_calls calls"
[ "$(cat "$work/log/npx")" = "playwright install --with-deps chromium firefox" ] || fail "the browsers are passed on: $(cat "$work/log/npx")"
[ -z "$sleeps" ] || fail "no wait before the first try or after a success: $sleeps"

run_install 2 PLAYWRIGHT_INSTALL_PAUSE=7 -- chromium-headless-shell
[ "$status" -eq 0 ] || fail "a third try that works: exit $status: $output"
[ "$npx_calls" -eq 3 ] || fail "two failures and a pass are three calls: $npx_calls"
[ "$sleeps" = "7 7 " ] || fail "it waits the pause after each failure: '$sleeps'"
case "$output" in *"::warning::Installing the Playwright browsers failed (try 1 of 3)"*"(try 2 of 3)"*) ;; *) fail "each failed try is a warning that names it: $output" ;; esac
case "$output" in *"The package index after the failed try"*) ;; *) fail "a failed try shows the package index: $output" ;; esac

run_install 9 PLAYWRIGHT_INSTALL_PAUSE=7 -- chromium
[ "$status" -eq 1 ] || fail "every try failing ends red: exit $status"
[ "$npx_calls" -eq 3 ] || fail "three tries by default: $npx_calls"
[ "$sleeps" = "7 7 " ] || fail "two waits between three tries and none after the last: '$sleeps'"
case "$output" in *"could not be installed in 3 tries"*) ;; *) fail "the last failure says it gave up: $output" ;; esac

run_install 9 PLAYWRIGHT_INSTALL_PAUSE=0 PLAYWRIGHT_INSTALL_ATTEMPTS=1 -- chromium
[ "$status" -eq 1 ] || fail "one try that fails ends red: exit $status"
[ "$npx_calls" -eq 1 ] || fail "PLAYWRIGHT_INSTALL_ATTEMPTS sets the tries: $npx_calls"
[ -z "$sleeps" ] || fail "no wait after the only try: '$sleeps'"

run_install 1 -- chromium
[ "$status" -eq 0 ] || fail "a second try that works: exit $status: $output"
[ "$sleeps" = "20 " ] || fail "the pause is 20 seconds unless set: '$sleeps'"

[ "$failures" -eq 0 ] || { echo "$failures failures" >&2; exit 1; }
echo "install-playwright.sh: ok"
