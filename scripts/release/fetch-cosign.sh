#!/bin/bash
# Downloads cosign at the version and hash pinned here, and refuses any file whose SHA-256 is not the pinned one. Nothing is
# taken from a moving "latest": a change of the version is a change of this file. The release workflows install cosign with
# their own action on hosted runners; this is for a runner that has no installer's tools (the signature test in repo.yml).
#
#   scripts/release/fetch-cosign.sh <directory>
#
# Writes <directory>/cosign (Linux, x86_64).
set -euo pipefail

cosign_url=https://github.com/sigstore/cosign/releases/download/v3.1.6/cosign-linux-amd64
cosign_sha256=318a99ade4156a0c4113aa983b46c0a0830fa7896a096c63121ee47b610a94c6

[ $# -eq 1 ] || { echo "usage: $0 <directory>" >&2; exit 2; }
[ "$(uname -s)-$(uname -m)" = Linux-x86_64 ] || { echo "this fetches the Linux x86_64 build of cosign, not $(uname -s) $(uname -m)" >&2; exit 1; }
mkdir -p "$1"
cd "$1"
curl --fail-with-body --silent --show-error --location --proto '=https' --tlsv1.2 --output cosign "$cosign_url"
sha256sum --check --strict --status <<<"$cosign_sha256  cosign" || {
  echo "cosign is not the file that this script pins (SHA-256 $cosign_sha256)" >&2
  rm -f cosign
  exit 1
}
chmod +x cosign
echo "Wrote $PWD/cosign"
