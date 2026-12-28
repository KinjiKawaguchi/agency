#!/bin/bash
# Starts the desktop app from a package, in a system that has nothing but the package, and checks that it opens its
# window, draws the first frame and exits 0 (agency-desktop --smoke, which finishes within 30 seconds). It is run inside
# a clean ubuntu:24.04 container by the workflow, with the package's directory mounted, as root. The app is also run with the two flags of a capture build,
# which the app of a release must refuse (exit 2).
#
#   desktop/release/smoke-linux.sh deb <package.deb>
#   desktop/release/smoke-linux.sh appimage <file.AppImage>
#
# deb: apt installs the package, which pulls its Depends, and then, before the packages that the test itself needs go in (they bring some
# of the same libraries as the app), every library that the installed binary links to is checked to be there (ldd), so that a library missing from
# the list shows as a failure of the package, not of the test; a library the app loads at run time shows only as a start that fails. appimage: the same libraries are put in place by installing the package at <package.deb> given as a third
# argument and removing it again (apt keeps what it installed for it), and then the image is started as it is.
#
#   desktop/release/smoke-linux.sh appimage <file.AppImage> <package.deb>
set -euo pipefail

app=agency-desktop
how="${1:-}" file="${2:-}" deb="${3:-}"
# Where the package puts its files; the tests of this script point it at a directory.
root="${SMOKE_ROOT:-}"
case "$how" in
  deb) [ $# -eq 2 ] ;;
  appimage) [ $# -eq 3 ] ;;
  *) false ;;
esac || { echo "usage: $0 deb <package.deb> | $0 appimage <file.AppImage> <package.deb>" >&2; exit 2; }
[ -f "$file" ] || { echo "$file is not a file" >&2; exit 1; }
[ "$(id -u)" -eq 0 ] || { echo "run this in a throwaway container, as root: it installs and removes packages" >&2; exit 1; }
[ -z "${GITHUB_ACTIONS:-}" ] || [ -f /.dockerenv ] || { echo "on a runner this belongs in a container, not on the runner" >&2; exit 1; }

export DEBIAN_FRONTEND=noninteractive
apt-get update -qq

home="$(mktemp -d)"
trap 'rm -rf "$home"' EXIT
run() { # run <command...>: under a virtual display and a session bus, with nothing of a person's in $HOME
  env HOME="$home" XDG_RUNTIME_DIR="$home" timeout 60 dbus-run-session -- xvfb-run -a -s '-screen 0 1280x800x24' "$@"
}

# The app packaged for release has no development signer (P12 of #2138): the flag that gives a capture build a throwaway key is an unknown argument to it,
# so it prints its usage and exits 2 without starting. The rest of the arguments are valid, so that 2 can only mean the flag: a build that took the flag
# would start the app, which does not exit 2.
refuses_development_signer() { # refuses_development_signer <command...>
  refuses --development-signer "$@" --development-node http://127.0.0.1:4711 --development-account alice --development-signer
}

# Nor has it the start that shows what ended from samples, which is the capture build's too.
refuses_capture_start() { # refuses_capture_start <command...>
  refuses --capture-ended "$@" --capture-ended page closed
}

refuses() { # refuses <flag> <command with its arguments...>: exit 2, which is the usage error
  local flag="$1" status=0 output
  shift
  output="$(timeout 60 "$@" 2>&1)" || status=$?
  [ "$status" -eq 2 ] || {
    echo "the packaged $app was run with $flag and exited $status, not 2:" >&2
    printf '%s\n' "$output" | sed 's/^/  | /' >&2
    exit 1
  }
}

# The package goes in first, with nothing but what it names in its Depends: what the virtual display and the software renderer need (below) are the
# test's, not the package's, and some of their packages bring the same libraries as the app, which would hide a library that Depends lacks.
if [ "$how" = deb ]; then
  apt-get install -y -qq --no-install-recommends "$file" >/dev/null
else
  apt-get install -y -qq --no-install-recommends "$deb" >/dev/null
fi
# Every library the installed binary links to is there: a missing one is the package's, and shows here, before the test's packages could supply it.
linked="$(ldd "$root/usr/bin/$app" 2>&1)" || { echo "ldd could not read the installed $app: $linked" >&2; exit 1; }
missing="$(printf '%s\n' "$linked" | grep 'not found' || true)"
[ -z "$missing" ] || { echo "the installed $app links to libraries that its package does not bring:" >&2; printf '%s\n' "$missing" >&2; exit 1; }
if [ "$how" = appimage ]; then
  dpkg --remove "$app"
  command -v "$app" >/dev/null && { echo "$app is still on PATH after the package was removed" >&2; exit 1; }
fi
apt-get install -y -qq --no-install-recommends xvfb xauth dbus-x11 mesa-vulkan-drivers libvulkan1 fonts-dejavu-core >/dev/null

if [ "$how" = deb ]; then
  [ -x "$root/usr/bin/$app" ] || { echo "$app is not installed at /usr/bin/$app" >&2; exit 1; }
  command -v "$app" >/dev/null || { echo "$app is not on PATH" >&2; exit 1; }
  [ -f "$root/usr/share/applications/$app.desktop" ] || { echo "the desktop entry is not installed" >&2; exit 1; }
  echo "starting the installed $app"
  run "$app" --smoke
  refuses_development_signer "$app"
  refuses_capture_start "$app"
else
  # A download of an artifact has lost the executable bit, and the directory it is in may be read-only.
  image="$home/$(basename "$file")"
  cp "$file" "$image"
  chmod +x "$image"
  echo "starting $file"
  run "$image" --appimage-extract-and-run --smoke
  refuses_development_signer "$image" --appimage-extract-and-run
  refuses_capture_start "$image" --appimage-extract-and-run
fi
echo "$how smoke test passed"
