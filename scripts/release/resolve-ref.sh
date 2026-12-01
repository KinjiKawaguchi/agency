#!/usr/bin/env bash
# Names the commit a release workflow builds, once, so that every job of the run builds and signs the same one.
#
#   scripts/release/resolve-ref.sh [tag]      (run in a checkout with the tags and all of main's history)
#
# With no tag it is the commit the checkout is on (a run by hand, or a pull request). With a tag it is the commit of the
# tag refs/tags/<tag>, which must be the commit that the checkout is on and an ancestor of origin/main: a release is
# made from main. A branch that carries the name of the tag is not the tag, and a tag on a commit that main does not hold
# is refused, so what is built and signed is what main holds. It prints sha=<commit>, the line the workflow adds to its outputs.
set -euo pipefail

tag="${1:-}"
fail() {
  echo "RESOLVING THE RELEASE FAILED: $*" >&2
  exit 1
}

head="$(git rev-parse --verify HEAD)"
if [ -z "$tag" ]; then
  echo "sha=$head"
  exit 0
fi
[[ "$tag" =~ ^[A-Za-z0-9][A-Za-z0-9._-]*$ ]] || fail "'$tag' is not a tag name"
sha="$(git rev-parse --verify --quiet "refs/tags/$tag^{commit}")" || fail "there is no tag $tag"
[ "$head" = "$sha" ] || fail "the checkout is at $head, not at the commit of the tag $tag ($sha)"
git rev-parse --verify --quiet refs/remotes/origin/main > /dev/null || fail "the checkout has no origin/main to compare the tag with"
git merge-base --is-ancestor "$sha" refs/remotes/origin/main || fail "the commit of the tag $tag ($sha) is not on main"
echo "sha=$sha"
