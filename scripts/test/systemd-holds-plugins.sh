#!/bin/bash
# Tests that a plugin's command ends when the node ends, whatever the command does, when the node runs as the
# system unit `scripts/systemd-unit.sh --system` writes (docs/protocol.md, "How a command is run"). The node
# (AGENCY_BIN) runs as an account made for the test; its one plugin (systemd-fakes/plugin-against-the-node.sh)
# leaves its group and session, ignores TERM, tries every way out of the unit, and kills its reaper. The test
# checks that every way out was refused, kills the node, and checks that no process of the account is left
# within the unit's stop timeout and a margin.
#
#   sudo AGENCY_BIN=<agency binary> scripts/test/systemd-holds-plugins.sh
#
# Needs root and systemd as the system manager: it adds an account and a unit, and removes both.
set -euo pipefail
cd "$(dirname "$0")/../.."

agency="${AGENCY_BIN:?AGENCY_BIN names the agency binary to run}"
[ "$(id -u)" = 0 ] || { echo "systemd-holds-plugins: needs root (it adds an account and a system unit)" >&2; exit 1; }
[ -d /run/systemd/system ] || { echo "systemd-holds-plugins: needs systemd as the system manager" >&2; exit 1; }

account="agency-against"
unit="agency-against-test.service"
unit_file="/etc/systemd/system/$unit"
port=47231
# The unit's TimeoutStopSec, and a margin for a loaded machine.
gone_within=20

work="$(mktemp -d /var/tmp/agency-against.XXXXXX)"
# shellcheck disable=SC2329  # run by the trap below
cleanup() {
  systemctl stop "$unit" >/dev/null 2>&1 || true
  systemctl reset-failed "$unit" >/dev/null 2>&1 || true
  rm -rf "$unit_file" "$unit_file.d"
  systemctl daemon-reload || true
  if id -u "$account" >/dev/null 2>&1; then
    loginctl disable-linger "$account" >/dev/null 2>&1 || true
    systemctl stop "user@$(id -u "$account").service" >/dev/null 2>&1 || true
    pkill -KILL -u "$account" || true
    crontab -r -u "$account" >/dev/null 2>&1 || true
    userdel "$account" || true
  fi
  rm -rf "$work"
}
trap cleanup EXIT

failures=0
fail() { echo "FAIL: $1" >&2; failures=$((failures + 1)); }
show_the_node() {
  journalctl -u "$unit" --no-pager -n 50 >&2 || true
}

# The account owns nothing but the node's data and the plugin's notes, and cannot log in.
useradd --system --home-dir "$work/data" --no-create-home --shell /usr/sbin/nologin "$account"
chmod 755 "$work"
install -d -o "$account" -g "$account" "$work/data" "$work/out"
# Copies the account can read whatever the directories above the originals let it.
install -m 755 "$agency" "$work/agency"
install -m 755 scripts/test/systemd-fakes/plugin-against-the-node.sh "$work/plugin.sh"

as_the_account() { runuser -u "$account" -- env HOME="$work/data" "$@"; }
as_the_account "$work/agency" init --dir "$work/data" --account against --label Against \
  --url "http://127.0.0.1:$port" --listen "127.0.0.1:$port" >/dev/null
as_the_account python3 -I - "$work/data/config.json" "$work/plugin.sh" "$work/out" <<'EOF'
import json, sys
path, command, out = sys.argv[1:]
with open(path) as file:
    config = json.load(file)
config['plugins'] = [{'id': 'against', 'label': 'Against the node', 'reads': 'Nothing: it works against the node that runs it',
                      'command': [command, out]}]
with open(path, 'w') as file:
    json.dump(config, file, indent=2)
EOF

scripts/systemd-unit.sh --system "$account" --agency "$work/agency" --dir "$work/data" --out "$unit_file" >/dev/null
# The node is not started again: a node started again would run the plugin again, and its own processes are the
# account's too. The unit is otherwise as written.
mkdir -p "$unit_file.d"
printf '[Service]\nRestart=no\n' > "$unit_file.d/once.conf"
systemctl daemon-reload
systemctl start "$unit"

for _ in $(seq 600); do
  [ -e "$work/out/ready" ] && break
  sleep 0.1
done
if [ ! -e "$work/out/ready" ]; then
  echo "FAIL: the node did not run its plugin within 60 seconds" >&2
  show_the_node
  exit 1
fi

# Every way out was refused, and each was tried.
if [ -s "$work/out/escaped" ]; then
  while IFS= read -r way; do fail "the command got out of the unit through $way"; done < "$work/out/escaped"
fi
if [ -s "$work/out/unanswered" ]; then
  while IFS= read -r way; do fail "the command did not say whether $way refused it"; done < "$work/out/unanswered"
fi
for way in "a control group under the unit's" "a new control group beside the unit's" "the unit's parent control group" \
  "a new control group at the top" "the top control group" "the account's user manager" "the system manager" "lingering"; do
  grep -qxF "$way" "$work/out/refused" "$work/out/escaped" 2>/dev/null || fail "the command did not try $way"
done

# Lingering is off for the account, whatever loginctl answered.
[ ! -e "/var/lib/systemd/linger/$account" ] || fail "lingering is on for the account"

# What the command left behind still runs: it outlived its reaper, and only the unit holds it.
pgrep -u "$account" -f '^against-the-node' >/dev/null || fail "no process the command left runs once its reaper is gone"

systemctl kill --kill-whom=main --signal=SIGKILL "$unit"
ended="$(date +%s)"
while pgrep -u "$account" >/dev/null && [ $(($(date +%s) - ended)) -lt "$gone_within" ]; do
  sleep 0.2
done
if pgrep -u "$account" >/dev/null; then
  fail "processes of the account run ${gone_within} seconds after the node ended:"
  ps -o pid,stat,cgroup,args -u "$account" >&2 || true
fi

[ "$failures" -eq 0 ] && echo "systemd-holds-plugins: ok"
exit "$failures"
