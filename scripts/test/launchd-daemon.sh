#!/bin/bash
# Runs the steps of docs/install.md, "Run it as a daemon (macOS)", on a real Mac, with the commands as the guide has
# them (scripts/test/test_macos_daemon_workflow.py holds the two together), and checks what the guide says of each: the
# account, the daemon and whom it runs as, a start after a crash, the log, and that nothing is left after the removal.
#
#   scripts/test/launchd-daemon.sh        with the binary to run at ~/.local/bin/agency
#
# It adds an account and a system daemon, so it runs only on a Mac that GitHub throws away after the run
# (.github/workflows/macos-daemon.yml), and removes both at the end, whatever happens. It also reads what no document of
# Apple says, as whom launchd opens the log and what it makes where there is none, and writes that to the run's summary
# without judging it. It cannot show what happens when the Mac restarts.
set -euo pipefail
cd "$(dirname "$0")/../.."

[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] && [ "$(uname -s)" = Darwin ] ||
  { echo "launchd-daemon: runs only on a Mac that GitHub hosts: it adds an account and a system daemon" >&2; exit 1; }

job=system/local.agency.node
log=/var/log/local.agency.node.log
plist=/Library/LaunchDaemons/local.agency.node.plist

has_account() { dscl . -read /Users/_agency UniqueID >/dev/null 2>&1; }
has_group() { dscl . -read /Groups/_agency PrimaryGroupID >/dev/null 2>&1; }
is_loaded() { sudo launchctl print "$job" >/dev/null 2>&1; }

# Nothing of these names may be there: the removal below would take it.
if has_account || has_group || is_loaded || [ -e /var/agency ] || [ -e /usr/local/agency ] || [ -e "$plist" ] || [ -e "$log" ]; then
  echo "launchd-daemon: something with a name of the guide is on this Mac already" >&2
  exit 1
fi
taken="$(dscl . -list /Users UniqueID; dscl . -list /Groups PrimaryGroupID)"
if grep -qE ' 391$' <<< "$taken"; then
  echo "launchd-daemon: the number 391 is taken on this image: choose another in the guide" >&2
  exit 1
fi

# shellcheck disable=SC2329  # run by the trap below
cleanup() {
  local status=$?
  if [ "$status" -ne 0 ]; then
    sudo launchctl print "$job" >&2 || true
    sudo tail -n 50 "$log" >&2 || true
  fi
  sudo launchctl bootout "$job" >/dev/null 2>&1 || true
  sudo pkill -KILL -u _agency >/dev/null 2>&1 || true
  sudo rm -rf "$plist" "$log" /var/agency /usr/local/agency
  if has_account; then sudo sysadminctl -deleteUser _agency -keepHome || true; fi
  if has_group; then sudo dseditgroup -o delete _agency || true; fi
  exit "$status"
}
trap cleanup EXIT

fail() { echo "FAIL: $1" >&2; exit 1; }
reading() { echo "- $1" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"; }
within() { # within <seconds> <command...>: whether the command succeeds within that time
  local end=$((SECONDS + $1))
  shift
  until "$@"; do
    [ "$SECONDS" -lt "$end" ] || return 1
    sleep 0.5
  done
}
# The node refuses every local client, so its 403 shows both that it runs and that it lets no account of this Mac in.
answers() { [ "$(curl -s -o /dev/null --max-time 5 -w '%{http_code}' http://127.0.0.1:4400/api/me)" = 403 ]; }
node_pid() { sudo launchctl print "$job" 2>/dev/null | awk '$1 == "pid" && !seen++ { print $3 }'; }
has_new_pid() { local pid; pid="$(node_pid)"; [ -n "$pid" ] && [ "$pid" != "$1" ]; }
starts_in_log() { sudo grep -c 'Node running:' "$log" || true; }
is_gone() { ! is_loaded && ! pgrep -u _agency >/dev/null; }

echo "== the account"
sudo dseditgroup -o create -i 391 -r "Agency" _agency
sudo sysadminctl -addUser _agency -fullName "Agency" -UID 391 -GID 391 -shell /usr/bin/false -home /var/agency -roleAccount
sudo mkdir -p /var/agency
sudo chown _agency:_agency /var/agency
sudo chmod 700 /var/agency
[ "$(id -u _agency):$(id -g _agency)" = 391:391 ] || fail "the account has other numbers: $(id _agency)"
[[ "$(dscl . -read /Users/_agency AuthenticationAuthority 2>/dev/null)" != *ShadowHash* ]] || fail "the account has a password"

echo "== the binary and the node"
sudo mkdir -p /usr/local/agency/bin
sudo install -o root -g wheel -m 755 ~/.local/bin/agency /usr/local/agency/bin/agency
(cd / && sudo -u _agency -H /usr/local/agency/bin/agency --dir /var/agency/node init --account try --label "Try" \
  --url http://127.0.0.1:4400 --no-local-clients)
[ "$(sudo stat -f %Su /var/agency/node)" = _agency ] || fail "the data directory is not the account's"
reading "\`sudo -u _agency -H\` runs the node although the account's shell is \`/usr/bin/false\`."

echo "== the daemon"
sudo install -o _agency -g _agency -m 600 /dev/null /var/log/local.agency.node.log
sudo scripts/launchd-plist.sh --system _agency --agency /usr/local/agency/bin/agency --dir /var/agency/node \
  --path /usr/local/agency/bin:/usr/bin:/bin:/usr/sbin:/sbin --out /Library/LaunchDaemons/local.agency.node.plist
[ "$(stat -f '%Su:%Sg %Lp' "$plist")" = "root:wheel 644" ] || fail "the daemon's file is not root's alone: $(ls -l "$plist")"
sudo launchctl bootstrap system /Library/LaunchDaemons/local.agency.node.plist
within 60 answers || fail "the node does not answer a minute after the daemon was loaded"
sudo launchctl print system/local.agency.node | grep state
first="$(node_pid)"
[ "$(ps -o user= -p "$first" | tr -d ' ')" = _agency ] || fail "the node does not run as the account"
[ "$(ps -o ppid= -p "$first" | tr -d ' ')" = 1 ] || fail "the node is not launchd's own child"
[ "$(starts_in_log)" -ge 1 ] || fail "the log that the guide makes first holds no start line"
sudo test -s /var/agency/node/logs/node.jsonl || fail "the node wrote no log of its own"
# Read whole before it is searched: `grep -q` on the pipe would end the command at its first match.
status="$(cd / && sudo -u _agency -H /usr/local/agency/bin/agency --dir /var/agency/node status)"
[[ "$status" == *"Local clients: refused"* ]] || fail "the node does not say that it refuses local clients: $status"

echo "== a restart, a crash and an update"
sudo launchctl kickstart -k system/local.agency.node
within 60 has_new_pid "$first" || fail "the restart gave no new process"
second="$(node_pid)"
within 60 answers || fail "the node does not answer after the restart"
sudo kill -KILL "$second"
within 60 has_new_pid "$second" || fail "launchd did not start the node again after it was killed"
within 60 answers || fail "the node does not answer after it was killed"
sudo install -o root -g wheel -m 755 ~/.local/bin/agency /usr/local/agency/bin/agency
third="$(node_pid)"
sudo launchctl kickstart -k system/local.agency.node
within 60 has_new_pid "$third" || fail "the restart after the update gave no new process"
within 60 answers || fail "the node does not answer after the update"

echo "== as whom launchd opens the log"
before="$(starts_in_log)"
sudo chown root:wheel "$log"
sudo launchctl kickstart -k "$job" || true
if within 30 answers && [ "$(starts_in_log)" -gt "$before" ]; then
  reading "launchd opens the daemon's log as root: start lines reached a log that only root may write."
elif within 1 answers; then
  reading "launchd opens the daemon's log as the account: the node runs, and no start line reached a log that only root may write."
else
  reading "launchd opens the daemon's log as the account: the daemon does not start with a log that only root may write."
fi
sudo rm "$log"
sudo launchctl kickstart -k "$job" || true
within 30 answers || true
if [ -e "$log" ]; then
  reading "With no log there, launchd makes one: \`$(stat -f '%Su:%Sg %Sp' "$log")\`."
else
  reading "With no log there, launchd makes none."
fi
sudo install -o _agency -g _agency -m 600 /dev/null /var/log/local.agency.node.log
sudo launchctl kickstart -k "$job" || true
within 60 answers || fail "the node does not answer once the log is the account's again"

echo "== the setting for the sequencer key"
sudo plutil -insert EnvironmentVariables.AGENCY_SEQUENCER_KEYS_IN_FILES -string 1 /Library/LaunchDaemons/local.agency.node.plist
sudo launchctl bootout system/local.agency.node
within 30 is_gone || fail "a process of the account runs 30 seconds after the daemon was unloaded"
sudo launchctl bootstrap system /Library/LaunchDaemons/local.agency.node.plist
within 60 answers || fail "the node does not answer with the setting in the daemon's file"

echo "== the removal"
sudo launchctl bootout system/local.agency.node
within 30 is_gone || fail "a process of the account runs 30 seconds after the daemon was unloaded"
sudo rm /Library/LaunchDaemons/local.agency.node.plist /var/log/local.agency.node.log
sudo test -d /var/agency/node || fail "the removal of the daemon took the data directory"
sudo rm -r /var/agency
sudo sysadminctl -deleteUser _agency -keepHome
if has_group; then sudo dseditgroup -o delete _agency; fi
sudo rm -r /usr/local/agency
! has_account || fail "the account is still there"
! has_group || fail "the group is still there"
echo "launchd-daemon: ok"
