#!/bin/bash
# Writes the launchd job that runs `agency serve` and restarts it if it stops (macOS).
#
#   scripts/launchd-plist.sh --agency <agency binary> --dir <data directory> --out <plist> [--label <label>] [--system <account>]
#
# Without --system it writes an agent, which runs at login as whoever logs in; load it with
# `launchctl bootstrap gui/$(id -u) <plist>`. With --system it writes a daemon, which runs the node as <account>, an
# account that is not root, when the Mac starts and with nobody signed in; docs/install.md, "Run it as a daemon", says
# how to make the account and load it. This script only writes the file.
#
# The job runs with the PATH of the shell that runs this script, so the team runtime finds the same tools as your
# terminal does. What an agent prints at start and a crash go to <data directory>/logs/serve.log. What a daemon prints
# goes to /var/log/<label>.log: launchd opens that file before the node runs, and if it does so as root, a link in a
# directory the account can write would lead it to a file the account may not write. The node's own log is
# <data directory>/logs/node.jsonl.
set -euo pipefail

usage() {
  echo "usage: $0 --agency <agency binary> --dir <data directory> --out <plist> [--label <label>] [--system <account>]" >&2
  exit 2
}

agency="" dir="" out="" label="local.agency.node" account="" is_system=false
while [ $# -gt 0 ]; do
  case "$1" in
    --agency) agency="${2:-}"; shift 2 ;;
    --dir) dir="${2:-}"; shift 2 ;;
    --out) out="${2:-}"; shift 2 ;;
    --label) label="${2:-}"; shift 2 ;;
    --system) account="${2:-}"; is_system=true; shift 2 ;;
    *) usage ;;
  esac
done
[ -n "$agency" ] && [ -n "$dir" ] && [ -n "$out" ] || usage

refuse() { echo "$1" >&2; exit 1; }

# The account of a daemon: one that exists and is not root. Its name is one the shell can look up the home of.
if $is_system; then
  [[ "$account" =~ ^[a-z_][a-z0-9_-]{0,30}$ ]] || refuse "--system takes the name of an account ([a-z_][a-z0-9_-], at most 31 characters)"
  uid="$(id -u "$account" 2>/dev/null)" || refuse "there is no account $account"
  [ "$uid" != 0 ] || refuse "$account is root: the node must run as an account that is not"
  [[ "$label" =~ ^[A-Za-z0-9][A-Za-z0-9._-]*$ ]] || refuse "the label names the daemon's log in /var/log: only letters, digits, '.', '_' and '-'"
fi

# launchd starts the job in `/`, so every path in the file is absolute.
absolute_dir() { (cd "$1" && pwd -P); }
[ -x "$agency" ] || refuse "$agency is not an executable file"
[ -f "$dir/config.json" ] || refuse "$dir has no config.json; run \`agency --dir $dir init\` first"
agency="$(absolute_dir "$(dirname "$agency")")/$(basename "$agency")"
dir="$(absolute_dir "$dir")"
if $is_system; then
  # `/.` looks at the directory itself where the path is a link to it, as /var is.
  is_the_accounts() { [ -n "$(find "$1/." -maxdepth 0 -type d -user "$account" 2>/dev/null)" ]; }
  is_the_accounts "$dir" || refuse "$dir does not belong to $account: run \`agency --dir $dir init\` as $account"
  # The node keeps its keys under the home, outside the data directory.
  home="$(eval "echo ~$account")"
  is_the_accounts "$home" || refuse "the home of $account ($home) is not a directory of its own: the node keeps its keys there"
  # The keychain asks the person at the screen each time, and nobody is there for this account.
  if [[ "$(tr -d '[:space:]' < "$dir/config.json")" == *'"rootKeys":"keychain"'* ]]; then
    refuse "$dir/config.json keeps the root keys in the keychain, which an account that nobody signs in to has not"
  fi
  log="/var/log/$label.log"
else
  mkdir -p "$dir/logs"
  log="$dir/logs/serve.log"
fi
mkdir -p "$(dirname "$out")"

# plutil writes the XML, so no value needs escaping here.
plutil -create xml1 "$out"
plutil -insert Label -string "$label" "$out"
plutil -insert ProgramArguments -array "$out"
for argument in "$agency" --dir "$dir" serve; do
  plutil -insert ProgramArguments -string "$argument" -append "$out"
done
plutil -insert EnvironmentVariables -dictionary "$out"
plutil -insert EnvironmentVariables.PATH -string "$PATH" "$out"
if $is_system; then
  plutil -insert UserName -string "$account" "$out"
  plutil -insert EnvironmentVariables.HOME -string "$home" "$out"
fi
plutil -insert WorkingDirectory -string "$dir" "$out"
plutil -insert RunAtLoad -bool YES "$out"
plutil -insert KeepAlive -bool YES "$out"
plutil -insert ThrottleInterval -integer 10 "$out"
plutil -insert StandardOutPath -string "$log" "$out"
plutil -insert StandardErrorPath -string "$log" "$out"
plutil -lint "$out" >/dev/null
# launchd loads no daemon that anyone but its owner may write.
if $is_system; then chmod 644 "$out"; fi

echo "Wrote $out (label $label, log $log)"
