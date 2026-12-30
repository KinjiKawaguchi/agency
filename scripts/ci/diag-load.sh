#!/usr/bin/env bash
# On this branch only: the load of two builds by turns on this runner, beside the neighbour of each build. One JSON line a load goes to the log.
set -uo pipefail
root="$PWD"
number="$1"
turns=('old old' 'new new' 'old new' 'new old')
lscpu | grep -E 'Model name|^CPU\(s\)|Thread|L3|MHz' || true
free -m | head -2
cp web/e2e/slowline.spec.ts old/web/e2e/slowline.spec.ts
tree_of() { if [ "$1" = old ]; then echo "$root/old/web"; else echo "$root/web"; fi; }
: > "$root/timeline.jsonl"
for step in 0 1 2 3; do
  read -r client beside <<< "${turns[$(((number + step) % 4))]}"
  set -m
  (cd "$(tree_of "$beside")" && AGENCY_E2E_PORT=4502 E2E_REPORT_DIR=e2e-report-2 exec npx playwright test --output e2e-results-2 /keyKept.spec.ts$ /org-convergence.spec.ts$ /page.spec.ts$ > "$root/beside-$step.log" 2>&1) &
  neighbour="$!"
  set +m
  sleep 15
  (cd "$(tree_of "$client")" && TIMELINE_OUT="$root/timeline.jsonl" TIMELINE_HUNG="$root/hung.jsonl" TIMELINE_TREE="$client beside $beside" AGENCY_E2E_PORT=4501 E2E_REPORT_DIR=e2e-report-1 npx playwright test --output e2e-results-1 /slowline.spec.ts$ > "$root/load-$step.log" 2>&1)
  echo "step $step: $client beside $beside, code $?, the neighbour is $(kill -0 "$neighbour" 2>/dev/null && echo at work || echo gone)"
  kill -INT -- "-$neighbour" 2>/dev/null
  for _ in {1..50}; do kill -0 "$neighbour" 2>/dev/null || break; sleep 0.2; done
  kill -KILL -- "-$neighbour" 2>/dev/null
  wait "$neighbour"
  grep -a 'e2e file seconds' "$root/beside-$step.log" || true
done
echo "DIAG-BEGIN"
cat "$root/timeline.jsonl"
echo "DIAG-END"
[ -s "$root/hung.jsonl" ] && head -c 3000 "$root/hung.jsonl"
exit 0
