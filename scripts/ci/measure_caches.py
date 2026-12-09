#!/usr/bin/env python3
"""How often the caches of a job hit, and what the job takes in each case (agency#2400).

    measure_caches.py --repo OWNER/NAME [--hours 24 | --from DATE --to DATE] [--sample N] [--max-calls N] [--cache DIR] [--json]

For the finished runs in the window (`pr.yml` on a pull request, apart for the drafts of the merge train (`train/...`), which are their own kind; and `main.yml`
on a push to main, and `ci.yml`, the name it was run under) it reads the log of each job that took at least `--least` minutes (a job that runs for seconds has no cache worth the call) and finds each cache
it restored, from the lines the cache actions print:

  exact     `Cache hit for: KEY` where KEY is the key the step asked for first
  fallback  `Cache hit for: KEY` where KEY is another key: a `restore-keys` prefix matched, so the cache is older than the lock files
  none      `Cache not found for input keys: ...`

and reports, for each kind of run and each job that has a cache: how many runs of it hit exactly, fell back, or found nothing (a job with several caches counts as
its worst case), and the median minutes the job took in each case. `--sample N` reads N runs of each kind, spread evenly over the window: a job log is one
call, and the REST API only is used. The answer for a finished job, and the jobs of a finished run, are kept in `--cache`: a recount over the same window asks again for the lists of runs only.
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from datetime import datetime, timedelta, timezone
from pathlib import Path
from typing import NamedTuple, TextIO

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from github_api import Gh  # noqa: E402
from github_api import Calls, CallsExhausted  # noqa: E402
from measure_ci import DEFAULT_MAX_CALLS, CachedGh, calls_text, instant, median, minutes_between, number_text, partial_notice  # noqa: E402

KINDS = ('pull request', 'train', 'main push')
CASES = ('exact', 'fallback', 'none')  # best first: a job counts as its worst case
TRAIN_PREFIX = 'train/'
PER_PAGE = 100
MOST_PAGES = 10
TIMESTAMP = r'^\d{4}-\d\d-\d\dT[\d:.]+Z\s?'
ASKED = re.compile(TIMESTAMP + r'\s+key: (\S+)\s*$')  # the `key:` input of a cache step, as the log prints a step's inputs
RUST_KEY = re.compile(TIMESTAMP + r'Cache Key:\s*$')  # rust-cache prints its key on the line after this one
HIT = re.compile(TIMESTAMP + r'Cache hit for: (\S+)\s*$')
MISSED = re.compile(TIMESTAMP + r'Cache not found for input keys: ')
ESCAPES = re.compile(r'\x1b\[[0-9;]*m')


class Hit(NamedTuple):
    case: str
    key: str


class Measured(NamedTuple):
    kind: str
    job: str
    minutes: float
    case: str
    hits: int  # how many caches the job restored (from the log)


def cache_hits(log: str) -> list[Hit]:
    """Each cache a job log shows restoring: the case, and the key that was asked for, without its hash."""
    asked = ''
    after_rust_label = False
    found: list[Hit] = []
    for raw in ESCAPES.sub('', log).splitlines():
        if after_rust_label:
            asked, after_rust_label = raw.split('Z', 1)[-1].strip(), False
            continue
        if RUST_KEY.match(raw):
            after_rust_label = True
        elif match := ASKED.match(raw):
            asked = match.group(1)
        elif match := HIT.match(raw):
            found.append(Hit('exact' if match.group(1) == asked else 'fallback', match.group(1)))
        elif MISSED.match(raw):
            found.append(Hit('none', asked))
    return found


def worst(hits: list[Hit]) -> str | None:
    return max((hit.case for hit in hits), key=CASES.index) if hits else None


def kind_of(run: dict) -> str:
    if run.get('event') == 'push':
        return 'main push'
    return 'train' if (run.get('head_branch') or '').startswith(TRAIN_PREFIX) else 'pull request'


def evenly(items: list, count: int | None) -> list:
    """`count` of the items, spread over the list (the list is in order of time)."""
    if not count or len(items) <= count:
        return items
    return [items[(index * len(items)) // count] for index in range(count)]


class Logs:
    """The log of a finished job, kept by its id in a folder: it does not change."""

    def __init__(self, folder: Path | None, calls: Calls | None = None) -> None:
        self.folder, self.calls = folder, calls

    def hits(self, repo: str, job_id: int) -> list[Hit]:
        kept = self.folder / f'{repo.replace("/", "_")}-{job_id}.json' if self.folder else None
        if kept and kept.exists():
            return [Hit(*pair) for pair in json.loads(kept.read_text())]
        if self.calls is not None:
            self.calls.spend()
        out = subprocess.run(['gh', 'api', '--allow-escape-sequences', f'/repos/{repo}/actions/jobs/{job_id}/logs'], capture_output=True, text=True)
        found = cache_hits(out.stdout) if out.returncode == 0 else []
        if kept and out.returncode == 0:
            kept.parent.mkdir(parents=True, exist_ok=True)
            kept.write_text(json.dumps(found))
        return found


def days_between(start: datetime, end: datetime) -> list[tuple[datetime, datetime]]:
    """The window in parts of a day: the API lists at most 1,000 runs for one query, and a busy day has hundreds."""
    parts = []
    while start < end:
        parts.append((start, min(start + timedelta(days=1), end)))
        start += timedelta(days=1)
    return parts


def runs_in(gh, repo: str, start: datetime, end: datetime) -> list[dict]:
    queries = ('pr.yml', 'event=pull_request'), ('main.yml', 'event=push&branch=main'), ('ci.yml', 'event=push&branch=main')
    found: list[dict] = []
    for part_start, part_end in days_between(start, end):
        window = f'{part_start.astimezone(timezone.utc):%Y-%m-%dT%H:%M:%SZ}..{part_end.astimezone(timezone.utc):%Y-%m-%dT%H:%M:%SZ}'
        for workflow, filters in queries:
            for page in range(1, MOST_PAGES + 1):
                batch = gh.get(f'/repos/{repo}/actions/workflows/{workflow}/runs?{filters}&status=completed&created={window}&per_page={PER_PAGE}&page={page}')['workflow_runs']
                found += batch
                if len(batch) < PER_PAGE:
                    break
    return sorted(found, key=lambda run: run['created_at'])


def jobs_of(gh, repo: str, run: dict) -> list[dict] | None:
    """The jobs of a run, or nothing when GitHub cannot answer for it: it answers some runs with a server error each time, and one such run must not end the count."""
    try:
        return gh.get(f'/repos/{repo}/actions/runs/{run["id"]}/jobs?per_page=100&filter=latest&head_sha={run["head_sha"]}')['jobs']
    except subprocess.CalledProcessError:
        return None


def measure_run(gh, logs: Logs, repo: str, run: dict, least: float) -> list[Measured] | None:
    jobs = jobs_of(gh, repo, run)
    if jobs is None:
        return None
    measured = []
    for job in jobs:
        if job.get('conclusion') != 'success' or not job.get('started_at') or not job.get('completed_at'):
            continue
        minutes = minutes_between(instant(job['started_at']), instant(job['completed_at']))
        if minutes < least:
            continue
        hits = logs.hits(repo, job['id'])
        if hits:
            measured.append(Measured(kind_of(run), job['name'].removeprefix('area-'), minutes, worst(hits), len(hits)))
    return measured


def rows(measured: list[Measured]) -> list[tuple[str, str, dict[str, list[float]]]]:
    grouped: dict[tuple[str, str], dict[str, list[float]]] = {}
    for one in measured:
        grouped.setdefault((one.kind, one.job), {case: [] for case in CASES})[one.case].append(one.minutes)
    order = {kind: index for index, kind in enumerate(KINDS)}
    return [(kind, job, cases) for (kind, job), cases in sorted(grouped.items(), key=lambda item: (order[item[0][0]], item[0][1]))]


def left_out_text(count: int) -> str:
    return f' {count} runs are left out: GitHub could not give their jobs.' if count else ''


def report(measured: list[Measured], repo: str, start: datetime, end: datetime, runs: int, left_out: int = 0, notice: str = '', calls_line: str = '') -> str:
    lines = [f'### How often the caches hit in {repo}', '', *([notice, ''] if notice else []), f'Window: {start.isoformat()} up to {end.isoformat()}; {runs} runs read, {len(measured)} jobs with a cache.{left_out_text(left_out)}', '',
             '| runs of | job | exact | fallback | none | minutes exact | minutes fallback | minutes none |', '| --- | --- | --- | --- | --- | --- | --- | --- |']
    for kind, job, cases in rows(measured):
        counts = ' | '.join(str(len(cases[case])) for case in CASES)
        minutes = ' | '.join(number_text(median(cases[case])) if cases[case] else '-' for case in CASES)
        lines.append(f'| {kind} | `{job}` | {counts} | {minutes} |')
    lines += ['', 'exact: the key asked for first; fallback: an older cache by a `restore-keys` prefix; none: nothing found. A job with several caches counts as its worst case.',
              'Method: `scripts/ci/measure_caches.py`, from the lines the cache actions print in the log of each job.', *([calls_line] if calls_line else [])]
    return '\n'.join(lines) + '\n'


def parse(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--repo', required=True)
    parser.add_argument('--hours', type=int, default=24)
    parser.add_argument('--from', dest='start', type=datetime.fromisoformat)
    parser.add_argument('--to', dest='end', type=datetime.fromisoformat)
    parser.add_argument('--sample', type=int, help='read N runs of each kind, spread over the window')
    parser.add_argument('--least', type=float, default=1.0, help='read the log of a job only when it took at least this many minutes')
    parser.add_argument('--cache', type=Path, default=Path.home() / '.cache' / 'agency-measure-caches')
    parser.add_argument('--max-calls', type=int, default=DEFAULT_MAX_CALLS, help='stop before the call that would pass this many calls to GitHub, and say how far it got')
    parser.add_argument('--json', action='store_true')
    return parser.parse_args(argv)


def main(argv: list[str], gh=None, logs: Logs | None = None, now: datetime | None = None, out: TextIO | None = None) -> int:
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
    calls = Calls(args.max_calls)
    gh, logs = gh or CachedGh(Gh(calls), args.cache), logs or Logs(args.cache, calls)
    chosen: list[dict] = []
    results: list[list[Measured] | None] = []
    stopped_while = 'while it listed the runs'
    try:
        runs = runs_in(gh, args.repo, start, end)
        chosen = [run for kind in KINDS for run in evenly([run for run in runs if kind_of(run) == kind], args.sample)]
        for run in chosen:
            stopped_while = f'after {len(results)} of the {len(chosen)} runs it chose'
            results.append(measure_run(gh, logs, args.repo, run, args.least))
        stopped_while = None
    except CallsExhausted:
        pass
    measured = [one for result in results if result is not None for one in result]
    unread = sum(result is None for result in results)
    read = len(results) - unread
    if args.json:
        json.dump({'repo': args.repo, 'from': start.isoformat(), 'to': end.isoformat(), 'runs': read, 'leftOut': unread,
                   'partial': stopped_while is not None, 'stoppedWhile': stopped_while, 'calls': calls.made, 'maxCalls': calls.most,
                   'jobs': [{'kind': one.kind, 'job': one.job, 'minutes': round(one.minutes, 1), 'case': one.case, 'caches': one.hits} for one in measured]}, out, indent=2)
        out.write('\n')
    else:
        out.write(report(measured, args.repo, start, end, read, unread, partial_notice(calls, stopped_while) if stopped_while else '', calls_text(calls)))
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
