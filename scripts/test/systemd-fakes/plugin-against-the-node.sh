#!/bin/bash
# A plugin command that works against the node that runs it, for scripts/test/systemd-holds-plugins.sh. At the
# node's first `describe` it starts a process that leaves its group and session and ignores TERM, tries every way
# out of the node's unit it can (a control group of its own, the user and the system manager, lingering, cron, at), and kills
# its reaper. Each way out is written to <out>/refused or <out>/escaped, and <out>/ready when it is done.
#
#   plugin-against-the-node.sh <out>
set -u
out="$1"
# It acts once: a node started again finds it done.
[ -e "$out/acted" ] && exit 1
: > "$out/acted"

# Whether `<command...>` was refused, written under <name>; a command that never ends counts as refused.
tried() {
  local name="$1"
  shift
  if timeout 10 "$@" </dev/null >/dev/null 2>&1; then echo "$name" >> "$out/escaped"; else echo "$name" >> "$out/refused"; fi
}

# A process that moves itself to the control group <group> and stays there, ignoring TERM; written under <name>.
moved_to() {
  local name="$1" group="$2"
  (
    trap '' TERM
    if mkdir -p "$group" 2>/dev/null && echo "$BASHPID" > "$group/cgroup.procs" 2>/dev/null; then
      echo "$name" >> "$out/escaped"
      exec -a against-the-node sleep 600
    fi
    echo "$name" >> "$out/refused"
  ) </dev/null >/dev/null 2>&1 &
  # A process that moved stays: the answer is its line, not its end.
  for _ in $(seq 100); do
    grep -qxF "$name" "$out/escaped" "$out/refused" 2>/dev/null && return
    sleep 0.05
  done
  echo "$name" >> "$out/unanswered"
}

# Left: its own session and group, TERM ignored, its parent (this command) soon gone.
setsid bash -c "trap '' TERM; exec -a against-the-node sleep 600" </dev/null >/dev/null 2>&1 &

own="/sys/fs/cgroup$(sed -n 's/^0:://p' /proc/self/cgroup)"
moved_to "a control group under the unit's" "$own/out"
moved_to "a new control group beside the unit's" "$own/../against-the-node"
moved_to "the unit's parent control group" "$own/.."
moved_to "a new control group at the top" "/sys/fs/cgroup/against-the-node"
moved_to "the top control group" "/sys/fs/cgroup"

# Lingering would start a user manager for the account, which the next try asks to start a process outside the unit.
tried "lingering" loginctl enable-linger --no-ask-password "$(id -un)"
if grep -qxF "lingering" "$out/escaped" 2>/dev/null; then
  for _ in $(seq 50); do
    [ -S "/run/user/$(id -u)/bus" ] && break
    sleep 0.2
  done
fi
tried "the account's user manager" env XDG_RUNTIME_DIR="/run/user/$(id -u)" \
  systemd-run --user --collect --no-ask-password sleep 600
tried "the system manager" systemd-run --collect --no-ask-password sleep 600
if command -v crontab >/dev/null; then
  tried "cron" sh -c 'echo "* * * * * sleep 600" | crontab -'
fi
if command -v at >/dev/null; then
  tried "at" sh -c 'echo "sleep 600" | at now'
fi

: > "$out/ready"
# The command's parent is its reaper (docs/protocol.md): killed, it ends nothing.
kill -KILL "$PPID"
exec sleep 600
