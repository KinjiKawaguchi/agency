#!/usr/bin/env python3
"""How long the checks of the last pull requests merged took, and which steps took it (agency#1839).

    measure_merged.py --repo OWNER/NAME [--base main] [--last 30] [--target-minutes 4] [--steps 10] [--cache DIR] [--json]

For the last `--last` pull requests merged into `--base` (apart from the branches of the release tool and the merge train), at the head each was
merged at, it reports:

  wall time       from the push (the first `pull_request` run of the head) to the end of `pr-result`, the check the ruleset requires, in the
                  latest attempt of the latest run that ran the checks. A rerun's wait is part of it. A run started by an edit of the title or
                  body runs no check (`changes` is skipped) and repeats the earlier `pr-result`: it does not end the wall time.
  runner minutes  the sum of the durations of every job of the head's `pull_request` runs, every attempt.
  slowest steps   the steps of the jobs `pr-result` waits for (`changes` and the jobs of the areas `scripts/ci/pr_result.py` judges), in the
                  latest attempt of the run that ran the checks: for each step of each job, the median and the 90th percentile of its seconds
                  over the pull requests it ran in, and the median against `--target-minutes`, the wall time the checks aim at. A skipped
                  step does not count.

It only reads, through the REST API: a page or two of the list of pull requests, and for each head the list of its runs and the jobs of each
`pull_request` run. What is known of a head is kept in `--cache` (shared with `measure_ci.py`), so a second run asks only for the new heads.
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path
from typing import NamedTuple, TextIO

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from github_api import Gh  # noqa: E402
from measure_ci import EXCLUDED_BRANCH_PREFIXES, PER_PAGE, CachedGh, instant, median, minutes_between, number_text, percentile  # noqa: E402
from measure_runs import is_judged  # noqa: E402

RESULT = 'pr-result'
CHANGES = 'changes'
CHECKS_WORKFLOW = '.github/workflows/pr.yml'


class Step(NamedTuple):
    job: str
    name: str
    seconds: float


class Measured(NamedTuple):
    number: int
    wall_minutes: float
    runner_minutes: float
    steps: tuple[Step, ...]


class Skipped(NamedTuple):
    number: int
    reason: str


def last_merged(gh, repo: str, base: str, count: int) -> list[dict]:
    """The `count` pull requests merged last into `base`, newest first. The list is by last update, which is never before the merge: once a page
    ends before the merge of the `count`-th newest found, no later page can hold a newer one."""
    found: dict[int, dict] = {}
    page = 1
    while True:
        batch = gh.get(f'/repos/{repo}/pulls?state=closed&base={base}&sort=updated&direction=desc&per_page={PER_PAGE}&page={page}')
        found |= {one['number']: one for one in batch if one.get('merged_at') and not one['head']['ref'].startswith(EXCLUDED_BRANCH_PREFIXES)}
        newest = sorted(found.values(), key=lambda one: instant(one['merged_at']), reverse=True)[:count]
        if len(batch) < PER_PAGE:
            return newest
        if len(newest) == count and min(instant(one['updated_at']) for one in batch) < instant(newest[-1]['merged_at']):
            return newest
        page += 1


def duration(item: dict) -> float | None:
    if not item.get('started_at') or not item.get('completed_at'):
        return None
    return (instant(item['completed_at']) - instant(item['started_at'])).total_seconds()


def ran_the_checks(jobs: list[dict]) -> bool:
    """False for a run an edit of the title or body started: its `changes` is skipped and its `pr-result` repeats the earlier one."""
    return any(job['name'] == CHANGES and job.get('conclusion') != 'skipped' for job in jobs)


def latest_attempt(jobs: list[dict]) -> list[dict]:
    last = max((job.get('run_attempt', 1) for job in jobs), default=1)
    return [job for job in jobs if job.get('run_attempt', 1) == last]


def steps_of(jobs: list[dict]) -> tuple[Step, ...]:
    return tuple(Step(job['name'], step['name'], seconds) for job in jobs if is_judged(job['name'])
                 for step in job.get('steps') or [] if step.get('conclusion') != 'skipped' and (seconds := duration(step)) is not None)


def measure_pull_request(gh, repo: str, pull: dict) -> Measured | Skipped:
    number, sha = pull['number'], pull['head']['sha']
    runs = [one for one in gh.get(f'/repos/{repo}/actions/runs?head_sha={sha}&per_page=100')['workflow_runs'] if one['event'] == 'pull_request']
    if not runs:
        return Skipped(number, 'no pull_request run for the head (expired, or never run)')
    jobs = {one['id']: gh.pages(f'/repos/{repo}/actions/runs/{one["id"]}/jobs?filter=all&per_page=100&head_sha={sha}', 'jobs') for one in runs}
    checked = [one for one in runs if one['path'] == CHECKS_WORKFLOW and ran_the_checks(jobs[one['id']])]
    if not checked:
        return Skipped(number, 'no run of the checks for the head')
    run = max(checked, key=lambda one: instant(one['created_at']))
    final = latest_attempt(jobs[run['id']])
    result = next((job for job in final if job['name'] == RESULT and job.get('completed_at')), None)
    if result is None or result.get('conclusion') != 'success':
        return Skipped(number, f'{RESULT} did not pass in the last run of the checks')
    pushed = min(instant(one['created_at']) for one in runs)
    runner = sum(seconds for every in jobs.values() for job in every if (seconds := duration(job)) is not None) / 60
    return Measured(number, minutes_between(pushed, instant(result['completed_at'])), runner, steps_of(final))


class StepRow(NamedTuple):
    job: str
    name: str
    pull_requests: int
    median: float
    p90: float


def slowest_steps(measured: list[Measured], shown: int) -> list[StepRow]:
    """The steps with the highest median seconds over the pull requests they ran in. A step is known by its job and its name (its number moves when
    a step is added above it); two steps of one job with the same name count as one step that ran twice."""
    seconds: dict[tuple[str, str], list[float]] = {}
    for one in measured:
        for step in one.steps:
            seconds.setdefault((step.job, step.name), []).append(step.seconds)
    rows = [StepRow(job, name, len(values), median(values), percentile(values, 90)) for (job, name), values in seconds.items()]
    return sorted(rows, key=lambda row: (-row.median, row.job, row.name))[:shown]


def report(measured: list[Measured], skipped: list[Skipped], pulls: list[dict], args: argparse.Namespace) -> str:
    walls = [one.wall_minutes for one in measured]
    minutes = [one.runner_minutes for one in measured]
    target = args.target_minutes * 60
    merged = sorted(instant(one['merged_at']) for one in pulls)
    lines = [
        f'### The checks of the last {len(pulls)} pull requests merged into `{args.base}` of {args.repo}',
        '',
        (f'Merged from {merged[0].isoformat()} to {merged[-1].isoformat()}. ' if merged else 'No pull request merged. ')
        + f'{len(measured)} measured, {len(skipped)} left out.',
        '',
        '| | median | 90th percentile | target |',
        '| --- | --- | --- | --- |',
        f'| wall time, push to `{RESULT}` (minutes) | {number_text(median(walls))} | {number_text(percentile(walls, 90))} | {args.target_minutes:g} |',
        f'| runner minutes of the head | {number_text(median(minutes))} | {number_text(percentile(minutes, 90))} | |',
        '',
        f'{sum(minutes):.1f} runner minutes in all.',
        '',
        f'| step | job | pull requests | median (s) | 90th percentile (s) | median of the {args.target_minutes:g} min target |',
        '| --- | --- | --- | --- | --- | --- |',
        *[f'| {row.name} | `{row.job}` | {row.pull_requests} | {row.median:.0f} | {row.p90:.0f} | {row.median / target:.0%} |'
          for row in slowest_steps(measured, args.steps)],
        '',
        'Method: `scripts/ci/measure_merged.py`.',
    ]
    if skipped:
        lines += ['', 'Left out:', *[f'- #{one.number}: {one.reason}' for one in skipped]]
    return '\n'.join(lines) + '\n'


def as_json(measured: list[Measured], skipped: list[Skipped], args: argparse.Namespace) -> dict:
    return {'repo': args.repo, 'base': args.base, 'last': args.last, 'targetMinutes': args.target_minutes,
            'measured': [{'number': one.number, 'wallMinutes': round(one.wall_minutes, 1), 'runnerMinutes': round(one.runner_minutes, 1)} for one in measured],
            'skipped': [{'number': one.number, 'reason': one.reason} for one in skipped],
            'slowestSteps': [{'job': row.job, 'step': row.name, 'pullRequests': row.pull_requests, 'medianSeconds': round(row.median),
                              'p90Seconds': round(row.p90)} for row in slowest_steps(measured, args.steps)]}


def positive(text: str) -> int:
    value = int(text)
    if value < 1:
        raise argparse.ArgumentTypeError('at least 1')
    return value


def parse(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--repo', required=True)
    parser.add_argument('--base', default='main')
    parser.add_argument('--last', type=positive, default=30, help='how many of the pull requests merged last')
    parser.add_argument('--target-minutes', type=float, default=4.0, help='the median wall time the checks aim at')
    parser.add_argument('--steps', type=positive, default=10, help='how many of the slowest steps to show')
    parser.add_argument('--cache', type=Path, default=Path.home() / '.cache' / 'agency-measure-ci')
    parser.add_argument('--json', action='store_true')
    return parser.parse_args(argv)


def main(argv: list[str], gh=None, out: TextIO | None = None) -> int:
    args = parse(argv)
    out = out or sys.stdout
    gh = gh or CachedGh(Gh(), args.cache)
    pulls = last_merged(gh, args.repo, args.base, args.last)
    results = [measure_pull_request(gh, args.repo, pull) for pull in pulls]
    measured = [one for one in results if isinstance(one, Measured)]
    skipped = [one for one in results if isinstance(one, Skipped)]
    if args.json:
        json.dump(as_json(measured, skipped, args), out, indent=2)
        out.write('\n')
        return 0
    out.write(report(measured, skipped, pulls, args))
    if isinstance(gh, CachedGh):
        out.write(f'\n{gh.asked} calls to the REST API, {gh.answered_from_cache} answered from the cache.\n')
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
