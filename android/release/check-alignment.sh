#!/usr/bin/env bash
# Fails when a release APK would not load its native libraries on a device with 16 KB pages. The start-up gate does not
# catch this: the app starts without a native call, and a library loads only when it is used.
#
#   check-alignment.sh <release.apk>
#
# Two things must hold: the ZIP stores each library at an offset that is a multiple of 16 KB (zipalign), and each
# library's LOAD segments are aligned to at least 16 KB (0x4000) in the ELF itself (readelf).
set -euo pipefail

[ $# -eq 1 ] && [ -f "$1" ] || { echo "usage: $0 <release.apk>" >&2; exit 2; }
apk="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
sdk="${ANDROID_HOME:?}"
zipalign="${ZIPALIGN:-$sdk/build-tools/36.0.0/zipalign}"
readelf_tool="${READELF:-readelf}"
failures=0

if ! "$zipalign" -c -P 16 -v 4 "$apk" > /dev/null; then
  echo "the ZIP does not store every library at a 16 KB offset (zipalign -c -P 16)" >&2
  failures=$((failures + 1))
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
unzip -q -o "$apk" 'lib/*' -d "$work" || { echo "the APK has no native libraries to check" >&2; exit 1; }
checked=0
while IFS= read -r library; do
  checked=$((checked + 1))
  # The last field of a LOAD line of `readelf -lW` is the alignment, in hex (0x4000).
  smallest=''
  while IFS= read -r alignment; do
    value=$((alignment))
    if [ -z "$smallest" ] || [ "$value" -lt "$smallest" ]; then smallest=$value; fi
  done < <("$readelf_tool" -lW "$library" | awk '$1 == "LOAD" { print $NF }')
  if [ -z "$smallest" ]; then
    echo "${library#"$work"/} has no LOAD segment" >&2
    failures=$((failures + 1))
  elif [ "$smallest" -lt 16384 ]; then
    echo "${library#"$work"/} has a segment aligned to $smallest bytes, less than 16384" >&2
    failures=$((failures + 1))
  fi
done < <(find "$work/lib" -name '*.so' | LC_ALL=C sort)
[ "$checked" -gt 0 ] || { echo "the APK has no .so file under lib/" >&2; exit 1; }
[ "$failures" -eq 0 ] || exit 1
echo "$checked native libraries are aligned to 16 KB."
