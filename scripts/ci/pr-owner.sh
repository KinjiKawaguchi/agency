#!/usr/bin/env bash
# Prints the agent that owns a pull request: the name on the first owner line of its body. The check of the pull
# request (check-pr-owner.sh) and the merge daemon, which tells the owner when it takes a pull request out of the
# queue, both read the owner through this script, so they cannot disagree about who it is.
#
#   PR_BODY='...' scripts/ci/pr-owner.sh      prints the name and exits 0, or prints nothing and exits 1
#
# The body is text anyone can write: it comes in the environment, never on a command line.
#
# An owner line starts at the first character of a line: `Owner: <name>`, `Owner of this change: <name>`, or
# `Author: <name>`, in any case. The name is the letters, digits, `_` and `-` that follow; whatever comes after
# it on the line is not read. A line that does not name anyone (the template's `Owner: <agent name>`) is passed
# over. A line inside a code fence or an HTML comment is not an owner line, nor is a quoted one (it starts
# with `>`). The first owner line of the body counts.
set -euo pipefail
export LC_ALL=C
# The awk is whichever the machine has (mawk on Debian and Ubuntu, gawk, busybox): the program uses no interval expression (`{0,3}`), which mawk cannot compile.

printf '%s\n' "${PR_BODY-}" | awk '
  in_comment { if (index($0, "-->") > 0) in_comment = 0; next }
  /^ ? ? ?(```|~~~)/ { fenced = !fenced; next }
  fenced { next }
  index($0, "<!--") > 0 { rest = substr($0, index($0, "<!--") + 4); if (index(rest, "-->") == 0) in_comment = 1; next }
  tolower($0) ~ /^(owner( of this change)?|author):[ \t]*[a-z0-9_-]/ {
    name = $0; sub(/^[^:]*:[ \t]*/, "", name); match(name, /^[A-Za-z0-9_-]+/)
    print substr(name, 1, RLENGTH); found = 1; exit
  }
  END { exit !found }'
