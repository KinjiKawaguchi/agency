#!/usr/bin/env python3
"""A Claude Code hook (`PreToolUse`, the tool `Bash` and every MCP tool) that refuses a call which would review a pending deployment or change a repository environment.

A run of `apple-testflight.yml` waits on the environment `apple-release` for the owner's review, and only the owner approves it, by hand, on GitHub's web screen (docs/releasing.md).
The agents of this repository act with the owner's GitHub account, so GitHub cannot tell an agent's approval from the owner's: this hook is what keeps the agent's hands off. The same holds
for the environment's own settings (its required reviewer, its deployment branch policies): an agent that changed them would undo the gate without reviewing anything.

It reads the event as JSON on standard input and exits with 2, and a message on standard error, when the call:
- names one of GitHub's ways to review a deployment: the REST endpoint `pending_deployments`, or the GraphQL mutations `approveDeployments` and `rejectDeployments`;
- or writes to an environment: a REST call with the method PUT, POST, PATCH or DELETE (or a body, which makes `gh api` send POST) to a path under `/environments`, which holds
  `deployment-branch-policies`, or a GraphQL mutation that creates, updates or deletes an environment.
Names are read in any case and with quotes or backslashes put inside them. A `Bash` command is refused only when it also runs a tool that can reach GitHub (`gh`, `curl`, `python` and the
like); an MCP tool is refused when its name says it does one of these, or its input does. Reading an environment goes on, and so does every other call. The hook guards against a slip, not
against a call built to hide what it does: the rule of the environment and the owner's hands are what hold a release back.
"""
from __future__ import annotations

import json
import re
import sys

# GitHub's ways to review a pending deployment, as they read once the text is folded: lower case, without quotes or backslashes.
REVIEWS = ('pending_deployments', 'approvedeployments', 'rejectdeployments')
# GraphQL mutations that change an environment, folded.
ENVIRONMENT_MUTATION = re.compile(r'(?:create|update|delete)environment|deploymentbranchpolic|deploymentprotectionrule')
# A REST path under a repository's environments, folded: the environment itself, its deployment branch policies, its protection rules, its secrets and variables.
ENVIRONMENT_PATH = re.compile(r'/environments')
# What makes a REST call a write, folded: an explicit method, a body for `gh api` (which then sends POST) or for `curl`, or a method named in a script or an MCP input.
WRITE_METHOD = r'(?:put|post|patch|delete)\b'
WRITES = re.compile(
    r'(?:^|\s)(?:-x|--method|--request)(?:\s+|=)?' + WRITE_METHOD
    + r'|\bgh\b.*\s(?:-f|--field|--raw-field|--input)(?:\s|=|$)'
    + r'|\bcurl\b.*\s(?:-d|--data[a-z-]*|--json|--form|--upload-file)(?:\s|=|$)'
    + r'|method\W{0,4}' + WRITE_METHOD
    + r'|\.(?:put|post|patch|delete)\(')
# What can send a request to GitHub: `gh`, a download tool, a language that opens a connection. A command that only names the endpoint (a `grep` of the docs, a commit message) goes on.
REACHES_GITHUB = re.compile(r'(?<![a-z0-9_.-])(?:gh|curl|wget|http|https|httpie|python3?|node|ruby|perl|php|nc|openssl)(?![a-z0-9_-])')
# The name of an MCP tool that reviews a deployment or changes an environment, such as `approve_deployment` or `update_environment`, once separators are dropped.
GATE_TOOL = re.compile(
    r'(?:approve|reject|review|pending)[a-z0-9]*deployment|deployment[a-z0-9]*(?:approv|reject|review)'
    r'|(?:create|update|delete|set|add|remove|put|edit)[a-z0-9]*(?:environment|deploymentbranchpolic|deploymentprotectionrule)'
    r'|(?:environment|deploymentbranchpolic|deploymentprotectionrule)[a-z0-9]*(?:create|update|delete|set|add|remove|put|edit)')
MCP_PREFIX = 'mcp__'
REFUSAL = ('Refused: an agent never approves or rejects a deployment, and never changes an environment or its deployment branch policies. The review of a run that waits on the '
           'environment `apple-release` is the owner\'s, by hand, on GitHub\'s web screen, and so is a change of an environment (docs/releasing.md). Tell the owner which run waits, '
           'with its link, or what should change.')


def folded(text: str) -> str:
    """The text in lower case without the quotes and backslashes that can be put inside a name."""
    return ''.join(character for character in text.lower() if character not in '\'"\\`')


def touches_the_gate(text: str) -> bool:
    """Whether the text names a review of a deployment, a GraphQL mutation of an environment, or a write to a path under an environment."""
    plain = folded(text)
    if any(review in plain for review in REVIEWS) or ENVIRONMENT_MUTATION.search(plain):
        return True
    return ENVIRONMENT_PATH.search(plain) is not None and WRITES.search(plain) is not None


def command_of(event: dict) -> str:
    """The command of a Bash call; raises ValueError when it has no readable command."""
    tool_input = event.get('tool_input')
    command = tool_input.get('command') if isinstance(tool_input, dict) else None
    if not isinstance(command, str):
        raise ValueError('a Bash call with no command text')
    return command


def reaches_the_gate(command: str) -> bool:
    """Whether the command touches the gate with a tool that can send it to GitHub, whatever the case and the quotes or backslashes put into the text."""
    return touches_the_gate(command) and REACHES_GITHUB.search(folded(command)) is not None


def mcp_call_touches_the_gate(tool_name: str, tool_input: object) -> bool:
    """Whether an MCP tool's name says it reviews a deployment or changes an environment, or its input does."""
    if GATE_TOOL.search(re.sub(r'[^a-z0-9]', '', tool_name.lower())):
        return True
    return touches_the_gate(json.dumps(tool_input))


def refusal_of(event: object) -> str | None:
    """The message that refuses the call in the event, or None when it may go on. A Bash call whose command cannot be read is refused: it cannot be judged."""
    if not isinstance(event, dict) or not isinstance(event.get('tool_name'), str):
        return None
    tool_name = event['tool_name']
    if tool_name == 'Bash':
        try:
            command = command_of(event)
        except ValueError:
            return 'Refused: the command of this Bash call could not be read, so it could not be checked against the rule that an agent never reviews a deployment.'
        return REFUSAL if reaches_the_gate(command) else None
    if tool_name.startswith(MCP_PREFIX):
        return REFUSAL if mcp_call_touches_the_gate(tool_name, event.get('tool_input')) else None
    return None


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
