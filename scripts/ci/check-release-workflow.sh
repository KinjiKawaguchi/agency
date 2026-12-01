#!/usr/bin/env bash
# Fails when the release workflow no longer makes what a release promises: the SBOMs, and the signed
# checksums over them and the builds (docs/releasing.md, "Checking a release"), and Linux builds that run on
# the glibc that docs/install.md names. Its checkouts must also leave the job's token out of .git/config. The Android
# release must run its start-up gate before it signs, and neither workflow may attach a file to a GitHub Release.
# Removing a step of release.yml breaks nothing that runs on a pull request, so a release would simply go out
# without it.
#
#   scripts/ci/check-release-workflow.sh [repository root]
#
# It reads the workflow files as text: a job is the lines from its two-space-indented name to the next one. The
# lists are made by sbom.yml, which release.yml's job 'sbom' calls.
set -euo pipefail
root="${1:-$(cd "$(dirname "$0")/../.." && pwd)}"
release="$root/.github/workflows/release.yml"
caller="$root/.github/workflows/release-please.yml"
sbom_workflow="$root/.github/workflows/sbom.yml"
android_workflow="$root/.github/workflows/android-release.yml"
resolve_workflow="$root/.github/workflows/resolve-ref.yml"
snapshot_workflow="$root/.github/workflows/release-snapshot.yml"
snapshot_script="$root/scripts/release/open-snapshot-pr.sh"
failures=0

# job_block <file> <job>: the lines of a job.
job_block() {
  awk -v job="$2" '$0 == "  " job ":" { inside = 1; next } inside && /^  [A-Za-z_-]+:/ { exit } inside' "$1"
}
# require <description> <job block> <fixed text>: counts a failure when the job does not hold the text.
require() {
  if ! printf '%s\n' "$2" | grep -qF -- "$3"; then
    echo "$1" >&2
    failures=$((failures + 1))
  fi
}

# forbid <description> <file> <fixed text>: counts a failure when a line of the file that is not a comment holds the text.
forbid() {
  if grep -v '^[[:space:]]*#' "$2" | grep -qF -- "$3"; then
    echo "$1" >&2
    failures=$((failures + 1))
  fi
}

# require_no_kept_token <job> <job block>: every checkout of the job leaves the job's token out of .git/config. Both
# are counted as whole lines, so a comment that carries the text is not taken for a step or for the setting.
require_no_kept_token() {
  local checkouts kept
  checkouts="$(printf '%s\n' "$2" | grep -cE '^[[:space:]]*(- )?uses: actions/checkout@' || true)"
  kept="$(printf '%s\n' "$2" | grep -cE '^[[:space:]]+persist-credentials: false[[:space:]]*(#.*)?$' || true)"
  if [ "$checkouts" -eq 0 ] || [ "$checkouts" -ne "$kept" ]; then
    echo "a checkout of the '$1' job does not set persist-credentials: false: the job's token would stay in .git/config, where every later step (npm install scripts, build.rs files, apt packages, signing) can read it, and none of them needs it." >&2
    failures=$((failures + 1))
  fi
}

[ -f "$release" ] && [ -f "$caller" ] && [ -f "$sbom_workflow" ] && [ -f "$android_workflow" ] && [ -f "$resolve_workflow" ] || { echo "no release workflows in $root" >&2; exit 2; }
sbom_call="$(job_block "$release" sbom)"
sbom="$(job_block "$sbom_workflow" sbom)"
attach="$(job_block "$release" attach)"
linux="$(job_block "$release" linux)"
builds="$(job_block "$caller" builds)"
android_build="$(job_block "$android_workflow" build)"
android_gate="$(job_block "$android_workflow" gate)"
android_sign="$(job_block "$android_workflow" sign)"
android_call="$(job_block "$caller" android-builds)"
resolve_job="$(job_block "$resolve_workflow" resolve)"
release_resolve="$(job_block "$release" resolve)"
android_resolve="$(job_block "$android_workflow" resolve)"
snapshot_resolve="$(job_block "$snapshot_workflow" resolve)"
snapshot_job="$(job_block "$snapshot_workflow" snapshot)"
checks_job="$(job_block "$snapshot_workflow" checks)"
snapshot_call="$(job_block "$caller" snapshot)"

require "the 'linux' job of release.yml does not build in an Ubuntu 22.04 container, which keeps the binary to the glibc that docs/install.md promises." "$linux" "image: ubuntu:22.04@sha256:"
require "the 'linux' job of release.yml does not name bash as its shell: the steps of a job in a container run under sh, which does not read the arrays of its scripts." "$linux" "shell: bash"
require "the 'linux' job of release.yml does not check the glibc floor (scripts/release/glibc-floor.sh), so a build could need a newer glibc than the release promises." "$linux" "scripts/release/glibc-floor.sh target/release/agency"
require_no_kept_token "linux" "$linux"
require_no_kept_token "attach" "$attach"
require_no_kept_token "sbom" "$sbom"

require "release.yml has no job 'sbom' that calls sbom.yml: a release would carry no SBOM." "$sbom_call" "uses: ./.github/workflows/sbom.yml"
require "sbom.yml has no job 'sbom' that runs scripts/release/sbom.sh: a release would carry no SBOM." "$sbom" "scripts/release/sbom.sh"
require "the 'sbom' job of sbom.yml does not upload its lists as an artifact, so the release cannot carry them." "$sbom" "actions/upload-artifact"
require "the 'attach' job of release.yml does not wait for the 'sbom' job (needs), so the release could go out without the SBOMs." "$attach" "needs: [resolve, linux, sbom]"
require "the 'attach' job of release.yml does not write the checksums (scripts/release/checksums.sh)." "$attach" "scripts/release/checksums.sh"
require "the 'attach' job of release.yml does not sign SHA256SUMS (cosign sign-blob)." "$attach" "cosign sign-blob"
require "the 'attach' job of release.yml does not name the signature bundle SHA256SUMS.sigstore.json, which the release's documentation checks." "$attach" "--bundle dist/SHA256SUMS.sigstore.json"
require "the 'attach' job of release.yml has no id-token: write, which keyless signing needs." "$attach" "id-token: write"
# shellcheck disable=SC2016  # $TAG is the text of the workflow
require "the 'attach' job of release.yml does not upload dist/*, so the SBOMs and the signature would stay out of the release." "$attach" 'gh release upload "$TAG" dist/*'
require "the 'builds' job of release-please.yml does not give id-token: write to the release workflow it calls; the call would be refused at the first release." "$builds" "id-token: write"

require_no_kept_token "android build" "$android_build"
require_no_kept_token "android gate" "$android_gate"
require_no_kept_token "android sign" "$android_sign"
require "the 'build' job of android-release.yml does not check the 16 KB alignment of the native libraries (android/release/check-alignment.sh)." "$android_build" "android/release/check-alignment.sh"
require "the 'gate' job of android-release.yml does not run the start-up gate (android/release/emulator-gate.sh): a release build that crashes at start would count." "$android_gate" "android/release/emulator-gate.sh"
require "the 'sign' job of android-release.yml does not wait for the 'gate' job (needs), so the release could be signed before it has been started." "$android_sign" "needs: [resolve, build, gate]"
require "the 'sign' job of android-release.yml does not write the checksums (scripts/release/checksums.sh)." "$android_sign" "scripts/release/checksums.sh"
require "the 'sign' job of android-release.yml does not sign SHA256SUMS (cosign sign-blob)." "$android_sign" "cosign sign-blob"
require "the 'sign' job of android-release.yml does not name the signature bundle SHA256SUMS.sigstore.json." "$android_sign" "--bundle dist/SHA256SUMS.sigstore.json"
require "the 'sign' job of android-release.yml has no id-token: write, which keyless signing needs." "$android_sign" "id-token: write"
require "the 'android-builds' job of release-please.yml does not call android-release.yml." "$android_call" "uses: ./.github/workflows/android-release.yml"
require "the 'android-builds' job of release-please.yml does not give id-token: write to the workflow it calls; the call would be refused at the first release." "$android_call" "id-token: write"
forbid "android-release.yml attaches a file to a GitHub Release (gh release): the Android files stay workflow artifacts until the owner decides to publish." "$android_workflow" "gh release"
forbid "android-release.yml uses an action that publishes a GitHub Release: the Android files stay workflow artifacts until the owner decides to publish." "$android_workflow" "action-gh-release"

# What a release builds is the commit of its tag, named once. A checkout of a bare name takes a branch of that name before a
# tag, so a branch called like the next tag would be built and signed as the release.
require_no_kept_token "resolve" "$resolve_job"
require "resolve-ref.yml does not check out the tag by its full name (refs/tags/<tag>): a branch with the name of the tag would be taken for it." "$resolve_job" "refs/tags/{0}"
require "resolve-ref.yml does not fetch the history (fetch-depth: 0) that the check against main needs." "$resolve_job" "fetch-depth: 0"
require "resolve-ref.yml does not run scripts/release/resolve-ref.sh, which requires the tag's commit to be on main." "$resolve_job" "scripts/release/resolve-ref.sh"
require "the 'resolve' job of release.yml does not call resolve-ref.yml." "$release_resolve" "uses: ./.github/workflows/resolve-ref.yml"
require "the 'resolve' job of android-release.yml does not call resolve-ref.yml." "$android_resolve" "uses: ./.github/workflows/resolve-ref.yml"
# shellcheck disable=SC2016  # the text of the workflow
for file in "$release" "$android_workflow" "$sbom_workflow"; do
  forbid "$(basename "$file") checks out a ref made from inputs.tag: a name that is not written in full takes a branch before a tag. Check out needs.resolve.outputs.sha (resolve-ref.yml) instead." "$file" 'ref: ${{ inputs.tag'
done
# shellcheck disable=SC2016  # the text of the workflow
for job in linux attach; do
  require "the '$job' job of release.yml does not check out the commit that resolve-ref.yml named." "$(job_block "$release" "$job")" 'ref: ${{ needs.resolve.outputs.sha }}'
done
# shellcheck disable=SC2016
for job in build gate sign; do
  require "the '$job' job of android-release.yml does not check out the commit that resolve-ref.yml named." "$(job_block "$android_workflow" "$job")" 'ref: ${{ needs.resolve.outputs.sha }}'
done
# shellcheck disable=SC2016
require "the 'sbom' job of release.yml does not pass the commit that resolve-ref.yml named to sbom.yml." "$sbom_call" 'sha: ${{ needs.resolve.outputs.sha }}'
# shellcheck disable=SC2016
require "the 'sbom' job of sbom.yml does not check out the commit it was given." "$sbom" 'ref: ${{ inputs.sha || github.sha }}'
require "the 'build' job of android-release.yml does not wait for the 'resolve' job (needs)." "$android_build" "needs: resolve"
require "the 'gate' job of android-release.yml does not wait for the 'resolve' job (needs)." "$android_gate" "needs: [resolve, build]"

# The snapshot of a release is kept by a pull request that the release flow opens with fix-main: opened without the label, it
# waits behind the queue while main is red for want of it. The workflow writes a branch, so it never listens to merge_group
# (CLAUDE.md, "Workflow"), and its token stays out of .git/config.
require_no_kept_token "snapshot" "$snapshot_job"
require "the 'snapshot' job of release-please.yml does not call release-snapshot.yml: a node tag would leave main red until someone opens the snapshot's pull request." "$snapshot_call" "uses: ./.github/workflows/release-snapshot.yml"
require "the 'snapshot' job of release-please.yml does not give contents: write to the workflow it calls; the call would be refused at the first release." "$snapshot_call" "contents: write"
require "the 'snapshot' job of release-please.yml does not give pull-requests: write to the workflow it calls; the call would be refused at the first release." "$snapshot_call" "pull-requests: write"
require "the 'snapshot' job of release-please.yml does not give actions: write to the workflow it calls; the call would be refused at the first release." "$snapshot_call" "actions: write"
require "the 'checks' job of release-snapshot.yml has no actions: write, which running ci.yml on the branch needs: the pull request would get no checks." "$checks_job" "actions: write"
require "the 'checks' job of release-snapshot.yml does not wait for the 'snapshot' job (needs), so it would run before the branch exists." "$checks_job" "needs: snapshot"
require "the 'checks' job of release-snapshot.yml does not run ci.yml on the branch (gh workflow run ci.yml --ref): the pull request, opened with a token that starts no checks, would get none." "$checks_job" "gh workflow run ci.yml --ref"
# A job that writes code to the repository never starts workflows, and the job that starts them has no other scope and no checkout.
refuse() { # <description> <job block> <fixed text>
  if printf '%s\n' "$2" | grep -v '^[[:space:]]*#' | grep -qF -- "$3"; then
    echo "$1" >&2
    failures=$((failures + 1))
  fi
}
refuse "the 'snapshot' job of release-snapshot.yml has an actions scope: the job that writes code to the repository must not also start workflows." "$snapshot_job" "actions:"
refuse "the 'snapshot' job of release-snapshot.yml starts a workflow (gh workflow run): that belongs to the 'checks' job, which has only that scope." "$snapshot_job" "gh workflow run"
refuse "the 'checks' job of release-snapshot.yml has a contents scope: its one scope is actions: write." "$checks_job" "contents:"
refuse "the 'checks' job of release-snapshot.yml has a pull-requests scope: its one scope is actions: write." "$checks_job" "pull-requests:"
refuse "the 'checks' job of release-snapshot.yml checks out the repository: it needs no code, and a job with actions: write must not run any." "$checks_job" "actions/checkout"
require "ci.yml does not listen to workflow_dispatch, so the snapshot pull request, opened with a token that starts no checks, would get none." "$(cat "$root/.github/workflows/ci.yml")" "workflow_dispatch:"
require "the 'resolve' job of release-snapshot.yml does not call resolve-ref.yml." "$snapshot_resolve" "uses: ./.github/workflows/resolve-ref.yml"
require "the 'snapshot' job of release-snapshot.yml does not keep the data of the release (scripts/release/snapshot-data.sh)." "$snapshot_job" "scripts/release/snapshot-data.sh"
require "the 'snapshot' job of release-snapshot.yml does not open the pull request (scripts/release/open-snapshot-pr.sh)." "$snapshot_job" "scripts/release/open-snapshot-pr.sh"
require "the 'snapshot' job of release-snapshot.yml does not wait for the 'resolve' job (needs)." "$snapshot_job" "needs: resolve"
# shellcheck disable=SC2016  # the text of the workflow
require "the 'snapshot' job of release-snapshot.yml does not run only on main: a hand run from another branch would push that branch's commits as the snapshot's." "$snapshot_job" "if: github.ref == 'refs/heads/main'"
forbid "release-snapshot.yml listens to merge_group: a workflow that writes must not run for a group that has not merged yet." "$snapshot_workflow" "merge_group"
require "scripts/release/open-snapshot-pr.sh does not open the pull request with the label fix-main: while main is red for want of the snapshot, the merge daemon takes only fix-main pull requests." "$(cat "$snapshot_script")" "--label fix-main"
# shellcheck disable=SC2016  # the text of the workflow
require "scripts/release/open-snapshot-pr.sh does not say the branch to the next job (the step output 'branch'), which runs ci.yml on it." "$(cat "$snapshot_script")" 'echo "branch=$branch" >> "$GITHUB_OUTPUT"'
require "the 'snapshot' job of release-snapshot.yml does not pass the branch on (the output 'branch'): the 'checks' job would never run." "$(sed -n '/^  snapshot:/,/^  checks:/p' "$snapshot_workflow")" "branch: \${{ steps.pull-request.outputs.branch }}"

if [ "$failures" -gt 0 ]; then
  echo "The release workflow must make the SBOMs and the signed checksums (docs/releasing.md), build Linux releases for the glibc that docs/install.md names, start the Android release before it signs it, and keep the job token out of .git/config." >&2
  exit 1
fi
echo "The release workflow makes the SBOMs and the signed checksums, builds Linux releases for the glibc that docs/install.md names, starts the Android release before it signs it, and keeps the job token out of .git/config."
