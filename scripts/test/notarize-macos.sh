#!/bin/bash
# Tests scripts/release/notarize-macos.sh against stand-ins for security, codesign, ditto and xcrun notarytool (scripts/test/notarize-fakes and
# scripts/test/sign-fakes), which run anywhere: what it does with the five secrets, in what order, what it leaves behind, and that none of them is printed.
set -euo pipefail
cd "$(dirname "$0")/.."
cd ..
notarize="${NOTARIZE_SCRIPT:-$PWD/scripts/release/notarize-macos.sh}"
fakes="$PWD/scripts/test/notarize-fakes:$PWD/scripts/test/sign-fakes"

work="$(mktemp -d)"
failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }
expect() { # expect <description> <actual> <expected>
  [ "$2" = "$3" ] || fail "$1: got '$2', wanted '$3'"
}
contains() { # contains <description> <text> <part>
  case "$2" in *"$3"*) ;; *) fail "$1: '$3' is not in: $2" ;; esac
}
lacks() { # lacks <description> <text> <part>
  case "$2" in *"$3"*) fail "$1: '$3' is in: $2" ;; esac
}
trap 'rm -rf "$work"' EXIT

# Values that stand for the secrets, each of which must be found in no output.
p12="cDEyLXNlY3JldC1ib2R5"
password="hunter2-sentinel"
p8="cDgtc2VjcmV0LWJvZHk="
key_id="KEYIDSENTINEL1"
issuer="11111111-aaaa-bbbb-cccc-issuersentinel"
dev_id="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
dev_id_line="  1) $dev_id \"Developer ID Application: Example Team (ABCDE12345)\""

scenario() { # scenario [identity line...]: a fresh state with the keychain holding those identities
  rm -rf "$work/s"; mkdir -p "$work/s/tmp"
  FAKE_STATE="$work/s"; FAKE_IDENTITIES="$work/s/identities"; export FAKE_STATE FAKE_IDENTITIES
  : > "$FAKE_IDENTITIES"
  for line in "$@"; do echo "$line" >> "$FAKE_IDENTITIES"; done
  echo "binary" > "$work/s/agency"
  unset FAKE_SECURITY_FAIL FAKE_NOTARY FAKE_CODESIGN_FAIL FAKE_CODESIGN_NO_RUNTIME GITHUB_STEP_SUMMARY
}
all=(MACOS_CERT_P12_BASE64="$p12" MACOS_CERT_PASSWORD="$password" NOTARY_KEY_P8_BASE64="$p8" NOTARY_KEY_ID="$key_id" NOTARY_ISSUER_ID="$issuer")
run() { # run [VAR=value ...]; sets status and output. The five secrets are in the environment unless a VAR=value of the call names them
  set +e
  output="$(env -i HOME="$HOME" PATH="$fakes:$PATH" TMPDIR="$work/s/tmp" FAKE_STATE="$FAKE_STATE" FAKE_IDENTITIES="$FAKE_IDENTITIES" ${base[@]+"${base[@]}"} "$@" "$notarize" "$work/s/agency" 2>&1)"
  status=$?
  set -e
}
log_of() { cat "$FAKE_STATE/$1" 2> /dev/null || true; }
base=("${all[@]}")

scenario "$dev_id_line"
run
expect "a release with the secrets is signed and notarized" "$status" 0
contains "it says Apple accepted it" "$output" "Apple accepted the binary (submission 11111111-2222-3333-4444-555555555555)"
expect "the keychain is made, filled, opened to codesign, put first in the search list, searched, the list put back, and the keychain deleted" \
  "$(log_of security | tr '\n' ' ')" "list-keychains create-keychain set-keychain-settings unlock-keychain import set-key-partition-list list-keychains find-identity list-keychains delete-keychain "
contains "the identity is the Developer ID one, named in the signing call" "$(log_of codesign)" "--sign $dev_id"
contains "signed with the hardened runtime" "$(log_of codesign)" "--options runtime"
contains "and a secure timestamp, which Apple requires" "$(log_of codesign)" "--options runtime --timestamp "
lacks "not without one" "$(log_of codesign)" "--timestamp=none"
contains "signed from the keychain of this run" "$(log_of codesign)" "--keychain $work/s/tmp/notarize."
contains "a zip of the binary is submitted" "$(log_of notarytool)" "submit notarytool submit"
contains "and waited for" "$(log_of notarytool)" "--wait"
contains "with the key, its id and its issuer" "$(log_of notarytool)" "--key-id $key_id --issuer $issuer"
expect "the search list is put back" "$(log_of search-list | tail -1)" "list-keychains -d user -s /Users/runner/Library/Keychains/login.keychain-db"
expect "the keychain of the run is deleted" "$(log_of deleted | wc -l | tr -d ' ')" 1
expect "nothing is left in the temporary directory" "$(find "$work/s/tmp" -mindepth 1 | wc -l | tr -d ' ')" 0
for secret in "$p12" "$password" "$p8" "$key_id" "$issuer" "$dev_id" "Example Team" "ABCDE12345"; do
  lacks "the output holds no $secret" "$output" "$secret"
done

# On a runner the files are in the runner's temporary directory, which release.yml empties again in a step that runs whatever happened.
scenario "$dev_id_line"
mkdir -p "$work/s/runner-temp"
run RUNNER_TEMP="$work/s/runner-temp"
expect "on a runner it is signed and notarized too" "$status" 0
contains "its keychain is in the runner's temporary directory" "$(log_of codesign)" "--keychain $work/s/runner-temp/notarize."
expect "and not in TMPDIR" "$(find "$work/s/tmp" -mindepth 1 | wc -l | tr -d ' ')" 0
expect "and nothing is left in the runner's temporary directory" "$(find "$work/s/runner-temp" -mindepth 1 | wc -l | tr -d ' ')" 0

scenario "$dev_id_line"
summary="$work/s/summary"
base=("${all[@]}" GITHUB_STEP_SUMMARY="$summary")
run
contains "the summary of the run says it was notarized" "$(cat "$summary")" "signed with the team's Developer ID certificate and notarized"
for secret in "$p12" "$password" "$p8" "$key_id" "$issuer"; do lacks "the summary holds no $secret" "$(cat "$summary")" "$secret"; done
base=("${all[@]}")

scenario "$dev_id_line"
summary="$work/s/summary"
base=(GITHUB_STEP_SUMMARY="$summary")
run
expect "with none of the secrets it is a failure, so that no release goes out unsigned" "$status" 1
contains "that names them all" "$output" "missing: MACOS_CERT_P12_BASE64 MACOS_CERT_PASSWORD NOTARY_KEY_P8_BASE64 NOTARY_KEY_ID NOTARY_ISSUER_ID"
contains "and the summary of the run says it was not signed" "$(cat "$summary")" "was not signed"
expect "nothing is touched" "$(log_of security)$(log_of codesign)$(log_of notarytool)" ""

scenario "$dev_id_line"
base=(MACOS_CERT_P12_BASE64= MACOS_CERT_PASSWORD= NOTARY_KEY_P8_BASE64= NOTARY_KEY_ID= NOTARY_ISSUER_ID=)
run
expect "five empty values, as a caller that does not pass the secrets gives, are a failure" "$status" 1
expect "and nothing is touched" "$(log_of security)$(log_of codesign)$(log_of notarytool)" ""
base=("${all[@]}")

scenario "$dev_id_line"
base=(MACOS_CERT_P12_BASE64="$p12" MACOS_CERT_PASSWORD="$password")
run
expect "with some of the secrets and not all it is a failure" "$status" 1
contains "that names the missing ones" "$output" "missing: NOTARY_KEY_P8_BASE64 NOTARY_KEY_ID NOTARY_ISSUER_ID"
lacks "and not the ones that are set" "$output" "MACOS_CERT_PASSWORD$"
lacks "nor their values" "$output" "$password"
expect "nothing is touched" "$(log_of security)$(log_of codesign)$(log_of notarytool)" ""
base=("${all[@]}")

scenario "$dev_id_line"
base=("${all[@]}" NOTARY_KEY_ID=)
run
expect "an empty secret is a missing one" "$status" 1
contains "and is named" "$output" "missing: NOTARY_KEY_ID"
base=("${all[@]}")

scenario
run
expect "a certificate with no Developer ID Application identity is a failure" "$status" 1
contains "that says so" "$output" "holds no valid \"Developer ID Application\" identity"
expect "nothing was signed" "$(log_of codesign)" ""
expect "the keychain of the run is deleted all the same" "$(log_of deleted | wc -l | tr -d ' ')" 1
expect "and nothing is left" "$(find "$work/s/tmp" -mindepth 1 | wc -l | tr -d ' ')" 0

scenario "  1) $dev_id \"Developer ID Installer: Example Team (ABCDE12345)\""
run
expect "an identity of another kind is not signed with" "$status" 1

scenario "$dev_id_line"
run FAKE_SECURITY_FAIL=import
expect "a certificate that cannot be imported is a failure" "$status" 1
expect "the keychain of the run is deleted" "$(log_of deleted | wc -l | tr -d ' ')" 1
expect "the search list is the one it was" "$(log_of search-list | tail -1)" "list-keychains -d user -s /Users/runner/Library/Keychains/login.keychain-db"
lacks "and the output holds no secret" "$output" "$password"

scenario "$dev_id_line"
run FAKE_CODESIGN_FAIL=sign
expect "a signing that fails is a failure" "$status" 1
expect "nothing is submitted" "$(log_of notarytool)" ""
expect "the keychain is deleted and the search list put back" "$(log_of deleted | wc -l | tr -d ' ')$(log_of search-list | tail -1)" "1list-keychains -d user -s /Users/runner/Library/Keychains/login.keychain-db"
lacks "the identity is not in the output" "$output" "$dev_id"

scenario "$dev_id_line"
run FAKE_CODESIGN_NO_RUNTIME=1
expect "a signature without the hardened runtime is a failure" "$status" 1
expect "and nothing is submitted" "$(log_of notarytool)" ""

scenario "$dev_id_line"
run FAKE_NOTARY=invalid
expect "an answer other than Accepted is a failure" "$status" 1
contains "that names the status" "$output" "status: Invalid"
contains "and Apple's log" "$output" "not signed with a valid Developer ID certificate"
contains "the log was asked for the submission" "$(log_of notarytool)" "log notarytool log"
expect "the keychain of the run is deleted" "$(log_of deleted | wc -l | tr -d ' ')" 1
for secret in "$p12" "$password" "$p8" "$key_id" "$issuer"; do lacks "the output holds no $secret" "$output" "$secret"; done

scenario "$dev_id_line"
run FAKE_NOTARY=fail
expect "a notary service that does not answer is a failure" "$status" 1
contains "that says what it said" "$output" "the service did not answer"
contains "and that there was no status" "$output" "status: none"
expect "no log is asked for without a submission" "$(log_of notarytool | grep -c 'log notarytool log' || true)" 0

# A machine with no codesign makes sign-macos.sh leave the binary unsigned and exit 0; the release must stop there, before the binary is
# submitted, and not go on as if it were signed. The PATH holds the stand-ins and the few tools the scripts use, and no codesign.
scenario "$dev_id_line"
nocs="$work/s/no-codesign"; mkdir -p "$nocs"
for tool in "$PWD"/scripts/test/notarize-fakes/*; do ln -s "$tool" "$nocs/"; done
ln -s "$PWD/scripts/test/sign-fakes/security" "$nocs/security" 2> /dev/null || true
for tool in bash env dirname sed mktemp rm base64 openssl python3 cat grep sleep; do ln -s "$(command -v "$tool")" "$nocs/$tool" 2> /dev/null || true; done
run PATH="$nocs"
expect "with no codesign on the machine the run is a failure" "$status" 1
contains "that says the binary was not signed" "$output" "the binary was not signed"
expect "and nothing is submitted" "$(log_of notarytool)" ""
expect "the keychain of the run is deleted all the same" "$(log_of deleted | wc -l | tr -d ' ')" 1

scenario
set +e; "$notarize" > /dev/null 2>&1; usage_status=$?; set -e
expect "no file given is a usage error" "$usage_status" 2
set +e; env PATH="$fakes:$PATH" "$notarize" "$work/s/missing" > /dev/null 2>&1; missing_status=$?; set -e
expect "a file that is not there is a failure" "$missing_status" 1

[ "$failures" -eq 0 ] && echo "notarize-macos: ok"
exit "$failures"
