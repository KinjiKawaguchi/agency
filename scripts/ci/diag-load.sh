#!/usr/bin/env bash
# On this branch only: the load test of two builds by turns on this runner, beside each of two neighbours. One line a reading goes to the log.
set -uo pipefail
root="$PWD"
number="$1"
turns=('old A' 'new C' 'old C' 'new A')
lscpu | grep -E 'Model name|^CPU\(s\)|Thread|L3|MHz' || true
tree_of() { if [ "$1" = old ]; then echo "$root/old/web"; else echo "$root/web"; fi; }
A=('/devices-custody.spec.ts$' '/devices.spec.ts$' '/heldApproval.spec.ts$' '/keyKept.spec.ts$' '/menuMark.spec.ts$' '/page.spec.ts$')
C=('/keyKept.spec.ts$' '/org-convergence.spec.ts$' '/page.spec.ts$')
: > "$root/diag.txt"
for step in 0 1 2 3; do
  read -r client side <<< "${turns[$(((number + step) % 4))]}"
  if [ "$side" = A ]; then beside=("${A[@]}"); else beside=("${C[@]}"); fi
  cd "$(tree_of "$client")" || exit 1
  set -m
  AGENCY_E2E_PORT=4502 E2E_REPORT_DIR=e2e-report-2 npx playwright test --output e2e-results-2 "${beside[@]}" > "$root/beside-$step.log" 2>&1 &
  neighbour="$!"
  set +m
  rm -f "$root/reading.json"
  LOAD_READING="$root/reading.json" AGENCY_E2E_PORT=4501 E2E_REPORT_DIR=e2e-report-1 npx playwright test --output e2e-results-1 '/claim.spec.ts$' '/drawings-again.spec.ts$' '/load.spec.ts$' > "$root/load-$step.log" 2>&1
  echo "step $step: $client beside $side, code $?, the neighbour is $(kill -0 "$neighbour" 2>/dev/null && echo at work || echo gone)"
  kill -INT -- "-$neighbour" 2>/dev/null
  for _ in {1..50}; do kill -0 "$neighbour" 2>/dev/null || break; sleep 0.2; done
  kill -KILL -- "-$neighbour" 2>/dev/null
  wait "$neighbour"
  echo "$client|$side|$(tr -d '\n' < "$root/reading.json")|$(grep -ah 'e2e file seconds' "$root/load-$step.log" | tail -1)|$(grep -ah 'e2e file seconds' "$root/beside-$step.log" | tail -1)" >> "$root/diag.txt"
  cd "$root" || exit 1
done
echo "DIAG-BEGIN"
cat "$root/diag.txt"
echo "DIAG-END"
exit 0
