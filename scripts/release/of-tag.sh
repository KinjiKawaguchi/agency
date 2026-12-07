# shellcheck shell=bash
# Sourced by attach.sh and publish.sh: the one release of a tag, as the repository's list of releases shows it (a draft is in the
# list for a token that can write, and is not found by its tag).
#
#   release_of_tag <tag>     needs GH_REPO; sets release_id, release_is_draft and the arrays asset_ids, asset_states and asset_names
#
# An asset counts as attached only when its state is `uploaded`: an upload that was cut off leaves one in another state (asset_states).
#
# Prints why and returns 1 when the tag has no release among the newest 100, or more than one: two releases of a tag would mix their
# fields, and a file could go to the other one.

release_of_tag() {
  local tag="$1" lines
  # The tag was checked by the caller (v<major>.<minor>.<patch>), so it is safe in the filter.
  mapfile -t lines < <(gh api "repos/$GH_REPO/releases?per_page=100" \
    --jq "[.[] | select(.tag_name == \"$tag\")] as \$found | (\$found | length), (\$found[0] // empty | .id, .draft, (.assets[] | \"\(.id) \(.state) \(.name)\"))")
  case "${lines[0]:-}" in
    1) ;;
    0 | "") echo "there is no release for $tag among the repository's newest releases" >&2; return 1 ;;
    *) echo "${lines[0]} releases have the tag $tag: a file could go to the wrong one" >&2; return 1 ;;
  esac
  # shellcheck disable=SC2034  # read by the scripts that source this file
  release_id="${lines[1]}" release_is_draft="${lines[2]}"
  [[ "$release_id" =~ ^[0-9]+$ ]] || { echo "the release of $tag has no id: '$release_id'" >&2; return 1; }
  asset_ids=() asset_states=() asset_names=()
  local line rest
  for line in "${lines[@]:3}"; do
    asset_ids+=("${line%% *}")
    rest="${line#* }"
    asset_states+=("${rest%% *}")
    asset_names+=("${rest#* }")
  done
}
