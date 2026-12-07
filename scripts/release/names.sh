# shellcheck shell=bash
# Sourced by attach.sh and publish.sh: the files a node release holds, which both name from this one list.
#
#   release_file_names <version>    one file name for each line
#   is_in <name> <list...>          whether the name is in the list

release_file_names() {
  local version="$1"
  printf '%s\n' \
    "agency-$version-linux-x86_64.tar.gz" "agency-$version-linux-x86_64.tar.gz.sha256" \
    "agency-$version-linux-arm64.tar.gz" "agency-$version-linux-arm64.tar.gz.sha256" \
    "agency-$version-macos-arm64.tar.gz" "agency-$version-macos-arm64.tar.gz.sha256" \
    "agency_${version}_amd64.deb" "agency_${version}_amd64.deb.sha256" \
    "agency_${version}_arm64.deb" "agency_${version}_arm64.deb.sha256" \
    "agency-$version-sbom-rust.cdx.json" "agency-$version-sbom-web.cdx.json" \
    SHA256SUMS SHA256SUMS.sigstore.json
}

# is_in <name> <list...>: whether the name is one of the list.
is_in() {
  local wanted="$1" item
  shift
  for item in "$@"; do
    [ "$item" != "$wanted" ] || return 0
  done
  return 1
}
