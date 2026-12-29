#!/bin/bash
# Tests scripts/ci/check-release-workflow.sh: the real workflow files pass, and each step it requires, taken
# out of a copy of them, fails the check and is named.
#
#   scripts/test/release-workflow.sh
#
# CHECK_SCRIPT names the script to test instead of the real one, so that a mutated copy can be tried. The cases do not depend on one
# another: RELEASE_WORKFLOW_JOBS of them run at the same time (the processors, 8 at most, by default), and RELEASE_WORKFLOW_SHARD=<i>/<n>
# (1/2 and 2/2 are the two halves) runs one share of them, so that the shares can run in jobs of their own. Every case is in exactly one share:
# a case is written as `spawn <function>` or between `if mine; then` and `fi` (scripts/test/test_release_workflow_shards.py holds that).
# RELEASE_WORKFLOW_LIST=<file> runs no case and writes there the number of each case that is in the share.
# shellcheck disable=SC2329  # the cases are functions that spawn runs, which shellcheck does not follow
set -euo pipefail
cd "$(dirname "$0")/../.."
check_script="${CHECK_SCRIPT:-$PWD/scripts/ci/check-release-workflow.sh}"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
# Every failure adds a line to one file, whichever case found it: a case that runs in the background cannot count in this shell.
failed_file="$work/failed"
: > "$failed_file"
fail() { echo "FAIL: $*" >&2; echo failed >> "$failed_file"; }

jobs_at_once="${RELEASE_WORKFLOW_JOBS:-$(nproc 2>/dev/null || echo 4)}"
[ "$jobs_at_once" -le 8 ] || jobs_at_once=8
cases=0
shard="${RELEASE_WORKFLOW_SHARD:-1/1}"
case "$shard" in [1-9]/[1-9]) ;; *) echo "RELEASE_WORKFLOW_SHARD is <i>/<n>, as 1/2: $shard" >&2; exit 2 ;; esac
shard_count="${shard#*/}"
shard_index=$((${shard%/*} - 1))
[ "$shard_index" -lt "$shard_count" ] || { echo "RELEASE_WORKFLOW_SHARD: $shard names a share that is not there" >&2; exit 2; }
case_number=0
# mine: whether the next case is in this share. The cases are numbered in the order they come in this script, and a share has the cases
# whose number leaves its index when divided by the number of shares.
mine() {
  local number=$case_number
  case_number=$((case_number + 1))
  [ $((number % shard_count)) -eq "$shard_index" ] || return 1
  if [ -n "${RELEASE_WORKFLOW_LIST:-}" ]; then
    echo "$number" >> "$RELEASE_WORKFLOW_LIST"
    return 1
  fi
}
echo "release-workflow: share $shard, $jobs_at_once cases at a time, $(nproc 2>/dev/null || echo '?') processors, cpu.max $(cat /sys/fs/cgroup/cpu.max 2>/dev/null || echo none)"
# The cases write to $place/root and $place/padding: $place is $work for the cases of this shell, and a directory of its own for one that spawn
# runs in the background.
place="$work"
# in_place_of <number> <command> [argument...]
in_place_of() {
  place="$work/case.$1"
  mkdir -p "$place"
  shift
  "$@"
  rm -rf "$place"
}
# broken_config <what is wrong> <sed script> <text the output must hold>: the same for release-please-config.json.
broken_config() {
  fresh_root
  sed -i "$2" "$place/root/release-please-config.json"
  if cmp -s release-please-config.json "$place/root/release-please-config.json"; then fail "$1: the change did not apply"; return; fi
  run
  [ "$status" -eq 1 ] || fail "$1: wanted a failure, got $status: $output"
  case "$output" in *"$3"*) ;; *) fail "$1: the output does not hold '$3': $output" ;; esac
}
# broken_notarize <what is wrong> <sed script> <text the output must hold>: the same for the script that signs the macOS build.
broken_notarize() {
  fresh_root
  sed -i "$2" "$place/root/scripts/release/notarize-macos.sh"
  if cmp -s scripts/release/notarize-macos.sh "$place/root/scripts/release/notarize-macos.sh"; then fail "$1: the change did not apply"; return; fi
  run
  [ "$status" -eq 1 ] || fail "$1: wanted a failure, got $status: $output"
  case "$output" in *"$3"*) ;; *) fail "$1: the output does not hold '$3': $output" ;; esac
}
# spawn <command> [argument...]: runs the case in the background, in a place of its own, when fewer than $jobs_at_once are running.
spawn() {
  mine || return 0
  while [ "$(jobs -rp | wc -l)" -ge "$jobs_at_once" ]; do sleep 0.05; done
  in_place_of "$cases" "$@" &
  cases=$((cases + 1))
}

# fresh_root: a copy of the workflow files, of release-please's configuration and of the snapshot's pull request script, in $place/root.
fresh_root() {
  rm -rf "$place/root"
  mkdir -p "$place/root/.github/workflows"
  cp .github/workflows/release.yml .github/workflows/release-please.yml .github/workflows/release-sbom.yml .github/workflows/release-android.yml .github/workflows/android-play-internal.yml .github/workflows/release-resolve-ref.yml .github/workflows/main.yml .github/workflows/release-desktop.yml .github/workflows/release-snapshot.yml .github/workflows/pr.yml "$place/root/.github/workflows/"
  mkdir -p "$place/root/scripts/release"
  cp scripts/release/open-snapshot-pr.sh scripts/release/notarize-macos.sh "$place/root/scripts/release/"
  cp release-please-config.json "$place/root/"
}
run() { status=0; output="$("$check_script" "$place/root" 2>&1)" || status=$?; }

# broken <what> <file> <sed script> <text the output must hold>: a copy changed by the sed script fails.
broken() {
  fresh_root
  sed -i "$3" "$place/root/.github/workflows/$2"
  if cmp -s ".github/workflows/$2" "$place/root/.github/workflows/$2"; then fail "$1: the change did not apply"; return; fi
  run
  [ "$status" -eq 1 ] || fail "$1: wanted a failure, got $status: $output"
  case "$output" in *"$4"*) ;; *) fail "$1: the output does not hold '$4': $output" ;; esac
}

if mine; then
  fresh_root; run
  [ "$status" -eq 0 ] || fail "the workflows as they are fail the check: $output"
fi
if mine; then
  fresh_root; sed -i 's|^# Release builds of the node for Linux.|# Release builds, in other words, of the node for Linux.|' "$place/root/.github/workflows/release.yml"; run
  [ "$status" -eq 0 ] || fail "a change to a comment fails the check: $output"
fi
if mine; then
  fresh_root; sed -i 's|^      - name: Trust the checkout|      # - uses: actions/checkout@v0 would keep the token\n      - name: Trust the checkout|' "$place/root/.github/workflows/release.yml"; run
  [ "$status" -eq 0 ] || fail "a comment that names a checkout fails the check: $output"
fi
if mine; then
  fresh_root; sed -i 's|persist-credentials: false|persist-credentials: false # nothing here needs the token|' "$place/root/.github/workflows/release-sbom.yml"; run
  [ "$status" -eq 0 ] || fail "a comment after the setting fails the check: $output"
fi

spawn broken "a Linux or macOS build of a run with no tag keeps the name of a release's file" release.yml '0,/pr-unverified-/s//unverified-/' "release.yml names 2 of its 3 installer uploads pr-unverified"
spawn broken "the Android build of a run with no tag keeps the name of a release's file" release-android.yml 's/pr-unverified-/unverified-/' "release-android.yml names 0 of its 1 installer uploads pr-unverified"
spawn broken "the desktop build of a run with no tag keeps the name of a release's file" release-desktop.yml 's/pr-unverified-/unverified-/' "release-desktop.yml names 0 of its 1 installer uploads pr-unverified"
spawn broken "a Linux or macOS build of a run with no tag is kept 30 days" release.yml '0,/retention-days: .*inputs.tag/s//retention-days: 30 #/' "release.yml keeps 2 of its 3 installer uploads for one day"
spawn broken "the Android build of a run with no tag is kept 30 days" release-android.yml 's/retention-days: \$.*inputs.tag.*/retention-days: 30/' "release-android.yml keeps 0 of its 1 installer uploads for one day"
spawn broken "an upload of the desktop workflow is kept 30 days whatever the run" release-desktop.yml '0,/retention-days: 1$/s//retention-days: 30/' "release-desktop.yml keeps an upload for 30 days whatever the run"
spawn broken "the SBOM script is not run" release-sbom.yml 's|scripts/release/sbom.sh|true|' "release-sbom.yml has no job 'sbom' that runs scripts/release/sbom.sh"
spawn broken "the SBOM job is gone from the release workflow" release.yml '/^  sbom:/,/^  # Attaches the builds/{/^  sbom:/d;/^  # Attaches the builds/!d}' "release.yml has no job 'sbom'"
spawn broken "the release workflow does not call release-sbom.yml" release.yml 's|uses: ./.github/workflows/release-sbom.yml|uses: ./.github/workflows/other.yml|' "release.yml has no job 'sbom' that calls release-sbom.yml"
spawn broken "the SBOM job is gone from release-sbom.yml" release-sbom.yml 's|^  sbom:|  lists:|' "release-sbom.yml has no job 'sbom'"
spawn broken "the lists are not uploaded" release-sbom.yml 's|actions/upload-artifact|actions/cache|' "does not upload its lists"
spawn broken "attach does not wait for the SBOMs" release.yml 's|needs: \[resolve, linux, macos-signed, sbom\]|needs: [resolve, linux, macos-signed]|' "does not wait for the 'linux', 'macos-signed' and 'sbom' jobs"
spawn broken "attach does not wait for the macOS build" release.yml 's|needs: \[resolve, linux, macos-signed, sbom\]|needs: [resolve, linux, sbom]|' "does not wait for the 'linux', 'macos-signed' and 'sbom' jobs"
spawn broken "the macOS build is gone" release.yml '/^  macos:/,/^  sbom:/{/^  macos:/s|macos:|mac:|}' "no job 'macos' that runs on an Apple silicon runner"
spawn broken "the macOS build runs on another runner" release.yml '/^  macos:/,/^  sbom:/ s|runs-on: macos-26|runs-on: macos-15-intel|' "no job 'macos' that runs on an Apple silicon runner"
spawn broken "the macOS runner is not checked" release.yml '/^  macos:/,/^  sbom:/ s|Darwin-arm64|Darwin-x86_64|' "does not check that the runner is Apple silicon"
spawn broken "the macOS build does not wait for the commit" release.yml '/^  macos:/,/^  sbom:/ s|needs: resolve|needs: []|' "'macos' job of release.yml does not wait for the 'resolve' job"
spawn broken "the macOS node is not built from the lockfile" release.yml '/^  macos:/,/^  sbom:/ s|cargo build --release --locked|cargo build --release|' "does not build the node from the lockfile"
spawn broken "the macOS build is not started" release.yml '/^  macos:/,/^  sbom:/ s|scripts/release/smoke-test.sh|true|' "does not check that the build runs and serves"
spawn broken "the macOS build is packed for Intel" release.yml '/^  macos:/,/^  sbom:/ s|macos arm64 dist|macos x86_64 dist|' "does not package the build for macOS on Apple silicon"
spawn broken "the macOS files are not uploaded" release.yml '/^  macos:/,/^  sbom:/ s|actions/upload-artifact|actions/cache|' "'macos' job of release.yml does not upload its files"
spawn broken "the macOS checkout keeps the token" release.yml '/^  macos:/,/^  sbom:/ s|persist-credentials: false|persist-credentials: true|' "'macos' job does not set persist-credentials: false"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the macOS build checks out another commit" release.yml '/^  macos:/,/^  sbom:/ s|ref: ${{ needs.resolve.outputs.sha }}|ref: ${{ github.sha }}|' "'macos' job of release.yml does not check out the commit"
spawn broken "the signed macOS build runs for a run with no tag too" release.yml '/^  macos-signed:/,/^  sbom:/ s|if: inputs.tag != '"''"'|if: true|' "'macos-signed' job of release.yml does not run only for a release"
spawn broken "the unsigned macOS build runs for a release too" release.yml '/^  macos:/,/^  macos-signed:/ s|if: inputs.tag == '"''"'|if: true|' "'macos' job of release.yml does not run only for a run with no tag"
spawn broken "the signed macOS build is not behind the environment" release.yml '/^  macos-signed:/,/^  sbom:/ s|environment: macos-signing|environment: macos-other|' "does not run in the environment macos-signing"
spawn broken "the unsigned macOS build names an environment" release.yml '/^  macos:/,/^  macos-signed:/ s|^    timeout-minutes: 45|    timeout-minutes: 45\n    environment: macos-signing|' "'macos' job of release.yml names an environment"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the unsigned macOS build reads a secret" release.yml '/^  macos:/,/^  macos-signed:/ s|^          ref: |          token: ${{ secrets.NOTARY_KEY_ID }}\n          ref: |' "'macos' job of release.yml reads a secret"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "a secret of the notarization is not passed" release.yml 's|NOTARY_KEY_ID: ${{ secrets.NOTARY_KEY_ID }}|NOTARY_KEY_ID: ${{ secrets.OTHER_KEY_ID }}|' "does not pass the secret NOTARY_KEY_ID"
# The signing's secrets reach release.yml only when the call passes them, and an empty one stops the release.
passed_not="does not pass release.yml the five secrets of the signing by name"
declared_not="does not declare the five secrets of the signing under on.workflow_call.secrets"
for secret in MACOS_CERT_P12_BASE64 MACOS_CERT_PASSWORD NOTARY_KEY_P8_BASE64 NOTARY_KEY_ID NOTARY_ISSUER_ID; do
  spawn broken "the call does not pass $secret" release-please.yml "/^      $secret: /d" "$passed_not"
  spawn broken "release.yml does not require $secret" release.yml "/^      $secret:\$/{n;s|required: true|required: false|}" "$declared_not"
  spawn broken_notarize "the signing script does not ask for $secret" "s|^\(names=(.*\)$secret|\1|" "does not fail, as written, when any of the five secrets is empty"
done
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the call hands release.yml every secret in place of the five names" release-please.yml '/^  builds:/,/^  snapshot:/{s|^    secrets:$|    secrets: inherit|;/^      [A-Z0-9_]*: \${{ secrets\./d}' "$passed_not"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the call passes another secret under a name" release-please.yml 's|NOTARY_KEY_ID: ${{ secrets.NOTARY_KEY_ID }}|NOTARY_KEY_ID: ${{ secrets.OTHER_KEY_ID }}|' "$passed_not"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the call passes a secret more than the five" release-please.yml '/^  builds:/,/^  snapshot:/ s|^    secrets:$|    secrets:\n      OTHER: ${{ secrets.OTHER }}|' "$passed_not"
spawn broken "release.yml declares no secret for its caller" release.yml '/^  workflow_call:/,/^  pull_request:/{/^    secrets:$/,/^        required: true$/d}' "$declared_not"
# shellcheck disable=SC2016  # the text is the script's
spawn broken_notarize "the signing script leaves the binary unsigned and ends well when none of the secrets is set" 's|^if \[ "\${#missing\[@\]}" -gt 0 \]; then$|if [ "${#missing[@]}" -eq 5 ]; then exit 0; fi\n\&|' "exit 0"
# shellcheck disable=SC2016  # the text is the script's
spawn broken_notarize "the signing script ends well when a secret is empty" '/^if \[ "\${#missing/,/^fi$/ s|exit 1|exit 0|' "does not fail, as written, when any of the five secrets is empty"

# attach and publish run only when what they need has passed.
spawn broken "attach runs after a failed build too" release.yml "/^  attach:/,/^    steps:/ s|^    if: inputs.tag != ''\$|    if: always() \&\& inputs.tag != ''|" "'attach' job of release.yml does not run only for a tag"
spawn broken "publish runs after a failed attach too" release.yml "/^  publish:/,/^    steps:/ s|^    if: inputs.tag != ''\$|    if: inputs.tag != '' \|\| always()|" "'publish' job of release.yml does not run only for a tag"
spawn broken "the signed macOS build does not notarize" release.yml 's|run: scripts/release/notarize-macos.sh target/release/agency|run: true|' "does not sign and notarize the node (scripts/release/notarize-macos.sh)"
spawn broken "the signed macOS build packs before it notarizes" release.yml '/^  macos-signed:/,/^  sbom:/{s|run: scripts/release/notarize-macos.sh target/release/agency|run: true|;s|\(scripts/release/package.sh target/release/agency macos arm64 dist --release\)|\1\n          scripts/release/notarize-macos.sh target/release/agency|}' "does not sign and notarize the node before it packs it"
spawn broken "the signed macOS build does not pack with --release" release.yml 's| dist --release$| dist|' "does not pack a release's build with --release"
# The signing of a release's macOS build checks out the commit that 'resolve' named, and no ref from the input, the tag or the event.
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the macOS signing checks out the input's tag" release.yml '/^  macos-signed:/,/^  sbom:/ s|ref: ${{ needs.resolve.outputs.sha }}|ref: ${{ inputs.tag }}|' "'macos-signed' job of release.yml does not check out the commit that release-resolve-ref.yml named"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the macOS signing checks out the tag by its name" release.yml '/^  macos-signed:/,/^  sbom:/ s|ref: ${{ needs.resolve.outputs.sha }}|ref: refs/tags/${{ inputs.tag }} # ${{ needs.resolve.outputs.sha }}|' "'macos-signed' job of release.yml checks out a ref that is not"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the macOS signing checks out the event's commit" release.yml '/^  macos-signed:/,/^  sbom:/ s|ref: ${{ needs.resolve.outputs.sha }}|ref: ${{ github.sha }}|' "'macos-signed' job of release.yml checks out a ref that is not"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the macOS signing checks out the input with the commit beside it" release.yml '/^  macos-signed:/,/^  sbom:/ s|ref: ${{ needs.resolve.outputs.sha }}|ref: ${{ inputs.tag }} # ${{ needs.resolve.outputs.sha }}|' "'macos-signed' job of release.yml checks out a ref that is not"
# The job that holds the signing secrets builds nothing and restores no cache.
for tool in ./.github/actions/setup-web ./.github/actions/setup-rust actions/cache@v5 Swatinem/rust-cache@v2; do
  spawn broken "the macOS signing uses $tool" release.yml "/^  macos-signed:/,/^  sbom:/ s|^      - uses: actions/download-artifact|      - uses: $tool\n      - uses: actions/download-artifact|" "'macos-signed' job of release.yml runs a step before the one that reads the secrets"
done
spawn broken "the macOS signing runs npm" release.yml '/^  macos-signed:/,/^  sbom:/ s|^      - uses: actions/download-artifact|      - run: npm ci\n      - uses: actions/download-artifact|' "'macos-signed' job of release.yml runs a step before the one that reads the secrets"
spawn broken "the macOS signing builds the node" release.yml '/^  macos-signed:/,/^  sbom:/ s|^      - uses: actions/download-artifact|      - run: cargo build --release --locked -p agency-node\n      - uses: actions/download-artifact|' "'macos-signed' job of release.yml runs a step before the one that reads the secrets"
# Before the step that reads the secrets the job runs only the steps it needs there, each as written, and that step runs only the notarization.
spawn broken "the macOS signing runs a step of its own before the secrets" release.yml '/^  macos-signed:/,/^  sbom:/ s|^      - name: Sign the node|      - name: Set up\n        run: echo ready\n      - name: Sign the node|' "its sum), as written: - name: Set up"
spawn broken "the macOS signing runs another command in the runner check" release.yml '/^  macos-signed:/,/^  sbom:/ s|= Darwin-arm64 \]'"'"'|= Darwin-arm64 ] \&\& npm ci'"'"'|' "its sum), as written: - name: Check that this is an Apple silicon runner"
spawn broken "the macOS signing runs another command in the sum check" release.yml '/^  macos-signed:/,/^  sbom:/ s|^          chmod 755 target/release/agency|          chmod 755 target/release/agency\n          npm ci|' "as written: - name: Check the binary against the build's sum"
spawn broken "the macOS signing downloads the binary somewhere else" release.yml '/^  macos-signed:/,/^  sbom:/ s|^          path: target/release$|          path: elsewhere|' "as written: - uses: actions/download-artifact@<pin>"
spawn broken "the macOS signing runs a command with the secrets" release.yml 's|run: scripts/release/notarize-macos.sh target/release/agency|run: npm ci \&\& scripts/release/notarize-macos.sh target/release/agency|' "that reads the secrets is not, as written, the one that runs scripts/release/notarize-macos.sh"
# The job's own keys reach the step with the secrets: they are only the ones it needs, wherever a key is put.
spawn broken "the macOS signing job has an env" release.yml '/^  macos-signed:/,/^  sbom:/ s|^    environment: macos-signing$|    environment: macos-signing\n    env:\n      BASH_ENV: ./setup.sh|' "'macos-signed' job of release.yml has keys of its own other than"
spawn broken "the macOS signing job sets a default shell" release.yml '/^  macos-signed:/,/^  sbom:/ s|^    environment: macos-signing$|    environment: macos-signing\n    defaults:\n      run:\n        shell: bash --rcfile ./setup.sh {0}|' "'macos-signed' job of release.yml has keys of its own other than"
spawn broken "the macOS signing job has an env after its steps" release.yml '/^  macos-signed:/,/^  sbom:/ s|^          retention-days: \(.*\)$|          retention-days: \1\n    env: {BASH_ENV: ./setup.sh}|' "'macos-signed' job of release.yml has keys of its own other than"
spawn broken "the macOS signing job's timeout is changed" release.yml '/^  macos-signed:/,/^  sbom:/ s|^    timeout-minutes: 60$|    timeout-minutes: 600|' "'macos-signed' job of release.yml has keys of its own other than"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the macOS signing reads its secrets in the first step" release.yml '/^  macos-signed:/,/^  sbom:/ s|^          persist-credentials: false|          persist-credentials: false\n          token: ${{ secrets.NOTARY_KEY_ID }}|' "that reads the secrets is not, as written, the one that runs scripts/release/notarize-macos.sh"
spawn broken "the macOS signing starts the binary before it signs it" release.yml '/^  macos-signed:/,/^  sbom:/ s|^      - name: Sign the node|      - run: scripts/release/smoke-test.sh target/release/agency\n      - name: Sign the node|' "does not start the node after it signs it"
spawn broken "the signed macOS build is not started" release.yml '/^  macos-signed:/,/^  sbom:/ s|run: scripts/release/smoke-test.sh|run: true|' "does not start the node after it signs it"
# The binary is handed over with its sum, and the signing checks it first.
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the macOS build gives no sum" release.yml 's|sha256: ${{ steps.sum.outputs.sha256 }}|sha256: ""|' "does not give the SHA-256 of the binary as an output"
spawn broken "the macOS build uploads no binary for the signing" release.yml '/^  macos-signed-build:/,/^  macos-signed:/ s|name: macos-node-unsigned|name: other|' "does not upload the binary as the artifact macos-node-unsigned"
spawn broken "the macOS signing downloads another artifact" release.yml '/^  macos-signed:/,/^  sbom:/ s|name: macos-node-unsigned|name: other|' "does not download the binary of 'macos-signed-build'"
spawn broken "the macOS signing does not wait for the build" release.yml 's|needs: \[resolve, macos-signed-build\]|needs: resolve|' "does not wait for the 'resolve' and 'macos-signed-build' jobs"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the macOS signing checks the binary against another sum" release.yml 's|EXPECTED: ${{ needs.macos-signed-build.outputs.sha256 }}|EXPECTED: ${{ needs.resolve.outputs.sha }}|' "does not check the binary against the SHA-256"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the macOS signing does not compare the sums" release.yml 's|\[ "$actual" = "$EXPECTED" \] |true |' "does not compare the binary's SHA-256"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the macOS signing compares the sums after it signs" release.yml '/^  macos-signed:/,/^  sbom:/{s|\[ "$actual" = "$EXPECTED" \] |true |;s|run: scripts/release/notarize-macos.sh target/release/agency|run: scripts/release/notarize-macos.sh target/release/agency \&\& [ "$actual" = "$EXPECTED" ]|}' "does not check the binary's sum before it signs it"
# The build of a release is made where no secret is.
spawn broken "the macOS build of a release names an environment" release.yml '/^  macos-signed-build:/,/^  macos-signed:/ s|^    timeout-minutes: 45|    timeout-minutes: 45\n    environment: macos-signing|' "'macos-signed-build' job of release.yml names an environment"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the macOS build of a release reads a secret" release.yml '/^  macos-signed-build:/,/^  macos-signed:/ s|^          ref: |          token: ${{ secrets.NOTARY_KEY_ID }}\n          ref: |' "'macos-signed-build' job of release.yml reads a secret"
spawn broken "the macOS build of a release is not built from the lockfile" release.yml '/^  macos-signed-build:/,/^  macos-signed:/ s|cargo build --release --locked|cargo build --release|' "'macos-signed-build' job of release.yml does not build the node from the lockfile"
spawn broken "the macOS build of a release runs for a run with no tag too" release.yml '/^  macos-signed-build:/,/^  macos-signed:/ s|if: inputs.tag != '"''"'|if: true|' "'macos-signed-build' job of release.yml does not run only for a release"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the macOS build of a release checks out another commit" release.yml '/^  macos-signed-build:/,/^  macos-signed:/ s|ref: ${{ needs.resolve.outputs.sha }}|ref: ${{ github.sha }}|' "'macos-signed-build' job of release.yml does not check out the commit"
# The unsigned binary is never a file of the release.
spawn broken "attach downloads the unsigned macOS binary" release.yml "/^  attach:/,\$ {/pattern: '!macos-node-unsigned'/d}" "does not leave the artifact macos-node-unsigned out"
spawn broken "the checksums are not written" release.yml 's|scripts/release/checksums.sh|true|' "does not write the checksums"
spawn broken "the checksums are not signed" release.yml 's|cosign sign-blob|true|' "does not sign SHA256SUMS"
spawn broken "the bundle has another name" release.yml 's|SHA256SUMS.sigstore.json|SHA256SUMS.sig|' "SHA256SUMS.sigstore.json"
spawn broken "attach has no id-token" release.yml '/^  attach:/,$ s|id-token: write|id-token: none|' "no id-token: write"
spawn broken "the Linux builds run on the system of the runner" release.yml 's|image: public.ecr.aws/docker/library/ubuntu:22.04@sha256:|image: public.ecr.aws/docker/library/ubuntu:24.04@sha256:|' "does not build in an Ubuntu 22.04 container"
spawn broken "the Linux builds pull their container from Docker Hub" release.yml 's|image: public.ecr.aws/docker/library/ubuntu:22.04@|image: ubuntu:22.04@|' "does not build in an Ubuntu 22.04 container"
spawn broken "the Linux builds run in a container with no digest" release.yml 's|image: public.ecr.aws/docker/library/ubuntu:22.04@sha256:[0-9a-f]*|image: public.ecr.aws/docker/library/ubuntu:22.04|' "does not build in an Ubuntu 22.04 container"
spawn broken "the Linux job runs its steps under sh" release.yml 's|shell: bash|shell: sh|' "does not name bash as its shell"
spawn broken "the glibc floor is not checked" release.yml 's|scripts/release/glibc-floor.sh|true|' "does not check the glibc floor"
spawn broken "the glibc floor is checked on another file" release.yml 's|glibc-floor.sh target/release/agency|glibc-floor.sh /bin/true|' "does not check the glibc floor"
# shellcheck disable=SC2016  # $TAG is the text of the workflow
spawn broken "the release does not get dist" release.yml 's|scripts/release/attach.sh "\$TAG" dist|scripts/release/attach.sh "$TAG" other|' "does not attach dist through scripts/release/attach.sh"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the files go to the release by its tag again" release.yml 's|scripts/release/attach.sh "\$TAG" dist|gh release upload "$TAG" dist/* --clobber|' "does not attach dist through scripts/release/attach.sh"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the concurrency group is the workflow's name again" release.yml 's|group: release-files-|group: release-${{ github.workflow }}-|' "does not group its runs by the tag alone"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the concurrency group does not name the tag" release.yml 's|group: release-files-${{ inputs.tag \|\| github.ref }}|group: release-files-${{ github.ref }}|' "does not group its runs by the tag alone"
spawn broken "the Linux checkout keeps the token" release.yml '/^  linux:/,/^  sbom:/ s|persist-credentials: false|persist-credentials: true|' "'linux' job does not set persist-credentials: false"
spawn broken "the attach checkout keeps the token" release.yml '/^  attach:/,$ s|persist-credentials: false|persist-credentials: true|' "'attach' job does not set persist-credentials: false"
spawn broken "the SBOM checkout keeps the token" release-sbom.yml 's|persist-credentials: false|persist-credentials: true|' "'sbom' job does not set persist-credentials: false"
spawn broken "a second checkout of the Linux job keeps the token" release.yml '/^  linux:/,/^  sbom:/ s|^      - name: Trust the checkout|      - uses: actions/checkout@v0\n      - name: Trust the checkout|' "'linux' job does not set persist-credentials: false"
spawn broken "the attach job has no checkout at all" release.yml '/^  attach:/,$ {s|uses: actions/checkout@|uses: actions/other@|;/persist-credentials: false/d}' "'attach' job does not set persist-credentials: false"
spawn broken "a comment names the setting that the Linux checkout lacks" release.yml '/^  linux:/,/^  sbom:/ s|persist-credentials: false|persist-credentials: true # was persist-credentials: false|' "'linux' job does not set persist-credentials: false"
spawn broken "a comment alone holds the setting that the SBOM checkout lacks" release-sbom.yml 's|^\( *\)persist-credentials: false|\1# persist-credentials: false|' "'sbom' job does not set persist-credentials: false"
spawn broken "the setting has another value than false" release-sbom.yml 's|persist-credentials: false|persist-credentials: falsey|' "'sbom' job does not set persist-credentials: false"
spawn broken "a second checkout, written as a named step, keeps the token" release.yml '/^  linux:/,/^  sbom:/ s|^      - name: Trust the checkout|      - name: Fetch again\n        uses: actions/checkout@v0\n      - name: Trust the checkout|' "'linux' job does not set persist-credentials: false"
spawn broken "the caller gives no id-token" release-please.yml 's|id-token: write|id-token: none|' "does not give id-token: write"

spawn broken "a change of the Gradle files does not start the Android release build" release-android.yml "/'android\\/gradle\\/\\*\\*'/d" "release-android.yml does not start on a pull request that changes android/gradle/**"
spawn broken "a change of the Gradle build scripts does not start the Android release build" release-android.yml "/android\\/\\*.gradle.kts/d" "release-android.yml does not start on a pull request that changes android/*.gradle.kts"
spawn broken "a change of the Gradle properties does not start the Android release build" release-android.yml "/android\\/gradle.properties/d" "release-android.yml does not start on a pull request that changes android/gradle.properties"
spawn broken "a change of the Gradle wrapper script does not start the Android release build" release-android.yml "/android\\/gradlew/d" "release-android.yml does not start on a pull request that changes android/gradlew*"
spawn broken "the Android alignment is not checked" release-android.yml 's|android/release/check-alignment.sh|true|' "does not check the 16 KB alignment"
spawn broken "the Android gate is not run" release-android.yml 's|android/release/emulator-gate.sh|true|' "does not run the start-up gate"
spawn broken "the Android signing does not wait for the gate" release-android.yml 's|needs: \[resolve, build, gate\]|needs: build|' "does not wait for the 'gate' job"
spawn broken "the Android checksums are not written" release-android.yml 's|scripts/release/checksums.sh|true|' "'sign' job of release-android.yml does not write the checksums"
spawn broken "the Android checksums are not signed" release-android.yml 's|cosign sign-blob|true|' "'sign' job of release-android.yml does not sign SHA256SUMS"
spawn broken "the Android bundle has another name" release-android.yml 's|SHA256SUMS.sigstore.json|SHA256SUMS.sig|' "does not name the signature bundle"
spawn broken "the Android sign job has no id-token" release-android.yml '/^  sign:/,$ s|id-token: write|id-token: none|' "'sign' job of release-android.yml has no id-token: write"
spawn broken "the Android caller does not call the workflow" release-please.yml 's|uses: ./.github/workflows/release-android.yml|uses: ./.github/workflows/other.yml|' "does not call release-android.yml"
spawn broken "the Android caller gives no id-token" release-please.yml '/^  android-builds:/,$ s|id-token: write|id-token: none|' "'android-builds' job of release-please.yml does not give id-token: write"
spawn broken "the Android build checkout keeps the token" release-android.yml '/^  build:/,/^  gate:/ s|persist-credentials: false|persist-credentials: true|' "'android build' job does not set persist-credentials: false"
spawn broken "the Android gate checkout keeps the token" release-android.yml '/^  gate:/,/^  sign:/ s|persist-credentials: false|persist-credentials: true|' "'android gate' job does not set persist-credentials: false"
spawn broken "the Android sign checkout keeps the token" release-android.yml '/^  sign:/,$ s|persist-credentials: false|persist-credentials: true|' "'android sign' job does not set persist-credentials: false"
spawn broken "an Android file is attached to a release" release-android.yml 's|^      - name: Collect the files|      - run: gh release upload android-v0.0.1 dist/x.apk\n      - name: Collect the files|' "attaches a file to a GitHub Release"
spawn broken "an Android file is published by an action" release-android.yml 's|^      - name: Collect the files|      - uses: softprops/action-gh-release@v1\n      - name: Collect the files|' "uses an action that publishes a GitHub Release"
if mine; then
  fresh_root; sed -i 's|^      - name: Collect the files|      # gh release upload would attach it\n      - name: Collect the files|' "$place/root/.github/workflows/release-android.yml"; run
  [ "$status" -eq 0 ] || fail "a comment that names gh release fails the check: $output"
fi

for trigger in pull_request push: schedule workflow_call merge_group release: repository_dispatch; do
  spawn broken "the Play workflow listens to $trigger" android-play-internal.yml "s|^  workflow_dispatch:|  $trigger\n  workflow_dispatch:|" "listens to '$trigger'"
done
spawn broken "the Play workflow attaches a file to a release" android-play-internal.yml 's|^      - name: Take the one AAB|      - run: gh release upload android-v0.0.1 x\n      - name: Take the one AAB|' "attaches a file to a GitHub Release"
spawn broken "the Play workflow uses a release action" android-play-internal.yml 's|^      - name: Take the one AAB|      - uses: softprops/action-gh-release@v1\n      - name: Take the one AAB|' "uses an action that publishes a GitHub Release"
spawn broken "the Play workflow uses a key file" android-play-internal.yml 's|^          create_credentials_file: false|          credentials_json: x|' "names credentials_json"
spawn broken "the Play verify job runs from any branch" android-play-internal.yml '/^  verify:/,/^  publish:/ s|if: github.ref == .refs/heads/main.|if: true|' "'verify' job of android-play-internal.yml does not run only on main"
spawn broken "the Play publish job runs from any branch" android-play-internal.yml '/^  publish:/,$ s|if: github.ref == .refs/heads/main.|if: true|' "'publish' job of android-play-internal.yml does not run only on main"
spawn broken "the Play signature is not verified" android-play-internal.yml 's|cosign verify-blob|true|' "does not verify the Sigstore signature"
spawn broken "the Play signature identity is not named" android-play-internal.yml 's|/.github/workflows/release-android.yml@refs/heads/main|/.github/workflows/other.yml@refs/heads/main|' "does not name the identity of release-android.yml on main"
spawn broken "the Play AAB is taken by its extension, not from SHA256SUMS" android-play-internal.yml 's|android/release/pick-aab.sh|ls dist/*.aab \|\| true|' "does not take the AAB that the signed SHA256SUMS lists"
spawn broken "the Play sums are not checked" android-play-internal.yml 's|sha256sum --check|true|' "does not check the sums of the files"
# shellcheck disable=SC2016  # ${{ }} is the text of the workflow
spawn broken "the Play verify job uses a secret" android-play-internal.yml 's|^          REPOSITORY: \${{ github.repository }}|          REPOSITORY: ${{ secrets.X }}|' "'verify' job of android-play-internal.yml uses a secret"
spawn broken "the Play verify job runs in the Environment" android-play-internal.yml '/^  verify:/,/^  publish:/ s|^    timeout-minutes: 15|    timeout-minutes: 15\n    environment: play-internal|' "'verify' job of android-play-internal.yml runs in an Environment"
spawn broken "the Play verify job asks for a token" android-play-internal.yml '/^  verify:/,/^  publish:/ s|^      actions: read|      actions: read\n      id-token: write|' "'verify' job of android-play-internal.yml has id-token: write"
spawn broken "the Play publish does not wait for verify" android-play-internal.yml 's|needs: verify|needs: []|' "does not wait for the 'verify' job"
spawn broken "the Play publish has no Environment" android-play-internal.yml 's|environment: play-internal|environment: other|' "does not run in the Environment 'play-internal'"
spawn broken "the Play publish has no id-token" android-play-internal.yml '/^  publish:/,$ s|id-token: write|id-token: none|' "'publish' job of android-play-internal.yml has no id-token: write"
spawn broken "the Play settings are not checked" android-play-internal.yml 's|android/release/check-play-setup.sh|true|' "does not first check the owner's settings"
spawn broken "the Play AAB is not signed with the upload key" android-play-internal.yml 's|android/release/sign-upload.sh|true|' "does not sign with the upload key"
spawn broken "the Play AAB is not published by the script" android-play-internal.yml 's|android/release/play-publish.sh|true|' "does not publish with android/release/play-publish.sh"
spawn broken "the Play token comes with a credentials file" android-play-internal.yml 's|create_credentials_file: false|create_credentials_file: true|' "leaves a credentials file on the runner"
spawn broken "the Play token has a broader scope" android-play-internal.yml 's|access_token_scopes: https://www.googleapis.com/auth/androidpublisher|access_token_scopes: https://www.googleapis.com/auth/cloud-platform|' "asks for more than the Play scope"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the signing step does not remove the key itself" android-play-internal.yml "s|^          trap 'rm -f \"\$UPLOAD_KEYSTORE\"' EXIT|          true|" "does not remove the upload key itself when it ends"
spawn broken "the Play upload key stays on the runner" android-play-internal.yml 's|^        if: always()|        if: success()|' "does not remove the upload key"
spawn broken "the Play verify checkout keeps the token" android-play-internal.yml '/^  verify:/,/^  publish:/ s|persist-credentials: false|persist-credentials: true|' "'play verify' job does not set persist-credentials: false"
spawn broken "the Play publish checkout keeps the token" android-play-internal.yml '/^  publish:/,$ s|persist-credentials: false|persist-credentials: true|' "'play publish' job does not set persist-credentials: false"
if mine; then
  fresh_root; sed -i 's|^      - name: Take the one AAB|      # gh release upload would attach it\n      - name: Take the one AAB|' "$place/root/.github/workflows/android-play-internal.yml"; run
  [ "$status" -eq 0 ] || fail "a comment that names gh release in the Play workflow fails the check: $output"
fi
# The commit of a release is named once, from the tag by its full name, and passed on.
# shellcheck disable=SC2016  # ${{ }} is the text of the workflow
{
spawn broken "the tag is checked out by a bare name" release-resolve-ref.yml "s|format('refs/tags/{0}', inputs.tag)|inputs.tag|" "does not check out the tag by its full name"
spawn broken "the history is not fetched" release-resolve-ref.yml 's|fetch-depth: 0|fetch-depth: 1|' "does not fetch the history"
spawn broken "the commit is not checked against main" release-resolve-ref.yml 's|scripts/release/resolve-ref.sh|true|' "does not run scripts/release/resolve-ref.sh"
spawn broken "the resolve checkout keeps the token" release-resolve-ref.yml 's|persist-credentials: false|persist-credentials: true|' "'resolve' job does not set persist-credentials: false"
spawn broken "release.yml does not resolve the commit" release.yml 's|uses: ./.github/workflows/release-resolve-ref.yml|uses: ./.github/workflows/other.yml|' "'resolve' job of release.yml does not call release-resolve-ref.yml"
spawn broken "release-android.yml does not resolve the commit" release-android.yml 's|uses: ./.github/workflows/release-resolve-ref.yml|uses: ./.github/workflows/other.yml|' "'resolve' job of release-android.yml does not call release-resolve-ref.yml"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the Linux builds check out the tag by a bare name" release.yml '/^  linux:/,/^  sbom:/ s|ref: ${{ needs.resolve.outputs.sha }}|ref: ${{ inputs.tag \|\| github.sha }}|' "release.yml checks out a ref made from inputs.tag"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the Linux builds check out another commit" release.yml '/^  linux:/,/^  sbom:/ s|ref: ${{ needs.resolve.outputs.sha }}|ref: ${{ github.sha }}|' "'linux' job of release.yml does not check out the commit that release-resolve-ref.yml named"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the attach job checks out the tag by a bare name" release.yml '/^  attach:/,$ s|ref: ${{ needs.resolve.outputs.sha }}|ref: ${{ inputs.tag }}|' "release.yml checks out a ref made from inputs.tag"
# The Linux checkout has no tag, and a release's Debian package reads its version from the tag at HEAD.
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the Linux job does not fetch the tag" release.yml 's|git fetch --no-tags --depth=1 origin "+refs/tags/$TAG:refs/tags/$TAG"|true|' "does not fetch the release's tag"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "only a comment fetches the tag" release.yml 's|^\( *\)git fetch --no-tags --depth=1 origin|\1# git fetch --no-tags --depth=1 origin|' "does not fetch the release's tag"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the tag is fetched after the Debian package is made" release.yml '/^  linux:/,/^  sbom:/ {/git fetch --no-tags --depth=1 origin/d; s|^\( *\)scripts/release/debian-package.sh.*$|&\n\1git fetch --no-tags --depth=1 origin "+refs/tags/$TAG:refs/tags/$TAG"|}' "does not fetch the release's tag"
spawn broken "the Debian package is not made" release.yml 's|scripts/release/debian-package.sh|true|' "does not make the Debian package"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the fetched tag is not checked against the commit" release.yml 's|\[ "$tagged" = "$SHA" \]|true|' "does not check that the tag it fetched names the commit"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the tag is written into the fetch" release.yml 's|"+refs/tags/$TAG:refs/tags/$TAG"|"+refs/tags/${{ inputs.tag }}:refs/tags/${{ inputs.tag }}"|' "pass it through the environment"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the fetch does not take the tag from the environment" release.yml '/^  linux:/,/^  sbom:/ s|TAG: ${{ inputs.tag }}|TAG: v0.0.0|' "does not take the tag it fetches from the environment"
# A release's files are attached once, by a run from main.
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "a run with a tag from another branch goes on" release.yml 's|\[ "$REF" = refs/heads/main \]|true|' "does not refuse a run with a tag that is not from main"
# shellcheck disable=SC2016  # the text of the workflow
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "a published release is built again" release.yml 's|\[ "$status" -ne 0 \] \|\| { echo "the release $TAG is published|true \|\| { echo "the release $TAG is published|' "does not refuse a release that is published"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the release is not looked up by its tag" release.yml 's|releases/tags/$TAG|releases/latest|' "does not look the release up by its tag"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "any failure of the lookup goes on" release.yml 's|\*"HTTP 404"\*) ;;|*) ;;|' "does not stop when the lookup fails for another reason"
spawn broken "the publish job is gone" release.yml 's|^  publish:|  announce:|' "'publish' job of release.yml does not"
spawn broken "the release is published before its files are attached" release.yml '/^  publish:/,$ s|needs: \[resolve, attach\]|needs: [resolve]|' "does not wait for the 'attach' job"
spawn broken "the publish job runs without a tag" release.yml '/^  publish:/,$ s|if: inputs.tag != ..$|if: true|' "does not run only for a tag"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the release is published without looking for its files" release.yml 's|scripts/release/publish.sh "$TAG"|gh release edit "$TAG" --draft=false|' "does not publish through scripts/release/publish.sh"
spawn broken "the publish job may write more" release.yml '/^  publish:/,$ s|contents: write|contents: write\n      id-token: write|' "'publish' job of release.yml has permissions other than exactly"
spawn broken_config "the node release is not a draft" '0,/"draft": true,/{/"draft": true,/d}' "does not make the node release a draft"
spawn broken_config "the node release has no tag of its own while it is a draft" '0,/"force-tag-creation": true/{/"force-tag-creation": true/d}' "does not make the node release a draft"
spawn broken "the publish checkout keeps the token" release.yml '/^  publish:/,$ s|persist-credentials: false|persist-credentials: true|' "'publish' job does not set persist-credentials: false"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the publish job checks out another commit" release.yml '/^  publish:/,$ s|ref: ${{ needs.resolve.outputs.sha }}|ref: ${{ github.sha }}|' "'publish' job of release.yml does not check out the commit"
spawn broken "the release check may write" release.yml '/^  unattached:/,/^  resolve:/ s|contents: read|contents: write|' "'unattached' job of release.yml has permissions other than exactly 'contents: read'"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the release check takes any tag" release.yml 's|\[\[ "\$TAG" =~ \^v\[0-9\]+\\.\[0-9\]+\\.\[0-9\]+\$ \]\]|true|' "does not refuse a tag that is not v<major>.<minor>.<patch>"
# shellcheck disable=SC2016  # $TAG is the text of the workflow
spawn broken "the checksums are made without the tag" release.yml 's|checksums.sh dist "\$TAG"|checksums.sh dist|' "does not give its tag to the checksums"
spawn broken "the Play verify takes any run" android-play-internal.yml 's|android/release/check-run.sh|true|' "does not take only a run of this repository's main"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the Play signature is not checked for a repository" android-play-internal.yml 's|--certificate-github-workflow-repository|--certificate-oidc-issuer|' "does not check the repository the signature was made for"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the Play signature is not checked for a ref" android-play-internal.yml 's|--certificate-github-workflow-ref refs/heads/main|--certificate-oidc-issuer https://x|' "does not check the ref the signature was made for"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the node release signs without the repository check" release.yml '/^  attach:/,$ s|REPOSITORY_ID: ${{ github.repository_id }}|REPOSITORY_ID: 1|' "does not refuse a run that is not of the repository"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the node release signs for any ref" release.yml '/^  attach:/,$ s|\[ "$REF" = refs/heads/main \]|true|' "does not compare the run's ref with refs/heads/main"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the node release compares no repository id" release.yml '/^  attach:/,$ s|\[ "$REPOSITORY_ID" = [0-9]* \]|true|' "does not compare the repository's id with a number"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the node release names another repository id" release.yml '/^  attach:/,$ s|\[ "$REPOSITORY_ID" = [0-9]* \]|[ "$REPOSITORY_ID" = 1 ]|' "different repository ids"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the Android release signs without the repository check" release-android.yml '/^  sign:/,$ s|REPOSITORY_ID: ${{ github.repository_id }}|REPOSITORY_ID: 1|' "does not refuse a run that is not of the repository"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the Android release signs for any ref" release-android.yml '/^  sign:/,$ s|\[ "$REF" = refs/heads/main \]|true|' "does not compare the run's ref with refs/heads/main"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the Android release compares no repository id" release-android.yml '/^  sign:/,$ s|\[ "$REPOSITORY_ID" = [0-9]* \]|true|' "does not compare the repository's id with a number"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the Android release names another repository id" release-android.yml '/^  sign:/,$ s|\[ "$REPOSITORY_ID" = [0-9]* \]|[ "$REPOSITORY_ID" = 1 ]|' "different repository ids"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the desktop release signs without the repository check" release-desktop.yml '/^  sign:/,$ s|REPOSITORY_ID: ${{ github.repository_id }}|REPOSITORY_ID: 1|' "does not refuse a run that is not of the repository"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the desktop release signs for any ref" release-desktop.yml '/^  sign:/,$ s|\[ "$REF" = refs/heads/main \]|true|' "does not compare the run's ref with refs/heads/main"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the desktop release compares no repository id" release-desktop.yml '/^  sign:/,$ s|\[ "$REPOSITORY_ID" = [0-9]* \]|true|' "does not compare the repository's id with a number"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the desktop release names another repository id" release-desktop.yml '/^  sign:/,$ s|\[ "$REPOSITORY_ID" = [0-9]* \]|[ "$REPOSITORY_ID" = 1 ]|' "different repository ids"
spawn broken "the builds do not wait for the release check" release.yml '/^  resolve:/,/^  linux:/ {/needs: unattached/d}' "does not wait for the 'unattached' job"
spawn broken "a run by hand takes no tag" release.yml '/^  workflow_dispatch:/,/^  workflow_call:/ {/^    inputs:/d;/^      tag:/d;/^        /d}' "has no 'tag' input"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the SBOMs are not made for the named commit" release.yml 's|sha: ${{ needs.resolve.outputs.sha }}|sha: ""|' "does not pass the commit that release-resolve-ref.yml named to release-sbom.yml"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the SBOM job checks out the tag by a bare name" release-sbom.yml 's|ref: ${{ inputs.sha \|\| github.sha }}|ref: ${{ inputs.tag \|\| github.sha }}|' "release-sbom.yml checks out a ref made from inputs.tag"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the SBOM job ignores the commit it was given" release-sbom.yml 's|ref: ${{ inputs.sha \|\| github.sha }}|ref: ${{ github.sha }}|' "does not check out the commit it was given"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the Android build checks out the tag by a bare name" release-android.yml '/^  build:/,/^  gate:/ s|ref: ${{ needs.resolve.outputs.sha }}|ref: ${{ inputs.tag \|\| github.sha }}|' "release-android.yml checks out a ref made from inputs.tag"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the Android gate checks out another commit" release-android.yml '/^  gate:/,/^  sign:/ s|ref: ${{ needs.resolve.outputs.sha }}|ref: ${{ github.sha }}|' "'gate' job of release-android.yml does not check out the commit that release-resolve-ref.yml named"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the Android sign job checks out another commit" release-android.yml '/^  sign:/,$ s|ref: ${{ needs.resolve.outputs.sha }}|ref: ${{ github.sha }}|' "'sign' job of release-android.yml does not check out the commit that release-resolve-ref.yml named"
spawn broken "the Android build does not wait for resolve" release-android.yml 's|^    needs: resolve|    needs: []|' "'build' job of release-android.yml does not wait for the 'resolve' job"
spawn broken "the Android gate does not wait for resolve" release-android.yml 's|needs: \[resolve, build\]|needs: build|' "'gate' job of release-android.yml does not wait for the 'resolve' job"
if mine; then
  fresh_root; sed -i 's|^      - name: Trust the checkout|      # ref: ${{ inputs.tag \|\| github.sha }} would take a branch first\n      - name: Trust the checkout|' "$place/root/.github/workflows/release.yml"; run
  [ "$status" -eq 0 ] || fail "a comment that holds the old ref fails the check: $output"
fi
}

# The release pull requests get their check from the held run of pr.yml of their branches, which the 'checks' job approves.
spawn broken "the checks job approves the run of main.yml instead" release-please.yml 's|for workflow in pr.yml; do|for workflow in main.yml; do|' "does not approve the held run of pr.yml"
spawn broken "the checks job waits for a run of main.yml too" release-please.yml 's|for workflow in pr.yml; do|for workflow in main.yml pr.yml; do|' "waits for a run of main.yml"
spawn broken "the snapshot checks job looks for a run of another event" release-snapshot.yml 's|event=pull_request|event=push|' "does not look for the pull_request run of pr.yml"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the held run is not approved" release-please.yml 's|actions/runs/\$run_id/approve|actions/runs/$run_id/other|' "does not approve the held pr.yml run"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "main.yml is dispatched again, which the ruleset does not count" release-please.yml '/^  checks:/,/^  builds:/ s|^          exit "\$failed"|          gh workflow run main.yml\n          exit "$failed"|' "dispatches a workflow"
spawn broken "a run of another event is approved" release-please.yml 's|event=pull_request|event=push|' "does not look for the run of the pull_request event"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "a run of an older commit is approved" release-please.yml 's|&head_sha=\$2||' "does not look for the run of the pull_request event"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "a run of a fork is approved" release-please.yml 's| and .event == "pull_request" and .head_sha == \$sha||; s|.head_repository.full_name == env.GH_REPO|true|' "does not keep to the runs of this repository"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the event of the answer is not checked" release-please.yml 's| and .event == "pull_request"||' "does not check in the answer that the run is of the pull_request event"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the commit of the answer is not checked" release-please.yml 's| and .head_sha == \$sha||' "does not check in the answer that the run is of the branch's newest commit"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "release-please's output is written into the script" release-please.yml 's|echo "no release pull request is open"|echo "no release pull request is open in ${{ needs.release-please.outputs.prs }}"|' "holds a \${{ }} expression"
# The held runs are approved only when someone is about to release: a dispatch of release-please.yml from main, never a push to main.
spawn broken "the checks run on every push to main" release-please.yml "s|github.event_name == 'workflow_dispatch' \&\& github.ref == 'refs/heads/main' \&\& needs|needs|" "does not run only for a workflow_dispatch"
spawn broken "the checks run for a dispatch from any branch" release-please.yml "s| \&\& github.ref == 'refs/heads/main' \&\& needs.release-please.result| \&\& needs.release-please.result|" "does not run only from main"
spawn broken "the checks do not list the open pull requests" release-please.yml 's|pulls?state=open|pulls?state=closed|' "does not list the open pull requests"
spawn broken "the checks list a fork's pull requests too" release-please.yml 's|select(.head.repo.full_name == env.GH_REPO) \| ||' "does not keep to the pull requests of this repository"
# shellcheck disable=SC2016  # ${{ }} is the text of the workflow
spawn broken "the checks read the release pull requests from release-please's output" release-please.yml '/^  checks:/,/^  builds:/ s|^          GH_REPO: .*|&\n          PULL_REQUESTS: ${{ needs.release-please.outputs.prs }}|' "reads the release pull requests from release-please's output"
spawn broken "the checks do not wait for the lock file" release-please.yml 's|needs: \[release-please, cargo-lock\]|needs: release-please|' "does not wait for 'cargo-lock'"
spawn broken "the checks job cannot approve a run" release-please.yml '/^  checks:/,/^  builds:/ s|      actions: write|      actions: read|' "permissions other than exactly 'actions: write'"
spawn broken "the checks job cannot read the branch" release-please.yml '/^  checks:/,/^  builds:/ {/^      contents: read/d}' "permissions other than exactly 'actions: write'"
spawn broken "the checks job can write contents" release-please.yml '/^  checks:/,/^  builds:/ s|      actions: write|      actions: write\n      contents: write|' "permissions other than exactly 'actions: write'"
spawn broken "the checks job can write pull requests" release-please.yml '/^  checks:/,/^  builds:/ s|      actions: write|      actions: write\n      pull-requests: write|' "permissions other than exactly 'actions: write'"
spawn broken "the checks job can ask for a token" release-please.yml '/^  checks:/,/^  builds:/ s|      actions: write|      actions: write\n      id-token: write|' "permissions other than exactly 'actions: write'"
spawn broken "the checks job can write statuses" release-please.yml '/^  checks:/,/^  builds:/ s|      actions: write|      actions: write\n      statuses: write|' "permissions other than exactly 'actions: write'"
spawn broken "a blank line hides a scope after it" release-please.yml '/^  checks:/,/^  builds:/ s|      actions: write|      actions: write\n\n      statuses: write|' "permissions other than exactly 'actions: write'"
spawn broken "a comment line indented less hides a scope after it" release-please.yml '/^  checks:/,/^  builds:/ s|      actions: write|      actions: write\n# a comment\n      statuses: write|' "permissions other than exactly 'actions: write'"
spawn broken "a scope before a blank line and a comment" release-please.yml '/^  checks:/,/^  builds:/ s|      actions: write|      actions: write\n      contents: write\n\n    # note|' "permissions other than exactly 'actions: write'"
spawn broken "the checks job has no permissions block (the workflow's own: contents and pull requests write)" release-please.yml '/^  checks:/,/^  builds:/ {/^    permissions:/d;/^      actions: write/d}' "permissions other than exactly 'actions: write'"
spawn broken "the branch name is not checked" release-please.yml '/^  checks:/,/^  builds:/ s|grep -qE .\^release-please--branches--main(--components--\[a-z\]+)?\$.|true|' "does not check the branch name"
spawn broken "the checks job checks out the repository" release-please.yml '/^  checks:/,/^  builds:/ s|^    steps:|    steps:\n      - uses: actions/checkout@v7|' "checks out the repository"
# The release of the component agency is checked only when the web's limits are judged.
spawn broken "the checks job holds another component to the web's limits" release-please.yml '/^  checks:/,/^  builds:/ s|--components--agency ]; then|--components--desktop ]; then|' "does not hold the release of the component agency to the web's limits"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the checks job judges the branch alone" release-please.yml '/^  checks:/,/^  builds:/ s|for ref in "\$sha" main; do|for ref in "$sha"; do|' "does not judge both the branch's newest commit and main"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the checks job judges main alone" release-please.yml '/^  checks:/,/^  builds:/ s|for ref in "\$sha" main; do|for ref in main; do|' "does not judge both the branch's newest commit and main"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the checks job reads judging.ts of one ref" release-please.yml '/^  checks:/,/^  builds:/ s|judging\.ts?ref=\$ref|judging.ts?ref=$sha|' "does not read web/src/perf/judging.ts at each of them"
spawn broken "the checks job approves a record release too" release-please.yml '/^  checks:/,/^  builds:/ s|Judging = .judge.|Judging = .*|' "does not require web/src/perf/judging.ts to say judge"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the checks job does not read what web-load.yml said" release-please.yml '/^  checks:/,/^  builds:/ s/judged="\$(loads_judged)" ||/judged="1 success" ||/' "does not read what web-load.yml said"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "the checks job takes the load of any client" release-please.yml '/^  checks:/,/^  builds:/ s/\[ "\$of_head" = "\$client" \] || continue/true/' "does not compare the web client of a web-load.yml run with main's"
spawn broken "the checks job takes a load that passed on a later attempt" release-please.yml "/^  checks:/,/^  builds:/ s/grep -qxF '1 success'/grep -qF success/" "does not require a web-load.yml run that passed on its first attempt"
spawn broken "the checks job goes on when the web's limits are not judged" release-please.yml '/^  checks:/,/^  builds:/ s#grep -qxF "export#true "export#' "does not require web/src/perf/judging.ts to say judge"
if mine; then
  fresh_root; sed -i 's|^  checks:|  # actions/checkout would be wrong here (a comment)\n  checks:|' "$place/root/.github/workflows/release-please.yml"; run
  [ "$status" -eq 0 ] || fail "a comment that names a checkout fails the check: $output"
fi
# The desktop release.
spawn broken "the desktop workflow does not resolve the commit" release-desktop.yml 's|uses: ./.github/workflows/release-resolve-ref.yml|uses: ./.github/workflows/other.yml|' "'resolve' job of release-desktop.yml does not call release-resolve-ref.yml"
for job in crate build smoke sign; do
  # shellcheck disable=SC2016  # ${{ }} is the text of the workflow
  spawn broken "the desktop $job job checks out another commit" release-desktop.yml "/^  $job:/,/^  [a-z]*:\$/ s|ref: \${{ needs.resolve.outputs.sha }}|ref: \${{ github.sha }}|" "'$job' job of release-desktop.yml does not check out the commit that release-resolve-ref.yml named"
  spawn broken "the desktop $job checkout keeps the token" release-desktop.yml "/^  $job:/,/^  [a-z]*:\$/ s|persist-credentials: false|persist-credentials: true|" "'desktop $job' job does not set persist-credentials: false"
done
# shellcheck disable=SC2016  # ${{ }} is the text of the workflow
spawn broken "the desktop build checks out the tag by a bare name" release-desktop.yml '/^  build:/,/^  smoke:/ s|ref: ${{ needs.resolve.outputs.sha }}|ref: ${{ inputs.tag \|\| github.sha }}|' "release-desktop.yml checks out a ref made from inputs.tag"
# shellcheck disable=SC2016  # $TAG is the text of the workflow
spawn broken "a release without the app crate passes" release-desktop.yml 's|if \[ -n "\$TAG" \]; then|if false; then|' "does not fail a release that has no app crate"
spawn broken "the desktop build does not wait for the crate check" release-desktop.yml 's|needs: \[resolve, crate\]|needs: resolve|' "does not build only when the app crate is there"
spawn broken "the desktop app is not built locked" release-desktop.yml 's|cargo build --release --locked -p agency-desktop|cargo build --release -p agency-desktop|' "does not build the app with cargo build --release --locked"
spawn broken "the AppImage tools are not pinned" release-desktop.yml 's|desktop/release/fetch-appimage-tools.sh|true|' "does not fetch the pinned AppImage tools"
spawn broken "the Debian package is not packed" release-desktop.yml 's|desktop/release/package-deb.sh|true|' "does not pack the Debian package"
spawn broken "the AppImage is not packed" release-desktop.yml 's|desktop/release/package-appimage.sh|true|' "does not pack the AppImage"
spawn broken "a release is not packed as a release" release-desktop.yml "s|inputs.tag != '' \&\& '--release'|''|" "does not pass --release"
spawn broken "the smoke job does not wait for the build" release-desktop.yml 's|needs: \[resolve, build\]|needs: resolve|' "'smoke' job of release-desktop.yml does not wait for the 'build' job"
spawn broken "the packages are started on the runner" release-desktop.yml 's|docker run|true|' "does not start the packages in a container"
spawn broken "no container is pinned" release-desktop.yml 's|ubuntu:24.04@sha256:[0-9a-f]*|ubuntu:24.04|' "pins 0 of them by digest"
spawn broken "the package's container is not pinned" release-desktop.yml '/Start the Debian package after an install/,/Start the AppImage/ s|ubuntu:24.04@sha256:[0-9a-f]*|ubuntu:24.04|' "pins 1 of them by digest"
spawn broken "the AppImage's container is not pinned" release-desktop.yml '/Start the AppImage/,/^  sign:/ s|ubuntu:24.04@sha256:[0-9a-f]*|ubuntu:24.04|' "pins 1 of them by digest"
spawn broken "a container is pulled from Docker Hub" release-desktop.yml '/Start the AppImage/,/^  sign:/ s|public.ecr.aws/docker/library/ubuntu:24.04@|ubuntu:24.04@|' "pins 1 of them by digest"
spawn broken "a container is pinned by a short digest" release-desktop.yml '/Start the AppImage/,/^  sign:/ s|ubuntu:24.04@sha256:[0-9a-f]*|ubuntu:24.04@sha256:abc|' "pins 1 of them by digest"
spawn broken "only one package is started in a container" release-desktop.yml '/Start the AppImage/,/^  sign:/ s|docker run|true|' "starts 1 containers"
spawn broken "the build does not fetch the tags" release-desktop.yml 's|^          fetch-tags: true|          fetch-depth: 1|' "does not fetch the tags with its checkout"
spawn broken "the sign job has no timeout" release-desktop.yml '/^  sign:/,$ s|^    timeout-minutes: 15|    # none|' "'sign' job of release-desktop.yml has no timeout-minutes"
spawn broken "the Debian package is not started" release-desktop.yml 's|/release/smoke-linux.sh deb|/release/true deb|' "does not start the installed Debian package"
spawn broken "the AppImage is not started" release-desktop.yml 's|/release/smoke-linux.sh appimage|/release/true appimage|' "does not start the AppImage"
spawn broken "signing does not wait for the smoke test" release-desktop.yml 's|needs: \[resolve, build, smoke, |needs: [resolve, build, |' "does not wait for the 'smoke' job"
spawn broken "the desktop checksums are not written" release-desktop.yml 's|scripts/release/checksums.sh|true|' "'sign' job of release-desktop.yml does not write the checksums"
spawn broken "the desktop checksums are not signed" release-desktop.yml 's|cosign sign-blob|true|' "'sign' job of release-desktop.yml does not sign SHA256SUMS"
spawn broken "the desktop bundle has another name" release-desktop.yml 's|SHA256SUMS.sigstore.json|SHA256SUMS.sig|' "does not name the signature bundle"
spawn broken "the desktop sign job has no id-token" release-desktop.yml '/^  sign:/,$ s|id-token: write|id-token: none|' "'sign' job of release-desktop.yml has no id-token: write"
spawn broken "the desktop call is not made" release-please.yml 's|uses: ./.github/workflows/release-desktop.yml|uses: ./.github/workflows/other.yml|' "does not call release-desktop.yml"
spawn broken "the desktop call has no id-token" release-please.yml '/^  desktop-builds:/,$ s|id-token: write|id-token: none|' "'desktop-builds' job of release-please.yml does not give id-token: write"
spawn broken "a desktop file is attached to a release" release-desktop.yml 's|^      - name: Sign the checksums|      - run: gh release upload desktop-v0.1.0 dist/x.deb\n      - name: Sign the checksums|' "attaches a file to a GitHub Release"
spawn broken "a desktop file is published by an action" release-desktop.yml 's|^      - name: Sign the checksums|      - uses: softprops/action-gh-release@v1\n      - name: Sign the checksums|' "uses an action that publishes a GitHub Release"
spawn broken "signing follows a failed smoke test" release-desktop.yml 's|^    needs: \[resolve, build, smoke, |    if: always()\n    needs: [resolve, build, smoke, |' "runs a job whatever happened before it"
spawn broken "a failed step does not fail the smoke job" release-desktop.yml 's|^      - name: Start the AppImage|      - continue-on-error: true\n        name: Start the AppImage|' "lets a step fail without failing the job"
# The Windows installer.
# shellcheck disable=SC2016  # ${{ }} is the text of the workflow
for pair in build-windows:sign-windows sign-windows:smoke-windows smoke-windows:sign; do
  job="${pair%%:*}"
  next="${pair##*:}"
  spawn broken "the desktop $job job checks out another commit" release-desktop.yml "/^  $job:/,/^  $next:/ s|ref: \${{ needs.resolve.outputs.sha }}|ref: \${{ github.sha }}|" "'$job' job of release-desktop.yml does not check out the commit that release-resolve-ref.yml named"
  spawn broken "the desktop $job checkout keeps the token" release-desktop.yml "/^  $job:/,/^  $next:/ s|persist-credentials: false|persist-credentials: true|" "'desktop $job' job does not set persist-credentials: false"
done
spawn broken "the Windows build does not wait for the crate check" release-desktop.yml '/^  build-windows:/,/^  sign-windows:/ s|needs: \[resolve, crate\]|needs: resolve|' "'build-windows' job of release-desktop.yml does not build only when the app crate is there"
spawn broken "the Windows build runs on Linux" release-desktop.yml '/^  build-windows:/,/^  sign-windows:/ s|runs-on: windows-2025|runs-on: ubuntu-24.04|' "'build-windows' job of release-desktop.yml does not run on a hosted Windows runner"
spawn broken "the Windows app is not built locked" release-desktop.yml '/^  build-windows:/,/^  sign-windows:/ s|cargo build --release --locked|cargo build --release|' "'build-windows' job of release-desktop.yml does not build the app with cargo build --release --locked"
spawn broken "the installer is not made" release-desktop.yml 's|desktop/release/windows/package-installer.sh|true|' "does not make the installer"
spawn broken "a release's installer is not made as a release" release-desktop.yml "/^  build-windows:/,/^  sign-windows:/ s|inputs.tag != '' \&\& '--release'|''|" "'build-windows' job of release-desktop.yml does not pass --release"
spawn broken "the Windows build does not fetch the tags" release-desktop.yml '/^  build-windows:/,/^  sign-windows:/ s|^          fetch-tags: true|          fetch-depth: 1|' "'build-windows' job of release-desktop.yml does not fetch the tags"
spawn broken "the Windows build runs its steps under another shell" release-desktop.yml '/^  build-windows:/,/^  sign-windows:/ s|shell: bash|shell: pwsh|' "'build-windows' job of release-desktop.yml does not name bash as its shell"
spawn broken "the Windows signing does not wait for the build" release-desktop.yml 's|needs: \[resolve, build-windows\]|needs: resolve|' "'sign-windows' job of release-desktop.yml does not wait for the 'build-windows' job"
spawn broken "the Windows signing has no timeout" release-desktop.yml '/^  sign-windows:/,/^  smoke-windows:/ s|^    timeout-minutes: 330|    # none|' "'sign-windows' job of release-desktop.yml has no timeout-minutes"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "every run names the signing Environment" release-desktop.yml "s#environment: \${{ inputs.tag != '' \&\& 'windows-signing' || 'windows-unsigned' }}#environment: windows-signing#" "does not take its Environment from the run"
# shellcheck disable=SC2016  # the text is the workflow's
spawn broken "a run of no tag can name the signing Environment" release-desktop.yml "s#environment: \${{ inputs.tag != '' \&\& 'windows-signing' || 'windows-unsigned' }}#environment: \${{ inputs.tag == '' \&\& 'windows-signing' || 'windows-unsigned' }}#" "does not take its Environment from the run"
spawn broken "every run reads the signing setting" release-desktop.yml "s#inputs.tag != '' \&\& vars.DESKTOP_WINDOWS_SIGNING || 'off'#vars.DESKTOP_WINDOWS_SIGNING#" "reads the signing setting in a run that is not of a tag"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the mode is not decided by the setup script" release-desktop.yml 's|run: desktop/release/signing-setup.sh >> "$GITHUB_OUTPUT"|run: echo mode=signpath >> "$GITHUB_OUTPUT"|' "does not decide whether to sign with desktop/release/signing-setup.sh"
spawn broken "the signing request is sent in every mode" release-desktop.yml "/^      - name: Sign the installer/,/uses: signpath/ s|if: steps.mode.outputs.mode == 'signpath'|if: always()|" "runs 1 steps only in the mode signpath"
spawn broken "the upload for signing is made in every mode" release-desktop.yml "/^      - name: Upload what SignPath signs/,/id: upload/ s|if: steps.mode.outputs.mode == 'signpath'|if: true|" "runs 1 steps only in the mode signpath"
spawn broken "the signing request waits only ten minutes" release-desktop.yml 's|wait-for-completion-timeout-in-seconds: 18000|wait-for-completion-timeout-in-seconds: 600|' "does not wait for the signing request as long as an approval can take"
spawn broken "the signing runs on Windows" release-desktop.yml '/^  sign-windows:/,/^  smoke-windows:/ s|runs-on: ubuntu-latest|runs-on: windows-2025|' "'sign-windows' job of release-desktop.yml does not run on a GitHub-hosted Linux runner"
spawn broken "the signing action is not pinned by its commit" release-desktop.yml 's|signing-request@[0-9a-f]\{40\}|signing-request@v3|' "pins 0 of them by the full commit"
spawn broken "the signing action is pinned by a short commit" release-desktop.yml 's|signing-request@[0-9a-f]\{7\}[0-9a-f]*|signing-request@a2c5b60|' "pins 0 of them by the full commit"
spawn broken "a second SignPath action is used" release-desktop.yml 's|^      - name: Pass the installer on|      - uses: signpath/other-action@0000000000000000000000000000000000000000\n      - name: Pass the installer on|' "uses 2 SignPath actions"
spawn broken "the signing job has an id-token" release-desktop.yml '/^  sign-windows:/,/^  smoke-windows:/ s|^      contents: read|      contents: read\n      id-token: write|' "'sign-windows' job of release-desktop.yml has id-token"
spawn broken "a job runs on a self-hosted runner" release-desktop.yml '/^  smoke-windows:/,/^  sign:/ s|runs-on: windows-2025|runs-on: [self-hosted, windows]|' "runs a job on a self-hosted runner"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the Windows build holds a SignPath setting" release-desktop.yml '/^  build-windows:/,/^  sign-windows:/ s|^    timeout-minutes: 60|    timeout-minutes: 60\n    env:\n      SIGNPATH_API_TOKEN: ${{ secrets.SIGNPATH_API_TOKEN }}|' "'build-windows' job of release-desktop.yml names a SIGNPATH_ setting"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the Windows smoke job holds a SignPath setting" release-desktop.yml '/^  smoke-windows:/,/^  sign:/ s|^    timeout-minutes: 30|    timeout-minutes: 30\n    env:\n      SIGNPATH_API_TOKEN: ${{ secrets.SIGNPATH_API_TOKEN }}|' "'smoke-windows' job of release-desktop.yml names a SIGNPATH_ setting"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the Linux sign job holds a SignPath setting" release-desktop.yml '/^  sign:/,$ s|^    timeout-minutes: 15|    timeout-minutes: 15\n    env:\n      SIGNPATH_ORGANIZATION_ID: ${{ vars.SIGNPATH_ORGANIZATION_ID }}|' "'sign' job of release-desktop.yml names a SIGNPATH_ setting"
spawn broken "the Windows smoke does not wait for the signing" release-desktop.yml 's|needs: \[resolve, sign-windows\]|needs: resolve|' "'smoke-windows' job of release-desktop.yml does not wait for the 'sign-windows' job"
spawn broken "the Windows smoke runs on Linux" release-desktop.yml '/^  smoke-windows:/,/^  sign:/ s|runs-on: windows-2025|runs-on: ubuntu-24.04|' "'smoke-windows' job of release-desktop.yml does not run on a hosted Windows runner"
spawn broken "the Windows smoke starts the installer that was built" release-desktop.yml '/^  smoke-windows:/,/^  sign:/ s|name: candidate-windows|name: unverified-windows|' "does not start the installer that was passed on"
spawn broken "the installer is not started" release-desktop.yml 's|desktop/release/windows/smoke-windows.sh|true|' "does not install and start the installer"
spawn broken "a signed installer's signature is not checked" release-desktop.yml "/^      - name: Check the signature/,/run:/ s|if: needs.sign-windows.outputs.mode == 'signpath'|if: false|" "does not check a signed installer's signature"
spawn broken "the signature may be anyone's" release-desktop.yml "s|--signer 'SignPath Foundation'|--signer 'Someone'|" "does not require the signature to be SignPath Foundation's"
spawn broken "the release signs the installer that was built" release-desktop.yml '/^  sign:/,$ s|name: candidate-windows|name: unverified-windows|' "'sign' job of release-desktop.yml does not take the installer that was started"
spawn broken "the signing of the checksums does not wait for the Windows smoke test" release-desktop.yml 's|needs: \[resolve, build, smoke, build-windows, sign-windows, smoke-windows, checks-windows\]|needs: [resolve, build, smoke, build-windows, sign-windows, checks-windows]|' "'sign' job of release-desktop.yml does not wait for the 'smoke' job"
spawn broken "the signing of the checksums does not wait for the installer's signing" release-desktop.yml 's|needs: \[resolve, build, smoke, build-windows, sign-windows, smoke-windows, checks-windows\]|needs: [resolve, build, smoke, checks-windows]|' "'sign' job of release-desktop.yml does not wait for the 'smoke' job"
spawn broken "the signing of the checksums does not wait for the app's checks on Windows" release-desktop.yml 's|, smoke-windows, checks-windows\]|, smoke-windows]|' "'sign' job of release-desktop.yml does not wait for the 'smoke' job"
spawn broken "a release is signed when the app's checks on Windows were skipped" release-desktop.yml "s/needs.checks-windows.result == 'success' || (inputs.tag == '' \&\& needs.checks-windows.result == 'skipped')/needs.checks-windows.result != 'failure'/" "signs a release whose app checks on Windows (checks-windows) did not pass"
spawn broken "the signing job writes to the repository" release-desktop.yml '/^  sign-windows:/,/^  smoke-windows:/ s|^      contents: read|      contents: write|' "'sign-windows' job of release-desktop.yml has permissions other than exactly 'contents: read'"
spawn broken "the signing job also writes to pull requests" release-desktop.yml '/^  sign-windows:/,/^  smoke-windows:/ s|^      contents: read|      contents: read\n      pull-requests: write|' "found: contents: read;pull-requests: write"
spawn broken "the signing job can write actions" release-desktop.yml '/^  sign-windows:/,/^  smoke-windows:/ s|^      contents: read|      contents: read\n      actions: write|' "found: contents: read;actions: write"
spawn broken "the signing job has a scope after a blank line" release-desktop.yml '/^  sign-windows:/,/^  smoke-windows:/ s|^      contents: read|      contents: read\n\n      statuses: write|' "found: contents: read;statuses: write"
spawn broken "the signing job has a scope after a comment" release-desktop.yml '/^  sign-windows:/,/^  smoke-windows:/ s|^      contents: read|      contents: read\n      # more\n      statuses: write|' "found: contents: read;statuses: write"
spawn broken "the signing job has no permissions of its own" release-desktop.yml '/^  sign-windows:/,/^  smoke-windows:/ {/^    permissions:/d;/^      contents: read/d}' "has permissions other than exactly 'contents: read'"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the signing job passes on the unsigned installer" release-desktop.yml 's|if \[ "\$MODE" = signpath \]; then from=signed; else from=unsigned; fi|from=unsigned|' "does not take the signed file from SignPath's output"
spawn broken "the product name of the signed installer is not checked" release-desktop.yml 's| --product-name Agency||' "does not check the product name of the signed installer"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the product version of the signed installer is not checked" release-desktop.yml 's| --product-version "$version"||' "does not check the product version of the signed installer"
if mine; then
  fresh_root; sed -i 's|^  sign-windows:|  # id-token: write is not wanted here, nor self-hosted, nor SIGNPATH_ANYTHING\n  sign-windows:|;s|^      - name: Pass the installer on|      # runs-on: self-hosted would be refused; id-token: write too\n      - name: Pass the installer on|' "$place/root/.github/workflows/release-desktop.yml"; run
  [ "$status" -eq 0 ] || fail "comments that name id-token, self-hosted and a SIGNPATH_ setting fail the check: $output"
fi
if mine; then
  fresh_root; sed -i 's|^      - name: Sign the checksums|      # gh release upload would attach it\n      - name: Sign the checksums|' "$place/root/.github/workflows/release-desktop.yml"; run
  [ "$status" -eq 0 ] || fail "a comment that names gh release in the desktop workflow fails the check: $output"
fi

# The snapshot of a release is kept by a pull request that the release flow opens with fix-main.
spawn broken "the release flow does not call the snapshot workflow" release-please.yml 's|uses: ./.github/workflows/release-snapshot.yml|uses: ./.github/workflows/other.yml|' "'snapshot' job of release-please.yml does not call release-snapshot.yml"
spawn broken "the snapshot call has no contents: write" release-please.yml '/^  snapshot:/,/^  # The Android build/ s|contents: write|contents: read|' "does not give contents: write to the workflow it calls"
spawn broken "the snapshot call has no pull-requests: write" release-please.yml '/^  snapshot:/,/^  # The Android build/ s|pull-requests: write|pull-requests: read|' "does not give pull-requests: write to the workflow it calls"
spawn broken "the snapshot call has no actions: write" release-please.yml '/^  snapshot:/,/^  # The Android build/ s|actions: write|actions: read|' "does not give actions: write to the workflow it calls"
spawn broken "the checks job has no actions: write" release-snapshot.yml 's|      actions: write|      actions: read|' "'checks' job of release-snapshot.yml has no actions: write"
spawn broken "the snapshot job has an actions scope" release-snapshot.yml '/^  snapshot:/,/^    outputs:/ s|      pull-requests: write|      pull-requests: write\n      actions: write|' "'snapshot' job of release-snapshot.yml has permissions other than exactly 'contents: write' and 'pull-requests: write'"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the snapshot job starts a workflow" release-snapshot.yml 's|run: scripts/release/open-snapshot-pr.sh "$TAG"|run: gh workflow run main.yml --ref main|' "starts a workflow (gh workflow run)"
spawn broken "the checks job has a contents scope" release-snapshot.yml '/^  checks:/,$ s|      actions: write|      actions: write\n      contents: write|' "'checks' job of release-snapshot.yml has permissions other than exactly 'actions: write'"
spawn broken "the checks job has a pull-requests scope" release-snapshot.yml '/^  checks:/,$ s|      actions: write|      actions: write\n      pull-requests: write|' "'checks' job of release-snapshot.yml has permissions other than exactly 'actions: write'"
spawn broken "the checks job checks out the repository" release-snapshot.yml '/^  checks:/,$ s|    steps:|    steps:\n      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1|' "checks out the repository"
spawn broken "the checks job does not wait for the snapshot" release-snapshot.yml '/^  checks:/,$ s|    needs: snapshot|    needs: resolve|' "'checks' job of release-snapshot.yml does not wait for the 'snapshot' job"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the snapshot checks job does not approve the held run" release-snapshot.yml 's|actions/runs/$run_id/approve|actions/runs/$run_id/other|' "does not approve the held run"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the snapshot job does not pass the branch on" release-snapshot.yml 's|      branch: ${{ steps.pull-request.outputs.branch }}|      branch: ""|' "does not pass the branch on"
spawn broken "the snapshot workflow does not resolve the commit" release-snapshot.yml 's|uses: ./.github/workflows/release-resolve-ref.yml|uses: ./.github/workflows/other.yml|' "'resolve' job of release-snapshot.yml does not call release-resolve-ref.yml"
spawn broken "the snapshot is not made" release-snapshot.yml 's|scripts/release/snapshot-data.sh|true|' "does not keep the data of the release"
spawn broken "the pull request is not opened" release-snapshot.yml 's|scripts/release/open-snapshot-pr.sh|true|' "does not open the pull request"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the snapshot job runs from any branch" release-snapshot.yml "/^  snapshot:/,/^    steps:/ s|if: github.ref == 'refs/heads/main'|if: github.ref != ''|" "does not run only on main"
spawn broken "the snapshot job does not wait for resolve" release-snapshot.yml 's|^    needs: resolve|    needs: []|' "'snapshot' job of release-snapshot.yml does not wait for the 'resolve' job"
spawn broken "the snapshot checkout keeps the token" release-snapshot.yml 's|persist-credentials: false|persist-credentials: true|' "'snapshot' job does not set persist-credentials: false"
spawn broken "the snapshot workflow listens to merge_group" release-snapshot.yml 's|^  workflow_dispatch:|  merge_group:\n  workflow_dispatch:|' "release-snapshot.yml listens to merge_group"
if mine; then
  fresh_root; sed -i 's|^# This workflow writes a branch, so it must not listen to merge_group\.|# This workflow writes a branch, so it must not listen to merge_group (a comment).|' "$place/root/.github/workflows/release-snapshot.yml"; run
  [ "$status" -eq 0 ] || fail "a comment that names merge_group fails the check: $output"
fi
drop_the_output="s|echo \"branch=\$branch\" >> \"\$GITHUB_OUTPUT\"|true|"
if mine; then
  fresh_root; sed -i "$drop_the_output" "$place/root/scripts/release/open-snapshot-pr.sh"; run
  case "$output" in *"does not say the branch to the next job"*) ;; *) fail "a script that does not say the branch passes the check: $output" ;; esac
fi
if mine; then
  fresh_root; sed -i 's|--label fix-main|--label other|' "$place/root/scripts/release/open-snapshot-pr.sh"; run
  [ "$status" -eq 1 ] || fail "a pull request without fix-main passes the check: $status $output"
  case "$output" in *"does not open the pull request with the label fix-main"*) ;; *) fail "the output does not name the missing label: $output" ;; esac
fi
# The two jobs hold exactly their scopes, whatever else a mapping can hold: a scope after a blank line, and one that is not about writing, still count.
spawn broken "a blank line hides a scope after it in the snapshot job" release-snapshot.yml '/^  snapshot:/,/^    outputs:/ s|      pull-requests: write|      pull-requests: write\n\n      issues: write|' "'snapshot' job of release-snapshot.yml has permissions other than exactly 'contents: write' and 'pull-requests: write'"
spawn broken "the snapshot job can write statuses" release-snapshot.yml '/^  snapshot:/,/^    outputs:/ s|      contents: write|      contents: write\n      statuses: write|' "'snapshot' job of release-snapshot.yml has permissions other than exactly 'contents: write' and 'pull-requests: write'"
spawn broken "the snapshot job lacks pull-requests: write" release-snapshot.yml '/^  snapshot:/,/^    outputs:/ s|      pull-requests: write|      pull-requests: read|' "'snapshot' job of release-snapshot.yml has permissions other than exactly 'contents: write' and 'pull-requests: write'"
spawn broken "a blank line hides a scope after it in the checks job" release-snapshot.yml '/^  checks:/,$ s|      actions: write|      actions: write\n\n      statuses: write|' "'checks' job of release-snapshot.yml has permissions other than exactly 'actions: write'"
spawn broken "the checks job can write packages" release-snapshot.yml '/^  checks:/,$ s|      actions: write|      actions: write\n      packages: write|' "'checks' job of release-snapshot.yml has permissions other than exactly 'actions: write'"
spawn broken "the snapshot checks job dispatches pr.yml again, which the ruleset does not count" release-snapshot.yml '/^  checks:/,$ s|^            exit 1$|            gh workflow run pr.yml\n            exit 1|' "dispatches pr.yml"
# shellcheck disable=SC2016  # the text of the workflow
spawn broken "the snapshot checks job looks for the run without the commit" release-snapshot.yml 's|&head_sha=$sha"|"|' "does not look for the pull_request run of pr.yml"

# A check never pipes into `grep -q`: grep stops at its first match, the writer is cut off by SIGPIPE, and under pipefail the
# pipeline fails. For `forbid` and `lacks` that reads as "not found" (a forbidden line near the top of a long file passed);
# for `require` as "missing" (a spurious red). The cut-off is a race, so each case runs eight times.
pad() { seq 1 120000 | sed "s/^/$1/"; }
pad_after() { # <workflow> <line the padding follows (a regular expression)> <the first padding line> <the padding's prefix>
  { printf '%s\n' "$3"; pad "$4"; } > "$place/padding"
  sed -i "/$2/r $place/padding" "$place/root/.github/workflows/$1"
}
pad_attempt() {
  local attempt="$1"
  # forbid: a forbidden line at the top of a long file.
  fresh_root
  sed -i '1i x-pad: gh release upload t x' "$place/root/.github/workflows/release-desktop.yml"
  pad '  pad-&: x' >> "$place/root/.github/workflows/release-desktop.yml"
  run
  [ "$status" -eq 1 ] || fail "a forbidden line at the top of a long file passed (attempt $attempt): $output"
  case "$output" in *"attaches a file to a GitHub Release"*) ;; *) fail "a forbidden line at the top of a long file is not named (attempt $attempt): $output" ;; esac

  # require: the text it wants (workflow_dispatch: in pr.yml) is near the top of a long text, and the check passes.
  fresh_root
  pad '# pad &' >> "$place/root/.github/workflows/pr.yml"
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
  pad_after release-desktop.yml '^  build-windows:' '    x-pad: SIGNPATH_TOKEN' '    pad-&: x'
  run
  [ "$status" -eq 1 ] || fail "a SIGNPATH_ name near the top of a long job passed (attempt $attempt): $output"
  case "$output" in *"'build-windows' job of release-desktop.yml names a SIGNPATH_ setting"*) ;; *) fail "a SIGNPATH_ name near the top of a long job is not named (attempt $attempt): $output" ;; esac
}
for attempt in 1 2 3 4 5 6 7 8; do spawn pad_attempt "$attempt"; done

if mine; then
  fresh_root; rm "$place/root/.github/workflows/release.yml"; run
  [ "$status" -eq 2 ] || fail "a repository with no release workflow gave $status, not 2"
fi

wait
failures="$(wc -l < "$failed_file" | tr -d ' ')"
[ "$failures" -eq 0 ] || exit 1
echo "release-workflow: ok"
