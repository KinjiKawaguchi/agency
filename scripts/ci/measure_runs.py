#!/usr/bin/env python3
"""How long the checks of a pull request or a merge train take: from the start of a run of `pr.yml` to its `pr-result` (agency#2400).

    measure_runs.py --repo OWNER/NAME [--hours 24 | --from DATE --to DATE] [--sample N] [--cache DIR] [--json]

For the completed runs of `pr.yml` on a pull request in the window, apart for the pull requests of people and the train's drafts (`train/...`), it reads
the jobs of each run (the latest attempt) and reports, for each kind of run:

  to pr-result  the minutes from the start of the run to the end of its `pr-result` job (the run's own end also waits for the checks that only report)
  jobs          how many jobs a run has: every job takes a runner, and the hosted runners run a limited number at a time
  slowest jobs  the 90th percentile of each judged job (a job `pr-result` waits for) in minutes of its own run, and how long it waited for a runner

A job is judged when it is `changes` or a job of an area that `scripts/ci/pr_result.py` judges. `--sample` reads the newest N runs of each kind: a run
costs one call, and the REST API only is used, never GraphQL. What is known of a finished run is kept in `--cache`.
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import sys
from datetime import datetime, timedelta, timezone
from pathlib import Path
from typing import NamedTuple, TextIO

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from github_api import Gh  # noqa: E402
from measure_ci import CachedGh, instant, median, minutes_between, number_text, percentile  # noqa: E402

_SPEC = importlib.util.spec_from_file_location('pr_result', HERE / 'pr_result.py')
RESULT = importlib.util.module_from_spec(_SPEC)
sys.modules[_SPEC.name] = RESULT
_SPEC.loader.exec_module(RESULT)

KINDS = ('pull request', 'train')
TRAIN_PREFIX = 'train/'
PER_PAGE = 100
MOST_PAGES = 10  # the API lists at most 1,000 runs for one query: a longer window is read in parts
SHOWN_JOBS = 8


class Job(NamedTuple):
    name: str
    minutes: float
    waited: float


class Measured(NamedTuple):
    kind: str
    to_pr_result: float
    jobs: int
    judged: list[Job]


def kind_of(run: dict) -> str:
    return 'train' if (run.get('head_branch') or '').startswith(TRAIN_PREFIX) else 'pull request'


def is_judged(name: str) -> bool:
    """`changes`, and a job of a judged area (`area-rust / test`); the jobs that only report are not waited for."""
    return name == 'changes' or name.split(' / ')[0] in RESULT.JUDGED_JOBS


def runs_in(gh, repo: str, start: datetime, end: datetime) -> list[dict]:
    window = f'{start.astimezone(timezone.utc):%Y-%m-%dT%H:%M:%SZ}..{end.astimezone(timezone.utc):%Y-%m-%dT%H:%M:%SZ}'
    found: list[dict] = []
    for page in range(1, MOST_PAGES + 1):
        batch = gh.get(f'/repos/{repo}/actions/workflows/pr.yml/runs?event=pull_request&status=completed&created={window}&per_page={PER_PAGE}&page={page}')['workflow_runs']
        found += batch
        if len(batch) < PER_PAGE:
            break
    return found


def measure_run(gh, repo: str, run: dict) -> Measured | None:
    jobs = gh.get(f'/repos/{repo}/actions/runs/{run["id"]}/jobs?per_page=100&filter=latest&head_sha={run["head_sha"]}')['jobs']
    done = [job for job in jobs if job.get('completed_at') and job.get('started_at')]
    result = next((job for job in done if job['name'] == 'pr-result'), None)
    if result is None:
        return None
    judged = [Job(job['name'], minutes_between(instant(job['started_at']), instant(job['completed_at'])),
                  minutes_between(instant(job['created_at']), instant(job['started_at']))) for job in done if is_judged(job['name'])]
    return Measured(kind_of(run), minutes_between(instant(run['run_started_at']), instant(result['completed_at'])), len(jobs), judged)


def slowest(measured: list[Measured]) -> list[tuple[str, float, float, int]]:
    by_name: dict[str, list[Job]] = {}
    for one in measured:
        for job in one.judged:
            by_name.setdefault(job.name, []).append(job)
    rows = [(name, percentile([job.minutes for job in jobs], 90), percentile([job.waited for job in jobs], 90), len(jobs)) for name, jobs in by_name.items()]
    return sorted(rows, key=lambda row: -row[1])[:SHOWN_JOBS]


def report(measured: list[Measured], repo: str, start: datetime, end: datetime, left_out: int) -> str:
    lines = [f'### How long the checks take in {repo}', '', f'Window: {start.isoformat()} up to {end.isoformat()}. {left_out} runs had no finished `pr-result` and are left out.', '']
    for kind in KINDS:
        own = [one for one in measured if one.kind == kind]
        lines += [f'**{kind} runs** ({len(own)} measured)', '']
        if not own:
            lines += ['none', '']
            continue
        times = [one.to_pr_result for one in own]
        lines += ['| | median | 90th percentile |', '| --- | --- | --- |',
                  f'| start of the run to `pr-result` (minutes) | {number_text(median(times))} | {number_text(percentile(times, 90))} |',
                  f'| jobs in a run | {number_text(median([float(one.jobs) for one in own]))} | {number_text(percentile([float(one.jobs) for one in own], 90))} |', '',
                  '| judged job | 90th percentile (minutes) | waited for a runner, 90th percentile | runs |', '| --- | --- | --- | --- |']
        lines += [f'| `{name}` | {number_text(minutes)} | {number_text(waited)} | {count} |' for name, minutes, waited, count in slowest(own)]
        lines += ['']
    lines += ['Method: `scripts/ci/measure_runs.py`; a job is judged when `scripts/ci/pr_result.py` waits for it.']
    return '\n'.join(lines) + '\n'


def parse(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--repo', required=True)
    parser.add_argument('--hours', type=int, default=24)
    parser.add_argument('--from', dest='start', type=datetime.fromisoformat)
    parser.add_argument('--to', dest='end', type=datetime.fromisoformat)
    parser.add_argument('--sample', type=int, help='read the newest N runs of each kind only')
    parser.add_argument('--cache', type=Path, default=Path.home() / '.cache' / 'agency-measure-runs')
    parser.add_argument('--json', action='store_true')
    return parser.parse_args(argv)


def main(argv: list[str], gh=None, now: datetime | None = None, out: TextIO | None = None) -> int:
    args = parse(argv)
    out = out or sys.stdout
    if bool(args.start) != bool(args.end):
        raise SystemExit('--from and --to come together')
    end = args.end or (now or datetime.now(timezone.utc))
    start = args.start or end - timedelta(hours=args.hours)
    if end.tzinfo is None:
        end, start = end.replace(tzinfo=timezone.utc), start.replace(tzinfo=timezone.utc)
    if end <= start:
        raise SystemExit('--to must be after --from')
    gh = gh or CachedGh(Gh(), args.cache)
    runs = sorted(runs_in(gh, args.repo, start, end), key=lambda run: run['created_at'], reverse=True)
    chosen: list[dict] = []
    for kind in KINDS:
        own = [run for run in runs if kind_of(run) == kind]
        chosen += own[:args.sample] if args.sample else own
    results = [measure_run(gh, args.repo, run) for run in chosen]
    measured = [one for one in results if one is not None]
    if args.json:
        json.dump({'repo': args.repo, 'from': start.isoformat(), 'to': end.isoformat(), 'leftOut': len(results) - len(measured),
                   'runs': [{'kind': one.kind, 'toPrResultMinutes': round(one.to_pr_result, 1), 'jobs': one.jobs} for one in measured]}, out, indent=2)
        out.write('\n')
    else:
        out.write(report(measured, args.repo, start, end, len(results) - len(measured)))
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
