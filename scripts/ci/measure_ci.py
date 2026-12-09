#!/usr/bin/env python3
"""What CI costs a merged pull request, from GitHub's REST API (agency#1839, a condition of agency#1823).

    measure_ci.py --repo OWNER/NAME [--base main] [--working-days 3 | --from DATE --to DATE] [--utc-offset HOURS]
                  [--split DATETIME] [--required NAME,NAME,...] [--cache DIR] [--json]

For the pull requests merged into `--base` in the window (the last `--working-days` weekdays before today, or `--from` up to but not including
`--to`, by midnight at the UTC offset given) it reads the head each was merged at and reports, with the same method before and after a change of CI:

  wall time       from the first `pull_request` run of that head (the push) to the last required check of it to finish, where the required
                  checks are those the ruleset of the branch names (`--required` names another set, so that the comparison can use the old and
                  the new set on the same pull requests), and the latest attempt of each counts. A wait for a rerun is part of it.
  runner minutes  the sum of the durations of every job of the head, every attempt, of the GitHub Actions app.

`--split` cuts the window at a moment (a change of runners, say) and reports the two periods side by side from one read: a pull request counts
before the split when its last required check finished before it, and after it when its head was pushed at or after it; one that is neither
(pushed before, finished after) ran on both and is named under "Straddle the split", in no period.

The head is the last one pushed: a pull request pushed several times is measured at its last push, and the runs of the earlier pushes are not in
its minutes. Pull requests from the branches the release tool and the merge train use (`EXCLUDED_BRANCH_PREFIXES`)
are left out, and so is one with a required check that did not pass at its head, or whose runs have expired; the report names each.

It only reads: about two or three calls for each pull request (the runs of the head, its check runs) and a few pages of the list of pull requests;
the report ends with how many calls it made and how many the cache answered. What is known of a head is kept in `--cache`, so that a second run
asks for nothing it has read. The REST API only, never GraphQL.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import sys
from datetime import date, datetime, time, timedelta, timezone
from pathlib import Path
from typing import NamedTuple, TextIO

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from github_api import Calls, CallsExhausted, Gh  # noqa: E402

PASSED = ('success', 'skipped', 'neutral')
ACTIONS_APP = 'github-actions'
PER_PAGE = 100
# The branches of the release tool and of the merge train: their pull requests are not pushes of a person's work, so they are not measured.
EXCLUDED_BRANCH_PREFIXES = ('release-please--', 'train/')


class Measured(NamedTuple):
    number: int
    wall_minutes: float
    runner_minutes: float
    pushed: datetime
    finished: datetime


class Skipped(NamedTuple):
    number: int
    reason: str


def working_days_window(today: date, days: int, offset: timezone) -> tuple[datetime, datetime]:
    """From midnight of the earliest of the last `days` weekdays before `today` to midnight after the latest."""
    if days < 1:
        raise ValueError('at least one working day')
    found: list[date] = []
    day = today
    while len(found) < days:
        day -= timedelta(days=1)
        if day.weekday() < 5:
            found.append(day)
    return datetime.combine(found[-1], time(), tzinfo=offset), datetime.combine(found[0] + timedelta(days=1), time(), tzinfo=offset)


def median(values: list[float]) -> float | None:
    ordered = sorted(values)
    if not ordered:
        return None
    middle = len(ordered) // 2
    return ordered[middle] if len(ordered) % 2 else (ordered[middle - 1] + ordered[middle]) / 2


def percentile(values: list[float], percent: int) -> float | None:
    """The nearest rank."""
    ordered = sorted(values)
    if not ordered:
        return None
    rank = -(-len(ordered) * percent // 100)
    return ordered[max(rank, 1) - 1]


def instant(text: str) -> datetime:
    return datetime.fromisoformat(text.replace('Z', '+00:00'))


def minutes_between(start: datetime, end: datetime) -> float:
    return (end - start).total_seconds() / 60


DEFAULT_MAX_CALLS = 300


def partial_notice(calls: Calls, stopped_while: str) -> str:
    """What a report that was stopped by its bound on calls says first: its figures are of what was read, not of the whole window."""
    return (f'**Partial: stopped after {calls.made} of the {calls.most} calls allowed, {stopped_while}. '
            'The figures below are of what was read before that, not of the whole window.**')


def calls_text(calls: Calls) -> str:
    return f'Calls to GitHub: {calls.made} of at most {calls.most} (what a folder of kept answers gave is not counted).'


class CachedGh:
    """Keeps the answers about one head, which no longer change once its pull request is merged; a list of pull requests is read afresh."""

    def __init__(self, inner, folder: Path) -> None:
        self.inner, self.folder = inner, folder
        self.asked = 0
        self.answered_from_cache = 0

    @staticmethod
    def kept(path: str) -> bool:
        return 'head_sha=' in path or '/commits/' in path

    def file(self, kind: str, path: str, key: str | None) -> Path:
        return self.folder / f'{hashlib.sha256(f"{kind}|{path}|{key}".encode()).hexdigest()}.json'

    def read(self, kind: str, path: str, key: str | None, fetch):
        if not self.kept(path):
            self.asked += 1
            return fetch()
        file = self.file(kind, path, key)
        if file.exists():
            self.answered_from_cache += 1
            return json.loads(file.read_text())
        self.asked += 1
        answer = fetch()
        self.folder.mkdir(parents=True, exist_ok=True)
        file.write_text(json.dumps(answer))
        return answer

    def get(self, path: str):
        return self.read('get', path, None, lambda: self.inner.get(path))

    def pages(self, path: str, key: str | None = None) -> list:
        return self.read('pages', path, key, lambda: self.inner.pages(path, key))


def required_checks(gh, repo: str, branch: str) -> list[str]:
    for rule in gh.get(f'/repos/{repo}/rules/branches/{branch}'):
        if rule.get('type') == 'required_status_checks':
            return [one['context'] for one in rule['parameters']['required_status_checks']]
    raise ValueError(f'the rules of {branch} hold no required status checks')


def merged_in(gh, repo: str, base: str, start: datetime, end: datetime, excluded_prefixes: tuple[str, ...]) -> list[dict]:
    """The pull requests merged into `base` from `start` up to `end`, newest first. The list is by last update, which is never before the merge,
    so the page that holds one last updated before `start` is the last that can hold a merge in the window, and a page that is not full is the last."""
    found: list[dict] = []
    page = 1
    while True:
        batch = gh.get(f'/repos/{repo}/pulls?state=closed&base={base}&sort=updated&direction=desc&per_page={PER_PAGE}&page={page}')
        for one in batch:
            merged = one.get('merged_at')
            if merged and start <= instant(merged) < end and not one['head']['ref'].startswith(excluded_prefixes):
                found.append(one)
        if len(batch) < PER_PAGE or any(instant(one['updated_at']) < start for one in batch):
            return found
        page += 1


def measure_pull_request(gh, repo: str, pull: dict, required: list[str]) -> Measured | Skipped:
    number, sha = pull['number'], pull['head']['sha']
    runs = gh.get(f'/repos/{repo}/actions/runs?head_sha={sha}&per_page=100')['workflow_runs']
    pushed = [instant(one['created_at']) for one in runs if one['event'] == 'pull_request']
    if not pushed:
        return Skipped(number, 'no pull_request run for the head (expired, or never run)')
    checks = [one for one in gh.pages(f'/repos/{repo}/commits/{sha}/check-runs?filter=all&per_page=100', 'check_runs')
              if one['app']['slug'] == ACTIONS_APP]
    finished: list[datetime] = []
    for name in required:
        attempts = [one for one in checks if one['name'] == name and one['status'] == 'completed' and one['completed_at']]
        if not attempts:
            return Skipped(number, f'{name} did not report at the head')
        latest = max(attempts, key=lambda one: instant(one['completed_at']))
        if latest['conclusion'] not in PASSED:
            return Skipped(number, f'{name} did not pass at the head')
        finished.append(instant(latest['completed_at']))
    runner = sum(minutes_between(instant(one['started_at']), instant(one['completed_at'])) for one in checks if one['started_at'] and one['completed_at'])
    return Measured(number, minutes_between(min(pushed), max(finished)), runner, min(pushed), max(finished))


def number_text(value: float | None) -> str:
    return 'none' if value is None else f'{value:.1f}'


def report(measured: list[Measured], skipped: list[Skipped], required: list[str], repo: str, base: str, start: datetime, end: datetime, days: int | None,
           label: str = '') -> str:
    walls = [one.wall_minutes for one in measured]
    minutes = [one.runner_minutes for one in measured]
    lines = [
        f'### CI cost of the pull requests merged into `{base}` of {repo}{f" ({label})" if label else ""}',
        '',
        f'Window: {start.isoformat()} up to {end.isoformat()}{f" ({days} working days)" if days else ""}. '
        f'{len(measured)} pull requests measured, {len(skipped)} left out.',
        '',
        f'Required checks that end the wall time: {", ".join(f"`{name}`" for name in required)}.',
        '',
        '| | median | 90th percentile |',
        '| --- | --- | --- |',
        f'| wall time, push to the last required check (minutes) | {number_text(median(walls))} | {number_text(percentile(walls, 90))} |',
        f'| runner minutes of the head | {number_text(median(minutes))} | {number_text(percentile(minutes, 90))} |',
        '',
        f'{sum(minutes):.1f} runner minutes in all.',
        '',
        'Method: `scripts/ci/measure_ci.py`. Wall time is from the first `pull_request` run of the head the pull request was merged at to the latest '
        'attempt of the last required check to finish; runner minutes are the sum of every job of that head, every attempt, of the GitHub Actions app.',
    ]
    if skipped:
        lines += ['', 'Left out:', *[f'- #{one.number}: {one.reason}' for one in skipped]]
    return '\n'.join(lines) + '\n'


def parse(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--repo', required=True)
    parser.add_argument('--base', default='main')
    parser.add_argument('--working-days', type=int, default=3)
    parser.add_argument('--from', dest='start', type=datetime.fromisoformat, help='a date or a date and time, at the UTC offset unless it names one')
    parser.add_argument('--to', dest='end', type=datetime.fromisoformat, help='the end, not included')
    parser.add_argument('--utc-offset', type=int, default=0, help='hours east of UTC for the midnights of the window')
    parser.add_argument('--split', type=datetime.fromisoformat, help='a moment inside the window: report the period before it and the period after it')
    parser.add_argument('--required', help='comma-separated check names, instead of the ruleset of the branch')
    parser.add_argument('--cache', type=Path, default=Path.home() / '.cache' / 'agency-measure-ci')
    parser.add_argument('--json', action='store_true')
    return parser.parse_args(argv)


def window_of(args: argparse.Namespace, today: date, offset: timezone) -> tuple[datetime, datetime, int | None]:
    """The window and, when it is the last working days, how many."""
    if args.start and args.end:
        start, end = (moment if moment.tzinfo else moment.replace(tzinfo=offset) for moment in (args.start, args.end))
        if end <= start:
            raise SystemExit('--to must be after --from')
        return start, end, None
    start, end = working_days_window(today, args.working_days, offset)
    return start, end, args.working_days


class Period(NamedTuple):
    label: str
    start: datetime
    end: datetime
    measured: list[Measured]
    skipped: list[Skipped]


def split_window(split: datetime, start: datetime, end: datetime, offset: timezone) -> datetime:
    moment = split if split.tzinfo else split.replace(tzinfo=offset)
    if not start < moment < end:
        raise SystemExit('--split must be inside the window')
    return moment


def periods_around(split: datetime, start: datetime, end: datetime, pulls: list[dict], results: list[Measured | Skipped]) -> tuple[list[Period], list[Measured]]:
    """The two periods and the pull requests that ran on both sides. A measured pull request is before when its last required check finished
    before the split and after when it was pushed at or after it; a left-out one goes by the moment it was merged."""
    before, after, straddling = ([], []), ([], []), []
    for pull, result in zip(pulls, results):
        if isinstance(result, Measured):
            if result.finished < split:
                before[0].append(result)
            elif result.pushed >= split:
                after[0].append(result)
            else:
                straddling.append(result)
        else:
            (before if instant(pull['merged_at']) < split else after)[1].append(result)
    return [Period('before the split', start, split, *before), Period('after the split', split, end, *after)], straddling


def calls_line(gh) -> str:
    if not isinstance(gh, CachedGh):
        return ''
    return f'\n{gh.asked} calls to the REST API, {gh.answered_from_cache} answered from the cache.\n'


def period_json(period: Period) -> dict:
    return {'label': period.label, 'from': period.start.isoformat(), 'to': period.end.isoformat(),
            'measured': [{'number': one.number, 'wallMinutes': round(one.wall_minutes, 1), 'runnerMinutes': round(one.runner_minutes, 1)} for one in period.measured],
            'skipped': [{'number': one.number, 'reason': one.reason} for one in period.skipped]}


def emit_json(out: TextIO, args: argparse.Namespace, start: datetime, end: datetime, required: list[str], periods: list[Period],
              split: datetime | None, straddling: list[Measured]) -> None:
    document = {'repo': args.repo, 'base': args.base, 'from': start.isoformat(), 'to': end.isoformat(), 'required': required}
    if split:
        document |= {'split': split.isoformat(), 'periods': [period_json(one) for one in periods], 'straddling': [one.number for one in straddling]}
    else:
        document |= {key: period_json(periods[0])[key] for key in ('measured', 'skipped')}
    json.dump(document, out, indent=2)
    out.write('\n')


def emit_text(out: TextIO, args: argparse.Namespace, required: list[str], periods: list[Period], days: int | None, straddling: list[Measured]) -> None:
    for period in periods:
        out.write(report(period.measured, period.skipped, required, args.repo, args.base, period.start, period.end, days, period.label) + '\n')
    if straddling:
        out.write('Straddle the split (pushed before it, finished after it; in neither period): ' + ', '.join(f'#{one.number}' for one in straddling) + '\n')


def main(argv: list[str], gh=None, today: date | None = None, out: TextIO | None = None) -> int:
    args = parse(argv)
    out = out or sys.stdout
    offset = timezone(timedelta(hours=args.utc_offset))
    start, end, days = window_of(args, today or datetime.now(offset).date(), offset)
    split = split_window(args.split, start, end, offset) if args.split else None
    gh = gh or CachedGh(Gh(), args.cache)
    required = args.required.split(',') if args.required else required_checks(gh, args.repo, args.base)
    pulls = merged_in(gh, args.repo, args.base, start, end, EXCLUDED_BRANCH_PREFIXES)
    results = [measure_pull_request(gh, args.repo, pull, required) for pull in pulls]
    if split:
        periods, straddling = periods_around(split, start, end, pulls, results)
    else:
        periods, straddling = [Period('', start, end, [one for one in results if isinstance(one, Measured)], [one for one in results if isinstance(one, Skipped)])], []
    if args.json:
        emit_json(out, args, start, end, required, periods, split, straddling)
        return 0
    emit_text(out, args, required, periods, None if split else days, straddling)
    out.write(calls_line(gh))
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
