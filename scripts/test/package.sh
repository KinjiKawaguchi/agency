#!/bin/bash
# Tests scripts/release/package.sh: what a macOS tarball and a Linux tarball hold, their names (a release's has no
# commit in it), and that the checksum file matches the tarball. It runs in a throwaway repository with a tag.
set -euo pipefail
cd "$(dirname "$0")/../.."
source_dir="$PWD"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | sed -n 1p)"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }
expect() { [ "$2" = "$3" ] || fail "$1: got '$2', wanted '$3'"; }

# A repository that holds what the script packs, committed.
mkdir -p "$work/repo/scripts" "$work/repo/target/release"
cp "$source_dir/scripts/launchd-plist.sh" "$source_dir/scripts/deploy-macos.sh" "$source_dir/scripts/sign-macos.sh" "$source_dir/scripts/systemd-unit.sh" "$work/repo/scripts/"
cp -R "$source_dir/scripts/release" "$work/repo/scripts/release"
cp -R "$source_dir/docs" "$work/repo/docs"
cp "$source_dir"/LICENSE-* "$source_dir/Cargo.toml" "$work/repo/"
printf '#!/bin/sh\necho agency\n' > "$work/repo/target/release/agency"
chmod +x "$work/repo/target/release/agency"
(cd "$work/repo" && git init -q -b main && git add -A -f && git -c user.name=t -c user.email=t@example.com -c commit.gpgsign=false commit -q -m "feat: x")

out="$work/out"; mkdir -p "$out"
(cd "$work/repo" && scripts/release/package.sh target/release/agency macos arm64 "$out" --release >/dev/null)
expect "a macOS tarball holds the binary, the launchd, deploy and signing scripts, the guides, and the licenses" \
  "$(tar tzf "$out/agency-$version-macos-arm64.tar.gz" | sed 's#^[^/]*/##' | LC_ALL=C sort | tr '\n' ' ')" \
  " LICENSE-APACHE LICENSE-MIT agency deploy-macos.sh install.ja.md install.md launchd-plist.sh sign-macos.sh "
(cd "$work/repo" && scripts/release/package.sh target/release/agency linux arm64 "$out" >/dev/null)
linux=""
for candidate in "$out"/agency-"$version"-???????-linux-arm64.tar.gz; do
  [ ! -e "$candidate" ] || linux="$(basename "$candidate")"
done
[ -n "$linux" ] || fail "a build that is not of a release carries the short commit in its name"
expect "a Linux tarball holds the systemd unit script" "$(tar tzf "$out/$linux" | grep -c systemd-unit.sh)" 1
(cd "$out" && { sha256sum -c "agency-$version-macos-arm64.tar.gz.sha256" 2>/dev/null || shasum -a 256 -c "agency-$version-macos-arm64.tar.gz.sha256"; } >/dev/null) \
  || fail "the checksum does not match the tarball"

[ "$failures" -eq 0 ] && echo "package: ok"
exit "$failures"
