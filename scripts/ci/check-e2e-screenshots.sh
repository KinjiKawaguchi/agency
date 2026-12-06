#!/bin/bash
# Fails when a test of the end-to-end runs takes a screenshot by a call of its own: a call of the page's or a locator's `screenshot` is a picture that the
# switch (E2E_SCREENSHOTS, `screenshot(target, options)` of helpers.ts) does not hold back. It reads the sources of web/e2e, web/e2e-browsers and
# web/e2e-nodes, so the end-to-end area runs it: a change to one of them is picked for that area alone.
# Usage: check-e2e-screenshots.sh [repository root]   (default: the current directory)
set -euo pipefail
cd "${1:-.}"
for folder in web/e2e web/e2e-browsers web/e2e-nodes; do
  [ -d "$folder" ] || { echo "$folder is not there: this check would read nothing of it"; exit 1; }
done
found=$(find web/e2e web/e2e-browsers web/e2e-nodes -maxdepth 1 -name '*.ts' ! -name helpers.ts -print0 | xargs -0 -r grep -HnE '\.screenshot\(' || true)
if [ -n "$found" ]; then
  echo "A test of the end-to-end runs takes a screenshot outside the switch; use screenshot(target, options) of ./helpers:"
  printf '%s\n' "$found" | sed 's/^/  /'
  exit 1
fi
