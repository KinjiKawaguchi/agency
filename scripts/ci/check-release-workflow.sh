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
# lists are made by release-sbom.yml, which release.yml's job 'sbom' calls.
set -euo pipefail
root="${1:-$(cd "$(dirname "$0")/../.." && pwd)}"
release="$root/.github/workflows/release.yml"
caller="$root/.github/workflows/release-please.yml"
sbom_workflow="$root/.github/workflows/release-sbom.yml"
android_workflow="$root/.github/workflows/release-android.yml"
play_workflow="$root/.github/workflows/android-play-internal.yml"
resolve_workflow="$root/.github/workflows/release-resolve-ref.yml"
ci_workflow="$root/.github/workflows/main.yml"
desktop_workflow="$root/.github/workflows/release-desktop.yml"
snapshot_workflow="$root/.github/workflows/release-snapshot.yml"
snapshot_script="$root/scripts/release/open-snapshot-pr.sh"
notarize_script="$root/scripts/release/notarize-macos.sh"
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

# under <key line> <block>: the lines that are indented more than the key line, which is as written, without comments and blank lines; nothing
# when the block has no such line.
under() {
  awk -v key="$1" '
    /^[[:space:]]*(#.*)?$/ { next }
    inside { match($0, /^ */); if (RLENGTH <= depth) exit; print; next }
    $0 == key { inside = 1; match($0, /^ */); depth = RLENGTH }
  ' <<<"$2"
}

# first_line <job block> <fixed text>: the number of the first line of the job that is not a comment and holds the text, or 0.
first_line() {
  awk -v text="$2" '!/^[[:space:]]*#/ && index($0, text) { print NR; found = 1; exit } END { if (!found) print 0 }' <<<"$1"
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

[ -f "$release" ] && [ -f "$caller" ] && [ -f "$notarize_script" ] && [ -f "$sbom_workflow" ] && [ -f "$android_workflow" ] && [ -f "$play_workflow" ] && [ -f "$resolve_workflow" ] && [ -f "$ci_workflow" ] && [ -f "$desktop_workflow" ] || { echo "no release workflows in $root" >&2; exit 2; }
sbom_call="$(job_block "$release" sbom)"
sbom="$(job_block "$sbom_workflow" sbom)"
attach="$(job_block "$release" attach)"
linux="$(job_block "$release" linux)"
macos="$(job_block "$release" macos)"
macos_signed_build="$(job_block "$release" macos-signed-build)"
macos_signed="$(job_block "$release" macos-signed)"
builds="$(job_block "$caller" builds)"
android_build="$(job_block "$android_workflow" build)"
android_gate="$(job_block "$android_workflow" gate)"
android_sign="$(job_block "$android_workflow" sign)"
android_call="$(job_block "$caller" android-builds)"
play_verify="$(job_block "$play_workflow" verify)"
play_publish="$(job_block "$play_workflow" publish)"
checks_job="$(job_block "$caller" checks)"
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

require "the 'linux' job of release.yml does not build in an Ubuntu 22.04 container from ECR Public pinned by digest, which keeps the binary to the glibc that docs/install.md promises and is not refused by Docker Hub's rate limit." "$linux" "image: public.ecr.aws/docker/library/ubuntu:22.04@sha256:"
require "the 'linux' job of release.yml does not name bash as its shell: the steps of a job in a container run under sh, which does not read the arrays of its scripts." "$linux" "shell: bash"
require "the 'linux' job of release.yml does not check the glibc floor (scripts/release/glibc-floor.sh), so a build could need a newer glibc than the release promises." "$linux" "scripts/release/glibc-floor.sh target/release/agency"
require_no_kept_token "linux" "$linux"
require_no_kept_token "macos" "$macos"
require_no_kept_token "macos-signed-build" "$macos_signed_build"
require_no_kept_token "macos-signed" "$macos_signed"
# apple_silicon <job> <job block>: the job runs on, and checks that it is on, an Apple silicon runner.
apple_silicon() {
  # The whole line: macos-15-intel is another runner than macos-26 (Apple silicon), which a release has the build for.
  if ! grep -qx '    runs-on: macos-26' <<<"$2"; then
    echo "release.yml has no job '$1' that runs on an Apple silicon runner (runs-on: macos-26): the macOS build would not be made by the workflow, and so would not be listed in SHA256SUMS and signed." >&2
    failures=$((failures + 1))
  fi
  require "the '$1' job of release.yml does not check that the runner is Apple silicon (Darwin-arm64): a release has the macOS build for Apple silicon only." "$2" "Darwin-arm64"
}
# check_macos_build <job> <job block>: the build of the node for macOS, which `macos` (a run with no tag) and `macos-signed-build` (a release) both make: the same steps.
check_macos_build() {
  apple_silicon "$1" "$2"
  require "the '$1' job of release.yml does not wait for the 'resolve' job (needs: resolve)." "$2" "needs: resolve"
  require "the '$1' job of release.yml does not build the node from the lockfile (cargo build --release --locked -p agency-node)." "$2" "cargo build --release --locked -p agency-node"
  require "the '$1' job of release.yml does not check that the build runs and serves the web client (scripts/release/smoke-test.sh)." "$2" "scripts/release/smoke-test.sh target/release/agency"
  require "the '$1' job of release.yml does not upload its files as an artifact, so the release cannot carry them." "$2" "actions/upload-artifact"
  lacks "the '$1' job of release.yml names an environment: the certificate and the notary key are for the 'macos-signed' job, whose environment the owner reviews, and which builds nothing." "$2" "environment:"
  lacks "the '$1' job of release.yml reads a secret: the certificate and the notary key are for the 'macos-signed' job, whose environment the owner reviews, and which builds nothing." "$2" "secrets."
}
check_macos_build macos "$macos"
check_macos_build macos-signed-build "$macos_signed_build"
require "the 'macos' job of release.yml does not package the build for macOS on Apple silicon (scripts/release/package.sh ... macos arm64)." "$macos" "scripts/release/package.sh target/release/agency macos arm64 dist"
# The build of a run with no tag signs nothing and needs no secret, and the build of a release is signed in the environment that the owner reviews: each is the other's
# opposite by `if`, so that exactly one of them runs, and the one that has the secrets never runs for a pull request.
require "the 'macos' job of release.yml does not run only for a run with no tag (if: inputs.tag == ''): a release would have an unsigned build beside the signed one." "$macos" "if: inputs.tag == ''"
require "the 'macos-signed-build' job of release.yml does not run only for a release (if: inputs.tag != ''): a pull request would build a binary that nothing signs." "$macos_signed_build" "if: inputs.tag != ''"
require "the 'macos-signed' job of release.yml does not run only for a release (if: inputs.tag != ''): a pull request would ask for the owner's review of the environment." "$macos_signed" "if: inputs.tag != ''"
# The build of a release is handed to the signing as an artifact with its sum, and the signing takes that one.
# shellcheck disable=SC2016  # the text is the workflow's
require "the 'macos-signed-build' job of release.yml does not give the SHA-256 of the binary as an output, which the 'macos-signed' job checks the artifact against." "$macos_signed_build" 'sha256: ${{ steps.sum.outputs.sha256 }}'
require "the 'macos-signed-build' job of release.yml does not upload the binary as the artifact macos-node-unsigned." "$macos_signed_build" "name: macos-node-unsigned"
require "the 'macos-signed' job of release.yml does not wait for the 'resolve' and 'macos-signed-build' jobs (needs)." "$macos_signed" "needs: [resolve, macos-signed-build]"
require "the 'macos-signed' job of release.yml does not download the binary of 'macos-signed-build' (the artifact macos-node-unsigned)." "$macos_signed" "name: macos-node-unsigned"
# shellcheck disable=SC2016  # the text is the workflow's
require "the 'macos-signed' job of release.yml does not check the binary against the SHA-256 that 'macos-signed-build' gave: an artifact replaced in between would be signed." "$macos_signed" 'EXPECTED: ${{ needs.macos-signed-build.outputs.sha256 }}'
# shellcheck disable=SC2016  # the text is the workflow's
require "the 'macos-signed' job of release.yml does not compare the binary's SHA-256 with the build's." "$macos_signed" '[ "$actual" = "$EXPECTED" ]'
# The job that holds the secrets runs, before the step that reads them, only the steps listed here, each as it is written: a process of an
# earlier step could leave a file of the workspace, a line of $GITHUB_ENV or $GITHUB_PATH, or a running process behind, which the step with the
# secrets would then run. The step that reads them is written out too, so that nothing else runs in it. A step is compared without its comment
# lines, with each action's pinned commit and the comment after it read as `@<pin>`, so that a new pin of an action changes nothing here.
# signed_steps <job block>: the job's steps up to and with the first one that reads a secret, each followed by a line `--- end of step`.
signed_steps() {
  awk '
    /^[[:space:]]*#/ { next }
    /^      - / { if (inside) print "--- end of step"; if (done) exit; inside = 1 }
    !inside { next }
    {
      line = $0
      if (match(line, /@[0-9a-f]+( #.*)?$/)) line = substr(line, 1, RSTART - 1) "@<pin>"
      print line
      if (index(line, "secrets.")) done = 1
    }
    END { if (inside && !done) print "--- end of step" }
  ' <<<"$1"
}
allowed_signed_steps=()
allowed_signed_steps+=("$(cat <<'STEP'
      - uses: actions/checkout@<pin>
        with:
          ref: ${{ needs.resolve.outputs.sha }}
          persist-credentials: false
STEP
)")
allowed_signed_steps+=("$(cat <<'STEP'
      - name: Check that this is an Apple silicon runner
        run: '[ "$(uname -s)-$(uname -m)" = Darwin-arm64 ]'
STEP
)")
allowed_signed_steps+=("$(cat <<'STEP'
      - uses: actions/download-artifact@<pin>
        with:
          name: macos-node-unsigned
          path: target/release
STEP
)")
allowed_signed_steps+=("$(cat <<'STEP'
      - name: Check the binary against the build's sum
        env:
          EXPECTED: ${{ needs.macos-signed-build.outputs.sha256 }}
        run: |
          set -euo pipefail
          [[ "$EXPECTED" =~ ^[0-9a-f]{64}$ ]] || { echo "::error::the build job gave no SHA-256 of the binary"; exit 1; }
          actual="$(shasum -a 256 target/release/agency | cut -d ' ' -f 1)"
          [ "$actual" = "$EXPECTED" ] || { echo "::error::the binary's SHA-256 is $actual, not the build's $EXPECTED"; exit 1; }
          chmod 755 target/release/agency
STEP
)")
secret_step="$(cat <<'STEP'
      - name: Sign the node and have Apple notarize it
        env:
          MACOS_CERT_P12_BASE64: ${{ secrets.MACOS_CERT_P12_BASE64 }}
          MACOS_CERT_PASSWORD: ${{ secrets.MACOS_CERT_PASSWORD }}
          NOTARY_KEY_P8_BASE64: ${{ secrets.NOTARY_KEY_P8_BASE64 }}
          NOTARY_KEY_ID: ${{ secrets.NOTARY_KEY_ID }}
          NOTARY_ISSUER_ID: ${{ secrets.NOTARY_ISSUER_ID }}
        run: scripts/release/notarize-macos.sh target/release/agency
STEP
)"
signed_step=""
reached_secrets=0
while IFS= read -r line; do
  if [ "$line" != "--- end of step" ]; then
    signed_step+="${signed_step:+$'\n'}$line"
    continue
  fi
  if [[ "$signed_step" == *"secrets."* ]]; then
    reached_secrets=1
    if [ "$signed_step" != "$secret_step" ]; then
      echo "the step of the 'macos-signed' job of release.yml that reads the secrets is not, as written, the one that runs scripts/release/notarize-macos.sh with the five of them and nothing else: $(head -1 <<<"$signed_step" | sed 's/^ *//')" >&2
      failures=$((failures + 1))
    fi
    break
  fi
  is_allowed=0
  for allowed in "${allowed_signed_steps[@]}"; do
    [ "$signed_step" != "$allowed" ] || is_allowed=1
  done
  if [ "$is_allowed" -eq 0 ]; then
    echo "the 'macos-signed' job of release.yml runs a step before the one that reads the secrets that is not one it may run there (the checkout of the resolved commit, the runner check, the download of the build's binary, the check of its sum), as written: $(head -1 <<<"$signed_step" | sed 's/^ *//')" >&2
    failures=$((failures + 1))
  fi
  signed_step=""
done < <(signed_steps "$macos_signed")
if [ "$reached_secrets" -eq 0 ]; then
  echo "the 'macos-signed' job of release.yml has no step that reads the secrets, after the steps it may run before it." >&2
  failures=$((failures + 1))
fi
# The job's own keys reach every step, the one with the secrets too (a job `env` with BASH_ENV, `defaults` with another shell, a container):
# they are exactly these, as written. YAML takes a job's keys in any order, after `steps` too, so every line at the job's indentation is read.
signed_job_keys="$(cat <<'KEYS'
    if: inputs.tag != ''
    needs: [resolve, macos-signed-build]
    runs-on: macos-26
    timeout-minutes: 60
    environment: macos-signing
    steps:
KEYS
)"
if [ "$(grep -E '^    [^ #]' <<<"$macos_signed" || true)" != "$signed_job_keys" ]; then
  echo "the 'macos-signed' job of release.yml has keys of its own other than if, needs, runs-on, timeout-minutes, environment and steps as written: a job env (BASH_ENV), defaults (another shell) or a container would reach the step that reads the secrets." >&2
  failures=$((failures + 1))
fi
# It checks out the commit that `resolve` named (the loop of the checkouts below) and no other ref: not one from the input, the tag or the event.
refs_named="$(grep -cE '^[[:space:]]+ref:' <<<"$macos_signed" || true)"
refs_resolved="$(grep -cE '^[[:space:]]+ref: \$\{\{ needs\.resolve\.outputs\.sha \}\}[[:space:]]*$' <<<"$macos_signed" || true)"
if [ "$refs_named" -ne "$refs_resolved" ]; then
  echo "the 'macos-signed' job of release.yml checks out a ref that is not, as a whole line, the commit that 'resolve' named (ref: \${{ needs.resolve.outputs.sha }}): a ref from the input, the tag's name or the event could be another commit than the one built." >&2
  failures=$((failures + 1))
fi
apple_silicon macos-signed "$macos_signed"
require "the 'macos-signed' job of release.yml does not run in the environment macos-signing, so the certificate and the notary key would not be held behind the owner's review." "$macos_signed" "environment: macos-signing"
for secret in MACOS_CERT_P12_BASE64 MACOS_CERT_PASSWORD NOTARY_KEY_P8_BASE64 NOTARY_KEY_ID NOTARY_ISSUER_ID; do
  require "the 'macos-signed' job of release.yml does not pass the secret $secret to the notarization (the names are the owner's, in docs/releasing.md)." "$macos_signed" "$secret: \${{ secrets.$secret }}"
done
# The five secrets are those of the environment, which the job names, yet they are empty in release.yml unless the call passes each by name, and an
# empty one is no error there (v0.26.0 went out unsigned with every job green). So the call passes them as written and nothing else, release.yml
# asks for each, and the script fails on an empty one, which `required` does not.
passed=""
declared=""
for secret in MACOS_CERT_P12_BASE64 MACOS_CERT_PASSWORD NOTARY_KEY_P8_BASE64 NOTARY_KEY_ID NOTARY_ISSUER_ID; do
  passed+="${passed:+$'\n'}      $secret: \${{ secrets.$secret }}"
  declared+="${declared:+$'\n'}      $secret:"$'\n'"        required: true"
done
if [ "$(under '    secrets:' "$builds")" != "$passed" ]; then
  echo "the 'builds' job of release-please.yml does not pass release.yml the five secrets of the signing by name, as written, and nothing else (not secrets: inherit, which hands over every secret): one that is not passed is empty there, with no error." >&2
  failures=$((failures + 1))
fi
if [ "$(under '    secrets:' "$(job_block "$release" workflow_call)")" != "$declared" ]; then
  echo "release.yml does not declare the five secrets of the signing under on.workflow_call.secrets, each with required: true, as written: a call that leaves one out would run with it empty and no error." >&2
  failures=$((failures + 1))
fi
empty_refusal="$(cat <<'CHECK'
names=(MACOS_CERT_P12_BASE64 MACOS_CERT_PASSWORD NOTARY_KEY_P8_BASE64 NOTARY_KEY_ID NOTARY_ISSUER_ID)
missing=()
for name in "${names[@]}"; do
  [ -n "${!name:-}" ] || missing+=("$name")
done
if [ "${#missing[@]}" -gt 0 ]; then
  echo "notarize: signing secrets are empty; missing: ${missing[*]} (docs/releasing.md, \"Signing and notarizing the macOS build\")" >&2
  summary "The macOS build was not signed: these secrets of the environment macos-signing are empty: ${missing[*]}."
  exit 1
fi
CHECK
)"
if [ "$(awk '/^names=\(/ { inside = 1 } inside { print } inside && /^fi$/ { exit }' "$notarize_script")" != "$empty_refusal" ]; then
  echo "scripts/release/notarize-macos.sh does not fail, as written, when any of the five secrets is empty: a release could go out with an unsigned macOS build." >&2
  failures=$((failures + 1))
fi
forbid "scripts/release/notarize-macos.sh ends with status 0 before its last line (exit 0): a release could go out with an unsigned macOS build." "$notarize_script" "exit 0"

require "the 'macos-signed' job of release.yml does not sign and notarize the node (scripts/release/notarize-macos.sh)." "$macos_signed" "scripts/release/notarize-macos.sh target/release/agency"
require "the 'macos-signed' job of release.yml does not pack a release's build with --release." "$macos_signed" "scripts/release/package.sh target/release/agency macos arm64 dist --release"
require "the 'macos-signed' job of release.yml does not upload its files as an artifact, so the release cannot carry them." "$macos_signed" "actions/upload-artifact"
# shellcheck disable=SC2016  # the text is the workflow's
sum_line="$(first_line "$macos_signed" '[ "$actual" = "$EXPECTED" ]')"
signing_line="$(first_line "$macos_signed" "scripts/release/notarize-macos.sh")"
smoke_line="$(first_line "$macos_signed" "scripts/release/smoke-test.sh target/release/agency")"
packing_line="$(first_line "$macos_signed" "scripts/release/package.sh")"
if [ "$sum_line" -eq 0 ] || [ "$signing_line" -eq 0 ] || [ "$sum_line" -ge "$signing_line" ]; then
  echo "the 'macos-signed' job of release.yml does not check the binary's sum before it signs it: an artifact replaced in between would be signed." >&2
  failures=$((failures + 1))
fi
if [ "$signing_line" -eq 0 ] || [ "$smoke_line" -eq 0 ] || [ "$signing_line" -ge "$smoke_line" ]; then
  echo "the 'macos-signed' job of release.yml does not start the node after it signs it (scripts/release/smoke-test.sh), and only after: the hardened runtime could stop the signed build, and a run of the binary before the secrets are read could leave something behind for them." >&2
  failures=$((failures + 1))
fi
if [ "$signing_line" -eq 0 ] || [ "$packing_line" -eq 0 ] || [ "$signing_line" -ge "$packing_line" ]; then
  echo "the 'macos-signed' job of release.yml does not sign and notarize the node before it packs it: the tarball would hold an unsigned binary." >&2
  failures=$((failures + 1))
fi
require "the 'attach' job of release.yml does not leave the artifact macos-node-unsigned out of what it downloads: the unsigned binary would be a file of the release." "$attach" "pattern: '!macos-node-unsigned'"
require_no_kept_token "attach" "$attach"
require_no_kept_token "sbom" "$sbom"

# The files that a run without a tag builds (a pull request, or a run by hand with no tag) are no release: nobody signed them, so
# their artifacts are named pr-unverified-... and kept one day, and only a run with a tag keeps its files for 30 days.
# artifact_names_unverified <file> <uploads>: counts a failure when the file does not name that many uploads as unverified.
artifact_names_unverified() {
  local named
  named="$(grep -cF -- "name: \${{ inputs.tag == '' && format('pr-unverified-{0}'" "$1" || true)"
  if [ "$named" -ne "$2" ]; then
    echo "$(basename "$1") names $named of its $2 installer uploads pr-unverified-... for a run with no tag: a build that nobody signed would be kept under the name of a release's file." >&2
    failures=$((failures + 1))
  fi
  named="$(grep -cF -- "retention-days: \${{ inputs.tag == '' && 1 || 30 }}" "$1" || true)"
  if [ "$named" -ne "$2" ]; then
    echo "$(basename "$1") keeps $named of its $2 installer uploads for one day when a run has no tag: a build that nobody signed would stay in Actions for 30 days." >&2
    failures=$((failures + 1))
  fi
  if grep -qE '^[[:space:]]*retention-days: 30$' "$1"; then
    echo "$(basename "$1") keeps an upload for 30 days whatever the run: the installers of a run with no tag must be kept one day." >&2
    failures=$((failures + 1))
  fi
}
artifact_names_unverified "$release" 3
artifact_names_unverified "$android_workflow" 1
artifact_names_unverified "$desktop_workflow" 1

require "release.yml has no job 'sbom' that calls release-sbom.yml: a release would carry no SBOM." "$sbom_call" "uses: ./.github/workflows/release-sbom.yml"
require "release-sbom.yml has no job 'sbom' that runs scripts/release/sbom.sh: a release would carry no SBOM." "$sbom" "scripts/release/sbom.sh"
require "the 'sbom' job of release-sbom.yml does not upload its lists as an artifact, so the release cannot carry them." "$sbom" "actions/upload-artifact"
require "the 'attach' job of release.yml does not wait for the 'linux', 'macos-signed' and 'sbom' jobs (needs), so the release could go out without one of them." "$attach" "needs: [resolve, linux, macos-signed, sbom]"
require "the 'attach' job of release.yml does not write the checksums (scripts/release/checksums.sh)." "$attach" "scripts/release/checksums.sh"
require "the 'attach' job of release.yml does not sign SHA256SUMS (cosign sign-blob)." "$attach" "cosign sign-blob"
require "the 'attach' job of release.yml does not name the signature bundle SHA256SUMS.sigstore.json, which the release's documentation checks." "$attach" "--bundle dist/SHA256SUMS.sigstore.json"
require "the 'attach' job of release.yml has no id-token: write, which keyless signing needs." "$attach" "id-token: write"
# shellcheck disable=SC2016  # $TAG is the text of the workflow
require "the 'attach' job of release.yml does not attach dist through scripts/release/attach.sh, which reads the release again before each file and uploads by its id." "$attach" 'scripts/release/attach.sh "$TAG" dist'
require "the 'builds' job of release-please.yml does not give id-token: write to the release workflow it calls; the call would be refused at the first release." "$builds" "id-token: write"

require_no_kept_token "android build" "$android_build"
require_no_kept_token "android gate" "$android_gate"
require_no_kept_token "android sign" "$android_sign"
require "the 'build' job of release-android.yml does not check the 16 KB alignment of the native libraries (android/release/check-alignment.sh)." "$android_build" "android/release/check-alignment.sh"
require "the 'gate' job of release-android.yml does not run the start-up gate (android/release/emulator-gate.sh): a release build that crashes at start would count." "$android_gate" "android/release/emulator-gate.sh"
require "the 'sign' job of release-android.yml does not wait for the 'gate' job (needs), so the release could be signed before it has been started." "$android_sign" "needs: [resolve, build, gate]"
require "the 'sign' job of release-android.yml does not write the checksums (scripts/release/checksums.sh)." "$android_sign" "scripts/release/checksums.sh"
require "the 'sign' job of release-android.yml does not sign SHA256SUMS (cosign sign-blob)." "$android_sign" "cosign sign-blob"
require "the 'sign' job of release-android.yml does not name the signature bundle SHA256SUMS.sigstore.json." "$android_sign" "--bundle dist/SHA256SUMS.sigstore.json"
require "the 'sign' job of release-android.yml has no id-token: write, which keyless signing needs." "$android_sign" "id-token: write"
require "the 'android-builds' job of release-please.yml does not call release-android.yml." "$android_call" "uses: ./.github/workflows/release-android.yml"
require "the 'android-builds' job of release-please.yml does not give id-token: write to the workflow it calls; the call would be refused at the first release." "$android_call" "id-token: write"
forbid "release-android.yml attaches a file to a GitHub Release (gh release): the Android files stay workflow artifacts until the owner decides to publish." "$android_workflow" "gh release"
forbid "release-android.yml uses an action that publishes a GitHub Release: the Android files stay workflow artifacts until the owner decides to publish." "$android_workflow" "action-gh-release"
# The strict release build runs on a pull request that changes the Gradle files it reads: the build scripts, the properties, the wrapper and the checksums of the dependencies.
require "release-android.yml does not start on a pull request that changes android/gradle/** (the checksums of the dependencies, the version catalog, the wrapper): the strict release build would not run for it." "$(cat "$android_workflow")" "      - 'android/gradle/**'"
for watched in "android/*.gradle.kts" "android/gradle.properties" "android/gradlew*"; do
  require "release-android.yml does not start on a pull request that changes $watched (a file the release build reads): the strict release build would not run for it." "$(cat "$android_workflow")" "$watched"
done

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
require "the 'verify' job of android-play-internal.yml does not name the identity of release-android.yml on main for the signature." "$play_verify" "/.github/workflows/release-android.yml@refs/heads/main"
# shellcheck disable=SC2016  # the text is the workflow's
require "the 'verify' job of android-play-internal.yml does not take only a run of this repository's main (android/release/check-run.sh): the run is named by whoever starts the workflow." "$play_verify" 'android/release/check-run.sh "$RUN_ID"'
# shellcheck disable=SC2016  # the text is the workflow's
require "the 'verify' job of android-play-internal.yml does not check the repository the signature was made for (--certificate-github-workflow-repository): a workflow that another repository calls signs under the same identity." "$play_verify" '--certificate-github-workflow-repository "$REPOSITORY"'
require "the 'verify' job of android-play-internal.yml does not check the ref the signature was made for (--certificate-github-workflow-ref refs/heads/main)." "$play_verify" '--certificate-github-workflow-ref refs/heads/main'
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
require "release-resolve-ref.yml does not check out the tag by its full name (refs/tags/<tag>): a branch with the name of the tag would be taken for it." "$resolve_job" "refs/tags/{0}"
require "release-resolve-ref.yml does not fetch the history (fetch-depth: 0) that the check against main needs." "$resolve_job" "fetch-depth: 0"
require "release-resolve-ref.yml does not run scripts/release/resolve-ref.sh, which requires the tag's commit to be on main." "$resolve_job" "scripts/release/resolve-ref.sh"
require "the 'resolve' job of release.yml does not call release-resolve-ref.yml." "$release_resolve" "uses: ./.github/workflows/release-resolve-ref.yml"
require "the 'resolve' job of release-android.yml does not call release-resolve-ref.yml." "$android_resolve" "uses: ./.github/workflows/release-resolve-ref.yml"
# shellcheck disable=SC2016  # the text of the workflow
for file in "$release" "$android_workflow" "$sbom_workflow" "$desktop_workflow"; do
  forbid "$(basename "$file") checks out a ref made from inputs.tag: a name that is not written in full takes a branch before a tag. Check out needs.resolve.outputs.sha (release-resolve-ref.yml) instead." "$file" 'ref: ${{ inputs.tag'
done
# shellcheck disable=SC2016  # the text of the workflow
for job in linux macos macos-signed-build macos-signed attach; do
  require "the '$job' job of release.yml does not check out the commit that release-resolve-ref.yml named." "$(job_block "$release" "$job")" 'ref: ${{ needs.resolve.outputs.sha }}'
done
# shellcheck disable=SC2016
for job in build gate sign; do
  require "the '$job' job of release-android.yml does not check out the commit that release-resolve-ref.yml named." "$(job_block "$android_workflow" "$job")" 'ref: ${{ needs.resolve.outputs.sha }}'
done
# shellcheck disable=SC2016
require "the 'sbom' job of release.yml does not pass the commit that release-resolve-ref.yml named to release-sbom.yml." "$sbom_call" 'sha: ${{ needs.resolve.outputs.sha }}'
# shellcheck disable=SC2016
require "the 'sbom' job of release-sbom.yml does not check out the commit it was given." "$sbom" 'ref: ${{ inputs.sha || github.sha }}'
require "the 'build' job of release-android.yml does not wait for the 'resolve' job (needs)." "$android_build" "needs: resolve"
require "the 'gate' job of release-android.yml does not wait for the 'resolve' job (needs)." "$android_gate" "needs: [resolve, build]"

# The Linux checkout is the commit alone, without its tag, and a release's Debian package takes its version from the tag at HEAD
# (scripts/release/debian-package.sh): the job fetches the tag, from the environment, before it makes the package, and checks
# that the tag names the commit it built. Without it, every release's Linux builds fail and the release gets no files.
# shellcheck disable=SC2016  # the text of the workflow
tag_fetch='git fetch --no-tags --depth=1 origin "+refs/tags/$TAG:refs/tags/$TAG"'
fetch_at="$(first_line "$linux" "$tag_fetch")"
debian_at="$(first_line "$linux" "scripts/release/debian-package.sh")"
if [ "$debian_at" -eq 0 ]; then
  echo "the 'linux' job of release.yml does not make the Debian package (scripts/release/debian-package.sh)." >&2
  failures=$((failures + 1))
elif [ "$fetch_at" -eq 0 ] || [ "$fetch_at" -gt "$debian_at" ]; then
  echo "the 'linux' job of release.yml does not fetch the release's tag ($tag_fetch) before it makes the Debian package: the checkout is the commit alone, and a release package takes its version from the tag at HEAD." >&2
  failures=$((failures + 1))
fi
# shellcheck disable=SC2016  # the text of the workflow
require "the 'linux' job of release.yml does not check that the tag it fetched names the commit it built." "$linux" '[ "$tagged" = "$SHA" ]'
# shellcheck disable=SC2016  # the text of the workflow
require "the 'linux' job of release.yml does not take the tag it fetches from the environment (TAG: \${{ inputs.tag }})." "$linux" 'TAG: ${{ inputs.tag }}'
# shellcheck disable=SC2016  # the text of the workflow
forbid "release.yml writes the tag into a ref of a script (refs/tags/\${{ ... }}): a value written into a script is replaced before the shell reads it; pass it through the environment." "$release" 'refs/tags/${{'

# A release's files are attached once, by a run from main: a run with a tag goes on only from main, whose release.yml is the identity that
# docs/releasing.md checks the signature against, and only while the release has no file. A run by hand takes the tag, so that the files
# of a release whose build failed can be built again from main.
# A called workflow's github.workflow is its caller's name: a group that has it puts release-please's call and a run by hand for one tag in two
# groups that run at once, and both could attach to one release.
# shellcheck disable=SC2016  # the text of the workflow
require "release.yml does not group its runs by the tag alone (concurrency group: release-files-\${{ inputs.tag || github.ref }}): a run by hand and release-please's call for one tag could attach at once." "$(cat "$release")" 'group: release-files-${{ inputs.tag || github.ref }}'
# shellcheck disable=SC2016  # the text of the workflow
forbid "the concurrency group of release.yml names github.workflow, which is the caller's name in a called workflow: two runs for one tag would not wait for each other." "$release" 'group: release-${{ github.workflow }}'
unattached="$(job_block "$release" unattached)"
# shellcheck disable=SC2016  # the text of the workflow
require "the 'unattached' job of release.yml does not refuse a run with a tag that is not from main: its signature would carry an identity that the release's check refuses." "$unattached" '[ "$REF" = refs/heads/main ]'
# shellcheck disable=SC2016  # the text of the workflow
# shellcheck disable=SC2016  # the text is the workflow's
require "the 'unattached' job of release.yml does not refuse a tag that is not v<major>.<minor>.<patch>: the tags of the other apps would attach a node release's files, under the signature that the release's check accepts." "$unattached" '[[ "$TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]'
# shellcheck disable=SC2016  # the text is the workflow's
require "the 'attach' job of release.yml does not give its tag to the checksums (scripts/release/checksums.sh dist \"\$TAG\"): the signed list would not say which release it was made for." "$attach" 'scripts/release/checksums.sh dist "$TAG"'
# shellcheck disable=SC2016  # the text is the workflow's
require "the 'unattached' job of release.yml does not refuse a release that is published (a release found by its tag): a build would replace files that were already downloaded and checked." "$unattached" '[ "$status" -ne 0 ] || { echo "the release $TAG is published'
# shellcheck disable=SC2016  # the text of the workflow
require "the 'unattached' job of release.yml does not look the release up by its tag (releases/tags): a draft is not found there, and a published release is." "$unattached" 'releases/tags/$TAG'
require "the 'unattached' job of release.yml does not stop when the lookup fails for another reason than a missing release (HTTP 404)." "$unattached" '*"HTTP 404"*) ;;'

# The release is a draft while its files are attached and is published by the 'publish' job, after 'attach', when scripts/release/publish.sh
# has found every file of it. release-please makes the release as a draft, with its tag.
publish="$(job_block "$release" publish)"
require_no_kept_token "publish" "$publish"
require "the 'publish' job of release.yml does not wait for the 'attach' job (needs), so a release could be published before its files are attached." "$publish" "needs: [resolve, attach]"
# The whole line, for both: a status function beside the condition (always()) would run the job after a job it needs has failed, so that files
# could be attached, or the release published, without a build that was signed.
for job in attach publish; do
  if ! grep -qx "    if: inputs.tag != ''" <<<"$(job_block "$release" "$job")"; then
    echo "the '$job' job of release.yml does not run only for a tag, and only after the jobs it needs have passed (the whole line: if: inputs.tag != '')." >&2
    failures=$((failures + 1))
  fi
done
# shellcheck disable=SC2016  # the text of the workflow
require "the 'publish' job of release.yml does not publish through scripts/release/publish.sh, which looks for every file of the release first." "$publish" 'scripts/release/publish.sh "$TAG"'
# shellcheck disable=SC2016  # the text of the workflow
require "the 'publish' job of release.yml does not check out the commit that release-resolve-ref.yml named." "$publish" 'ref: ${{ needs.resolve.outputs.sha }}'
if ! jq -e '.packages["."].draft == true and .packages["."]["force-tag-creation"] == true' "$root/release-please-config.json" >/dev/null; then
  echo "release-please-config.json does not make the node release a draft with its tag (draft: true and force-tag-creation: true for the package '.'): the release page would be public before its files are attached." >&2
  failures=$((failures + 1))
fi
# The three jobs that sign refuse a run that is not of this repository's main: a called workflow runs as its caller's repository and ref, and
# its signature names only the workflow, so another repository's call would get this repository's identity. They name one repository id, the one
# of the run that checks (when the runner says it).
signing_refusal() { # <description> <job block>
  local id
  # shellcheck disable=SC2016  # the text is the workflow's
  require "$1 does not refuse a run that is not of the repository (github.repository_id) on refs/heads/main before it signs." "$2" 'REPOSITORY_ID: ${{ github.repository_id }}'
  # shellcheck disable=SC2016  # the text is the workflow's
  require "$1 does not compare the run's ref with refs/heads/main before it signs." "$2" '[ "$REF" = refs/heads/main ]'
  # shellcheck disable=SC2016  # the text is the workflow's
  id="$(grep -o '\[ "\$REPOSITORY_ID" = [0-9]* \]' <<<"$2" | grep -o '[0-9]*' || true)"
  if [ -z "$id" ]; then
    echo "$1 does not compare the repository's id with a number (REPOSITORY_ID) before it signs." >&2
    failures=$((failures + 1))
  elif [ -n "${GITHUB_REPOSITORY_ID:-}" ] && [ "$id" != "$GITHUB_REPOSITORY_ID" ]; then
    echo "$1 names repository id $id, and this run is of repository $GITHUB_REPOSITORY_ID: nothing would sign." >&2
    failures=$((failures + 1))
  fi
  printf '%s\n' "$id" >> "$ids_file"
}
ids_file="$(mktemp)"
trap 'rm -f "$ids_file"' EXIT
signing_refusal "the 'attach' job of release.yml" "$attach"
signing_refusal "the 'sign' job of release-android.yml" "$android_sign"
signing_refusal "the 'sign' job of release-desktop.yml" "$desktop_sign"
if [ "$(sort -u "$ids_file" | grep -c .)" -gt 1 ]; then
  echo "the signing jobs name different repository ids ($(sort -u "$ids_file" | tr '\n' ' ')): they must name one." >&2
  failures=$((failures + 1))
fi
require "the 'resolve' job of release.yml does not wait for the 'unattached' job (needs), so a release's files could be built and attached again." "$release_resolve" "needs: unattached"
require "release.yml's run by hand (workflow_dispatch) has no 'tag' input, so the files of a release whose build failed cannot be built again from main." "$(job_block "$release" workflow_dispatch)" "      tag:"

# The release pull requests are opened by the workflow's own token, whose pull_request runs are held for approval. Only the checks of those
# runs are attached to a pull request, which is what the ruleset's required check counts (a dispatched run of pr.yml reports on the same commit
# and counts for nothing), so the 'checks' job approves the held pr.yml run of each release branch's newest commit, after the lock file's commit.
# shellcheck disable=SC2016  # the text of the workflow
require "the 'checks' job of release-please.yml does not approve the held pr.yml run (gh api -X POST .../actions/runs/\$run_id/approve): a release pull request would show no checks that its ruleset counts." "$checks_job" 'gh api -X POST "repos/$GH_REPO/actions/runs/$run_id/approve"'
# shellcheck disable=SC2016  # the text of the workflow
lacks "the 'checks' job of release-please.yml dispatches a workflow (gh workflow run): the checks of a dispatched run are not the pull request's, and the ruleset does not count them." "$checks_job" "gh workflow run"
# shellcheck disable=SC2016  # the text of the workflow
require "the 'checks' job of release-please.yml does not look for the run of the pull_request event of a workflow file for the branch's newest commit (event=pull_request&head_sha=\$sha): it could approve the run of another event or of an older commit." "$checks_job" 'actions/workflows/$3/runs?branch=$1&event=pull_request&head_sha=$2'
require "the 'checks' job of release-please.yml does not approve the held run of pr.yml (for workflow in pr.yml): pr-result, the required check, would stay held." "$checks_job" 'for workflow in pr.yml; do'
lacks "the 'checks' job of release-please.yml waits for a run of main.yml, which runs on no pull request: the job would fail at each release." "$checks_job" "main.yml"
require "the 'checks' job of release-please.yml does not keep to the runs of this repository (head_repository.full_name == env.GH_REPO): it could approve the run of a fork's pull request." "$checks_job" '.head_repository.full_name == env.GH_REPO'
# shellcheck disable=SC2016  # the text of the workflow
require "the 'checks' job of release-please.yml does not check in the answer that the run is of the pull_request event (.event == \"pull_request\"): the query's event is only a parameter, which GitHub ignores when it is not one it knows." "$checks_job" '.event == "pull_request"'
# shellcheck disable=SC2016  # the text of the workflow
require "the 'checks' job of release-please.yml does not check in the answer that the run is of the branch's newest commit (.head_sha == \$sha): the query's head_sha is only a parameter, which GitHub ignores when it is not one it knows." "$checks_job" '.head_sha == $sha'
# The script of the job reads what release-please said from the environment, never from an expression written into it: a ${{ }} in the script is
# replaced before the shell reads it, so a value with a quote or a $( ) in it would run as shell with the job's token.
checks_run="$(awk '/^        run: \|/ { grab = 1; next } grab && /^          / { print; next } grab { exit }' <<<"$checks_job")"
[ -n "$checks_run" ] || { echo "the 'checks' job of release-please.yml has no run script to read" >&2; failures=$((failures + 1)); }
# shellcheck disable=SC2016  # the text of the workflow
lacks "the script of the 'checks' job of release-please.yml holds a \${{ }} expression: a value from release-please would be put into the shell script, and must come through env instead." "$checks_run" '${{'
require "the 'checks' job of release-please.yml does not wait for 'cargo-lock': the approval would be for a commit that the lock file's commit then replaces." "$checks_job" "needs: [release-please, cargo-lock]"
# The runs a release pull request's pushes start are approved only when someone is about to release (a dispatch of release-please.yml from main), never on
# a push to main: an ordinary rewrite of the branch runs no check. The job reads the open release pull requests of this repository itself, since release-please
# says nothing when it changed nothing.
require "the 'checks' job of release-please.yml does not run only for a workflow_dispatch (github.event_name == 'workflow_dispatch'): the checks would run on every rewrite of the release branch." "$checks_job" "github.event_name == 'workflow_dispatch'"
require "the 'checks' job of release-please.yml does not run only from main (github.ref == 'refs/heads/main'): a dispatch from another branch would approve checks with that branch's workflow." "$checks_job" "github.ref == 'refs/heads/main'"
require "the 'checks' job of release-please.yml does not list the open pull requests (pulls?state=open)." "$checks_job" "pulls?state=open"
# shellcheck disable=SC2016  # the text of the workflow
require "the 'checks' job of release-please.yml does not keep to the pull requests of this repository (.head.repo.full_name == env.GH_REPO): it could approve the run of a fork's pull request." "$checks_job" '.head.repo.full_name == env.GH_REPO'
lacks "the 'checks' job of release-please.yml reads the release pull requests from release-please's output (PULL_REQUESTS): that is empty when release-please changed nothing, and the dispatch would approve nothing." "$checks_job" "PULL_REQUESTS"
# The job's permissions are exactly actions: write (approving a run) and contents: read (the branch's newest commit): the lines of its permissions
# block, with blank and comment-only lines inside a block mapping skipped, as YAML skips them, so they cannot hide a scope after them.
checks_permissions="$(awk '/^    permissions:/ { inside = 1; next } inside && /^[[:space:]]*(#.*)?$/ { next } inside && /^      / { print; next } inside { exit }' <<<"$checks_job" | sed 's/[[:space:]]*#.*$//; s/^[[:space:]]*//; /^$/d' | sort | tr '\n' ';')"
if [ "$checks_permissions" != "actions: write;contents: read;" ]; then
  echo "the 'checks' job of release-please.yml has permissions other than exactly 'actions: write' and 'contents: read' (found: $checks_permissions): it only approves a run." >&2
  failures=$((failures + 1))
fi
# shellcheck disable=SC2016  # the text of the workflow
require "the 'checks' job of release-please.yml does not check the branch name against the release branches' pattern before it approves." "$checks_job" "grep -qE '^release-please--branches--main(--components--[a-z]+)?\$'"
# The web client's limits are only printed while web/src/perf/judging.ts says `record`, so the release of the component `agency` gets its checks only
# when both the commit they are for and main, which the branch is merged into, say `judge` (agency#5782).
# shellcheck disable=SC2016  # the text of the workflow
require "the 'checks' job of release-please.yml does not hold the release of the component agency to the web's limits (if [ \"\$branch\" = release-please--branches--main--components--agency ])." "$checks_run" 'if [ "$branch" = release-please--branches--main--components--agency ]; then'
# shellcheck disable=SC2016  # the text of the workflow
require "the 'checks' job of release-please.yml does not judge both the branch's newest commit and main (for ref in \"\$sha\" main)." "$checks_run" 'for ref in "$sha" main; do'
# shellcheck disable=SC2016  # the text of the workflow
require "the 'checks' job of release-please.yml does not read web/src/perf/judging.ts at each of them (contents/web/src/perf/judging.ts?ref=\$ref)." "$checks_run" '"repos/$GH_REPO/contents/web/src/perf/judging.ts?ref=$ref"'
# shellcheck disable=SC2016  # the text of the workflow
require "the 'checks' job of release-please.yml does not require web/src/perf/judging.ts to say judge, as a whole line, before it approves." "$checks_run" "grep -qxF \"export const JUDGING: Judging = 'judge'\" <<< \"\$judging\""
# The time the web client takes to draw is judged by web-load.yml: the client main has now must have passed there on a first attempt, and never have failed.
# shellcheck disable=SC2016  # the text of the workflow
require "the 'checks' job of release-please.yml does not read what web-load.yml said of the web client on main before it approves." "$checks_run" 'judged="$(loads_judged)" || {'
# shellcheck disable=SC2016  # the text of the workflow
require "the 'checks' job of release-please.yml does not compare the web client of a web-load.yml run with main's (web/ and design/icons/)." "$checks_run" '[ "$of_head" = "$client" ] || continue'
# shellcheck disable=SC2016  # the text of the workflow
require "the 'checks' job of release-please.yml does not require a web-load.yml run that passed on its first attempt, and none that failed." "$checks_run" "if ! grep -qxF '1 success' <<< \"\$judged\" || grep -qvE '^[0-9]+ success\$' <<< \"\$judged\"; then"
lacks "the 'checks' job of release-please.yml checks out the repository: it has no need of it, and holds a write token." "$checks_job" "actions/checkout"
# The desktop release: the packages are started after a real install before the checksums are signed, from the commit that
# release-resolve-ref.yml named, and nothing goes to a GitHub Release.
require_no_kept_token "desktop crate" "$desktop_crate"
require_no_kept_token "desktop build" "$desktop_build"
require_no_kept_token "desktop smoke" "$desktop_smoke"
require_no_kept_token "desktop sign" "$desktop_sign"
require_no_kept_token "desktop build-windows" "$desktop_build_windows"
require_no_kept_token "desktop sign-windows" "$desktop_sign_windows"
require_no_kept_token "desktop smoke-windows" "$desktop_smoke_windows"
require "the 'resolve' job of release-desktop.yml does not call release-resolve-ref.yml." "$desktop_resolve" "uses: ./.github/workflows/release-resolve-ref.yml"
# shellcheck disable=SC2016  # the text of the workflow
for job in crate build smoke sign build-windows sign-windows smoke-windows; do
  require "the '$job' job of release-desktop.yml does not check out the commit that release-resolve-ref.yml named." "$(job_block "$desktop_workflow" "$job")" 'ref: ${{ needs.resolve.outputs.sha }}'
done
# shellcheck disable=SC2016  # the text of the workflow
require "the 'crate' job of release-desktop.yml does not fail a release that has no app crate." "$desktop_crate" 'if [ -n "$TAG" ]; then'
require "the 'build' job of release-desktop.yml does not build only when the app crate is there, and it must wait for the 'crate' job." "$desktop_build" "needs: [resolve, crate]"
require "the 'build' job of release-desktop.yml does not build the app with cargo build --release --locked -p agency-desktop." "$desktop_build" "cargo build --release --locked -p agency-desktop"
require "the 'build' job of release-desktop.yml does not fetch the pinned AppImage tools (desktop/release/fetch-appimage-tools.sh)." "$desktop_build" "desktop/release/fetch-appimage-tools.sh"
require "the 'build' job of release-desktop.yml does not pack the Debian package (desktop/release/package-deb.sh)." "$desktop_build" "desktop/release/package-deb.sh"
require "the 'build' job of release-desktop.yml does not pack the AppImage (desktop/release/package-appimage.sh)." "$desktop_build" "desktop/release/package-appimage.sh"
require "the 'build' job of release-desktop.yml does not pass --release to the packaging of a release, which is what ties a package to its tag." "$desktop_build" "inputs.tag != '' && '--release'"
require "the 'smoke' job of release-desktop.yml does not wait for the 'build' job (needs)." "$desktop_smoke" "needs: [resolve, build]"
require "the 'smoke' job of release-desktop.yml does not start the packages in a container (docker run) that holds nothing but the system: the runner has the build's libraries, and would hide a library that the package does not name." "$desktop_smoke" "docker run"
# Every container the smoke job starts is pinned, not only one of them, and comes from ECR Public, not Docker Hub (agency#4721).
runs="$(printf '%s\n' "$desktop_smoke" | grep -c 'docker run' || true)"
pinned="$(printf '%s\n' "$desktop_smoke" | grep -c 'public\.ecr\.aws/docker/library/ubuntu:24.04@sha256:[0-9a-f]\{64\}' || true)"
if [ "$runs" -lt 2 ] || [ "$runs" -ne "$pinned" ]; then
  echo "the 'smoke' job of release-desktop.yml starts $runs containers (docker run) and pins $pinned of them by digest on ECR Public: it must start two (the package and the AppImage), each from public.ecr.aws/docker/library pinned by digest." >&2
  failures=$((failures + 1))
fi
# shellcheck disable=SC2016  # the text of the workflow
require "the 'build' job of release-desktop.yml does not fetch the tags with its checkout (fetch-tags: true): the packaging of a release finds the tag of the commit, which a checkout of one commit does not fetch." "$desktop_build" "fetch-tags: true"
require "the 'sign' job of release-desktop.yml has no timeout-minutes." "$desktop_sign" "timeout-minutes:"
require "the 'smoke' job of release-desktop.yml does not start the installed Debian package (smoke-linux.sh deb)." "$desktop_smoke" "/release/smoke-linux.sh deb"
require "the 'smoke' job of release-desktop.yml does not start the AppImage (smoke-linux.sh appimage)." "$desktop_smoke" "/release/smoke-linux.sh appimage"
require "the 'sign' job of release-desktop.yml does not wait for the 'smoke' job (needs), so the release could be signed before its packages have been started." "$desktop_sign" "needs: [resolve, build, smoke, build-windows, sign-windows, smoke-windows, checks-windows]"
require "the 'sign' job of release-desktop.yml signs a release whose app checks on Windows (checks-windows) did not pass: only a run that is not of a tag may go on without them." "$desktop_sign" "(needs.checks-windows.result == 'success' || (inputs.tag == '' && needs.checks-windows.result == 'skipped'))"
require "the 'sign' job of release-desktop.yml does not write the checksums (scripts/release/checksums.sh)." "$desktop_sign" "scripts/release/checksums.sh"
require "the 'sign' job of release-desktop.yml does not sign SHA256SUMS (cosign sign-blob)." "$desktop_sign" "cosign sign-blob"
require "the 'sign' job of release-desktop.yml does not name the signature bundle SHA256SUMS.sigstore.json." "$desktop_sign" "--bundle dist/SHA256SUMS.sigstore.json"
require "the 'sign' job of release-desktop.yml has no id-token: write, which keyless signing needs." "$desktop_sign" "id-token: write"
require "the 'desktop-builds' job of release-please.yml does not call release-desktop.yml." "$desktop_call" "uses: ./.github/workflows/release-desktop.yml"
require "the 'desktop-builds' job of release-please.yml does not give id-token: write to the workflow it calls; the call would be refused at the first release." "$desktop_call" "id-token: write"
# The Windows installer: built from the commit of the tag, signed only when the owner has turned signing on and only in a
# run of a tag, started after a real install before the checksums are signed.
require "the 'build-windows' job of release-desktop.yml does not build only when the app crate is there, and it must wait for the 'crate' job." "$desktop_build_windows" "needs: [resolve, crate]"
require "the 'build-windows' job of release-desktop.yml does not run on a hosted Windows runner." "$desktop_build_windows" "runs-on: windows-2025"
require "the 'build-windows' job of release-desktop.yml does not build the app with cargo build --release --locked -p agency-desktop." "$desktop_build_windows" "cargo build --release --locked -p agency-desktop"
require "the 'build-windows' job of release-desktop.yml does not make the installer (desktop/release/windows/package-installer.sh)." "$desktop_build_windows" "desktop/release/windows/package-installer.sh"
require "the 'build-windows' job of release-desktop.yml does not pass --release to the packaging of a release, which is what ties the installer to its tag." "$desktop_build_windows" "inputs.tag != '' && '--release'"
require "the 'build-windows' job of release-desktop.yml does not fetch the tags with its checkout (fetch-tags: true): the packaging of a release finds the tag of the commit, which a checkout of one commit does not fetch." "$desktop_build_windows" "fetch-tags: true"
require "the 'build-windows' job of release-desktop.yml does not name bash as its shell: the scripts are bash scripts." "$desktop_build_windows" "shell: bash"
require "the 'sign-windows' job of release-desktop.yml does not wait for the 'build-windows' job (needs)." "$desktop_sign_windows" "needs: [resolve, build-windows]"
require "the 'sign-windows' job of release-desktop.yml has no timeout-minutes: a signing request waits for an approval for hours." "$desktop_sign_windows" "timeout-minutes:"
# shellcheck disable=SC2016  # the text of the workflow
require "the 'sign-windows' job of release-desktop.yml does not take its Environment from the run: only the run of a tag may name the Environment 'windows-signing' that holds the SignPath token, so that a pull request's run can never read it." "$desktop_sign_windows" "environment: \${{ inputs.tag != '' && 'windows-signing' || 'windows-unsigned' }}"
# shellcheck disable=SC2016  # the text of the workflow
require "the 'sign-windows' job of release-desktop.yml reads the signing setting in a run that is not of a tag: only the run of a tag may sign." "$desktop_sign_windows" "DESKTOP_WINDOWS_SIGNING: \${{ inputs.tag != '' && vars.DESKTOP_WINDOWS_SIGNING || 'off' }}"
# shellcheck disable=SC2016  # the text of the workflow
require "the 'sign-windows' job of release-desktop.yml does not decide whether to sign with desktop/release/signing-setup.sh, which names the settings that are missing and refuses a value that is not a mode." "$desktop_sign_windows" 'desktop/release/signing-setup.sh >> "$GITHUB_OUTPUT"'
signpath_only="$(printf '%s\n' "$desktop_sign_windows" | grep -c "if: steps.mode.outputs.mode == 'signpath'" || true)"
if [ "$signpath_only" -ne 2 ]; then
  echo "the 'sign-windows' job of release-desktop.yml runs $signpath_only steps only in the mode signpath: both the upload of what is signed and the signing request must, so that an installer is sent for signing only when the owner turned signing on." >&2
  failures=$((failures + 1))
fi
require "the 'sign-windows' job of release-desktop.yml does not wait for the signing request as long as an approval can take (wait-for-completion-timeout-in-seconds: 18000)." "$desktop_sign_windows" "wait-for-completion-timeout-in-seconds: 18000"
require "the 'sign-windows' job of release-desktop.yml does not run on a GitHub-hosted Linux runner: SignPath Foundation needs every job up to the signing request to run on GitHub-hosted runners." "$desktop_sign_windows" "runs-on: ubuntu-latest"
# The job that gets the SignPath token has exactly contents: read (the lines of its permissions block; blank and comment-only lines
# inside a block mapping are skipped, as YAML skips them, so they cannot hide a scope after them). Nothing in it writes to the repository.
sign_windows_permissions="$(awk '/^    permissions:/ { inside = 1; next } inside && /^[[:space:]]*(#.*)?$/ { next } inside && /^      / { print; next } inside { exit }' <<<"$desktop_sign_windows" | sed 's/[[:space:]]*#.*$//; s/^[[:space:]]*//; /^$/d')"
if [ "$sign_windows_permissions" != "contents: read" ]; then
  echo "the 'sign-windows' job of release-desktop.yml has permissions other than exactly 'contents: read' (found: $(printf '%s' "$sign_windows_permissions" | tr '\n' ';')): it holds the SignPath token, and signs nothing with the workflow's identity." >&2
  failures=$((failures + 1))
fi
# shellcheck disable=SC2016  # the text of the workflow
require "the 'sign-windows' job of release-desktop.yml does not take the signed file from SignPath's output when it signs (from=signed): it would pass on the unsigned one." "$desktop_sign_windows" 'if [ "$MODE" = signpath ]; then from=signed; else from=unsigned; fi'
signpath_uses="$(grep -v '^[[:space:]]*#' "$desktop_workflow" | grep -c 'uses: signpath/' || true)"
signpath_pinned="$(printf '%s\n' "$desktop_sign_windows" | grep -v '^[[:space:]]*#' | grep -c 'uses: signpath/github-action-submit-signing-request@[0-9a-f]\{40\}\( \|$\)' || true)"
if [ "$signpath_uses" -ne 1 ] || [ "$signpath_pinned" -ne 1 ]; then
  echo "release-desktop.yml uses $signpath_uses SignPath actions and pins $signpath_pinned of them by the full commit: it must use signpath/github-action-submit-signing-request once, in the 'sign-windows' job, pinned by its commit, since it gets the SignPath token." >&2
  failures=$((failures + 1))
fi
forbid "the 'sign-windows' job of release-desktop.yml has id-token: nothing in it signs with the workflow's identity." <(printf '%s\n' "$desktop_sign_windows") "id-token"
forbid "release-desktop.yml runs a job on a self-hosted runner: SignPath Foundation signs only a build whose jobs ran on GitHub-hosted runners, and a self-hosted one would hold the release's files." "$desktop_workflow" "self-hosted"
# The token and the settings are the signing job's alone: the jobs that build and start the app never see them.
for job in resolve crate build smoke sign build-windows smoke-windows; do
  if grep -q 'SIGNPATH_' <<<"$(job_block "$desktop_workflow" "$job" | grep -v '^[[:space:]]*#')"; then
    echo "the '$job' job of release-desktop.yml names a SIGNPATH_ setting: the token and the settings are the 'sign-windows' job's alone." >&2
    failures=$((failures + 1))
  fi
done
require "the 'smoke-windows' job of release-desktop.yml does not wait for the 'sign-windows' job (needs): it must start the installer that goes on to the release, signed or not." "$desktop_smoke_windows" "needs: [resolve, sign-windows]"
require "the 'smoke-windows' job of release-desktop.yml does not run on a hosted Windows runner." "$desktop_smoke_windows" "runs-on: windows-2025"
require "the 'smoke-windows' job of release-desktop.yml does not start the installer that was passed on (candidate-windows)." "$desktop_smoke_windows" "name: candidate-windows"
require "the 'smoke-windows' job of release-desktop.yml does not install and start the installer (desktop/release/windows/smoke-windows.sh)." "$desktop_smoke_windows" "desktop/release/windows/smoke-windows.sh"
# shellcheck disable=SC2016  # the text of the workflow
require "the 'smoke-windows' job of release-desktop.yml does not check a signed installer's signature before it starts it (desktop/release/windows/verify-signature.sh)." "$desktop_smoke_windows" "if: needs.sign-windows.outputs.mode == 'signpath'"
require "the 'smoke-windows' job of release-desktop.yml does not require the signature to be SignPath Foundation's." "$desktop_smoke_windows" "--signer 'SignPath Foundation'"
require "the 'smoke-windows' job of release-desktop.yml does not check the product name of the signed installer (--product-name Agency), which SignPath checks when it signs." "$desktop_smoke_windows" "--product-name Agency"
# shellcheck disable=SC2016  # the text of the workflow
require "the 'smoke-windows' job of release-desktop.yml does not check the product version of the signed installer against the one in its name (--product-version)." "$desktop_smoke_windows" '--product-version "$version"'
require "the 'sign' job of release-desktop.yml does not take the installer that was started (candidate-windows) into the files it signs." "$desktop_sign" "name: candidate-windows"
forbid "release-desktop.yml attaches a file to a GitHub Release (gh release): the desktop files stay workflow artifacts until the owner decides to publish." "$desktop_workflow" "gh release"
forbid "release-desktop.yml uses an action that publishes a GitHub Release: the desktop files stay workflow artifacts until the owner decides to publish." "$desktop_workflow" "action-gh-release"
forbid "release-desktop.yml runs a job whatever happened before it (always()): the signing could follow a build that did not start." "$desktop_workflow" "always()"
forbid "release-desktop.yml lets a step fail without failing the job (continue-on-error): a package that did not start could be signed." "$desktop_workflow" "continue-on-error"

# The snapshot of a release is kept by a pull request that the release flow opens with fix-main, and the held pr.yml run of its branch's head is
# approved (the pull request, opened with the workflow's own token, gets held runs, and only a pull_request run's pr-result counts). The workflow writes a branch, so it never listens to merge_group (CLAUDE.md, "Workflow"),
# no job of it holds a write token and starts workflows, and its token stays out of .git/config.
require_no_kept_token "snapshot" "$snapshot_job"
require "the 'snapshot' job of release-please.yml does not call release-snapshot.yml: a node tag would leave main red until someone opens the snapshot's pull request." "$snapshot_call" "uses: ./.github/workflows/release-snapshot.yml"
require "the 'snapshot' job of release-please.yml does not give contents: write to the workflow it calls; the call would be refused at the first release." "$snapshot_call" "contents: write"
require "the 'snapshot' job of release-please.yml does not give pull-requests: write to the workflow it calls; the call would be refused at the first release." "$snapshot_call" "pull-requests: write"
require "the 'snapshot' job of release-please.yml does not give actions: write to the workflow it calls; the call would be refused at the first release." "$snapshot_call" "actions: write"
require "the 'resolve' job of release-snapshot.yml does not call release-resolve-ref.yml." "$snapshot_resolve" "uses: ./.github/workflows/release-resolve-ref.yml"
require "the 'snapshot' job of release-snapshot.yml does not keep the data of the release (scripts/release/snapshot-data.sh)." "$snapshot_job" "scripts/release/snapshot-data.sh"
require "the 'snapshot' job of release-snapshot.yml does not open the pull request (scripts/release/open-snapshot-pr.sh)." "$snapshot_job" "scripts/release/open-snapshot-pr.sh"
require "the 'snapshot' job of release-snapshot.yml does not wait for the 'resolve' job (needs)." "$snapshot_job" "needs: resolve"
# shellcheck disable=SC2016  # the text of the workflow
require "the 'snapshot' job of release-snapshot.yml does not run only on main: a hand run from another branch would push that branch's commits as the snapshot's." "$snapshot_job" "if: github.ref == 'refs/heads/main'"
require "the 'snapshot' job of release-snapshot.yml does not pass the branch on (the output 'branch'): the 'checks' job would never run." "$snapshot_job" "branch: \${{ steps.pull-request.outputs.branch }}"
require "the 'checks' job of release-snapshot.yml does not wait for the 'snapshot' job (needs), so it would run before the branch exists." "$snapshot_checks_job" "needs: snapshot"
require "the 'checks' job of release-snapshot.yml has no actions: write, which approving the held pr.yml run needs: the pull request would get no checks." "$snapshot_checks_job" "actions: write"
# A pull request opened with the workflow's own token has runs of pr.yml on its branch, held for approval (event pull_request, conclusion
# action_required, no jobs). A run of pr.yml dispatched on the branch reports on the same commit but is not the pull request's, so the ruleset's required
# check, pr-result, does not count it (agency#3115): the held pull_request run is the one that is approved.
require "the 'checks' job of release-snapshot.yml does not look for the pull_request run of pr.yml (event=pull_request on the pr.yml runs): only that run's pr-result is the pull request's." "$snapshot_checks_job" "actions/workflows/pr.yml/runs?branch=\$BRANCH&event=pull_request&head_sha=\$sha"
# shellcheck disable=SC2016  # the text of the workflow
require "the 'checks' job of release-snapshot.yml does not approve the held run (POST .../approve): the pull request would have no checks." "$snapshot_checks_job" '-X POST "repos/$GH_REPO/actions/runs/$run_id/approve"'
lacks "the 'checks' job of release-snapshot.yml dispatches pr.yml (gh workflow run): the check of a dispatched run is not the pull request's, and the ruleset does not count it." "$snapshot_checks_job" "gh workflow run"
# The two jobs' permissions are exactly their scopes (the lines of their permissions blocks; blank and comment-only lines inside a block mapping are
# skipped, as YAML skips them, so they cannot hide a scope after them), not a list of what is refused.
permissions_of() { awk '/^    permissions:/ { inside = 1; next } inside && /^[[:space:]]*(#.*)?$/ { next } inside && /^      / { print; next } inside { exit }' <<<"$1" | sed 's/[[:space:]]*#.*$//; s/^[[:space:]]*//; /^$/d' | tr '\n' ';'; }
if [ "$(permissions_of "$publish")" != "contents: write;" ]; then
  echo "the 'publish' job of release.yml has permissions other than exactly 'contents: write' (found: $(permissions_of "$publish")): it only publishes the release." >&2
  failures=$((failures + 1))
fi
if [ "$(permissions_of "$unattached")" != "contents: read;" ]; then
  echo "the 'unattached' job of release.yml has permissions other than exactly 'contents: read' (found: $(permissions_of "$unattached")): it only reads the release." >&2
  failures=$((failures + 1))
fi
if [ "$(permissions_of "$snapshot_job")" != "contents: write;pull-requests: write;" ]; then
  echo "the 'snapshot' job of release-snapshot.yml has permissions other than exactly 'contents: write' and 'pull-requests: write' (found: $(permissions_of "$snapshot_job")): the job that writes the branch must not also start workflows or hold another scope." >&2
  failures=$((failures + 1))
fi
if [ "$(permissions_of "$snapshot_checks_job")" != "actions: write;contents: read;" ]; then
  echo "the 'checks' job of release-snapshot.yml has permissions other than exactly 'actions: write' and 'contents: read' (found: $(permissions_of "$snapshot_checks_job")): it only approves a run." >&2
  failures=$((failures + 1))
fi
lacks "the 'snapshot' job of release-snapshot.yml starts a workflow (gh workflow run): the job that writes the branch holds no scope that starts or approves a run." "$snapshot_job" "gh workflow run"
lacks "the 'snapshot' job of release-snapshot.yml approves a run: that belongs to the 'checks' job, which has only that scope." "$snapshot_job" "/approve"
lacks "the 'checks' job of release-snapshot.yml checks out the repository: it needs no code, and a job with actions: write must not run any." "$snapshot_checks_job" "actions/checkout"
forbid "release-snapshot.yml listens to merge_group: a workflow that writes must not run for a group that has not merged yet." "$snapshot_workflow" "merge_group"
require "scripts/release/open-snapshot-pr.sh does not open the pull request with the label fix-main: while main is red for want of the snapshot, the merge daemon takes only fix-main pull requests." "$(cat "$snapshot_script")" "--label fix-main"
# shellcheck disable=SC2016  # the text of the workflow
require "scripts/release/open-snapshot-pr.sh does not say the branch to the next job (the step output 'branch'), which approves its pr.yml run." "$(cat "$snapshot_script")" 'echo "branch=$branch" >> "$GITHUB_OUTPUT"'

if [ "$failures" -gt 0 ]; then
  echo "The release workflow must make the SBOMs and the signed checksums (docs/releasing.md), build Linux releases for the glibc that docs/install.md names, start the Android release before it signs it, and keep the job token out of .git/config." >&2
  exit 1
fi
echo "The release workflow makes the SBOMs and the signed checksums, builds Linux releases for the glibc that docs/install.md names, starts the Android release before it signs it, and keeps the job token out of .git/config."
