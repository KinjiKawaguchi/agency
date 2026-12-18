#!/usr/bin/env python3
"""A Claude Code hook (`PreToolUse`, the tool `Bash` and every MCP tool) that refuses a call which would review a pending deployment or change a repository environment.

A run of `apple-testflight.yml` waits on the environment `apple-release` for the owner's review, and only the owner approves it, by hand, on GitHub's web screen (docs/releasing.md).
The agents of this repository act with the owner's GitHub account, so GitHub cannot tell an agent's approval from the owner's: this hook is what keeps the agent's hands off. The same holds
for the environment's own settings (its required reviewer, its deployment branch policies): an agent that changed them would undo the gate without reviewing anything.

It reads the event as JSON on standard input and exits with 2, and a message on standard error, when a call that can reach GitHub:
- names one of GitHub's ways to review a deployment: the REST endpoint `pending_deployments`, or the GraphQL mutations `approveDeployments` and `rejectDeployments`;
- names a GraphQL mutation that creates, updates or deletes an environment;
- sets or deletes a secret or a variable of an environment (`gh secret` or `gh variable` with `--env` or `-e`);
- or names a path under `/environments`, unless the call is a plain read. Whether a call writes is not judged from its flags, since each tool has its own ways to send a body: a `Bash`
  command that names such a path is let through only when it is one `gh api` on one line with none of `-X`, `--method`, `-f`, `-F`, `--field`, `--raw-field` or `--input`, and an MCP call only when
  its input says the method is GET.
Names are read in any case and with quotes or backslashes put inside them. A `Bash` command can reach GitHub when it runs `gh`, a download tool (`curl`, `wget`, httpie's `http`) and the like,
or a language (`python`, `node`, ...) with something that opens a connection; the body of a heredoc is a file's text, not a command, unless a shell or a language reads it. So a command that
only writes these names into a file goes on. Every MCP tool can reach GitHub; its name is read as well. The hook guards against a slip, not against a call built to hide what it does (a
script written to a file first and then run): the rule of the environment and the owner's hands are what hold a release back.
"""
from __future__ import annotations

import json
import re
import shlex
import sys

# GitHub's ways to review a pending deployment, as they read once the text is folded: lower case, without quotes or backslashes.
REVIEWS = ('pending_deployments', 'approvedeployments', 'rejectdeployments')
# GraphQL mutations that change an environment, folded.
ENVIRONMENT_MUTATION = re.compile(r'(?:create|update|delete)environment|deploymentbranchpolic|deploymentprotectionrule')
# A REST path under a repository's environments, folded: the environment itself, its deployment branch policies, its protection rules, its secrets and variables.
ENVIRONMENT_PATH = '/environments'
WORD_BEFORE = r'(?<![a-z0-9_.-])'
WORD_AFTER = r'(?![a-z0-9_-])'
# Tools that send a request by themselves.
NETWORK_TOOLS = re.compile(WORD_BEFORE + r'(?:gh|curl|wget|http|https|httpie|nc|openssl)' + WORD_AFTER)
# Languages, which reach GitHub only with something that opens a connection or runs another program.
LANGUAGES = re.compile(WORD_BEFORE + r'(?:python3?|node|ruby|perl|php)' + WORD_AFTER)
CONNECTS = re.compile(r'https?:|github\.com|urllib|urlopen|requests|http\.client|httpx|aiohttp|fetch\(|socket|net/http|net::http|lwp|subprocess|os\.system|popen|child_process|spawn|exec\(')
# Shells, which run the body of a heredoc as commands.
SHELLS = re.compile(WORD_BEFORE + r'(?:bash|sh|zsh|dash|ksh)' + WORD_AFTER)
HEREDOC = re.compile(r'(?<!<)<<(-?)(?!<)\s*([\'"]?)([A-Za-z_][A-Za-z0-9_]*)\2')
# The flags of `gh api` that make it write (a method, or a body, which makes it send POST).
GH_WRITE_FLAGS = frozenset(('-X', '--method', '-f', '-F', '--field', '--raw-field', '--input'))
GH_WRITE_SHORT = re.compile(r'^-[A-Za-z]*[XfF]')
# `gh secret` and `gh variable` that set or delete, folded, and the flag that points them at an environment (`--env NAME`, `--env=NAME`, `-e NAME`, `-eNAME`).
GH_SECRET_CHANGE = re.compile(WORD_BEFORE + r'gh\s+(?:secret|variable)\s+(?:set|delete|remove)' + WORD_AFTER + r'(?P<rest>[^\n;&|]*)')
ENVIRONMENT_FLAG = re.compile(r'(?:^|\s)(?:--env(?:\s|=|$)|-e)')
# The name of an MCP tool that reviews a deployment or changes an environment, such as `approve_deployment` or `update_environment`, once separators are dropped.
GATE_TOOL = re.compile(
    r'(?:approve|reject|review|pending)[a-z0-9]*deployment|deployment[a-z0-9]*(?:approv|reject|review)'
    r'|(?:create|update|delete|set|add|remove|put|edit)[a-z0-9]*(?:environment|deploymentbranchpolic|deploymentprotectionrule)'
    r'|(?:environment|deploymentbranchpolic|deploymentprotectionrule)[a-z0-9]*(?:create|update|delete|set|add|remove|put|edit)')
MCP_GET = re.compile(r'method\W{0,4}get\b')
MCP_PREFIX = 'mcp__'
REFUSAL = ('Refused: an agent never approves or rejects a deployment, and never changes an environment, its deployment branch policies, its secrets or its variables. The review of a run that waits on the '
           'environment `apple-release` is the owner\'s, by hand, on GitHub\'s web screen, and so is a change of an environment (docs/releasing.md). Tell the owner which run waits, '
           'with its link, or what should change. To read an environment, use a plain `gh api <path>`.')


def folded(text: str) -> str:
    """The text in lower case without the quotes and backslashes that can be put inside a name."""
    return ''.join(character for character in text.lower() if character not in '\'"\\`')


def names_a_change(plain: str) -> bool:
    """Whether the folded text names a review of a deployment or a GraphQL mutation of an environment."""
    return any(review in plain for review in REVIEWS) or ENVIRONMENT_MUTATION.search(plain) is not None


def split_heredocs(command: str) -> tuple[str, str]:
    """The command's lines outside heredocs, and the bodies of its heredocs (a body with no end runs to the end of the command)."""
    outside: list[str] = []
    bodies: list[str] = []
    waiting: list[tuple[bool, str]] = []
    for line in command.split('\n'):
        if not waiting:
            outside.append(line)
            waiting = [(dash == '-', word) for dash, _, word in HEREDOC.findall(line)]
            continue
        strip_tabs, delimiter = waiting[0]
        if (line.lstrip('\t') if strip_tabs else line) == delimiter:
            waiting = waiting[1:]
        else:
            bodies.append(line)
    return '\n'.join(outside), '\n'.join(bodies)


def reaches_github(command: str) -> bool:
    """Whether the command runs something that can send a request to GitHub. A heredoc's body counts only when a shell or a language reads it."""
    outside, bodies = split_heredocs(command)
    plain_outside, plain_bodies = folded(outside), folded(bodies)
    if NETWORK_TOOLS.search(plain_outside):
        return True
    if LANGUAGES.search(plain_outside) and CONNECTS.search(plain_outside + '\n' + plain_bodies):
        return True
    return SHELLS.search(plain_outside) is not None and bodies != '' and reaches_github(bodies)


def is_plain_gh_api_read(command: str) -> bool:
    """Whether the command is one `gh api` call on one line with no flag that makes it write, and nothing else: no second command, pipe, redirection or substitution."""
    if '\n' in command.strip():
        return False
    lexer = shlex.shlex(command, posix=True, punctuation_chars=True)
    # mutants: skip next line: with punctuation_chars the tokens of a gh api call are the same either way; it keeps a path with a colon or a comma one token
    lexer.whitespace_split = True
    try:
        tokens = list(lexer)
    except ValueError:
        return False
    if tokens[:2] != ['gh', 'api']:
        return False
    for token in tokens[2:]:
        if token and all(character in lexer.punctuation_chars for character in token):
            return False
        flag = token.partition('=')[0]
        if flag in GH_WRITE_FLAGS or GH_WRITE_SHORT.match(token):
            return False
    return True


def changes_an_environment_secret(plain: str) -> bool:
    """Whether the folded command sets or deletes a secret or a variable of an environment with `gh` (`--env` or `-e`)."""
    return any(ENVIRONMENT_FLAG.search(match.group('rest')) for match in GH_SECRET_CHANGE.finditer(plain))


def bash_touches_the_gate(command: str) -> bool:
    plain = folded(command)
    if names_a_change(plain) or changes_an_environment_secret(plain):
        return True
    return ENVIRONMENT_PATH in plain and not is_plain_gh_api_read(command)


def command_of(event: dict) -> str:
    """The command of a Bash call; raises ValueError when it has no readable command."""
    tool_input = event.get('tool_input')
    command = tool_input.get('command') if isinstance(tool_input, dict) else None
    if not isinstance(command, str):
        raise ValueError('a Bash call with no command text')
    return command


def mcp_call_touches_the_gate(tool_name: str, tool_input: object) -> bool:
    """Whether an MCP tool's name says it reviews a deployment or changes an environment, or its input names a change, or a path under an environment with a method other than GET."""
    if GATE_TOOL.search(re.sub(r'[^a-z0-9]', '', tool_name.lower())):
        return True
    plain = folded(json.dumps(tool_input))
    if names_a_change(plain):
        return True
    return ENVIRONMENT_PATH in plain and MCP_GET.search(plain) is None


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
        return REFUSAL if reaches_github(command) and bash_touches_the_gate(command) else None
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
