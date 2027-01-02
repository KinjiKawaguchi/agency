#!/bin/bash
# Writes the launchd job that runs `agency serve` and restarts it if it stops (macOS).
#
#   scripts/launchd-plist.sh --agency <agency binary> --dir <data directory> --out <plist> [--label <label>] [--path <PATH>]
#   sudo scripts/launchd-plist.sh --system <account> --path <PATH> --agency <agency binary> --dir <data directory> --out <plist> [--label <label>]
#
# Without --system it writes an agent, which runs at login as whoever logs in; load it with
# `launchctl bootstrap gui/$(id -u) <plist>`. With --system it writes a daemon, which runs the node as <account>, an
# account that is not root, when the Mac starts and with nobody signed in; docs/install.md, "Run it as a daemon", says
# how to make the account and load it. This script only writes the file.
#
# The job runs with the PATH that --path gives. An agent without it gets the PATH of the shell that runs this script, so
# the team runtime finds the same tools as your terminal does. A daemon must be given one, since whoever may write a
# folder on it, or the binary, decides what runs as the account: the script warns of each that somebody other than root
# may write. As root, the script looks for its own programs in the system's directories and never on that PATH.
#
# What an agent prints at start and a crash go to <data directory>/logs/serve.log. What a daemon prints
# goes to /var/log/<label>.log: launchd opens that file before the node runs, and if it does so as root, a link in a
# directory the account can write would lead it to a file the account may not write. The node's own log is
# <data directory>/logs/node.jsonl.
set -euo pipefail

usage() {
  echo "usage: $0 --agency <agency binary> --dir <data directory> --out <plist> [--label <label>] [--path <PATH>] [--system <account>]" >&2
  exit 2
}

agency="" dir="" out="" label="local.agency.node" account="" is_system=false path="$PATH" has_path=false
if [ "$EUID" -eq 0 ]; then PATH=/usr/bin:/bin:/usr/sbin:/sbin; fi
while [ $# -gt 0 ]; do
  case "$1" in
    --agency) agency="${2:-}"; shift 2 ;;
    --dir) dir="${2:-}"; shift 2 ;;
    --out) out="${2:-}"; shift 2 ;;
    --label) label="${2:-}"; shift 2 ;;
    --path) path="${2:-}"; has_path=true; shift 2 ;;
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
  $has_path && [ -n "$path" ] || refuse "--system needs --path: the PATH of the daemon, with folders that only root may write"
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

  # open_folder <absolute path>: the folder, this one or one above it, that somebody other than root may write; nothing
  # when there is none. Whoever may write a folder above can put another in its place.
  open_folder() {
    local folder="$1"
    while true; do
      if [ -n "$(find "$folder/." -maxdepth 0 \( ! -user root -o -perm -020 -o -perm -002 \) 2>/dev/null)" ]; then
        printf '%s' "$folder"
        return
      fi
      [ "$folder" != / ] || return 0
      folder="$(dirname "$folder")"
    done
  }
  warn_if_open() { # warn_if_open <what it is> <folder>
    local open
    case "$2" in
      /*) ;;
      *) echo "warning: $1 \"$2\" is no absolute path: the daemon looks for it in its data directory, which $account may write" >&2; return ;;
    esac
    open="$(open_folder "$2")"
    # Where the path goes through a link, the folders it leads to count too.
    if [ -z "$open" ] && [ -d "$2" ]; then open="$(open_folder "$(absolute_dir "$2")")"; fi
    [ -z "$open" ] || echo "warning: $1 $2: somebody other than root may write $open, and so decide what runs as $account" >&2
  }
  rest="$path:"
  while [ -n "$rest" ]; do
    warn_if_open "the folder on the daemon's PATH" "${rest%%:*}"
    rest="${rest#*:}"
  done
  warn_if_open "the folder of the node's binary" "$(dirname "$agency")"
  if [ -n "$(find -L "$agency" -maxdepth 0 \( ! -user root -o -perm -020 -o -perm -002 \))" ]; then
    echo "warning: somebody other than root may write $agency, and so decide what runs as $account" >&2
  fi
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
plutil -insert EnvironmentVariables.PATH -string "$path" "$out"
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
