#!/usr/bin/env bash
# Decides whether the Windows installer is signed, and says which of the owner's settings are missing. The values are
# never read into the output: it only asks whether each is set. It prints one line, mode=off or mode=signpath, for
# $GITHUB_OUTPUT.
#
#   DESKTOP_WINDOWS_SIGNING=signpath SIGNPATH_ORGANIZATION_ID=... desktop/release/signing-setup.sh >> "$GITHUB_OUTPUT"
#
# DESKTOP_WINDOWS_SIGNING (a repository variable) has three states: unset or empty, or `off`, leaves the installer
# unsigned (the state until SignPath Foundation has approved the project); `signpath` signs it through SignPath and
# needs the settings below; anything else is a mistake in the variable and fails, so that a typo cannot leave an
# installer unsigned that was meant to be signed. The names are the ones of docs/releasing.md ("The Windows
# installer").
set -euo pipefail

mode="${DESKTOP_WINDOWS_SIGNING:-off}"
case "$mode" in
  off)
    echo "mode=off"
    ;;
  signpath)
    missing=()
    for name in SIGNPATH_API_TOKEN SIGNPATH_ORGANIZATION_ID SIGNPATH_PROJECT_SLUG SIGNPATH_SIGNING_POLICY_SLUG; do
      [[ -n "${!name:-}" ]] || missing+=("$name")
    done
    if [[ "${#missing[@]}" -gt 0 ]]; then
      echo "Windows signing is on (DESKTOP_WINDOWS_SIGNING=signpath) but not set up. Not set: ${missing[*]}" >&2
      echo "The owner sets them in the Environment 'windows-signing' (Settings > Environments); docs/releasing.md lists them." >&2
      exit 1
    fi
    echo "mode=signpath"
    ;;
  *)
    echo "DESKTOP_WINDOWS_SIGNING is set to something that is not a mode: use off (or leave it unset) or signpath" >&2
    exit 1
    ;;
esac
