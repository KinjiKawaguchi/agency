#!/bin/bash
# Tests scripts/release/glibc-floor.sh against a stand-in for readelf, so that the version the binary needs is known
# exactly: a binary that needs glibc 2.34 passes a promise of 2.34 or newer, and fails a promise of anything older.
#
#   scripts/test/glibc-floor.sh
set -euo pipefail
cd "$(dirname "$0")/../.."

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }

# The stand-in prints the symbol versions that FAKE_GLIBC lists, in the shape of `readelf --version-info --wide`.
mkdir "$work/bin"
cat > "$work/bin/readelf" <<'EOF'
#!/bin/bash
[ -n "${FAKE_READELF_FAILS:-}" ] && { echo "readelf: Error: Not an ELF file" >&2; exit 1; }
for version in ${FAKE_GLIBC:-}; do
  echo "  0x0010:   Name: GLIBC_$version  Flags: none  Version: 3"
done
echo "  0x0020:   Name: GCC_3.0  Flags: none  Version: 4"
EOF
chmod +x "$work/bin/readelf"
binary="$work/agency"
touch "$binary"

# floor <glibc versions the binary refers to> <promise>: the exit status of the script, with its output in $output.
floor() {
  status=0
  output="$(PATH="$work/bin:$PATH" FAKE_GLIBC="$1" "$PWD/scripts/release/glibc-floor.sh" "$binary" "$2" 2>&1)" || status=$?
}
passes() {
  floor "$2" "$3"
  [ "$status" -eq 0 ] || fail "$1: wanted a pass, got $status: $output"
}
refuses() {
  floor "$2" "$3"
  [ "$status" -eq 1 ] || fail "$1: wanted a refusal, got $status: $output"
  case "$output" in *"needs glibc $4"*"$3"*) ;; *) fail "$1: the output does not name both versions: $output" ;; esac
}

passes "the promise is the version the binary needs" "2.30 2.34 2.17" 2.34
passes "the promise is newer than the version the binary needs" "2.30 2.34" 2.35
passes "a promise of a newer major version" "2.34" 3.0
refuses "the binary needs one version more than promised" "2.30 2.35" 2.34 2.35
refuses "the binary needs a version that sorts after the promise by number, not by text" "2.34" 2.4 2.34
refuses "the newest of several is the one that counts" "2.17 2.28 2.40 2.34" 2.39 2.40
refuses "the newest is the newest by number, whatever sorts last as text (2.4 comes after 2.38 as text)" "2.2.5 2.4 2.38" 2.34 2.38

floor "" 2.34
{ [ "$status" -eq 1 ] && case "$output" in *"no GLIBC version requirement"*) true ;; *) false ;; esac; } \
  || fail "a binary with no GLIBC requirement (a static one) was accepted: $output"

status=0; output="$(PATH="$work/bin:$PATH" FAKE_READELF_FAILS=1 "$PWD/scripts/release/glibc-floor.sh" "$binary" 2.34 2>&1)" || status=$?
[ "$status" -ne 0 ] || fail "a file readelf cannot read was accepted: $output"

for arguments in "" "$binary" "$binary not-a-version" "$binary 2.34 extra"; do
  status=0
  # shellcheck disable=SC2086  # the words of $arguments are the arguments
  output="$(PATH="$work/bin:$PATH" "$PWD/scripts/release/glibc-floor.sh" $arguments 2>&1)" || status=$?
  [ "$status" -eq 2 ] || fail "the arguments '$arguments' gave $status, not 2: $output"
done

[ "$failures" -eq 0 ] && echo "glibc-floor: ok"
exit "$failures"
