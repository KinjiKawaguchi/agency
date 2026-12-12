#!/usr/bin/env python3
"""A Claude Code hook (`PreToolUse`, tool `Bash`) that refuses a command which reaches GitHub's endpoint for reviewing a pending deployment.

A run of `apple-testflight.yml` waits on the environment `apple-release` for the owner's review, and only the owner approves it, by hand, on GitHub's web screen (docs/releasing.md).
The agents of this repository act with the owner's GitHub account, so GitHub cannot tell an agent's approval from the owner's: this hook is what keeps the agent's hands off. It reads the
event as JSON on standard input and exits with 2, and a message on standard error, when a command that can reach GitHub (`gh`, `curl`, `python` and the like) names `pending_deployments`, in any case and with
quotes or backslashes inside the name; it exits with 0 for everything else. It guards against a slip, not against a command built to hide the name: the rule of the environment and the owner's
hands are what hold a release back.
"""
from __future__ import annotations

import json
import re
import sys

ENDPOINT = 'pending_deployments'
# What can send a request to GitHub: `gh`, a download tool, a language that opens a connection. A command that only names the endpoint (a `grep` of the docs, a commit message) goes on.
REACHES_GITHUB = re.compile(r'(?<![a-z0-9_.-])(?:gh|curl|wget|http|https|httpie|python3?|node|ruby|perl|php|nc|openssl)(?![a-z0-9_-])')
REFUSAL = ('Refused: an agent never approves or rejects a deployment. The review of a run that waits on the environment `apple-release` is the owner\'s, by hand, on GitHub\'s web screen '
           '(docs/releasing.md). Tell the owner which run waits, with its link.')


def command_of(event: object) -> str | None:
    """The command of a Bash call in the event, or None when the event is for another tool; raises ValueError when a Bash call has no readable command."""
    if not isinstance(event, dict) or event.get('tool_name') != 'Bash':
        return None
    tool_input = event.get('tool_input')
    command = tool_input.get('command') if isinstance(tool_input, dict) else None
    if not isinstance(command, str):
        raise ValueError('a Bash call with no command text')
    return command


def reaches_the_endpoint(command: str) -> bool:
    """Whether the command names the endpoint with a tool that can send it to GitHub, whatever the case and the quotes or backslashes put into the text."""
    plain = ''.join(character for character in command.lower() if character not in '\'"\\`')
    return ENDPOINT in plain and REACHES_GITHUB.search(plain) is not None


def refusal_of(event: object) -> str | None:
    """The message that refuses the call in the event, or None when it may go on. A Bash call whose command cannot be read is refused: it cannot be judged."""
    try:
        command = command_of(event)
    except ValueError:
        return 'Refused: the command of this Bash call could not be read, so it could not be checked against the rule that an agent never reviews a deployment.'
    return REFUSAL if command is not None and reaches_the_endpoint(command) else None


def main() -> int:
    try:
        event = json.load(sys.stdin)
    except ValueError:
        event = {'tool_name': 'Bash'}
    message = refusal_of(event)
    if message:
        print(message, file=sys.stderr)
        return 2
    return 0


if __name__ == '__main__':
    sys.exit(main())
