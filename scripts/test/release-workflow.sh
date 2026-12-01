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

# fresh_root: a copy of the six workflow files and the snapshot's pull request script, in $work/root.
fresh_root() {
  rm -rf "$work/root"
  mkdir -p "$work/root/.github/workflows"
  cp .github/workflows/release.yml .github/workflows/release-please.yml .github/workflows/sbom.yml .github/workflows/android-release.yml .github/workflows/resolve-ref.yml .github/workflows/release-snapshot.yml "$work/root/.github/workflows/"
  mkdir -p "$work/root/scripts/release"
  cp scripts/release/open-snapshot-pr.sh "$work/root/scripts/release/"
  cp .github/workflows/ci.yml "$work/root/.github/workflows/"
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
broken "attach does not wait for the SBOMs" release.yml 's|needs: \[resolve, linux, sbom\]|needs: linux|' "does not wait for the 'sbom' job"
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

broken "the Android alignment is not checked" android-release.yml 's|android/release/check-alignment.sh|true|' "does not check the 16 KB alignment"
broken "the Android gate is not run" android-release.yml 's|android/release/emulator-gate.sh|true|' "does not run the start-up gate"
broken "the Android signing does not wait for the gate" android-release.yml 's|needs: \[resolve, build, gate\]|needs: build|' "does not wait for the 'gate' job"
broken "the Android checksums are not written" android-release.yml 's|scripts/release/checksums.sh|true|' "'sign' job of android-release.yml does not write the checksums"
broken "the Android checksums are not signed" android-release.yml 's|cosign sign-blob|true|' "'sign' job of android-release.yml does not sign SHA256SUMS"
broken "the Android bundle has another name" android-release.yml 's|SHA256SUMS.sigstore.json|SHA256SUMS.sig|' "does not name the signature bundle"
broken "the Android sign job has no id-token" android-release.yml '/^  sign:/,$ s|id-token: write|id-token: none|' "'sign' job of android-release.yml has no id-token: write"
broken "the Android caller does not call the workflow" release-please.yml 's|uses: ./.github/workflows/android-release.yml|uses: ./.github/workflows/other.yml|' "does not call android-release.yml"
broken "the Android caller gives no id-token" release-please.yml '/^  android-builds:/,$ s|id-token: write|id-token: none|' "'android-builds' job of release-please.yml does not give id-token: write"
broken "the Android build checkout keeps the token" android-release.yml '/^  build:/,/^  gate:/ s|persist-credentials: false|persist-credentials: true|' "'android build' job does not set persist-credentials: false"
broken "the Android gate checkout keeps the token" android-release.yml '/^  gate:/,/^  sign:/ s|persist-credentials: false|persist-credentials: true|' "'android gate' job does not set persist-credentials: false"
broken "the Android sign checkout keeps the token" android-release.yml '/^  sign:/,$ s|persist-credentials: false|persist-credentials: true|' "'android sign' job does not set persist-credentials: false"
broken "an Android file is attached to a release" android-release.yml 's|^      - name: Collect the files|      - run: gh release upload android-v0.0.1 dist/x.apk\n      - name: Collect the files|' "attaches a file to a GitHub Release"
broken "an Android file is published by an action" android-release.yml 's|^      - name: Collect the files|      - uses: softprops/action-gh-release@v1\n      - name: Collect the files|' "uses an action that publishes a GitHub Release"
fresh_root; sed -i 's|^      - name: Collect the files|      # gh release upload would attach it\n      - name: Collect the files|' "$work/root/.github/workflows/android-release.yml"; run
[ "$status" -eq 0 ] || fail "a comment that names gh release fails the check: $output"

# The commit of a release is named once, from the tag by its full name, and passed on.
# shellcheck disable=SC2016  # ${{ }} is the text of the workflow
{
broken "the tag is checked out by a bare name" resolve-ref.yml "s|format('refs/tags/{0}', inputs.tag)|inputs.tag|" "does not check out the tag by its full name"
broken "the history is not fetched" resolve-ref.yml 's|fetch-depth: 0|fetch-depth: 1|' "does not fetch the history"
broken "the commit is not checked against main" resolve-ref.yml 's|scripts/release/resolve-ref.sh|true|' "does not run scripts/release/resolve-ref.sh"
broken "the resolve checkout keeps the token" resolve-ref.yml 's|persist-credentials: false|persist-credentials: true|' "'resolve' job does not set persist-credentials: false"
broken "release.yml does not resolve the commit" release.yml 's|uses: ./.github/workflows/resolve-ref.yml|uses: ./.github/workflows/other.yml|' "'resolve' job of release.yml does not call resolve-ref.yml"
broken "android-release.yml does not resolve the commit" android-release.yml 's|uses: ./.github/workflows/resolve-ref.yml|uses: ./.github/workflows/other.yml|' "'resolve' job of android-release.yml does not call resolve-ref.yml"
broken "the Linux builds check out the tag by a bare name" release.yml '/^  linux:/,/^  sbom:/ s|ref: ${{ needs.resolve.outputs.sha }}|ref: ${{ inputs.tag \|\| github.sha }}|' "release.yml checks out a ref made from inputs.tag"
broken "the Linux builds check out another commit" release.yml '/^  linux:/,/^  sbom:/ s|ref: ${{ needs.resolve.outputs.sha }}|ref: ${{ github.sha }}|' "'linux' job of release.yml does not check out the commit that resolve-ref.yml named"
broken "the attach job checks out the tag by a bare name" release.yml '/^  attach:/,$ s|ref: ${{ needs.resolve.outputs.sha }}|ref: ${{ inputs.tag }}|' "release.yml checks out a ref made from inputs.tag"
broken "the SBOMs are not made for the named commit" release.yml 's|sha: ${{ needs.resolve.outputs.sha }}|sha: ""|' "does not pass the commit that resolve-ref.yml named to sbom.yml"
broken "the SBOM job checks out the tag by a bare name" sbom.yml 's|ref: ${{ inputs.sha \|\| github.sha }}|ref: ${{ inputs.tag \|\| github.sha }}|' "sbom.yml checks out a ref made from inputs.tag"
broken "the SBOM job ignores the commit it was given" sbom.yml 's|ref: ${{ inputs.sha \|\| github.sha }}|ref: ${{ github.sha }}|' "does not check out the commit it was given"
broken "the Android build checks out the tag by a bare name" android-release.yml '/^  build:/,/^  gate:/ s|ref: ${{ needs.resolve.outputs.sha }}|ref: ${{ inputs.tag \|\| github.sha }}|' "android-release.yml checks out a ref made from inputs.tag"
broken "the Android gate checks out another commit" android-release.yml '/^  gate:/,/^  sign:/ s|ref: ${{ needs.resolve.outputs.sha }}|ref: ${{ github.sha }}|' "'gate' job of android-release.yml does not check out the commit that resolve-ref.yml named"
broken "the Android sign job checks out another commit" android-release.yml '/^  sign:/,$ s|ref: ${{ needs.resolve.outputs.sha }}|ref: ${{ github.sha }}|' "'sign' job of android-release.yml does not check out the commit that resolve-ref.yml named"
broken "the Android build does not wait for resolve" android-release.yml 's|^    needs: resolve|    needs: []|' "'build' job of android-release.yml does not wait for the 'resolve' job"
broken "the Android gate does not wait for resolve" android-release.yml 's|needs: \[resolve, build\]|needs: build|' "'gate' job of android-release.yml does not wait for the 'resolve' job"
fresh_root; sed -i 's|^      - name: Trust the checkout|      # ref: ${{ inputs.tag \|\| github.sha }} would take a branch first\n      - name: Trust the checkout|' "$work/root/.github/workflows/release.yml"; run
[ "$status" -eq 0 ] || fail "a comment that holds the old ref fails the check: $output"
}

# The snapshot of a release is kept by a pull request that the release flow opens with fix-main.
broken "the release flow does not call the snapshot workflow" release-please.yml 's|uses: ./.github/workflows/release-snapshot.yml|uses: ./.github/workflows/other.yml|' "'snapshot' job of release-please.yml does not call release-snapshot.yml"
broken "the snapshot call has no contents: write" release-please.yml '/^  snapshot:/,/^  # The Android build/ s|contents: write|contents: read|' "does not give contents: write to the workflow it calls"
broken "the snapshot call has no pull-requests: write" release-please.yml '/^  snapshot:/,/^  # The Android build/ s|pull-requests: write|pull-requests: read|' "does not give pull-requests: write to the workflow it calls"
broken "the snapshot call has no actions: write" release-please.yml '/^  snapshot:/,/^  # The Android build/ s|actions: write|actions: read|' "does not give actions: write to the workflow it calls"
broken "the checks job has no actions: write" release-snapshot.yml 's|      actions: write|      actions: read|' "'checks' job of release-snapshot.yml has no actions: write"
broken "the snapshot job has an actions scope" release-snapshot.yml '/^  snapshot:/,/^    outputs:/ s|      pull-requests: write|      pull-requests: write\n      actions: write|' "'snapshot' job of release-snapshot.yml has an actions scope"
# shellcheck disable=SC2016  # the text of the workflow
broken "the snapshot job starts a workflow" release-snapshot.yml 's|run: scripts/release/open-snapshot-pr.sh "$TAG"|run: gh workflow run ci.yml --ref main|' "starts a workflow (gh workflow run)"
broken "the checks job has a contents scope" release-snapshot.yml '/^  checks:/,$ s|      actions: write|      actions: write\n      contents: write|' "'checks' job of release-snapshot.yml has a contents scope"
broken "the checks job has a pull-requests scope" release-snapshot.yml '/^  checks:/,$ s|      actions: write|      actions: write\n      pull-requests: write|' "has a pull-requests scope"
broken "the checks job checks out the repository" release-snapshot.yml '/^  checks:/,$ s|    steps:|    steps:\n      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1|' "checks out the repository"
broken "the checks job does not wait for the snapshot" release-snapshot.yml '/^  checks:/,$ s|    needs: snapshot|    needs: resolve|' "'checks' job of release-snapshot.yml does not wait for the 'snapshot' job"
broken "the checks job does not run ci.yml" release-snapshot.yml 's|gh workflow run ci.yml --ref|gh workflow list --ref|' "does not run ci.yml on the branch"
# shellcheck disable=SC2016  # the text of the workflow
broken "the snapshot job does not pass the branch on" release-snapshot.yml 's|      branch: ${{ steps.pull-request.outputs.branch }}|      branch: ""|' "does not pass the branch on"
broken "ci.yml cannot be dispatched" ci.yml 's|^  workflow_dispatch:|  # workflow_dispatch removed|' "ci.yml does not listen to workflow_dispatch"
broken "the snapshot workflow does not resolve the commit" release-snapshot.yml 's|uses: ./.github/workflows/resolve-ref.yml|uses: ./.github/workflows/other.yml|' "'resolve' job of release-snapshot.yml does not call resolve-ref.yml"
broken "the snapshot is not made" release-snapshot.yml 's|scripts/release/snapshot-data.sh|true|' "does not keep the data of the release"
broken "the pull request is not opened" release-snapshot.yml 's|scripts/release/open-snapshot-pr.sh|true|' "does not open the pull request"
# shellcheck disable=SC2016  # the text of the workflow
broken "the snapshot job runs from any branch" release-snapshot.yml "/^  snapshot:/,/^    steps:/ s|if: github.ref == 'refs/heads/main'|if: github.ref != ''|" "does not run only on main"
broken "the snapshot job does not wait for resolve" release-snapshot.yml 's|^    needs: resolve|    needs: []|' "'snapshot' job of release-snapshot.yml does not wait for the 'resolve' job"
broken "the snapshot checkout keeps the token" release-snapshot.yml 's|persist-credentials: false|persist-credentials: true|' "'snapshot' job does not set persist-credentials: false"
broken "the snapshot workflow listens to merge_group" release-snapshot.yml 's|^  workflow_dispatch:|  merge_group:\n  workflow_dispatch:|' "release-snapshot.yml listens to merge_group"
fresh_root; sed -i 's|^# This workflow writes a branch, so it must not listen to merge_group\.|# This workflow writes a branch, so it must not listen to merge_group (a comment).|' "$work/root/.github/workflows/release-snapshot.yml"; run
[ "$status" -eq 0 ] || fail "a comment that names merge_group fails the check: $output"
{
# shellcheck disable=SC2016  # the text of the workflow
fresh_root; sed -i 's|echo "branch=$branch" >> "$GITHUB_OUTPUT"|true|' "$work/root/scripts/release/open-snapshot-pr.sh"; run
}
case "$output" in *"does not say the branch to the next job"*) ;; *) fail "a script that does not say the branch passes the check: $output" ;; esac
fresh_root; sed -i 's|--label fix-main|--label other|' "$work/root/scripts/release/open-snapshot-pr.sh"; run
[ "$status" -eq 1 ] || fail "a pull request without fix-main passes the check: $status $output"
case "$output" in *"does not open the pull request with the label fix-main"*) ;; *) fail "the output does not name the missing label: $output" ;; esac

fresh_root; rm "$work/root/.github/workflows/release.yml"; run
[ "$status" -eq 2 ] || fail "a repository with no release workflow gave $status, not 2"

[ "$failures" -eq 0 ] && echo "release-workflow: ok"
exit "$failures"
