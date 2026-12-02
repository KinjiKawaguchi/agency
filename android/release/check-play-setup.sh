#!/usr/bin/env bash
# Says which of the owner's settings for the Play publish are missing, by name. The values are never read into the output: it
# only asks whether each is set.
#
#   ANDROID_UPLOAD_KEYSTORE_BASE64=... android/release/check-play-setup.sh
#
# The names are the ones of docs/releasing.md ("Publishing to the internal test track"). The workflow runs this first, so
# a repository that has not been set up fails here, with the list, before anything signs or publishes.
set -euo pipefail

missing=()
for name in \
  ANDROID_UPLOAD_KEYSTORE_BASE64 ANDROID_UPLOAD_KEYSTORE_PASSWORD ANDROID_UPLOAD_KEY_ALIAS ANDROID_UPLOAD_KEY_PASSWORD \
  GCP_WORKLOAD_IDENTITY_PROVIDER GCP_SERVICE_ACCOUNT ANDROID_APPLICATION_ID; do
  [[ -n "${!name:-}" ]] || missing+=("$name")
done
if [[ "${#missing[@]}" -gt 0 ]]; then
  echo "The Play publish is not set up. Not set: ${missing[*]}" >&2
  echo "The owner sets them in the Environment 'play-internal' (Settings > Environments); docs/releasing.md lists them." >&2
  exit 1
fi
echo "The Play publish is set up."
