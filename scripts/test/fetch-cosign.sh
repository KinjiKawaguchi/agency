#!/usr/bin/env bash
# Tests scripts/release/fetch-cosign.sh against a stand-in for curl: a file with the pinned SHA-256 is kept, and any other
# file is refused and left on no disk.
#
#   scripts/test/fetch-cosign.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
script="$PWD/scripts/release/fetch-cosign.sh"
fakes="$PWD/scripts/test/cosign-fakes"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }
expect() { [ "$2" = "$3" ] || fail "$1: got '$2', wanted '$3'"; }

if [ "$(uname -s)-$(uname -m)" != Linux-x86_64 ]; then
  echo "fetch-cosign: skipped (the script fetches the Linux x86_64 build)"
  exit 0
fi
pinned="$(sed -n 's/^cosign_sha256=//p' "$script")"
[[ "$pinned" =~ ^[0-9a-f]{64}$ ]] || fail "the script pins no SHA-256: '$pinned'"
url="$(sed -n 's/^cosign_url=//p' "$script")"
case "$url" in https://github.com/sigstore/cosign/releases/download/v[0-9]*/cosign-linux-amd64) ;; *) fail "the pinned address is not a versioned release file of cosign: $url" ;; esac

run() { # run <content>: sets status and output
  rm -rf "$work/state" "$work/out"; mkdir -p "$work/state"
  set +e
  output="$(env PATH="$fakes:$PATH" FAKE_STATE="$work/state" FAKE_CONTENT="$1" "$script" "$work/out" 2>&1)"
  status=$?
  set -e
}
# The content that has the pinned hash is not known (it is the real cosign), so the stand-in's content is checked against
# a copy of the script that pins the hash of the stand-in's content.
content="a file that stands in for cosign"
copy="$work/pinned.sh"
sed "s|^cosign_sha256=.*|cosign_sha256=$(printf '%s' "$content" | sha256sum | cut -d' ' -f1)|" "$script" > "$copy"
chmod +x "$copy"
rm -rf "$work/state" "$work/out"; mkdir -p "$work/state"
env PATH="$fakes:$PATH" FAKE_STATE="$work/state" FAKE_CONTENT="$content" "$copy" "$work/out" > /dev/null
[ -x "$work/out/cosign" ] || fail "a file with the pinned hash is not kept as an executable"
expect "the pinned address is the one fetched" "$(cat "$work/state/urls")" "$url"
for flag in --fail-with-body "--proto =https" --tlsv1.2; do
  case "$(cat "$work/state/args")" in *"$flag"*) ;; *) fail "curl was not given $flag: $(cat "$work/state/args")" ;; esac
done

run "$content"
expect "a file with another hash than the pinned one is refused" "$status" 1
[ ! -e "$work/out/cosign" ] || fail "a refused file was left on disk"
case "$output" in *"not the file that this script pins"*) ;; *) fail "the refusal does not say why: $output" ;; esac
status=0; "$script" > /dev/null 2>&1 || status=$?
expect "no directory is a usage error" "$status" 2
echo "fetch-cosign: ok"
