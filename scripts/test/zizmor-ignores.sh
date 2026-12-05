#!/usr/bin/env bash
# Tests scripts/ci/check-zizmor-ignores.sh: the real config passes, and an ignore with no issue, no date, a date that has
# passed, or written in a workflow fails and is named.
set -euo pipefail
cd "$(dirname "$0")/../.."
check="$PWD/scripts/ci/check-zizmor-ignores.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }

fresh_root() {
  rm -rf "$work/root"
  mkdir -p "$work/root/.github"
  cp -r .github/workflows "$work/root/.github/workflows"
  cp .github/zizmor.yml "$work/root/.github/zizmor.yml"
}
run() { status=0; output="$(env "${@:2}" "$check" "$work/root" 2>&1)" || status=$?; }
# fails <what> <text the output must hold> [NAME=value ...]: the root as changed now fails the check.
fails() {
  run x "${@:3}"
  [ "$status" -eq 1 ] || fail "$1: wanted a failure, got $status: $output"
  case "$output" in *"$2"*) ;; *) fail "$1: the output does not hold '$2': $output" ;; esac
}

fresh_root; run x TODAY=2026-12-03
[ "$status" -eq 0 ] || fail "the real config fails the check: $output"
fresh_root; run x TODAY=2027-03-31
[ "$status" -eq 0 ] || fail "the day of the date is not past: $output"
fresh_root; fails "a date that has passed" "ended on 2027-03-31 (#1752)" TODAY=2027-04-01

fresh_root; sed -i 's|until 2027-03-31: workflow_run|until 2027-04-01: workflow_run|' "$work/root/.github/zizmor.yml"
fails "a date after the latest" "ends on 2027-04-01, after 2027-03-31 (#1752)" TODAY=2026-12-03

fresh_root; printf '  excessive-permissions:\n    ignore:\n      # #1753 until 2027-03-31: a whole file.\n      - release-please.yml\n' >> "$work/root/.github/zizmor.yml"
fails "excessive-permissions ignored for a whole file" "'release-please.yml' of excessive-permissions covers a whole file"

fresh_root; sed -i 's|^      # #1752 until 2027-03-31: .*$|      # no issue and no date|' "$work/root/.github/zizmor.yml"
fails "no issue and no date" "'approve-release-checks.yml' has no comment line"
fresh_root; sed -i 's|^      # #1752 until 2027-03-31: .*$|      # until 2027-03-31: why|' "$work/root/.github/zizmor.yml"
fails "no issue" "'approve-release-checks.yml' has no comment line"
fresh_root; sed -i 's|^      # #1752 until 2027-03-31: .*$|      # #1752: why|' "$work/root/.github/zizmor.yml"
fails "no date" "'approve-release-checks.yml' has no comment line"
fresh_root; sed -i 's|^      # #1752 until 2027-03-31: .*$||' "$work/root/.github/zizmor.yml"
fails "no comment line at all" "'approve-release-checks.yml' has no comment line"
fresh_root; sed -i 's|until 2027-03-31|until soon|' "$work/root/.github/zizmor.yml"
fails "a date that is no date" "has no comment line"
fresh_root; printf '      - extra.yml\n' >> "$work/root/.github/zizmor.yml"
fails "a new entry with no comment" "'extra.yml' has no comment line"
fresh_root; sed -i 's|^      - approve-release-checks.yml$|      - approve-release-checks.yml\n      - other.yml|' "$work/root/.github/zizmor.yml"
fails "an entry after another has no comment of its own" "'other.yml' has no comment line"
fresh_root; sed -i '0,/^    steps:/ s|^    steps:|    steps:\n      # zizmor: ignore[artipacked]|' "$work/root/.github/workflows/pr-title.yml"
fails "an ignore written in a workflow" "holds a 'zizmor: ignore' comment"
fresh_root; rm "$work/root/.github/zizmor.yml"
run x
[ "$status" -eq 2 ] || fail "no config must be an error, not a pass: $status $output"

[ "$failures" -eq 0 ] && echo "zizmor ignores: ok"
exit "$failures"
