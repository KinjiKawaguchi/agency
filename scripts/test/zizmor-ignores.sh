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

# The workflows as they are, with the config of the repository: it holds no ignore now, so the cases below start from a config that holds two.
fresh_real_root() {
  rm -rf "$work/root"
  mkdir -p "$work/root/.github"
  cp -r .github/workflows "$work/root/.github/workflows"
  cp .github/zizmor.yml "$work/root/.github/zizmor.yml"
}
fresh_root() {
  fresh_real_root
  cat > "$work/root/.github/zizmor.yml" <<'CONFIG'
rules:
  excessive-permissions:
    ignore:
      # #1753 until 2027-03-31: the write scope of the whole workflow (contents), to be given to each job.
      - a.yml:13
      # #1753 until 2027-03-31: the write scope of the whole workflow (pull-requests), to be given to each job.
      - a.yml:14
CONFIG
}
run() { status=0; output="$(env "${@:2}" "$check" "$work/root" 2>&1)" || status=$?; }
# fails <what> <text the output must hold> [NAME=value ...]: the root as changed now fails the check.
fails() {
  run x "${@:3}"
  [ "$status" -eq 1 ] || fail "$1: wanted a failure, got $status: $output"
  case "$output" in *"$2"*) ;; *) fail "$1: the output does not hold '$2': $output" ;; esac
}

fresh_real_root; run x TODAY=2026-12-03
[ "$status" -eq 0 ] || fail "the real config fails the check: $output"
fresh_root; run x TODAY=2027-03-31
[ "$status" -eq 0 ] || fail "the day of the date is not past: $output"
fresh_root; fails "a date that has passed" "ended on 2027-03-31 (#1753)" TODAY=2027-04-01

fresh_root; sed -i 's|until 2027-03-31: the write scope of the whole workflow (contents)|until 2027-04-01: the write scope of the whole workflow (contents)|' "$work/root/.github/zizmor.yml"
fails "a date after the latest" "ends on 2027-04-01, after 2027-03-31 (#1753)" TODAY=2026-12-03

fresh_root; sed -i 's|^      - a.yml:13$|      - a.yml|' "$work/root/.github/zizmor.yml"
fails "excessive-permissions ignored for a whole file" "'a.yml' of excessive-permissions covers a whole file"

fresh_root; sed -i 's|^      # #1753 until 2027-03-31: the write scope of the whole workflow (pull-requests).*$|      # no issue and no date|' "$work/root/.github/zizmor.yml"
fails "no issue and no date" "'a.yml:14' has no comment line"
fresh_root; sed -i 's|^      # #1753 until 2027-03-31: the write scope of the whole workflow (pull-requests).*$|      # until 2027-03-31: why|' "$work/root/.github/zizmor.yml"
fails "no issue" "'a.yml:14' has no comment line"
fresh_root; sed -i 's|^      # #1753 until 2027-03-31: the write scope of the whole workflow (pull-requests).*$|      # #1753: why|' "$work/root/.github/zizmor.yml"
fails "no date" "'a.yml:14' has no comment line"
fresh_root; sed -i 's|^      # #1753 until 2027-03-31: the write scope of the whole workflow (pull-requests).*$||' "$work/root/.github/zizmor.yml"
fails "no comment line at all" "'a.yml:14' has no comment line"
fresh_root; sed -i 's|until 2027-03-31|until soon|' "$work/root/.github/zizmor.yml"
fails "a date that is no date" "has no comment line"
fresh_root; printf '      - extra.yml\n' >> "$work/root/.github/zizmor.yml"
fails "a new entry with no comment" "'extra.yml' has no comment line"
fresh_root; sed -i 's|^      - a.yml:14$|      - a.yml:14\n      - other.yml|' "$work/root/.github/zizmor.yml"
fails "an entry after another has no comment of its own" "'other.yml' has no comment line"
fresh_root; sed -i '0,/^    steps:/ s|^    steps:|    steps:\n      # zizmor: ignore[artipacked]|' "$work/root/.github/workflows/pr.yml"
fails "an ignore written in a workflow" "holds a 'zizmor: ignore' comment"
fresh_root; rm "$work/root/.github/zizmor.yml"
run x
[ "$status" -eq 2 ] || fail "no config must be an error, not a pass: $status $output"

[ "$failures" -eq 0 ] && echo "zizmor ignores: ok"
exit "$failures"
