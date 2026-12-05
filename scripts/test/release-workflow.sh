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

# fresh_root: a copy of the workflow files and of the snapshot's pull request script, in $work/root.
fresh_root() {
  rm -rf "$work/root"
  mkdir -p "$work/root/.github/workflows"
  cp .github/workflows/release.yml .github/workflows/approve-release-checks.yml .github/workflows/release-please.yml .github/workflows/sbom.yml .github/workflows/android-release.yml .github/workflows/android-play-internal.yml .github/workflows/resolve-ref.yml .github/workflows/ci.yml .github/workflows/desktop-release.yml .github/workflows/release-snapshot.yml .github/workflows/pr.yml "$work/root/.github/workflows/"
  mkdir -p "$work/root/scripts/release"
  cp scripts/release/open-snapshot-pr.sh "$work/root/scripts/release/"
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

for trigger in pull_request push: schedule workflow_call merge_group release: repository_dispatch; do
  broken "the Play workflow listens to $trigger" android-play-internal.yml "s|^  workflow_dispatch:|  $trigger\n  workflow_dispatch:|" "listens to '$trigger'"
done
broken "the Play workflow attaches a file to a release" android-play-internal.yml 's|^      - name: Take the one AAB|      - run: gh release upload android-v0.0.1 x\n      - name: Take the one AAB|' "attaches a file to a GitHub Release"
broken "the Play workflow uses a release action" android-play-internal.yml 's|^      - name: Take the one AAB|      - uses: softprops/action-gh-release@v1\n      - name: Take the one AAB|' "uses an action that publishes a GitHub Release"
broken "the Play workflow uses a key file" android-play-internal.yml 's|^          create_credentials_file: false|          credentials_json: x|' "names credentials_json"
broken "the Play verify job runs from any branch" android-play-internal.yml '/^  verify:/,/^  publish:/ s|if: github.ref == .refs/heads/main.|if: true|' "'verify' job of android-play-internal.yml does not run only on main"
broken "the Play publish job runs from any branch" android-play-internal.yml '/^  publish:/,$ s|if: github.ref == .refs/heads/main.|if: true|' "'publish' job of android-play-internal.yml does not run only on main"
broken "the Play signature is not verified" android-play-internal.yml 's|cosign verify-blob|true|' "does not verify the Sigstore signature"
broken "the Play signature identity is not named" android-play-internal.yml 's|/.github/workflows/android-release.yml@refs/heads/main|/.github/workflows/other.yml@refs/heads/main|' "does not name the identity of android-release.yml on main"
broken "the Play AAB is taken by its extension, not from SHA256SUMS" android-play-internal.yml 's|android/release/pick-aab.sh|ls dist/*.aab \|\| true|' "does not take the AAB that the signed SHA256SUMS lists"
broken "the Play sums are not checked" android-play-internal.yml 's|sha256sum --check|true|' "does not check the sums of the files"
# shellcheck disable=SC2016  # ${{ }} is the text of the workflow
broken "the Play verify job uses a secret" android-play-internal.yml 's|^          REPOSITORY: \${{ github.repository }}|          REPOSITORY: ${{ secrets.X }}|' "'verify' job of android-play-internal.yml uses a secret"
broken "the Play verify job runs in the Environment" android-play-internal.yml '/^  verify:/,/^  publish:/ s|^    timeout-minutes: 15|    timeout-minutes: 15\n    environment: play-internal|' "'verify' job of android-play-internal.yml runs in an Environment"
broken "the Play verify job asks for a token" android-play-internal.yml '/^  verify:/,/^  publish:/ s|^      actions: read|      actions: read\n      id-token: write|' "'verify' job of android-play-internal.yml has id-token: write"
broken "the Play publish does not wait for verify" android-play-internal.yml 's|needs: verify|needs: []|' "does not wait for the 'verify' job"
broken "the Play publish has no Environment" android-play-internal.yml 's|environment: play-internal|environment: other|' "does not run in the Environment 'play-internal'"
broken "the Play publish has no id-token" android-play-internal.yml '/^  publish:/,$ s|id-token: write|id-token: none|' "'publish' job of android-play-internal.yml has no id-token: write"
broken "the Play settings are not checked" android-play-internal.yml 's|android/release/check-play-setup.sh|true|' "does not first check the owner's settings"
broken "the Play AAB is not signed with the upload key" android-play-internal.yml 's|android/release/sign-upload.sh|true|' "does not sign with the upload key"
broken "the Play AAB is not published by the script" android-play-internal.yml 's|android/release/play-publish.sh|true|' "does not publish with android/release/play-publish.sh"
broken "the Play token comes with a credentials file" android-play-internal.yml 's|create_credentials_file: false|create_credentials_file: true|' "leaves a credentials file on the runner"
broken "the Play token has a broader scope" android-play-internal.yml 's|access_token_scopes: https://www.googleapis.com/auth/androidpublisher|access_token_scopes: https://www.googleapis.com/auth/cloud-platform|' "asks for more than the Play scope"
# shellcheck disable=SC2016  # the text of the workflow
broken "the signing step does not remove the key itself" android-play-internal.yml "s|^          trap 'rm -f \"\$UPLOAD_KEYSTORE\"' EXIT|          true|" "does not remove the upload key itself when it ends"
broken "the Play upload key stays on the runner" android-play-internal.yml 's|^        if: always()|        if: success()|' "does not remove the upload key"
broken "the Play verify checkout keeps the token" android-play-internal.yml '/^  verify:/,/^  publish:/ s|persist-credentials: false|persist-credentials: true|' "'play verify' job does not set persist-credentials: false"
broken "the Play publish checkout keeps the token" android-play-internal.yml '/^  publish:/,$ s|persist-credentials: false|persist-credentials: true|' "'play publish' job does not set persist-credentials: false"
fresh_root; sed -i 's|^      - name: Take the one AAB|      # gh release upload would attach it\n      - name: Take the one AAB|' "$work/root/.github/workflows/android-play-internal.yml"; run
[ "$status" -eq 0 ] || fail "a comment that names gh release in the Play workflow fails the check: $output"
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

# The release pull requests get their check from the held run of pr.yml of their branches, which the 'checks' job approves.
broken "pr.yml cannot be dispatched" pr.yml 's|^  workflow_dispatch:|  # workflow_dispatch removed|' "pr.yml does not listen to workflow_dispatch"
broken "the checks job approves the run of ci.yml instead" release-please.yml 's|for workflow in pr.yml; do|for workflow in ci.yml; do|' "does not approve the held run of pr.yml"
broken "the checks job waits for a run of ci.yml too" release-please.yml 's|for workflow in pr.yml; do|for workflow in ci.yml pr.yml; do|' "waits for a run of ci.yml"
broken "the snapshot checks job runs ci.yml instead" release-snapshot.yml 's|for workflow in pr.yml; do|for workflow in ci.yml; do|' "does not run pr.yml"
# shellcheck disable=SC2016  # the text of the workflow
broken "the held run is not approved" release-please.yml 's|actions/runs/\$run_id/approve|actions/runs/$run_id/other|' "does not approve the held pr.yml run"
# shellcheck disable=SC2016  # the text of the workflow
broken "ci.yml is dispatched again, which the ruleset does not count" release-please.yml '/^  checks:/,/^  builds:/ s|^          exit "\$failed"|          gh workflow run ci.yml\n          exit "$failed"|' "dispatches a workflow"
broken "a run of another event is approved" release-please.yml 's|event=pull_request|event=push|' "does not look for the run of the pull_request event"
# shellcheck disable=SC2016  # the text of the workflow
broken "a run of an older commit is approved" release-please.yml 's|&head_sha=\$2||' "does not look for the run of the pull_request event"
# shellcheck disable=SC2016  # the text of the workflow
broken "a run of a fork is approved" release-please.yml 's| and .event == "pull_request" and .head_sha == \$sha||; s|.head_repository.full_name == env.GH_REPO|true|' "does not keep to the runs of this repository"
# shellcheck disable=SC2016  # the text of the workflow
broken "the event of the answer is not checked" release-please.yml 's| and .event == "pull_request"||' "does not check in the answer that the run is of the pull_request event"
# shellcheck disable=SC2016  # the text of the workflow
broken "the commit of the answer is not checked" release-please.yml 's| and .head_sha == \$sha||' "does not check in the answer that the run is of the branch's newest commit"
# shellcheck disable=SC2016  # the text of the workflow
broken "release-please's output is written into the script" release-please.yml 's|printf .%s. "\$PULL_REQUESTS"|printf "%s" "${{ needs.release-please.outputs.prs }}"|' "holds a \${{ }} expression"
broken "the checks do not wait for the lock file" release-please.yml 's|needs: \[release-please, cargo-lock\]|needs: release-please|' "does not wait for 'cargo-lock'"
broken "the checks job cannot approve a run" release-please.yml '/^  checks:/,/^  builds:/ s|      actions: write|      actions: read|' "permissions other than exactly 'actions: write'"
broken "the checks job cannot read the branch" release-please.yml '/^  checks:/,/^  builds:/ {/^      contents: read/d}' "permissions other than exactly 'actions: write'"
broken "the checks job can write contents" release-please.yml '/^  checks:/,/^  builds:/ s|      actions: write|      actions: write\n      contents: write|' "permissions other than exactly 'actions: write'"
broken "the checks job can write pull requests" release-please.yml '/^  checks:/,/^  builds:/ s|      actions: write|      actions: write\n      pull-requests: write|' "permissions other than exactly 'actions: write'"
broken "the checks job can ask for a token" release-please.yml '/^  checks:/,/^  builds:/ s|      actions: write|      actions: write\n      id-token: write|' "permissions other than exactly 'actions: write'"
broken "the checks job can write statuses" release-please.yml '/^  checks:/,/^  builds:/ s|      actions: write|      actions: write\n      statuses: write|' "permissions other than exactly 'actions: write'"
broken "a blank line hides a scope after it" release-please.yml '/^  checks:/,/^  builds:/ s|      actions: write|      actions: write\n\n      statuses: write|' "permissions other than exactly 'actions: write'"
broken "a comment line indented less hides a scope after it" release-please.yml '/^  checks:/,/^  builds:/ s|      actions: write|      actions: write\n# a comment\n      statuses: write|' "permissions other than exactly 'actions: write'"
broken "a scope before a blank line and a comment" release-please.yml '/^  checks:/,/^  builds:/ s|      actions: write|      actions: write\n      contents: write\n\n    # note|' "permissions other than exactly 'actions: write'"
broken "the checks job has no permissions block (the workflow's own: contents and pull requests write)" release-please.yml '/^  checks:/,/^  builds:/ {/^    permissions:/d;/^      actions: write/d}' "permissions other than exactly 'actions: write'"
broken "the branch name is not checked" release-please.yml '/^  checks:/,/^  builds:/ s|grep -qE .\^release-please--branches--main(--components--\[a-z\]+)?\$.|true|' "does not check the branch name"
broken "the checks job checks out the repository" release-please.yml '/^  checks:/,/^  builds:/ s|^    steps:|    steps:\n      - uses: actions/checkout@v7|' "checks out the repository"
fresh_root; sed -i 's|^  checks:|  # actions/checkout would be wrong here (a comment)\n  checks:|' "$work/root/.github/workflows/release-please.yml"; run
[ "$status" -eq 0 ] || fail "a comment that names a checkout fails the check: $output"
# The approver of the held runs (approve-release-checks.yml): it runs when pr.yml's run ends, and approves only the held run of a release branch's newest commit.
broken "the approver does not listen to pr.yml's runs ending" approve-release-checks.yml 's|    workflows: \[pr\]|    workflows: [other]|' "approve-release-checks.yml does not listen to the end of a run of pr.yml"
broken "the approver listens to ci.yml's runs ending too" approve-release-checks.yml 's|    workflows: \[pr\]|    workflows: [ci, pr]|' "approve-release-checks.yml does not listen to the end of a run of pr.yml"
broken "the approver listens to merge_group" approve-release-checks.yml 's|^on:|on:\n  merge_group:|' "listens to merge_group"
broken "the approver listens to pull_request_target" approve-release-checks.yml 's|^on:|on:\n  pull_request_target:|' "listens to pull_request_target"
broken "the approver listens to pull_request" approve-release-checks.yml 's|^on:|on:\n  pull_request:|' "listens to pull_request"
broken "the approver is skipped by a condition on the event's words" approve-release-checks.yml "s|^    runs-on: ubuntu-26.04|    if: github.event.workflow_run.conclusion == 'action_required'\n    runs-on: ubuntu-26.04|" "has an if"
broken "the approver takes a runner for every branch" approve-release-checks.yml '/^    if: startsWith(github.event.workflow_run.head_branch/d' "has an if other than the branch-name prefix"
broken "the approver skips only the branches that do not start with release-" approve-release-checks.yml "s|head_branch, 'release-please--branches--main')|head_branch, 'release-')|" "has an if other than the branch-name prefix"
broken "the approver also reads the event's words in its if" approve-release-checks.yml "s|head_branch, 'release-please--branches--main')|head_branch, 'release-please--branches--main') \&\& github.event.workflow_run.conclusion == 'action_required'|" "has an if other than the branch-name prefix"
broken "the approver has no permission to approve" approve-release-checks.yml 's|      actions: write|      actions: read|' "permissions other than exactly 'actions: write' and 'contents: read'"
broken "the approver can write contents" approve-release-checks.yml 's|      actions: write|      actions: write\n      contents: write|' "permissions other than exactly 'actions: write' and 'contents: read'"
broken "a blank line hides a scope in the approver" approve-release-checks.yml 's|      actions: write|      actions: write\n\n      statuses: write|' "permissions other than exactly 'actions: write' and 'contents: read'"
broken "the approver has the workflow's default permissions" approve-release-checks.yml 's|^permissions: {}|permissions: write-all|' "does not start from no permissions (permissions: {})"
broken "the approver checks out the repository" approve-release-checks.yml 's|^    steps:|    steps:\n      - uses: actions/checkout@v7|' "checks out the repository"
# shellcheck disable=SC2016  # the text of the workflow
broken "the approver puts an expression into its script" approve-release-checks.yml 's|echo "the run $RUN_ID is of|echo "${{ github.event.workflow_run.head_branch }} the run $RUN_ID is of|' "script of the 'approve' job of approve-release-checks.yml holds a \${{ }} expression"
broken "the approver does not check the branch name" approve-release-checks.yml 's|grep -qE .\^release-please--branches--main(--components--\[a-z\]+)?\$.|true|' "does not check the branch name"
# shellcheck disable=SC2016  # the text of the workflow
broken "the approver does not compare the run's commit with the branch's" approve-release-checks.yml 's|\[ "$newest" != "$SHA" \]|false|' "does not compare the run's commit with the branch's newest"
broken "the approver does not read the branch's newest commit" approve-release-checks.yml 's|git/ref/heads/|git/ref/tags/|' "does not read the newest commit of the branch"
# shellcheck disable=SC2016  # the text of the workflow
broken "the approver does not read the run again" approve-release-checks.yml 's|state="$(gh api "repos/$GH_REPO/actions/runs/$RUN_ID"|state="$(echo|' "does not read the run again"
broken "the approver does not check the answer's event" approve-release-checks.yml 's|\.event == "pull_request" and ||' "does not check in the answer that the run is of the pull_request event"
broken "the approver does not check the answer's file" approve-release-checks.yml 's| and \.path == "\.github/workflows/pr\.yml"||' "does not check in the answer that the run is of the file pr.yml"
broken "the approver approves a run of ci.yml again" approve-release-checks.yml 's|select(\.name == "pr" and \.path == "\.github/workflows/pr\.yml" and|select(((.name == "ci" and .path == ".github/workflows/ci.yml") or (.name == "pr" and .path == ".github/workflows/pr.yml")) and|' "approves a run of ci.yml"
# shellcheck disable=SC2016  # the text of the workflow
broken "the approver does not check the answer's commit" approve-release-checks.yml 's|\.head_sha == $sha and ||' "does not check in the answer that the run is of the commit"
# shellcheck disable=SC2016  # the text of the workflow
broken "the approver does not check the answer's repository" approve-release-checks.yml 's| and \.head_repository\.full_name == $repo||' "does not check in the answer that the run is of this repository"
# shellcheck disable=SC2016  # the text of the workflow
broken "the approver does not approve" approve-release-checks.yml 's|gh api -X POST "repos/$GH_REPO/actions/runs/$RUN_ID/approve"|true|' "does not approve the run"
broken "the approver dispatches ci.yml" approve-release-checks.yml 's|echo "approved the run|gh workflow run ci.yml\n          echo "approved the run|' "dispatches a workflow"
fresh_root; sed -i 's|^on:|# actions/checkout and merge_group would be wrong here (a comment)\non:|' "$work/root/.github/workflows/approve-release-checks.yml"; run
[ "$status" -eq 0 ] || fail "a comment that names a checkout or merge_group fails the check: $output"

# The desktop release.
broken "the desktop workflow does not resolve the commit" desktop-release.yml 's|uses: ./.github/workflows/resolve-ref.yml|uses: ./.github/workflows/other.yml|' "'resolve' job of desktop-release.yml does not call resolve-ref.yml"
for job in crate build smoke sign; do
  # shellcheck disable=SC2016  # ${{ }} is the text of the workflow
  broken "the desktop $job job checks out another commit" desktop-release.yml "/^  $job:/,/^  [a-z]*:\$/ s|ref: \${{ needs.resolve.outputs.sha }}|ref: \${{ github.sha }}|" "'$job' job of desktop-release.yml does not check out the commit that resolve-ref.yml named"
  broken "the desktop $job checkout keeps the token" desktop-release.yml "/^  $job:/,/^  [a-z]*:\$/ s|persist-credentials: false|persist-credentials: true|" "'desktop $job' job does not set persist-credentials: false"
done
# shellcheck disable=SC2016  # ${{ }} is the text of the workflow
broken "the desktop build checks out the tag by a bare name" desktop-release.yml '/^  build:/,/^  smoke:/ s|ref: ${{ needs.resolve.outputs.sha }}|ref: ${{ inputs.tag \|\| github.sha }}|' "desktop-release.yml checks out a ref made from inputs.tag"
# shellcheck disable=SC2016  # $TAG is the text of the workflow
broken "a release without the app crate passes" desktop-release.yml 's|if \[ -n "\$TAG" \]; then|if false; then|' "does not fail a release that has no app crate"
broken "the desktop build does not wait for the crate check" desktop-release.yml 's|needs: \[resolve, crate\]|needs: resolve|' "does not build only when the app crate is there"
broken "the desktop app is not built locked" desktop-release.yml 's|cargo build --release --locked -p agency-desktop|cargo build --release -p agency-desktop|' "does not build the app with cargo build --release --locked"
broken "the AppImage tools are not pinned" desktop-release.yml 's|desktop/release/fetch-appimage-tools.sh|true|' "does not fetch the pinned AppImage tools"
broken "the Debian package is not packed" desktop-release.yml 's|desktop/release/package-deb.sh|true|' "does not pack the Debian package"
broken "the AppImage is not packed" desktop-release.yml 's|desktop/release/package-appimage.sh|true|' "does not pack the AppImage"
broken "a release is not packed as a release" desktop-release.yml "s|inputs.tag != '' \&\& '--release'|''|" "does not pass --release"
broken "the smoke job does not wait for the build" desktop-release.yml 's|needs: \[resolve, build\]|needs: resolve|' "'smoke' job of desktop-release.yml does not wait for the 'build' job"
broken "the packages are started on the runner" desktop-release.yml 's|docker run|true|' "does not start the packages in a container"
broken "no container is pinned" desktop-release.yml 's|ubuntu:24.04@sha256:[0-9a-f]*|ubuntu:24.04|' "pins 0 of them by digest"
broken "the package's container is not pinned" desktop-release.yml '/Start the Debian package after an install/,/Start the AppImage/ s|ubuntu:24.04@sha256:[0-9a-f]*|ubuntu:24.04|' "pins 1 of them by digest"
broken "the AppImage's container is not pinned" desktop-release.yml '/Start the AppImage/,/^  sign:/ s|ubuntu:24.04@sha256:[0-9a-f]*|ubuntu:24.04|' "pins 1 of them by digest"
broken "a container is pinned by a short digest" desktop-release.yml '/Start the AppImage/,/^  sign:/ s|ubuntu:24.04@sha256:[0-9a-f]*|ubuntu:24.04@sha256:abc|' "pins 1 of them by digest"
broken "only one package is started in a container" desktop-release.yml '/Start the AppImage/,/^  sign:/ s|docker run|true|' "starts 1 containers"
broken "the build does not fetch the tags" desktop-release.yml 's|^          fetch-tags: true|          fetch-depth: 1|' "does not fetch the tags with its checkout"
broken "the sign job has no timeout" desktop-release.yml '/^  sign:/,$ s|^    timeout-minutes: 15|    # none|' "'sign' job of desktop-release.yml has no timeout-minutes"
broken "the Debian package is not started" desktop-release.yml 's|/release/smoke-linux.sh deb|/release/true deb|' "does not start the installed Debian package"
broken "the AppImage is not started" desktop-release.yml 's|/release/smoke-linux.sh appimage|/release/true appimage|' "does not start the AppImage"
broken "signing does not wait for the smoke test" desktop-release.yml 's|needs: \[resolve, build, smoke, |needs: [resolve, build, |' "does not wait for the 'smoke' job"
broken "the desktop checksums are not written" desktop-release.yml 's|scripts/release/checksums.sh|true|' "'sign' job of desktop-release.yml does not write the checksums"
broken "the desktop checksums are not signed" desktop-release.yml 's|cosign sign-blob|true|' "'sign' job of desktop-release.yml does not sign SHA256SUMS"
broken "the desktop bundle has another name" desktop-release.yml 's|SHA256SUMS.sigstore.json|SHA256SUMS.sig|' "does not name the signature bundle"
broken "the desktop sign job has no id-token" desktop-release.yml '/^  sign:/,$ s|id-token: write|id-token: none|' "'sign' job of desktop-release.yml has no id-token: write"
broken "the desktop call is not made" release-please.yml 's|uses: ./.github/workflows/desktop-release.yml|uses: ./.github/workflows/other.yml|' "does not call desktop-release.yml"
broken "the desktop call has no id-token" release-please.yml '/^  desktop-builds:/,$ s|id-token: write|id-token: none|' "'desktop-builds' job of release-please.yml does not give id-token: write"
broken "a desktop file is attached to a release" desktop-release.yml 's|^      - name: Sign the checksums|      - run: gh release upload desktop-v0.1.0 dist/x.deb\n      - name: Sign the checksums|' "attaches a file to a GitHub Release"
broken "a desktop file is published by an action" desktop-release.yml 's|^      - name: Sign the checksums|      - uses: softprops/action-gh-release@v1\n      - name: Sign the checksums|' "uses an action that publishes a GitHub Release"
broken "signing follows a failed smoke test" desktop-release.yml 's|^    needs: \[resolve, build, smoke, |    if: always()\n    needs: [resolve, build, smoke, |' "runs a job whatever happened before it"
broken "a failed step does not fail the smoke job" desktop-release.yml 's|^      - name: Start the AppImage|      - continue-on-error: true\n        name: Start the AppImage|' "lets a step fail without failing the job"
# The Windows installer.
# shellcheck disable=SC2016  # ${{ }} is the text of the workflow
for pair in build-windows:sign-windows sign-windows:smoke-windows smoke-windows:sign; do
  job="${pair%%:*}"
  next="${pair##*:}"
  broken "the desktop $job job checks out another commit" desktop-release.yml "/^  $job:/,/^  $next:/ s|ref: \${{ needs.resolve.outputs.sha }}|ref: \${{ github.sha }}|" "'$job' job of desktop-release.yml does not check out the commit that resolve-ref.yml named"
  broken "the desktop $job checkout keeps the token" desktop-release.yml "/^  $job:/,/^  $next:/ s|persist-credentials: false|persist-credentials: true|" "'desktop $job' job does not set persist-credentials: false"
done
broken "the Windows build does not wait for the crate check" desktop-release.yml '/^  build-windows:/,/^  sign-windows:/ s|needs: \[resolve, crate\]|needs: resolve|' "'build-windows' job of desktop-release.yml does not build only when the app crate is there"
broken "the Windows build runs on Linux" desktop-release.yml '/^  build-windows:/,/^  sign-windows:/ s|runs-on: windows-2022|runs-on: ubuntu-24.04|' "'build-windows' job of desktop-release.yml does not run on a hosted Windows runner"
broken "the Windows app is not built locked" desktop-release.yml '/^  build-windows:/,/^  sign-windows:/ s|cargo build --release --locked|cargo build --release|' "'build-windows' job of desktop-release.yml does not build the app with cargo build --release --locked"
broken "the installer is not made" desktop-release.yml 's|desktop/release/windows/package-installer.sh|true|' "does not make the installer"
broken "a release's installer is not made as a release" desktop-release.yml "/^  build-windows:/,/^  sign-windows:/ s|inputs.tag != '' \&\& '--release'|''|" "'build-windows' job of desktop-release.yml does not pass --release"
broken "the Windows build does not fetch the tags" desktop-release.yml '/^  build-windows:/,/^  sign-windows:/ s|^          fetch-tags: true|          fetch-depth: 1|' "'build-windows' job of desktop-release.yml does not fetch the tags"
broken "the Windows build runs its steps under another shell" desktop-release.yml '/^  build-windows:/,/^  sign-windows:/ s|shell: bash|shell: pwsh|' "'build-windows' job of desktop-release.yml does not name bash as its shell"
broken "the Windows signing does not wait for the build" desktop-release.yml 's|needs: \[resolve, build-windows\]|needs: resolve|' "'sign-windows' job of desktop-release.yml does not wait for the 'build-windows' job"
broken "the Windows signing has no timeout" desktop-release.yml '/^  sign-windows:/,/^  smoke-windows:/ s|^    timeout-minutes: 330|    # none|' "'sign-windows' job of desktop-release.yml has no timeout-minutes"
broken "every run names the signing Environment" desktop-release.yml "s#environment: \${{ inputs.tag != '' \&\& 'windows-signing' || 'windows-unsigned' }}#environment: windows-signing#" "does not take its Environment from the run"
broken "a run of no tag can name the signing Environment" desktop-release.yml "s#environment: \${{ inputs.tag != '' \&\& 'windows-signing' || 'windows-unsigned' }}#environment: \${{ inputs.tag == '' \&\& 'windows-signing' || 'windows-unsigned' }}#" "does not take its Environment from the run"
broken "every run reads the signing setting" desktop-release.yml "s#inputs.tag != '' \&\& vars.DESKTOP_WINDOWS_SIGNING || 'off'#vars.DESKTOP_WINDOWS_SIGNING#" "reads the signing setting in a run that is not of a tag"
# shellcheck disable=SC2016  # the text of the workflow
broken "the mode is not decided by the setup script" desktop-release.yml 's|run: desktop/release/signing-setup.sh >> "$GITHUB_OUTPUT"|run: echo mode=signpath >> "$GITHUB_OUTPUT"|' "does not decide whether to sign with desktop/release/signing-setup.sh"
broken "the signing request is sent in every mode" desktop-release.yml "/^      - name: Sign the installer/,/uses: signpath/ s|if: steps.mode.outputs.mode == 'signpath'|if: always()|" "runs 1 steps only in the mode signpath"
broken "the upload for signing is made in every mode" desktop-release.yml "/^      - name: Upload what SignPath signs/,/id: upload/ s|if: steps.mode.outputs.mode == 'signpath'|if: true|" "runs 1 steps only in the mode signpath"
broken "the signing request waits only ten minutes" desktop-release.yml 's|wait-for-completion-timeout-in-seconds: 18000|wait-for-completion-timeout-in-seconds: 600|' "does not wait for the signing request as long as an approval can take"
broken "the signing runs on Windows" desktop-release.yml '/^  sign-windows:/,/^  smoke-windows:/ s|runs-on: ubuntu-24.04|runs-on: windows-2022|' "'sign-windows' job of desktop-release.yml does not run on a GitHub-hosted Linux runner"
broken "the signing action is not pinned by its commit" desktop-release.yml 's|signing-request@[0-9a-f]\{40\}|signing-request@v3|' "pins 0 of them by the full commit"
broken "the signing action is pinned by a short commit" desktop-release.yml 's|signing-request@[0-9a-f]\{7\}[0-9a-f]*|signing-request@a2c5b60|' "pins 0 of them by the full commit"
broken "a second SignPath action is used" desktop-release.yml 's|^      - name: Pass the installer on|      - uses: signpath/other-action@0000000000000000000000000000000000000000\n      - name: Pass the installer on|' "uses 2 SignPath actions"
broken "the signing job has an id-token" desktop-release.yml '/^  sign-windows:/,/^  smoke-windows:/ s|^      contents: read|      contents: read\n      id-token: write|' "'sign-windows' job of desktop-release.yml has id-token"
broken "a job runs on a self-hosted runner" desktop-release.yml '/^  smoke-windows:/,/^  sign:/ s|runs-on: windows-2022|runs-on: [self-hosted, windows]|' "runs a job on a self-hosted runner"
# shellcheck disable=SC2016  # the text of the workflow
broken "the Windows build holds a SignPath setting" desktop-release.yml '/^  build-windows:/,/^  sign-windows:/ s|^    timeout-minutes: 60|    timeout-minutes: 60\n    env:\n      SIGNPATH_API_TOKEN: ${{ secrets.SIGNPATH_API_TOKEN }}|' "'build-windows' job of desktop-release.yml names a SIGNPATH_ setting"
# shellcheck disable=SC2016  # the text of the workflow
broken "the Windows smoke job holds a SignPath setting" desktop-release.yml '/^  smoke-windows:/,/^  sign:/ s|^    timeout-minutes: 30|    timeout-minutes: 30\n    env:\n      SIGNPATH_API_TOKEN: ${{ secrets.SIGNPATH_API_TOKEN }}|' "'smoke-windows' job of desktop-release.yml names a SIGNPATH_ setting"
# shellcheck disable=SC2016  # the text of the workflow
broken "the Linux sign job holds a SignPath setting" desktop-release.yml '/^  sign:/,$ s|^    timeout-minutes: 15|    timeout-minutes: 15\n    env:\n      SIGNPATH_ORGANIZATION_ID: ${{ vars.SIGNPATH_ORGANIZATION_ID }}|' "'sign' job of desktop-release.yml names a SIGNPATH_ setting"
broken "the Windows smoke does not wait for the signing" desktop-release.yml 's|needs: \[resolve, sign-windows\]|needs: resolve|' "'smoke-windows' job of desktop-release.yml does not wait for the 'sign-windows' job"
broken "the Windows smoke runs on Linux" desktop-release.yml '/^  smoke-windows:/,/^  sign:/ s|runs-on: windows-2022|runs-on: ubuntu-24.04|' "'smoke-windows' job of desktop-release.yml does not run on a hosted Windows runner"
broken "the Windows smoke starts the installer that was built" desktop-release.yml '/^  smoke-windows:/,/^  sign:/ s|name: candidate-windows|name: unverified-windows|' "does not start the installer that was passed on"
broken "the installer is not started" desktop-release.yml 's|desktop/release/windows/smoke-windows.sh|true|' "does not install and start the installer"
broken "a signed installer's signature is not checked" desktop-release.yml "/^      - name: Check the signature/,/run:/ s|if: needs.sign-windows.outputs.mode == 'signpath'|if: false|" "does not check a signed installer's signature"
broken "the signature may be anyone's" desktop-release.yml "s|--signer 'SignPath Foundation'|--signer 'Someone'|" "does not require the signature to be SignPath Foundation's"
broken "the release signs the installer that was built" desktop-release.yml '/^  sign:/,$ s|name: candidate-windows|name: unverified-windows|' "'sign' job of desktop-release.yml does not take the installer that was started"
broken "the signing of the checksums does not wait for the Windows smoke test" desktop-release.yml 's|needs: \[resolve, build, smoke, build-windows, sign-windows, smoke-windows, checks-windows\]|needs: [resolve, build, smoke, build-windows, sign-windows, checks-windows]|' "'sign' job of desktop-release.yml does not wait for the 'smoke' job"
broken "the signing of the checksums does not wait for the installer's signing" desktop-release.yml 's|needs: \[resolve, build, smoke, build-windows, sign-windows, smoke-windows, checks-windows\]|needs: [resolve, build, smoke, checks-windows]|' "'sign' job of desktop-release.yml does not wait for the 'smoke' job"
broken "the signing of the checksums does not wait for the app's checks on Windows" desktop-release.yml 's|, smoke-windows, checks-windows\]|, smoke-windows]|' "'sign' job of desktop-release.yml does not wait for the 'smoke' job"
broken "a release is signed when the app's checks on Windows were skipped" desktop-release.yml "s/needs.checks-windows.result == 'success' || (inputs.tag == '' \&\& needs.checks-windows.result == 'skipped')/needs.checks-windows.result != 'failure'/" "signs a release whose app checks on Windows (checks-windows) did not pass"
broken "the signing job writes to the repository" desktop-release.yml '/^  sign-windows:/,/^  smoke-windows:/ s|^      contents: read|      contents: write|' "'sign-windows' job of desktop-release.yml has permissions other than exactly 'contents: read'"
broken "the signing job also writes to pull requests" desktop-release.yml '/^  sign-windows:/,/^  smoke-windows:/ s|^      contents: read|      contents: read\n      pull-requests: write|' "found: contents: read;pull-requests: write"
broken "the signing job can write actions" desktop-release.yml '/^  sign-windows:/,/^  smoke-windows:/ s|^      contents: read|      contents: read\n      actions: write|' "found: contents: read;actions: write"
broken "the signing job has a scope after a blank line" desktop-release.yml '/^  sign-windows:/,/^  smoke-windows:/ s|^      contents: read|      contents: read\n\n      statuses: write|' "found: contents: read;statuses: write"
broken "the signing job has a scope after a comment" desktop-release.yml '/^  sign-windows:/,/^  smoke-windows:/ s|^      contents: read|      contents: read\n      # more\n      statuses: write|' "found: contents: read;statuses: write"
broken "the signing job has no permissions of its own" desktop-release.yml '/^  sign-windows:/,/^  smoke-windows:/ {/^    permissions:/d;/^      contents: read/d}' "has permissions other than exactly 'contents: read'"
# shellcheck disable=SC2016  # the text of the workflow
broken "the signing job passes on the unsigned installer" desktop-release.yml 's|if \[ "\$MODE" = signpath \]; then from=signed; else from=unsigned; fi|from=unsigned|' "does not take the signed file from SignPath's output"
broken "the product name of the signed installer is not checked" desktop-release.yml 's| --product-name Agency||' "does not check the product name of the signed installer"
# shellcheck disable=SC2016  # the text of the workflow
broken "the product version of the signed installer is not checked" desktop-release.yml 's| --product-version "$version"||' "does not check the product version of the signed installer"
fresh_root; sed -i 's|^  sign-windows:|  # id-token: write is not wanted here, nor self-hosted, nor SIGNPATH_ANYTHING\n  sign-windows:|;s|^      - name: Pass the installer on|      # runs-on: self-hosted would be refused; id-token: write too\n      - name: Pass the installer on|' "$work/root/.github/workflows/desktop-release.yml"; run
[ "$status" -eq 0 ] || fail "comments that name id-token, self-hosted and a SIGNPATH_ setting fail the check: $output"
fresh_root; sed -i 's|^      - name: Sign the checksums|      # gh release upload would attach it\n      - name: Sign the checksums|' "$work/root/.github/workflows/desktop-release.yml"; run
[ "$status" -eq 0 ] || fail "a comment that names gh release in the desktop workflow fails the check: $output"

# The snapshot of a release is kept by a pull request that the release flow opens with fix-main.
broken "the release flow does not call the snapshot workflow" release-please.yml 's|uses: ./.github/workflows/release-snapshot.yml|uses: ./.github/workflows/other.yml|' "'snapshot' job of release-please.yml does not call release-snapshot.yml"
broken "the snapshot call has no contents: write" release-please.yml '/^  snapshot:/,/^  # The Android build/ s|contents: write|contents: read|' "does not give contents: write to the workflow it calls"
broken "the snapshot call has no pull-requests: write" release-please.yml '/^  snapshot:/,/^  # The Android build/ s|pull-requests: write|pull-requests: read|' "does not give pull-requests: write to the workflow it calls"
broken "the snapshot call has no actions: write" release-please.yml '/^  snapshot:/,/^  # The Android build/ s|actions: write|actions: read|' "does not give actions: write to the workflow it calls"
broken "the checks job has no actions: write" release-snapshot.yml 's|      actions: write|      actions: read|' "'checks' job of release-snapshot.yml has no actions: write"
broken "the snapshot job has an actions scope" release-snapshot.yml '/^  snapshot:/,/^    outputs:/ s|      pull-requests: write|      pull-requests: write\n      actions: write|' "'snapshot' job of release-snapshot.yml has permissions other than exactly 'contents: write' and 'pull-requests: write'"
# shellcheck disable=SC2016  # the text of the workflow
broken "the snapshot job starts a workflow" release-snapshot.yml 's|run: scripts/release/open-snapshot-pr.sh "$TAG"|run: gh workflow run ci.yml --ref main|' "starts a workflow (gh workflow run)"
broken "the checks job has a contents scope" release-snapshot.yml '/^  checks:/,$ s|      actions: write|      actions: write\n      contents: write|' "'checks' job of release-snapshot.yml has permissions other than exactly 'actions: write'"
broken "the checks job has a pull-requests scope" release-snapshot.yml '/^  checks:/,$ s|      actions: write|      actions: write\n      pull-requests: write|' "'checks' job of release-snapshot.yml has permissions other than exactly 'actions: write'"
broken "the checks job checks out the repository" release-snapshot.yml '/^  checks:/,$ s|    steps:|    steps:\n      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1|' "checks out the repository"
broken "the checks job does not wait for the snapshot" release-snapshot.yml '/^  checks:/,$ s|    needs: snapshot|    needs: resolve|' "'checks' job of release-snapshot.yml does not wait for the 'snapshot' job"
# shellcheck disable=SC2016  # the text of the workflow
broken "the checks job does not run pr.yml" release-snapshot.yml 's|gh workflow run "\$workflow" --ref|gh workflow list --ref|' "does not run each workflow on the branch"
# shellcheck disable=SC2016  # the text of the workflow
broken "the snapshot job does not pass the branch on" release-snapshot.yml 's|      branch: ${{ steps.pull-request.outputs.branch }}|      branch: ""|' "does not pass the branch on"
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
drop_the_output="s|echo \"branch=\$branch\" >> \"\$GITHUB_OUTPUT\"|true|"
fresh_root; sed -i "$drop_the_output" "$work/root/scripts/release/open-snapshot-pr.sh"; run
case "$output" in *"does not say the branch to the next job"*) ;; *) fail "a script that does not say the branch passes the check: $output" ;; esac
fresh_root; sed -i 's|--label fix-main|--label other|' "$work/root/scripts/release/open-snapshot-pr.sh"; run
[ "$status" -eq 1 ] || fail "a pull request without fix-main passes the check: $status $output"
case "$output" in *"does not open the pull request with the label fix-main"*) ;; *) fail "the output does not name the missing label: $output" ;; esac
# The two jobs hold exactly their scopes, whatever else a mapping can hold: a scope after a blank line, and one that is not about writing, still count.
broken "a blank line hides a scope after it in the snapshot job" release-snapshot.yml '/^  snapshot:/,/^    outputs:/ s|      pull-requests: write|      pull-requests: write\n\n      issues: write|' "'snapshot' job of release-snapshot.yml has permissions other than exactly 'contents: write' and 'pull-requests: write'"
broken "the snapshot job can write statuses" release-snapshot.yml '/^  snapshot:/,/^    outputs:/ s|      contents: write|      contents: write\n      statuses: write|' "'snapshot' job of release-snapshot.yml has permissions other than exactly 'contents: write' and 'pull-requests: write'"
broken "the snapshot job lacks pull-requests: write" release-snapshot.yml '/^  snapshot:/,/^    outputs:/ s|      pull-requests: write|      pull-requests: read|' "'snapshot' job of release-snapshot.yml has permissions other than exactly 'contents: write' and 'pull-requests: write'"
broken "a blank line hides a scope after it in the checks job" release-snapshot.yml '/^  checks:/,$ s|      actions: write|      actions: write\n\n      statuses: write|' "'checks' job of release-snapshot.yml has permissions other than exactly 'actions: write'"
broken "the checks job can write packages" release-snapshot.yml '/^  checks:/,$ s|      actions: write|      actions: write\n      packages: write|' "'checks' job of release-snapshot.yml has permissions other than exactly 'actions: write'"
broken "the guard counts every run of ci.yml, held ones included" release-snapshot.yml 's| --event workflow_dispatch||' "does not count only the runs made by workflow_dispatch"
# shellcheck disable=SC2016  # the text of the workflow
broken "the dispatch names a bare branch" release-snapshot.yml 's|--ref "refs/heads/$BRANCH"|--ref "$BRANCH"|' "by its full ref"

# A check never pipes into `grep -q`: grep stops at its first match, the writer is cut off by SIGPIPE, and under pipefail the
# pipeline fails. For `forbid` and `lacks` that reads as "not found" (a forbidden line near the top of a long file passed);
# for `require` as "missing" (a spurious red). The cut-off is a race, so each case runs eight times.
pad() { seq 1 120000 | sed "s/^/$1/"; }
pad_after() { # <workflow> <line the padding follows (a regular expression)> <the first padding line> <the padding's prefix>
  { printf '%s\n' "$3"; pad "$4"; } > "$work/padding"
  sed -i "/$2/r $work/padding" "$work/root/.github/workflows/$1"
}
for attempt in 1 2 3 4 5 6 7 8; do
  # forbid: a forbidden line at the top of a long file.
  fresh_root
  sed -i '1i x-pad: gh release upload t x' "$work/root/.github/workflows/desktop-release.yml"
  pad '  pad-&: x' >> "$work/root/.github/workflows/desktop-release.yml"
  run
  [ "$status" -eq 1 ] || fail "a forbidden line at the top of a long file passed (attempt $attempt): $output"
  case "$output" in *"attaches a file to a GitHub Release"*) ;; *) fail "a forbidden line at the top of a long file is not named (attempt $attempt): $output" ;; esac

  # require: the text it wants (workflow_dispatch: in pr.yml) is near the top of a long text, and the check passes.
  fresh_root
  pad '# pad &' >> "$work/root/.github/workflows/pr.yml"
  run
  [ "$status" -eq 0 ] || fail "a long pr.yml fails the check (attempt $attempt): $output"

  # lacks: a forbidden line near the top of a long job block.
  fresh_root
  pad_after release-please.yml '^  checks:' '    x-pad: actions/checkout' '    pad-&: x'
  run
  [ "$status" -eq 1 ] || fail "a forbidden line near the top of a long job passed (attempt $attempt): $output"
  case "$output" in *"'checks' job of release-please.yml checks out the repository"*) ;; *) fail "a forbidden line near the top of a long job is not named (attempt $attempt): $output" ;; esac

  # The SIGNPATH_ names, in a long job that must hold none.
  fresh_root
  pad_after desktop-release.yml '^  build-windows:' '    x-pad: SIGNPATH_TOKEN' '    pad-&: x'
  run
  [ "$status" -eq 1 ] || fail "a SIGNPATH_ name near the top of a long job passed (attempt $attempt): $output"
  case "$output" in *"'build-windows' job of desktop-release.yml names a SIGNPATH_ setting"*) ;; *) fail "a SIGNPATH_ name near the top of a long job is not named (attempt $attempt): $output" ;; esac
done

fresh_root; rm "$work/root/.github/workflows/release.yml"; run
[ "$status" -eq 2 ] || fail "a repository with no release workflow gave $status, not 2"

[ "$failures" -eq 0 ] && echo "release-workflow: ok"
exit "$failures"
