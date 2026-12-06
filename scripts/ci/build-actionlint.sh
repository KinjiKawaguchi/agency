#!/usr/bin/env bash
# Builds actionlint from upstream's pinned commit with the patch of .github/actionlint/ put on it, into the folder given: <folder>/actionlint.
# The source is fetched by the commit's hash and checked to be that commit, the patch must apply as it is, and the dependencies are the ones upstream's
# go.sum names. The version line of the binary says it is patched (scripts/ci/check-actionlint-patch.sh reads it).
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
out="${1:?usage: build-actionlint.sh <folder for the binary>}"
# shellcheck source=.github/actionlint/pin.env
. "$root/.github/actionlint/pin.env"
patch_file="$root/.github/actionlint/$ACTIONLINT_PATCH"
patch_sum="$(sha256sum "$patch_file" | cut -c1-12)"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
git init -q "$work/src"
git -C "$work/src" fetch -q --depth 1 "$ACTIONLINT_REPOSITORY" "$ACTIONLINT_COMMIT"
fetched="$(git -C "$work/src" rev-parse FETCH_HEAD)"
if [ "$fetched" != "$ACTIONLINT_COMMIT" ]; then
  echo "build-actionlint: asked for $ACTIONLINT_COMMIT and got $fetched" >&2
  exit 1
fi
git -C "$work/src" checkout -q --detach FETCH_HEAD
git -C "$work/src" apply --check "$patch_file"
git -C "$work/src" apply "$patch_file"

mkdir -p "$out"
(
  cd "$work/src"
  CGO_ENABLED=0 GOFLAGS=-mod=readonly go build -trimpath \
    -ldflags "-X github.com/rhysd/actionlint.version=${ACTIONLINT_VERSION}+${ACTIONLINT_PATCH_NAME} -X 'github.com/rhysd/actionlint.installedFrom=built from ${ACTIONLINT_REPOSITORY#https://github.com/} ${ACTIONLINT_COMMIT:0:8} with .github/actionlint/${ACTIONLINT_PATCH} (sha256 ${patch_sum})'" \
    -o "$out/actionlint" ./cmd/actionlint
)
"$out/actionlint" -version | sed -n 1p
