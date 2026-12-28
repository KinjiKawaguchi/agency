#!/usr/bin/env bash
# Tests the desktop packaging scripts (desktop/release) on a fixture repository with a stand-in app: a C program that
# exits 0, with the packaging files the contract of the app names. Each rule of a script has a case that must fail when
# the line that holds it is removed.
# shellcheck disable=SC2016,SC2126  # the text of stand-in scripts; counts of lines that may be none
set -euo pipefail
cd "$(dirname "$0")/../../.."
src="$PWD/desktop/release"
fakes="$src/test/fakes"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }
expect() { [ "$2" = "$3" ] || fail "$1: got '$2', wanted '$3'"; }
mentions() { case "$3" in *"$2"*) ;; *) fail "$1: the output does not say '$2': $3" ;; esac; }
lacks() { case "$3" in *"$2"*) fail "$1: the output says '$2': $3" ;; esac; }

printf 'int main(void) { return 0; }\n' > "$work/app.c"
gcc -g -o "$work/agency-desktop" "$work/app.c"
static=""
if gcc -static -o "$work/static-app" "$work/app.c" 2>/dev/null; then static="$work/static-app"; fi
printf '#!/bin/sh\nexit 0\n' > "$work/script-app"
chmod +x "$work/script-app"

# fixture: a repository with the workspace, the app crate's manifest, the packaging files and the licences, and the scripts.
fixture() {
  rm -rf "$work/repo" "$work/out"
  mkdir -p "$work/repo/desktop/crates/agency-desktop" "$work/repo/desktop/packaging" "$work/repo/desktop/release"
  cp "$src"/*.sh "$work/repo/desktop/release/"
  cd "$work/repo"
  cat > desktop/Cargo.toml <<'TOML'
[workspace]
members = ["crates/agency-desktop"]

[workspace.package]
version = "0.3.0"
edition = "2024"
TOML
  cat > desktop/crates/agency-desktop/Cargo.toml <<'TOML'
[package]
name = "agency-desktop"
version.workspace = true
description = "Desktop app of a self-hosted organization of AI agents and people"
homepage = "https://example.invalid/agency"
repository = "https://example.invalid/agency.git"
license = "MIT OR Apache-2.0"
TOML
  printf '[Desktop Entry]\nType=Application\nName=Agency\nExec=agency-desktop\nIcon=agency-desktop\nCategories=Network;\n' > desktop/packaging/agency-desktop.desktop
  printf '<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"/>\n' > desktop/packaging/agency-desktop.svg
  printf 'png' > desktop/packaging/agency-desktop-256.png
  printf '# Packaging\n\n<!-- Depends: libasound2t64, libfontconfig1, libc6 -->\n' > desktop/packaging/README.md
  echo mit > LICENSE-MIT
  echo apache > LICENSE-APACHE
  git init -q -b main .
  git add -A
  git -c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false commit -q -m fixture
  cd "$OLDPWD"
}
in_repo() { (cd "$work/repo" && "$@"); }

# deb <args...>: runs package-deb.sh in the fixture; sets status and output.
deb() {
  set +e
  output="$(in_repo desktop/release/package-deb.sh "$@" 2>&1)"
  status=$?
  set -e
}
deb_ok() { deb "$work/agency-desktop" "$work/out"; }

fixture
deb_ok
[ "$status" -eq 0 ] || echo "$output" >&2
expect "a build with the stand-in app packs" "$status" 0
package="$(ls "$work"/out/*.deb)"
short="$(in_repo git rev-parse --short=7 HEAD)"
expect "the package is named with the version and the commit" "$(basename "$package")" "agency-desktop_0.3.0+git${short}_amd64.deb"
control="$(dpkg-deb --field "$package")"
mentions "the package is the app" "Package: agency-desktop" "$control"
mentions "the description is the crate's" "Description: Desktop app of a self-hosted organization of AI agents and people" "$control"
mentions "the homepage is the crate's" "Homepage: https://example.invalid/agency" "$control"
mentions "it depends on the listed libraries" "libasound2t64, libfontconfig1" "$control"
depends="$(dpkg-deb --field "$package" Depends)"
[[ "$depends" =~ ^libc6\ \(\>=\ [0-9.]+\) ]] || fail "the Depends line does not start with the libc the binary needs: $depends"
expect "libc6 listed by the README is not named twice" "$(printf '%s' "$depends" | grep -o 'libc6' | wc -l | tr -d ' ')" 1
contents="$(dpkg-deb --contents "$package")"
for path in ./usr/bin/agency-desktop ./usr/share/applications/agency-desktop.desktop ./usr/share/icons/hicolor/scalable/apps/agency-desktop.svg \
  ./usr/share/icons/hicolor/256x256/apps/agency-desktop.png ./usr/share/doc/agency-desktop/LICENSE-MIT ./usr/share/doc/agency-desktop/LICENSE-APACHE \
  ./usr/share/doc/agency-desktop/copyright ./usr/share/doc/agency-desktop/changelog.gz; do
  mentions "the package holds $path" " $path" "$contents"
done
mentions "the binary is executable by everyone" "-rwxr-xr-x root/root" "$(printf '%s\n' "$contents" | grep ' ./usr/bin/agency-desktop')"
expect "the package has no maintainer scripts" "$(dpkg-deb --ctrl-tarfile "$package" | tar -t | grep -vxE '\./|\./control' | wc -l | tr -d ' ')" 0
mkdir -p "$work/unpacked"
dpkg-deb --extract "$package" "$work/unpacked"
sections="$(LC_ALL=C readelf --sections --wide "$work/unpacked/usr/bin/agency-desktop")"
if grep -q ' \.symtab ' <<<"$sections"; then fail "the binary in the package is not stripped"; fi
rm -rf "$work/unpacked"
desktop-file-validate "$work/repo/desktop/packaging/agency-desktop.desktop" || fail "the fixture's desktop entry is invalid"

# A release is of its tag.
fixture
deb "$work/agency-desktop" "$work/out" --release
expect "a release without a tag fails" "$status" 1
mentions "it says the tag" "HEAD is not at the tag desktop-v0.3.0" "$output"
in_repo git tag v0.3.0
in_repo git tag desktop-v0.2.0
deb "$work/agency-desktop" "$work/out" --release
expect "a release at other tags only fails" "$status" 1
in_repo git tag desktop-v0.3.0
deb "$work/agency-desktop" "$work/out" --release
expect "a release at its tag, with other tags on the commit, packs" "$status" 0
expect "and is named with the plain version" "$(basename "$(ls "$work"/out/*.deb)")" "agency-desktop_0.3.0_amd64.deb"
in_repo git tag -d desktop-v0.3.0 >/dev/null
in_repo git tag desktop-v0.3.01
deb "$work/agency-desktop" "$work/out" --release
expect "a tag that only starts like the version is not the tag" "$status" 1

# The README's list of libraries.
fixture
sed -i '/Depends/d' "$work/repo/desktop/packaging/README.md"
deb_ok
expect "no Depends line fails" "$status" 1
mentions "it says so" "needs exactly one" "$output"
fixture
printf '<!-- Depends: libx11-6 -->\n' >> "$work/repo/desktop/packaging/README.md"
deb_ok
expect "two Depends lines fail" "$status" 1
fixture
sed -i 's|libfontconfig1|lib foo; rm|' "$work/repo/desktop/packaging/README.md"
deb_ok
expect "a name that is not a package name fails" "$status" 1
mentions "it names it" "is not a package name" "$output"

# What the packages copy from the crate and the packaging directory.
fixture
sed -i '/^description/d' "$work/repo/desktop/crates/agency-desktop/Cargo.toml"
deb_ok
expect "a crate without a description fails" "$status" 1
mentions "it names the field" "has no description" "$output"
fixture
sed -i '/^homepage/d' "$work/repo/desktop/crates/agency-desktop/Cargo.toml"
deb_ok
expect "a crate without a homepage fails" "$status" 1
for file in agency-desktop.desktop agency-desktop.svg agency-desktop-256.png README.md; do
  fixture
  rm "$work/repo/desktop/packaging/$file"
  deb_ok
  expect "no $file fails" "$status" 1
  mentions "it names $file" "$file is missing" "$output"
done
fixture
sed -i 's|^Exec=.*|Exec=/opt/agency/run|' "$work/repo/desktop/packaging/agency-desktop.desktop"
deb_ok
expect "a desktop entry that does not run agency-desktop fails" "$status" 1
fixture
sed -i 's|^Icon=.*|Icon=other|' "$work/repo/desktop/packaging/agency-desktop.desktop"
deb_ok
expect "a desktop entry with another icon fails" "$status" 1
fixture
rm "$work/repo/LICENSE-APACHE"
deb_ok
expect "a missing licence fails" "$status" 1

# The binary.
fixture
if [ -n "$static" ]; then
  deb "$static" "$work/out"
  expect "a binary with no glibc requirement fails" "$status" 1
  mentions "it says so" "has no GLIBC version requirement" "$output"
fi
cp "$work/agency-desktop" "$work/not-executable"
chmod -x "$work/not-executable"
deb "$work/not-executable" "$work/out"
expect "a binary that is not executable fails" "$status" 1
mentions "it says so" "is not an executable file" "$output"
sed -i '/^version/d' "$work/repo/desktop/Cargo.toml"
deb_ok
expect "a workspace with no version fails" "$status" 1
mentions "it says so" "has no [workspace.package] version" "$output"
fixture
deb "$work/script-app" "$work/out"
expect "a binary that is not an x86_64 ELF file fails" "$status" 1
mentions "it says so" "is not an x86_64 Linux executable" "$output"
deb "$work/nothing" "$work/out"
expect "a missing binary fails" "$status" 1
deb "$work/agency-desktop"
expect "too few arguments is a usage error" "$status" 2
deb "$work/agency-desktop" "$work/out" --other
expect "an unknown flag is a usage error" "$status" 2

# The AppImage.
image() { # image [KEY=value...]: runs package-appimage.sh in the fixture with the stand-in tool
  set +e
  output="$(cd "$work/repo" && env APPIMAGETOOL="$fakes/appimagetool" APPIMAGE_RUNTIME="$work/runtime" FAKE_LOG="$work/tool.log" "$@" \
    desktop/release/package-appimage.sh "$work/agency-desktop" "$work/out" 2>&1)"
  status=$?
  set -e
}
echo runtime > "$work/runtime"
fixture
image
expect "an AppImage is made from a complete AppDir" "$status" 0
short="$(in_repo git rev-parse --short=7 HEAD)"
[ -s "$work/out/agency-desktop-0.3.0+git${short}-x86_64.AppImage" ] || fail "the AppImage is not named with the version and the commit: $(ls "$work/out")"
expect "the binary in the AppDir is stripped" "$(cat "$work/tool.log.binary")" stripped
mentions "the AppDir holds the binary" "/usr/bin/agency-desktop" "$(cat "$work/tool.log")"
mentions "the AppDir holds the entry in the places a desktop looks" "/usr/share/applications/agency-desktop.desktop" "$(cat "$work/tool.log")"
fixture
image FAKE_MODE=fail
expect "a tool that fails fails the script" "$status" 1
fixture
image FAKE_MODE=silent
expect "a tool that writes no image fails the script" "$status" 1
mentions "it says so" "wrote no" "$output"
fixture
set +e
output="$(cd "$work/repo" && env -u APPIMAGETOOL APPIMAGE_RUNTIME="$work/runtime" desktop/release/package-appimage.sh "$work/agency-desktop" "$work/out" 2>&1)"
status=$?
set -e
expect "no tool fails" "$status" 1
fixture
image APPIMAGE_RUNTIME="$work/no-such-runtime"
expect "a runtime that is not there fails" "$status" 1
mentions "it says so" "is not a file" "$output"
fixture
image APPIMAGETOOL="$work/no-such-tool"
expect "a tool that is not there fails" "$status" 1
mentions "it says so" "is not an executable file" "$output"
fixture
rm "$work/repo/desktop/packaging/agency-desktop.svg"
image
expect "an AppImage without the icon fails" "$status" 1
fixture
set +e
output="$(cd "$work/repo" && env APPIMAGETOOL="$fakes/appimagetool" APPIMAGE_RUNTIME="$work/runtime" FAKE_LOG="$work/tool.log" \
  desktop/release/package-appimage.sh "$work/agency-desktop" "$work/out" --release 2>&1)"
status=$?
set -e
expect "an AppImage of a release needs the tag too" "$status" 1

# The pinned tools: a file that is not the pinned one is refused and removed.
fetch() { # fetch [VAR=value...]
  rm -rf "$work/tools"
  set +e
  output="$(env PATH="$work/shims:$PATH" FAKE_LOG="$work/curl.log" "$@" "$src/fetch-appimage-tools.sh" "$work/tools" 2>&1)"
  status=$?
  set -e
}
mkdir -p "$work/shims"
cp "$fakes/curl" "$work/shims/curl"
: > "$work/curl.log"
fetch FAKE_BODY="not the tool"
expect "a download that is not the pinned file fails" "$status" 1
mentions "it says so" "is not the file that this script pins" "$output"
[ ! -e "$work/tools/appimagetool" ] || fail "the refused file is left in place"
fetch FAKE_HTTP_ERROR=1
[ "$status" -ne 0 ] || fail "a download that fails does not fail the script"
mentions "the tool is fetched over https, pinned by version" "https://github.com/AppImage/appimagetool/releases/download/1.9.1/" "$(cat "$work/curl.log")"
mentions "the failing HTTP status is an error" "--fail-with-body" "$(cat "$work/curl.log")"
mentions "only https" "--proto =https" "$(cat "$work/curl.log")"
# A sha256sum that reads the whole list it is given, as the real one does, keeps it, and says every file in it matches.
printf '#!/bin/sh\ncat >> "%s"\nexit 0\n' "$work/sha256sum.list" > "$work/shims/sha256sum"
chmod +x "$work/shims/sha256sum"
(set -o pipefail; head -c 1000000 /dev/zero | "$work/shims/sha256sum") || fail "the sha256sum shim leaves its input unread"
rm -f "$work/sha256sum.list"
fetch FAKE_BODY="a tool"
expect "a download that matches its pin is kept" "$status" 0
pins="$(sed -n 's/^tool_sha256=\(.*\)$/\1  appimagetool/p; s/^runtime_sha256=\(.*\)$/\1  runtime-x86_64/p' "$src/fetch-appimage-tools.sh")"
expect "each file is checked against its own pin" "$(cat "$work/sha256sum.list")" "$pins"
[ -x "$work/tools/appimagetool" ] || fail "the tool is not executable"
[ -f "$work/tools/runtime-x86_64" ] || fail "the runtime is not written"
rm "$work/shims/sha256sum"

# The smoke test of an installed or unpacked app, with stand-ins for what a clean container has.
shims="$work/smoke-shims"
mkdir -p "$shims"
printf '#!/bin/sh\necho 0\n' > "$shims/id"
printf '#!/bin/sh\necho "apt-get $*" >> "$FAKE_LOG"\n' > "$shims/apt-get"
printf '#!/bin/sh\necho "dpkg $*" >> "$FAKE_LOG"\n' > "$shims/dpkg"
printf '#!/bin/sh\nshift\nexec "$@"\n' > "$shims/dbus-run-session"
printf '#!/bin/sh\nshift 3\nexec "$@"\n' > "$shims/xvfb-run"
printf '#!/bin/sh\nshift\nexec "$@"\n' > "$shims/timeout"
printf '#!/bin/sh\n[ -z "$FAKE_LDD_FAIL" ] || { echo "ldd: no such file"; exit 1; }\necho "\tlibc.so.6 => /lib/x86_64-linux-gnu/libc.so.6 (0x1)"\n[ -z "$FAKE_LDD_MISSING" ] || echo "\tlibvulkan.so.1 => not found"\n' > "$shims/ldd"
chmod +x "$shims"/*
printf '#!/bin/sh\necho "the image runs: $*" >> "$FAKE_LOG"\ncase " $* " in *" --development-signer "*) exit "${FAKE_SIGNER_STATUS:-2}" ;; *" --capture-ended "*) exit "${FAKE_CAPTURE_STATUS:-2}" ;; esac\nexit "${FAKE_APP_STATUS:-0}"\n' > "$work/the.AppImage"
chmod 644 "$work/the.AppImage" # an artifact's download has lost the executable bit
: > "$work/package.deb"
smoke() { # smoke <args...>; the environment is set by the caller with env
  set +e
  output="$(env -u GITHUB_ACTIONS PATH="$shims:$PATH" FAKE_LOG="$work/smoke.log" "$@" 2>&1)"
  status=$?
  set -e
}
: > "$work/smoke.log"
smoke "$src/smoke-linux.sh" appimage "$work/the.AppImage" "$work/package.deb"
expect "an AppImage that starts passes" "$status" 0

mentions "it is started with --smoke under the runtime's own extraction" "--appimage-extract-and-run --smoke" "$(cat "$work/smoke.log")"
mentions "it is run with the development signer's flag, with the other arguments valid" "the image runs: --appimage-extract-and-run --development-node http://127.0.0.1:4711 --development-account alice --development-signer" "$(cat "$work/smoke.log")"
mentions "it is run with the flag of the capture that shows what ended" "the image runs: --appimage-extract-and-run --capture-ended page closed" "$(cat "$work/smoke.log")"
smoke env FAKE_CAPTURE_STATUS=0 "$src/smoke-linux.sh" appimage "$work/the.AppImage" "$work/package.deb"
expect "an AppImage that takes the capture's flag fails" "$status" 1
mentions "it says the status" "was run with --capture-ended and exited 0, not 2" "$output"
smoke env FAKE_SIGNER_STATUS=0 "$src/smoke-linux.sh" appimage "$work/the.AppImage" "$work/package.deb"
expect "an AppImage that takes the development signer's flag fails" "$status" 1
mentions "it says the status" "was run with --development-signer and exited 0, not 2" "$output"
smoke env FAKE_SIGNER_STATUS=124 "$src/smoke-linux.sh" appimage "$work/the.AppImage" "$work/package.deb"
expect "an AppImage that starts with the development signer's flag fails" "$status" 1
mentions "the libraries come from the package" "apt-get install -y -qq --no-install-recommends $work/package.deb" "$(cat "$work/smoke.log")"
mentions "and the package is removed before the image starts" "dpkg --remove agency-desktop" "$(cat "$work/smoke.log")"
# The package goes in first, and what the test needs comes after the check of its libraries.
case "$(grep -n 'apt-get install' "$work/smoke.log" | sed -n '1p;2p' | tr '\n' ' ')" in
  *"package.deb"*"xvfb"*) ;;
  *) fail "the package is not installed before the test's own packages: $(grep 'apt-get install' "$work/smoke.log")" ;;
esac
# A library the installed binary links to that the package does not bring fails the start, before the test's packages could supply it.
: > "$work/smoke.log"
smoke env FAKE_LDD_MISSING=1 "$src/smoke-linux.sh" appimage "$work/the.AppImage" "$work/package.deb"
expect "a library that is not found fails the start" "$status" 1
mentions "it says which one" "libvulkan.so.1 => not found" "$output"
mentions "it says it is the package's" "does not bring" "$output"
case "$(cat "$work/smoke.log")" in *xvfb*) fail "the test's packages were installed after a library was found missing" ;; esac
smoke env FAKE_LDD_FAIL=1 "$src/smoke-linux.sh" appimage "$work/the.AppImage" "$work/package.deb"
expect "an ldd that cannot read the binary fails the start" "$status" 1
mentions "it says ldd could not" "ldd could not read" "$output"
smoke env FAKE_APP_STATUS=1 "$src/smoke-linux.sh" appimage "$work/the.AppImage" "$work/package.deb"
expect "an AppImage that exits non-zero fails" "$status" 1
printf '#!/bin/sh\nexit 0\n' > "$shims/agency-desktop"
chmod +x "$shims/agency-desktop"
smoke "$src/smoke-linux.sh" appimage "$work/the.AppImage" "$work/package.deb"
expect "an app that is still on PATH after the package is removed fails" "$status" 1
mentions "it says so" "still on PATH" "$output"
rm "$shims/agency-desktop"
smoke "$src/smoke-linux.sh" deb "$work/package.deb"
expect "an installed app that is not at /usr/bin/agency-desktop fails" "$status" 1
mentions "it says so" "is not installed at /usr/bin/agency-desktop" "$output"
mentions "the package is installed with apt" "apt-get install -y -qq --no-install-recommends $work/package.deb" "$(cat "$work/smoke.log")"
# An installed tree: the package's files, and the app on PATH.
mkdir -p "$work/installed/usr/bin" "$work/installed/usr/share/applications"
printf '#!/bin/sh\necho "the app runs: $*" >> "$FAKE_LOG"\ncase " $* " in *" --development-signer "*) exit "${FAKE_SIGNER_STATUS:-2}" ;; *" --capture-ended "*) exit "${FAKE_CAPTURE_STATUS:-2}" ;; esac\nexit "${FAKE_APP_STATUS:-0}"\n' > "$work/installed/usr/bin/agency-desktop"
chmod +x "$work/installed/usr/bin/agency-desktop"
: > "$work/installed/usr/share/applications/agency-desktop.desktop"
: > "$work/smoke.log"
smoke env SMOKE_ROOT="$work/installed" PATH="$work/installed/usr/bin:$shims:$PATH" "$src/smoke-linux.sh" deb "$work/package.deb"
expect "an installed app that starts passes" "$status" 0
mentions "it is started with --smoke" "the app runs: --smoke" "$(cat "$work/smoke.log")"
mentions "it is run with the development signer's flag, with the other arguments valid" "the app runs: --development-node http://127.0.0.1:4711 --development-account alice --development-signer" "$(cat "$work/smoke.log")"
smoke env SMOKE_ROOT="$work/installed" PATH="$work/installed/usr/bin:$shims:$PATH" FAKE_CAPTURE_STATUS=0 "$src/smoke-linux.sh" deb "$work/package.deb"
expect "an installed app that takes the capture's flag fails" "$status" 1
smoke env SMOKE_ROOT="$work/installed" PATH="$work/installed/usr/bin:$shims:$PATH" FAKE_SIGNER_STATUS=0 "$src/smoke-linux.sh" deb "$work/package.deb"
expect "an installed app that takes the development signer's flag fails" "$status" 1
mentions "it says the status" "was run with --development-signer and exited 0, not 2" "$output"
smoke env SMOKE_ROOT="$work/installed" PATH="$work/installed/usr/bin:$shims:$PATH" FAKE_APP_STATUS=3 "$src/smoke-linux.sh" deb "$work/package.deb"
expect "an installed app that exits non-zero fails" "$status" 3
smoke env SMOKE_ROOT="$work/installed" "$src/smoke-linux.sh" deb "$work/package.deb"
expect "an installed app that is not on PATH fails" "$status" 1
mentions "it says so" "is not on PATH" "$output"
rm "$work/installed/usr/share/applications/agency-desktop.desktop"
smoke env SMOKE_ROOT="$work/installed" PATH="$work/installed/usr/bin:$shims:$PATH" "$src/smoke-linux.sh" deb "$work/package.deb"
expect "a package with no desktop entry fails" "$status" 1
mentions "it says so" "the desktop entry is not installed" "$output"
smoke env SMOKE_ROOT="$work/installed" PATH="$work/installed/usr/bin:$shims:$PATH" "$src/smoke-linux.sh" deb "$work/package.deb"
smoke "$src/smoke-linux.sh" deb "$work/no-such.deb"
expect "a package that is not there fails" "$status" 1
mentions "it says so" "is not a file" "$output"
smoke "$src/smoke-linux.sh" appimage "$work/the.AppImage"
expect "an AppImage test without the package is a usage error" "$status" 2
smoke "$src/smoke-linux.sh" other "$work/package.deb"
expect "an unknown way is a usage error" "$status" 2
printf '#!/bin/sh\necho 1000\n' > "$shims/id"
smoke "$src/smoke-linux.sh" appimage "$work/the.AppImage" "$work/package.deb"
expect "it refuses to run as a person, since it installs and removes packages" "$status" 1
printf '#!/bin/sh\necho 0\n' > "$shims/id"
if [ ! -e /.dockerenv ]; then
  set +e
  output="$(env GITHUB_ACTIONS=true PATH="$shims:$PATH" FAKE_LOG="$work/smoke.log" "$src/smoke-linux.sh" appimage "$work/the.AppImage" "$work/package.deb" 2>&1)"
  status=$?
  set -e
  expect "on a runner outside a container it refuses to run" "$status" 1
  mentions "it says so" "belongs in a container" "$output"
fi

if [ "$failures" -gt 0 ]; then
  echo "$failures desktop release test(s) failed" >&2
  exit 1
fi
echo "desktop release scripts: ok"
