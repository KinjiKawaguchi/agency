#!/usr/bin/env bash
# Checks the actionlint that was built (scripts/ci/build-actionlint.sh): its version line names the patch, it accepts a workflow that uses each of GitHub's
# parallel-step keys (scripts/test/actionlint-parallel/ok-*.yaml), and it rejects each of the err-*.yaml with the message that file names in its first line
# (`# expect: <text>`): a `wait` for an ID no earlier background step has, a step a `parallel` group does not allow.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
bin="${1:?usage: check-actionlint-patch.sh <actionlint>}"
# shellcheck source=.github/actionlint/pin.env
. "$root/.github/actionlint/pin.env"
fixtures="$root/scripts/test/actionlint-parallel"
failures=0
fail() { echo "check-actionlint-patch: $*" >&2; failures=$((failures + 1)); }

expected_version="${ACTIONLINT_VERSION}+${ACTIONLINT_PATCH_NAME}"
version="$("$bin" -version | sed -n 1p)"
[ "$version" = "$expected_version" ] || fail "the version line is '$version', not '$expected_version': this is not the patched build"

shopt -s nullglob
oks=("$fixtures"/ok-*.yaml)
errs=("$fixtures"/err-*.yaml)
[ "${#oks[@]}" -gt 0 ] && [ "${#errs[@]}" -gt 0 ] || fail "there are no fixtures in $fixtures"
for file in "${oks[@]}"; do
  if ! output="$("$bin" -no-color "$file" 2>&1)"; then
    fail "$(basename "$file") is refused: $output"
  fi
done
for file in "${errs[@]}"; do
  expect="$(sed -n '1s/^# expect: //p' "$file")"
  [ -n "$expect" ] || { fail "$(basename "$file") has no '# expect:' line"; continue; }
  if output="$("$bin" -no-color "$file" 2>&1)"; then
    fail "$(basename "$file") is accepted"
  elif ! grep -qF -- "$expect" <<<"$output"; then
    fail "$(basename "$file") is refused, but not with '$expect': $output"
  fi
done
[ "$failures" -eq 0 ] || exit 1
echo "the patched actionlint ($version) knows the parallel steps: ${#oks[@]} workflow(s) accepted, ${#errs[@]} refused as written"
