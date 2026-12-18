#!/bin/bash
# Signs the macOS node binary of a release with the team's Developer ID certificate and has Apple notarize it, so that a build downloaded with a
# browser opens as it is, without a person removing the quarantine mark first.
#
#   scripts/release/notarize-macos.sh <binary>
#
# The certificate and the notary key come from the secrets of the environment `macos-signing` (release.yml), which the owner reviews each use of:
#   MACOS_CERT_P12_BASE64   the Developer ID Application certificate with its key, a .p12 file as one line of base64
#   MACOS_CERT_PASSWORD     the password of that file
#   NOTARY_KEY_P8_BASE64    the App Store Connect API key for notarization, a .p8 file as one line of base64
#   NOTARY_KEY_ID           that key's id
#   NOTARY_ISSUER_ID        the id of the issuer of the key
#
# With none of the five set the binary stays unsigned and the script says so (exit 0): the secrets are not there until the owner has made them. With
# some of them set and not all, it fails and names the missing ones, since a release that was meant to be signed must not go out unsigned by a slip.
# Otherwise: the certificate goes into a keychain made for this run, which is deleted at the end (the user's search list is put back); the binary is
# signed with scripts/sign-macos.sh (hardened runtime, a secure timestamp), zipped, submitted with notarytool, and waited for. Anything but
# "Accepted" is a failure (exit 1), with Apple's log of the submission. A bare binary cannot be stapled: a Mac that runs a notarized one asks Apple's
# service for the ticket, so the first run of it needs the network.
#
# A secret is never printed: the files made from them are in a directory that only this run can read and is removed at the end, and what is printed
# names the kind of identity and the id of the submission.
set -euo pipefail
cd "$(dirname "$0")/../.."
umask 077

usage() {
  sed -n '2,/^set -euo/p' "$0" | sed '$d' | sed 's/^# \{0,1\}//' >&2
  exit 2
}
[ $# -eq 1 ] || usage
binary="$1"
[ -f "$binary" ] || { echo "notarize: $binary is not a file" >&2; exit 1; }

say() { echo "notarize: $*"; }
summary() { [ -z "${GITHUB_STEP_SUMMARY:-}" ] || echo "$*" >> "$GITHUB_STEP_SUMMARY"; }

names=(MACOS_CERT_P12_BASE64 MACOS_CERT_PASSWORD NOTARY_KEY_P8_BASE64 NOTARY_KEY_ID NOTARY_ISSUER_ID)
missing=()
for name in "${names[@]}"; do
  [ -n "${!name:-}" ] || missing+=("$name")
done
if [ "${#missing[@]}" -eq "${#names[@]}" ]; then
  say "no signing secrets are set, so the binary is not signed or notarized (the owner has not made them yet: docs/releasing.md, \"Signing and notarizing the macOS build\")."
  summary "The macOS build is not signed or notarized: the secrets of the environment macos-signing are not set."
  exit 0
fi
if [ "${#missing[@]}" -gt 0 ]; then
  echo "notarize: some signing secrets are set and not all; missing: ${missing[*]}" >&2
  exit 1
fi

# The files made from the secrets are outside the checkout: in the runner's own temporary directory on a runner, which release.yml empties again in
# a step that runs whatever happened (a cancelled run may not reach this script's cleanup), and in TMPDIR elsewhere.
work="$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/notarize.XXXXXX")"
keychain="$work/signing.keychain-db"
searched=()
while IFS= read -r line; do
  line="${line#"${line%%[![:space:]]*}"}"
  line="${line#\"}"
  line="${line%\"}"
  [ -z "$line" ] || searched+=("$line")
done < <(security list-keychains -d user)
cleanup() {
  [ "${#searched[@]}" -eq 0 ] || security list-keychains -d user -s "${searched[@]}" > /dev/null 2>&1 || true
  security delete-keychain "$keychain" > /dev/null 2>&1 || true
  rm -rf "$work"
}
trap cleanup EXIT

# The keychain's password is made for this run and is not kept anywhere else.
password="$(openssl rand -hex 24)"
printf '%s' "$MACOS_CERT_P12_BASE64" | base64 --decode > "$work/certificate.p12"
security create-keychain -p "$password" "$keychain"
security set-keychain-settings -lut 3600 "$keychain"
security unlock-keychain -p "$password" "$keychain"
security import "$work/certificate.p12" -k "$keychain" -P "$MACOS_CERT_PASSWORD" -T /usr/bin/codesign -f pkcs12 > /dev/null
# codesign may use the key without asking: nobody is there to answer.
security set-key-partition-list -S apple-tool:,apple: -s -k "$password" "$keychain" > /dev/null
security list-keychains -d user -s "$keychain" ${searched[@]+"${searched[@]}"}
rm -f "$work/certificate.p12"

identity="$(security find-identity -v -p codesigning "$keychain" 2> /dev/null | sed -n 's/^[[:space:]]*[0-9][0-9]*) \([0-9A-Fa-f]\{40\}\) "Developer ID Application[:"].*/\1/p' | sed -n 1p)"
[ -n "$identity" ] || { echo "notarize: the certificate holds no valid \"Developer ID Application\" identity" >&2; exit 1; }

signed="$(AGENCY_CODESIGN_IDENTITY="$identity" AGENCY_CODESIGN_KEYCHAIN="$keychain" AGENCY_CODESIGN_TIMESTAMP=apple scripts/sign-macos.sh "$binary" 2>&1)" || {
  printf '%s\n' "${signed//"$identity"/<identity>}" >&2
  exit 1
}
printf '%s\n' "${signed//"$identity"/<identity>}"
case "$signed" in
  *"signed and verified"*) ;;
  *) echo "notarize: the binary was not signed, so Apple would refuse it" >&2; exit 1 ;;
esac

ditto -c -k --keepParent "$binary" "$work/agency.zip"
printf '%s' "$NOTARY_KEY_P8_BASE64" | base64 --decode > "$work/notary-key.p8"
credentials=(--key "$work/notary-key.p8" --key-id "$NOTARY_KEY_ID" --issuer "$NOTARY_ISSUER_ID")

say "submitting the binary to Apple's notary service and waiting for the answer"
status=0
xcrun notarytool submit "$work/agency.zip" "${credentials[@]}" --wait --timeout 30m --output-format json > "$work/result.json" 2> "$work/error.txt" || status=$?
verdict="$(python3 -I -c 'import json,sys
try:
    answer = json.load(open(sys.argv[1]))
except (OSError, ValueError):
    answer = {}
print(answer.get("status", ""), answer.get("id", ""))' "$work/result.json")"
result="${verdict%% *}"
submission="${verdict#* }"
if [ "$status" -ne 0 ] || [ "$result" != Accepted ]; then
  echo "notarize: Apple did not accept the binary (status: ${result:-none}, submission: ${submission:-none})" >&2
  [ ! -s "$work/error.txt" ] || sed 's/^/    /' "$work/error.txt" >&2
  if [ -n "$submission" ]; then
    echo "notarize: Apple's log of the submission:" >&2
    xcrun notarytool log "$submission" "${credentials[@]}" 2>&1 | sed 's/^/    /' >&2 || true
  fi
  summary "The macOS build was not notarized: Apple's answer was ${result:-none} (submission ${submission:-none})."
  exit 1
fi
say "Apple accepted the binary (submission $submission)"
summary "The macOS build is signed with the team's Developer ID certificate and notarized (submission $submission)."
