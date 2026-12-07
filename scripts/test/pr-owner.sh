#!/bin/bash
# Tests scripts/ci/pr-owner.sh (which owner line the body has), scripts/ci/check-pr-owner.sh (the check of the
# pull request) and .github/agents.txt (one name a line, sorted, no repeats).
#
#   scripts/test/pr-owner.sh
#
# PARSE_SCRIPT and CHECK_SCRIPT name the scripts to test instead of the real ones, so that a mutated copy can be tried.
set -euo pipefail
cd "$(dirname "$0")/../.."
parse_script="${PARSE_SCRIPT:-$PWD/scripts/ci/pr-owner.sh}"
check_script="${CHECK_SCRIPT:-$PWD/scripts/ci/check-pr-owner.sh}"
# The copies sit where the scripts sit in the repository: the check finds pr-owner.sh beside itself and the list
# of agents at .github/agents.txt, and a mutated parser is tried through the check too.
scratch="$(mktemp -d)"
trap 'rm -rf "${scratch:?}"' EXIT
mkdir -p "$scratch/scripts/ci" "$scratch/.github"
cp "$check_script" "$scratch/scripts/ci/check-pr-owner.sh"
cp "$parse_script" "$scratch/scripts/ci/pr-owner.sh"
cp .github/agents.txt "$scratch/.github/agents.txt"

failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }

# owner <what> <wanted name, or - for none> <body>: the name the parser prints.
owner() {
  local status=0 got
  got="$(PR_BODY="$3" "$scratch/scripts/ci/pr-owner.sh")" || status=$?
  if [ "$2" = - ]; then
    { [ "$status" -eq 1 ] && [ -z "$got" ]; } || fail "$1: wanted no owner, got [$got] and status $status"
  else
    { [ "$status" -eq 0 ] && [ "$got" = "$2" ]; } || fail "$1: wanted [$2], got [$got] and status $status"
  fi
}

# The forms in use, and the new one.
owner "Owner" AgencyOps 'Owner: AgencyOps'
owner "Owner of this change" AgencyOps 'Owner of this change: AgencyOps'
owner "Author" AgencyOps 'Author: AgencyOps'
owner "no space after the colon" AgencyOps 'Owner:AgencyOps'
owner "tab after the colon" AgencyOps $'Owner:\tAgencyOps'
owner "any case of the label" AgencyOps $'OWNER: AgencyOps'
owner "any case of the whole label" AgencyOps 'owner OF this change: AgencyOps'
owner "the name keeps its case" AgencyiOS2 'Owner: AgencyiOS2'
owner "a dash and an underscore are part of a name" a_b-c 'Owner: a_b-c'
owner "a sentence after the name" AgencyDesktop 'Owner of this change: AgencyDesktop. Reviewer: none required (the decision of 12/04)'
owner "a full stop after the name" AgencyOps 'Owner: AgencyOps.'
owner "a space inside a name ends it" Agency 'Owner: Agency Ops'
owner "the line is in the middle of a body" AgencyOps $'## Why\n\nBecause.\n\nOwner: AgencyOps\n\nCloses #1'
owner "a body of Windows line ends" AgencyOps $'Why\r\nOwner: AgencyOps\r\nCloses #1\r\n'
# No owner line.
owner "an empty body" - ''
owner "a body without a line" - $'## Why\n\nBecause.'
owner "an empty name" - 'Owner:'
owner "a blank name" - 'Owner:   '
owner "the template's placeholder" - 'Owner: <agent name>'
owner "the word in a sentence" - 'The owner: AgencyOps decided.'
owner "an indented line" - '  Owner: AgencyOps'
owner "a list item" - '- Owner: AgencyOps'
owner "a bold label" - '**Owner:** AgencyOps'
owner "a quoted line" - '> Owner: AgencyOps'
owner "a longer word before the colon" - 'Owners: AgencyOps'
owner "another label" - 'Reviewer: AgencyOps'
owner "unset body" - ''
# What is passed over, and which line counts.
owner "the placeholder, then a real line" AgencyCI $'Owner: <agent name>\n\nAuthor: AgencyCI'
owner "the first line wins" AgencyOps $'Owner: AgencyOps\nAuthor: AgencyCI'
owner "the first line wins, the other order" AgencyCI $'Author: AgencyCI\nOwner: AgencyOps'
owner "a line in a code fence" - $'```\nOwner: AgencyOps\n```'
owner "a line in a code fence, then one outside" AgencyCI $'```text\nOwner: AgencyOps\n```\nOwner: AgencyCI'
owner "a line in a tilde fence" - $'~~~\nOwner: AgencyOps\n~~~'
owner "a fence that is not closed" - $'```\nOwner: AgencyOps'
owner "a fence indented by three spaces" - $'   ```\nOwner: AgencyOps\n   ```'
owner "an owner line before a fence" AgencyOps $'Owner: AgencyOps\n```\nx\n```'
owner "a comment on one line" - '<!-- Owner: AgencyOps -->'
owner "a comment that starts on the line" - '<!-- Owner: AgencyOps'
owner "a comment of several lines" - $'<!--\nOwner: AgencyOps\n-->'
owner "a comment, then a real line" AgencyCI $'<!--\nOwner: AgencyOps\n-->\nOwner: AgencyCI'
owner "a line after a comment on one line" AgencyCI $'<!-- note -->\nOwner: AgencyCI'

# The same cases under each awk the machine has: the program is run by mawk on Debian and Ubuntu (the runners), by gawk elsewhere.
shim="$scratch/awks"
for name in mawk gawk original-awk; do
  command -v "$name" >/dev/null 2>&1 || continue
  rm -rf "${shim:?}"; mkdir -p "$shim"; ln -s "$(command -v "$name")" "$shim/awk"
  for case in $'Owner: AgencyOps|AgencyOps' $'   ```\nOwner: AgencyOps\n   ```|' $'  ```\nx\n```\nOwner: AgencyCI|AgencyCI' $'<!--\nOwner: AgencyOps\n-->|' $'## Why\n\nOwner: AgencyOps\n\nCloses #1|AgencyOps'; do
    body="${case%|*}"; wanted="${case##*|}"
    got="$(PATH="$shim:$PATH" PR_BODY="$body" "$scratch/scripts/ci/pr-owner.sh" 2>&1)" || true
    [ "$got" = "$wanted" ] || fail "under $name: wanted [$wanted], got [$got] for [$body]"
  done
done

# The check.
agents="$scratch/agents.txt"
printf '%s\n' AgencyCI AgencyOps AgencyiOS > "$agents"
# check <what> <ok|bad> <body> [author [branch]]: runs the check, says what went wrong. Sets output.
check() {
  local status=0
  output="$(PR_BODY="$3" PR_AUTHOR="${4:-}" PR_HEAD_REF="${5:-}" AGENTS_FILE="$agents" "$scratch/scripts/ci/check-pr-owner.sh" 2>&1)" || status=$?
  if [ "$2" = ok ] && [ "$status" -ne 0 ]; then fail "$1: wanted ok, got $status: $output"; fi
  if [ "$2" = bad ] && [ "$status" -ne 1 ]; then fail "$1: wanted a failure, got $status: $output"; fi
  return 0
}
mentions() { case "$output" in *"$2"*) ;; *) fail "$1: the output does not hold '$2': $output" ;; esac; }
check "Owner of a known agent" ok 'Owner: AgencyOps'
check "Owner of this change" ok 'Owner of this change: AgencyCI. Reviewer: none'
check "Author" ok 'Author: AgencyiOS'
check "a body that has more" ok $'## Why\n\nBecause.\n\nOwner: AgencyOps\n\nCloses #2'
check "no owner line" bad 'Because.'
mentions "no owner line" "The body names no owner"
mentions "no owner line" "Owner: <agent name>"
mentions "no owner line" ".github/agents.txt in the same pull request"
check "an empty body" bad ''
check "an unknown name" bad 'Owner: AgencyNobody'
mentions "an unknown name" "'AgencyNobody'"
mentions "an unknown name" ".github/agents.txt in the same pull request"
check "a typo in a name" bad 'Owner: AgencyOpps'
check "a name in another case" bad 'Owner: agencyops'
check "the beginning of a name" bad 'Owner: Agency'
check "a name that holds a listed one" bad 'Owner: AgencyOps2'
check "the template left as it is" bad $'Owner: <agent name>\n\n## Why'
check "a name of the list in a fence" bad $'```\nOwner: AgencyOps\n```'
check "the first line names an unknown agent, the second a known one" bad $'Owner: AgencyNobody\nAuthor: AgencyOps'
check "a bot's pull request, no owner" ok 'Bump a dependency.' 'renovate[bot]'
check "a bot's pull request, an unknown owner" ok 'Owner: AgencyNobody' 'release-please[bot]'
check "a person's pull request is held to it" bad 'Bump a dependency.' 'alice'
check "a login that only holds bot" bad 'Bump a dependency.' 'robot'
# Who writes no body: release-please, the release snapshot (the workflow's token), Renovate, Dependabot, and the trains.
check "release-please" ok 'chore(main): release 0.12.0' 'github-actions[bot]' 'release-please--branches--main'
check "the release snapshot" ok 'Keeps the data of v0.11.0.' 'github-actions[bot]' 'test/keep-data-v0.11.0'
check "Dependabot" ok 'Bump a crate.' 'dependabot[bot]' 'dependabot/cargo/x'
check "a merge train's draft" ok '' 'KinjiKawaguchi' 'train/1207-134500-4242'
check "a lead train's draft" ok '' 'KinjiKawaguchi' 'train/lead-3248'
check "an agent's pull request without the line is held to it, on its branch" bad 'Because.' 'KinjiKawaguchi' 'fix/something'
check "a person's pull request without the line is held to it" bad '' 'alice' 'feat/x'
check "a branch that only holds train" bad 'Because.' 'KinjiKawaguchi' 'feat/train/x'
check "a branch that starts like train" bad 'Because.' 'KinjiKawaguchi' 'trains/x'
check "the owner line is no way round a train's rule, and a train needs none" ok 'Owner: AgencyNobody' 'KinjiKawaguchi' 'train/x'
check "a bot's branch name is not what lets it through" ok 'Because.' 'renovate[bot]' ''
status=0
output="$(PR_BODY='Owner: AgencyOps' AGENTS_FILE="$scratch/none.txt" "$scratch/scripts/ci/check-pr-owner.sh" 2>&1)" || status=$?
[ "$status" -eq 1 ] || fail "a list that cannot be read: wanted a failure, got $status: $output"
mentions "a list that cannot be read" "cannot be read"
status=0
output="$(AGENTS_FILE="$agents" "$scratch/scripts/ci/check-pr-owner.sh" 2>&1)" || status=$?
[ "$status" -eq 1 ] || fail "no PR_BODY at all: wanted a failure, got $status: $output"
# The check reads the list of the repository when AGENTS_FILE is not set.
status=0
output="$(PR_BODY='Owner: AgencyOps' "$scratch/scripts/ci/check-pr-owner.sh" 2>&1)" || status=$?
[ "$status" -eq 0 ] || fail "the repository's own list does not hold AgencyOps: $output"
status=0
output="$(PR_BODY='Owner: AgencyNobody' "$scratch/scripts/ci/check-pr-owner.sh" 2>&1)" || status=$?
[ "$status" -eq 1 ] || fail "the repository's own list holds AgencyNobody: $output"

# The body as the API has it now, not as the event of an earlier run had it (PR_NUMBER): a stand-in for `gh` answers, and keeps what it was asked.
fake="$(mktemp -d)"
trap 'rm -rf "${scratch:?}" "${fake:?}"' EXIT
cat > "$fake/gh" <<'GH'
#!/bin/bash
printf '%s\n' "$*" >> "$FAKE_ASKED"
count="$(cat "$FAKE_COUNT" 2>/dev/null || echo 0)"
echo $((count + 1)) > "$FAKE_COUNT"
[ "$((count + 1))" -gt "${FAKE_FAILS:-0}" ] || exit 1
printf '%s' "$FAKE_ANSWER"
GH
cat > "$fake/sleep" <<'SLEEP'
#!/bin/bash
printf '%s\n' "$*" >> "$FAKE_SLEPT"
SLEEP
chmod +x "$fake/gh" "$fake/sleep"
# live <what> <ok|bad> <answer> [fails [author [event body [branch]]]]: the body of the event says the other thing and must not matter. Sets output.
live() {
  local status=0
  rm -f "$fake/asked" "$fake/count" "$fake/slept"
  output="$(PATH="$fake:$PATH" FAKE_ASKED="$fake/asked" FAKE_COUNT="$fake/count" FAKE_SLEPT="$fake/slept" FAKE_ANSWER="$3" FAKE_FAILS="${4:-0}" PR_FETCH_PAUSE=7 \
    PR_REPO=acme/app PR_NUMBER=7 PR_AUTHOR="${5:-}" PR_HEAD_REF="${7:-}" PR_BODY="${6:-the body of the event}" AGENTS_FILE="$agents" "$scratch/scripts/ci/check-pr-owner.sh" 2>&1)" || status=$?
  if [ "$2" = ok ] && [ "$status" -ne 0 ]; then fail "$1: wanted ok, got $status: $output"; fi
  if [ "$2" = bad ] && [ "$status" -ne 1 ]; then fail "$1: wanted a failure, got $status: $output"; fi
  return 0
}
live "the API's body names an owner, the event's does not" ok 'Owner: AgencyOps'
[ "$(cat "$fake/asked")" = "api repos/acme/app/pulls/7 --jq .body // \"\"" ] || fail "the API was asked for something else: $(cat "$fake/asked")"
live "the API's body names none, the event's does" bad 'Because.' 0 '' 'Owner: AgencyOps'
mentions "the API's body names none" "The body names no owner"
live "the API's body names an unknown agent" bad 'Owner: AgencyNobody'
live "an empty body from the API" bad ''
mentions "an empty body from the API" "The body names no owner"
live "the first ask fails" ok 'Owner: AgencyOps' 1
[ "$(wc -l < "$fake/asked")" -eq 2 ] || fail "the API was asked $(wc -l < "$fake/asked") times, not 2"
live "the second ask fails" ok 'Owner: AgencyOps' 2
[ "$(wc -l < "$fake/asked")" -eq 3 ] || fail "the API was asked $(wc -l < "$fake/asked") times, not 3"
[ "$(cat "$fake/slept")" = "$(printf '7\n7')" ] || fail "it waits PR_FETCH_PAUSE seconds between the asks and not after the last: $(cat "$fake/slept")"
live "the API cannot be read" bad 'Owner: AgencyOps' 3
mentions "the API cannot be read" "could not be read from the API"
[ "$(wc -l < "$fake/asked")" -eq 3 ] || fail "the API was asked $(wc -l < "$fake/asked") times, not 3 before giving up"
[ "$(cat "$fake/slept")" = "$(printf '7\n7')" ] || fail "it does not wait after the last ask that fails: $(cat "$fake/slept")"
live "the body of the event is never taken in the place of the API's" bad 'Owner: AgencyOps' 3 '' 'Owner: AgencyOps'
live "a bot's pull request is not asked about" ok 'Because.' 3 'renovate[bot]'
[ ! -e "$fake/asked" ] || fail "a bot's pull request asked the API"
live "a train's pull request is not asked about" ok 'Because.' 3 'KinjiKawaguchi' '' 'train/1207-134500-4242'
[ ! -e "$fake/asked" ] || fail "a train's pull request asked the API"
live "an agent's pull request on another branch is asked about" bad 'Because.' 0 'KinjiKawaguchi' '' 'fix/x'

# The list of agents: one name a line, sorted (byte order), no repeats, no blank lines, nothing but a name on a line.
# list_problem <file>: says what is wrong with the file, or nothing.
list_problem() {
  local file="$1" line
  [ -s "$file" ] || { echo "the list is empty"; return; }
  [ "$(tail -c 1 "$file" | wc -l)" -eq 1 ] || { echo "the last line has no line end"; return; }
  while IFS= read -r line; do
    [[ "$line" =~ ^[A-Za-z0-9_-]+$ ]] || { echo "'$line' is not a name on a line of its own"; return; }
  done < "$file"
  LC_ALL=C sort -c -u "$file" 2>/dev/null || { echo "the names are not sorted, or one is there twice"; return; }
}
expect_problem() { # <what> <wanted to be reported: yes|no> <file content, printf format>
  local file="$scratch/list.txt" got
  printf '%b' "$3" > "$file"
  got="$(list_problem "$file")"
  if [ "$2" = yes ] && [ -z "$got" ]; then fail "the list check lets through: $1"; fi
  if [ "$2" = no ] && [ -n "$got" ]; then fail "the list check refuses a good list ($1): $got"; fi
}
expect_problem "a good list" no 'AgencyCI\nAgencyOps\nAgencyiOS\n'
expect_problem "one name" no 'AgencyOps\n'
expect_problem "an empty file" yes ''
expect_problem "a blank line" yes 'AgencyCI\n\nAgencyOps\n'
expect_problem "no line end at the end" yes 'AgencyCI\nAgencyOps'
expect_problem "two names on a line" yes 'AgencyCI AgencyOps\n'
expect_problem "a comment" yes '# agents\nAgencyCI\n'
expect_problem "a trailing space" yes 'AgencyCI \n'
expect_problem "a name in the wrong order" yes 'AgencyOps\nAgencyCI\n'
expect_problem "a name twice" yes 'AgencyCI\nAgencyCI\n'
expect_problem "a lower case name before an upper case one (byte order)" yes 'AgencyiOS\nAgencyOps\n'
problem="$(list_problem .github/agents.txt)"
[ -z "$problem" ] || fail ".github/agents.txt: $problem"

[ "$failures" -eq 0 ] && echo "pr-owner: ok"
exit "$failures"
