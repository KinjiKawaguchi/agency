#!/bin/bash
# Tests scripts/sign-macos.sh: first against stand-ins for codesign and security (scripts/test/sign-fakes), which run anywhere, and
# then, on a Mac, with the real codesign and a throwaway identity in a keychain of its own that the test deletes.
set -euo pipefail
cd "$(dirname "$0")/../.."
sign="$PWD/scripts/sign-macos.sh"
fakes="$PWD/scripts/test/sign-fakes"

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

dev_id="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
apple_dev="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
dev_id_line="  1) $dev_id \"Developer ID Application: Example Team (ABCDE12345)\""
apple_dev_line="  2) $apple_dev \"Apple Development: someone@example.com (FGHIJ67890)\""

# A fresh scenario with the keychain holding the identity lines given; sets status and output after run.
scenario() {
  rm -rf "$work/s"; mkdir -p "$work/s"
  FAKE_STATE="$work/s"; FAKE_IDENTITIES="$work/s/identities"; export FAKE_STATE FAKE_IDENTITIES
  : > "$FAKE_IDENTITIES"
  for line in "$@"; do echo "$line" >> "$FAKE_IDENTITIES"; done
  echo "binary" > "$work/s/agency"
  unset CI AGENCY_CODESIGN_IDENTITY AGENCY_CODESIGN_KEYCHAIN AGENCY_CODESIGN_IDENTIFIER AGENCY_CODESIGN_TIMEOUT AGENCY_CODESIGN_TIMESTAMP \
    FAKE_CODESIGN_FAIL FAKE_CODESIGN_SLEEP FAKE_CODESIGN_NO_RUNTIME FAKE_CODESIGN_IDENTIFIER
}
run() { # run [VAR=value ...]; sets status and output
  set +e
  output="$(env PATH="$fakes:$PATH" "$@" "$sign" "$work/s/agency" 2>&1)"
  status=$?
  set -e
}
signed_with() { sed -n 's/.*--sign \([^ ]*\) .*/\1/p' "$FAKE_STATE/codesign" 2> /dev/null | sed -n 1p; }
searched() { [ -f "$FAKE_STATE/security" ] && echo yes || echo no; }

scenario
run
expect "no identity is no failure" "$status" 0
contains "it says the keychain will ask again" "$output" "the keychain will ask again"
expect "nothing was signed" "$(signed_with)" ""

scenario "$apple_dev_line" "$dev_id_line"
run
expect "an identity of the keychain signs" "$status" 0
expect "a Developer ID identity is chosen over an Apple Development one" "$(signed_with)" "$dev_id"
contains "it is signed with the stable identifier" "$(cat "$FAKE_STATE/codesign")" "--identifier org.example.agency.node"
contains "with the hardened runtime" "$(cat "$FAKE_STATE/codesign")" "--options runtime"
contains "and checked strictly" "$(cat "$FAKE_STATE/codesign")" "--verify --strict"
contains "the output names the kind" "$output" "Developer ID Application identity"
lacks "the output has no team name" "$output" "Example Team"
lacks "the output has no hash" "$output" "$dev_id"
lacks "the output has no id of the team" "$output" "ABCDE12345"

scenario "$apple_dev_line"
run
expect "an Apple Development identity is used when it is the only one" "$(signed_with)" "$apple_dev"
lacks "the output has no account" "$output" "someone@example.com"

scenario "  1) $dev_id \"Developer ID Installer: Example Team (ABCDE12345)\""
run
expect "an identity of another kind is not used" "$(signed_with)" ""

scenario "$dev_id_line"
run AGENCY_CODESIGN_IDENTITY=none
expect "signing can be turned off" "$status" 0
expect "and then the keychain is not searched" "$(searched)" no
expect "and nothing is signed" "$(signed_with)" ""
contains "and the output says the keychain will ask again" "$output" "the keychain will ask again"

scenario "$dev_id_line"
run CI=true
expect "under CI an identity is not looked for" "$(searched)" no
expect "and nothing is signed" "$(signed_with)" ""
contains "the output says why" "$output" "AGENCY_CODESIGN_IDENTITY is not set"

scenario "$dev_id_line"
run CI=true AGENCY_CODESIGN_IDENTITY="$apple_dev"
expect "under CI a named identity signs" "$(signed_with)" "$apple_dev"
expect "without a search" "$(searched)" no
lacks "and its hash is not printed" "$output" "$apple_dev"

scenario "$dev_id_line"
run CI=false
expect "CI=false is not CI" "$(signed_with)" "$dev_id"

scenario
run AGENCY_CODESIGN_IDENTIFIER=org.example.other.node AGENCY_CODESIGN_IDENTITY=- FAKE_CODESIGN_IDENTIFIER=org.example.other.node
contains "another identifier is used when asked for" "$(cat "$FAKE_STATE/codesign")" "--identifier org.example.other.node"
contains "an ad-hoc signature says it is new with each build" "$output" "the keychain will ask again after each update"

scenario "$dev_id_line"
run AGENCY_CODESIGN_KEYCHAIN=/nonexistent/test.keychain-db
contains "a keychain is searched when named" "$(cat "$FAKE_STATE/security")" "find-identity -v -p codesigning /nonexistent/test.keychain-db"
contains "and signed from" "$(cat "$FAKE_STATE/codesign")" "--keychain /nonexistent/test.keychain-db"

scenario "$dev_id_line"
run FAKE_CODESIGN_FAIL=sign
expect "a signing that fails is a failure" "$status" 1
contains "with codesign's reason" "$output" "no identity found"

scenario "$dev_id_line"
run FAKE_CODESIGN_FAIL=verify
expect "a signature that does not verify is a failure" "$status" 1
contains "that says so" "$output" "--verify --strict"

scenario "$dev_id_line"
run FAKE_CODESIGN_NO_RUNTIME=1
expect "a signature without the hardened runtime is a failure" "$status" 1

scenario "$dev_id_line"
run FAKE_CODESIGN_IDENTIFIER=org.example.somethingelse
expect "a signature with another identifier is a failure" "$status" 1

scenario "$dev_id_line"
run FAKE_CODESIGN_SLEEP=5 AGENCY_CODESIGN_TIMEOUT=1
expect "a codesign that waits for a person is stopped" "$status" 1
contains "and the output says it waited" "$output" "did not finish within 1 seconds"

scenario "$dev_id_line"
run
contains "a build is signed without a timestamp by default" "$(cat "$FAKE_STATE/codesign")" "--timestamp=none"

scenario "$dev_id_line"
run AGENCY_CODESIGN_TIMESTAMP=apple
contains "a secure timestamp is asked for when wanted" "$(cat "$FAKE_STATE/codesign")" "--options runtime --timestamp "
lacks "and then not none" "$(cat "$FAKE_STATE/codesign")" "--timestamp=none"

scenario "$dev_id_line"
run AGENCY_CODESIGN_TIMESTAMP=sometimes
expect "any other timestamp setting is a usage error" "$status" 2
expect "and nothing is signed" "$(signed_with)" ""

scenario
set +e; "$sign" > /dev/null 2>&1; usage_status=$?; set -e
expect "no file given is a usage error" "$usage_status" 2
set +e; "$sign" "$work/s/missing" > /dev/null 2>&1; missing_status=$?; set -e
expect "a file that is not there is a failure" "$missing_status" 1

# The real tools, on a Mac. An ad-hoc signature needs no identity, so it shows what the script asks of codesign: a strict verification, the identifier
# and the hardened runtime (an ad-hoc signature is the hash of one build, so it is the same for no two builds, which the notice about it says).
requirement_of() { codesign -d -r- "$1" 2>&1 | sed -n 's/^#* *designated => //p'; }
if [ "$(uname -s)" = Darwin ]; then
  unset CI AGENCY_CODESIGN_IDENTITY AGENCY_CODESIGN_KEYCHAIN AGENCY_CODESIGN_IDENTIFIER FAKE_STATE FAKE_IDENTITIES
  cp /bin/echo "$work/adhoc-one"; cp /bin/cat "$work/adhoc-two"
  for build in adhoc-one adhoc-two; do
    set +e
    output="$(AGENCY_CODESIGN_IDENTITY=- "$sign" "$work/$build" 2>&1)"
    status=$?
    set -e
    expect "$build gets an ad-hoc signature" "$status" 0
    codesign --verify --strict "$work/$build" || fail "$build does not verify"
    details="$(codesign -d --verbose=2 "$work/$build" 2>&1)"
    contains "$build has the identifier" "$details" "Identifier=org.example.agency.node"
    contains "$build has the hardened runtime" "$details" "(adhoc,runtime)"
  done
  [ "$(requirement_of "$work/adhoc-one")" != "$(requirement_of "$work/adhoc-two")" ] || fail "two ad-hoc builds have the same requirement, so the notice about them is wrong"

  # What the keychain relies on, with the identity the keychain holds (asked for with AGENCY_TEST_SIGN_WITH_KEYCHAIN=1, since it uses the key of the
  # person who runs the test, on copies of system programs, and may ask them to allow it): two different builds signed with it and the same
  # identifier have the same designated requirement, and it is not the hash of either build.
  if [ "${AGENCY_TEST_SIGN_WITH_KEYCHAIN:-}" = 1 ]; then
    cp /bin/echo "$work/build-one"; cp /bin/cat "$work/build-two"
    for build in build-one build-two; do
      set +e
      output="$(AGENCY_CODESIGN_TIMEOUT=60 "$sign" "$work/$build" 2>&1)"
      status=$?
      set -e
      expect "$build is signed with the identity of the keychain" "$status" 0
      contains "$build: the output names the kind" "$output" "identity of the keychain"
      codesign --verify --strict "$work/$build" || fail "$build does not verify"
    done
    requirement_one="$(requirement_of "$work/build-one")"
    expect "two builds have the same designated requirement" "$(requirement_of "$work/build-two")" "$requirement_one"
    lacks "and it is not the hash of a build" "$requirement_one" "cdhash"
    contains "and it names the identifier" "$requirement_one" "org.example.agency.node"
  fi
else
  echo "sign-macos: the real codesign is not tried here (not a Mac)"
fi

[ "$failures" -eq 0 ] && echo "sign-macos: ok"
exit "$failures"
