#!/usr/bin/env bash
# On this branch only: the load test of several builds by turns on this runner, each beside the neighbour of web-load.yml from the build that SIDES names.
set -uo pipefail
root="$PWD"
read -r -a sides <<< "$SIDES"
for side in "${sides[@]}"; do
  [[ "$side" =~ ^[0-9a-f]{7,40}:[0-9a-f]{7,40}$ ]] || { echo "not a side: $side" >&2; exit 2; }
done
mapfile -t builds < <(printf '%s\n' "${sides[@]}" | tr ':' '\n' | sort -u)
for build in "${builds[@]}"; do
  git worktree add -q --detach "$RUNNER_TEMP/$build" "$build" || exit 1
  cp -al web/node_modules "$RUNNER_TEMP/$build/web/node_modules"
  rm -rf "$RUNNER_TEMP/$build/web/node_modules/.vite" "$RUNNER_TEMP/$build/web/node_modules/.tmp"
  cp scripts/ci/diag-load.spec.ts "$RUNNER_TEMP/$build/web/e2e/load.spec.ts"
  (cd "$RUNNER_TEMP/$build/web" && npm run build > "$root/build-$build.log" 2>&1) || { tail -20 "$root/build-$build.log"; exit 1; }
done
: > "$root/diag.txt"
: > "$root/quick.jsonl"
count="${#sides[@]}"
for step in $(seq 0 $((count - 1))); do
  side="${sides[$(((10#$TURN + step) % count))]}"
  client="${side%:*}"
  beside="${side#*:}"
  cd "$RUNNER_TEMP/$beside/web" || exit 1
  set -m
  AGENCY_E2E_PORT=4502 E2E_REPORT_DIR=e2e-report-2 npx playwright test --output e2e-results-2 '/keyKept.spec.ts$' '/org-convergence.spec.ts$' '/page.spec.ts$' > "$root/beside-$step.log" 2>&1 &
  neighbour="$!"
  set +m
  cd "$RUNNER_TEMP/$client/web" || exit 1
  rm -f "$root/reading.json"
  TIMELINE_OUT="$root/quick.jsonl" TIMELINE_TREE="$side" LOAD_READING="$root/reading.json" AGENCY_E2E_PORT=4501 E2E_REPORT_DIR=e2e-report-1 npx playwright test --output e2e-results-1 '/claim.spec.ts$' '/drawings-again.spec.ts$' '/load.spec.ts$' > "$root/load-$step.log" 2>&1
  echo "step $step: $side, code $?, the neighbour is $(kill -0 "$neighbour" 2>/dev/null && echo at work || echo gone)"
  kill -INT -- "-$neighbour" 2>/dev/null
  for _ in {1..50}; do kill -0 "$neighbour" 2>/dev/null || break; sleep 0.2; done
  kill -KILL -- "-$neighbour" 2>/dev/null
  wait "$neighbour"
  echo "$client|$beside|$(tr -d '\n' < "$root/reading.json")|$(grep -ah 'e2e file seconds' "$root/load-$step.log" | tail -1)|$(grep -ah 'e2e file seconds' "$root/beside-$step.log" | tail -1)" >> "$root/diag.txt"
done
echo "DIAG-BEGIN"
cat "$root/diag.txt"
echo "DIAG-END"
echo "QUICK-BEGIN"
cat "$root/quick.jsonl"
echo "QUICK-END"
exit 0
