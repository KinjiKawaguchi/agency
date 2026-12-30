#!/usr/bin/env bash
# Takes one reading of the load test for web-load.yml, from web/: the load test in one process and a fixed neighbour in another (scripts/ci/judge_load.py says which files).
# The processes share nothing, as those of run-e2e-leg.sh. The reading is there when the load test has ended, so its neighbour is stopped then.
# The exit code is the one of the process that holds the load test.
set -uo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
base_port="${AGENCY_E2E_PORT:-4173}"

own="$(python3 -I -B "$here/judge_load.py" files 1)" || exit 1
others="$(python3 -I -B "$here/judge_load.py" files 2)" || exit 1
mapfile -t own <<<"$own"
mapfile -t others <<<"$others"

npm run build || exit 1

# With job control on, the neighbour is a process group of its own and hears SIGINT, on which Playwright stops the server and the browser that it started.
set -m
AGENCY_E2E_PORT="$((base_port + 1))" E2E_REPORT_DIR=e2e-report-2 npx playwright test --output e2e-results-2 "${others[@]}" &
neighbour="$!"
set +m
code=0
AGENCY_E2E_PORT="$base_port" E2E_REPORT_DIR=e2e-report-1 npx playwright test --output e2e-results-1 "${own[@]}" || code=$?

if kill -0 "$neighbour" 2>/dev/null; then
  kill -INT -- "-$neighbour"
  for _ in {1..50}; do
    kill -0 "$neighbour" 2>/dev/null || break
    sleep 0.2
  done
  kill -KILL -- "-$neighbour" 2>/dev/null
  wait "$neighbour"
else
  echo 'The neighbour ended before the load test, so there is no reading: it would be an easier one than the others.' >&2
  rm -f "${LOAD_READING:?}"
  code=1
fi
exit "$code"
