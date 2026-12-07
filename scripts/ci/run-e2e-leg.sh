#!/usr/bin/env bash
# Runs one leg of the browser tests of web/e2e in several processes at once (agency#2400), from web/.
#
#   ../scripts/ci/run-e2e-leg.sh <leg> <legs> <processes>
#
# The mock node keeps its state in memory, so the tests of one process run one at a time; a process has a mock node of its own, the preview server on a port of
# its own (AGENCY_E2E_PORT), and keeps its results and its report in folders of its own. The suite is cut into <legs> * <processes> parts by
# scripts/ci/e2e-shards.py, balanced by the measured time of the files; leg L runs the parts L, L + <legs>, ... one in each process, so that a leg takes about
# a <processes>th of the time its tests would take in one. The client is built once, which `npm run e2e` would do for each process.
# The exit code is the first one that is not zero.
set -uo pipefail

if [ "$#" -ne 3 ] || ! [[ "$1" =~ ^[1-9][0-9]*$ && "$2" =~ ^[1-9][0-9]*$ && "$3" =~ ^[1-9][0-9]*$ ]] || [ "$1" -gt "$2" ]; then
  sed -n '2,11p' "$0" >&2
  exit 2
fi
leg="$1"
legs="$2"
processes="$3"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
base_port="${AGENCY_E2E_PORT:-4173}"

npm run build || exit 1

pids=()
for process in $(seq 1 "$processes"); do
  part="$((leg + (process - 1) * legs))"
  mapfile -t filters < <(python3 -I -B "$here/e2e-shards.py" "$part/$((legs * processes))")
  printf 'Process %s runs part %s of %s: %s test files\n' "$process" "$part" "$((legs * processes))" "${#filters[@]}"
  AGENCY_E2E_PORT="$((base_port + process - 1))" E2E_REPORT_DIR="e2e-report-$process" \
    npx playwright test --output "e2e-results-$process" "${filters[@]}" &
  pids+=("$!")
done

status=0
for pid in "${pids[@]}"; do
  code=0
  wait "$pid" || code=$?
  if [ "$status" -eq 0 ]; then status="$code"; fi
done
exit "$status"
