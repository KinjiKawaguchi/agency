#!/usr/bin/env bash
# Gives the files of the Swift package the modification times they had when the build kept in a cache was made, so that SwiftPM
# rebuilds what changed since and not everything: a fresh checkout stamps every file with the time of the checkout, and SwiftPM
# takes a file with another time for a changed one, whatever its content.
#
#   package-mtimes.sh write   <package dir> <manifest> <state>   after the build that is saved: lists every file of the package
#   package-mtimes.sh restore <package dir> <manifest> <state>   after the cache is restored: gives back the times that are still true
#
# <state> names what the build was made with (the toolchain and the package files that fix the dependencies). A time is given back to
# a file only when the manifest is whole, is of the same state, and lists the file with the same sha256: every other file keeps
# the time of the checkout and is built again. Whatever is wrong with the manifest, nothing is given back and the build is cold,
# which is what it costs without a cache; the reason is printed.
#
# The manifest covers everything under Sources/ and Tests/ (whatever the extension), Package.swift and Package.resolved: Package.swift
# declares no path outside those folders (the test run.sh runs says so), and a resource of a target is a folder or a file below that target's own
# folder in Sources/, so these are every file SwiftPM reads.
# The files that the tests read while they run (the web's words, testdata, docs/protocol.md) are no input of the build and keep their times.
#
# Needs GNU coreutils or uutils (stat -c, touch -d @seconds.nanoseconds, sha256sum), which the Linux of CI has. Elsewhere it gives nothing back.
# A time is read as the whole seconds of `%Y` and the nine digits of the fraction in `%y`, never from `%.9Y`: uutils prints that one through a
# floating-point number and gives 1700000000.123456700 for a file stamped 1700000000.123456789, so a time kept that way is not the file's own.
set -u
export LC_ALL=C

say() { printf 'package-mtimes: %s\n' "$*"; }
refuse() { say "$*: no time is given back, the build is cold"; exit 0; }

# The files of the package that SwiftPM reads, relative to the package, NUL-separated.
package_files() {
  (
    cd "$1" || exit 1
    [ -d Sources ] && find Sources -type f -print0
    [ -d Tests ] && find Tests -type f -print0
    for name in Package.swift Package.resolved; do
      [ -f "$name" ] && printf '%s\0' "$name"
    done
  )
}

has_gnu_tools() {
  stat -c '%Y %y' / > /dev/null 2>&1 && sha256sum --version > /dev/null 2>&1
}

# The modification time of a file as seconds.nanoseconds (nine digits), exact on every filesystem that keeps nanoseconds.
mtime_of() {
  local both seconds fraction
  both=$(stat -c '%Y %y' -- "$1") || return 1
  seconds=${both%% *}
  fraction=${both#* }
  fraction=${fraction#*.}
  printf '%s.%s' "$seconds" "${fraction%% *}"
}

write_manifest() { # dir manifest state
  local dir=$1 manifest=$2 state=$3 path partial
  [ -d "$dir" ] || { say "no package at $dir"; exit 1; }
  has_gnu_tools || refuse "no GNU stat and sha256sum here"
  partial=$(mktemp "$manifest.XXXXXX") || exit 1
  printf '# state %s\n' "$state" > "$partial"
  while IFS= read -r -d '' path; do
    case "$path" in
      *$'\t'* | *$'\n'*) rm -f "$partial"; say "a file name with a tab or a newline: $path"; exit 1 ;;
    esac
    printf '%s\t%s\t%s\n' "$(sha256sum -- "$dir/$path" | cut -d ' ' -f 1)" "$(mtime_of "$dir/$path")" "$path" >> "$partial"
  done < <(package_files "$dir" | sort -z)
  mv -- "$partial" "$manifest"
  say "wrote $(($(wc -l < "$manifest") - 1)) files to $manifest"
}

# Prints nothing when every line is whole; else the first line that is not.
first_bad_line() {
  tail -n +2 "$1" | awk -F '\t' '
    NF != 3 { print "not three fields: " $0; exit }
    $1 !~ /^[0-9a-f]{64}$/ { print "not a sha256: " $0; exit }
    $2 !~ /^[0-9]+\.[0-9]{9}$/ { print "not a time: " $0; exit }
    $3 == "" || $3 ~ /^\// || $3 ~ /(^|\/)\.\.(\/|$)/ { print "not a path inside the package: " $0; exit }'
}

restore_manifest() { # dir manifest state
  local dir=$1 manifest=$2 state=$3 bad twice hash time path given=0 changed=0 gone=0
  [ -d "$dir" ] || { say "no package at $dir"; exit 1; }
  has_gnu_tools || refuse "no GNU stat and sha256sum here"
  [ -f "$manifest" ] && [ -r "$manifest" ] || refuse "no manifest at $manifest"
  [ "$(head -n 1 "$manifest")" = "# state $state" ] || refuse "the manifest is of another state ($(head -n 1 "$manifest" | cut -c1-80))"
  bad=$(first_bad_line "$manifest")
  [ -z "$bad" ] || refuse "the manifest has a line that is not whole ($(printf '%s' "$bad" | cut -c1-100))"
  twice=$(tail -n +2 "$manifest" | cut -f 3 | sort | uniq -d | sed -n 1p)
  [ -z "$twice" ] || refuse "the manifest lists $twice twice"
  while IFS=$'\t' read -r hash time path; do
    if [ ! -f "$dir/$path" ]; then
      gone=$((gone + 1))
    elif [ "$(sha256sum -- "$dir/$path" | cut -d ' ' -f 1)" = "$hash" ]; then
      touch -d "@$time" -- "$dir/$path"
      given=$((given + 1))
    else
      changed=$((changed + 1))
    fi
  done < <(tail -n +2 "$manifest")
  say "gave back the time of $given files; $changed changed and $gone gone since the build were left as they are"
}

if [ "$#" -ne 4 ]; then
  say "usage: package-mtimes.sh write|restore <package dir> <manifest> <state>"
  exit 2
fi
case "$1" in
  write) write_manifest "$2" "$3" "$4" ;;
  restore) restore_manifest "$2" "$3" "$4" ;;
  *) say "unknown command: $1"; exit 2 ;;
esac
