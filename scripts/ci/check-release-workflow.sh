#!/usr/bin/env bash
# Fails when the release workflow no longer makes what a release promises: the SBOMs, and the signed
# checksums over them and the builds (docs/releasing.md, "Checking a release"), and Linux builds that run on
# the glibc that docs/install.md names. Its checkouts must also leave the job's token out of .git/config. The Android
# release must run its start-up gate before it signs, the Play publish must run only by hand, check the signature before
# the owner's approval and hold no key file, and none of the workflows may attach a file to a GitHub Release.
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
play_workflow="$root/.github/workflows/android-play-internal.yml"
resolve_workflow="$root/.github/workflows/resolve-ref.yml"
ci_workflow="$root/.github/workflows/ci.yml"
desktop_workflow="$root/.github/workflows/desktop-release.yml"
snapshot_workflow="$root/.github/workflows/release-snapshot.yml"
approve_workflow="$root/.github/workflows/approve-release-checks.yml"
snapshot_script="$root/scripts/release/open-snapshot-pr.sh"
failures=0

# job_block <file> <job>: the lines of a job.
job_block() {
  awk -v job="$2" '$0 == "  " job ":" { inside = 1; next } inside && /^  [A-Za-z_-]+:/ { exit } inside' "$1"
}
# A check never pipes into `grep -q`: grep stops at its first match, and the writer, cut off by SIGPIPE, makes the
# pipeline fail under pipefail, which reads as "not found" (a forbidden line near the top of a long file passed). It reads
# the text from a here-string instead, which no one cuts off.
# require <description> <job block> <fixed text>: counts a failure when the job does not hold the text.
require() {
  if ! grep -qF -- "$3" <<<"$2"; then
    echo "$1" >&2
    failures=$((failures + 1))
  fi
}

# forbid <description> <file> <fixed text>: counts a failure when a line of the file that is not a comment holds the text.
forbid() {
  if grep -qF -- "$3" <<<"$(grep -v '^[[:space:]]*#' "$2")"; then
    echo "$1" >&2
    failures=$((failures + 1))
  fi
}

# lacks <description> <job block> <fixed text>: counts a failure when a line of the job that is not a comment holds the text.
lacks() {
  if grep -qF -- "$3" <<<"$(printf '%s\n' "$2" | grep -v '^[[:space:]]*#')"; then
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

[ -f "$release" ] && [ -f "$caller" ] && [ -f "$sbom_workflow" ] && [ -f "$android_workflow" ] && [ -f "$play_workflow" ] && [ -f "$resolve_workflow" ] && [ -f "$ci_workflow" ] && [ -f "$desktop_workflow" ] && [ -f "$approve_workflow" ] || { echo "no release workflows in $root" >&2; exit 2; }
sbom_call="$(job_block "$release" sbom)"
sbom="$(job_block "$sbom_workflow" sbom)"
attach="$(job_block "$release" attach)"
linux="$(job_block "$release" linux)"
builds="$(job_block "$caller" builds)"
android_build="$(job_block "$android_workflow" build)"
android_gate="$(job_block "$android_workflow" gate)"
android_sign="$(job_block "$android_workflow" sign)"
android_call="$(job_block "$caller" android-builds)"
play_verify="$(job_block "$play_workflow" verify)"
play_publish="$(job_block "$play_workflow" publish)"
checks_job="$(job_block "$caller" checks)"
approve_job="$(job_block "$approve_workflow" approve)"
resolve_job="$(job_block "$resolve_workflow" resolve)"
release_resolve="$(job_block "$release" resolve)"
android_resolve="$(job_block "$android_workflow" resolve)"
desktop_resolve="$(job_block "$desktop_workflow" resolve)"
snapshot_resolve="$(job_block "$snapshot_workflow" resolve)"
snapshot_job="$(job_block "$snapshot_workflow" snapshot)"
snapshot_checks_job="$(job_block "$snapshot_workflow" checks)"
snapshot_call="$(job_block "$caller" snapshot)"
desktop_crate="$(job_block "$desktop_workflow" crate)"
desktop_build="$(job_block "$desktop_workflow" build)"
desktop_smoke="$(job_block "$desktop_workflow" smoke)"
desktop_sign="$(job_block "$desktop_workflow" sign)"
desktop_build_windows="$(job_block "$desktop_workflow" build-windows)"
desktop_sign_windows="$(job_block "$desktop_workflow" sign-windows)"
desktop_smoke_windows="$(job_block "$desktop_workflow" smoke-windows)"
desktop_call="$(job_block "$caller" desktop-builds)"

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

require_no_kept_token "play verify" "$play_verify"
require_no_kept_token "play publish" "$play_publish"
for trigger in pull_request push: schedule workflow_call merge_group release: repository_dispatch; do
  forbid "android-play-internal.yml listens to '$trigger': it must run only by hand (workflow_dispatch), since it puts a build on Google Play." "$play_workflow" "$trigger"
done
forbid "android-play-internal.yml attaches a file to a GitHub Release (gh release)." "$play_workflow" "gh release"
forbid "android-play-internal.yml uses an action that publishes a GitHub Release." "$play_workflow" "action-gh-release"
forbid "android-play-internal.yml names credentials_json: the Play token must come from the workflow's identity (workload identity federation), never from a key file." "$play_workflow" "credentials_json"
require "the 'verify' job of android-play-internal.yml does not run only on main (if: github.ref == 'refs/heads/main')." "$play_verify" "if: github.ref == 'refs/heads/main'"
require "the 'publish' job of android-play-internal.yml does not run only on main (if: github.ref == 'refs/heads/main')." "$play_publish" "if: github.ref == 'refs/heads/main'"
require "the 'verify' job of android-play-internal.yml does not verify the Sigstore signature of SHA256SUMS (cosign verify-blob)." "$play_verify" "cosign verify-blob"
require "the 'verify' job of android-play-internal.yml does not name the identity of android-release.yml on main for the signature." "$play_verify" "/.github/workflows/android-release.yml@refs/heads/main"
require "the 'verify' job of android-play-internal.yml does not check the sums of the files (sha256sum --check)." "$play_verify" "sha256sum --check"
require "the 'verify' job of android-play-internal.yml does not take the AAB that the signed SHA256SUMS lists (android/release/pick-aab.sh): an AAB added to the artifact would be published." "$play_verify" "android/release/pick-aab.sh"
lacks "the 'verify' job of android-play-internal.yml uses a secret: it runs before the owner's approval and must hold none." "$play_verify" "secrets."
lacks "the 'verify' job of android-play-internal.yml runs in an Environment: the approval belongs to the 'publish' job, after the checks." "$play_verify" "environment:"
lacks "the 'verify' job of android-play-internal.yml has id-token: write: only the 'publish' job may ask for a token." "$play_verify" "id-token: write"
require "the 'publish' job of android-play-internal.yml does not wait for the 'verify' job (needs: verify), so an unchecked build could go to Play." "$play_publish" "needs: verify"
require "the 'publish' job of android-play-internal.yml does not run in the Environment 'play-internal', where the owner's approval and settings are." "$play_publish" "environment: play-internal"
require "the 'publish' job of android-play-internal.yml has no id-token: write, which the workload identity federation needs." "$play_publish" "id-token: write"
require "the 'publish' job of android-play-internal.yml does not first check the owner's settings (android/release/check-play-setup.sh)." "$play_publish" "android/release/check-play-setup.sh"
require "the 'publish' job of android-play-internal.yml does not sign with the upload key (android/release/sign-upload.sh)." "$play_publish" "android/release/sign-upload.sh"
require "the 'publish' job of android-play-internal.yml does not publish with android/release/play-publish.sh." "$play_publish" "android/release/play-publish.sh"
require "the 'publish' job of android-play-internal.yml leaves a credentials file on the runner (create_credentials_file: false is missing)." "$play_publish" "create_credentials_file: false"
require "the 'publish' job of android-play-internal.yml asks for more than the Play scope for its token (access_token_scopes: https://www.googleapis.com/auth/androidpublisher)." "$play_publish" "access_token_scopes: https://www.googleapis.com/auth/androidpublisher"
require "the 'publish' job of android-play-internal.yml does not remove the upload key from the runner (if: always())." "$play_publish" "if: always()"
trap_line="trap 'rm -f \"\$UPLOAD_KEYSTORE\"' EXIT"
require "the signing step of android-play-internal.yml does not remove the upload key itself when it ends (a trap on EXIT), so a step that is cancelled would leave the key on the runner until the last step." "$play_publish" "$trap_line"
# What a release builds is the commit of its tag, named once. A checkout of a bare name takes a branch of that name before a
# tag, so a branch called like the next tag would be built and signed as the release.
require_no_kept_token "resolve" "$resolve_job"
require "resolve-ref.yml does not check out the tag by its full name (refs/tags/<tag>): a branch with the name of the tag would be taken for it." "$resolve_job" "refs/tags/{0}"
require "resolve-ref.yml does not fetch the history (fetch-depth: 0) that the check against main needs." "$resolve_job" "fetch-depth: 0"
require "resolve-ref.yml does not run scripts/release/resolve-ref.sh, which requires the tag's commit to be on main." "$resolve_job" "scripts/release/resolve-ref.sh"
require "the 'resolve' job of release.yml does not call resolve-ref.yml." "$release_resolve" "uses: ./.github/workflows/resolve-ref.yml"
require "the 'resolve' job of android-release.yml does not call resolve-ref.yml." "$android_resolve" "uses: ./.github/workflows/resolve-ref.yml"
# shellcheck disable=SC2016  # the text of the workflow
for file in "$release" "$android_workflow" "$sbom_workflow" "$desktop_workflow"; do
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

# The release pull requests are opened by the workflow's own token, whose pull_request runs are held for approval. Only the checks of those
# runs are attached to a pull request, which is what the ruleset's required checks count (a dispatched run of ci.yml reports on the same commit
# and counts for nothing), so the 'checks' job approves the held ci.yml run of each release branch's newest commit, after the lock file's commit.
# shellcheck disable=SC2016  # the text of the workflow
require "the 'checks' job of release-please.yml does not approve the held ci.yml run (gh api -X POST .../actions/runs/\$run_id/approve): a release pull request would show no checks that its ruleset counts." "$checks_job" 'gh api -X POST "repos/$GH_REPO/actions/runs/$run_id/approve"'
# shellcheck disable=SC2016  # the text of the workflow
lacks "the 'checks' job of release-please.yml dispatches ci.yml (gh workflow run): the checks of a dispatched run are not the pull request's, and the ruleset does not count them." "$checks_job" "gh workflow run"
# shellcheck disable=SC2016  # the text of the workflow
require "the 'checks' job of release-please.yml does not look for the run of the pull_request event of a workflow file for the branch's newest commit (event=pull_request&head_sha=\$sha): it could approve the run of another event or of an older commit." "$checks_job" 'actions/workflows/$3/runs?branch=$1&event=pull_request&head_sha=$2'
require "the 'checks' job of release-please.yml does not try both files (for workflow in ci.yml pr.yml): the pull request needs the held run of each approved." "$checks_job" 'for workflow in ci.yml pr.yml; do'
require "the 'checks' job of release-please.yml does not keep to the runs of this repository (head_repository.full_name == env.GH_REPO): it could approve the run of a fork's pull request." "$checks_job" '.head_repository.full_name == env.GH_REPO'
# shellcheck disable=SC2016  # the text of the workflow
require "the 'checks' job of release-please.yml does not check in the answer that the run is of the pull_request event (.event == \"pull_request\"): the query's event is only a parameter, which GitHub ignores when it is not one it knows." "$checks_job" '.event == "pull_request"'
# shellcheck disable=SC2016  # the text of the workflow
require "the 'checks' job of release-please.yml does not check in the answer that the run is of the branch's newest commit (.head_sha == \$sha): the query's head_sha is only a parameter, which GitHub ignores when it is not one it knows." "$checks_job" '.head_sha == $sha'
# The script of the job reads what release-please said from the environment, never from an expression written into it: a ${{ }} in the script is
# replaced before the shell reads it, so a value with a quote or a $( ) in it would run as shell with the job's token.
checks_run="$(printf '%s\n' "$checks_job" | awk '/^        run: \|/ { grab = 1; next } grab && /^          / { print; next } grab { exit }')"
[ -n "$checks_run" ] || { echo "the 'checks' job of release-please.yml has no run script to read" >&2; failures=$((failures + 1)); }
# shellcheck disable=SC2016  # the text of the workflow
lacks "the script of the 'checks' job of release-please.yml holds a \${{ }} expression: a value from release-please would be put into the shell script, and must come through env instead." "$checks_run" '${{'
require "the 'checks' job of release-please.yml does not wait for 'cargo-lock': the approval would be for a commit that the lock file's commit then replaces." "$checks_job" "needs: [release-please, cargo-lock]"
# The job's permissions are exactly actions: write (approving a run) and contents: read (the branch's newest commit): the lines of its permissions
# block, with blank and comment-only lines inside a block mapping skipped, as YAML skips them, so they cannot hide a scope after them.
checks_permissions="$(printf '%s\n' "$checks_job" | awk '/^    permissions:/ { inside = 1; next } inside && /^[[:space:]]*(#.*)?$/ { next } inside && /^      / { print; next } inside { exit }' | sed 's/[[:space:]]*#.*$//; s/^[[:space:]]*//; /^$/d' | sort | tr '\n' ';')"
if [ "$checks_permissions" != "actions: write;contents: read;" ]; then
  echo "the 'checks' job of release-please.yml has permissions other than exactly 'actions: write' and 'contents: read' (found: $checks_permissions): it only approves a run." >&2
  failures=$((failures + 1))
fi
# shellcheck disable=SC2016  # the text of the workflow
require "the 'checks' job of release-please.yml does not check the branch name against the release branches' pattern before it approves." "$checks_job" "grep -qE '^release-please--branches--main(--components--[a-z]+)?\$'"
lacks "the 'checks' job of release-please.yml checks out the repository: it has no need of it, and holds a write token." "$checks_job" "actions/checkout"
# The held runs are also approved when they are made late (GitHub makes them minutes after a push at times, when the 'checks' job is gone): approve-release-checks.yml
# runs when ci.yml's run ends and approves only the held run of a release branch's newest commit, from this repository. It holds a write token and
# runs on the default branch's code, so it checks out nothing, reads no value into its script, and keeps to exactly these permissions.
# shellcheck disable=SC2016  # the text of the workflow
require "approve-release-checks.yml does not listen to the end of a run of ci.yml or pr.yml (workflow_run, workflows: [ci, pr], types: [completed]): a run made late would stay held." "$(grep -v '^[[:space:]]*#' "$approve_workflow")" "workflows: [ci, pr]"
require "approve-release-checks.yml does not listen to workflow_run." "$(grep -v '^[[:space:]]*#' "$approve_workflow")" "  workflow_run:"
require "approve-release-checks.yml does not listen to the end of a run of ci.yml (types: [completed])." "$(grep -v '^[[:space:]]*#' "$approve_workflow")" "types: [completed]"
forbid "approve-release-checks.yml listens to merge_group: a workflow that writes must not run for a group that has not merged yet." "$approve_workflow" "merge_group:"
forbid "approve-release-checks.yml listens to pull_request_target: it holds a write token and must not run for a pull request's own events." "$approve_workflow" "pull_request_target:"
forbid "approve-release-checks.yml listens to pull_request: it holds a write token and must not run for a pull request's own events." "$approve_workflow" "pull_request:"
require "approve-release-checks.yml does not start from no permissions (permissions: {}): its job names the two it needs." "$(cat "$approve_workflow")" "permissions: {}"
approve_if="$(printf '%s\n' "$approve_job" | grep -E '^    if:' || true)"
# shellcheck disable=SC2016  # the text of the workflow
if [ "$approve_if" != "    if: startsWith(github.event.workflow_run.head_branch, 'release-please--branches--main')" ]; then
  echo "the 'approve' job of approve-release-checks.yml has an if other than the branch-name prefix (startsWith(github.event.workflow_run.head_branch, 'release-please--branches--main')), or none (found: '${approve_if# }'): a run of another branch must take no runner, and a job skipped by a condition on the event's own words about the run (its conclusion, event or repository) never approved a held run; the run is decided from the API's answer in the script." >&2
  failures=$((failures + 1))
fi
approve_permissions="$(printf '%s\n' "$approve_job" | awk '/^    permissions:/ { inside = 1; next } inside && /^[[:space:]]*(#.*)?$/ { next } inside && /^      / { print; next } inside { exit }' | sed 's/[[:space:]]*#.*$//' | tr -d ' ' | tr '\n' ';')"
if [ "$approve_permissions" != "actions:write;contents:read;" ]; then
  echo "the 'approve' job of approve-release-checks.yml has permissions other than exactly 'actions: write' and 'contents: read' (found: $approve_permissions): it only approves a run." >&2
  failures=$((failures + 1))
fi
lacks "the 'approve' job of approve-release-checks.yml checks out the repository: it has no need of it, and holds a write token." "$approve_job" "actions/checkout"
lacks "the 'approve' job of approve-release-checks.yml dispatches ci.yml (gh workflow run): the checks of a dispatched run are not the pull request's, and the ruleset does not count them." "$approve_job" "gh workflow run"
approve_run="$(printf '%s\n' "$approve_job" | awk '/^        run: \|/ { grab = 1; next } grab && /^          / { print; next } grab { exit }')"
[ -n "$approve_run" ] || { echo "the 'approve' job of approve-release-checks.yml has no run script to read" >&2; failures=$((failures + 1)); }
# shellcheck disable=SC2016  # the text of the workflow
lacks "the script of the 'approve' job of approve-release-checks.yml holds a \${{ }} expression: the branch name is put into the shell script before the shell reads it, and must come through env instead." "$approve_run" '${{'
# shellcheck disable=SC2016  # the text of the workflow
require "the 'approve' job of approve-release-checks.yml does not check the branch name against the release branches' pattern before it approves." "$approve_run" "grep -qE '^release-please--branches--main(--components--[a-z]+)?\$'"
# shellcheck disable=SC2016  # the text of the workflow
require "the 'approve' job of approve-release-checks.yml does not read the newest commit of the branch (git/ref/heads/)." "$approve_run" 'gh api "repos/$GH_REPO/git/ref/heads/$BRANCH"'
# shellcheck disable=SC2016  # the text of the workflow
require "the 'approve' job of approve-release-checks.yml does not compare the run's commit with the branch's newest commit: it could approve the run of a commit that a newer push has replaced." "$approve_run" '[ "$newest" != "$SHA" ]'
# shellcheck disable=SC2016  # the text of the workflow
require "the 'approve' job of approve-release-checks.yml does not read the run again (gh api repos/.../actions/runs/\$RUN_ID): it could approve a run that is no longer held." "$approve_run" 'gh api "repos/$GH_REPO/actions/runs/$RUN_ID" |'
# shellcheck disable=SC2016  # the text of the workflow
require "the 'approve' job of approve-release-checks.yml does not check in the answer that the run is of the pull_request event (.event == \"pull_request\")." "$approve_run" '.event == "pull_request"'
require "the 'approve' job of approve-release-checks.yml does not check in the answer that the run is of the file ci.yml (.path == \".github/workflows/ci.yml\"): a workflow's name is not unique, and a run of another file named ci could be approved." "$approve_run" '.path == ".github/workflows/ci.yml"'
require "the 'approve' job of approve-release-checks.yml does not check in the answer that the run is of the file pr.yml (.path == \".github/workflows/pr.yml\"): a workflow's name is not unique, and a run of another file named pr could be approved." "$approve_run" '.path == ".github/workflows/pr.yml"'
# shellcheck disable=SC2016  # the text of the workflow
require "the 'approve' job of approve-release-checks.yml does not check in the answer that the run is of the commit (.head_sha == \$sha)." "$approve_run" '.head_sha == $sha'
# shellcheck disable=SC2016  # the text of the workflow
require "the 'approve' job of approve-release-checks.yml does not check in the answer that the run is of this repository (.head_repository.full_name == \$repo)." "$approve_run" '.head_repository.full_name == $repo'
# shellcheck disable=SC2016  # the text of the workflow
require "the 'approve' job of approve-release-checks.yml does not approve the run (gh api -X POST .../actions/runs/\$RUN_ID/approve)." "$approve_run" 'gh api -X POST "repos/$GH_REPO/actions/runs/$RUN_ID/approve"'
# The desktop release: the packages are started after a real install before the checksums are signed, from the commit that
# resolve-ref.yml named, and nothing goes to a GitHub Release.
require_no_kept_token "desktop crate" "$desktop_crate"
require_no_kept_token "desktop build" "$desktop_build"
require_no_kept_token "desktop smoke" "$desktop_smoke"
require_no_kept_token "desktop sign" "$desktop_sign"
require_no_kept_token "desktop build-windows" "$desktop_build_windows"
require_no_kept_token "desktop sign-windows" "$desktop_sign_windows"
require_no_kept_token "desktop smoke-windows" "$desktop_smoke_windows"
require "the 'resolve' job of desktop-release.yml does not call resolve-ref.yml." "$desktop_resolve" "uses: ./.github/workflows/resolve-ref.yml"
# shellcheck disable=SC2016  # the text of the workflow
for job in crate build smoke sign build-windows sign-windows smoke-windows; do
  require "the '$job' job of desktop-release.yml does not check out the commit that resolve-ref.yml named." "$(job_block "$desktop_workflow" "$job")" 'ref: ${{ needs.resolve.outputs.sha }}'
done
# shellcheck disable=SC2016  # the text of the workflow
require "the 'crate' job of desktop-release.yml does not fail a release that has no app crate." "$desktop_crate" 'if [ -n "$TAG" ]; then'
require "the 'build' job of desktop-release.yml does not build only when the app crate is there, and it must wait for the 'crate' job." "$desktop_build" "needs: [resolve, crate]"
require "the 'build' job of desktop-release.yml does not build the app with cargo build --release --locked -p agency-desktop." "$desktop_build" "cargo build --release --locked -p agency-desktop"
require "the 'build' job of desktop-release.yml does not fetch the pinned AppImage tools (desktop/release/fetch-appimage-tools.sh)." "$desktop_build" "desktop/release/fetch-appimage-tools.sh"
require "the 'build' job of desktop-release.yml does not pack the Debian package (desktop/release/package-deb.sh)." "$desktop_build" "desktop/release/package-deb.sh"
require "the 'build' job of desktop-release.yml does not pack the AppImage (desktop/release/package-appimage.sh)." "$desktop_build" "desktop/release/package-appimage.sh"
require "the 'build' job of desktop-release.yml does not pass --release to the packaging of a release, which is what ties a package to its tag." "$desktop_build" "inputs.tag != '' && '--release'"
require "the 'smoke' job of desktop-release.yml does not wait for the 'build' job (needs)." "$desktop_smoke" "needs: [resolve, build]"
require "the 'smoke' job of desktop-release.yml does not start the packages in a container (docker run) that holds nothing but the system: the runner has the build's libraries, and would hide a library that the package does not name." "$desktop_smoke" "docker run"
# Every container the smoke job starts is pinned, not only one of them.
runs="$(printf '%s\n' "$desktop_smoke" | grep -c 'docker run' || true)"
pinned="$(printf '%s\n' "$desktop_smoke" | grep -c 'ubuntu:24.04@sha256:[0-9a-f]\{64\}' || true)"
if [ "$runs" -lt 2 ] || [ "$runs" -ne "$pinned" ]; then
  echo "the 'smoke' job of desktop-release.yml starts $runs containers (docker run) and pins $pinned of them by digest: it must start two (the package and the AppImage), each pinned by digest." >&2
  failures=$((failures + 1))
fi
# shellcheck disable=SC2016  # the text of the workflow
require "the 'build' job of desktop-release.yml does not fetch the tags with its checkout (fetch-tags: true): the packaging of a release finds the tag of the commit, which a checkout of one commit does not fetch." "$desktop_build" "fetch-tags: true"
require "the 'sign' job of desktop-release.yml has no timeout-minutes." "$desktop_sign" "timeout-minutes:"
require "the 'smoke' job of desktop-release.yml does not start the installed Debian package (smoke-linux.sh deb)." "$desktop_smoke" "/release/smoke-linux.sh deb"
require "the 'smoke' job of desktop-release.yml does not start the AppImage (smoke-linux.sh appimage)." "$desktop_smoke" "/release/smoke-linux.sh appimage"
require "the 'sign' job of desktop-release.yml does not wait for the 'smoke' job (needs), so the release could be signed before its packages have been started." "$desktop_sign" "needs: [resolve, build, smoke, build-windows, sign-windows, smoke-windows, checks-windows]"
require "the 'sign' job of desktop-release.yml signs a release whose app checks on Windows (checks-windows) did not pass: only a run that is not of a tag may go on without them." "$desktop_sign" "(needs.checks-windows.result == 'success' || (inputs.tag == '' && needs.checks-windows.result == 'skipped'))"
require "the 'sign' job of desktop-release.yml does not write the checksums (scripts/release/checksums.sh)." "$desktop_sign" "scripts/release/checksums.sh"
require "the 'sign' job of desktop-release.yml does not sign SHA256SUMS (cosign sign-blob)." "$desktop_sign" "cosign sign-blob"
require "the 'sign' job of desktop-release.yml does not name the signature bundle SHA256SUMS.sigstore.json." "$desktop_sign" "--bundle dist/SHA256SUMS.sigstore.json"
require "the 'sign' job of desktop-release.yml has no id-token: write, which keyless signing needs." "$desktop_sign" "id-token: write"
require "the 'desktop-builds' job of release-please.yml does not call desktop-release.yml." "$desktop_call" "uses: ./.github/workflows/desktop-release.yml"
require "the 'desktop-builds' job of release-please.yml does not give id-token: write to the workflow it calls; the call would be refused at the first release." "$desktop_call" "id-token: write"
# The Windows installer: built from the commit of the tag, signed only when the owner has turned signing on and only in a
# run of a tag, started after a real install before the checksums are signed.
require "the 'build-windows' job of desktop-release.yml does not build only when the app crate is there, and it must wait for the 'crate' job." "$desktop_build_windows" "needs: [resolve, crate]"
require "the 'build-windows' job of desktop-release.yml does not run on a hosted Windows runner." "$desktop_build_windows" "runs-on: windows-2022"
require "the 'build-windows' job of desktop-release.yml does not build the app with cargo build --release --locked -p agency-desktop." "$desktop_build_windows" "cargo build --release --locked -p agency-desktop"
require "the 'build-windows' job of desktop-release.yml does not make the installer (desktop/release/windows/package-installer.sh)." "$desktop_build_windows" "desktop/release/windows/package-installer.sh"
require "the 'build-windows' job of desktop-release.yml does not pass --release to the packaging of a release, which is what ties the installer to its tag." "$desktop_build_windows" "inputs.tag != '' && '--release'"
require "the 'build-windows' job of desktop-release.yml does not fetch the tags with its checkout (fetch-tags: true): the packaging of a release finds the tag of the commit, which a checkout of one commit does not fetch." "$desktop_build_windows" "fetch-tags: true"
require "the 'build-windows' job of desktop-release.yml does not name bash as its shell: the scripts are bash scripts." "$desktop_build_windows" "shell: bash"
require "the 'sign-windows' job of desktop-release.yml does not wait for the 'build-windows' job (needs)." "$desktop_sign_windows" "needs: [resolve, build-windows]"
require "the 'sign-windows' job of desktop-release.yml has no timeout-minutes: a signing request waits for an approval for hours." "$desktop_sign_windows" "timeout-minutes:"
# shellcheck disable=SC2016  # the text of the workflow
require "the 'sign-windows' job of desktop-release.yml does not take its Environment from the run: only the run of a tag may name the Environment 'windows-signing' that holds the SignPath token, so that a pull request's run can never read it." "$desktop_sign_windows" "environment: \${{ inputs.tag != '' && 'windows-signing' || 'windows-unsigned' }}"
# shellcheck disable=SC2016  # the text of the workflow
require "the 'sign-windows' job of desktop-release.yml reads the signing setting in a run that is not of a tag: only the run of a tag may sign." "$desktop_sign_windows" "DESKTOP_WINDOWS_SIGNING: \${{ inputs.tag != '' && vars.DESKTOP_WINDOWS_SIGNING || 'off' }}"
# shellcheck disable=SC2016  # the text of the workflow
require "the 'sign-windows' job of desktop-release.yml does not decide whether to sign with desktop/release/signing-setup.sh, which names the settings that are missing and refuses a value that is not a mode." "$desktop_sign_windows" 'desktop/release/signing-setup.sh >> "$GITHUB_OUTPUT"'
signpath_only="$(printf '%s\n' "$desktop_sign_windows" | grep -c "if: steps.mode.outputs.mode == 'signpath'" || true)"
if [ "$signpath_only" -ne 2 ]; then
  echo "the 'sign-windows' job of desktop-release.yml runs $signpath_only steps only in the mode signpath: both the upload of what is signed and the signing request must, so that an installer is sent for signing only when the owner turned signing on." >&2
  failures=$((failures + 1))
fi
require "the 'sign-windows' job of desktop-release.yml does not wait for the signing request as long as an approval can take (wait-for-completion-timeout-in-seconds: 18000)." "$desktop_sign_windows" "wait-for-completion-timeout-in-seconds: 18000"
require "the 'sign-windows' job of desktop-release.yml does not run on a GitHub-hosted Linux runner: SignPath Foundation needs every job up to the signing request to run on GitHub-hosted runners." "$desktop_sign_windows" "runs-on: ubuntu-24.04"
# The job that gets the SignPath token has exactly contents: read (the lines of its permissions block; blank and comment-only lines
# inside a block mapping are skipped, as YAML skips them, so they cannot hide a scope after them). Nothing in it writes to the repository.
sign_windows_permissions="$(printf '%s\n' "$desktop_sign_windows" | awk '/^    permissions:/ { inside = 1; next } inside && /^[[:space:]]*(#.*)?$/ { next } inside && /^      / { print; next } inside { exit }' | sed 's/[[:space:]]*#.*$//; s/^[[:space:]]*//; /^$/d')"
if [ "$sign_windows_permissions" != "contents: read" ]; then
  echo "the 'sign-windows' job of desktop-release.yml has permissions other than exactly 'contents: read' (found: $(printf '%s' "$sign_windows_permissions" | tr '\n' ';')): it holds the SignPath token, and signs nothing with the workflow's identity." >&2
  failures=$((failures + 1))
fi
# shellcheck disable=SC2016  # the text of the workflow
require "the 'sign-windows' job of desktop-release.yml does not take the signed file from SignPath's output when it signs (from=signed): it would pass on the unsigned one." "$desktop_sign_windows" 'if [ "$MODE" = signpath ]; then from=signed; else from=unsigned; fi'
signpath_uses="$(grep -v '^[[:space:]]*#' "$desktop_workflow" | grep -c 'uses: signpath/' || true)"
signpath_pinned="$(printf '%s\n' "$desktop_sign_windows" | grep -v '^[[:space:]]*#' | grep -c 'uses: signpath/github-action-submit-signing-request@[0-9a-f]\{40\}\( \|$\)' || true)"
if [ "$signpath_uses" -ne 1 ] || [ "$signpath_pinned" -ne 1 ]; then
  echo "desktop-release.yml uses $signpath_uses SignPath actions and pins $signpath_pinned of them by the full commit: it must use signpath/github-action-submit-signing-request once, in the 'sign-windows' job, pinned by its commit, since it gets the SignPath token." >&2
  failures=$((failures + 1))
fi
forbid "the 'sign-windows' job of desktop-release.yml has id-token: nothing in it signs with the workflow's identity." <(printf '%s\n' "$desktop_sign_windows") "id-token"
forbid "desktop-release.yml runs a job on a self-hosted runner: SignPath Foundation signs only a build whose jobs ran on GitHub-hosted runners, and a self-hosted one would hold the release's files." "$desktop_workflow" "self-hosted"
# The token and the settings are the signing job's alone: the jobs that build and start the app never see them.
for job in resolve crate build smoke sign build-windows smoke-windows; do
  if grep -q 'SIGNPATH_' <<<"$(job_block "$desktop_workflow" "$job" | grep -v '^[[:space:]]*#')"; then
    echo "the '$job' job of desktop-release.yml names a SIGNPATH_ setting: the token and the settings are the 'sign-windows' job's alone." >&2
    failures=$((failures + 1))
  fi
done
require "the 'smoke-windows' job of desktop-release.yml does not wait for the 'sign-windows' job (needs): it must start the installer that goes on to the release, signed or not." "$desktop_smoke_windows" "needs: [resolve, sign-windows]"
require "the 'smoke-windows' job of desktop-release.yml does not run on a hosted Windows runner." "$desktop_smoke_windows" "runs-on: windows-2022"
require "the 'smoke-windows' job of desktop-release.yml does not start the installer that was passed on (candidate-windows)." "$desktop_smoke_windows" "name: candidate-windows"
require "the 'smoke-windows' job of desktop-release.yml does not install and start the installer (desktop/release/windows/smoke-windows.sh)." "$desktop_smoke_windows" "desktop/release/windows/smoke-windows.sh"
# shellcheck disable=SC2016  # the text of the workflow
require "the 'smoke-windows' job of desktop-release.yml does not check a signed installer's signature before it starts it (desktop/release/windows/verify-signature.sh)." "$desktop_smoke_windows" "if: needs.sign-windows.outputs.mode == 'signpath'"
require "the 'smoke-windows' job of desktop-release.yml does not require the signature to be SignPath Foundation's." "$desktop_smoke_windows" "--signer 'SignPath Foundation'"
require "the 'smoke-windows' job of desktop-release.yml does not check the product name of the signed installer (--product-name Agency), which SignPath checks when it signs." "$desktop_smoke_windows" "--product-name Agency"
# shellcheck disable=SC2016  # the text of the workflow
require "the 'smoke-windows' job of desktop-release.yml does not check the product version of the signed installer against the one in its name (--product-version)." "$desktop_smoke_windows" '--product-version "$version"'
require "the 'sign' job of desktop-release.yml does not take the installer that was started (candidate-windows) into the files it signs." "$desktop_sign" "name: candidate-windows"
forbid "desktop-release.yml attaches a file to a GitHub Release (gh release): the desktop files stay workflow artifacts until the owner decides to publish." "$desktop_workflow" "gh release"
forbid "desktop-release.yml uses an action that publishes a GitHub Release: the desktop files stay workflow artifacts until the owner decides to publish." "$desktop_workflow" "action-gh-release"
forbid "desktop-release.yml runs a job whatever happened before it (always()): the signing could follow a build that did not start." "$desktop_workflow" "always()"
forbid "desktop-release.yml lets a step fail without failing the job (continue-on-error): a package that did not start could be signed." "$desktop_workflow" "continue-on-error"

# The snapshot of a release is kept by a pull request that the release flow opens with fix-main, and ci.yml is run on its branch (the pull request,
# opened with the workflow's own token, starts no checks). The workflow writes a branch, so it never listens to merge_group (CLAUDE.md, "Workflow"),
# no job of it holds a write token and starts workflows, and its token stays out of .git/config.
require_no_kept_token "snapshot" "$snapshot_job"
require "the 'snapshot' job of release-please.yml does not call release-snapshot.yml: a node tag would leave main red until someone opens the snapshot's pull request." "$snapshot_call" "uses: ./.github/workflows/release-snapshot.yml"
require "the 'snapshot' job of release-please.yml does not give contents: write to the workflow it calls; the call would be refused at the first release." "$snapshot_call" "contents: write"
require "the 'snapshot' job of release-please.yml does not give pull-requests: write to the workflow it calls; the call would be refused at the first release." "$snapshot_call" "pull-requests: write"
require "the 'snapshot' job of release-please.yml does not give actions: write to the workflow it calls; the call would be refused at the first release." "$snapshot_call" "actions: write"
require "the 'resolve' job of release-snapshot.yml does not call resolve-ref.yml." "$snapshot_resolve" "uses: ./.github/workflows/resolve-ref.yml"
require "the 'snapshot' job of release-snapshot.yml does not keep the data of the release (scripts/release/snapshot-data.sh)." "$snapshot_job" "scripts/release/snapshot-data.sh"
require "the 'snapshot' job of release-snapshot.yml does not open the pull request (scripts/release/open-snapshot-pr.sh)." "$snapshot_job" "scripts/release/open-snapshot-pr.sh"
require "the 'snapshot' job of release-snapshot.yml does not wait for the 'resolve' job (needs)." "$snapshot_job" "needs: resolve"
# shellcheck disable=SC2016  # the text of the workflow
require "the 'snapshot' job of release-snapshot.yml does not run only on main: a hand run from another branch would push that branch's commits as the snapshot's." "$snapshot_job" "if: github.ref == 'refs/heads/main'"
require "the 'snapshot' job of release-snapshot.yml does not pass the branch on (the output 'branch'): the 'checks' job would never run." "$snapshot_job" "branch: \${{ steps.pull-request.outputs.branch }}"
require "the 'checks' job of release-snapshot.yml does not wait for the 'snapshot' job (needs), so it would run before the branch exists." "$snapshot_checks_job" "needs: snapshot"
require "the 'checks' job of release-snapshot.yml has no actions: write, which running ci.yml on the branch needs: the pull request would get no checks." "$snapshot_checks_job" "actions: write"
# A pull request opened with the workflow's own token already has runs of ci.yml on its branch, held for approval (event pull_request, conclusion
# action_required, no jobs): only a run of the dispatch itself says that the checks were started, so the guard counts those by their event.
require "the 'checks' job of release-snapshot.yml does not count only the runs made by workflow_dispatch before it dispatches (gh run list --event workflow_dispatch): a held pull_request run would be taken for the checks, and none would be started." "$snapshot_checks_job" "--event workflow_dispatch"
# shellcheck disable=SC2016  # the text of the workflow
require "the 'checks' job of release-snapshot.yml does not run each workflow on the branch by its full ref (gh workflow run \"\$workflow\" --ref \"refs/heads/\$BRANCH\"): a bare name is taken for a branch or a tag." "$snapshot_checks_job" 'gh workflow run "$workflow" --ref "refs/heads/$BRANCH"'
require "the 'checks' job of release-snapshot.yml does not run both ci.yml and pr.yml (for workflow in ci.yml pr.yml): the required check comes from pr.yml once the ruleset says so, and the pull request would have none." "$snapshot_checks_job" 'for workflow in ci.yml pr.yml; do'
# The two jobs' permissions are exactly their scopes (the lines of their permissions blocks; blank and comment-only lines inside a block mapping are
# skipped, as YAML skips them, so they cannot hide a scope after them), not a list of what is refused.
permissions_of() { printf '%s\n' "$1" | awk '/^    permissions:/ { inside = 1; next } inside && /^[[:space:]]*(#.*)?$/ { next } inside && /^      / { print; next } inside { exit }' | sed 's/[[:space:]]*#.*$//; s/^[[:space:]]*//; /^$/d' | tr '\n' ';'; }
if [ "$(permissions_of "$snapshot_job")" != "contents: write;pull-requests: write;" ]; then
  echo "the 'snapshot' job of release-snapshot.yml has permissions other than exactly 'contents: write' and 'pull-requests: write' (found: $(permissions_of "$snapshot_job")): the job that writes the branch must not also start workflows or hold another scope." >&2
  failures=$((failures + 1))
fi
if [ "$(permissions_of "$snapshot_checks_job")" != "actions: write;" ]; then
  echo "the 'checks' job of release-snapshot.yml has permissions other than exactly 'actions: write' (found: $(permissions_of "$snapshot_checks_job")): it only starts a workflow." >&2
  failures=$((failures + 1))
fi
lacks "the 'snapshot' job of release-snapshot.yml starts a workflow (gh workflow run): that belongs to the 'checks' job, which has only that scope." "$snapshot_job" "gh workflow run"
lacks "the 'checks' job of release-snapshot.yml checks out the repository: it needs no code, and a job with actions: write must not run any." "$snapshot_checks_job" "actions/checkout"
require "ci.yml does not listen to workflow_dispatch, so the snapshot pull request, opened with a token that starts no checks, would get none." "$(cat "$ci_workflow")" "workflow_dispatch:"
require "pr.yml does not listen to workflow_dispatch, so the snapshot pull request, opened with a token that starts no checks, would get none." "$(cat "$root/.github/workflows/pr.yml")" "workflow_dispatch:"
forbid "release-snapshot.yml listens to merge_group: a workflow that writes must not run for a group that has not merged yet." "$snapshot_workflow" "merge_group"
require "scripts/release/open-snapshot-pr.sh does not open the pull request with the label fix-main: while main is red for want of the snapshot, the merge daemon takes only fix-main pull requests." "$(cat "$snapshot_script")" "--label fix-main"
# shellcheck disable=SC2016  # the text of the workflow
require "scripts/release/open-snapshot-pr.sh does not say the branch to the next job (the step output 'branch'), which runs ci.yml on it." "$(cat "$snapshot_script")" 'echo "branch=$branch" >> "$GITHUB_OUTPUT"'

if [ "$failures" -gt 0 ]; then
  echo "The release workflow must make the SBOMs and the signed checksums (docs/releasing.md), build Linux releases for the glibc that docs/install.md names, start the Android release before it signs it, and keep the job token out of .git/config." >&2
  exit 1
fi
echo "The release workflow makes the SBOMs and the signed checksums, builds Linux releases for the glibc that docs/install.md names, starts the Android release before it signs it, and keeps the job token out of .git/config."
