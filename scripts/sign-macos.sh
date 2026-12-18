#!/bin/bash
# Signs the node binary on macOS with the team's code-signing certificate, so that the keychain can tell one build of
# it from a different program. The keychain lets the program that made an item read it without asking, and it knows
# that program by its code signature: an unsigned binary is a new program after every build (so the root key asks again
# after each update), and a binary signed with the same certificate and the same identifier is the same one.
#
#   scripts/sign-macos.sh <binary>
#
# The signature has a stable identifier and the hardened runtime, and is checked with `codesign --verify --strict`.
# A build with no identity to sign with stays unsigned and says so; that is no failure. A failure to sign with an
# identity that was found is one (exit 1), and the binary may then be half signed: do not use it.
#
# Environment:
#   AGENCY_CODESIGN_IDENTITY    the identity to sign with: a name or a SHA-1 hash from `security find-identity`, `-` for
#                               an ad-hoc signature (which the keychain does not recognize across builds), or `none`
#                               to leave the binary unsigned. Without it the keychain is searched for a "Developer ID
#                               Application" identity, then an "Apple Development" one. Under CI (the `CI` variable
#                               is set) nothing is searched for: an identity is signed with only when it is named here.
#   AGENCY_CODESIGN_KEYCHAIN    the keychain to search and to sign from (default: the user's search list)
#   AGENCY_CODESIGN_IDENTIFIER  the identifier of the signature (default org.example.agency.node); keep it the same
#                               across builds, since the keychain's trust is for it
#   AGENCY_CODESIGN_TIMESTAMP   `apple` asks Apple's timestamp service for a secure timestamp, which notarization requires and which
#                               needs the network; `none` (the default) signs without one, so that a build on a machine with no
#                               network, or a test, still signs
#   AGENCY_CODESIGN_TIMEOUT     seconds codesign has before it is stopped (default 120): a key that asks the keychain
#                               for permission waits for a person, and a script that waits for one never ends
#
# The identity is named only by its kind in what this prints, and a certificate or key is never exported or printed.
# Notarization is not part of it: scripts/release/notarize-macos.sh signs with this script, with a secure timestamp, and submits the result.
set -euo pipefail

usage() {
  sed -n '2,/^set -euo/p' "$0" | sed '$d' | sed 's/^# \{0,1\}//' >&2
  exit 2
}
[ $# -eq 1 ] || usage
binary="$1"
[ -f "$binary" ] || { echo "sign: $binary is not a file" >&2; exit 1; }

identifier="${AGENCY_CODESIGN_IDENTIFIER:-org.example.agency.node}"
timeout="${AGENCY_CODESIGN_TIMEOUT:-120}"
keychain="${AGENCY_CODESIGN_KEYCHAIN:-}"
timestamp="${AGENCY_CODESIGN_TIMESTAMP:-none}"
case "$timeout" in '' | *[!0-9]*) echo "sign: AGENCY_CODESIGN_TIMEOUT is a whole number of seconds" >&2; exit 2 ;; esac
case "$timestamp" in
  apple) timestamp_flag=--timestamp ;;
  none) timestamp_flag=--timestamp=none ;;
  *) echo "sign: AGENCY_CODESIGN_TIMESTAMP is apple or none" >&2; exit 2 ;;
esac

say() { echo "sign: $*"; }
unsigned() { say "$1 The binary is not signed, so the keychain will ask again whether it may read the root key after each update."; exit 0; }

# The hash of the first identity of a kind that the keychain holds as valid, or nothing.
find_identity() { # find_identity <kind>
  local args=(find-identity -v -p codesigning)
  [ -z "$keychain" ] || args+=("$keychain")
  security "${args[@]}" 2> /dev/null | sed -n "s/^[[:space:]]*[0-9][0-9]*) \([0-9A-Fa-f]\{40\}\) \"$1[:\"].*/\1/p" | sed -n 1p
}

identity="${AGENCY_CODESIGN_IDENTITY:-}" kind=""
if [ "$identity" = none ]; then
  unsigned "Signing is off (AGENCY_CODESIGN_IDENTITY is none)."
fi
command -v codesign > /dev/null || unsigned "codesign is not on this machine."
if [ "$identity" = "-" ]; then
  kind="an ad-hoc signature, which is new with every build"
elif [ -n "$identity" ]; then
  kind="the identity of AGENCY_CODESIGN_IDENTITY"
elif [ -n "${CI:-}" ] && [ "${CI:-}" != false ]; then
  unsigned "Nothing is looked for in a keychain under CI, and AGENCY_CODESIGN_IDENTITY is not set."
else
  command -v security > /dev/null || unsigned "security is not on this machine."
  for candidate in "Developer ID Application" "Apple Development"; do
    identity="$(find_identity "$candidate")"
    if [ -n "$identity" ]; then kind="the $candidate identity of the keychain"; break; fi
  done
  [ -n "$identity" ] || unsigned "There is no \"Developer ID Application\" or \"Apple Development\" identity in the keychain."
fi

args=(--force --sign "$identity" --identifier "$identifier" --options runtime "$timestamp_flag")
[ -z "$keychain" ] || args+=(--keychain "$keychain")
log="$(mktemp)"
trap 'rm -f "$log"' EXIT

say "signing $binary with $kind, as $identifier, with the hardened runtime"
codesign "${args[@]}" "$binary" < /dev/null > "$log" 2>&1 &
pid=$!
waited=0
while kill -0 "$pid" 2> /dev/null; do
  if [ "$waited" -ge "$timeout" ]; then
    kill "$pid" 2> /dev/null || true
    wait "$pid" 2> /dev/null || true
    echo "sign: codesign did not finish within $timeout seconds; the keychain may be asking whether it may use the key (answer on that machine, or give the key's access to codesign)" >&2
    exit 1
  fi
  sleep 1
  waited=$((waited + 1))
done
if ! wait "$pid"; then
  echo "sign: codesign failed:" >&2
  printf '%s\n' "$(< "$log")" | while IFS= read -r line; do printf '    %s\n' "${line//"$identity"/<identity>}"; done >&2
  exit 1
fi

if ! codesign --verify --strict "$binary" > "$log" 2>&1; then
  echo "sign: the signature does not pass codesign --verify --strict:" >&2
  sed 's/^/    /' "$log" >&2
  exit 1
fi
codesign --display --verbose=2 "$binary" > "$log" 2>&1 || true
grep -q "^Identifier=$identifier\$" "$log" || { echo "sign: the signature does not have the identifier $identifier" >&2; exit 1; }
grep -Eq '^CodeDirectory .*flags=0x[0-9a-f]+\([^)]*runtime' "$log" || { echo "sign: the signature does not have the hardened runtime" >&2; exit 1; }
say "signed and verified (strict), with the hardened runtime"
if [ "$identity" = "-" ]; then
  say "an ad-hoc signature is not the same after the next build: the keychain will ask again after each update."
fi
