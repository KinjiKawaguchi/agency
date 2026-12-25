#!/usr/bin/env bash
# Fails if a Rust file is not formatted; with --fix, formats the files.
#
#   scripts/check-format.sh [--fix|--list]
#
# `cargo fmt` finds files by following `mod` declarations, so it never sees a file that a macro declares, such as the
# test files `node_tests!` takes in. rustfmt is given every Rust file instead, also one not yet added to git.
# desktop and agency-client-protocol are workspaces of their own, with format checks of their own.
# --list prints the files the check reads, and reads none of them.
set -euo pipefail
cd "$(dirname "$0")/.."

case "${1-}" in
  '') mode=--check ;;
  --fix) mode=--emit=files ;;
  --list) mode=--list ;;
  *) echo 'usage: scripts/check-format.sh [--fix|--list]' >&2; exit 2 ;;
esac

edition="$(sed -n 's/^edition = "\(.*\)"$/\1/p' Cargo.toml)"
files=()
while IFS= read -r -d '' file; do
  # git still lists a file that was deleted and not yet staged.
  if [ -f "$file" ]; then files+=("$file"); fi
done < <(git ls-files -z --cached --others --exclude-standard -- '*.rs' ':!desktop' ':!crates/agency-client-protocol')

# rustfmt given no file ends well: a list that git could not give must not pass for a formatted one.
if [ "${#files[@]}" -eq 0 ]; then echo 'check-format: git lists no Rust file' >&2; exit 1; fi
if [ "$mode" = --list ]; then printf '%s\n' "${files[@]}"; exit 0; fi

rustfmt --edition "$edition" "$mode" "${files[@]}"
