#!/bin/bash
# Tests scripts/launchd-plist.sh: the agent and the daemon (--system) it writes keep paths with spaces, quotes and
# markup as they are; a daemon runs the node as its account, with that account's home, and has launchd open no file in a
# directory the account can write; and what would not run as a daemon is refused before a file is written. Where there is
# no plutil (Linux), scripts/test/launchd-fakes stands in for it.
set -euo pipefail
cd "$(dirname "$0")/../.."
command -v plutil >/dev/null 2>&1 || PATH="$PWD/scripts/test/launchd-fakes:$PATH"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0
fail() { echo "FAIL: $1" >&2; failures=$((failures + 1)); }

# A data directory and a binary whose names need quoting, in a shell and in XML.
data="$work/data \"dir\" & <100%>"
mkdir -p "$data" "$work/bin dir"
echo '{}' > "$data/config.json"
printf '#!/bin/sh\nexit 0\n' > "$work/bin dir/agency"
chmod +x "$work/bin dir/agency"
real_data="$(cd "$data" && pwd -P)"
real_bin="$(cd "$work/bin dir" && pwd -P)/agency"
odd_path="$PATH:/opt/my tools/bin:/opt/a&b"
# The one account that is surely not root and owns the directories here; its home stands in for the account's.
me="$(id -un)"
home="$(eval "echo ~$me")"

daemon_path="/opt/daemon's tools/bin:/opt/c&d:/usr/bin"

write() { PATH="$odd_path" scripts/launchd-plist.sh --agency "$work/bin dir/agency" --dir "$data" "$@"; }

# holds <what> <plist> <expected JSON, its strings from the arguments after it as $1, $2, ...>: the whole file, so that a
# key too many is seen too.
holds() {
  python3 -I - "$@" <<'PY' || fail "$1"
import json, plistlib, sys
what, file, wanted, *texts = sys.argv[1:]
def filled(value):
    if isinstance(value, dict): return {key: filled(one) for key, one in value.items()}
    if isinstance(value, list): return [filled(one) for one in value]
    return texts[int(value[1:]) - 1] if isinstance(value, str) and value.startswith('$') else value
with open(file, 'rb') as source: found = plistlib.load(source)
wanted = filled(json.loads(wanted))
if found != wanted: sys.exit(f'  expected: {wanted}\n  found:    {found}')
PY
}

write --out "$work/out/agent.plist" >/dev/null
# shellcheck disable=SC2016  # $1, $2, ... are the test's own places
holds "an agent runs the node with this shell's PATH and logs in the data directory" "$work/out/agent.plist" \
  '{"Label": "local.agency.node", "ProgramArguments": ["$1", "--dir", "$2", "serve"], "EnvironmentVariables": {"PATH": "$3"},
    "WorkingDirectory": "$2", "RunAtLoad": true, "KeepAlive": true, "ThrottleInterval": 10, "StandardOutPath": "$4", "StandardErrorPath": "$4"}' \
  "$real_bin" "$real_data" "$odd_path" "$real_data/logs/serve.log"
[ -d "$real_data/logs" ] || fail "the agent's logs directory was not made"
rmdir "$real_data/logs"

(umask 002 && write --system "$me" --path "$daemon_path" --label acme.node --out "$work/out/daemon.plist" >/dev/null 2>&1)
# shellcheck disable=SC2016
holds "a daemon runs the node as its account, with its home and the PATH it was given, and logs in /var/log" "$work/out/daemon.plist" \
  '{"Label": "acme.node", "UserName": "$4", "ProgramArguments": ["$1", "--dir", "$2", "serve"],
    "EnvironmentVariables": {"PATH": "$3", "HOME": "$5"}, "WorkingDirectory": "$2", "RunAtLoad": true, "KeepAlive": true,
    "ThrottleInterval": 10, "StandardOutPath": "/var/log/acme.node.log", "StandardErrorPath": "/var/log/acme.node.log"}' \
  "$real_bin" "$real_data" "$daemon_path" "$me" "$home"
[ "$(python3 -I -c 'import os, sys; print(oct(os.stat(sys.argv[1]).st_mode & 0o777))' "$work/out/daemon.plist")" = 0o644 ] ||
  fail "others may write the daemon's file, or may not read it"
[ ! -e "$real_data/logs" ] || fail "a daemon made a directory in the data directory, which would not be the account's"

write --path "$daemon_path" --out "$work/out/agent-path.plist" >/dev/null
[ "$(python3 -I -c 'import plistlib, sys; print(plistlib.load(open(sys.argv[1], "rb"))["EnvironmentVariables"]["PATH"])' "$work/out/agent-path.plist")" = "$daemon_path" ] ||
  fail "an agent does not run with the PATH it was given"
rmdir "$real_data/logs"

# The folders that somebody other than root may write are named, each once, and refuse nothing.
# shellcheck disable=SC2069  # only what goes to stderr is read
warnings() { write --system "$me" --out "$work/out/warned.plist" "$@" 2>&1 >/dev/null; }
# warns <what> <PATH> <the end of the one line about that PATH, or nothing for no line>
warns() {
  local said
  said="$(warnings --path "$2" | grep "on the daemon's PATH" || true)"
  case "$3" in
    '') [ -z "$said" ] || fail "$1: $said" ;;
    *) [ "$(grep -c . <<< "$said")" = 1 ] && [[ "$said" == *"$3" ]] || fail "$1: $said" ;;
  esac
}
mkdir "$work/mine"
open="may write $work/mine, and so decide what runs as $me"
warns "folders of root were warned of" /usr/bin:/bin ""
warns "a folder of another account was not named" "/usr/bin:$work/mine:/bin" "$work/mine: somebody other than root $open"
warns "a folder that is not there, below one of another account, was not named" "$work/mine/none/bin" "$work/mine/none/bin: somebody other than root $open"
warns "a folder that only the daemon's account may write was not named" ".:/usr/bin" "which $me may write"
warns "an empty word, which is the daemon's own folder, was not named" "/usr/bin::/bin" "which $me may write"
binary_said="$(warnings --path /usr/bin)"
[[ "$binary_said" == *"the folder of the node's binary"*"somebody other than root may write $real_bin, and so"* ]] ||
  fail "a binary that another account may write, or its folder, was not named: $binary_said"

# The bits and the links, with a `find` that calls every folder root's but the one in $OPEN.
mkdir "$work/rights" "$work/rights/group" "$work/rights/all" "$work/links" "$work/links/there"
ln -s "$work/links/there" "$work/linked"
chmod 775 "$work/rights/group"
chmod 757 "$work/rights/all"
chmod 755 "$work/rights" "$work/links" "$work/links/there"
find="$(command -v find)"
# shellcheck disable=SC2016  # the stand-ins' own words
{
  mkdir "$work/as-root" "$work/one-open"
  printf '#!/bin/bash\n[ "$5" != "!" ] || set -- "$1" -maxdepth 0 "(" "!" -user "%s" "${@:8}"\nexec "%s" "$@"\n' "$me" "$find" > "$work/as-root/find"
  printf '#!/bin/bash\n[ "$5" != "!" ] || { [ "$1" != "$OPEN/." ] || echo "$1"; exit; }\nexec "%s" "$@"\n' "$find" > "$work/one-open/find"
}
chmod +x "$work/as-root/find" "$work/one-open/find"
bits() { PATH="$work/as-root:$PATH" scripts/launchd-plist.sh --agency "$work/bin dir/agency" --dir "$data" --system "$me" --path "$1" --out "$work/out/warned.plist" 2>&1 >/dev/null | grep -F "may write $1," || true; }
[ -n "$(bits "$work/rights/group")" ] || fail "a folder that its group may write was not named"
[ -n "$(bits "$work/rights/all")" ] || fail "a folder that everyone may write was not named"
there="$(cd "$work/links" && pwd -P)"
linked="$(OPEN="$there" PATH="$work/one-open:$PATH" scripts/launchd-plist.sh --agency "$work/bin dir/agency" --dir "$data" --system "$me" --path "$work/linked" --out "$work/out/warned.plist" 2>&1 >/dev/null)"
[[ "$linked" == *"$work/linked: somebody other than root may write $there,"* ]] || fail "the folder that a link leads to was not looked at: $linked"

# As root, the script runs no program that it finds on the PATH of who called it: each stand-in here leaves a mark.
mkdir "$work/planted"
for program in basename chmod dirname find id mkdir plutil tr; do
  # shellcheck disable=SC2016
  printf '#!/bin/sh\n: > "%s"\nPATH=/usr/bin:/bin:/usr/sbin:/sbin\nexec %s "$@"\n' "$work/mark" "$program" > "$work/planted/$program"
  chmod +x "$work/planted/$program"
done
planted() { "$@" env PATH="$work/planted:/usr/bin:/bin" scripts/launchd-plist.sh --agency "$work/bin dir/agency" --dir "$data" --system "$me" --path /usr/bin --out "$work/planted.plist" >/dev/null 2>&1 || true; }
planted
[ -e "$work/mark" ] || fail "the stand-ins leave no mark, so the check of root below shows nothing"
rm -f "$work/mark"
as_root=()
if unshare -r true 2>/dev/null; then as_root=(unshare -r); elif [ -n "${CI:-}" ] && sudo -n true 2>/dev/null; then as_root=(sudo -n); fi
if [ ${#as_root[@]} -gt 0 ]; then
  planted "${as_root[@]}"
  [ ! -e "$work/mark" ] || fail "as root, the script ran a program from the PATH of who called it"
else
  [ -z "${CI:-}" ] || fail "CI has no way to run the script as root"
  echo "launchd-plist: not checked as root (no user namespace here)" >&2
fi

# refuses <what> <words of the refusal> <arguments...>: refused for that reason, with no file written.
refuses() {
  local what="$1" words="$2"
  shift 2
  if PATH="$odd_path" scripts/launchd-plist.sh --out "$work/refused.plist" "$@" 2>"$work/said"; then
    fail "$what was accepted"
  elif ! grep -qF -- "$words" "$work/said"; then
    fail "$what was refused for another reason: $(cat "$work/said")"
  fi
  [ ! -e "$work/refused.plist" ] || { fail "$what left a file"; rm "$work/refused.plist"; }
}
node=(--agency "$work/bin dir/agency" --dir "$data" --path /usr/bin)
refuses "a daemon with no PATH of its own" "--system needs --path" --system "$me" --agency "$work/bin dir/agency" --dir "$data"
refuses "a daemon with an empty PATH" "--system needs --path" --system "$me" "${node[@]}" --path ''
refuses "a daemon as root" "is root" --system root "${node[@]}"
refuses "a name that is none of an account" "takes the name of an account" --system 'Bad Name' "${node[@]}"
refuses "an empty account" "takes the name of an account" --system '' "${node[@]}"
refuses "an account that is not there" "there is no account" --system "no-such-account-$$" "${node[@]}"
refuses "a label that leaves /var/log" "names the daemon's log" --system "$me" --label '../tmp/x' "${node[@]}"
refuses "a binary that is not there" "is not an executable file" --agency "$work/missing" --dir "$data"
mkdir "$work/empty"
refuses "a data directory without config.json" "has no config.json" --agency "$work/bin dir/agency" --dir "$work/empty"

# Another account than the one these directories belong to: nobody is on macOS and on Linux, and is not root.
if [ "$me" != nobody ]; then
  refuses "a data directory of another account" "does not belong to nobody" --system nobody "${node[@]}"
fi
# An account whose home is another's has no place of its own for its keys. This `find` says so of the home alone.
mkdir "$work/fakes"
# shellcheck disable=SC2016  # $1 and $@ are the stand-in's own
printf '#!/bin/sh\n[ "$1" = "%s/." ] || exec "%s" "$@"\n' "$home" "$(command -v find)" > "$work/fakes/find"
chmod +x "$work/fakes/find"
odd_path="$work/fakes:$odd_path" refuses "a home that is not the account's" "keeps its keys there" --system "$me" "${node[@]}"
mkdir "$work/keychain"
printf '{\n  "rootKeys" :\n    "keychain"\n}\n' > "$work/keychain/config.json"
refuses "a daemon with the root keys in the keychain" "in the keychain" --system "$me" --path /usr/bin --agency "$work/bin dir/agency" --dir "$work/keychain"

[ "$failures" -eq 0 ] && echo "launchd-plist: ok"
exit "$failures"
