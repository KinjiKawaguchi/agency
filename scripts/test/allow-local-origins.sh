#!/bin/bash
# Tests scripts/release/allow-local-origins.sh: it sets federation.allowLocalOrigins in each data directory's
# config.json when the source tree has the setting, keeps the rest of the configuration (also other federation keys),
# and leaves the configuration byte for byte as it is when the tree has no such setting or no federation source at all.
#
#   scripts/test/allow-local-origins.sh
#
# SCRIPT names the script to test instead of the real one, so that a mutated copy can be tried.
set -euo pipefail
cd "$(dirname "$0")/../.."
script="${SCRIPT:-$PWD/scripts/release/allow-local-origins.sh}"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }

original='{"url":"http://127.0.0.1:1","federation":{"unboundReadAccounts":["bob"]},"teams":[]}'
# fresh <name> <federation source text, or "-" for no file>: a source tree and two data directories.
fresh() {
  rm -rf "${work:?}/${1:?}"
  mkdir -p "$work/$1/source/crates/agency-core/src" "$work/$1/alice" "$work/$1/bob"
  [ "$2" = "-" ] || printf '%s\n' "$2" >"$work/$1/source/crates/agency-core/src/federation_config.rs"
  for node in alice bob; do printf '%s' "$original" >"$work/$1/$node/config.json"; done
}
run() { "$script" "$work/$1/source" "$work/$1/alice" "$work/$1/bob" >/dev/null; }
field() { python3 -I -c 'import json,sys; print(json.dumps(json.load(open(sys.argv[1]))["federation"], sort_keys=True))' "$1"; }

fresh known "pub allow_local_origins: bool,"
run known
for node in alice bob; do
  [ "$(field "$work/known/$node/config.json")" = '{"allowLocalOrigins": true, "unboundReadAccounts": ["bob"]}' ] \
    || fail "$node: the setting is not set beside the key that was there: $(field "$work/known/$node/config.json")"
  grep -q '"teams": \[\]' "$work/known/$node/config.json" || fail "$node: the rest of the configuration is not kept"
done

fresh without "pub require_read_audience: bool,"
run without
for node in alice bob; do
  [ "$(cat "$work/without/$node/config.json")" = "$original" ] || fail "$node: a source without the setting changed the configuration"
done

fresh nofile "-"
run nofile
for node in alice bob; do
  [ "$(cat "$work/nofile/$node/config.json")" = "$original" ] || fail "$node: a source without the file changed the configuration"
done

fresh nofederation "pub allow_local_origins: bool,"
rm "$work/nofederation/alice/config.json"
if run nofederation 2>/dev/null; then fail "a data directory without a configuration is not an error"; fi

[ "$failures" -eq 0 ] || { echo "$failures failure(s)" >&2; exit 1; }
echo "ok"
