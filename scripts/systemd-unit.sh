#!/bin/bash
# Writes a systemd unit that runs `agency serve` and starts it again if it stops (Linux).
#
#   scripts/systemd-unit.sh --agency <agency binary> --dir <data directory> --out <unit file> [--system <account>]
#
# Without --system it writes a user unit, for the user manager of the account that runs it. With --system it
# writes a unit for the system manager that runs the node as <account>, an account that is not root, with
# NoNewPrivileges and no way to the system bus: no process of the unit can then leave it, so every process a plugin's command starts ends
# when the node ends, whatever the command does (docs/protocol.md, "How a command is run"; docs/install.md,
# "Run it as a system unit"). A user unit does not give that: the account owns its user manager's control
# groups, and a process can move to one of its own.
#
# The unit runs with the PATH of the shell that runs this script, so the team runtime finds the same
# tools as your terminal does (a systemd user service otherwise gets a short default PATH). What a user unit
# prints at start and a crash go to <data directory>/logs/serve.log. What a system unit prints goes to the
# journal: systemd opens an output file as root, so a system unit names no file in a directory the account can
# write, where the account could put a link to a file it may not write. The node's own log is
# <data directory>/logs/node.jsonl, which the node makes as its account. The unit holds the node and everything it starts (team runtimes and
# plugins) to 4096 tasks (TasksMax), the one bound on the number of processes: a plugin's command has none
# of its own. When the node ends, systemd sends TERM to what is left in the unit and KILL 10 seconds later
# (TimeoutStopSec). This script only writes the file; docs/install.md says how to load it and, for a user
# unit, how to keep it running after you log out.
set -euo pipefail

usage() {
  echo "usage: $0 --agency <agency binary> --dir <data directory> --out <unit file> [--system <account>]" >&2
  exit 2
}

agency="" dir="" out="" account="" is_system=false
while [ $# -gt 0 ]; do
  case "$1" in
    --agency) agency="${2:-}"; shift 2 ;;
    --dir) dir="${2:-}"; shift 2 ;;
    --out) out="${2:-}"; shift 2 ;;
    --system) account="${2:-}"; is_system=true; shift 2 ;;
    *) usage ;;
  esac
done
[ -n "$agency" ] && [ -n "$dir" ] && [ -n "$out" ] || usage

# The account of a system unit: a name systemd takes as it is, of an account that exists and is not root (root can
# move a process out of the unit's control group).
if $is_system; then
  [[ "$account" =~ ^[a-z_][a-z0-9_-]{0,30}$ ]] || { echo "--system takes the name of an account ([a-z_][a-z0-9_-], at most 31 characters)" >&2; exit 1; }
  uid="$(id -u "$account" 2>/dev/null)" || { echo "there is no account $account" >&2; exit 1; }
  [ "$uid" != 0 ] || { echo "$account is root: the node must run as an account that is not" >&2; exit 1; }
fi

# The unit starts the node in the data directory, so every path in the file is absolute.
absolute_dir() { (cd "$1" && pwd -P); }
[ -x "$agency" ] || { echo "$agency is not an executable file" >&2; exit 1; }
[ -f "$dir/config.json" ] || { echo "$dir has no config.json; run \`agency --dir $dir init\` first" >&2; exit 1; }
agency="$(absolute_dir "$(dirname "$agency")")/$(basename "$agency")"
dir="$(absolute_dir "$dir")"
# The node of a system unit writes its data directory as the account, so the directory must be the account's.
if $is_system; then
  [ "$(stat -c %u "$dir")" = "$uid" ] || { echo "$dir does not belong to $account: run \`agency --dir $dir init\` as $account" >&2; exit 1; }
else
  mkdir -p "$dir/logs"
fi
mkdir -p "$(dirname "$out")"
log="$dir/logs/serve.log"

# A newline would end the line it is in.
for value in "$agency" "$dir" "$PATH"; do
  case "$value" in *$'\n'*) echo "a path with a line break cannot go in a unit" >&2; exit 1 ;; esac
done

# systemd reads `%` as the start of a specifier everywhere in a unit and `$` as a variable in a command
# line; a double-quoted word keeps its spaces, with `\` and `"` escaped.
specifiers() { printf '%s' "${1//%/%%}"; }
word() {
  local text
  text="${1//\\/\\\\}"
  text="${text//\"/\\\"}"
  text="${text//\$/\$\$}"
  printf '"%s"' "$(specifiers "$text")"
}
assignment() {
  local text
  text="${1//\\/\\\\}"
  text="${text//\"/\\\"}"
  printf '"%s"' "$(specifiers "$text")"
}

temporary="$out.tmp.$$"
trap 'rm -f "$temporary"' EXIT
{
  echo "[Unit]"
  echo "Description=Agency node"
  echo
  echo "[Service]"
  echo "ExecStart=$(word "$agency") --dir $(word "$dir") serve"
  echo "WorkingDirectory=$(specifiers "$dir")"
  echo "Environment=$(assignment "PATH=$PATH")"
  echo "Restart=always"
  echo "RestartSec=10"
  echo "TasksMax=4096"
  echo "KillMode=control-group"
  echo "TimeoutStopSec=10"
  if $is_system; then
    echo "User=$account"
    echo "NoNewPrivileges=yes"
    # No process of the unit reaches the system bus, so none can ask a service for a process outside the unit:
    # not logind to turn on lingering for the account (which starts its user manager), not the system manager.
    echo "InaccessiblePaths=/run/dbus/system_bus_socket"
  else
    echo "StandardOutput=append:$(specifiers "$log")"
    echo "StandardError=append:$(specifiers "$log")"
  fi
  echo
  echo "[Install]"
  if $is_system; then echo "WantedBy=multi-user.target"; else echo "WantedBy=default.target"; fi
} > "$temporary"
mv "$temporary" "$out"
trap - EXIT

if $is_system; then echo "Wrote $out (log: journalctl -u $(basename "$out"))"; else echo "Wrote $out (log $log)"; fi
