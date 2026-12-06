#!/usr/bin/env bash
# Regenerates the TypeScript types in bindings/ from the Rust types and fails if they differ from the committed ones.
#
#   scripts/check-bindings.sh [packages]
#
# packages are the cargo arguments that choose what is built, `-p agency-proto` when none are given. CI passes
# `--workspace --lib` after it built the workspace's tests: the same features, so nothing is compiled again, where
# `-p agency-proto` alone builds agency-proto and its dependencies with other features.
set -euo pipefail
cd "$(dirname "$0")/.."
# The generated files are deleted, not the directory. On NFS a file that another process holds open is renamed to
# .nfsXXXX when it is removed, so the directory cannot be removed and the export that follows writes nothing.
mkdir -p bindings
find bindings -type f -name '*.ts' -delete
packages=("$@")
[ ${#packages[@]} -gt 0 ] || packages=(-p agency-proto)
cargo test --quiet "${packages[@]}" export_bindings >/dev/null
# Compares with the index, so it also works before the first commit of a new type.
changed="$(git diff --name-status -- bindings)"
untracked="$(git ls-files --others --exclude-standard -- bindings | grep -v '/\.nfs[^/]*$' || true)"
if [ -n "$changed$untracked" ]; then
  echo "bindings/ is out of date. Run scripts/check-bindings.sh and commit the result:" >&2
  printf '%s\n' "$changed" "$untracked" | sed '/^$/d' >&2
  exit 1
fi
