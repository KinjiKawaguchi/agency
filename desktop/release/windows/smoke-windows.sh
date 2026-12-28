#!/bin/bash
# Starts the desktop app from its Windows installer, as a person would get it: the installer is run silently for the
# current user, the app is started with --smoke (it opens its window, draws the first frame and exits 0 within 30
# seconds) and with the two flags of a capture build (which a release refuses: exit 2), the installer is run again over the first install (an upgrade in place), and the app is uninstalled. It runs in
# Git Bash on the hosted Windows runner, in a session that has a desktop, and installs under a directory of its own
# (/DIR), so a person's install is not touched. Nothing is signed or checked for a signature here.
#
#   desktop/release/windows/smoke-windows.sh <installer.exe>
#
# SMOKE_SECONDS (60) is how long the app may take to start, and SMOKE_UNINSTALL_SECONDS (60) how long the uninstaller may
# take to remove it; the tests shorten them. SMOKE_START_MENU names the directory that holds the Start menu entries of
# the current user (the tests point it at a directory); it is %APPDATA%\Microsoft\Windows\Start Menu\Programs otherwise.
set -euo pipefail

[ $# -eq 1 ] || { echo "usage: $0 <installer.exe>" >&2; exit 2; }
installer="$1"
[ -f "$installer" ] || { echo "$installer is not a file" >&2; exit 1; }
start_menu="${SMOKE_START_MENU:-${APPDATA:-}/Microsoft/Windows/Start Menu/Programs}"
[ -d "$start_menu" ] || { echo "no Start menu directory at $start_menu" >&2; exit 1; }
shortcut="$start_menu/Agency.lnk"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
install_dir="$work/Agency"
winpath() { if command -v cygpath >/dev/null; then cygpath -w "$1"; else printf '%s\n' "$1"; fi; }
fail() { echo "$*" >&2; exit 1; }

# install <log name>: the installer, silent, for the current user, into $install_dir. Its log is shown when it fails.
install() {
  local status=0
  MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*' timeout 180 "$installer" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER \
    "/DIR=$(winpath "$install_dir")" "/LOG=$(winpath "$work/$1.log")" || status=$?
  if [ "$status" -ne 0 ]; then
    [ ! -f "$work/$1.log" ] || sed 's/^/  | /' "$work/$1.log" >&2
    fail "the installer ($1) exited $status"
  fi
}

installed() { # the files an install leaves, or what is missing
  [ -f "$install_dir/agency-desktop.exe" ] || fail "the install has no agency-desktop.exe in $install_dir"
  [ -f "$install_dir/unins000.exe" ] || fail "the install has no uninstaller (unins000.exe) in $install_dir"
  [ -f "$shortcut" ] || fail "the install has no Start menu entry ($shortcut)"
}

echo "installing $(basename "$installer")"
install install
installed

echo "starting the installed agency-desktop.exe"
status=0
output="$(timeout "${SMOKE_SECONDS:-60}" "$install_dir/agency-desktop.exe" --smoke 2>&1)" || status=$?
[ -z "$output" ] || printf '%s\n' "$output" | sed 's/^/  | /'
[ "$status" -eq 0 ] || fail "agency-desktop.exe --smoke exited $status (124 is the time limit)"

# The app of a release has no development signer (P12 of #2138): the flag is an unknown argument to it, so it prints its usage and exits 2 without
# starting. The other arguments are valid, so that 2 can only mean the flag: a build that took it would start the app, which does not exit 2.
echo "running it with the development signer's flag, which a release refuses"
status=0
output="$(timeout "${SMOKE_SECONDS:-60}" "$install_dir/agency-desktop.exe" --development-node http://127.0.0.1:4711 --development-account alice --development-signer 2>&1)" || status=$?
[ -z "$output" ] || printf '%s\n' "$output" | sed 's/^/  | /'
[ "$status" -eq 2 ] || fail "agency-desktop.exe --development-signer exited $status, not 2 (124 is the time limit)"

# Nor has it the start that shows what ended from samples, which is the capture build's too.
status=0
output="$(timeout "${SMOKE_SECONDS:-60}" "$install_dir/agency-desktop.exe" --capture-ended page closed 2>&1)" || status=$?
[ -z "$output" ] || printf '%s\n' "$output" | sed 's/^/  | /'
[ "$status" -eq 2 ] || fail "agency-desktop.exe --capture-ended exited $status, not 2 (124 is the time limit)"

echo "installing it again over the first install"
install upgrade
installed

echo "uninstalling"
MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*' "$install_dir/unins000.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
# The uninstaller hands over to a copy of itself and returns at once: wait for it to finish its work.
for _ in $(seq 1 "$(( ${SMOKE_UNINSTALL_SECONDS:-60} * 2 ))"); do
  [ ! -e "$install_dir/agency-desktop.exe" ] && [ ! -e "$shortcut" ] && break
  sleep 0.5
done
[ ! -e "$install_dir/agency-desktop.exe" ] || fail "the uninstaller left agency-desktop.exe in $install_dir"
[ ! -e "$shortcut" ] || fail "the uninstaller left the Start menu entry ($shortcut)"
echo "windows smoke test passed"
