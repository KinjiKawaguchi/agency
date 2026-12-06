#!/usr/bin/env bash
# Signs an AAB with the upload key, the key whose certificate Play remembers from the first upload. The build signs the
# AAB with the debug key; that signature is taken off, and the upload key's goes on. The keystore's path and passwords
# come from the environment (jarsigner reads them from there), so they are on no command line and in no log.
#
#   UPLOAD_KEYSTORE=<file> UPLOAD_KEYSTORE_PASSWORD=... UPLOAD_KEY_ALIAS=... UPLOAD_KEY_PASSWORD=... android/release/sign-upload.sh <app.aab>
#
# It prints the SHA-256 fingerprint of the certificate that signed the AAB (a public value), for the owner to compare with
# the upload certificate in Play Console.
set -euo pipefail

[ $# -eq 1 ] || { echo "usage: $0 <app.aab>" >&2; exit 2; }
aab="$1"
[ -f "$aab" ] || { echo "no AAB at $aab" >&2; exit 2; }
for name in UPLOAD_KEYSTORE UPLOAD_KEYSTORE_PASSWORD UPLOAD_KEY_ALIAS UPLOAD_KEY_PASSWORD; do
  [[ -n "${!name:-}" ]] || { echo "$name is not set" >&2; exit 2; }
done
[ -f "$UPLOAD_KEYSTORE" ] || { echo "no keystore at $UPLOAD_KEYSTORE" >&2; exit 2; }

fail() {
  echo "SIGNING FAILED: $*" >&2
  exit 1
}

# 12 is zip's "nothing to do": an AAB with no signature on it is fine.
status=0
zip -q -d "$aab" 'META-INF/*.SF' 'META-INF/*.RSA' 'META-INF/*.DSA' 'META-INF/*.EC' > /dev/null || status=$?
[[ "$status" == 0 || "$status" == 12 ]] || fail "the build's signature could not be taken off (zip exit $status)"

jarsigner -sigalg SHA256withRSA -digestalg SHA-256 -keystore "$UPLOAD_KEYSTORE" \
  -storepass:env UPLOAD_KEYSTORE_PASSWORD -keypass:env UPLOAD_KEY_PASSWORD "$aab" "$UPLOAD_KEY_ALIAS" > /dev/null \
  || fail "jarsigner could not sign with the alias in the keystore"
verified="$(jarsigner -verify -certs "$aab" 2>&1)" || fail "the signed AAB does not verify"
case "$verified" in
  *"jar verified"*) ;;
  *) fail "the signed AAB does not verify" ;;
esac

fingerprint="$(keytool -list -keystore "$UPLOAD_KEYSTORE" -storepass:env UPLOAD_KEYSTORE_PASSWORD -alias "$UPLOAD_KEY_ALIAS" 2>&1 \
  | sed -n 's/.*SHA-\?256[^:]*: *//p; s/.*fingerprint (SHA-256): *//p' | sed -n 1p)" || true
echo "Signed with the upload key; its certificate's SHA-256 fingerprint is ${fingerprint:-unknown}."
