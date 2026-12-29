#!/usr/bin/env bash
# Tests for the scripts in apple/scripts, with no Apple account, no network, and no Xcode:
#   apple/scripts/test/run.sh
# Needs bash, openssl, perl, and jq.
set -u

HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
SCRIPTS=$(cd "$HERE/.." && pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

FAILURES=0
pass() { printf '  ok    %s\n' "$1"; }
fail() { printf '  FAIL  %s\n' "$1"; FAILURES=$((FAILURES + 1)); }
check() { # description, command...
  local description="$1"
  shift
  if "$@" > /dev/null 2>&1; then pass "$description"; else fail "$description"; fi
}
check_not() {
  local description="$1"
  shift
  if "$@" > /dev/null 2>&1; then fail "$description"; else pass "$description"; fi
}
contains() { grep -Fq -- "$2" <<<"$1"; }

# shellcheck source=../lib/common.sh
. "$SCRIPTS/lib/common.sh"
# shellcheck source=../lib/asc-jwt.sh
. "$SCRIPTS/lib/asc-jwt.sh"

# ---------------------------------------------------------------- JWT

KEY="$WORK/AuthKey.p8"
PUBLIC_KEY="$WORK/public.pem"
openssl ecparam -name prime256v1 -genkey -noout 2> /dev/null | openssl pkcs8 -topk8 -nocrypt -out "$KEY"
openssl pkey -in "$KEY" -pubout -out "$PUBLIC_KEY"

decode_segment() { # a base64url segment
  printf '%s' "$1" | tr '_-' '/+' |
    perl -MMIME::Base64 -e 'local $_ = <STDIN>; $_ .= "=" x ((4 - length($_) % 4) % 4); print decode_base64($_)'
}

signature_matches() { # jwt, public key file
  local header payload signature hex
  IFS=. read -r header payload signature <<< "$1"
  hex=$(printf '%s' "$signature" | tr '_-' '/+' |
    perl -MMIME::Base64 -e 'local $_ = <STDIN>; $_ .= "=" x ((4 - length($_) % 4) % 4); print unpack("H*", decode_base64($_))')
  [ "${#hex}" -eq 128 ] || return 1
  printf 'asn1=SEQUENCE:sig\n[sig]\nr=INTEGER:0x%s\ns=INTEGER:0x%s\n' "${hex:0:64}" "${hex:64:64}" > "$WORK/sig.conf"
  openssl asn1parse -genconf "$WORK/sig.conf" -noout -out "$WORK/sig.der" || return 1
  printf '%s.%s' "$header" "$payload" | openssl dgst -sha256 -verify "$2" -signature "$WORK/sig.der" > /dev/null
}

echo "JWT"
JWT=$(asc_jwt "$KEY" ABCDE12345 11111111-2222-3333-4444-555555555555 1800000000)
IFS=. read -r JWT_HEADER JWT_PAYLOAD _ <<< "$JWT"
HEADER_JSON=$(decode_segment "$JWT_HEADER")
PAYLOAD_JSON=$(decode_segment "$JWT_PAYLOAD")
check "the header names ES256 and the key" \
  jq -e '.alg == "ES256" and .kid == "ABCDE12345" and .typ == "JWT"' <<< "$HEADER_JSON"
check "the payload names the issuer and the API, and lasts ten minutes" \
  jq -e '.iss == "11111111-2222-3333-4444-555555555555" and .aud == "appstoreconnect-v1" and .iat == 1800000000 and .exp == 1800000600' <<< "$PAYLOAD_JSON"
check "the signature verifies with the public key" signature_matches "$JWT" "$PUBLIC_KEY"
check_not "a changed payload does not verify" signature_matches "$JWT_HEADER.$(printf '{"iss":"x"}' | base64url).${JWT##*.}" "$PUBLIC_KEY"
OTHER_KEY="$WORK/other.pem"
openssl ecparam -name prime256v1 -genkey -noout 2> /dev/null | openssl pkey -pubout -out "$OTHER_KEY"
check_not "another key's public half does not verify" signature_matches "$JWT" "$OTHER_KEY"
SIGNATURES_OK=true
for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
  signature_matches "$(asc_jwt "$KEY" ABCDE12345 11111111-2222-3333-4444-555555555555)" "$PUBLIC_KEY" || SIGNATURES_OK=false
done
check "twenty signatures in a row verify" "$SIGNATURES_OK"
check_not "a file that is not a key gives no token" asc_jwt "$WORK/sig.conf" ABCDE12345 11111111-2222-3333-4444-555555555555

der_hex() { # r, s as hex
  printf 'asn1=SEQUENCE:sig\n[sig]\nr=INTEGER:0x%s\ns=INTEGER:0x%s\n' "$1" "$2" > "$WORK/der.conf"
  openssl asn1parse -genconf "$WORK/der.conf" -noout -out "$WORK/der.bin"
  der_signature_to_raw_hex < "$WORK/der.bin"
}
ZEROS=0000000000000000000000000000000000000000000000000000000000000000
HIGH=8000000000000000000000000000000000000000000000000000000000000001
check "a short r is padded to 32 bytes" [ "$(der_hex 01 "$HIGH")" = "${ZEROS%??}01$HIGH" ]
check "an s with the top bit set (33 bytes in DER) is cut to 32" [ "$(der_hex 01 "$HIGH")" = "${ZEROS%??}01$HIGH" ]
check_not "an empty signature is not turned into zeros" der_signature_to_raw_hex < /dev/null
check "a short s is padded to 32 bytes" [ "$(der_hex "$HIGH" 02)" = "$HIGH${ZEROS%??}02" ]

# ---------------------------------------------------------------- fixtures

new_repository() { # name -> prints the repository root
  # The key and the stand-in API's files live beside the repository, not in it.
  local base="$WORK/$1" root="$WORK/$1/repo"
  mkdir -p "$root/apple/scripts" "$base/keys" "$base/fake"
  cp -R "$SCRIPTS/lib" "$root/apple/scripts/lib"
  cp "$SCRIPTS/register-bundle-id.sh" "$SCRIPTS/testflight.sh" "$root/apple/scripts/"
  printf '<?xml version="1.0"?>\n<plist version="1.0">\n<dict>\n    <key>method</key>\n    <string>app-store-connect</string>\n</dict>\n</plist>\n' > "$root/apple/ExportOptions.plist"
  # The entitlements files that xcodegen writes from project.yml.
  mkdir -p "$root/apple/App" "$root/apple/Mac"
  for file in App Mac; do
    # The $(...) in the file is Xcode's build setting syntax, written literally.
    # shellcheck disable=SC2016
    printf '<?xml version="1.0"?>\n<plist version="1.0"><dict>\n<key>aps-environment</key><string>$(APS_ENVIRONMENT)</string>\n<key>com.apple.security.app-sandbox</key><true/>\n<key>keychain-access-groups</key><array><string>$(AppIdentifierPrefix)$(PRODUCT_BUNDLE_IDENTIFIER)</string></array>\n</dict></plist>\n' > "$root/apple/$file/Agency.entitlements"
  done
  mkdir -p "$root/apple/AgencyKit"
  printf '{"pins":["swift-crypto 5.2.0"]}' > "$root/apple/AgencyKit/Package.resolved"
  printf 'name: Agency\nsettings:\n  base:\n    MARKETING_VERSION: "0.1.0"\n' > "$root/apple/project.yml"
  printf '// local values\nDEVELOPMENT_TEAM = ABCDE12345 // my team\nPRODUCT_BUNDLE_IDENTIFIER = com.acme.agency\n' > "$root/apple/Local.xcconfig"
  cp "$KEY" "$base/keys/AuthKey.p8"
  printf '%s' '{"data":[]}' > "$base/fake/bundle_ids.json"
  printf '%s' '{"data":[]}' > "$base/fake/capabilities.json"
  printf '%s' '{"data":[]}' > "$base/fake/bundle_ids_mac.json"
  printf '%s' '{"data":[]}' > "$base/fake/apps.json"
  printf '%s' '{"data":[]}' > "$base/fake/app_store_versions.json"
  : > "$base/fake/log"
  printf '%s' "$root"
}

# run_script ROOT SCRIPT [ENV=value ...] -> output in $OUTPUT, status in $STATUS
# Arguments for the script itself (not environment settings) go in SCRIPT_ARGS before the call; it is emptied after.
SCRIPT_ARGS=()
run_script() {
  local root="$1" script="$2" base
  base=$(dirname "$root")
  shift 2
  OUTPUT=$(env -i HOME="$WORK/home" PATH="$HERE/fakes:$PATH" \
    FAKE_DIR="$base/fake" FAKE_LOG="$base/fake/log" DERIVED_DATA_ROOT="$root/derived" \
    ASC_API_ROOT=https://asc.invalid \
    "$@" "$root/apple/scripts/$script" ${SCRIPT_ARGS[@]+"${SCRIPT_ARGS[@]}"} 2>&1)
  STATUS=$?
  SCRIPT_ARGS=()
}
VALID_ENV=(ASC_KEY_ID=ABCDE12345 ASC_ISSUER_ID=11111111-2222-3333-4444-555555555555)
requests() { grep -c '' "$1/../fake/log"; }

echo "credentials"
ROOT=$(new_repository credentials)
absolute_key_path() { # a relative key path, the directory to resolve it from
  (
    cd "$2" || exit 1
    ASC_KEY_PATH="$1" ASC_KEY_ID=ABCDE12345 ASC_ISSUER_ID=11111111-2222-3333-4444-555555555555
    load_asc_credentials "$ROOT"
    [ "${#PROBLEMS[@]}" -eq 0 ] && printf '%s' "$ASC_KEY_PATH"
  )
}
KEY_DIRECTORY=$(cd "$ROOT/../keys" && pwd -P)
check "a relative key path becomes absolute" [ "$(absolute_key_path AuthKey.p8 "$ROOT/../keys")" = "$KEY_DIRECTORY/AuthKey.p8" ]
# A literal "~/" is the case under test.
# shellcheck disable=SC2088
check "a key path with ~/ is expanded" [ "$(HOME="$KEY_DIRECTORY" absolute_key_path '~/AuthKey.p8' /)" = "$KEY_DIRECTORY/AuthKey.p8" ]

# ---------------------------------------------------------------- register-bundle-id.sh

echo "register-bundle-id.sh: checks before it calls anything"
ROOT=$(new_repository reg-checks)
run_script "$ROOT" register-bundle-id.sh
check "without any key setting it fails" [ "$STATUS" -ne 0 ]
check "it names the three missing settings" contains "$OUTPUT" "ASC_KEY_PATH is not set"
check "it names ASC_KEY_ID" contains "$OUTPUT" "ASC_KEY_ID is not set"
check "it names ASC_ISSUER_ID" contains "$OUTPUT" "ASC_ISSUER_ID is not set"
check "it sent no request" [ "$(requests "$ROOT")" -eq 0 ]

run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$WORK/missing.p8" ASC_KEY_ID=short ASC_ISSUER_ID=nope
check "a missing key file is reported" contains "$OUTPUT" "ASC_KEY_PATH does not name a readable file"
check "a malformed key ID is reported" contains "$OUTPUT" "ASC_KEY_ID is not a 10 character key ID"
check "a malformed issuer ID is reported" contains "$OUTPUT" "ASC_ISSUER_ID is not an issuer ID"

mkdir -p "$ROOT/apple/secrets"
cp "$KEY" "$ROOT/apple/secrets/AuthKey.p8"
run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$ROOT/apple/secrets/AuthKey.p8" "${VALID_ENV[@]}"
check "a key file inside the repository is refused" contains "$OUTPUT" "inside the repository"

rm "$ROOT/apple/Local.xcconfig"
run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}"
check "a missing Local.xcconfig is reported" contains "$OUTPUT" "apple/Local.xcconfig is missing"

printf 'DEVELOPMENT_TEAM = XXXXXXXXXX\nPRODUCT_BUNDLE_IDENTIFIER = com.example.agency\n' > "$ROOT/apple/Local.xcconfig"
run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}"
check "the placeholder team is refused" contains "$OUTPUT" "DEVELOPMENT_TEAM in apple/Local.xcconfig is not set"
check "the placeholder bundle ID is refused" contains "$OUTPUT" "still a placeholder"
check "it sent no request after those problems" [ "$(requests "$ROOT")" -eq 0 ]

echo "register-bundle-id.sh: against a stand-in API"
ROOT=$(new_repository reg-create)
run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}"
LOG=$(cat "$ROOT/../fake/log")
check "it succeeds" [ "$STATUS" -eq 0 ]
check "it registers the bundle ID from Local.xcconfig for iOS" contains "$LOG" '"identifier":"com.acme.agency"'
check "it registers the widget extension's bundle ID, the app's with .widgets" contains "$LOG" '"identifier":"com.acme.agency.widgets"'
check "it names the platform" contains "$LOG" '"platform":"IOS"'
check "it enables Push Notifications on the new bundle ID" contains "$LOG" '"capabilityType":"PUSH_NOTIFICATIONS"'
check "it links the capability to the new bundle ID" contains "$LOG" '"id":"NEW-BUNDLE"'
check "it links a capability to the widget extension's bundle ID" contains "$LOG" '"id":"NEW-WIDGET"'
check "it says what it did" contains "$OUTPUT" "Registered bundle ID com.acme.agency."
check "it says it registered the widget extension" contains "$OUTPUT" "Registered bundle ID com.acme.agency.widgets."
check "it registers the notification service extension's bundle ID, the app's with .notifications" contains "$LOG" '"identifier":"com.acme.agency.notifications"'
check "it links a capability to the notification service extension's bundle ID" contains "$LOG" '"id":"NEW-NOTIFICATIONS"'
check "it says it registered the notification service extension" contains "$OUTPUT" "Registered bundle ID com.acme.agency.notifications."
check "it enables Associated Domains on the new bundle ID" contains "$LOG" '"capabilityType":"ASSOCIATED_DOMAINS"'
check "it enables App Groups" contains "$LOG" '"capabilityType":"APP_GROUPS"'
check "it enables App Groups on the app and on both extensions" [ "$(grep -c '"capabilityType":"APP_GROUPS"' "$ROOT/../fake/log")" -eq 3 ]
check "it makes five capabilities and three bundle IDs" [ "$(grep -c '^POST' "$ROOT/../fake/log")" -eq 8 ]
check "it says it enabled Push Notifications" contains "$OUTPUT" "Enabled Push Notifications."
check "it says it enabled Associated Domains" contains "$OUTPUT" "Enabled Associated Domains."
check "it says the app group is not made by the API" contains "$OUTPUT" "group.com.acme.agency must exist"
AUTH_LINE=$(sed -n '1p' "$ROOT/../fake/log.auth")
BEARER=${AUTH_LINE#*Bearer }
BEARER=${BEARER%\"*}
check "the request carries a token that verifies" signature_matches "$BEARER" "$PUBLIC_KEY"
check "the token is not printed" [ -z "$(printf '%s' "$OUTPUT" | grep -F "$BEARER")" ]
check "the key file is not printed" [ -z "$(printf '%s' "$OUTPUT" | grep -F 'PRIVATE KEY')" ]
check "the token is not on a command line" [ -z "$(grep -F "$BEARER" "$ROOT/../fake/log")" ]

ALL_CAPABILITIES='{"data":[{"attributes":{"capabilityType":"PUSH_NOTIFICATIONS"}},{"attributes":{"capabilityType":"ASSOCIATED_DOMAINS"}},{"attributes":{"capabilityType":"APP_GROUPS"}}]}'
BOTH_BUNDLES='{"data":[{"id":"B1","attributes":{"identifier":"com.acme.agency"}},{"id":"B2","attributes":{"identifier":"com.acme.agency.widgets"}},{"id":"B3","attributes":{"identifier":"com.acme.agency.notifications"}}]}'

ROOT=$(new_repository reg-existing)
printf '%s' "$BOTH_BUNDLES" > "$ROOT/../fake/bundle_ids.json"
printf '%s' "$ALL_CAPABILITIES" > "$ROOT/../fake/capabilities.json"
run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}"
check "everything in place: it succeeds" [ "$STATUS" -eq 0 ]
check "everything in place: it only reads" [ -z "$(grep -E '^(POST|PUT|PATCH|DELETE)' "$ROOT/../fake/log")" ]
check "everything in place: it says so" contains "$OUTPUT" "is already registered"
check "everything in place: it says Push is on" contains "$OUTPUT" "Push Notifications is already enabled."
check "everything in place: it says Associated Domains is on" contains "$OUTPUT" "Associated Domains is already enabled."
check "everything in place: it says App Groups is on" contains "$OUTPUT" "App Groups is already enabled."

ROOT=$(new_repository reg-no-domains)
printf '%s' "$BOTH_BUNDLES" > "$ROOT/../fake/bundle_ids.json"
printf '%s' '{"data":[{"attributes":{"capabilityType":"PUSH_NOTIFICATIONS"}},{"attributes":{"capabilityType":"APP_GROUPS"}}]}' > "$ROOT/../fake/capabilities.json"
run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}"
check "Push and App Groups without Associated Domains: it enables only Associated Domains" [ "$(grep -c '^POST' "$ROOT/../fake/log")" -eq 1 ]
check "Push and App Groups without Associated Domains: it is the missing one" contains "$(cat "$ROOT/../fake/log")" '"capabilityType":"ASSOCIATED_DOMAINS"'

ROOT=$(new_repository reg-no-groups)
printf '%s' "$BOTH_BUNDLES" > "$ROOT/../fake/bundle_ids.json"
printf '%s' '{"data":[{"attributes":{"capabilityType":"PUSH_NOTIFICATIONS"}},{"attributes":{"capabilityType":"ASSOCIATED_DOMAINS"}}]}' > "$ROOT/../fake/capabilities-B1.json"
printf '%s' '{"data":[]}' > "$ROOT/../fake/capabilities-B2.json"
printf '%s' '{"data":[]}' > "$ROOT/../fake/capabilities-B3.json"
run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}"
check "no App Groups anywhere: it enables it on all three" [ "$(grep -c '"capabilityType":"APP_GROUPS"' "$ROOT/../fake/log")" -eq 3 ]
check "no App Groups anywhere: it enables it on the app" contains "$(cat "$ROOT/../fake/log")" '"id":"B1"'
check "no App Groups anywhere: and on the widget extension" contains "$(cat "$ROOT/../fake/log")" '"id":"B2"'
check "no App Groups anywhere: and on the notification service extension" contains "$(cat "$ROOT/../fake/log")" '"id":"B3"'

ROOT=$(new_repository reg-no-push)
printf '%s' "$BOTH_BUNDLES" > "$ROOT/../fake/bundle_ids.json"
printf '%s' '{"data":[{"attributes":{"capabilityType":"ICLOUD"}}]}' > "$ROOT/../fake/capabilities-B1.json"
printf '%s' '{"data":[{"attributes":{"capabilityType":"APP_GROUPS"}}]}' > "$ROOT/../fake/capabilities-B2.json"
printf '%s' '{"data":[{"attributes":{"capabilityType":"APP_GROUPS"}}]}' > "$ROOT/../fake/capabilities-B3.json"
run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}"
check "bundle ID without Push: it enables the app's three capabilities" [ "$(grep -c '^POST' "$ROOT/../fake/log")" -eq 3 ]
check "bundle ID without Push: it uses the existing bundle ID" contains "$(cat "$ROOT/../fake/log")" '"id":"B1"'

ROOT=$(new_repository reg-longer)
printf '%s' '{"data":[{"id":"B9","attributes":{"identifier":"com.acme.agency.widget"}}]}' > "$ROOT/../fake/bundle_ids.json"
run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}"
check "a longer identifier that the filter also returns is not mistaken for ours" contains "$OUTPUT" "Registered bundle ID com.acme.agency."
check "nor is it mistaken for the widget extension's" contains "$OUTPUT" "Registered bundle ID com.acme.agency.widgets."
check "nor for the notification service extension's" contains "$OUTPUT" "Registered bundle ID com.acme.agency.notifications."

ROOT=$(new_repository reg-denied)
printf '403' > "$ROOT/../fake/status"
run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}"
check "an API error stops the script" [ "$STATUS" -ne 0 ]
check "it reports the status" contains "$OUTPUT" "HTTP 403"
check "it reports Apple's reason" contains "$OUTPUT" "This key may not do that."
check "it stopped after the first request" [ "$(requests "$ROOT")" -eq 1 ]

# ---------------------------------------------------------------- testflight.sh

echo "register-bundle-id.sh: the Mac"
APP_RECORD='{"data":[{"id":"APP1","attributes":{"bundleId":"com.acme.agency"}},{"id":"APP2","attributes":{"bundleId":"com.acme.agency.other"}}]}'
ROOT=$(new_repository reg-mac-none)
run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}"
check "no app record: it succeeds" [ "$STATUS" -eq 0 ]
check "no app record: it says so" contains "$OUTPUT" "There is no app record for com.acme.agency"
check "no app record: it asks for macOS bundle IDs" contains "$(cat "$ROOT/../fake/log")" "filter%5Bplatform%5D=MAC_OS"
check "no macOS bundle ID: it says only the iOS one exists and makes none" contains "$OUTPUT" "lists no macOS bundle ID com.acme.agency, only the iOS one"
check "it never makes a second bundle ID for the Mac" [ "$(grep -c '"platform":"MAC_OS"' "$ROOT/../fake/log")" -eq 0 ]

ROOT=$(new_repository reg-mac-listed)
printf '%s' '{"data":[{"id":"M1","attributes":{"identifier":"com.acme.agency"}}]}' > "$ROOT/../fake/bundle_ids_mac.json"
run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}"
check "a macOS bundle ID listed: it says so" contains "$OUTPUT" "lists com.acme.agency as a macOS bundle ID too"
ROOT=$(new_repository reg-mac-other-id)
printf '%s' '{"data":[{"id":"M1","attributes":{"identifier":"com.acme.agency.longer"}}]}' > "$ROOT/../fake/bundle_ids_mac.json"
run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}"
check "a longer macOS identifier is not ours" contains "$OUTPUT" "lists no macOS bundle ID com.acme.agency, only the iOS one"

ROOT=$(new_repository reg-mac-no-platform)
printf '%s' "$APP_RECORD" > "$ROOT/../fake/apps.json"
run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}"
check "an app without macOS: it asks about that app's macOS versions" contains "$(cat "$ROOT/../fake/log")" "/v1/apps/APP1/appStoreVersions?filter%5Bplatform%5D=MAC_OS"
check "an app without macOS: it says it is one-way and how to add it" contains "$OUTPUT" "Adding it cannot be undone"
check "an app without macOS: it names the flag" contains "$OUTPUT" "ADD_MACOS_PLATFORM=1"
check "an app without macOS: it adds nothing by itself" [ -z "$(grep -F '/v1/appStoreVersions' "$ROOT/../fake/log" | grep '^POST')" ]

ROOT=$(new_repository reg-mac-second)
printf '%s' '{"data":[{"id":"APP2","attributes":{"bundleId":"com.acme.agency.other"}},{"id":"APP1","attributes":{"bundleId":"com.acme.agency"}}]}' > "$ROOT/../fake/apps.json"
run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}"
check "the app record is the one with exactly our bundle ID, not the first the filter returns" contains "$(cat "$ROOT/../fake/log")" "/v1/apps/APP1/appStoreVersions"

ROOT=$(new_repository reg-mac-add)
printf '%s' "$APP_RECORD" > "$ROOT/../fake/apps.json"
run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" ADD_MACOS_PLATFORM=1
POST_LINE=$(grep '^POST .*/v1/appStoreVersions' "$ROOT/../fake/log")
check "with the flag it adds the macOS platform" contains "$POST_LINE" '"platform":"MAC_OS"'
check "with the flag it names the app" contains "$POST_LINE" '"id":"APP1"'
check "with the flag the version is the app's own (MARKETING_VERSION), not 1.0" contains "$POST_LINE" '"versionString":"0.1.0"'
check "with the flag it says it added it" contains "$OUTPUT" "Added the macOS platform"
run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" ADD_MACOS_PLATFORM=1 ASC_MACOS_VERSION=2.1
check "a version can be named" contains "$(tail -n 3 "$ROOT/../fake/log" | grep '^POST .*/v1/appStoreVersions')" '"versionString":"2.1"'

ROOT=$(new_repository reg-mac-have)
printf '%s' "$APP_RECORD" > "$ROOT/../fake/apps.json"
printf '%s' '{"data":[{"id":"V1","attributes":{"platform":"MAC_OS"}}]}' > "$ROOT/../fake/app_store_versions.json"
run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" ADD_MACOS_PLATFORM=1
check "an app that has macOS says so" contains "$OUTPUT" "already has a macOS platform"
check "an app that has macOS gets nothing added even with the flag" [ -z "$(grep '^POST .*/v1/appStoreVersions' "$ROOT/../fake/log")" ]

ROOT=$(new_repository reg-mac-forbidden)
printf '%s' "$APP_RECORD" > "$ROOT/../fake/apps.json"
printf '403' > "$ROOT/../fake/status_report"
run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}"
check "a report that may not be read: the script still succeeds" [ "$STATUS" -eq 0 ]
check "a report that may not be read: it says so" contains "$OUTPUT" "could not be read with this key"
check "a report that may not be read: the rest of the script still runs" contains "$OUTPUT" "the app group group.com.acme.agency must exist"
check "a report that may not be read: nothing is added" [ -z "$(grep '^POST .*/v1/appStoreVersions' "$ROOT/../fake/log")" ]
ROOT=$(new_repository reg-mac-forbidden-flag)
printf '%s' "$APP_RECORD" > "$ROOT/../fake/apps.json"
printf '403' > "$ROOT/../fake/status_report"
run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" ADD_MACOS_PLATFORM=1
check "the flag does not add what could not be looked at" [ -z "$(grep '^POST .*/v1/appStoreVersions' "$ROOT/../fake/log")" ]

ROOT=$(new_repository reg-mac-other-platform)
printf '%s' "$APP_RECORD" > "$ROOT/../fake/apps.json"
printf '%s' '{"data":[{"id":"V1","attributes":{"platform":"IOS"}}]}' > "$ROOT/../fake/app_store_versions.json"
run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}"
check "a version of another platform is not a macOS platform" contains "$OUTPUT" "The app record has no macOS platform"

echo "testflight.sh: checks before it builds"
ROOT=$(new_repository tf-checks)
run_script "$ROOT" testflight.sh
check "without key settings it fails" [ "$STATUS" -ne 0 ]
check "it names the missing settings" contains "$OUTPUT" "ASC_KEY_PATH is not set"
check "it ran no tool" [ "$(requests "$ROOT")" -eq 0 ]
rm "$ROOT/apple/Local.xcconfig"
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}"
check "a missing Local.xcconfig stops it" contains "$OUTPUT" "apple/Local.xcconfig is missing"
check "it ran no tool without Local.xcconfig" [ "$(requests "$ROOT")" -eq 0 ]
ROOT=$(new_repository tf-number)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=latest
check "a build number that is not a number is refused" contains "$OUTPUT" "BUILD_NUMBER must be numbers"

echo "testflight.sh: with stand-in tools"
ROOT=$(new_repository tf-run)
mkdir -p "$ROOT/derived/Other-abcdefghijklmnopqrstuvwxyzab" "$ROOT/derived/Agency-short"
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611251830
LOG=$(cat "$ROOT/../fake/log")
check "it succeeds" [ "$STATUS" -eq 0 ]
check "it generates the project first" [ "$(sed -n '1p' "$ROOT/../fake/log")" = "xcodegen generate --quiet" ]
REAL_KEY="$(cd "$ROOT/../keys" && pwd -P)/AuthKey.p8"
ARCHIVE=$(grep 'xcodebuild archive' "$ROOT/../fake/log")
EXPORT=$(grep 'xcodebuild -exportArchive' "$ROOT/../fake/log")
check "it archives the Release configuration for a device" contains "$ARCHIVE" "-configuration Release -destination generic/platform=iOS"
check "it archives the iPhone's scheme" contains "$ARCHIVE" "-scheme Agency "
check "it sets the build number" contains "$ARCHIVE" "CURRENT_PROJECT_VERSION=202611251830"
check "the iPhone archive has no signing settings of its own: it is signed as the project says" [ -z "$(grep -F 'CODE_SIGN' <<<"$ARCHIVE")" ]
check "the archive step has the key flags" contains "$ARCHIVE" "-allowProvisioningUpdates -authenticationKeyPath $REAL_KEY -authenticationKeyID ABCDE12345 -authenticationKeyIssuerID 11111111-2222-3333-4444-555555555555"
check "the export step has the key flags" contains "$EXPORT" "-allowProvisioningUpdates -authenticationKeyPath $REAL_KEY -authenticationKeyID ABCDE12345"
check "it exports with ExportOptions.plist" contains "$EXPORT" "-exportOptionsPlist ExportOptions.plist"
check "the iPhone export options are the committed file as it is: its archive names the team" [ -z "$(grep -F 'teamID' <<<"$(grep 'export options:' "$ROOT/../fake/log")")" ]
check "and the options are what the fake export read" contains "$(grep 'export options:' "$ROOT/../fake/log")" "<string>app-store-connect</string>"
check "the archive uses only the versions of the resolved file" contains "$ARCHIVE" "-onlyUsePackageVersionsFromResolvedFile"
check "the pins of AgencyKit are in the generated project when it archives" contains "$LOG" 'archive pins: {"pins":["swift-crypto 5.2.0"]}'
check "it archives before it exports" [ "$(grep -n 'xcodebuild' "$ROOT/../fake/log" | sed -n '1p' | grep -c archive)" -eq 1 ]
check "it deletes the build folder" [ ! -e "$ROOT/apple/build" ]
check "it deletes this project's DerivedData" [ ! -e "$ROOT/derived/Agency-abcdefghijklmnopqrstuvwxyzab" ]
check "it leaves another project's DerivedData" [ -d "$ROOT/derived/Other-abcdefghijklmnopqrstuvwxyzab" ]
check "it leaves a folder that only looks similar" [ -d "$ROOT/derived/Agency-short" ]
check "it prints no key setting" [ -z "$(printf '%s' "$OUTPUT" | grep -E 'AuthKey|ABCDE12345|11111111-2222')" ]
check "it says the build is uploaded" contains "$OUTPUT" "build 202611251830 (ios) is uploaded"
check "outside a git checkout the build says its source is unknown" contains "$ARCHIVE" "AGENCY_BUILD_COMMIT=unknown AGENCY_BUILD_DESCRIBE=unknown"
UPLOAD_RECORD=$(cat "$ROOT/apple/uploads.log")
check "it records the upload" contains "$UPLOAD_RECORD" "build 202611251830"$'\t'"platform ios"$'\t'"version 0.1.0"$'\t'"commit unknown"$'\t'"unknown"
check "the record is one line" [ "$(printf '%s\n' "$UPLOAD_RECORD" | wc -l | tr -d ' ')" -eq 1 ]

echo "testflight.sh: the debug symbols of a build"
ROOT=$(new_repository tf-symbols)
SYMBOLS="$ROOT/../symbols"
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611251830 AGENCY_SYMBOLS_DIR="$SYMBOLS"
check "it succeeds" [ "$STATUS" -eq 0 ]
check "it keeps each binary's symbols under the build number, and nothing else of the bundles" [ "$(cd "$SYMBOLS" && find . -type f | LC_ALL=C sort | tr '\n' ' ')" = "./202611251830/Agency ./202611251830/AgencyWidgets " ]
check "the archive is deleted all the same" [ ! -e "$ROOT/apple/build" ]
check "the build maps the home folder out of the paths Swift writes" contains "$(cat "$ROOT/../fake/log")" "-file-prefix-map $WORK/home=/build"
check "and out of the paths the C compiler writes" contains "$(cat "$ROOT/../fake/log")" "-ffile-prefix-map=$WORK/home=/build"
ROOT=$(new_repository tf-symbols-failed-export)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" AGENCY_SYMBOLS_DIR="$ROOT/../symbols" FAKE_FAIL=export
check "a build that was not uploaded keeps no symbols" [ ! -e "$ROOT/../symbols" ]
ROOT=$(new_repository tf-symbols-none)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" AGENCY_SYMBOLS_DIR="$ROOT/../symbols" FAKE_ARCHIVE=nosymbols
check "an archive without symbols fails the run that was to keep them" [ "$STATUS" -ne 0 ]
check "it says the build is uploaded and its symbols are not kept" contains "$OUTPUT" "its debug symbols could not be kept"
check "the upload is recorded all the same" [ -s "$ROOT/apple/uploads.log" ]

echo "testflight.sh: without the committed pins"
ROOT=$(new_repository tf-no-pins)
rm "$ROOT/apple/AgencyKit/Package.resolved"
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611251830
check "it fails" [ "$STATUS" -ne 0 ]
check "it says the pinned versions are missing" contains "$OUTPUT" "Package.resolved is missing"
check "it does not archive" [ "$(grep -c 'xcodebuild' "$ROOT/../fake/log")" -eq 0 ]

echo "testflight.sh: when the archive changes the pins"
ROOT=$(new_repository tf-resolved)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611251830 FAKE_PINS=resolve
check "another version in the pins fails the script" [ "$STATUS" -ne 0 ]
check "it says the archive changed the pins" contains "$OUTPUT" "the archive changed the pinned versions"
check "it archives and then sends nothing" [ "$(grep -c 'xcodebuild -exportArchive' "$ROOT/../fake/log")" -eq 0 ]
check "it records no upload" [ ! -s "$ROOT/apple/uploads.log" ]
ROOT=$(new_repository tf-rewritten)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611251830 FAKE_PINS=rewrite
check "the same pins in another layout are no change" [ "$STATUS" -eq 0 ]
check "and the build is sent" [ "$(grep -c 'xcodebuild -exportArchive' "$ROOT/../fake/log")" -eq 1 ]

echo "testflight.sh: the source of a build"
ROOT=$(new_repository tf-source)
printf 'settings:\n  base:\n    MARKETING_VERSION: "0.4.2"\n' > "$ROOT/apple/project.yml"
GIT=(git -C "$ROOT" -c user.name=test -c user.email=test@example.com -c commit.gpgsign=false -c tag.gpgsign=false)
"${GIT[@]}" init -q -b main
"${GIT[@]}" add -A
"${GIT[@]}" commit -q -m "feat: first"
"${GIT[@]}" tag apple-v0.4.2
echo more >> "$ROOT/apple/project.yml"
printf 'settings:\n  base:\n    MARKETING_VERSION: "0.4.2"\n' > "$ROOT/apple/project.yml"
"${GIT[@]}" commit -q --allow-empty -m "fix: second"
"${GIT[@]}" tag v9.9.9
COMMIT=$("${GIT[@]}" rev-parse --short=12 HEAD)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611260900
ARCHIVE=$(grep 'xcodebuild archive' "$ROOT/../fake/log")
check "the build carries the commit it was made from" contains "$ARCHIVE" "AGENCY_BUILD_COMMIT=$COMMIT"
check "and how far it is from the last apple tag (a tag of another artifact is not one)" contains "$ARCHIVE" "AGENCY_BUILD_DESCRIBE=apple-v0.4.2-1-g$COMMIT "
check "it records the commit, the describe, and the version" \
  contains "$(cat "$ROOT/apple/uploads.log")" "build 202611260900"$'\t'"platform ios"$'\t'"version 0.4.2"$'\t'"commit $COMMIT"$'\t'"apple-v0.4.2-1-g$COMMIT"
check "a clean tree gives no warning" [ -z "$(printf '%s' "$OUTPUT" | grep -F 'uncommitted changes')" ]
echo changed >> "$ROOT/apple/project.yml"
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611260901
check "a working tree with changes is built, and says so" contains "$OUTPUT" "uncommitted changes; this build is recorded as apple-v0.4.2-1-g$COMMIT-dirty"
check "and the record says -dirty" contains "$(tail -n 1 "$ROOT/apple/uploads.log")" "apple-v0.4.2-1-g$COMMIT-dirty"
# The version is read from the line as release-please writes it (bare), and from the quoted forms, by both scripts. Each form has a repository of its own,
# and the record is the last line of its uploads.log.
VERSION_FORMS=('0.3.7' '"0.3.7"' "'0.3.7'" '0.3.7 # kept by release-please')
FORM_NUMBER=0
for FORM in "${VERSION_FORMS[@]}"; do
  FORM_NUMBER=$((FORM_NUMBER + 1))
  PROJECT_YML=$(printf 'settings:\n  base:\n    MARKETING_VERSION: %s\n    CURRENT_PROJECT_VERSION: '"'"'1'"'"'\n' "$FORM")
  ROOT=$(new_repository "tf-version-$FORM_NUMBER")
  printf '%s\n' "$PROJECT_YML" > "$ROOT/apple/project.yml"
  run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611300900
  check "an upload is recorded with the version when project.yml has $FORM" \
    contains "$(tail -n 1 "$ROOT/apple/uploads.log")" "platform ios"$'\t'"version 0.3.7"$'\t'"commit"
  ROOT=$(new_repository "reg-version-$FORM_NUMBER")
  printf '%s\n' "$PROJECT_YML" > "$ROOT/apple/project.yml"
  printf '%s' "$APP_RECORD" > "$ROOT/../fake/apps.json"
  run_script "$ROOT" register-bundle-id.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" ADD_MACOS_PLATFORM=1
  check "the macOS version of the app record is the app's own when project.yml has $FORM" \
    contains "$(grep '^POST .*/v1/appStoreVersions' "$ROOT/../fake/log")" '"versionString":"0.3.7"'
done
check "the reader takes the first MARKETING_VERSION and nothing after it" \
  [ "$(printf 'a:\n  MARKETING_VERSION: 1.2.3\n  MARKETING_VERSION: 9.9.9\n' | read_marketing_version /dev/stdin)" = "1.2.3" ]
check "the reader prints nothing for a file without it" [ -z "$(printf 'a: 1\n' | read_marketing_version /dev/stdin)" ]
check "the reader prints nothing for a file that is not there" [ -z "$(read_marketing_version "$WORK/none.yml")" ]
ROOT=$(new_repository tf-failed-upload)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" FAKE_FAIL=export
check "an upload that failed is not recorded" [ ! -e "$ROOT/apple/uploads.log" ]

ROOT=$(new_repository tf-default-number)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}"
check "without BUILD_NUMBER it uses the UTC time, to the minute" \
  grep -Eq 'CURRENT_PROJECT_VERSION=[0-9]{12} ' "$ROOT/../fake/log"

echo "testflight.sh: the signing identity is not in the output"
IDENTITY_LINES=$'Signing Identity:     "Apple Distribution: Alice Example (ABCDE12345)"\n    Signing Certificate: Apple Development: Bob Example (XYZ1234567)\nCodeSign /x/Agency.app (in target) using Mac Developer: Carol Example (Q1)\nCompiling Agency.swift'
FILTERED=$(printf '%s\n' "$IDENTITY_LINES" | hide_signing_identity)
check "a line with a signing identity is said as one fixed line" [ "$(grep -c 'a line that names the signing identity is not shown' <<<"$FILTERED")" -eq 3 ]
check "no name of a holder comes out of the filter" [ -z "$(grep -E 'Alice|Bob|Carol|ABCDE12345|Apple Distribution|Apple Development|Mac Developer' <<<"$FILTERED")" ]
check "the lines that do not name one are kept as they are" contains "$FILTERED" "Compiling Agency.swift"
for marker in "Signing Identity: x" "Signing Certificate: x" "using Apple Distribution: Zed Example (Q1)" "using Apple Development: Zed Example (Q1)" "using Mac Developer: Zed Example (Q1)" \
  "Developer ID Application: Zed Example (Q1)" "Developer ID Installer: Zed Example (Q1)" "iPhone Distribution: Zed Example (Q1)" "iPhone Developer: Zed Example (Q1)" \
  "3rd Party Mac Developer Application: Zed Example (Q1)" "3rd Party Mac Developer Installer: Zed Example (Q1)"; do
  check "a line with only '${marker%%:*}' in it is not passed on" [ "$(printf 'before %s after\n' "$marker" | hide_signing_identity)" = "(a line that names the signing identity is not shown)" ]
done
ROOT=$(new_repository tf-identity)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611251830 FAKE_SAY='Signing Identity: "Apple Distribution: Alice Example (ABCDE12345)"'
check "the script still succeeds" [ "$STATUS" -eq 0 ]
check "the run's output has no name from xcodebuild's signing lines" [ -z "$(grep -E 'Alice|Apple Distribution' <<<"$OUTPUT")" ]
check "and says that a line was not shown" contains "$OUTPUT" "a line that names the signing identity is not shown"
IDENTITY_LINES=('Alice Example (ABCDE12345)' $'before\n\xff Alice Example (ABCDE12345)\nplain line after')
for line in "${IDENTITY_LINES[@]}"; do
  ROOT=$(new_repository tf-identity-team)
  run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611251830 LC_ALL=en_US.UTF-8 FAKE_SAY="$line"
  check "a line with only the team's ID is not passed on, whatever bytes are around it" [ -z "$(grep -F 'Alice' <<<"$OUTPUT")" ]
  check "the line is said as the fixed line" contains "$OUTPUT" "(a line that names the signing identity is not shown)"
  check "and the run goes on: it succeeds" [ "$STATUS" -eq 0 ]
done
check "the lines around a byte that is not UTF-8 are passed on" contains "$OUTPUT" "plain line after"
DEVELOPMENT_TEAM=ABCDE12345
for locale in en_US.UTF-8 C.UTF-8; do
  FILTERED=$(printf 'before\n\xff Alice Example (ABCDE12345)\nplain line after\n' | LC_ALL=$locale hide_signing_identity); FILTER_STATUS=$?
  check "the filter reads bytes in $locale: it does not stop at a byte that is not UTF-8" [ "$FILTER_STATUS" -eq 0 ]
  check "it hides the line after that byte in $locale" [ "$FILTERED" = $'before\n(a line that names the signing identity is not shown)\nplain line after' ]
done
check "the team's ID in a line hides it" [ "$(printf 'x ABCDE12345 y\n' | hide_signing_identity)" = "(a line that names the signing identity is not shown)" ]
check "a line without it or a marker is passed on" [ "$(printf 'Compiling Agency\n' | hide_signing_identity)" = "Compiling Agency" ]
DEVELOPMENT_TEAM=""
ROOT=$(new_repository tf-identity-stderr)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611251830 FAKE_SAY_STDERR='Signing Identity: "Apple Distribution: Alice Example (ABCDE12345)"'
check "a signing line on the error output of the archive or of the export is not shown either" [ -z "$(grep -E 'Alice|Apple Distribution' <<<"$OUTPUT")" ]
ROOT=$(new_repository tf-identity-fail)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611251830 FAKE_FAIL=archive FAKE_SAY='Signing Identity: "Apple Distribution: Alice Example (ABCDE12345)"'
check "a failing archive still fails the script through the filter" [ "$STATUS" -ne 0 ]
check "and says that the archive failed" contains "$OUTPUT" "the archive failed"
check "and its output has no name either" [ -z "$(grep -E 'Alice|Apple Distribution' <<<"$OUTPUT")" ]

echo "testflight.sh: for the Mac"
ROOT=$(new_repository tf-mac)
SCRIPT_ARGS=(--platform macos)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611251830
ARCHIVE=$(grep 'xcodebuild archive' "$ROOT/../fake/log")
check "the Mac build succeeds" [ "$STATUS" -eq 0 ]
check "it archives the Mac scheme for macOS" contains "$ARCHIVE" "-scheme AgencyMac -configuration Release -destination generic/platform=macOS"
check "it sets the build number for the Mac too" contains "$ARCHIVE" "CURRENT_PROJECT_VERSION=202611251830"
check "it exports the Mac archive with the committed options and the team added: an ad hoc signature names none" contains "$(grep 'export options:' "$ROOT/../fake/log" | tr -s ' ')" "<key>teamID</key> <string>ABCDE12345</string> </dict>"
check "the Mac export options keep the App Store method and the upload" contains "$(grep 'export options:' "$ROOT/../fake/log")" "<string>app-store-connect</string>"
check "the Mac export is given the options written into the build folder, not the committed file" contains "$(grep 'xcodebuild -exportArchive' "$ROOT/../fake/log")" "/apple/build/ExportOptions.mac.plist"
check "it says the Mac build is uploaded" contains "$OUTPUT" "build 202611251830 (macos) is uploaded"
check "and records the platform of the build" contains "$(cat "$ROOT/apple/uploads.log")" "build 202611251830"$'\t'"platform macos"$'\t'"version"
check "the Mac archive is not signed for development, but ad hoc, so that no registered Mac is needed" contains "$ARCHIVE" "CODE_SIGN_STYLE=Manual CODE_SIGN_IDENTITY=-"
MAC_EXPORT=$(grep 'xcodebuild -exportArchive' "$ROOT/../fake/log")
check "the Mac archive has no key and no leave to update profiles: Xcode would ask Apple for a development profile" [ -z "$(grep -E -- '-allowProvisioningUpdates|-authentication' <<<"$ARCHIVE")" ]
check "the Mac export has the key flags, which make the distribution profile" contains "$MAC_EXPORT" "-allowProvisioningUpdates -authenticationKeyPath $(cd "$ROOT/../keys" && pwd -P)/AuthKey.p8 -authenticationKeyID ABCDE12345"
for platform in macos ios; do
  for mode in lost off wide none; do
    ROOT=$(new_repository "tf-ent-$platform-$mode")
    SCRIPT_ARGS=(--platform "$platform")
    run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611251830 FAKE_ENTITLEMENTS=$mode
    check "an archive whose entitlements are '$mode' fails the $platform run" [ "$STATUS" -ne 0 ]
    check "and nothing is exported or sent" [ -z "$(grep -F -- '-exportArchive' "$ROOT/../fake/log")" ]
    check "and no value of an entitlement is in the output" [ -z "$(grep -E 'production|com.acme|ABCDE12345' <<<"$OUTPUT")" ]
  done
done
ROOT=$(new_repository tf-ent-lost); SCRIPT_ARGS=(--platform macos)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611251830 FAKE_ENTITLEMENTS=lost
check "a name of the project's that the archive lacks is said, by name" contains "$OUTPUT" "missing: com.apple.security.app-sandbox"
ROOT=$(new_repository tf-ent-off); SCRIPT_ARGS=(--platform macos)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611251830 FAKE_ENTITLEMENTS=off
check "a flag signed with another value is said, by name" contains "$OUTPUT" "another value: com.apple.security.app-sandbox"
ROOT=$(new_repository tf-ent-wide); SCRIPT_ARGS=(--platform macos)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611251830 FAKE_ENTITLEMENTS=wide
check "an entitlement that the project does not have and signing does not add is said, by name" contains "$OUTPUT" "not in the project: com.apple.security.get-task-allow"
# The iPhone archive is signed for development, which adds get-task-allow from the profile, and the App Store export removes it again: it is allowed there and nowhere else.
ROOT=$(new_repository tf-ent-ios-dev); SCRIPT_ARGS=(--platform ios)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611251830 FAKE_ENTITLEMENTS=dev
check "the iPhone archive with get-task-allow from its profile is sent" [ "$STATUS" -eq 0 ]
ROOT=$(new_repository tf-ent-mac-dev); SCRIPT_ARGS=(--platform macos)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611251830 FAKE_ENTITLEMENTS=dev
check "the Mac archive with it fails the run" [ "$STATUS" -ne 0 ]
check "and says which name" contains "$OUTPUT" "not in the project: get-task-allow"
for broken in missing empty nokey; do
  ROOT=$(new_repository "tf-ent-file-$broken"); SCRIPT_ARGS=(--platform macos)
  case "$broken" in
    missing) rm "$ROOT/apple/Mac/Agency.entitlements" ;;
    empty) : > "$ROOT/apple/Mac/Agency.entitlements" ;;
    nokey) printf '<?xml version="1.0"?><plist version="1.0"><dict/></plist>\n' > "$ROOT/apple/Mac/Agency.entitlements" ;;
  esac
  run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611251830
  check "a project entitlements file that is $broken fails the run" [ "$STATUS" -ne 0 ]
  check "and says that it cannot be read or names none" contains "$OUTPUT" "cannot be read or names no entitlement"
done
ROOT=$(new_repository tf-entitlements-ok)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611251830 
check "an archive that holds the entitlements is sent" [ "$STATUS" -eq 0 ]
check "they are read with codesign -d --entitlements - --xml" contains "$(grep '^codesign' "$ROOT/../fake/log")" "codesign -d --entitlements - --xml"
check "and never with -dv, whose output holds the identity" [ -z "$(grep -E 'codesign.* -dv|--verbose|:-' "$ROOT/../fake/log")" ]
ROOT=$(new_repository tf-no-app)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611251830 FAKE_ARCHIVE=empty
check "an archive without an app fails the run" [ "$STATUS" -ne 0 ]
check "and says that it holds no app" contains "$OUTPUT" "the archive holds no app"
ROOT=$(new_repository tf-two-apps)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" BUILD_NUMBER=202611251830 FAKE_ARCHIVE=two
check "an archive with two apps fails the run" [ "$STATUS" -ne 0 ]
check "and says that it holds more than one" contains "$OUTPUT" "the archive holds more than one app"
check "and nothing is exported or sent" [ -z "$(grep -F -- '-exportArchive' "$ROOT/../fake/log")" ]
ROOT=$(new_repository tf-platform)
SCRIPT_ARGS=(--platform tvos)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}"
check "an unknown platform is refused" contains "$OUTPUT" "--platform must be ios or macos"
check "an unknown platform runs no tool" [ "$(requests "$ROOT")" -eq 0 ]
SCRIPT_ARGS=(--platform)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}"
check "a platform without a value is refused" contains "$OUTPUT" "--platform needs ios or macos"
SCRIPT_ARGS=(--bogus)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}"
check "an unknown argument is refused" contains "$OUTPUT" "unknown argument: --bogus"

echo "testflight.sh: when a step fails"
ROOT=$(new_repository tf-archive-fails)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" FAKE_FAIL=archive
check "a failed archive fails the script" [ "$STATUS" -ne 0 ]
check "a failed archive says so" contains "$OUTPUT" "the archive failed"
check "a failed archive is not exported" [ -z "$(grep -F exportArchive "$ROOT/../fake/log")" ]
check "a failed archive still deletes build/" [ ! -e "$ROOT/apple/build" ]
check "a failed archive still deletes DerivedData" [ ! -e "$ROOT/derived/Agency-abcdefghijklmnopqrstuvwxyzab" ]
ROOT=$(new_repository tf-export-fails)
run_script "$ROOT" testflight.sh ASC_KEY_PATH="$ROOT/../keys/AuthKey.p8" "${VALID_ENV[@]}" FAKE_FAIL=export
check "a failed upload fails the script" [ "$STATUS" -ne 0 ]
check "a failed upload says so" contains "$OUTPUT" "the export or the upload failed"
check "a failed upload does not claim success" [ -z "$(printf '%s' "$OUTPUT" | grep -F 'is uploaded')" ]
check "a failed upload still deletes build/" [ ! -e "$ROOT/apple/build" ]

# shellcheck source=package-mtimes-checks.sh
. "$HERE/package-mtimes-checks.sh"
# shellcheck source=fuzz-size-checks.sh
. "$HERE/fuzz-size-checks.sh"

echo
if [ "$FAILURES" -eq 0 ]; then
  echo "All checks passed."
else
  echo "$FAILURES check(s) failed."
  exit 1
fi
