#!/bin/bash
# Tests scripts/systemd-unit.sh: the unit it writes keeps paths with spaces and with characters that
# systemd reads specially (`%`, `$`, `"`, `\`) as they are, and a system unit (--system) runs the node as
# its account without new privileges and has systemd open no file for it. On a machine with systemd, it also asks `systemd-analyze` to verify
# both units. scripts/test/systemd-holds-plugins.sh runs a node in a system unit, as root.
set -euo pipefail
cd "$(dirname "$0")/../.."

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0
check() { # check <description> <expected line> <file>
  if ! grep -qxF -- "$2" "$3"; then
    echo "FAIL: $1" >&2; echo "  expected: $2" >&2; echo "  in:" >&2; sed 's/^/    /' "$3" >&2
    failures=$((failures + 1))
  fi
}

# A data directory and a binary whose names need quoting.
data="$work/data dir 100%"
mkdir -p "$data" "$work/bin dir"
echo '{}' > "$data/config.json"
printf '#!/bin/sh\nexit 0\n' > "$work/bin dir/agency"
chmod +x "$work/bin dir/agency"
real_data="$(cd "$data" && pwd -P)"
real_bin="$(cd "$work/bin dir" && pwd -P)/agency"

# shellcheck disable=SC2016  # the $ is meant literally: systemd must not expand it
odd_path='/usr/bin:/bin:/opt/my tools/bin:/opt/100%/bin:/opt/$HOME/bin'
PATH="$odd_path" scripts/systemd-unit.sh --agency "$work/bin dir/agency" --dir "$data" --out "$work/out/agency-node.service" >/dev/null
unit="$work/out/agency-node.service"

check "the command line quotes both paths and doubles %" \
  "ExecStart=\"${real_bin//%/%%}\" --dir \"${real_data//%/%%}\" serve" "$unit"
check "the working directory is the data directory, with % doubled" "WorkingDirectory=${real_data//%/%%}" "$unit"
# shellcheck disable=SC2016
check "the PATH is the PATH of the shell, with % doubled and spaces kept" \
  'Environment="PATH=/usr/bin:/bin:/opt/my tools/bin:/opt/100%%/bin:/opt/$HOME/bin"' "$unit"
check "the log goes to the data directory" "StandardOutput=append:${real_data//%/%%}/logs/serve.log" "$unit"
check "it restarts" "Restart=always" "$unit"
check "the node and what it starts have at most 4096 tasks" "TasksMax=4096" "$unit"
check "every process of the unit ends with the node" "KillMode=control-group" "$unit"
check "what ignores TERM is killed 10 seconds after the node ends" "TimeoutStopSec=10" "$unit"
check "it starts with the user manager" "WantedBy=default.target" "$unit"
if grep -q '^User=\|^NoNewPrivileges=\|^InaccessiblePaths=' "$unit"; then
  echo "FAIL: a user unit names an account or new privileges" >&2; failures=$((failures + 1))
fi
[ -d "$real_data/logs" ] || { echo "FAIL: the logs directory was not made" >&2; failures=$((failures + 1)); }

# A name with a double quote and a backslash, and `$` on the command line (doubled).
quoted="$work/q\"u\\o\$te"
mkdir -p "$quoted"
echo '{}' > "$quoted/config.json"
scripts/systemd-unit.sh --agency "$work/bin dir/agency" --dir "$quoted" --out "$work/quoted.service" >/dev/null
real_quoted="$(cd "$quoted" && pwd -P)"
escaped="${real_quoted//\\/\\\\}"; escaped="${escaped//\"/\\\"}"; escaped="${escaped//\$/\$\$}"
check "a quote, a backslash and a dollar sign are escaped" "ExecStart=\"${real_bin}\" --dir \"${escaped}\" serve" "$work/quoted.service"

# A system unit, for the account that runs this test (the one account that is surely not root and owns the
# data directory here).
me="$(id -un)"
scripts/systemd-unit.sh --system "$me" --agency "$work/bin dir/agency" --dir "$data" --out "$work/system.service" >/dev/null
check "a system unit runs the node as its account" "User=$me" "$work/system.service"
check "no process of a system unit gains privileges" "NoNewPrivileges=yes" "$work/system.service"
check "no process of a system unit reaches the system bus" "InaccessiblePaths=/run/dbus/system_bus_socket" "$work/system.service"
check "every process of a system unit ends with the node" "KillMode=control-group" "$work/system.service"
check "what ignores TERM in a system unit is killed 10 seconds after the node ends" "TimeoutStopSec=10" "$work/system.service"
check "a system unit starts at boot" "WantedBy=multi-user.target" "$work/system.service"
# systemd opens an output file as root: in a directory the account can write, the account could put a link there
# to a file it may not write. What a system unit prints goes to the journal.
if grep -q '^StandardOutput=\|^StandardError=\|^StandardInput=' "$work/system.service"; then
  echo "FAIL: a system unit has systemd open a file for the node" >&2; failures=$((failures + 1))
fi
for account in root 'Bad Name' "no-such-account-$$" ''; do
  if scripts/systemd-unit.sh --system "$account" --agency "$work/bin dir/agency" --dir "$data" --out "$work/x.service" 2>/dev/null; then
    echo "FAIL: --system $account was accepted" >&2; failures=$((failures + 1))
  fi
done

# It refuses what it cannot write a unit for.
if scripts/systemd-unit.sh --agency "$work/missing" --dir "$data" --out "$work/x.service" 2>/dev/null; then
  echo "FAIL: a binary that is not there was accepted" >&2; failures=$((failures + 1))
fi
mkdir "$work/empty"
if scripts/systemd-unit.sh --agency "$work/bin dir/agency" --dir "$work/empty" --out "$work/x.service" 2>/dev/null; then
  echo "FAIL: a data directory without config.json was accepted" >&2; failures=$((failures + 1))
fi
if PATH=$'/usr/bin\n/x' scripts/systemd-unit.sh --agency "$work/bin dir/agency" --dir "$data" --out "$work/x.service" 2>/dev/null; then
  echo "FAIL: a PATH with a line break was accepted" >&2; failures=$((failures + 1))
fi

if command -v systemd-analyze >/dev/null 2>&1; then
  plain="$work/plain"
  mkdir -p "$plain/data"
  echo '{}' > "$plain/data/config.json"
  cp "$work/bin dir/agency" "$plain/agency"
  scripts/systemd-unit.sh --agency "$plain/agency" --dir "$plain/data" --out "$plain/agency-node.service" >/dev/null
  # systemd-analyze --user needs a runtime directory of its own: a login session has one, a container does not.
  if [ -z "${XDG_RUNTIME_DIR:-}" ]; then XDG_RUNTIME_DIR="$work/runtime"; mkdir "$XDG_RUNTIME_DIR"; chmod 700 "$XDG_RUNTIME_DIR"; export XDG_RUNTIME_DIR; fi
  systemd-analyze --user verify "$plain/agency-node.service" || { echo "FAIL: systemd-analyze refused the unit" >&2; failures=$((failures + 1)); }
  scripts/systemd-unit.sh --system "$me" --agency "$plain/agency" --dir "$plain/data" --out "$plain/agency-system.service" >/dev/null
  systemd-analyze verify "$plain/agency-system.service" || { echo "FAIL: systemd-analyze refused the system unit" >&2; failures=$((failures + 1)); }
fi

[ "$failures" -eq 0 ] && echo "systemd-unit: ok"
exit "$failures"
