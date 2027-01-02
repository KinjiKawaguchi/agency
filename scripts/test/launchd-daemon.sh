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
# The guide's two lookups of the number: they print nothing while it is free.
users_with_number() { dscl . -search /Users UniqueID 475; }
groups_with_number() { dscl . -search /Groups PrimaryGroupID 475; }

# Nothing of these names may be there: the removal below would take it.
if has_account || has_group || is_loaded || [ -e /var/agency ] || [ -e /usr/local/agency ] || [ -e "$plist" ] || [ -e "$log" ]; then
  echo "launchd-daemon: something with a name of the guide is on this Mac already" >&2
  exit 1
fi
taken="$(users_with_number || true; groups_with_number || true)"
if [ -n "$taken" ]; then
  echo "launchd-daemon: the number 475 is taken on this image: choose another in the guide: $taken" >&2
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
is_gone() { ! is_loaded && ! ps -p "$1" >/dev/null; } # is_gone <pid>: the daemon is unloaded, and its node has ended
runs_nothing() { ! pgrep -u _agency >/dev/null; }
leftover_runs() { pgrep -u _agency -x sleep >/dev/null; }
# What macOS keeps of the account under a name; nothing where it keeps nothing.
attribute() {
  local value
  value="$(sudo dscl . -read /Users/_agency "$1" 2>/dev/null || true)"
  if [[ "$value" == *"$1:"* ]]; then printf '%s' "${value#*"$1":}"; fi
}
takes_password() { dscl . -authonly _agency "$1" </dev/null >/dev/null 2>&1; }
# Which kinds of entry macOS keeps for the account's password, never what is in them: on one line, with its three names.
password_entries() {
  local marker authorities hash
  authorities="$(attribute AuthenticationAuthority | grep -oE ';[A-Za-z0-9]+;' | tr -d '\n' || true)"
  case "$(attribute Password)" in
    "") marker="none" ;;
    " *") marker="*" ;;
    " ********") marker="********" ;;
    *) marker="another value" ;;
  esac
  if [ -n "$(attribute dsAttrTypeNative:ShadowHashData)" ]; then hash="there"; else hash="none"; fi
  echo "Password: $marker, AuthenticationAuthority: ${authorities:-none}, ShadowHashData: $hash"
}

echo "== the account"
range="$(sysadminctl -help 2>&1 | tail -n 1 || true)"
[[ "$range" == *450-499* ]] || fail "the last line of \`sysadminctl -help\` does not name the range of the guide: $range"
sudo dseditgroup -o create -i 475 -r "Agency" _agency
sudo sysadminctl -addUser _agency -fullName "Agency" -UID 475 -GID 475 -roleAccount
sudo dscl . -create /Users/_agency NFSHomeDirectory /var/agency
# Without this, a refusal further down would say nothing: `dscl` has to tell one password from another.
! takes_password "not its password" || fail "macOS takes any password for the account: the check of its password says nothing"
if takes_password ""; then empty="takes"; else empty="refuses"; fi
reading "As \`sysadminctl\` makes the account, macOS $empty an empty password for it: \`$(password_entries)\`."
sudo dscl . -delete /Users/_agency AuthenticationAuthority
sudo dscl . -delete /Users/_agency dsAttrTypeNative:ShadowHashData
sudo dscl . -delete /Users/_agency dsAttrTypeNative:KerberosKeys
sudo dscl . -delete /Users/_agency dsAttrTypeNative:HeimdalSRPKey
sudo dscl . -create /Users/_agency Password '*'
sudo mkdir -p /var/agency
sudo chown _agency:_agency /var/agency
sudo chmod 700 /var/agency
[ "$(id -u _agency):$(id -g _agency)" = 475:475 ] || fail "the account has other numbers: $(id _agency)"
[[ "$(users_with_number)" == *_agency* ]] || fail "the guide's lookup of the number does not find the account that has it"
[[ "$(groups_with_number)" == *_agency* ]] || fail "the guide's lookup of the number does not find the group that has it"
home="$(cd / && sudo -u _agency -H /usr/bin/printenv HOME)"
[ "$home" = /var/agency ] || fail "the home of the account is $home"
shell="$(attribute UserShell)"
[ "${shell# }" = /usr/bin/false ] || fail "the login shell of the account is$shell"

echo "== the account takes no password"
entries="$(password_entries)"
reading "After the guide's steps: \`$entries\`."
kerberos="$(sudo dscl . -read /Users/_agency | grep -oE '^[A-Za-z:_]*(Kerberos|SRP)[A-Za-z]*' | tr '\n' ' ' || true)"
reading "Entries for Kerberos that macOS still keeps of the account: ${kerberos:-none}."
[ -z "$kerberos" ] || fail "the account still has keys made from a password: $kerberos"
[ "$entries" = "Password: *, AuthenticationAuthority: none, ShadowHashData: none" ] || fail "the account has a password: $entries"
! takes_password "" || fail "the account takes an empty password"
! takes_password "not its password" || fail "the account takes a password"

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
if within 30 answers; then runs="runs"; else runs="does not start"; fi
if [ -e "$log" ]; then
  reading "With no log there, launchd makes one (\`$(stat -f '%Su:%Sg %Sp' "$log")\`), and the daemon $runs."
else
  reading "With no log there, launchd makes none, and the daemon $runs."
fi
sudo install -o _agency -g _agency -m 600 /dev/null /var/log/local.agency.node.log
sudo launchctl kickstart -k "$job" || true
within 60 answers || fail "the node does not answer once the log is the account's again"

echo "== the setting for the sequencer key"
fourth="$(node_pid)"
sudo plutil -insert EnvironmentVariables.AGENCY_SEQUENCER_KEYS_IN_FILES -string 1 /Library/LaunchDaemons/local.agency.node.plist
sudo launchctl bootout system/local.agency.node
within 30 is_gone "$fourth" || fail "the node runs 30 seconds after the daemon was unloaded"
left="$(pgrep -l -u _agency | tr '\n' ' ' || true)"
reading "Once the daemon is unloaded, what still runs as the account: ${left:-nothing}."
sudo launchctl bootstrap system /Library/LaunchDaemons/local.agency.node.plist
within 60 answers || fail "the node does not answer with the setting in the daemon's file"

echo "== the removal"
# It stands for a process that a plugin moved out of the node's group: the daemon does not end it, the removal does.
(cd / && sudo -u _agency -H /bin/sleep 600) &
within 10 leftover_runs || fail "no process of the account was started beside the node"
last="$(node_pid)"
sudo launchctl bootout system/local.agency.node
within 30 is_gone "$last" || fail "the node runs 30 seconds after the daemon was unloaded"
sudo rm /Library/LaunchDaemons/local.agency.node.plist /var/log/local.agency.node.log
sudo test -d /var/agency/node || fail "the removal of the daemon took the data directory"
leftover_runs || fail "the process beside the node ended before the removal reached it"
sudo pkill -KILL -u _agency
within 10 runs_nothing || fail "a process of the account outlives the removal: $(pgrep -l -u _agency)"
sudo rm -r /var/agency /usr/local/agency
sudo sysadminctl -deleteUser _agency -keepHome
! has_account || fail "the account is still there"
! has_group || fail "the group is still there"
echo "launchd-daemon: ok"
