#!/usr/bin/env bash
# Tests android/release/sign-upload.sh with a real zip and keytool and a fake jarsigner: the build's signature is taken
# off, the upload key's goes on, a failure of any step fails the script, and no password is on a command line or in the output.
#
#   android/release/test/sign.sh
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
script="$here/../sign-upload.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }
expect() { [ "$2" = "$3" ] || fail "$1: got '$2', wanted '$3'"; }
mentions() { case "$3" in *"$2"*) ;; *) fail "$1: the output does not say '$2': $3" ;; esac; }
lacks() { case "$3" in *"$2"*) fail "$1: the output holds '$2': $3" ;; esac; }

# A throwaway key, made here with a password that exists only for this run.
store_pass="s$RANDOM$RANDOM"
key_pass="k$RANDOM$RANDOM"
keytool -genkeypair -keystore "$work/upload.jks" -alias upload -keyalg RSA -keysize 2048 -validity 2 -dname 'CN=test' \
  -storepass "$store_pass" -keypass "$key_pass" > /dev/null 2>&1 || fail "keytool could not make the test keystore"
mkdir -p "$work/bin"
cp "$here/sign-fakes/jarsigner" "$here/sign-fakes/zip" "$work/bin/"

make_aab() {
  rm -rf "$work/aab" "$work/app.aab"
  mkdir -p "$work/aab/META-INF" "$work/aab/base"
  echo m > "$work/aab/base/manifest.pb"
  echo d > "$work/aab/META-INF/DEBUG.SF"
  echo d > "$work/aab/META-INF/DEBUG.RSA"
  echo n > "$work/aab/META-INF/KEEP.txt"
  (cd "$work/aab" && zip -q -r "$work/app.aab" .)
}
run() { # run <mode> [name=value that replaces an environment variable]
  local mode="$1"
  shift
  rm -rf "$work/state"
  mkdir -p "$work/state"
  make_aab
  set +e
  output="$(env PATH="$work/bin:$PATH" FAKE_MODE="$mode" FAKE_STATE="$work/state" UPLOAD_KEYSTORE="$work/upload.jks" \
    UPLOAD_KEYSTORE_PASSWORD="$store_pass" UPLOAD_KEY_ALIAS=upload UPLOAD_KEY_PASSWORD="$key_pass" "$@" "$script" "$work/app.aab" 2>&1)"
  status=$?
  set -e
  entries="$(unzip -Z1 "$work/app.aab" | sort | tr '\n' ' ')"
  calls="$(cat "$work/state/calls" 2> /dev/null || true)"
}

run ok
expect "a healthy signing passes" "$status" 0
expect "the build's signature is off, the upload key's is on, the rest stays" "$entries" "META-INF/ META-INF/KEEP.txt META-INF/UPLOAD.SF base/ base/manifest.pb "
mentions "it prints the certificate's fingerprint" "SHA-256 fingerprint is " "$output"
case "$output" in *"is unknown"*) fail "the fingerprint is read from keytool's output: $output" ;; esac
lacks "no store password in the output" "$store_pass" "$output"
lacks "no key password in the output" "$key_pass" "$output"
lacks "no store password on a command line" "$store_pass" "$calls"
lacks "no key password on a command line" "$key_pass" "$calls"
mentions "jarsigner takes the passwords from the environment" "-storepass:env UPLOAD_KEYSTORE_PASSWORD -keypass:env UPLOAD_KEY_PASSWORD" "$calls"
mentions "jarsigner signs with SHA-256" "-sigalg SHA256withRSA -digestalg SHA-256" "$calls"

for mode in signfail noverify verifyfail zipfail; do
  run "$mode"
  expect "mode $mode fails the signing" "$status" 1
  mentions "mode $mode says so" "SIGNING FAILED" "$output"
  lacks "mode $mode does not print the password" "$key_pass" "$output"
done
run ok UPLOAD_KEY_ALIAS=
expect "a missing alias is refused" "$status" 2
run ok UPLOAD_KEYSTORE="$work/none.jks"
expect "a missing keystore is refused" "$status" 2
# An AAB that carries no signature at all is fine (zip says 12).
rm -rf "$work/state" "$work/aab" "$work/app.aab"
mkdir -p "$work/state" "$work/aab/base"
echo m > "$work/aab/base/manifest.pb"
(cd "$work/aab" && zip -q -r "$work/app.aab" .)
set +e
env PATH="$work/bin:$PATH" FAKE_MODE=ok FAKE_STATE="$work/state" UPLOAD_KEYSTORE="$work/upload.jks" UPLOAD_KEYSTORE_PASSWORD="$store_pass" \
  UPLOAD_KEY_ALIAS=upload UPLOAD_KEY_PASSWORD="$key_pass" "$script" "$work/app.aab" > /dev/null 2>&1
status=$?
set -e
expect "an AAB with no signature on it is signed" "$status" 0
echo "upload signing script: ok"
