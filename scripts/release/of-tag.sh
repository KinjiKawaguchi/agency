# shellcheck shell=bash
# Sourced by attach.sh and publish.sh: the one release of a tag, as the repository's list of releases shows it, every page of it (a
# draft is in the list for a token that can write, and is not found by its tag).
#
#   release_of_tag <tag>     needs GH_REPO; sets release_id, release_is_draft and the arrays asset_ids, asset_states and asset_names
#
# An asset counts as attached only when its state is `uploaded`: an upload that was cut off leaves one in another state (asset_states).
#
# Prints why and returns 1 when the tag has no release, or more than one: two releases of a tag would mix their fields, and a file could
# go to the other one. The whole list is read, so a second release of the tag is found however many releases came after it.

release_of_tag() {
  local tag="$1" lines line rest count=0
  # The tag was checked by the caller (v<major>.<minor>.<patch>), so it is safe in the filter. gh runs the filter on each page: a
  # release of the tag is a `release` line, followed by an `asset` line for each of its files.
  mapfile -t lines < <(gh api --paginate "repos/$GH_REPO/releases?per_page=100" \
    --jq ".[] | select(.tag_name == \"$tag\") | \"release \(.id) \(.draft)\", (.assets[] | \"asset \(.id) \(.state) \(.name)\")")
  for line in "${lines[@]}"; do
    [[ "$line" != release\ * ]] || count=$((count + 1))
  done
  case "$count" in
    1) ;;
    0) echo "there is no release for $tag" >&2; return 1 ;;
    *) echo "$count releases have the tag $tag: a file could go to the wrong one" >&2; return 1 ;;
  esac
  rest="${lines[0]#release }"
  # shellcheck disable=SC2034  # read by the scripts that source this file
  release_id="${rest%% *}" release_is_draft="${rest#* }"
  [[ "$release_id" =~ ^[0-9]+$ ]] || { echo "the release of $tag has no id: '$release_id'" >&2; return 1; }
  asset_ids=() asset_states=() asset_names=()
  for line in "${lines[@]:1}"; do
    line="${line#asset }"
    asset_ids+=("${line%% *}")
    rest="${line#* }"
    asset_states+=("${rest%% *}")
    asset_names+=("${rest#* }")
  done
}
