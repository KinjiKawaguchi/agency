#!/usr/bin/env bash
# Fails when what zizmor accepts in the workflows is not accounted for: each entry of .github/zizmor.yml has the comment line
# before it that names the issue and the date it ends, 2027-03-31 at the latest ("# #1752 until 2027-03-31: why"), and the date
# has not passed. An ignore written in a workflow (a `zizmor: ignore` comment) has neither, so it is refused: the ignores
# are in the one file. An ignore of excessive-permissions names the lines it accepts, never a whole file: a job added to the
# file later with write-all would otherwise pass.
#
#   scripts/ci/check-zizmor-ignores.sh [repository root]
#
# TODAY (YYYY-MM-DD) names the day to compare with instead of today's date, so that a test can try a date.
set -euo pipefail
root="${1:-$(cd "$(dirname "$0")/../.." && pwd)}"
config="$root/.github/zizmor.yml"
today="${TODAY:-$(date -u +%F)}"
latest_end="2027-03-31"
failures=0
fail() { echo "$1" >&2; failures=$((failures + 1)); }

[ -f "$config" ] || { echo "no .github/zizmor.yml in $root" >&2; exit 2; }

previous=""
rule=""
while IFS= read -r line; do
  case "$line" in
    "  "[a-z]*":")
      rule="${line//[[:space:]:]/}"
      ;;
    [[:space:]]*"- "*)
      entry="${line#*- }"
      if [ "$rule" = "excessive-permissions" ] && ! [[ "$entry" =~ :[0-9]+$ ]]; then
        fail "the zizmor ignore '$entry' of excessive-permissions covers a whole file, and so a job added to it later: name the lines (file.yml:11)."
      fi
      if ! [[ "$previous" =~ ^[[:space:]]*#\ \#([0-9]+)\ until\ ([0-9]{4}-[0-9]{2}-[0-9]{2}): ]]; then
        fail "the zizmor ignore '$entry' has no comment line before it like '# #1752 until 2027-03-31: why': an accepted finding names the issue that says why and the date it ends."
      elif [[ "${BASH_REMATCH[2]}" > "$latest_end" ]]; then
        fail "the zizmor ignore '$entry' ends on ${BASH_REMATCH[2]}, after $latest_end (#${BASH_REMATCH[1]}): an ignore ends by $latest_end."
      elif [[ "${BASH_REMATCH[2]}" < "$today" ]]; then
        fail "the zizmor ignore '$entry' ended on ${BASH_REMATCH[2]} (#${BASH_REMATCH[1]}): fix the finding: an ignore is not given a new date."
      fi
      ;;
  esac
  previous="$line"
done < "$config"

if grep -rEq 'zizmor:[[:space:]]*ignore' "$root/.github/workflows"; then
  fail "a workflow holds a 'zizmor: ignore' comment: it has no issue and no date. Put the ignore in .github/zizmor.yml."
fi

if [ "$failures" -gt 0 ]; then
  exit 1
fi
echo "Every zizmor ignore names its issue and has a date that has not passed."
