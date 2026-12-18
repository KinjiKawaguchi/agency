# shellcheck shell=bash
# The checks of package-mtimes.sh. Sourced by run.sh, which gives check, check_not, contains, pass, fail, WORK, SCRIPTS and HERE.
# Needs GNU stat, as the script does; on another system the checks are skipped and say so.

echo "package-mtimes.sh: the saved times of a package"
MTIMES="$SCRIPTS/package-mtimes.sh"
KIT="$SCRIPTS/../AgencyKit"

if ! stat -c '%Y %y' / > /dev/null 2>&1; then
  echo "  skip  no GNU stat here: these checks run on Linux"
else
  SAVED=1700000000.123456789
  FRESH=1800000000.987654321
  # Seconds and the nine digits of `%y`: `%.9Y` is a floating-point number in uutils and loses the last digits.
  mtime() { local both; both=$(stat -c '%Y %y' -- "$1") || return 1; printf '%s.%s' "${both%% *}" "$(printf '%s' "${both#* }" | sed -E 's/^[^.]*\.([0-9]{9}).*/\1/')"; }

  # A small package with a source, a test, a file that is neither, and the two files that fix the build.
  new_package() { # name -> the directory
    local dir="$WORK/mtimes/$1"
    mkdir -p "$dir/Sources/A" "$dir/Tests/ATests"
    printf 'let a = 1\n' > "$dir/Sources/A/a.swift"
    printf '{"a": 1}\n' > "$dir/Sources/A/data.json"
    printf 'let t = 1\n' > "$dir/Tests/ATests/t.swift"
    printf '// package\n' > "$dir/Package.swift"
    printf '{}\n' > "$dir/Package.resolved"
    find "$dir" -type f -exec touch -d "@$SAVED" {} +
    printf '%s' "$dir"
  }
  # The files as a new checkout leaves them: every one stamped with the time of the checkout.
  stamp_all_fresh() { find "$1" -type f -exec touch -d "@$FRESH" {} +; }
  run_mtimes() { OUTPUT=$(bash "$MTIMES" "$@" 2>&1); STATUS=$?; }
  all_kept_fresh() { # dir: no file has a saved time
    local file
    while IFS= read -r file; do
      [ "$(mtime "$file")" = "$FRESH" ] || return 1
    done < <(find "$1" -type f -not -name '*.tsv')
  }

  PKG=$(new_package whole)
  run_mtimes write "$PKG" "$WORK/mtimes/whole.tsv" "swift-1"
  check "a manifest is written" [ "$STATUS" -eq 0 ]
  check "the manifest names its state in the first line" [ "$(head -n 1 "$WORK/mtimes/whole.tsv")" = "# state swift-1" ]
  check "the manifest lists each file once with its sha256, its time to the nanosecond and its path" \
    [ "$(cut -f 3 "$WORK/mtimes/whole.tsv" | tail -n +2 | sort | tr '\n' ' ')" = "Package.resolved Package.swift Sources/A/a.swift Sources/A/data.json Tests/ATests/t.swift " ]
  check "a file that is no Swift file is listed too" grep -q $'\tSources/A/data.json$' "$WORK/mtimes/whole.tsv"
  check "the time is kept to the nanosecond" grep -q "$SAVED" "$WORK/mtimes/whole.tsv"

  stamp_all_fresh "$PKG"
  printf 'let a = 2\n' > "$PKG/Sources/A/a.swift"
  touch -d "@$FRESH" "$PKG/Sources/A/a.swift"
  printf 'let n = 1\n' > "$PKG/Sources/A/new.swift"
  touch -d "@$FRESH" "$PKG/Sources/A/new.swift"
  run_mtimes restore "$PKG" "$WORK/mtimes/whole.tsv" "swift-1"
  check "a restore succeeds and says how many files it gave a time back to" contains "$OUTPUT" "gave back the time of 4 files; 1 changed and 0 gone"
  check "a file that did not change gets its saved time back" [ "$(mtime "$PKG/Tests/ATests/t.swift")" = "$SAVED" ]
  check "a file that is no Swift file gets it back too" [ "$(mtime "$PKG/Sources/A/data.json")" = "$SAVED" ]
  check "Package.swift gets it back" [ "$(mtime "$PKG/Package.swift")" = "$SAVED" ]
  check "Package.resolved gets it back" [ "$(mtime "$PKG/Package.resolved")" = "$SAVED" ]
  check "a file that was edited keeps its new time, and so is built again" [ "$(mtime "$PKG/Sources/A/a.swift")" = "$FRESH" ]
  check "a file that is not in the manifest keeps its new time" [ "$(mtime "$PKG/Sources/A/new.swift")" = "$FRESH" ]
  restore_after_a_file_is_gone() { rm -- "$PKG/Tests/ATests/t.swift" && bash "$MTIMES" restore "$PKG" "$WORK/mtimes/whole.tsv" swift-1; }
  check "a file that is gone since the build is no error" restore_after_a_file_is_gone

  # Whatever is wrong with the manifest, no file is given a saved time.
  refuse_case() { # description, message, state, how to spoil the manifest
    local dir manifest
    dir=$(new_package "case-$RANDOM")
    manifest="$dir.tsv"
    bash "$MTIMES" write "$dir" "$manifest" "swift-1" > /dev/null
    stamp_all_fresh "$dir"
    "$4" "$manifest"
    run_mtimes restore "$dir" "$manifest" "$3"
    check "$1: it says so" contains "$OUTPUT" "$2"
    check "$1: no file is given a saved time" all_kept_fresh "$dir"
    check "$1: it is no failure of the job, the build is cold" [ "$STATUS" -eq 0 ]
  }
  spoil_nothing() { :; }
  spoil_remove() { rm -f -- "$1"; }
  spoil_directory() { rm -f -- "$1"; mkdir -- "$1"; }
  spoil_twice() { local line; line=$(sed -n '2p' "$1"); printf '%s\n' "$line" >> "$1"; }
  spoil_garbage() { printf 'garbage\n' >> "$1"; }
  spoil_hash() { printf 'abc\t%s\tSources/A/extra.swift\n' "$SAVED" >> "$1"; }
  spoil_time() { printf '%064d\t17\tSources/A/extra.swift\n' 0 >> "$1"; }
  spoil_outside() { printf '%064d\t%s\t../../elsewhere.swift\n' 0 "$SAVED" >> "$1"; }
  spoil_absolute() { printf '%064d\t%s\t/etc/hosts\n' 0 "$SAVED" >> "$1"; }
  spoil_header() { sed -i '1s/.*/# state swift-9/' "$1"; }
  refuse_case "a manifest that is not there" "no manifest" swift-1 spoil_remove
  refuse_case "a manifest that cannot be read" "no manifest" swift-1 spoil_directory
  refuse_case "a manifest of another state" "of another state" swift-2 spoil_nothing
  refuse_case "a manifest whose header names another state" "of another state" swift-1 spoil_header
  refuse_case "a file listed twice" "lists Package.resolved twice" swift-1 spoil_twice
  refuse_case "a line that is not three fields" "not whole" swift-1 spoil_garbage
  refuse_case "a line with a hash that is none" "not whole" swift-1 spoil_hash
  refuse_case "a line with a time that is none" "not whole" swift-1 spoil_time
  refuse_case "a path outside the package" "not whole" swift-1 spoil_outside
  refuse_case "an absolute path" "not whole" swift-1 spoil_absolute

  write_package_with_tab_name() {
    local dir="$WORK/mtimes/tab"
    mkdir -p "$dir/Sources"
    : > "$dir/Sources/a"$'\t'"b.swift"
    bash "$MTIMES" write "$dir" "$dir.tsv" s
  }
  check_not "a file name with a tab is refused when the manifest is written" write_package_with_tab_name

  # What the script covers is what SwiftPM reads: the package declares no path of its own, so a resource (`.copy`, `.process`) is a file or folder below its target's folder in Sources/.
  check_not "Package.swift declares no path outside Sources and Tests, which the manifest would not cover" grep -Eq '\bpath:|\.embedInCode\(' "$KIT/Package.swift"
  REAL_FILES=$(cd "$KIT" && { find Sources Tests -type f; printf 'Package.swift\n'; [ -f Package.resolved ] && printf 'Package.resolved\n'; } | sort | tr '\n' ' ')
  bash "$MTIMES" write "$KIT" "$WORK/mtimes/real.tsv" "real" > /dev/null
  check "the manifest of the real package lists every file under Sources and Tests, Package.swift and Package.resolved, and no other" \
    [ "$(cut -f 3 "$WORK/mtimes/real.tsv" | tail -n +2 | sort | tr '\n' ' ')" = "$REAL_FILES" ]
fi
