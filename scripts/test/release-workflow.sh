#!/bin/bash
# Tests scripts/ci/check-release-workflow.sh: the real workflow files pass, and each step it requires, taken
# out of a copy of them, fails the check and is named.
#
#   scripts/test/release-workflow.sh
#
# CHECK_SCRIPT names the script to test instead of the real one, so that a mutated copy can be tried.
set -euo pipefail
cd "$(dirname "$0")/../.."
check_script="${CHECK_SCRIPT:-$PWD/scripts/ci/check-release-workflow.sh}"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }

# fresh_root: a copy of the three workflow files, in $work/root.
fresh_root() {
  rm -rf "$work/root"
  mkdir -p "$work/root/.github/workflows"
  cp .github/workflows/release.yml .github/workflows/release-please.yml .github/workflows/sbom.yml "$work/root/.github/workflows/"
}
run() { status=0; output="$("$check_script" "$work/root" 2>&1)" || status=$?; }

# broken <what> <file> <sed script> <text the output must hold>: a copy changed by the sed script fails.
broken() {
  fresh_root
  sed -i "$3" "$work/root/.github/workflows/$2"
  if cmp -s ".github/workflows/$2" "$work/root/.github/workflows/$2"; then fail "$1: the change did not apply"; return; fi
  run
  [ "$status" -eq 1 ] || fail "$1: wanted a failure, got $status: $output"
  case "$output" in *"$4"*) ;; *) fail "$1: the output does not hold '$4': $output" ;; esac
}

fresh_root; run
[ "$status" -eq 0 ] || fail "the workflows as they are fail the check: $output"
fresh_root; sed -i 's|^# Release builds of the node for Linux.|# Release builds, in other words, of the node for Linux.|' "$work/root/.github/workflows/release.yml"; run
[ "$status" -eq 0 ] || fail "a change to a comment fails the check: $output"
fresh_root; sed -i 's|^      - name: Trust the checkout|      # - uses: actions/checkout@v0 would keep the token\n      - name: Trust the checkout|' "$work/root/.github/workflows/release.yml"; run
[ "$status" -eq 0 ] || fail "a comment that names a checkout fails the check: $output"
fresh_root; sed -i 's|persist-credentials: false|persist-credentials: false # nothing here needs the token|' "$work/root/.github/workflows/sbom.yml"; run
[ "$status" -eq 0 ] || fail "a comment after the setting fails the check: $output"

broken "the SBOM script is not run" sbom.yml 's|scripts/release/sbom.sh|true|' "sbom.yml has no job 'sbom' that runs scripts/release/sbom.sh"
broken "the SBOM job is gone from the release workflow" release.yml '/^  sbom:/,/^  # Attaches the builds/{/^  sbom:/d;/^  # Attaches the builds/!d}' "release.yml has no job 'sbom'"
broken "the release workflow does not call sbom.yml" release.yml 's|uses: ./.github/workflows/sbom.yml|uses: ./.github/workflows/other.yml|' "release.yml has no job 'sbom' that calls sbom.yml"
broken "the SBOM job is gone from sbom.yml" sbom.yml 's|^  sbom:|  lists:|' "sbom.yml has no job 'sbom'"
broken "the lists are not uploaded" sbom.yml 's|actions/upload-artifact|actions/cache|' "does not upload its lists"
broken "attach does not wait for the SBOMs" release.yml 's|needs: \[linux, sbom\]|needs: linux|' "does not wait for the 'sbom' job"
broken "the checksums are not written" release.yml 's|scripts/release/checksums.sh|true|' "does not write the checksums"
broken "the checksums are not signed" release.yml 's|cosign sign-blob|true|' "does not sign SHA256SUMS"
broken "the bundle has another name" release.yml 's|SHA256SUMS.sigstore.json|SHA256SUMS.sig|' "SHA256SUMS.sigstore.json"
broken "attach has no id-token" release.yml '/^  attach:/,$ s|id-token: write|id-token: none|' "no id-token: write"
broken "the Linux builds run on the system of the runner" release.yml 's|image: ubuntu:22.04@sha256:|image: ubuntu:24.04@sha256:|' "does not build in an Ubuntu 22.04 container"
broken "the Linux builds run in a container with no digest" release.yml 's|image: ubuntu:22.04@sha256:[0-9a-f]*|image: ubuntu:22.04|' "does not build in an Ubuntu 22.04 container"
broken "the Linux job runs its steps under sh" release.yml 's|shell: bash|shell: sh|' "does not name bash as its shell"
broken "the glibc floor is not checked" release.yml 's|scripts/release/glibc-floor.sh|true|' "does not check the glibc floor"
broken "the glibc floor is checked on another file" release.yml 's|glibc-floor.sh target/release/agency|glibc-floor.sh /bin/true|' "does not check the glibc floor"
# shellcheck disable=SC2016  # $TAG is the text of the workflow
broken "the release does not get dist/*" release.yml 's|gh release upload "\$TAG" dist/\*|gh release upload "$TAG" dist/agency.tar.gz|' "does not upload dist/*"
broken "the Linux checkout keeps the token" release.yml '/^  linux:/,/^  sbom:/ s|persist-credentials: false|persist-credentials: true|' "'linux' job does not set persist-credentials: false"
broken "the attach checkout keeps the token" release.yml '/^  attach:/,$ s|persist-credentials: false|persist-credentials: true|' "'attach' job does not set persist-credentials: false"
broken "the SBOM checkout keeps the token" sbom.yml 's|persist-credentials: false|persist-credentials: true|' "'sbom' job does not set persist-credentials: false"
broken "a second checkout of the Linux job keeps the token" release.yml '/^  linux:/,/^  sbom:/ s|^      - name: Trust the checkout|      - uses: actions/checkout@v0\n      - name: Trust the checkout|' "'linux' job does not set persist-credentials: false"
broken "the attach job has no checkout at all" release.yml '/^  attach:/,$ {s|uses: actions/checkout@|uses: actions/other@|;/persist-credentials: false/d}' "'attach' job does not set persist-credentials: false"
broken "a comment names the setting that the Linux checkout lacks" release.yml '/^  linux:/,/^  sbom:/ s|persist-credentials: false|persist-credentials: true # was persist-credentials: false|' "'linux' job does not set persist-credentials: false"
broken "a comment alone holds the setting that the SBOM checkout lacks" sbom.yml 's|^\( *\)persist-credentials: false|\1# persist-credentials: false|' "'sbom' job does not set persist-credentials: false"
broken "the setting has another value than false" sbom.yml 's|persist-credentials: false|persist-credentials: falsey|' "'sbom' job does not set persist-credentials: false"
broken "a second checkout, written as a named step, keeps the token" release.yml '/^  linux:/,/^  sbom:/ s|^      - name: Trust the checkout|      - name: Fetch again\n        uses: actions/checkout@v0\n      - name: Trust the checkout|' "'linux' job does not set persist-credentials: false"
broken "the caller gives no id-token" release-please.yml 's|id-token: write|id-token: none|' "does not give id-token: write"

fresh_root; rm "$work/root/.github/workflows/release.yml"; run
[ "$status" -eq 2 ] || fail "a repository with no release workflow gave $status, not 2"

[ "$failures" -eq 0 ] && echo "release-workflow: ok"
exit "$failures"
