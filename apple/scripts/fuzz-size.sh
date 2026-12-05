#!/usr/bin/env bash
# Says how big the decode fuzz (Tests/AgencyAPITests/WireFuzz) is to run in this pull request: the whole of it, or the smoke that costs a tenth.
#
#   fuzz-size.sh <event> <base sha>        run in the repository; prints environment lines for $GITHUB_ENV, and the reason on stderr
#
# The fuzz decodes about 85,000 inputs in a debug build and holds every core of the runner for a minute, so a pull request that cannot change what it
# guards runs the smoke (40 random cases for each type, and every 8th input of the edge pass: AGENCY_FUZZ_CASES and AGENCY_FUZZ_EDGE_STRIDE). The whole of it
# runs when the pull request changes anything the fuzz reads or is made of, and on every run that is not a pull request: a push to main, a train, the optimized
# build each night. It fails closed: whatever cannot be read (no base, a base that cannot be fetched, a diff that fails or is empty) prints nothing, which is the whole fuzz.
set -u
export LC_ALL=C

say() { printf 'fuzz-size: %s\n' "$*" >&2; }
whole() { say "$1: the decode fuzz runs in full"; exit 0; }

# What the fuzz reads or is made of: the two targets its types and its tests import (AgencyAPI, AgencyProtocol), the fuzz itself, the fixtures it loads from testdata/,
# the files that fix the dependencies, and what chooses the size.
guarded() {
  case "$1" in
    apple/AgencyKit/Sources/AgencyAPI/* | apple/AgencyKit/Sources/AgencyProtocol/*) return 0 ;;
    apple/AgencyKit/Tests/AgencyAPITests/WireFuzz/*) return 0 ;;
    apple/AgencyKit/Package.swift | apple/AgencyKit/Package.resolved) return 0 ;;
    testdata/*) return 0 ;;
    apple/scripts/fuzz-size.sh | .github/workflows/apple.yml) return 0 ;;
  esac
  return 1
}

if [ "$#" -ne 2 ]; then
  say "usage: fuzz-size.sh <event> <base sha>"
  exit 2
fi
event=$1
base=$2

[ "$event" = "pull_request" ] || whole "this run is not a pull request ($event)"
[ -n "$base" ] || whole "no base commit"
case "$base" in
  *[!0-9a-f]* | "") whole "the base is not a commit id" ;;
esac
if ! git rev-parse --verify --quiet "$base^{commit}" > /dev/null; then
  git fetch --quiet --depth=1 origin "$base" 2> /dev/null || whole "the base commit cannot be fetched"
fi
files=$(git diff --no-renames --name-only "$base" HEAD 2> /dev/null) || whole "the diff cannot be read"
[ -n "$files" ] || whole "the diff is empty"

while IFS= read -r file; do
  if guarded "$file"; then
    whole "$file is something the fuzz reads"
  fi
done <<< "$files"

say "no file of this pull request is something the fuzz reads: the smoke runs"
printf 'AGENCY_FUZZ_CASES=40\nAGENCY_FUZZ_EDGE_STRIDE=8\n'
