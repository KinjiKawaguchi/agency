#!/usr/bin/env bash
# Runs the commands that check a release signature, as docs/releasing.md, the install guides and android-play-internal.yml give them, on a kept
# signature of a real release (testdata/release-signature: the SHA256SUMS and the Sigstore bundle of a node release, and
# the Sigstore trusted root that checks it without the network). The commands must pass on it, and must refuse it when the
# repository or the ref they name is another one: the identity alone would accept a signature that a workflow made for
# another repository's run. Each command also carries both flags, which a genuine release passes whether or not they are there.
#
#   scripts/test/release-signature.sh        (needs cosign)
set -euo pipefail
cd "$(dirname "$0")/../.."
root="$PWD"
data="$root/testdata/release-signature"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }
expect() { [ "$2" = "$3" ] || fail "$1: got '$2', wanted '$3'"; }
command -v cosign > /dev/null || fail "cosign is not installed: the commands of a release check cannot be run"
cp "$data/SHA256SUMS" "$data/SHA256SUMS.sigstore.json" "$work/"
export HOME="$work/home"
mkdir -p "$HOME"

# The repository that signed: the workflow's address in the signing certificate of the bundle.
signer="$(python3 -I -c '
import base64, json, subprocess, sys
bundle = json.load(open(sys.argv[1]))
der = base64.b64decode(bundle["verificationMaterial"]["certificate"]["rawBytes"])
text = subprocess.run(["openssl", "x509", "-inform", "DER", "-noout", "-ext", "subjectAltName"], input=der, capture_output=True, check=True).stdout.decode()
print(text.split("https://github.com/")[1].split("/.github/")[0])
' "$work/SHA256SUMS.sigstore.json")"
[[ "$signer" =~ ^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]] || fail "the repository of the signature was not read: '$signer'"

# command_of <file> <first line's start>: the shell command that starts at that line and goes on while a line ends in a backslash.
command_of() {
  awk -v start="$2" 'found || index($0, start) == 1 { found = 1; print; if ($0 !~ /\\$/) exit }' "$1"
}
docs_command="$(command_of docs/releasing.md 'cosign verify-blob SHA256SUMS')"
play_command="$(command_of .github/workflows/android-play-internal.yml '          cosign verify-blob SHA256SUMS')"
guide_command="$(command_of docs/install.md 'cosign verify-blob SHA256SUMS')"
guide_ja_command="$(command_of docs/install.ja.md 'cosign verify-blob SHA256SUMS')"
[ -n "$docs_command" ] && [ -n "$play_command" ] && [ -n "$guide_command" ] && [ -n "$guide_ja_command" ] || fail "a command of the release check was not found"
expect "the Japanese guide gives the command of the English guide" "$guide_ja_command" "$guide_command"
# The documented command names <owner>/<repo>; the Play job names the release-android.yml workflow, and the kept signature is the node release's.
docs_command="${docs_command//<owner>\/<repo>/$signer}"
play_command="${play_command//release-android.yml/release.yml}"
for command in "$docs_command" "$play_command" "$guide_command"; do
  case "$command" in *'--certificate-github-workflow-repository'*) ;; *) fail "a command does not check the repository the signature was made for: $command" ;; esac
  case "$command" in *'--certificate-github-workflow-ref refs/heads/main'*) ;; *) fail "a command does not check the ref the signature was made for: $command" ;; esac
done

# run_command <command>: sets status and output; the command runs in the directory of the signature.
run_command() {
  set +e
  output="$(cd "$work" && REPOSITORY="$signer" repo="$signer" eval "$1 --trusted-root '$data/trusted_root.json'" 2>&1)"
  status=$?
  set -e
}
for command in "$docs_command" "$play_command" "$guide_command"; do
  run_command "$command"
  expect "the command passes on the genuine signature: $output" "$status" 0
done
run_command "${guide_command//--certificate-github-workflow-repository \"\$repo\"/--certificate-github-workflow-repository other/repo}"
expect "the guide's check refuses another repository" "$status" 1
run_command "${guide_command//--certificate-github-workflow-ref refs\/heads\/main/--certificate-github-workflow-ref refs\/heads\/other}"
expect "the guide's check refuses another ref" "$status" 1
run_command "${docs_command//--certificate-github-workflow-repository $signer/--certificate-github-workflow-repository other/repo}"
expect "a signature made for another repository is refused" "$status" 1
run_command "${docs_command//--certificate-github-workflow-ref refs\/heads\/main/--certificate-github-workflow-ref refs\/heads\/other}"
expect "a signature made for another ref is refused" "$status" 1
run_command "${play_command//--certificate-github-workflow-repository \"\$REPOSITORY\"/--certificate-github-workflow-repository other/repo}"
expect "the Play job's check refuses another repository" "$status" 1
run_command "${play_command//--certificate-github-workflow-ref refs\/heads\/main/--certificate-github-workflow-ref refs\/heads\/other}"
expect "the Play job's check refuses another ref" "$status" 1
echo "release-signature: ok"
