# shellcheck shell=bash
# The checks of fuzz-size.sh. Sourced by run.sh, which gives check, check_not, contains, WORK and SCRIPTS.

echo "fuzz-size.sh: how much of the decode fuzz a pull request runs"
FUZZ_SIZE="$SCRIPTS/fuzz-size.sh"
SMOKE=$'AGENCY_FUZZ_CASES=40\nAGENCY_FUZZ_EDGE_STRIDE=8'

if ! command -v git > /dev/null; then
  echo "  skip  no git here"
else
  git_in() { git -C "$1" -c user.name=checks -c user.email=checks@example.invalid -c commit.gpgsign=false "${@:2}"; }

  # A repository with a base commit holding some files, and a head commit that changes the files named in the arguments (a path to add or change; "-path" to delete).
  repository_changing() { # name, then the changes
    local dir="$WORK/fuzz/$1" change
    shift
    mkdir -p "$dir"
    git -C "$dir" init -q
    mkdir -p "$dir/apple/AgencyKit/Sources/AgencyAPI" "$dir/apple/AgencyKit/Sources/AgencyModel" "$dir/testdata" "$dir/docs"
    printf 'api\n' > "$dir/apple/AgencyKit/Sources/AgencyAPI/Api.swift"
    printf 'model\n' > "$dir/apple/AgencyKit/Sources/AgencyModel/Model.swift"
    printf '{}\n' > "$dir/testdata/answer.json"
    printf 'doc\n' > "$dir/docs/a.md"
    git_in "$dir" add -A
    git_in "$dir" commit -q -m base
    for change in "$@"; do
      case "$change" in
        -*) git_in "$dir" rm -q -- "${change#-}" ;;
        *) mkdir -p "$dir/$(dirname "$change")"; printf 'changed %s\n' "$RANDOM" > "$dir/$change"; git_in "$dir" add -- "$change" ;;
      esac
    done
    git_in "$dir" commit -q --allow-empty -m head
    printf '%s' "$dir"
  }
  fuzz_size() { # directory, event, base
    OUTPUT=$(cd "$1" && bash "$FUZZ_SIZE" "$2" "$3" 2> "$WORK/fuzz/reason"); STATUS=$?
    REASON=$(cat "$WORK/fuzz/reason")
  }
  base_of() { git -C "$1" rev-parse HEAD~1; }
  # The whole fuzz: nothing is printed for the environment, the script does not fail, and it says why.
  whole_because() { [ -z "$OUTPUT" ] && [ "$STATUS" -eq 0 ] && contains "$REASON" "$1"; }
  runs_in_full() { # description, directory, message
    fuzz_size "$2" pull_request "$(base_of "$2")"
    check "$1: the whole fuzz runs, and it says why" whole_because "$3"
  }

  mkdir -p "$WORK/fuzz"
  DIR=$(repository_changing smoke docs/b.md apple/AgencyKit/Sources/AgencyModel/Model.swift)
  fuzz_size "$DIR" pull_request "$(base_of "$DIR")"
  check "a pull request that changes nothing the fuzz reads runs the smoke" [ "$OUTPUT" = "$SMOKE" ]
  check "the smoke says so" contains "$REASON" "the smoke runs"

  runs_in_full "a change of the AgencyAPI sources" "$(repository_changing api apple/AgencyKit/Sources/AgencyAPI/Api.swift)" "is something the fuzz reads"
  runs_in_full "a new file of the AgencyProtocol sources" "$(repository_changing proto apple/AgencyKit/Sources/AgencyProtocol/New.swift)" "is something the fuzz reads"
  runs_in_full "a change of the fuzz itself" "$(repository_changing fuzz apple/AgencyKit/Tests/AgencyAPITests/WireFuzz/WireFuzzTests.swift)" "is something the fuzz reads"
  runs_in_full "a change of a fixture" "$(repository_changing fixture testdata/answer.json)" "is something the fuzz reads"
  runs_in_full "a new fixture in a folder of testdata" "$(repository_changing fixture2 testdata/client/new.json)" "is something the fuzz reads"
  runs_in_full "a change of Package.swift" "$(repository_changing package apple/AgencyKit/Package.swift)" "is something the fuzz reads"
  runs_in_full "a change of Package.resolved" "$(repository_changing resolved apple/AgencyKit/Package.resolved)" "is something the fuzz reads"
  runs_in_full "a change of this script" "$(repository_changing script apple/scripts/fuzz-size.sh)" "is something the fuzz reads"
  runs_in_full "a change of the workflow" "$(repository_changing workflow .github/workflows/apple.yml)" "is something the fuzz reads"
  runs_in_full "a file deleted from the AgencyAPI sources" "$(repository_changing deleted -apple/AgencyKit/Sources/AgencyAPI/Api.swift)" "is something the fuzz reads"
  DIR=$(repository_changing smoke-and-api docs/b.md apple/AgencyKit/Sources/AgencyAPI/Api.swift)
  runs_in_full "a change of something else with a change of the AgencyAPI sources in it" "$DIR" "is something the fuzz reads"

  # A file moved out of the AgencyAPI sources is a change of them, whatever git calls it.
  MOVED="$WORK/fuzz/moved"
  mkdir -p "$MOVED"
  MOVED=$(repository_changing moved)
  git_in "$MOVED" mv apple/AgencyKit/Sources/AgencyAPI/Api.swift apple/AgencyKit/Sources/AgencyModel/Api.swift
  git_in "$MOVED" commit -q -m move
  runs_in_full "a file moved out of the AgencyAPI sources" "$MOVED" "is something the fuzz reads"

  # Whatever cannot be read, the whole fuzz runs.
  DIR=$(repository_changing smoke2 docs/b.md)
  fuzz_size "$DIR" push "$(base_of "$DIR")"
  check "a run that is a push runs the whole fuzz" whole_because "not a pull request"
  fuzz_size "$DIR" merge_group "$(base_of "$DIR")"
  check "a run that is a merge group runs the whole fuzz" whole_because "not a pull request"
  fuzz_size "$DIR" pull_request ""
  check "a pull request with no base commit runs the whole fuzz" whole_because "no base commit"
  fuzz_size "$DIR" pull_request "not-a-sha"
  check "a base that is not a commit id runs the whole fuzz" whole_because "not a commit id"
  fuzz_size "$DIR" pull_request "--output=/tmp/x"
  check "a base that looks like an option runs the whole fuzz" whole_because "not a commit id"
  fuzz_size "$DIR" pull_request "0000000000000000000000000000000000000000"
  check "a base that is not in the repository and cannot be fetched runs the whole fuzz" whole_because "cannot be fetched"
  fuzz_size "$DIR" pull_request "$(git -C "$DIR" rev-parse HEAD)"
  check "a diff with no file in it runs the whole fuzz" whole_because "the diff is empty"
  fuzz_size "$WORK/fuzz" pull_request "$(base_of "$DIR")"
  check "a folder that is no repository runs the whole fuzz" whole_because "cannot be fetched"
  one_argument_is_refused() { ! bash "$FUZZ_SIZE" pull_request; }
  check "arguments that are not two are refused" one_argument_is_refused
fi
