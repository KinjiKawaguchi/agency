#!/usr/bin/env python3
"""The result of the checks of a pull request, and how long each job took (agency#1823, pr.yml).

    pr_result.py verdict     reads $NEEDS (the `needs` context of the `pr-result` job as JSON), $BASE_REF (the branch the pull request goes to) and
                             $DEFAULT_BRANCH; exits 1 when a check was not as it should be or the pull request goes to another branch
    pr_result.py timings     reads the jobs of run $RUN_ID of $REPO from GitHub and prints a table of each one's wait and run time

The verdict holds the `changes` job and the area jobs of pr.yml to what `pick-checks.py` selected: an area that was selected has run and passed,
one that was not selected was skipped. A job that is skipped when its area was selected is a failure, so that a wrong condition in pr.yml cannot
turn a check off, and `changes` itself must have passed: without its answer every area job is skipped, which is no pass.

The pick is made against the base of the pull request, so that a pull request that goes to a branch other than the default one (one that already
holds other changes) is picked on a smaller change than it will bring to the default branch. It is not judged: its result is a failure that names
the base. pr.yml also runs again when the base is edited, so that a pull request moved to the default branch is picked again.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
from datetime import datetime

# The areas of pick-checks.py that pr.yml judges, and the jobs of each (one for each workflow the area runs). test_pr_result.py holds this table to the
# jobs of pr.yml.
AREA_JOBS = {
    'repo': ('area-repo',),
    'rust': ('area-rust',),
    'apple': ('area-apple',),
    'web': ('area-web',),
    'e2e': ('area-e2e',),
    'workflows': ('area-workflows',),
    'android': ('area-android-client', 'area-android-inbox', 'area-android-protocol'),
    'desktop': ('area-desktop-prototype', 'area-desktop-installer'),
    # A proof that fails stops the pull request that picked it (agency#2013).
    'proofs': ('area-proofs-kani', 'area-proofs-tla'),
}
# The areas that run beside and are not judged: they take long and report only (a survivor of the mutants), so `pr-result` does not wait for them
# and does not look at them. They may skip a train branch.
ADVISORY_AREA_JOBS = {
    'mutation': ('area-mutation-rust', 'area-mutation-web'),
}
JUDGED_JOBS = frozenset(job for jobs in AREA_JOBS.values() for job in jobs)
ADVISORY_JOBS = frozenset(job for jobs in ADVISORY_AREA_JOBS.values() for job in jobs)
PASSED = 'success'
# A run by hand (workflow_dispatch) is for the branch of a release snapshot, which GitHub starts no checks for (release-snapshot.yml dispatches it
# there). On any other branch it checks the branch's own tip, not the merge with the default branch, and would put a `pr-result` on the pull
# request's head that never tested that merge.
DISPATCH_REF = re.compile(r'refs/heads/test/keep-data-v[0-9]+\.[0-9]+\.[0-9]+')
LEFT_OUT = 'skipped'
CONTROL = re.compile(r'[\x00-\x1f\x7f-\x9f  ]')


def printable(text: object) -> str:
    """A value of the event, shown with no control character in it: a log line must not start a workflow command."""
    return CONTROL.sub(lambda found: f'\\x{ord(found.group()):02x}', str(text))


def verdict(needs: dict) -> tuple[bool, list[str]]:
    """Whether every job is as the pick says, and a line for each that is not (a line for each area that is, when all are)."""
    problems: list[str] = []
    changes = needs.get('changes')
    result = changes.get('result') if isinstance(changes, dict) else None
    if result != PASSED:
        problems.append(f"changes: {printable(result or 'not there')}, not {PASSED}: no area was picked")
        return False, problems
    picked = changes.get('outputs') or {}
    lines = []
    for area, jobs in AREA_JOBS.items():
        answer = picked.get(area)
        if answer not in ('true', 'false'):
            problems.append(f'{area}: the pick says {printable(answer)}, not true or false')
            continue
        wanted = PASSED if answer == 'true' else LEFT_OUT
        results = {job: (needs.get(job) or {}).get('result', 'not there') for job in jobs}
        lines.append(f'{area}: picked={answer} ' + ' '.join(f'{job}={printable(result)}' for job, result in results.items()))
        problems.extend(
            f'{area}: {"picked" if answer == "true" else "not picked"}, so {job} should be {wanted}, it is {printable(result)}'
            for job, result in results.items() if result != wanted
        )
    known = JUDGED_JOBS | ADVISORY_JOBS | {'changes'}
    unknown = sorted(job for job in needs if job not in known and (needs[job] or {}).get('result') not in (PASSED, LEFT_OUT))
    problems.extend(f'{printable(job)}: {printable((needs[job] or {}).get("result"))}' for job in unknown)
    return not problems, problems or lines


def dispatch_problems(event: str | None, ref: str | None) -> list[str]:
    """Why a run by hand does not count: it is not on a snapshot branch. A pull request's own run has none."""
    if event != 'workflow_dispatch' or DISPATCH_REF.fullmatch(ref or ''):
        return []
    return [f"a run by hand on {printable(ref or 'no branch')} is not a pass: pr.yml is run by hand only on a snapshot branch (test/keep-data-vX.Y.Z)"]


def base_problems(base: str | None, default: str | None) -> list[str]:
    """A line for a pull request that goes to a branch other than the default one, or whose base or default branch is not known."""
    if not base or not default:
        return ['the base of the pull request or the default branch is not known: the pick cannot be held to it']
    if base != default:
        return [f'the pull request goes to {printable(base)}, not {printable(default)}: its pick was made against that branch, so it is not judged']
    return []


def seconds(start: str | None, end: str | None) -> float | None:
    if not start or not end:
        return None
    parse = lambda text: datetime.fromisoformat(text.replace('Z', '+00:00'))  # noqa: E731
    return max((parse(end) - parse(start)).total_seconds(), 0.0)


def shown(value: float | None) -> str:
    if value is None:
        return '-'
    return f'{int(value) // 60} min {int(value) % 60} s' if value >= 60 else f'{int(value)} s'


def timings(jobs: list[dict], own: str = 'pr-result') -> list[str]:
    """A table with each job's wait (created to started) and run time (started to completed); the job that writes it is not in it."""
    rows = ['| job | result | wait | run |', '| --- | --- | --- | --- |']
    for job in jobs:
        if job.get('name') == own:
            continue
        skipped = job.get('conclusion') == 'skipped'
        wait = None if skipped else seconds(job.get('created_at'), job.get('started_at'))
        run = None if skipped else seconds(job.get('started_at'), job.get('completed_at'))
        rows.append(f"| {printable(job.get('name', '?')).replace('|', '/')} | {printable(job.get('conclusion') or job.get('status') or '?')} | {shown(wait)} | {shown(run)} |")
    return rows


def read_jobs(repo: str, run_id: str) -> list[dict]:
    out = subprocess.run(
        ['gh', 'api', '--paginate', f'repos/{repo}/actions/runs/{run_id}/jobs?per_page=100', '--jq', '.jobs[]'],
        capture_output=True, text=True, check=True,
    ).stdout
    return [json.loads(line) for line in out.splitlines() if line.strip()]


def main(argv: list[str]) -> int:
    if argv[1:] == ['verdict']:
        try:
            needs = json.loads(os.environ['NEEDS'])
        except (KeyError, ValueError):
            print('pr-result: the results of the jobs cannot be read')
            return 1
        ok, lines = verdict(needs)
        event = os.environ.get('GITHUB_EVENT_NAME')
        refused = dispatch_problems(event, os.environ.get('GITHUB_REF'))
        # A run by hand has no pull request, so no base; the pick of one is every area, and the ref it may run on is held above.
        wrong_base = [] if event == 'workflow_dispatch' else base_problems(os.environ.get('BASE_REF'), os.environ.get('DEFAULT_BRANCH'))
        print('\n'.join(refused + wrong_base + lines))
        return 0 if ok and not refused and not wrong_base else 1
    if argv[1:] == ['timings']:
        print('### Time of each job\n')
        print('\n'.join(timings(read_jobs(os.environ['REPO'], os.environ['RUN_ID']))))
        return 0
    print(__doc__)
    return 2


if __name__ == '__main__':
    sys.exit(main(sys.argv))
