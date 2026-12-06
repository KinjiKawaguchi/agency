#!/usr/bin/env bash
# Tests scripts/ci/check-actionlint-patch.sh with stand-ins for actionlint: one that behaves as the patched build does passes, and each way a build can be
# wrong fails and says why (not the patched version line, a good workflow refused, a bad one accepted, a bad one refused for another reason).
set -euo pipefail
cd "$(dirname "$0")/../.."
check="$PWD/scripts/ci/check-actionlint-patch.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }

# shellcheck source=.github/actionlint/pin.env
. .github/actionlint/pin.env

# A stand-in that reads FAKE (a word of what is wrong with it) and answers as actionlint does: -version prints three lines; a file is refused (exit 1) when its
# name starts with err-, with the message of its first line, unless FAKE says otherwise.
cat > "$work/actionlint" <<'FAKE'
#!/usr/bin/env bash
if [ "${1:-}" = "-version" ]; then
  if [ "${FAKE:-}" = stock ]; then echo "v1.7.12"; else echo "v1.7.12+parallel-steps"; fi
  echo "installed by building from source"; echo "built with go"
  exit 0
fi
file="${*: -1}"
case "$(basename "$file")" in
  ok-*) [ "${FAKE:-}" = refuses-ok ] && { echo "$file:8:9: unexpected key \"background\" [syntax-check]"; exit 1; } ;;
  err-*)
    [ "${FAKE:-}" = accepts-err ] && exit 0
    [ "${FAKE:-}" = other-reason ] && { echo "$file:1:1: something else [syntax-check]"; exit 1; }
    echo "$file:9:15: $(sed -n '1s/^# expect: //p' "$file") [parallel-steps]"; exit 1 ;;
esac
exit 0
FAKE
chmod +x "$work/actionlint"

run_check() { FAKE="$1" "$check" "$work/actionlint" 2>&1; }

output="$(run_check fine)" || fail "the stand-in that behaves as the patched build is refused: $output"
grep -q "knows the parallel steps" <<<"$output" || fail "a pass does not say so: $output"

for bad in stock refuses-ok accepts-err other-reason; do
  if output="$(run_check "$bad")"; then
    fail "$bad: passes"
  else
    case "$bad" in
      stock) want="not the patched build" ;;
      refuses-ok) want="ok-keys.yaml is refused" ;;
      accepts-err) want="is accepted" ;;
      other-reason) want="but not with" ;;
    esac
    grep -qF -- "$want" <<<"$output" || fail "$bad: fails without saying '$want': $output"
  fi
done

# A fixture of the errors that names no message is itself a failure, and so is a folder without fixtures.
cp -r scripts/test/actionlint-parallel "$work/fixtures-backup"
sed -i '1d' scripts/test/actionlint-parallel/err-unknown-wait.yaml
if output="$(run_check fine)"; then fail "a refused fixture without its '# expect:' line passes"; elif ! grep -q "has no '# expect:' line" <<<"$output"; then fail "no word for the missing expect line: $output"; fi
rm -rf scripts/test/actionlint-parallel && cp -r "$work/fixtures-backup" scripts/test/actionlint-parallel

[ "$failures" -eq 0 ] || { echo "$failures failure(s)" >&2; exit 1; }
echo "ok: scripts/ci/check-actionlint-patch.sh"
