#!/usr/bin/env bash
# Refuses a run whose Android release may not go to Google Play. The AAB that android-play-internal.yml publishes comes from
# the artifacts of a run that the person who starts the workflow names, so the run is checked first: it is a run of this
# repository, of main, of the workflow that builds and signs the release (release-please.yml calls release-android.yml, and
# release-android.yml can be started by hand), started by a push or by hand, not by a pull request.
#
#   GH_REPO=<owner>/<repo> GH_TOKEN=... android/release/check-run.sh <run-id>
set -euo pipefail

[ $# -eq 1 ] && [[ "$1" =~ ^[0-9]+$ ]] && [ -n "${GH_REPO:-}" ] || { echo "usage: GH_REPO=<owner>/<repo> $0 <run-id>" >&2; exit 2; }
run_id="$1"
fail() {
  echo "THE RUN CANNOT GO TO PLAY: $*" >&2
  exit 1
}
mapfile -t run < <(gh api "repos/$GH_REPO/actions/runs/$run_id" \
  --jq '.path, .head_branch, .event, .head_repository.full_name, .repository.full_name')
[ "${#run[@]}" -eq 5 ] || fail "run $run_id could not be read"
path="${run[0]}" branch="${run[1]}" event="${run[2]}" head_repository="${run[3]}" repository="${run[4]}"

[ "$repository" = "$GH_REPO" ] || fail "run $run_id belongs to $repository, not to $GH_REPO"
[ "$head_repository" = "$GH_REPO" ] || fail "run $run_id ran the code of $head_repository, not of $GH_REPO"
[ "$branch" = main ] || fail "run $run_id ran on '$branch', not on main"
case "$path" in
  .github/workflows/release-please.yml | .github/workflows/release-android.yml) ;;
  *) fail "run $run_id is a run of '$path', not of release-please.yml or release-android.yml" ;;
esac
case "$event" in
  push | workflow_dispatch) ;;
  *) fail "run $run_id was started by '$event', not by a push or by hand" ;;
esac
echo "run $run_id: $path on main ($event)"
