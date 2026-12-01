#!/usr/bin/env bash
# Tests desktop/release/signing-setup.sh: the three states of DESKTOP_WINDOWS_SIGNING, each missing setting named, and
# no value printed.
set -euo pipefail
cd "$(dirname "$0")/../../.."
script="$PWD/desktop/release/signing-setup.sh"
failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }
expect() { [ "$2" = "$3" ] || fail "$1: got '$2', wanted '$3'"; }
mentions() { case "$3" in *"$2"*) ;; *) fail "$1: the output does not say '$2': $3" ;; esac; }
lacks() { case "$3" in *"$2"*) fail "$1: the output says '$2': $3" ;; esac; }

# run [KEY=value...]: the script with a clean environment.
run() {
  status=0
  output="$(env -i PATH="$PATH" "$@" "$script" 2>&1)" || status=$?
}
full=(SIGNPATH_API_TOKEN=value-of-token SIGNPATH_ORGANIZATION_ID=value-of-org SIGNPATH_PROJECT_SLUG=value-of-project SIGNPATH_SIGNING_POLICY_SLUG=value-of-policy)

run
expect "nothing set: unsigned" "$output" "mode=off"
expect "nothing set passes" "$status" 0
run DESKTOP_WINDOWS_SIGNING=
expect "an empty variable is off" "$output" "mode=off"
run DESKTOP_WINDOWS_SIGNING=off
expect "off is unsigned" "$output" "mode=off"
run DESKTOP_WINDOWS_SIGNING=off "${full[@]}"
expect "off with every setting is still unsigned" "$output" "mode=off"
run DESKTOP_WINDOWS_SIGNING=signpath "${full[@]}"
expect "signpath with every setting signs" "$output" "mode=signpath"
expect "signpath with every setting passes" "$status" 0
lacks "no value is printed" "value-of-" "$output"
for omit in SIGNPATH_API_TOKEN SIGNPATH_ORGANIZATION_ID SIGNPATH_PROJECT_SLUG SIGNPATH_SIGNING_POLICY_SLUG; do
  args=(DESKTOP_WINDOWS_SIGNING=signpath)
  for pair in "${full[@]}"; do [[ "$pair" == "$omit="* ]] || args+=("$pair"); done
  run "${args[@]}"
  expect "signpath without $omit fails" "$status" 1
  mentions "it names $omit" "Not set: $omit"$'\n' "$output"
  lacks "it prints no value" "value-of-" "$output"
  lacks "it does not say it signs" "mode=signpath" "$output"
done
run DESKTOP_WINDOWS_SIGNING=signpath
expect "signpath with nothing set fails" "$status" 1
mentions "it names all four" "Not set: SIGNPATH_API_TOKEN SIGNPATH_ORGANIZATION_ID SIGNPATH_PROJECT_SLUG SIGNPATH_SIGNING_POLICY_SLUG" "$output"
for typo in Signpath signpth on true 1 SignPath; do
  run DESKTOP_WINDOWS_SIGNING="$typo" "${full[@]}"
  expect "'$typo' is not a mode: it fails" "$status" 1
  lacks "'$typo' does not leave the installer unsigned" "mode=off" "$output"
  mentions "'$typo' is explained" "is set to something that is not a mode" "$output"
done

if [ "$failures" -gt 0 ]; then
  echo "$failures signing setup test(s) failed" >&2
  exit 1
fi
echo "desktop signing setup: ok"
