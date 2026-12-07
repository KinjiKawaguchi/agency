#!/usr/bin/env python3
"""A Renovate branch that is red for its own change stops being rebased (agency#2540).

Renovate rebases a branch it merges itself whenever main moves, and a bump that cannot pass without a change in this repository is then pushed and run
again every few minutes, red the same way each time. This is run by the `renovate-stop` job of pr.yml when `pr-result` of a pull request of Renovate is red:
it puts the label Renovate stops updating a branch for (`stopUpdatingLabel` of renovate.json) on the pull request, and comments what failed and how to
undo it, when

  - a judged job (pr_result.py JUDGED_JOBS, not an advisory one) failed in the same step in this run and in the run of the branch's previous push,
  - main's newest push run of main.yml (or of ci.yml, the name it was run under) is not red (a red main is a reason outside the change), and
  - the pull request does not have the label yet.

A first failure, a failure in another job or step than the previous one, and a failure of a job that only reports are left alone: the branch is
rebased and run again as before. Removing the label is how a person (or the change that fixes the bump) lets Renovate update the branch again.

    REPO=owner/name PR=<number> RUN_ID=<this run> HEAD_BRANCH=<branch> HEAD_SHA=<sha> renovate_stop.py
"""
from __future__ import annotations

import os
import re
import sys
from pathlib import Path
from typing import NamedTuple
from urllib.parse import quote

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from github_api import Gh  # noqa: E402
from pr_result import JUDGED_JOBS  # noqa: E402

STOP_LABEL = 'stop-updating'
WORKFLOW_PATH = '.github/workflows/pr.yml'
# The run after each push to main, which the merge daemon reads: main.yml, and ci.yml, the name it was run under.
MAIN_WORKFLOWS = ('main.yml', 'ci.yml')
SHOWN_LINES = 5
SHOWN_JOBS = 5
SHOWN_WIDTH = 220
ANSI = re.compile(r'\x1b\[[0-9;]*m')
# Control characters, line and paragraph separators, and the bidirectional controls (which change how a line reads).
CONTROL = re.compile(r'[\x00-\x1f\x7f-\x9f\u2028\u2029\u202a-\u202e\u2066-\u2069]')
# What a failed job's log says first, in the order of how plainly it says it: Gradle's own heading, a compiler's or a tool's error line, a failed test.
ERROR_LINES = (
    re.compile(r'^\* What went wrong:'),
    re.compile(r'^\s*error(\[\w+\])?:'),
    re.compile(r'^##\[error\](?!Process completed)'),
    re.compile(r'(^|\s)(FAIL|FAILED|Error):?\s'),
)


class Failure(NamedTuple):
    job: str
    step: str
    job_id: int


def is_judged(job_name: str) -> bool:
    """A job of a judged area: `area-<name> / <job>` is a job of the area called by pr.yml; the ones that only report are not in the table."""
    return job_name.split(' / ')[0] in JUDGED_JOBS


def failures_of(jobs: list[dict]) -> list[Failure]:
    found = []
    for job in jobs:
        if job.get('conclusion') != 'failure' or not is_judged(job['name']):
            continue
        step = next((step['name'] for step in job.get('steps', []) if step.get('conclusion') == 'failure'), '')
        found.append(Failure(job['name'], step, job['id']))
    return found


def repeated(current: list[Failure], previous: list[Failure]) -> list[Failure]:
    """The failures of this run that the previous push failed in the same way: the same job, in the same step."""
    earlier = {(failure.job, failure.step) for failure in previous}
    return [failure for failure in current if (failure.job, failure.step) in earlier]


def should_stop(current: list[Failure], previous: list[Failure], main_is_red: bool, labels: list[str]) -> list[Failure]:
    """The failures that are a reason to stop Renovate updating the branch; none when it is not one."""
    if main_is_red or STOP_LABEL in labels:
        return []
    return repeated(current, previous)


def safe(text: str) -> str:
    """A line of a log as the comment shows it: no control character, no backtick (it sits in a code block), no more than a line's width."""
    text = CONTROL.sub(' ', text).replace('`', "'").strip()
    return text if len(text) <= SHOWN_WIDTH else text[: SHOWN_WIDTH - 1] + '…'


def first_error(log: str) -> list[str]:
    lines = [re.sub(r'^\S+Z\s?', '', ANSI.sub('', line)).rstrip() for line in log.splitlines()]
    for pattern in ERROR_LINES:
        for index, line in enumerate(lines):
            if pattern.search(line):
                return [safe(shown) for shown in lines[index:index + SHOWN_LINES] if shown.strip() and 'Process completed with exit code' not in shown]
    return []


def comment_for(stopped: list[Failure], errors: dict[int, list[str]], run_url: str) -> str:
    parts = [
        f'This branch failed the same way on its last two pushes, and Renovate has been told to stop updating it (label `{STOP_LABEL}`): a bump that needs a '
        'change in the repository does not pass by being rebased, and each rebase runs every picked area again.',
        '',
    ]
    for failure in stopped[:SHOWN_JOBS]:
        parts += [f'- `{safe(failure.job)}`, step `{safe(failure.step) or "(none)"}`:', '', '  ```'] + [f'  {line}' for line in (errors.get(failure.job_id) or ['(no error line found: open the job)'])] + ['  ```', '']
    if len(stopped) > SHOWN_JOBS:
        parts += [f'and {len(stopped) - SHOWN_JOBS} more.', '']
    parts += [
        f'The run: {run_url}',
        '',
        f'To let Renovate update the branch again, remove the `{STOP_LABEL}` label: after the fix that this update needs is on `main`, or for a newer version, close this pull request '
        'and Renovate opens another. Nothing removes the label by itself.',
    ]
    return '\n'.join(parts)


def is_own_run(run: dict, repo: str, pull: str) -> bool:
    """A run of this repository's own pr.yml for this pull request."""
    return (
        (run.get('head_repository') or {}).get('full_name') == repo
        and run.get('path') == WORKFLOW_PATH
        and any(str(named.get('number')) == pull for named in run.get('pull_requests') or [])
    )


def previous_run(runs: list[dict], head_sha: str, repo: str, pull: str) -> dict | None:
    """The newest finished run of pr.yml for another head of this pull request (the run of the previous push)."""
    earlier = [run for run in runs if is_own_run(run, repo, pull) and run['status'] == 'completed' and run['head_sha'] != head_sha]
    return max(earlier, key=lambda run: run['created_at'], default=None)


def main_is_red(runs: list[dict]) -> bool:
    """As the merge daemon reads it: the newest push run of main.yml (or ci.yml) on main that ended in success or failure says it."""
    ended = [run for run in runs if run['conclusion'] in ('success', 'failure')]
    return bool(ended) and max(ended, key=lambda run: run['created_at'])['conclusion'] == 'failure'


def run(gh: Gh, repo: str, pull: str, run_id: str, branch: str, head_sha: str) -> str:
    current = failures_of(gh.pages(f'repos/{repo}/actions/runs/{run_id}/jobs?per_page=100', 'jobs'))
    if not current:
        return 'no judged job failed in this run'
    runs = gh.get(f'repos/{repo}/actions/runs?event=pull_request&branch={quote(branch, safe="")}&per_page=50')['workflow_runs']
    earlier = previous_run(runs, head_sha, repo, pull)
    if earlier is None:
        return 'a first push: nothing to compare with'
    previous = failures_of(gh.pages(f"repos/{repo}/actions/runs/{earlier['id']}/jobs?per_page=100", 'jobs'))
    main_runs = [one for workflow in MAIN_WORKFLOWS for one in gh.get(f'repos/{repo}/actions/workflows/{workflow}/runs?branch=main&event=push&per_page=10')['workflow_runs']]
    labels = [label['name'] for label in gh.get(f'repos/{repo}/issues/{pull}')['labels']]
    stopped = should_stop(current, previous, main_is_red(main_runs), labels)
    if not stopped:
        return 'not the same failure twice, or main is red, or the label is on: left to Renovate'
    errors = {failure.job_id: first_error(gh.text(f'repos/{repo}/actions/jobs/{failure.job_id}/logs')) for failure in stopped[:SHOWN_JOBS]}
    gh.write('POST', f'repos/{repo}/issues/{pull}/labels', {'labels[]': STOP_LABEL})
    gh.write('POST', f'repos/{repo}/issues/{pull}/comments', {'body': comment_for(stopped, errors, f'https://github.com/{repo}/actions/runs/{run_id}')})
    return f'labeled {STOP_LABEL}: ' + ', '.join(f'{failure.job} / {failure.step}' for failure in stopped)


def main() -> int:
    try:
        repo, pull, run_id, branch, head_sha = (os.environ[name] for name in ('REPO', 'PR', 'RUN_ID', 'HEAD_BRANCH', 'HEAD_SHA'))
    except KeyError as missing:
        print(f'renovate_stop: {missing} is not set')
        return 1
    print(run(Gh(), repo, pull, run_id, branch, head_sha))
    return 0


if __name__ == '__main__':
    sys.exit(main())
